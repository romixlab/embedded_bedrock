//! The class on the simulated usb_v4 peripheral, driven as a host would: enumeration, class requests, notifications.

use core::future::Future;
use core::pin::Pin;
use core::task::{Context, Poll, Waker};
use std::boxed::Box;
use std::vec::Vec;

use super::*;
use crate::Usb;
use crate::desc::{self, Endpoint, Function, Interface, Item, Str};
use crate::v4::sim::{Handshake, Sim};
use crate::v4::{Driver, interrupt};

/// A vendor function before the port, so its interface numbers are not 0 and 1.
const DEVICE: desc::Device = desc::Device {
    functions: &[
        Function {
            interfaces: &[Interface {
                items: &[Item::Endpoint(Endpoint::bulk_out(
                    1,
                    64,
                    crate::Buffering::Single,
                ))],
                ..Interface::vendor()
            }],
            ..Function::vendor()
        },
        crate::acm_function! { data: 4, notify: 6, max_packet: 64, name: Str::Const("serial") },
    ],
    ..desc::Device::new(0xc0de, 0xcafe)
};
crate::descriptors!(Desc = DEVICE);

#[test]
#[rustfmt::skip]
fn descriptors_hand_checked() {
    let acm = &Desc::CONFIG_DESC[9 + 8 + 9 + 7..];
    assert_eq!(acm, [
        8, 11, 1, 2, 0x02, 0x02, 0, 0,             // IAD: interfaces 1 and 2, ACM
        9, 4, 1, 0, 1, 0x02, 0x02, 0, 4,           // interface 1, one endpoint, string 4
        5, 0x24, 0x00, 0x10, 0x01,                 // header, CDC 1.10
        5, 0x24, 0x01, 0, 2,                       // call management: none, data interface 2
        4, 0x24, 0x02, 0x06,                       // ACM: line requests and serial state, break
        5, 0x24, 0x06, 1, 2,                       // union: 1 controls 2
        7, 5, 0x86, 3, 16, 0, 32,                  // EP6 IN interrupt, 16 bytes, 32 ms
        9, 4, 2, 0, 2, 0x0a, 0, 0, 0,              // interface 2, data
        7, 5, 0x84, 2, 64, 0, 0,                   // EP4 IN bulk
        7, 5, 0x04, 2, 64, 0, 0,                   // EP4 OUT bulk
    ]);
}

#[test]
fn line_codings() {
    let line = |raw: [u8; 7]| LineCoding::parse(&raw);
    assert_eq!(
        line([0x00, 0xc2, 0x01, 0, 0, 0, 8]),
        Some(LineCoding::DEFAULT)
    );
    assert_eq!(
        line([0x80, 0x25, 0, 0, 2, 2, 7]),
        Some(LineCoding {
            baud: 9600,
            stop_bits: StopBits::Two,
            parity: Parity::Even,
            data_bits: 7,
        })
    );
    // each field's first value the class doesn't define
    assert_eq!(line([0, 1, 0, 0, 3, 0, 8]), None);
    assert_eq!(line([0, 1, 0, 0, 0, 5, 8]), None);
    for bits in [0, 4, 9, 15, 17] {
        assert_eq!(line([0, 1, 0, 0, 0, 0, bits]), None);
    }
    for len in [0, 6, 8] {
        assert_eq!(LineCoding::parse(&[8; 8][..len]), None);
    }
    for stop in 0..3 {
        for parity in 0..5 {
            for bits in [5, 6, 7, 8, 16] {
                let raw = [0x78, 0x56, 0x34, 0x12, stop, parity, bits];
                assert_eq!(line(raw).map(LineCoding::to_bytes), Some(raw));
            }
        }
    }
}

type UsbState = crate::v4::State<{ Desc::LAYOUT.count as usize }>;

struct Bench {
    sim: &'static Sim,
    state: &'static UsbState,
    port: Port,
    usb: Pin<Box<dyn Future<Output = ()>>>,
    notify: Pin<Box<dyn Future<Output = ()>>>,
}

const SET_LINE: [u8; 8] = [0x21, 0x20, 0, 0, 1, 0, 7, 0];
const GET_LINE: [u8; 8] = [0xa1, 0x21, 0, 0, 1, 0, 7, 0];
const LINE_9600: [u8; 7] = [0x80, 0x25, 0, 0, 0, 0, 8];

impl Bench {
    /// Enumerated and configured; the port takes 8 data bits only.
    fn new() -> Self {
        let sim: &'static Sim = Box::leak(Box::new(Sim::new()));
        let state: &'static UsbState = Box::leak(Box::new(UsbState::new()));
        let serial: &'static State = Box::leak(Box::new(State::new()));
        let (control, notify, port) = serial.split::<Desc>(|l| l.data_bits == 8);
        let driver: Driver<Desc, &'static Sim> = Driver::new(sim, state);
        driver.init();
        let endpoint = driver.interrupt_in::<6>();
        let mut usb = Usb::<Desc, _, _>::new(driver, control);
        let mut b = Bench {
            sim,
            state,
            port,
            usb: Box::pin(async move {
                usb.run().await;
            }),
            notify: Box::pin(async move {
                notify.run(endpoint).await;
            }),
        };
        b.reset();
        b.configure();
        b
    }

    /// Interrupts and both tasks until they are quiet.
    fn pump(&mut self) {
        for _ in 0..10 {
            while self.sim.irq() {
                interrupt(&self.sim, &Desc::LAYOUT, self.state.as_ref());
            }
            let cx = &mut Context::from_waker(Waker::noop());
            assert!(self.usb.as_mut().poll(cx).is_pending());
            assert!(self.notify.as_mut().poll(cx).is_pending());
        }
    }

    fn reset(&mut self) {
        self.sim.bus_reset();
        self.pump();
    }

    fn configure(&mut self) {
        assert_eq!(self.out([0, 5, 9, 0, 0, 0, 0, 0], &[]), Handshake::Ack);
        assert_eq!(self.out([0, 9, 1, 0, 0, 0, 0, 0], &[]), Handshake::Ack);
    }

    fn control_in(&mut self, setup: [u8; 8]) -> Result<Vec<u8>, Handshake> {
        assert_eq!(self.sim.host_setup(0, setup), Handshake::Ack);
        self.pump();
        let data = self.sim.host_in(0)?;
        self.pump();
        assert_eq!(self.sim.host_out(0, &[]), Handshake::Ack);
        self.pump();
        Ok(data)
    }

    fn out(&mut self, setup: [u8; 8], data: &[u8]) -> Handshake {
        assert_eq!(self.sim.host_setup(0, setup), Handshake::Ack);
        self.pump();
        if !data.is_empty() {
            match self.sim.host_out(0, data) {
                Handshake::Ack => self.pump(),
                h => return h,
            }
        }
        let r = self.sim.host_in(0);
        self.pump();
        r.map_or_else(|h| h, |_| Handshake::Ack)
    }

    /// SET_CONTROL_LINE_STATE with `lines` (DTR is bit 0, RTS bit 1).
    fn lines(&mut self, lines: u8) {
        assert_eq!(
            self.out([0x21, 0x22, lines, 0, 1, 0, 0, 0], &[]),
            Handshake::Ack
        );
    }

    fn send_break(&mut self, ms: u16) {
        let [lo, hi] = ms.to_le_bytes();
        assert_eq!(
            self.out([0x21, 0x23, lo, hi, 1, 0, 0, 0], &[]),
            Handshake::Ack
        );
    }

    /// The bitmap of the next SERIAL_STATE the host polls.
    fn serial_state(&mut self) -> Result<u8, Handshake> {
        let n = self.sim.host_in(6)?;
        self.pump();
        assert_eq!(n[..8], [0xa1, 0x20, 0, 0, 1, 0, 2, 0]);
        assert_eq!((n.len(), n[9]), (10, 0));
        Ok(n[8])
    }
}

#[test]
fn the_line_coding_is_set_and_read_back() {
    let mut b = Bench::new();
    assert_eq!(
        b.control_in(GET_LINE).unwrap(),
        [0x00, 0xc2, 0x01, 0, 0, 0, 8]
    );
    assert_eq!(b.out(SET_LINE, &LINE_9600), Handshake::Ack);
    assert_eq!(b.port.status().line.baud, 9600);
    // 7 data bits: defined, but not supported here; 9: not defined. The old line stays
    for bits in [7, 9] {
        let mut bad = [0x00, 0xc2, 0x01, 0, 0, 0, 0];
        bad[6] = bits;
        assert_eq!(b.out(SET_LINE, &bad), Handshake::Stall);
    }
    assert_eq!(b.port.status().refused, 2);
    assert_eq!(b.control_in(GET_LINE).unwrap(), LINE_9600);
    // the data interface and other requests are not served
    assert_eq!(
        b.control_in([0xa1, 0x21, 0, 0, 2, 0, 7, 0]),
        Err(Handshake::Stall)
    );
    assert_eq!(b.out([0x21, 0x02, 0, 0, 1, 0, 0, 0], &[]), Handshake::Stall);
}

#[test]
fn dtr_opens_and_closes() {
    let mut b = Bench::new();
    let open = |b: &Bench| (b.port.status().open, b.port.status().opens);
    b.lines(0b10); // RTS alone
    assert_eq!(open(&b), (false, 0));
    b.lines(0b11);
    b.lines(0b01);
    assert_eq!(open(&b), (true, 1), "RTS changes nothing");
    b.lines(0);
    b.lines(1);
    assert_eq!(open(&b), (true, 2));
    b.reset();
    assert_eq!(open(&b), (false, 2), "a bus reset closes it");
    b.configure();
    b.lines(1);
    assert_eq!(b.out([0, 9, 1, 0, 0, 0, 0, 0], &[]), Handshake::Ack);
    assert_eq!(open(&b), (false, 3), "and so does a new configuration");
}

#[test]
fn breaks() {
    let mut b = Bench::new();
    b.lines(1);
    for (ms, want) in [
        (0xffff, Break::On),
        (0, Break::Off),
        (250, Break::Ms(250)),
        (0xffff, Break::On),
    ] {
        b.send_break(ms);
        assert_eq!(b.port.status().line_break, want);
    }
    assert_eq!(b.port.status().breaks, 4);
    b.reset();
    assert_eq!(b.port.status().line_break, Break::Off);
}

#[test]
fn the_carrier_is_told_once_per_open_and_errors_as_they_come() {
    let mut b = Bench::new();
    b.port.report(LineErrors::PARITY);
    b.pump();
    assert_eq!(b.serial_state(), Err(Handshake::Nak), "nobody listens");
    b.lines(1);
    assert_eq!(b.serial_state(), Ok(0b11), "the old error is gone");
    assert_eq!(b.serial_state(), Err(Handshake::Nak));
    b.port.report(LineErrors::NONE);
    b.port.report(LineErrors::FRAMING);
    b.port.report(LineErrors::OVERRUN);
    b.pump();
    assert_eq!(b.serial_state(), Ok(0b0101_0011), "together, carrier kept");
    assert_eq!(b.serial_state(), Err(Handshake::Nak));
    b.lines(0);
    b.lines(1);
    assert_eq!(b.serial_state(), Ok(0b11));
    // unplugged with the port open: the next open tells it again
    b.reset();
    b.configure();
    b.lines(1);
    assert_eq!(b.serial_state(), Ok(0b11));
}

#[test]
fn a_change_is_seen_once() {
    let mut b = Bench::new();
    let seen = b.port.status();
    let poll = |b: &Bench, seen: &Status| {
        let f = core::pin::pin!(b.port.changed(seen));
        f.poll(&mut Context::from_waker(Waker::noop()))
    };
    assert_eq!(poll(&b, &seen), Poll::Pending);
    // opened and closed between two looks
    b.lines(1);
    b.lines(0);
    let Poll::Ready(now) = poll(&b, &seen) else {
        panic!("no change seen");
    };
    assert_eq!((now.open, now.opens), (false, 1));
    assert_eq!(poll(&b, &now), Poll::Pending);
}

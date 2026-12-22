//! The class on the simulated usb_v4 peripheral, driven as a host would: enumeration, class requests, blocks both ways.

use core::future::Future;
use core::pin::Pin;
use core::task::{Context, Waker};
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use embassy_net_driver::{Driver as _, HardwareAddress, LinkState, RxToken as _, TxToken as _};

use super::ntb_tests::{block, frame};
use super::*;
use crate::Buffering::{Double, Single};
use crate::Usb;
use crate::desc::{self, Endpoint, Function, Interface, MsOs20, Str, WINDOWS_10};
use crate::v4::sim::{Handshake, Sim};
use crate::v4::{Driver, interrupt};
use crate::{EndpointAddress, buffer};

/// Portwright's endpoints (P2534 API v1): WireWeaver, CMSIS-DAP, CDC-ACM and NCM share the G0B1's eight registers.
const DEVICE: desc::Device = desc::Device {
    ms_os_20: Some(MsOs20 {
        vendor_code: 1,
        windows_version: WINDOWS_10,
        device: &[],
    }),
    functions: &[
        Function {
            interfaces: &[Interface {
                string: Str::Const("ww"),
                items: &[
                    Item::Endpoint(Endpoint::bulk_out(1, 64, Double)),
                    Item::Endpoint(Endpoint::bulk_in(2, 64, Double)),
                ],
                ..Interface::vendor()
            }],
            ..Function::vendor()
        },
        Function {
            interfaces: &[Interface {
                string: Str::Const("dap"),
                items: &[
                    Item::Endpoint(Endpoint::bulk_out(3, 64, Single)),
                    Item::Endpoint(Endpoint::bulk_in(3, 64, Single)),
                ],
                ..Interface::vendor()
            }],
            ..Function::vendor()
        },
        crate::ncm_function! { data: 5, notify: 7, max_packet: 64, notify_packet: 16 },
        Function {
            interfaces: &[
                Interface {
                    string: Str::Const("acm"),
                    items: &[Item::Endpoint(Endpoint::interrupt_in(6, 8, 255))],
                    ..Interface::vendor()
                },
                Interface {
                    items: &[
                        Item::Endpoint(Endpoint::bulk_out(4, 64, Single)),
                        Item::Endpoint(Endpoint::bulk_in(4, 64, Single)),
                    ],
                    ..Interface::vendor()
                },
            ],
            ..Function::vendor()
        },
    ],
    ..desc::Device::new(0xc0de, 0xcafe)
};
crate::descriptors!(Desc = DEVICE);

const MAC: [u8; 6] = [2, 0, 0, 0, 0, 1];
const HOST_MAC: [u8; 6] = [2, 0, 0, 0xab, 0xcd, 0xef];

const RX: usize = 2;
const TX: usize = 2;
type Net = State<2048, RX, TX>;

#[test]
#[rustfmt::skip]
fn descriptors_hand_checked() {
    let c = Desc::CONFIG_DESC;
    // 9, then WireWeaver and DAP with 8 + 9 + 14 each
    let ncm = &c[9 + 31 + 31..][..8 + 9 + 5 + 5 + 13 + 6 + 7 + 9 + 9 + 14];
    assert_eq!(ncm, [
        8, 11, 2, 2, 0x02, 0x0d, 0, 0,             // IAD: interfaces 2 and 3, NCM
        9, 4, 2, 0, 1, 0x02, 0x0d, 0, 0,           // interface 2, one endpoint
        5, 0x24, 0x00, 0x10, 0x01,                 // header, CDC 1.10
        5, 0x24, 0x06, 2, 3,                       // union: 2 controls 3
        13, 0x24, 0x0f, 6, 0, 0, 0, 0, 0xea, 0x05, 0, 0, 0, // Ethernet: iMACAddress 6, 1514 bytes
        6, 0x24, 0x1a, 0x00, 0x01, 0x01,           // NCM 1.00, SetEthernetPacketFilter
        7, 5, 0x87, 3, 16, 0, 32,                  // EP7 IN interrupt, 16 bytes, 32 ms
        9, 4, 3, 0, 0, 0x0a, 0, 1, 0,              // interface 3 alt 0, no endpoints
        9, 4, 3, 1, 2, 0x0a, 0, 1, 0,              // alt 1
        7, 5, 0x85, 2, 64, 0, 0,                   // EP5 IN bulk
        7, 5, 0x05, 2, 64, 0, 0,                   // EP5 OUT bulk
    ]);
    // the strings around it keep their order
    assert_eq!(DEVICE.string(4), Some(Str::Const("ww")));
    assert_eq!(DEVICE.string(6), Some(Str::Runtime));
    assert_eq!(DEVICE.string(7), Some(Str::Const("acm")));
    assert_eq!(DEVICE.string(8), None);
    assert_eq!(DEVICE.endpoint_interface(EndpointAddress::from_raw(0x85)), Some(3));
}

#[test]
#[rustfmt::skip]
fn windows_finds_the_compatible_id() {
    let set = DEVICE.ms_os_20_set::<{ DEVICE.ms_os_20_len() }>();
    assert_eq!(set, [
        10, 0, 0, 0, 0, 0, 0, 10, 46, 0,           // set header, Windows 10
        8, 0, 1, 0, 0, 0, 36, 0,                   // configuration subset
        8, 0, 2, 0, 2, 0, 28, 0,                   // function subset, first interface 2
        20, 0, 3, 0, b'W', b'I', b'N', b'N', b'C', b'M', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);
}

type UsbState = crate::v4::State<{ Desc::LAYOUT.count as usize }>;

struct Bench {
    sim: &'static Sim,
    state: &'static UsbState,
    net: &'static Net,
    usb: Pin<Box<dyn Future<Output = ()>>>,
    runner: Pin<Box<dyn Future<Output = ()>>>,
    device: Device<2048, RX, TX>,
}

const SET_CONFIG_1: [u8; 8] = [0, 9, 1, 0, 0, 0, 0, 0];

impl Bench {
    fn new() -> Self {
        let sim: &'static Sim = Box::leak(Box::new(Sim::new()));
        let state: &'static UsbState = Box::leak(Box::new(UsbState::new()));
        let net: &'static Net = Box::leak(Box::new(Net::new()));
        let (control, runner, device) = net.split::<Desc>(MAC, HOST_MAC);
        let driver: Driver<Desc, &'static Sim> = Driver::new(sim, state);
        driver.init();
        let out = driver.bulk_out::<5, buffer::Single>();
        let inp = driver.bulk_in::<5, buffer::Single>();
        let notify = driver.interrupt_in::<7>();
        let mut usb = Usb::<Desc, _, _>::new(driver, control);
        let mut b = Bench {
            sim,
            state,
            net,
            usb: Box::pin(async move {
                usb.run().await;
            }),
            runner: Box::pin(async move {
                runner.run(out, inp, notify).await;
            }),
            device,
        };
        b.reset();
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
            assert!(self.runner.as_mut().poll(cx).is_pending());
        }
    }

    fn reset(&mut self) {
        self.sim.bus_reset();
        self.pump();
    }

    fn setup(&mut self, setup: [u8; 8]) {
        assert_eq!(self.sim.host_setup(0, setup), Handshake::Ack);
        self.pump();
    }

    /// A control read of at most one packet.
    fn control_in(&mut self, setup: [u8; 8]) -> Result<Vec<u8>, Handshake> {
        self.setup(setup);
        let data = self.sim.host_in(0)?;
        self.pump();
        assert_eq!(self.sim.host_out(0, &[]), Handshake::Ack);
        self.pump();
        Ok(data)
    }

    fn control_out(&mut self, setup: [u8; 8], data: &[u8]) -> Handshake {
        self.setup(setup);
        if !data.is_empty() {
            match self.sim.host_out(0, data) {
                Handshake::Ack => self.pump(),
                h => return h,
            }
        }
        let r = self.sim.host_in(0);
        self.pump();
        match r {
            Ok(_) => Handshake::Ack,
            Err(h) => h,
        }
    }

    fn configure(&mut self) {
        const SET_ADDRESS_9: [u8; 8] = [0, 5, 9, 0, 0, 0, 0, 0];
        assert_eq!(self.control_out(SET_ADDRESS_9, &[]), Handshake::Ack);
        assert_eq!(self.control_out(SET_CONFIG_1, &[]), Handshake::Ack);
    }

    fn select(&mut self, alt: u8) {
        let set = [1, 11, alt, 0, 3, 0, 0, 0];
        assert_eq!(self.control_out(set, &[]), Handshake::Ack);
    }

    /// Configured, data interface on.
    fn up() -> Self {
        let mut b = Bench::new();
        b.configure();
        b.select(1);
        b
    }

    fn link(&mut self) -> LinkState {
        self.device
            .link_state(&mut Context::from_waker(Waker::noop()))
    }

    /// Sends a transfer; false when the device NAKs before it is whole.
    fn send(&mut self, data: &[u8], zlp: bool) -> bool {
        let empty: &[u8] = &[];
        let tail = (zlp && data.len().is_multiple_of(64)).then_some(empty);
        for p in data.chunks(64).chain(tail) {
            match self.sim.host_out(5, p) {
                Handshake::Ack => self.pump(),
                Handshake::Nak => return false,
                h => panic!("{h:?}"),
            }
        }
        true
    }

    /// The frame the network stack gets, if any.
    fn frame(&mut self) -> Option<Vec<u8>> {
        let (rx, _) = self
            .device
            .receive(&mut Context::from_waker(Waker::noop()))?;
        Some(rx.consume(|f| f.to_vec()))
    }

    fn transmit(&mut self, data: &[u8]) -> bool {
        let Some(tx) = self
            .device
            .transmit(&mut Context::from_waker(Waker::noop()))
        else {
            return false;
        };
        tx.consume(data.len(), |f| f.copy_from_slice(data));
        true
    }

    /// Reads one transfer as the host does, to its short packet.
    fn receive(&mut self) -> Vec<u8> {
        let mut all = Vec::new();
        loop {
            self.pump();
            let p = self.sim.host_in(5).expect("a packet");
            all.extend(&p);
            if p.len() < 64 {
                self.pump();
                return all;
            }
        }
    }

    fn stats(&self) -> Stats {
        self.net.stats()
    }
}

#[test]
fn class_requests() {
    let mut b = Bench::new();
    b.configure();
    #[rustfmt::skip]
    assert_eq!(b.control_in([0xa1, 0x80, 0, 0, 2, 0, 28, 0]).unwrap(), [
        28, 0, 1, 0,
        0, 8, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0,        // to the host: 2048 bytes, tables aligned to 4
        0, 8, 0, 0, 4, 0, 0, 0, 4, 0, 32, 0,       // to the device: 2048 bytes, 32 datagrams
    ]);
    assert_eq!(
        b.control_in([0xa1, 0x85, 0, 0, 2, 0, 4, 0]).unwrap(),
        [0, 8, 0, 0]
    );
    let set_size = [0x21, 0x86, 0, 0, 2, 0, 4, 0];
    assert_eq!(b.control_out(set_size, &[0, 8, 0, 0]), Handshake::Ack);
    assert_eq!(b.control_out(set_size, &[0, 4, 0, 0]), Handshake::Stall);
    assert_eq!(b.control_out(set_size, &[0, 8, 0, 1]), Handshake::Stall);
    let filter = [0x21, 0x43, 0x0e, 0, 2, 0, 0, 0];
    assert_eq!(b.control_out(filter, &[]), Handshake::Ack);
    // SetNtbFormat isn't offered; another interface isn't this class's
    assert_eq!(
        b.control_out([0x21, 0x84, 1, 0, 2, 0, 0, 0], &[]),
        Handshake::Stall
    );
    assert_eq!(
        b.control_in([0xa1, 0x80, 0, 0, 0, 0, 28, 0]),
        Err(Handshake::Stall)
    );
    // the host's address: 12 upper-case digits in UTF-16
    let s = b.control_in([0x80, 6, 6, 3, 9, 4, 26, 0]).unwrap();
    let digits: Vec<u8> = s[2..].iter().copied().step_by(2).collect();
    assert_eq!((s[0], &digits[..]), (26, &b"020000ABCDEF"[..]));
}

#[test]
fn the_link_follows_the_data_interface() {
    let mut b = Bench::new();
    assert!(b.link() == LinkState::Down);
    b.configure();
    assert!(b.link() == LinkState::Down);
    assert_eq!(b.sim.host_in(7), Err(Handshake::Nak));
    b.select(1);
    assert!(b.link() == LinkState::Up);
    // the speed, then the connection
    let mut speed = vec![0xa1, 0x2a, 0, 0, 2, 0, 8, 0];
    speed.extend(12_000_000u32.to_le_bytes());
    speed.extend(12_000_000u32.to_le_bytes());
    assert_eq!(b.sim.host_in(7).unwrap(), speed);
    b.pump();
    assert_eq!(b.sim.host_in(7).unwrap(), [0xa1, 0, 1, 0, 2, 0, 0, 0]);
    b.pump();
    assert_eq!(b.sim.host_in(7), Err(Handshake::Nak), "once per session");
    b.select(0);
    assert!(b.link() == LinkState::Down);
    b.select(1);
    assert!(b.link() == LinkState::Up);
    assert_eq!(b.sim.host_in(7).unwrap(), speed, "again in a new session");
    b.reset();
    assert!(b.link() == LinkState::Down);
    assert_eq!(b.stats().sessions, 2);
    assert!(b.device.hardware_address() == HardwareAddress::Ethernet(MAC));
    assert_eq!(b.device.capabilities().max_transmission_unit, 1514);
}

#[test]
fn frames_from_the_host() {
    let mut b = Bench::up();
    let f = [frame(60, 1), frame(700, 2), frame(1000, 3)];
    assert!(b.send(&block(&[&f[0], &f[1], &f[2]]), true));
    // a token that isn't consumed loses nothing
    assert!(
        b.device
            .receive(&mut Context::from_waker(Waker::noop()))
            .is_some()
    );
    for f in &f {
        assert_eq!(b.frame().as_ref(), Some(f));
    }
    assert_eq!(b.frame(), None);
    // longer than one frame's worth of packets, many times around the buffers
    for i in 0..20 {
        let f = frame(100 + 36 + 64 * i, i as u8);
        assert!(b.send(&block(&[&f]), i % 2 == 0));
        assert_eq!(b.frame(), Some(f));
    }
    let s = b.stats();
    assert_eq!((s.rx_blocks, s.rx_frames, s.rx_malformed), (21, 23, 0));
}

#[test]
fn full_buffers_hold_the_host_off() {
    let mut b = Bench::up();
    let f = [frame(100, 1), frame(100, 2), frame(100, 3)];
    let blocks: Vec<Vec<u8>> = f.iter().map(|f| block(&[&f[..]])).collect();
    assert!(b.send(&blocks[0], true));
    assert!(b.send(&blocks[1], false));
    // both buffers are taken: one more packet fits the endpoint, then it NAKs
    assert_eq!(b.sim.host_out(5, &blocks[2][..64]), Handshake::Ack);
    b.pump();
    assert_eq!(b.sim.host_out(5, &blocks[2][64..128]), Handshake::Nak);
    assert_eq!(b.frame().as_ref(), Some(&f[0]));
    b.pump();
    assert_eq!(b.sim.host_out(5, &blocks[2][64..]), Handshake::Ack);
    b.pump();
    assert_eq!(b.frame().as_ref(), Some(&f[1]));
    assert_eq!(b.frame().as_ref(), Some(&f[2]));
}

#[test]
fn a_malformed_block_is_counted_and_dropped() {
    let mut b = Bench::up();
    let good = frame(200, 1);
    let mut bad = block(&[&good, &good]);
    let table = u16::from_le_bytes([bad[10], bad[11]]) as usize;
    bad[table + 15] = 0xff; // the second frame's length
    assert!(b.send(&bad, true));
    assert_eq!(b.frame(), None, "none of its frames, the good one neither");
    let s = b.stats();
    assert_eq!(
        (s.rx_malformed, s.last_malformed),
        (1, Some(Malformed::Datagram))
    );
    assert!(b.send(&[0x55; 130], true));
    assert_eq!(b.stats().last_malformed, Some(Malformed::Header));
    assert_eq!(b.stats().rx_malformed, 2);
    assert!(b.send(&block(&[&good]), true));
    assert_eq!(b.frame(), Some(good));
}

#[test]
fn frames_to_the_host() {
    let mut b = Bench::up();
    // 36 + 28 = 64: a whole number of packets, ended by a zero-length one
    for (i, len) in [60, 36, 1514, 100].into_iter().enumerate() {
        let f = frame(len, i as u8);
        assert!(b.transmit(&f));
        let ntb = b.receive();
        assert_eq!(ntb.len(), len + 28);
        assert_eq!(ntb[6..8], [i as u8, 0], "wSequence");
        assert_eq!(ntb[28..], f);
        assert_eq!(b.sim.host_in(5), Err(Handshake::Nak));
    }
    // two frames wait, a third has no buffer until one is sent
    let f = frame(100, 7);
    assert!(b.transmit(&f) && b.transmit(&f) && !b.transmit(&f));
    // nor is a frame given out that couldn't be answered
    assert!(b.send(&block(&[&f]), true));
    assert_eq!(b.frame(), None);
    b.receive();
    assert!(b.frame().is_some() && b.transmit(&f));
    b.receive();
    b.receive();
    assert_eq!((b.stats().tx_frames, b.stats().tx_dropped), (7, 0));
}

#[test]
fn a_session_cut_short_leaves_nothing_behind() {
    let mut b = Bench::up();
    let (old, new) = (frame(300, 1), frame(300, 2));
    // half a block each way, and a frame that waits
    let half = block(&[&old]);
    for p in half[..128].chunks(64) {
        assert_eq!(b.sim.host_out(5, p), Handshake::Ack);
        b.pump();
    }
    assert!(b.transmit(&old) && b.transmit(&old));
    b.pump();
    assert_eq!(b.sim.host_in(5).unwrap().len(), 64);
    b.pump();
    // off and on again
    b.select(0);
    b.select(1);
    assert_eq!(b.stats().tx_dropped, 2);
    assert!(b.transmit(&new));
    assert_eq!(b.receive()[28..], new);
    assert!(b.send(&block(&[&new]), true));
    assert_eq!(b.frame(), Some(new));
    assert_eq!(b.stats().rx_malformed, 0);
}

#[test]
#[should_panic(expected = "called once")]
fn split_is_called_once() {
    let net: &'static Net = Box::leak(Box::new(Net::new()));
    let _parts = net.split::<Desc>(MAC, HOST_MAC);
    net.split::<Desc>(MAC, HOST_MAC);
}

/// With a byte other than 0 the linker puts all the buffers in .data, a copy of them in flash.
#[test]
fn the_empty_stats_are_zeros() {
    // SAFETY: Option<Malformed> is one byte, as the transmute checks, without padding
    let none = unsafe { core::mem::transmute::<Option<Malformed>, u8>(None) };
    assert_eq!(none, 0);
}

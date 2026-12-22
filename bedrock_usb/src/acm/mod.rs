//! The CDC-ACM class (feature `acm`): a serial port that Linux, macOS and Windows 10 and later serve with their own
//! driver.
//!
//! - [acm_function!](crate::acm_function) writes the function's descriptors: a communication interface with the
//!   notification endpoint and a data interface with the bulk pair. Windows' Usbser.sys binds by class and subclass
//!   (02h / 02h), so the function needs no MS OS 2.0 compatible ID.
//! - [State] is the static the parts share. [State::split] gives [Control] for the firmware's
//!   [Handler] tuple, [Notify] for the notification endpoint and [Port], which tells what the
//!   terminal asks for: the line coding, DTR, a break.
//!
//! The bytes go through the bulk endpoints directly, so the firmware keeps its own buffers. A full last packet to the
//! host is followed by a zero-length one, else the host's driver holds the data back.
//!
//! ```ignore
//! const DEVICE: Device = Device {
//!     functions: &[bedrock_usb::acm_function! { data: 4, notify: 6, max_packet: 64, name: Str::None }],
//!     ..Device::new(0x1209, 0x0001)
//! };
//! bedrock_usb::descriptors!(Desc = DEVICE);
//! static SERIAL: acm::State = acm::State::new();
//!
//! let (control, notify, port) = SERIAL.split::<Desc>(|line| line.data_bits == 8);
//! // the USB task: Usb::new(driver, (control, ..)).run()
//! // the serial task: notify.run(driver.interrupt_in::<6>()), port.status(), driver.bulk_out::<4, Single>(), ...
//! ```
//!
//! # What the host's drivers do
//!
//! - Linux raises DTR before it sends the line coding, so a new session starts with the old one: let the line settle
//!   before it is used. It ignores a refused line coding; Windows reports it to the program.
//! - The carrier (DCD) is reported once per open and never dropped: Linux hangs a port up that loses it.
//! - The function's protocol is 0, "no class specific protocol required" (CDC 1.2 Table 5), as the port takes no AT
//!   commands.

use core::cell::Cell;
use core::future::poll_fn;
use core::task::Poll;

use critical_section::Mutex;

use crate::control::{Handler, InResponse, OutResponse};
use crate::desc::Interfaces;
use crate::packet::PacketIn;
use crate::v4::state::WakerCell;
use crate::{RequestKind, Setup};

/// `bInterfaceClass` of the communication interface (CDC 1.2 Table 3).
pub const CLASS_COMMUNICATIONS: u8 = 0x02;
/// `bInterfaceSubClass` of the Abstract Control Model (CDC 1.2 Table 4).
pub const SUBCLASS_ACM: u8 = 0x02;
/// `bInterfaceClass` of the data interface (CDC 1.2 Table 6).
pub const CLASS_CDC_DATA: u8 = 0x0A;

/// The header functional descriptor's payload: CDC 1.10.
pub const HEADER: &[u8] = &[0x00, 0x10, 0x01];
/// The ACM functional descriptor's payload (PSTN 1.2 Table 4), `bmCapabilities`: D1, the line coding, control line
/// and serial state requests; D2, SEND_BREAK.
pub const ACM: &[u8] = &[0x02, 0x06];
/// `wMaxPacketSize` of the notification endpoint: a SERIAL_STATE of 10 bytes in one packet.
pub const NOTIFY_PACKET: u16 = 16;
/// `bInterval` of the notification endpoint in ms.
pub const NOTIFY_INTERVAL: u8 = 32;

// PSTN 1.2 Table 13
const SET_LINE_CODING: u8 = 0x20;
const GET_LINE_CODING: u8 = 0x21;
const SET_CONTROL_LINE_STATE: u8 = 0x22;
const SEND_BREAK: u8 = 0x23;

/// `wValue` of SET_CONTROL_LINE_STATE (PSTN 1.2 Table 18), D0.
const DTR: u16 = 1 << 0;
/// `wValue` of SEND_BREAK: a break until a request with 0 (PSTN 1.2 §6.3.13).
const BREAK_ON: u16 = 0xFFFF;

/// `bmRequestType` of a notification: class, interface, device to host (CDC 1.2 §6.3).
const NOTIFICATION: u8 = 0xA1;
const SERIAL_STATE: u8 = 0x20;
// the bits of SERIAL_STATE (PSTN 1.2 Table 31)
const CARRIER: u8 = 1 << 0;
const TX_CARRIER: u8 = 1 << 1;

/// An ACM [Function](crate::desc::Function), as a `const` expression: two interfaces.
///
/// `data`: the number of the bulk OUT and of the bulk IN endpoint; `notify`: that of the interrupt IN endpoint, 16
/// bytes; `max_packet`: of the bulk pair, which is single-buffered; `name`: the string of the communication interface.
#[macro_export]
macro_rules! acm_function {
    (data: $data:expr, notify: $notify:expr, max_packet: $mp:expr, name: $name:expr $(,)?) => {
        $crate::desc::Function {
            class: $crate::acm::CLASS_COMMUNICATIONS,
            subclass: $crate::acm::SUBCLASS_ACM,
            protocol: 0,
            interfaces: &[
                $crate::desc::Interface {
                    class: $crate::acm::CLASS_COMMUNICATIONS,
                    subclass: $crate::acm::SUBCLASS_ACM,
                    string: $name,
                    items: &[
                        $crate::desc::Item::Class {
                            kind: $crate::descriptor_type::CS_INTERFACE,
                            data: $crate::acm::HEADER,
                        },
                        $crate::desc::Item::CdcCallManagement,
                        $crate::desc::Item::Class {
                            kind: $crate::descriptor_type::CS_INTERFACE,
                            data: $crate::acm::ACM,
                        },
                        $crate::desc::Item::CdcUnion,
                        $crate::desc::Item::Endpoint($crate::desc::Endpoint::interrupt_in(
                            $notify,
                            $crate::acm::NOTIFY_PACKET,
                            $crate::acm::NOTIFY_INTERVAL,
                        )),
                    ],
                    ..$crate::desc::Interface::vendor()
                },
                $crate::desc::Interface {
                    class: $crate::acm::CLASS_CDC_DATA,
                    items: &[
                        $crate::desc::Item::Endpoint($crate::desc::Endpoint::bulk_in(
                            $data,
                            $mp,
                            $crate::Buffering::Single,
                        )),
                        $crate::desc::Item::Endpoint($crate::desc::Endpoint::bulk_out(
                            $data,
                            $mp,
                            $crate::Buffering::Single,
                        )),
                    ],
                    ..$crate::desc::Interface::vendor()
                },
            ],
            ..$crate::desc::Function::vendor()
        }
    };
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum StopBits {
    One,
    OneAndHalf,
    Two,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Parity {
    None,
    Odd,
    Even,
    Mark,
    Space,
}

/// What a terminal sets on the port (PSTN 1.2 Table 17).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct LineCoding {
    pub baud: u32,
    pub stop_bits: StopBits,
    pub parity: Parity,
    /// 5, 6, 7, 8 or 16.
    pub data_bits: u8,
}

impl LineCoding {
    /// 115200 8N1, before a host sets another one.
    pub const DEFAULT: LineCoding = LineCoding {
        baud: 115_200,
        stop_bits: StopBits::One,
        parity: Parity::None,
        data_bits: 8,
    };

    /// The structure of SET_LINE_CODING; `None` when it is not 7 bytes or a field holds a value the class doesn't
    /// define.
    pub const fn parse(raw: &[u8]) -> Option<Self> {
        let &[b0, b1, b2, b3, stop, parity, data_bits] = raw else {
            return None;
        };
        Some(LineCoding {
            baud: u32::from_le_bytes([b0, b1, b2, b3]),
            stop_bits: match stop {
                0 => StopBits::One,
                1 => StopBits::OneAndHalf,
                2 => StopBits::Two,
                _ => return None,
            },
            parity: match parity {
                0 => Parity::None,
                1 => Parity::Odd,
                2 => Parity::Even,
                3 => Parity::Mark,
                4 => Parity::Space,
                _ => return None,
            },
            data_bits: match data_bits {
                5..=8 | 16 => data_bits,
                _ => return None,
            },
        })
    }

    /// As GET_LINE_CODING answers it.
    pub const fn to_bytes(self) -> [u8; 7] {
        let [b0, b1, b2, b3] = self.baud.to_le_bytes();
        [
            b0,
            b1,
            b2,
            b3,
            self.stop_bits as u8,
            self.parity as u8,
            self.data_bits,
        ]
    }
}

/// The break the terminal asked for last.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Break {
    /// None, or its end.
    Off,
    /// Until [Break::Off].
    On,
    /// For this many ms.
    Ms(u16),
}

/// What the terminal asks of the port. The counters wrap; a changed one is a new event of its kind.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Status {
    /// The last line coding the port took.
    pub line: LineCoding,
    /// DTR: a program has the port open.
    pub open: bool,
    /// Times DTR rose, so a port closed and opened between two looks is seen.
    pub opens: u32,
    /// Line codings refused: not defined by the class, or not supported by the port.
    pub refused: u32,
    pub line_break: Break,
    /// SEND_BREAK requests.
    pub breaks: u32,
}

/// Receive errors for [Port::report] (PSTN 1.2 Table 31).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LineErrors(u8);

impl LineErrors {
    pub const BREAK: LineErrors = LineErrors(1 << 2);
    pub const FRAMING: LineErrors = LineErrors(1 << 4);
    pub const PARITY: LineErrors = LineErrors(1 << 5);
    pub const OVERRUN: LineErrors = LineErrors(1 << 6);
    pub const NONE: LineErrors = LineErrors(0);

    #[must_use]
    pub const fn and(self, other: LineErrors) -> LineErrors {
        LineErrors(self.0 | other.0)
    }
}

struct Shared {
    status: Mutex<Cell<Status>>,
    /// [LineErrors] the host has not been told yet.
    errors: Mutex<Cell<u8>>,
    port: WakerCell,
    notify: WakerCell,
}

impl Shared {
    fn status(&self) -> Status {
        critical_section::with(|cs| self.status.borrow(cs).get())
    }

    fn change(&self, f: impl FnOnce(&mut Status)) {
        critical_section::with(|cs| {
            let cell = self.status.borrow(cs);
            let mut s = cell.get();
            f(&mut s);
            cell.set(s);
        });
        self.port.wake();
        self.notify.wake();
    }

    fn close(&self) {
        self.change(|s| {
            s.open = false;
            s.line_break = Break::Off;
        });
    }
}

/// What the parts of the class share: a `static`.
pub struct State {
    shared: Shared,
    taken: Mutex<Cell<bool>>,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    pub const fn new() -> Self {
        State {
            shared: Shared {
                status: Mutex::new(Cell::new(Status {
                    line: LineCoding::DEFAULT,
                    open: false,
                    opens: 0,
                    refused: 0,
                    line_break: Break::Off,
                    breaks: 0,
                })),
                errors: Mutex::new(Cell::new(0)),
                port: WakerCell::new(),
                notify: WakerCell::new(),
            },
            taken: Mutex::new(Cell::new(false)),
        }
    }

    /// The parts, for the device `D` that has the ACM function. A line coding that `supported` turns down is refused
    /// and counted ([Status::refused]), and the port keeps the one it has.
    ///
    /// # Panics
    ///
    /// When called a second time.
    pub fn split<D: crate::Descriptors>(
        &'static self,
        supported: fn(&LineCoding) -> bool,
    ) -> (Control, Notify, Port) {
        let interface = const { find(&D::DEVICE) };
        let taken = critical_section::with(|cs| self.taken.borrow(cs).replace(true));
        assert!(!taken, "acm::State::split is called once");
        let shared = &self.shared;
        (
            Control {
                shared,
                interface,
                supported,
            },
            Notify { shared, interface },
            Port { shared },
        )
    }
}

/// `bInterfaceNumber` of the communication interface; fails the build unless the device has one ACM function.
const fn find(device: &crate::desc::Device) -> u8 {
    let mut found = None;
    let mut interfaces = Interfaces::new(device);
    while let Some(at) = interfaces.next() {
        if at.interface.class == CLASS_COMMUNICATIONS && at.interface.subclass == SUBCLASS_ACM {
            assert!(found.is_none(), "one acm::State serves one ACM function");
            found = Some(at.number);
        }
    }
    match found {
        Some(n) => n,
        None => panic!("the device has no ACM function (acm_function!)"),
    }
}

/// The function's part of endpoint 0, to put in the firmware's [Handler] tuple.
pub struct Control {
    shared: &'static Shared,
    interface: u8,
    supported: fn(&LineCoding) -> bool,
}

impl Control {
    fn is_ours(&self, setup: &Setup) -> bool {
        setup.kind() == RequestKind::Class
            && setup.recipient() == crate::Recipient::Interface
            && setup.index == self.interface as u16
    }
}

impl Handler for Control {
    fn reset(&mut self) {
        self.shared.close();
    }

    fn configured(&mut self, _configured: bool) {
        self.shared.close();
    }

    fn control_in(&mut self, setup: &Setup, buf: &mut [u8]) -> InResponse {
        if !self.is_ours(setup) {
            return InResponse::Unhandled;
        }
        let line = self.shared.status().line.to_bytes();
        match buf.get_mut(..line.len()) {
            Some(b) if setup.request == GET_LINE_CODING => {
                b.copy_from_slice(&line);
                InResponse::Data(line.len())
            }
            _ => InResponse::Reject,
        }
    }

    fn control_out(&mut self, setup: &Setup, data: &[u8]) -> OutResponse {
        if !self.is_ours(setup) {
            return OutResponse::Unhandled;
        }
        match setup.request {
            SET_LINE_CODING => match LineCoding::parse(data).filter(|l| (self.supported)(l)) {
                Some(line) => self.shared.change(|s| s.line = line),
                None => {
                    self.shared
                        .change(|s| s.refused = s.refused.wrapping_add(1));
                    return OutResponse::Reject;
                }
            },
            SET_CONTROL_LINE_STATE => {
                let open = setup.value & DTR != 0;
                self.shared.change(|s| {
                    if open && !s.open {
                        s.opens = s.opens.wrapping_add(1);
                    }
                    s.open = open;
                });
            }
            SEND_BREAK => self.shared.change(|s| {
                s.breaks = s.breaks.wrapping_add(1);
                s.line_break = match setup.value {
                    0 => Break::Off,
                    BREAK_ON => Break::On,
                    ms => Break::Ms(ms),
                };
            }),
            _ => return OutResponse::Reject,
        }
        OutResponse::Accept
    }
}

/// The firmware's side of the port. One task awaits [Port::changed].
pub struct Port {
    shared: &'static Shared,
}

impl Port {
    pub fn status(&self) -> Status {
        self.shared.status()
    }

    /// Completes when the status is another one than `seen`, with the new one.
    pub async fn changed(&self, seen: &Status) -> Status {
        poll_fn(|cx| {
            self.shared.port.register(cx.waker());
            let now = self.shared.status();
            if now == *seen {
                Poll::Pending
            } else {
                Poll::Ready(now)
            }
        })
        .await
    }

    /// Tells the host about receive errors. Errors reported before it has polled go out together.
    pub fn report(&self, errors: LineErrors) {
        if errors == LineErrors::NONE {
            return;
        }
        critical_section::with(|cs| {
            let e = self.shared.errors.borrow(cs);
            e.set(e.get() | errors.0);
        });
        self.shared.notify.wake();
    }
}

/// The notification endpoint's side: SERIAL_STATE with the carrier once per open, and with each receive error.
pub struct Notify {
    shared: &'static Shared,
    interface: u8,
}

impl Notify {
    /// Serves the notification endpoint of the function; one task runs it.
    pub async fn run(self, mut endpoint: impl PacketIn) -> ! {
        let mut told = 0;
        loop {
            endpoint.wait_enabled().await;
            let state = self.next(&mut told).await;
            let n = [
                NOTIFICATION,
                SERIAL_STATE,
                0,
                0,
                self.interface,
                0,
                2,
                0,
                state,
                0,
            ];
            // refused only when the host took the configuration away: the next open tells the carrier again
            let _ = endpoint.write(&n).await;
        }
    }

    /// The next state worth telling. `told` is the open whose carrier went out.
    async fn next(&self, told: &mut u32) -> u8 {
        poll_fn(|cx| {
            self.shared.notify.register(cx.waker());
            let s = self.shared.status();
            let errors = critical_section::with(|cs| self.shared.errors.borrow(cs).replace(0));
            if !s.open || (s.opens == *told && errors == 0) {
                return Poll::Pending;
            }
            *told = s.opens;
            Poll::Ready(CARRIER | TX_CARRIER | errors)
        })
        .await
    }
}

#[cfg(test)]
mod tests;

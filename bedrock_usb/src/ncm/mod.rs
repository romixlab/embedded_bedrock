//! The CDC-NCM class (feature `ncm`): a USB network interface that Linux, macOS and Windows 11 serve with their own
//! driver, as an embassy-net driver on this side.
//!
//! - [ncm_function!](crate::ncm_function) writes the function's descriptors: a communication interface with the
//!   notification endpoint, a data interface whose alternate setting 1 has the bulk pair, and the MS OS 2.0
//!   compatible ID `WINNCM`, which the Windows driver's INF matches (`USB\MS_COMP_WINNCM`).
//! - [State] is the static that holds every buffer: `RX` blocks of `NTB` bytes from the host, `TX` blocks of one
//!   frame each to it. [State::split] gives the three parts that use them: [Control] for the firmware's
//!   [Handler](crate::control::Handler) tuple, [Runner] for a task of its own, [Device] for `embassy_net::new`.
//!   Frames are read and written by the network stack in these buffers; nothing is copied besides the USB SRAM.
//!
//! ```ignore
//! const DEVICE: Device = Device {
//!     ms_os_20: Some(MsOs20 { vendor_code: 1, windows_version: WINDOWS_10, device: &[] }),
//!     functions: &[bedrock_usb::ncm_function! { data: 5, notify: 7, max_packet: 64, notify_packet: 16 }],
//!     ..Device::new(0x1209, 0x0001)
//! };
//! bedrock_usb::descriptors!(Desc = DEVICE);
//! static NET: ncm::State<2048, 2, 2> = ncm::State::new();
//!
//! let (control, runner, device) = NET.split::<Desc>(MAC, HOST_MAC);
//! // the USB task: Usb::new(driver, (control, ..)).run()
//! // the NCM task: runner.run(driver.bulk_out::<5, Single>(), driver.bulk_in::<5, Single>(), driver.interrupt_in::<7>())
//! // the network: embassy_net::new(device, config, resources, seed)
//! ```
//!
//! # What the host sends is not trusted
//!
//! A block (NTB) is checked whole, every offset and length in it, before the network stack sees any of it. A bad one
//! is dropped and counted ([Stats::rx_malformed]), and the next block is found again behind it. The end of a block
//! is known from its length too, so a host that leaves out the zero-length packet (Windows) is served.
//!
//! # Compared with embassy-usb's `cdc_ncm`
//!
//! | | here | embassy-usb 0.6 |
//! |---|---|---|
//! | datagrams taken per block | all, up to 32 | the first, one is advertised |
//! | buffers | in place, count and block size chosen | a 2 KiB block in the task, a copy into channel buffers |
//! | bad block | dropped whole, counted with the reason | skipped in part, a datagram over the MTU panics |
//! | end of a block | `wBlockLength`, a short packet or a full buffer | a short packet |
//! | `NCM1` tables (CRC) | refused, as CRC mode isn't offered | taken, the CRC stays on the frame |
//! | SetNtbInputSize | 2048, the one legal value here | any, ignored |
//! | link up | speed, then connection | connection |
//! | ending a full last packet | zero-length packet | zero-length packet |

mod control;
mod driver;
mod ntb;
mod queue;

use core::cell::Cell;

use critical_section::Mutex;

pub use control::Control;
pub use driver::{Device, Runner, RxToken, TxToken};
pub use ntb::{FRAME_MAX, FRAME_MIN, MAX_DATAGRAMS, MAX_TABLES, Malformed, TX_HEADER_LEN};

use crate::Speed;
use crate::desc::{Interfaces, Item, MsOsFeature};
use crate::v4::state::WakerCell;

/// `bInterfaceClass` of the communication interface (CDC 1.2 Table 15).
pub const CLASS_COMMUNICATIONS: u8 = 0x02;
/// `bInterfaceSubClass` of an NCM communication interface (NCM 1.0 Table 4-1).
pub const SUBCLASS_NCM: u8 = 0x0D;
/// `bInterfaceClass` of the data interface (CDC 1.2 Table 18).
pub const CLASS_CDC_DATA: u8 = 0x0A;
/// `bInterfaceProtocol` of a data interface that carries NTBs (NCM 1.0 Table 4-2).
pub const PROTOCOL_NTB: u8 = 0x01;
/// The data interface's alternate setting with the endpoints (NCM 1.0 §5.3).
const INTERFACE_DATA_ON: u8 = 1;

/// The header functional descriptor's payload: CDC 1.10.
pub const HEADER: &[u8] = &[0x00, 0x10, 0x01];
/// The NCM functional descriptor's payload (NCM 1.0 Table 5-2): `bcdNcmVersion` 1.00, `bmNetworkCapabilities` D0,
/// SetEthernetPacketFilter.
pub const NCM: &[u8] = &[0x1A, 0x00, 0x01, 0x01];
/// `bInterval` of the notification endpoint in ms, as RTL8156 and other adapters poll it.
pub const NOTIFY_INTERVAL: u8 = 32;

/// The MS OS 2.0 features of the function: the compatible ID Windows' UsbNcm.inf matches.
pub const MS_OS_FEATURES: &[MsOsFeature] = &[MsOsFeature::CompatibleId {
    id: "WINNCM",
    sub_id: "",
}];

/// The longest block the device sends (`dwNtbInMaxSize`), 2048: the least the class allows (NCM 1.0 §6.2.7), more
/// than the one frame per block it sends needs.
const NTB_IN_MAX: u16 = 2048;
/// The shortest `NTB`: `dwNtbOutMaxSize` is 2048 or more (NCM 1.0 Table 6-3).
const NTB_OUT_MIN: usize = 2048;
/// A buffer to send: the block header and one frame.
const TX_NTB_LEN: usize = TX_HEADER_LEN + FRAME_MAX;

/// An NCM [Function](crate::desc::Function), as a `const` expression: two interfaces.
///
/// `data`: the number of the bulk OUT and of the bulk IN endpoint; `notify`: that of the interrupt IN endpoint;
/// `max_packet`: of the bulk pair; `notify_packet`: 16, or 8 where USB SRAM is short, which leaves out the speed
/// notification. The bulk pair is single-buffered.
///
/// The device needs `ms_os_20` for Windows. A [device](crate::desc::MsOs20::device)-level `WINUSB` there claims the
/// whole device, so give WinUSB to the functions that need it instead.
#[macro_export]
macro_rules! ncm_function {
    (data: $data:expr, notify: $notify:expr, max_packet: $mp:expr, notify_packet: $np:expr $(,)?) => {
        $crate::desc::Function {
            class: $crate::ncm::CLASS_COMMUNICATIONS,
            subclass: $crate::ncm::SUBCLASS_NCM,
            protocol: 0,
            interfaces: &[
                $crate::desc::Interface {
                    class: $crate::ncm::CLASS_COMMUNICATIONS,
                    subclass: $crate::ncm::SUBCLASS_NCM,
                    items: &[
                        $crate::desc::Item::Class {
                            kind: $crate::descriptor_type::CS_INTERFACE,
                            data: $crate::ncm::HEADER,
                        },
                        $crate::desc::Item::CdcUnion,
                        $crate::desc::Item::CdcEthernet {
                            mac: $crate::desc::Str::Runtime,
                            max_segment: $crate::ncm::FRAME_MAX as u16,
                        },
                        $crate::desc::Item::Class {
                            kind: $crate::descriptor_type::CS_INTERFACE,
                            data: $crate::ncm::NCM,
                        },
                        $crate::desc::Item::Endpoint($crate::desc::Endpoint::interrupt_in(
                            $notify,
                            $np,
                            $crate::ncm::NOTIFY_INTERVAL,
                        )),
                    ],
                    ..$crate::desc::Interface::vendor()
                },
                $crate::desc::Interface {
                    class: $crate::ncm::CLASS_CDC_DATA,
                    protocol: $crate::ncm::PROTOCOL_NTB,
                    ..$crate::desc::Interface::vendor()
                },
                $crate::desc::Interface {
                    alt_setting: 1,
                    class: $crate::ncm::CLASS_CDC_DATA,
                    protocol: $crate::ncm::PROTOCOL_NTB,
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
            ms_os: $crate::ncm::MS_OS_FEATURES,
        }
    };
}

/// What the class counted since the start. Counters wrap.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Stats {
    /// Times the host selected the data interface's setting 1.
    pub sessions: u32,
    /// Well-formed blocks from the host and the frames in them.
    pub rx_blocks: u32,
    pub rx_frames: u32,
    /// Blocks dropped because something in them was wrong, and what it was in the last one.
    pub rx_malformed: u32,
    pub last_malformed: Option<Malformed>,
    pub tx_frames: u32,
    /// Frames not sent, or not wholly: the session ended first.
    pub tx_dropped: u32,
}

#[derive(Copy, Clone)]
struct Link {
    up: bool,
    /// Counts the changes, so a session that ended and began anew between two polls is seen as another.
    changes: u32,
}

impl Link {
    /// The session that is up.
    fn session_up(self) -> Option<u32> {
        self.up.then_some(self.changes)
    }
}

/// What the parts tell each other besides the buffers.
struct Shared {
    link: Mutex<Cell<Link>>,
    stats: Mutex<Cell<Stats>>,
    /// The task of [Runner] and the one of the network stack.
    runner: WakerCell,
    device: WakerCell,
}

impl Shared {
    fn link(&self) -> Link {
        critical_section::with(|cs| self.link.borrow(cs).get())
    }

    fn set_link(&self, up: bool) {
        critical_section::with(|cs| {
            let link = self.link.borrow(cs);
            link.set(Link {
                up,
                changes: link.get().changes.wrapping_add(1),
            });
        });
        self.runner.wake();
        self.device.wake();
    }

    fn count(&self, f: impl FnOnce(&mut Stats)) {
        critical_section::with(|cs| {
            let stats = self.stats.borrow(cs);
            let mut s = stats.get();
            f(&mut s);
            stats.set(s);
        })
    }
}

/// The numbers the device's descriptors gave the function.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Ids {
    /// `bInterfaceNumber` of the communication and of the data interface.
    communication: u8,
    data: u8,
    /// `iMACAddress`.
    mac_string: u8,
}

impl Ids {
    /// Finds the device's NCM function; fails the build when there is none or more than one, or when a block of
    /// `ntb` bytes doesn't end on a packet boundary.
    const fn find(device: &crate::desc::Device, ntb: usize) -> Self {
        let speed = if device.high_speed {
            Speed::High
        } else {
            Speed::Full
        };
        let mut found = None;
        let mut interfaces = Interfaces::new(device);
        while let Some(at) = interfaces.next() {
            let i = at.interface;
            if i.class == CLASS_COMMUNICATIONS && i.subclass == SUBCLASS_NCM {
                assert!(found.is_none(), "one ncm::State serves one NCM function");
                found = Some(Ids {
                    communication: at.number,
                    data: at.number + 1,
                    mac_string: at.mac_index,
                });
            }
            let mut k = 0;
            while found.is_some() && i.class == CLASS_CDC_DATA && k < i.items.len() {
                if let Item::Endpoint(ep) = i.items[k]
                    && i.protocol == PROTOCOL_NTB
                {
                    assert!(
                        ntb.is_multiple_of(ep.max_packet_at(speed) as usize),
                        "NTB is a multiple of the bulk endpoints' max_packet"
                    );
                }
                k += 1;
            }
        }
        match found {
            Some(ids) => ids,
            None => panic!("the device has no NCM function (ncm_function!)"),
        }
    }
}

/// Every buffer of the class, and what its parts share. A `static`, all zeros (.bss).
///
/// - `NTB`: bytes of a block from the host, 2048 or more, a multiple of the bulk endpoints' max_packet. A larger one
///   takes more frames per transfer; 2048 is enough for every host.
/// - `RX`: blocks from the host held at once. With 2 the next one arrives while the network stack reads the first.
/// - `TX`: frames waiting to be sent, 1542 bytes each.
pub struct State<const NTB: usize, const RX: usize, const TX: usize> {
    shared: Shared,
    taken: Mutex<Cell<bool>>,
    rx: queue::Queue<NTB, RX>,
    tx: queue::Queue<TX_NTB_LEN, TX>,
}

impl<const NTB: usize, const RX: usize, const TX: usize> State<NTB, RX, TX> {
    #[expect(
        clippy::new_without_default,
        reason = "a Default would build the buffers on the stack"
    )]
    pub const fn new() -> Self {
        const {
            assert!(
                NTB >= NTB_OUT_MIN && NTB <= u16::MAX as usize,
                "NTB is 2048 to 65535 bytes"
            );
        }
        State {
            shared: Shared {
                link: Mutex::new(Cell::new(Link {
                    up: false,
                    changes: 0,
                })),
                stats: Mutex::new(Cell::new(Stats {
                    sessions: 0,
                    rx_blocks: 0,
                    rx_frames: 0,
                    rx_malformed: 0,
                    last_malformed: None,
                    tx_frames: 0,
                    tx_dropped: 0,
                })),
                runner: WakerCell::new(),
                device: WakerCell::new(),
            },
            taken: Mutex::new(Cell::new(false)),
            rx: queue::Queue::new(),
            tx: queue::Queue::new(),
        }
    }

    /// The parts, for the device `D` that has the NCM function. `mac` is this end's address, `host_mac` the one the
    /// host gives its interface: two different unicast addresses, unique to the unit.
    ///
    /// # Panics
    ///
    /// When called a second time, or with addresses that are equal or not unicast.
    pub fn split<D: crate::Descriptors>(
        &'static self,
        mac: [u8; 6],
        host_mac: [u8; 6],
    ) -> (Control, Runner<NTB, RX, TX>, Device<NTB, RX, TX>) {
        let ids = const { Ids::find(&D::DEVICE, NTB) };
        assert!(
            mac != host_mac && (mac[0] | host_mac[0]) & 1 == 0,
            "the two ends need different unicast MAC addresses"
        );
        let taken = critical_section::with(|cs| self.taken.borrow(cs).replace(true));
        assert!(!taken, "ncm::State::split is called once");
        // SAFETY: once per State, by the check above
        let ((rx_in, rx_out), (tx_in, tx_out)) = unsafe { (self.rx.ends(), self.tx.ends()) };
        let shared = &self.shared;
        (
            Control {
                shared,
                ids,
                ntb_out_max: NTB as u16,
                host_mac: control::mac_string(host_mac),
            },
            Runner {
                shared,
                interface: ids.communication,
                rx: rx_in,
                tx: tx_out,
            },
            Device {
                shared,
                mac,
                rx: driver::RxSide {
                    queue: rx_out,
                    walk: None,
                },
                tx: driver::TxSide {
                    queue: tx_in,
                    sequence: 0,
                },
            },
        )
    }

    pub fn stats(&self) -> Stats {
        critical_section::with(|cs| self.shared.stats.borrow(cs).get())
    }
}

#[cfg(test)]
mod ntb_tests;
#[cfg(test)]
mod tests;

//! The two sides of the buffers: [Runner] moves blocks over the endpoints, [Device] lends the frames in them to
//! embassy-net.

use core::future::{pending, poll_fn};
use core::ops::Range;
use core::task::{Context, Poll};

use embassy_futures::join::join3;
use embassy_futures::select::select;
use embassy_futures::yield_now;
use embassy_net_driver::{Capabilities, Driver, HardwareAddress, LinkState};

use super::ntb::{self, Assembler, FRAME_MAX, Step, TX_HEADER_LEN, Walk};
use super::queue::{Consumer, Producer};
use super::{Shared, TX_NTB_LEN};
use crate::packet::{PacketIn, PacketOut};
use crate::v4::state::WakerCell;

const NOTIFY_NETWORK_CONNECTION: u8 = 0x00;
const NOTIFY_CONNECTION_SPEED_CHANGE: u8 = 0x2A;
/// `bmRequestType` of a notification: class, interface, device to host (CDC 1.2 §6.3).
const NOTIFY: u8 = 0xA1;

/// Completes when `ready` gives a value; asks again after every wake of `waker`.
async fn wait<T>(waker: &WakerCell, mut ready: impl FnMut() -> Option<T>) -> T {
    poll_fn(|cx| {
        waker.register(cx.waker());
        ready().map_or(Poll::Pending, Poll::Ready)
    })
    .await
}

/// Moves blocks between the endpoints and the buffers; one task runs it.
pub struct Runner<const NTB: usize, const RX: usize, const TX: usize> {
    pub(super) shared: &'static Shared,
    /// `bInterfaceNumber` of the communication interface, which notifications name.
    pub(super) interface: u8,
    pub(super) rx: Producer<NTB, RX>,
    pub(super) tx: Consumer<TX_NTB_LEN, TX>,
}

impl<const NTB: usize, const RX: usize, const TX: usize> Runner<NTB, RX, TX> {
    /// Serves the function's endpoints for as long as the firmware runs, over every reset and reconfiguration.
    pub async fn run(
        mut self,
        mut out: impl PacketOut,
        mut inp: impl PacketIn,
        mut notify: impl PacketIn,
    ) -> ! {
        let shared = self.shared;
        loop {
            let session = wait(&shared.runner, || shared.link().session_up()).await;
            // frames queued for the last session answer a host that is gone
            while self.tx.buffer().is_some() {
                self.tx.release();
                shared.count(|s| s.tx_dropped = s.tx_dropped.wrapping_add(1));
            }
            shared.device.wake();
            shared.count(|s| s.sessions = s.sessions.wrapping_add(1));
            let bit_rate = bit_rate(&inp);
            select(
                wait(&shared.runner, || {
                    (shared.link().session_up() != Some(session)).then_some(())
                }),
                join3(
                    receive(shared, &mut self.rx, &mut out),
                    transmit(shared, &mut self.tx, &mut inp),
                    announce(self.interface, bit_rate, &mut notify),
                ),
            )
            .await;
        }
    }
}

async fn receive<const NTB: usize, const RX: usize>(
    shared: &Shared,
    rx: &mut Producer<NTB, RX>,
    out: &mut impl PacketOut,
) {
    let mut blocks = Assembler::new(out.max_packet() as usize, NTB);
    loop {
        out.wait_enabled().await;
        blocks.restart();
        loop {
            let Some(buf) = rx.buffer() else {
                // the endpoint NAKs meanwhile: the host waits, nothing is lost
                wait(&shared.runner, || rx.has_free().then_some(())).await;
                continue;
            };
            let Ok(len) = out.read(blocks.space(buf)).await else {
                break;
            };
            let checked = match blocks.packet(buf, len) {
                Step::More => continue,
                Step::Block(len) => {
                    ntb::check(buf.get(..len).unwrap_or_default()).map(|n| (len, n))
                }
                Step::Bad(why) => Err(why),
            };
            match checked {
                Ok((len, frames)) => {
                    shared.count(|s| {
                        s.rx_blocks = s.rx_blocks.wrapping_add(1);
                        s.rx_frames = s.rx_frames.wrapping_add(frames as u32);
                    });
                    if frames > 0 {
                        rx.commit(len);
                        shared.device.wake();
                    }
                }
                Err(why) => shared.count(|s| {
                    s.rx_malformed = s.rx_malformed.wrapping_add(1);
                    s.last_malformed = Some(why);
                }),
            }
        }
        // the endpoint was disabled; lets the USB task go on if it is enabled again already
        yield_now().await;
    }
}

async fn transmit<const TX: usize>(
    shared: &Shared,
    tx: &mut Consumer<TX_NTB_LEN, TX>,
    inp: &mut impl PacketIn,
) {
    loop {
        inp.wait_enabled().await;
        loop {
            let Some(block) = tx.buffer() else {
                wait(&shared.runner, || tx.buffer().is_some().then_some(())).await;
                continue;
            };
            let sent = send(inp, block).await;
            tx.release();
            shared.device.wake();
            shared.count(|s| match sent {
                Ok(()) => s.tx_frames = s.tx_frames.wrapping_add(1),
                Err(_) => s.tx_dropped = s.tx_dropped.wrapping_add(1),
            });
            if sent.is_err() {
                break;
            }
        }
        yield_now().await;
    }
}

/// Sends `data` as one transfer: packets, and a zero-length one when the last is full.
async fn send<E: PacketIn>(ep: &mut E, data: &[u8]) -> Result<(), E::Error> {
    let max_packet = ep.max_packet() as usize;
    for packet in data.chunks(max_packet) {
        ep.write(packet).await?;
    }
    if data.len().is_multiple_of(max_packet) {
        ep.write(&[]).await?;
    }
    Ok(())
}

/// The bus's bit rate, from the one packet size a bulk endpoint has at high speed (USB 2.0 §5.8.3).
fn bit_rate(bulk: &impl PacketIn) -> u32 {
    if bulk.max_packet() == 512 {
        480_000_000
    } else {
        12_000_000
    }
}

/// Tells the host the link is up, speed first (NCM 1.0 §7.1), and leaves it at that for the session.
async fn announce(interface: u8, bit_rate: u32, notify: &mut impl PacketIn) {
    let speed = bit_rate.to_le_bytes();
    let mut speed_change = [0; 16];
    speed_change[..8].copy_from_slice(&[
        NOTIFY,
        NOTIFY_CONNECTION_SPEED_CHANGE,
        0,
        0,
        interface,
        0,
        8,
        0,
    ]);
    speed_change[8..12].copy_from_slice(&speed);
    speed_change[12..].copy_from_slice(&speed);
    let connected = [NOTIFY, NOTIFY_NETWORK_CONNECTION, 1, 0, interface, 0, 0, 0];
    loop {
        notify.wait_enabled().await;
        // split over two packets the speed would be misread: Windows' driver takes each packet for a notification
        let speed_fits = notify.max_packet() as usize >= speed_change.len();
        if (!speed_fits || notify.write(&speed_change).await.is_ok())
            && notify.write(&connected).await.is_ok()
        {
            pending::<()>().await;
        }
        yield_now().await;
    }
}

/// The network interface, for `embassy_net::new`.
pub struct Device<const NTB: usize, const RX: usize, const TX: usize> {
    pub(super) shared: &'static Shared,
    pub(super) mac: [u8; 6],
    pub(super) rx: RxSide<NTB, RX>,
    pub(super) tx: TxSide<TX>,
}

pub(super) struct RxSide<const NTB: usize, const RX: usize> {
    pub(super) queue: Consumer<NTB, RX>,
    /// How far the oldest block is read; `None` when it hasn't been started.
    pub(super) walk: Option<Walk>,
}

pub(super) struct TxSide<const TX: usize> {
    pub(super) queue: Producer<TX_NTB_LEN, TX>,
    /// `wSequence` of the next block.
    pub(super) sequence: u16,
}

impl<const NTB: usize, const RX: usize> RxSide<NTB, RX> {
    /// The next frame's place in the oldest block and the walk after it. Frees the blocks that are read.
    fn peek(&mut self, shared: &Shared) -> Option<(Range<usize>, Walk)> {
        loop {
            let block = self.queue.buffer()?;
            let walk = self.walk.map_or_else(|| Walk::new(block), Ok);
            // the block was checked before it was queued; an error here means a frame that overlaps the tables was
            // written to by the network stack, and ends the block
            if let Ok(mut walk) = walk
                && let Ok(Some(frame)) = walk.next(block)
            {
                return Some((frame, walk));
            }
            self.walk = None;
            self.queue.release();
            shared.runner.wake();
        }
    }
}

impl<const NTB: usize, const RX: usize, const TX: usize> Driver for Device<NTB, RX, TX> {
    type RxToken<'a> = RxToken<'a, NTB, RX>;
    type TxToken<'a> = TxToken<'a, TX>;

    fn receive(&mut self, cx: &mut Context) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        self.shared.device.register(cx.waker());
        if !self.tx.queue.has_free() {
            return None;
        }
        let (frame, after) = self.rx.peek(self.shared)?;
        Some((
            RxToken {
                shared: self.shared,
                side: &mut self.rx,
                frame,
                after,
            },
            TxToken {
                shared: self.shared,
                side: &mut self.tx,
            },
        ))
    }

    fn transmit(&mut self, cx: &mut Context) -> Option<Self::TxToken<'_>> {
        self.shared.device.register(cx.waker());
        self.tx.queue.has_free().then_some(TxToken {
            shared: self.shared,
            side: &mut self.tx,
        })
    }

    fn link_state(&mut self, cx: &mut Context) -> LinkState {
        self.shared.device.register(cx.waker());
        match self.shared.link().session_up() {
            Some(_) => LinkState::Up,
            None => LinkState::Down,
        }
    }

    fn capabilities(&self) -> Capabilities {
        let mut c = Capabilities::default();
        c.max_transmission_unit = FRAME_MAX;
        c
    }

    fn hardware_address(&self) -> HardwareAddress {
        HardwareAddress::Ethernet(self.mac)
    }
}

/// One received frame, in the block it came in.
pub struct RxToken<'a, const NTB: usize, const RX: usize> {
    shared: &'static Shared,
    side: &'a mut RxSide<NTB, RX>,
    frame: Range<usize>,
    after: Walk,
}

impl<const NTB: usize, const RX: usize> embassy_net_driver::RxToken for RxToken<'_, NTB, RX> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, f: F) -> R {
        let block = self.side.queue.buffer().unwrap_or_default();
        let r = f(block.get_mut(self.frame).unwrap_or_default());
        self.side.walk = Some(self.after);
        // frees the block now if this was its last frame
        self.side.peek(self.shared);
        r
    }
}

/// Room for one frame to send.
pub struct TxToken<'a, const TX: usize> {
    shared: &'static Shared,
    side: &'a mut TxSide<TX>,
}

impl<const TX: usize> embassy_net_driver::TxToken for TxToken<'_, TX> {
    /// Panics on a frame longer than the interface's MTU, which the network stack never makes.
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        assert!(len <= FRAME_MAX, "a frame is longer than the MTU");
        let Some(block) = self.side.queue.buffer() else {
            unreachable!("a TxToken is only given out with a free buffer");
        };
        let (header, frame) = block.split_at_mut(TX_HEADER_LEN);
        let r = f(&mut frame[..len]);
        if let Some(header) = header.first_chunk_mut() {
            let total = ntb::write_header(header, self.side.sequence, len as u16);
            self.side.sequence = self.side.sequence.wrapping_add(1);
            self.side.queue.commit(total);
            self.shared.runner.wake();
        }
        r
    }
}

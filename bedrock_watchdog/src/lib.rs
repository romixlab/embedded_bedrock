#![cfg_attr(not(test), no_std)]
//! The hardware watchdog of a bedrock firmware and the rule for feeding it (ROB-17).
//!
//! - Every work loop that must not stall owns a [Heartbeat] (a `static`) and calls [Heartbeat::beat] once per pass.
//! - One feeder in thread mode, never an interrupt, calls [decide] every [Rule::feed_every]. It feeds the hardware
//!   on [Decision::Feed] only: when every heart beat since the last call and the firmware wants to go on.
//! - A loop that stalls for about [Rule::timeout] resets the chip. A loop that is late once only skips one feed:
//!   the timeout lasts at least [FEEDS_PER_TIMEOUT_MIN] feeds.
//! - [Decision::Stop] ends the feeding for good when the firmware asks, and the watchdog resets the chip within
//!   [Rule::timeout].
//!
//! A watchdog reset is an abnormal reset in `bedrock_crash`'s `RescuePolicy`: hangs in a row end in the ROM
//! bootloader, like crashes.
//!
//! Feature `rp235x`: [rp235x::Watchdog], the RP2350 watchdog started before the clocks.

#[cfg(feature = "rp235x")]
pub mod rp235x;
#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicU8, Ordering};
use core::time::Duration;

/// [Heartbeat] states.
const SILENT: u8 = 0;
const BEAT: u8 = 1;
const WAITING: u8 = 2;

/// Proof of life of one work loop: beaten by the loop, checked and cleared by the feeder.
///
/// A loop that waits on something outside the firmware's control (a USB host that has not configured the device or
/// suspended it) says so with [waiting](Self::waiting): the heart counts as alive until the next [beat](Self::beat).
/// Only such waits: a wait on the firmware's own work must stay a stall.
pub struct Heartbeat {
    state: AtomicU8,
}

impl Heartbeat {
    /// A heart that has not beaten yet.
    pub const fn new() -> Self {
        Self {
            state: AtomicU8::new(SILENT),
        }
    }

    /// The loop made one pass. Cheap: one store.
    pub fn beat(&self) {
        self.state.store(BEAT, Ordering::Relaxed);
    }

    /// The loop waits on the outside from now until its next [beat](Self::beat): alive however long that takes.
    pub fn waiting(&self) {
        self.state.store(WAITING, Ordering::Relaxed);
    }

    /// Whether the heart beat or waits since the last call; a beat is cleared, a wait goes on. Read and clear in one
    /// critical section, so a beat in between is never lost.
    fn take(&self) -> bool {
        critical_section::with(|_| match self.state.load(Ordering::Relaxed) {
            BEAT => {
                self.state.store(SILENT, Ordering::Relaxed);
                true
            }
            WAITING => true,
            _ => false,
        })
    }
}

impl Default for Heartbeat {
    fn default() -> Self {
        Self::new()
    }
}

/// The watchdog's timeout and the feeder's period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// Time without a feed after which the watchdog resets the chip.
    pub timeout: Duration,
    /// Period of the feeder's [decide] calls.
    pub feed_every: Duration,
}

/// Feeds a timeout lasts at least: one late heart skips one feed and the next feed still comes in time.
pub const FEEDS_PER_TIMEOUT_MIN: u32 = 3;

impl Rule {
    /// A rule with `timeout` and `feed_every`.
    ///
    /// # Panics
    ///
    /// When `timeout` is shorter than [FEEDS_PER_TIMEOUT_MIN] feeds; in a `const` the build fails instead.
    pub const fn new(timeout: Duration, feed_every: Duration) -> Self {
        assert!(
            timeout.as_micros() >= feed_every.as_micros() * FEEDS_PER_TIMEOUT_MIN as u128,
            "the watchdog timeout must last at least FEEDS_PER_TIMEOUT_MIN feeds"
        );
        assert!(
            feed_every.as_micros() > 0,
            "the feed period must not be zero"
        );
        Self {
            timeout,
            feed_every,
        }
    }
}

/// What the feeder does this period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Decision {
    /// Every heart beat: feed the hardware.
    Feed,
    /// The heart at this index in the feeder's list did not beat this period: no feed now. The watchdog resets
    /// the chip unless every heart beats again before the timeout.
    Skip(usize),
    /// The firmware asked to stop (`go_on` false: an image that has to prove itself and did not): no feed from
    /// now on, the watchdog resets the chip within the timeout.
    Stop,
}

/// The feeder's check, every [Rule::feed_every]: [Decision::Feed] when `go_on` and every heart beat since the last
/// call. Clears every heart, also after a miss, so each period is judged on its own beats; the first silent heart
/// in `hearts` is named.
pub fn decide(hearts: &[&Heartbeat], go_on: bool) -> Decision {
    let mut silent = None;
    for (i, heart) in hearts.iter().enumerate() {
        if !heart.take() && silent.is_none() {
            silent = Some(i);
        }
    }
    match (go_on, silent) {
        (false, _) => Decision::Stop,
        (true, Some(i)) => Decision::Skip(i),
        (true, None) => Decision::Feed,
    }
}

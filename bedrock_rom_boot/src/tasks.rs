//! The reboot task and the healthy watch on embassy-time (feature `embassy` with a chip family).

use crate::Reboot;
use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer};

/// Set by [request_reboot]: [reboot_when_asked] resets into it.
static REBOOT: Signal<CriticalSectionRawMutex, Reboot> = Signal::new();

/// Time for the reply to `device.boot.reboot` to leave before the reset.
pub const REPLY_MS: u64 = 50;

/// Asks [reboot_when_asked] to reset into `into`, [REPLY_MS] from now: what `device.boot.reboot` does, so its
/// reply goes out first.
pub fn request_reboot(into: Reboot) {
    REBOOT.signal(into);
}

/// The body of a reboot task: waits for [request_reboot], gives the reply [REPLY_MS], then resets.
pub async fn reboot_when_asked() -> ! {
    let into = REBOOT.wait().await;
    Timer::after_millis(REPLY_MS).await;
    crate::reboot(into)
}

/// Set by [usb_configured].
static USB_CONFIGURED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// USB is configured: this boot is healthy ([healthy_watch]).
pub fn usb_configured() {
    USB_CONFIGURED.signal(());
}

/// Why [healthy_watch] marked the boot healthy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Healthy {
    /// [usb_configured] was called.
    UsbConfigured,
    /// The firmware ran `after` without a crash.
    UpLongEnough,
}

/// The body of a task that marks the boot healthy once USB is configured ([usb_configured]) or the firmware has
/// run `after` (a board that only charges never sees a USB host). A firmware that crashes later than that, or
/// after its USB was configured, is not caught: the host can still reach `device.boot` then. Portwright takes 10 s.
pub async fn healthy_watch(after: Duration) -> Healthy {
    let why = match select(USB_CONFIGURED.wait(), Timer::after(after)).await {
        Either::First(()) => Healthy::UsbConfigured,
        Either::Second(()) => Healthy::UpLongEnough,
    };
    crate::mark_healthy();
    why
}

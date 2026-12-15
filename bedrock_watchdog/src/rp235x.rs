//! The RP2350 watchdog (RP2350 datasheet 12.9), started first thing in `main`, before the clocks.
//!
//! The watchdog counts down a 24-bit LOAD in ticks of the tick generator (datasheet 8.5), which divides `clk_ref`.
//! Before the clocks are set up `clk_ref` comes from the ROSC, 4.6 to 24.0 MHz (datasheet 8.3: "4.6 MHz to 19.6
//! MHz without randomisation and 4.6 MHz to 24.0 MHz with randomisation"): [Watchdog::start] divides it by
//! [EARLY_TICK_CYCLES], so an early tick lasts 1 to 5.2 us and the early timeout is 1 to 5.2 times the one asked
//! for. Once the clocks run from the 12 MHz crystal (embassy-rp's init sets the watchdog tick to 12
//! cycles), a tick is 1 us and the timeout is exact.
//!
//! The watchdog resets everything but the oscillators (`PSM.WDSEL`, as the Pico SDK's `watchdog_enable` does) and
//! pauses while a core is halted by a debugger or the debugger accesses the bus. Its count and `REASON.TIMER`
//! tell the next boot what happened; RAM keeps its contents.

use core::time::Duration;

/// TICKS.WATCHDOG_CTRL (datasheet 8.5.2): bit 0 ENABLE, bit 1 RUNNING.
const TICKS_WATCHDOG_CTRL: usize = 0x4010_8030;
/// TICKS.WATCHDOG_CYCLES: `clk_ref` cycles per tick.
const TICKS_WATCHDOG_CYCLES: usize = 0x4010_8034;
const TICKS_ENABLE: u32 = 1 << 0;
const TICKS_RUNNING: u32 = 1 << 1;

/// WATCHDOG.CTRL (datasheet 12.9.7).
const WATCHDOG_CTRL: usize = 0x400d_8000;
/// WATCHDOG.LOAD: the count to start from, written to feed.
const WATCHDOG_LOAD: usize = 0x400d_8004;
const CTRL_ENABLE: u32 = 1 << 30;
const CTRL_PAUSE_DBG1: u32 = 1 << 26;
const CTRL_PAUSE_DBG0: u32 = 1 << 25;
const CTRL_PAUSE_JTAG: u32 = 1 << 24;

/// PSM.WDSEL (datasheet 7.4.4): what the watchdog resets.
const PSM_WDSEL: usize = 0x4001_8008;
/// Every block but ROSC (bit 2) and XOSC (bit 3), PROC1 (bit 24) down to PROC_COLD (bit 0).
const WDSEL_ALL_BUT_OSCILLATORS: u32 = 0x01FF_FFFF & !(1 << 2) & !(1 << 3);

/// Highest count of the 24-bit LOAD.
pub const LOAD_MAX: u32 = 0x00FF_FFFF;
/// Longest timeout: [LOAD_MAX] ticks of 1 us, 16.7 s.
pub const TIMEOUT_MAX: Duration = Duration::from_micros(LOAD_MAX as u64);
/// `clk_ref` cycles per tick before the clocks are set up: `clk_ref` runs at 24 MHz at most (datasheet 8.3), so a
/// tick lasts at least 1 us and the watchdog never fires before the timeout it was given.
pub const EARLY_TICK_CYCLES: u32 = 24;
/// Polls of TICKS.WATCHDOG_CTRL.RUNNING after the stop: the generator stops within a tick.
const STOP_POLLS_MAX: u32 = 1000;

fn read(addr: usize) -> u32 {
    // SAFETY: the addresses of this module are readable registers of the RP2350
    unsafe { (addr as *const u32).read_volatile() }
}

fn write(addr: usize, value: u32) {
    // SAFETY: the addresses of this module are the watchdog's own registers; the values are checked by the callers
    unsafe { (addr as *mut u32).write_volatile(value) }
}

/// The count for `timeout` in ticks of 1 us.
///
/// # Panics
///
/// When `timeout` is longer than [TIMEOUT_MAX] or shorter than 1 us; in a `const` the build fails instead.
pub const fn load(timeout: Duration) -> u32 {
    let us = timeout.as_micros();
    assert!(
        us <= LOAD_MAX as u128,
        "the RP2350 watchdog counts 16.7 s at most"
    );
    assert!(us > 0, "a watchdog timeout of zero resets at once");
    us as u32
}

/// The running watchdog: one owner, the feeder.
pub struct Watchdog {
    load: u32,
}

impl Watchdog {
    /// Starts the watchdog with `timeout`, first thing in `main`, before the clocks: stops the tick generator,
    /// sets [EARLY_TICK_CYCLES] and starts it again (datasheet 8.5.1: "Before changing the cycle count, always stop
    /// the tick generator"), then sets what a timeout resets, the pauses for the debugger and the count. Call it
    /// once; a second call restarts the count.
    ///
    /// # Panics
    ///
    /// As [load].
    pub fn start(timeout: Duration) -> Self {
        let load = load(timeout);
        write(
            WATCHDOG_CTRL,
            CTRL_PAUSE_DBG0 | CTRL_PAUSE_DBG1 | CTRL_PAUSE_JTAG,
        );
        write(TICKS_WATCHDOG_CTRL, 0);
        for _ in 0..STOP_POLLS_MAX {
            if read(TICKS_WATCHDOG_CTRL) & TICKS_RUNNING == 0 {
                break;
            }
        }
        write(TICKS_WATCHDOG_CYCLES, EARLY_TICK_CYCLES);
        write(TICKS_WATCHDOG_CTRL, TICKS_ENABLE);
        write(PSM_WDSEL, WDSEL_ALL_BUT_OSCILLATORS);
        write(WATCHDOG_LOAD, load);
        write(
            WATCHDOG_CTRL,
            CTRL_ENABLE | CTRL_PAUSE_DBG0 | CTRL_PAUSE_DBG1 | CTRL_PAUSE_JTAG,
        );
        Self { load }
    }

    /// Feeds the watchdog: the count starts again from the timeout. Only on [Decision::Feed](crate::Decision).
    pub fn feed(&mut self) {
        write(WATCHDOG_LOAD, self.load);
    }
}

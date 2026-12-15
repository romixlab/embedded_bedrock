//! The RP2350 runtime (feature `rp235x`): the reboots into BOOTSEL and the firmware, the boot-loop rescue and the
//! healthy mark of `bedrock_crash`'s [RescuePolicy](bedrock_crash::RescuePolicy).
//!
//! ```ignore
//! #[entry]
//! fn main() -> ! {
//!     let mut dog = bedrock_watchdog::rp235x::Watchdog::start(TIMEOUT);
//!     let last = bedrock_crash::boot(cause, build_id);
//!     if POLICY.rescue_due(&last.view()) {
//!         bedrock_rom_boot::rescue(); // BOOTSEL, before clocks and USB
//!     }
//!     let p = embassy_rp::init(config);
//!     // ... a task runs bedrock_rom_boot::reboot_when_asked(), one bedrock_rom_boot::healthy_watch(..)
//! }
//! ```
//!
//! BOOTSEL erases SRAM (datasheet 5.2.2), the crash record with it; the watchdog scratch registers survive the ROM's
//! reboots. So a reboot into BOOTSEL writes [bedrock_crash::rp::UPDATE_PENDING] into the scratch register
//! `bedrock_crash::rp` reads, and the next firmware reports `Updated`.

use crate::Reboot;
use crate::rp::{
    Bootsel, REBOOT_DELAY, REBOOT_NO_RETURN_ON_SUCCESS, REBOOT_TYPE_BOOTSEL, ROM_MAGIC,
    RT_FLAG_FUNC_ARM_SEC, frce_off_for_reboot, rom_code,
};
use cortex_m::peripheral::SCB;

/// WATCHDOG.SCRATCH0, the first of the eight scratch registers (datasheet 12.9.7).
const WATCHDOG_SCRATCH0: usize = 0x400d_800c;
/// PSM.FRCE_OFF (datasheet 7.4.4).
const PSM_FRCE_OFF: usize = 0x4001_8004;
/// ROM address of the magic, [ROM_MAGIC] (datasheet 5.4.1, table 464).
const ROM_MAGIC_ADDR: usize = 0x0000_0010;
/// ROM address of the 16-bit pointer to `rom_table_lookup` (datasheet 5.4.1, table 464).
const ROM_TABLE_LOOKUP_ADDR: usize = 0x0000_0016;

type RomTableLookup = unsafe extern "C" fn(code: u32, mask: u32) -> usize;
type RomReboot = unsafe extern "C" fn(flags: u32, delay_ms: u32, p0: u32, p1: u32) -> i32;

/// The ROM function with `code` for the Arm Secure state, when the ROM has the fixed table and the function.
fn rom_function(code: [u8; 2]) -> Option<usize> {
    let magic = ROM_MAGIC_ADDR as *const u8;
    // SAFETY: the boot ROM is mapped at 0 and readable from the Secure state
    let found = unsafe {
        [
            magic.read_volatile(),
            magic.add(1).read_volatile(),
            magic.add(2).read_volatile(),
        ]
    };
    if found != ROM_MAGIC {
        return None;
    }
    // SAFETY: as above; the magic says the pointer is valid
    let lookup = unsafe { (ROM_TABLE_LOOKUP_ADDR as *const u16).read_volatile() } as usize;
    // SAFETY: `rom_table_lookup` of the ROM, with the C ABI the datasheet gives
    let lookup: RomTableLookup = unsafe { core::mem::transmute::<usize, RomTableLookup>(lookup) };
    // SAFETY: a lookup only reads the ROM's table
    let function = unsafe { lookup(rom_code(code), RT_FLAG_FUNC_ARM_SEC) };
    (function != 0).then_some(function)
}

/// The ROM's `reboot` (datasheet 5.4.8.24) with `flags`, `p0` and `p1`, after [REBOOT_DELAY]. Clears PSM.FRCE_OFF
/// but for PROC1 first (RP2350-E19). Returns when the ROM refused: its error code, or 0 without the function.
fn rom_reboot(flags: u32, p0: u32, p1: u32) -> i32 {
    let frce_off = PSM_FRCE_OFF as *mut u32;
    // SAFETY: PSM.FRCE_OFF; releasing a forced reset is harmless right before the reboot
    unsafe { frce_off.write_volatile(frce_off_for_reboot(frce_off.read_volatile())) };
    let Some(reboot) = rom_function(*b"RB") else {
        return 0;
    };
    // SAFETY: the ROM's `reboot`, with the C ABI the datasheet gives
    let reboot: RomReboot = unsafe { core::mem::transmute::<usize, RomReboot>(reboot) };
    // SAFETY: the parameters as the datasheet gives them
    unsafe { reboot(flags, REBOOT_DELAY.as_millis() as u32, p0, p1) }
}

/// Writes watchdog scratch register `index` (0 to 3 are the firmware's; the ROM's reboots take 2 to 7).
fn write_scratch(index: usize, value: u32) {
    debug_assert!(index < 2, "scratch 2 to 7 belong to the ROM's reboots");
    // SAFETY: a watchdog scratch register, plain memory for software
    unsafe { ((WATCHDOG_SCRATCH0 + 4 * index) as *mut u32).write_volatile(value) };
}

/// Resets into BOOTSEL with what `bootsel` offers; the next firmware reports `Updated`. Falls back to a plain reset
/// when the ROM refuses.
pub fn reboot_into_bootsel(bootsel: Bootsel) -> ! {
    write_scratch(
        bedrock_crash::rp::CHIP_RESET_SCRATCH,
        bedrock_crash::rp::UPDATE_PENDING,
    );
    rom_reboot(
        REBOOT_TYPE_BOOTSEL | REBOOT_NO_RETURN_ON_SUCCESS,
        bootsel.p0(),
        0,
    );
    SCB::sys_reset()
}

/// Resets into the firmware or into BOOTSEL (mass storage and PICOBOOT) now. A reply that should leave first needs
/// its time (`reboot_when_asked` with feature `embassy` waits for it).
pub fn reboot(into: Reboot) -> ! {
    match into {
        Reboot::App => SCB::sys_reset(),
        Reboot::Rom => reboot_into_bootsel(Bootsel::default()),
    }
}

/// The rescue after a run of abnormal resets ([RescuePolicy::rescue_due](bedrock_crash::RescuePolicy::rescue_due)):
/// the runs start over, then BOOTSEL, before the clocks and USB. Works from the reset state.
pub fn rescue() -> ! {
    bedrock_crash::start_over();
    reboot_into_bootsel(Bootsel::default())
}

/// This boot is healthy: the run of abnormal resets ends ([bedrock_crash::mark_healthy]).
pub fn mark_healthy() {
    bedrock_crash::mark_healthy();
}

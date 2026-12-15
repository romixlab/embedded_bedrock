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
    Bootsel, KEY_READS, MatrixKey, REBOOT_DELAY, REBOOT_NO_RETURN_ON_SUCCESS, REBOOT_TYPE_BOOTSEL,
    ROM_MAGIC, RT_FLAG_FUNC_ARM_SEC, frce_off_for_reboot, key_held_after, key_settle_cycles,
    pad_for_column, pad_for_row, rom_code,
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

/// RESETS.RESET, its atomic clear alias, and RESET_DONE (datasheet 7.5.3, 2.1.3).
const RESETS_RESET_CLR: usize = 0x4002_0000 + 0x3000;
const RESETS_RESET_DONE: usize = 0x4002_0008;
/// RESETS bits of IO_BANK0 and PADS_BANK0
const RESETS_GPIO_BANKS: u32 = 1 << 6 | 1 << 9;
/// IO_BANK0 GPIO0_CTRL; GPIOn_CTRL is 8 bytes further per GPIO (datasheet 9.11.1).
const IO_BANK0_GPIO0_CTRL: usize = 0x4002_8004;
/// PADS_BANK0 GPIO0; GPIOn is 4 bytes further per GPIO (datasheet 9.11.3).
const PADS_BANK0_GPIO0: usize = 0x4003_8004;
/// IO_BANK0 function select of a pin SIO drives
const FUNCSEL_SIO: u32 = 5;
/// SIO GPIO_IN, GPIO_OUT_CLR, GPIO_OE_SET, GPIO_OE_CLR of GPIO 0 to 31, the next word's of 32 to 47 at +4
/// (datasheet 3.1.11).
const SIO_GPIO_IN: usize = 0xd000_0004;
const SIO_GPIO_OUT_CLR: usize = 0xd000_0020;
const SIO_GPIO_OE_SET: usize = 0xd000_0038;
const SIO_GPIO_OE_CLR: usize = 0xd000_0040;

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

/// A pin's SIO register of `base` (GPIO 0 to 31) and its bit: GPIO 32 to 47 are in the next word.
fn sio_reg(base: usize, gpio: u8) -> (*mut u32, u32) {
    (
        (base + 4 * (gpio as usize / 32)) as *mut u32,
        1 << (gpio % 32),
    )
}

/// The key is held now: its row driven low, its column read [KEY_READS] times through the pull-up ([keys_held]
/// with one key).
pub fn key_held(key: MatrixKey) -> bool {
    let [held] = keys_held([key]);
    held
}

/// Which of `keys` are held now, in one early read: takes the GPIO banks out of reset when the ROM left them there,
/// then reads each key in turn, its row driven low and its column read [KEY_READS] times through the pull-up, and
/// leaves its two pins as it found them before the next. Works from the reset state, before the clocks; at most
/// about 25 ms a key on the ring oscillator.
pub fn keys_held<const N: usize>(keys: [MatrixKey; N]) -> [bool; N] {
    let reset_clr = RESETS_RESET_CLR as *mut u32;
    let reset_done = RESETS_RESET_DONE as *const u32;
    // SAFETY: RESETS' clear alias and RESET_DONE; taking IO_BANK0 and PADS_BANK0 out of reset changes no pin
    unsafe {
        reset_clr.write_volatile(RESETS_GPIO_BANKS);
        while reset_done.read_volatile() & RESETS_GPIO_BANKS != RESETS_GPIO_BANKS {}
    }
    keys.map(read_key)
}

/// One key of [keys_held], with the GPIO banks out of reset.
fn read_key(key: MatrixKey) -> bool {
    let row_ctrl = (IO_BANK0_GPIO0_CTRL + 8 * key.row as usize) as *mut u32;
    let column_ctrl = (IO_BANK0_GPIO0_CTRL + 8 * key.column as usize) as *mut u32;
    let row_pad = (PADS_BANK0_GPIO0 + 4 * key.row as usize) as *mut u32;
    let column_pad = (PADS_BANK0_GPIO0 + 4 * key.column as usize) as *mut u32;
    let (out_clr, row_bit) = sio_reg(SIO_GPIO_OUT_CLR, key.row);
    let (oe_set, _) = sio_reg(SIO_GPIO_OE_SET, key.row);
    let (oe_clr, _) = sio_reg(SIO_GPIO_OE_CLR, key.row);
    let (gpio_in, column_bit) = sio_reg(SIO_GPIO_IN, key.column);
    // SAFETY: IO_BANK0, PADS_BANK0 and SIO registers of the key's two pins (MatrixKey::new checked them); the
    // caller runs before anything else uses them
    unsafe {
        let found = [
            row_ctrl.read_volatile(),
            column_ctrl.read_volatile(),
            row_pad.read_volatile(),
            column_pad.read_volatile(),
        ];
        column_pad.write_volatile(pad_for_column(found[3]));
        column_ctrl.write_volatile(FUNCSEL_SIO);
        out_clr.write_volatile(row_bit);
        oe_set.write_volatile(row_bit);
        row_ctrl.write_volatile(FUNCSEL_SIO);
        row_pad.write_volatile(pad_for_row(found[2]));

        let mut lows = 0;
        for _ in 0..KEY_READS {
            cortex_m::asm::delay(key_settle_cycles());
            if gpio_in.read_volatile() & column_bit == 0 {
                lows += 1;
            }
        }

        row_pad.write_volatile(found[2]);
        oe_clr.write_volatile(row_bit);
        row_ctrl.write_volatile(found[0]);
        column_ctrl.write_volatile(found[1]);
        column_pad.write_volatile(found[3]);
        key_held_after(lows, KEY_READS)
    }
}

/// BOOTSEL when `key` is held now ([key_held]); returns otherwise. Call it first thing after reset, before the
/// clocks and USB, so a firmware that fails anywhere later still gets to BOOTSEL.
pub fn bootsel_if_key_held(key: MatrixKey) {
    if key_held(key) {
        reboot_into_bootsel(Bootsel::default());
    }
}

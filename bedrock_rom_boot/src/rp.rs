//! The RP2350 boot ROM's reboots (datasheet 5.4.8.24 `reboot`), as values: the codes, flags and parameters the
//! family runtime ([rp_rt](crate)) passes to the ROM, host-tested.
//!
//! Errata (RP2350 datasheet, appendix D) this follows:
//!
//! - RP2350-E30 "reboot() API fails to reboot for delay_ms == 0" (A2, A3, A4). Workaround: "Pass delay_ms = 1
//!   instead." Every reboot here waits [REBOOT_DELAY].
//! - RP2350-E19 "RP2350 reboot hangs if certain bits are set in FRCE_OFF when rebooting" (A2). Workaround: "Don't
//!   perform a WATCHDOG or POWMAN boot, or a core0 reset with bits other than FRCE_OFF.PROC1 set." The runtime
//!   clears every other bit before a reboot ([frce_off_for_reboot]).

use core::time::Duration;

/// `reboot` flags, type NORMAL: boot as after a reset.
pub const REBOOT_TYPE_NORMAL: u32 = 0x0000;
/// `reboot` flags, type BOOTSEL: the ROM's USB boot (mass storage and PICOBOOT); `p0` takes [Bootsel::p0].
pub const REBOOT_TYPE_BOOTSEL: u32 = 0x0002;
/// `reboot` flags, type FLASH_UPDATE: boot the image at `p0`, the start of the flash region just written, ahead of
/// the other partition of an A/B pair (datasheet 5.1.16).
pub const REBOOT_TYPE_FLASH_UPDATE: u32 = 0x0004;
/// `reboot` flag: on success the call does not return.
pub const REBOOT_NO_RETURN_ON_SUCCESS: u32 = 0x0100;

/// Delay the ROM waits before its reboot: at least 1 ms (RP2350-E30), long enough for nothing else to matter.
pub const REBOOT_DELAY: Duration = Duration::from_millis(10);
const _: () = assert!(
    REBOOT_DELAY.as_millis() >= 1,
    "RP2350-E30: a delay of 0 does not reboot"
);

/// The ROM table code of a function: two ASCII characters, the first in the low byte (datasheet 5.4.1
/// `rom_table_code`).
pub const fn rom_code(code: [u8; 2]) -> u32 {
    (code[1] as u32) << 8 | code[0] as u32
}

/// `rom_table_lookup` flag: a function for the Arm Secure state.
pub const RT_FLAG_FUNC_ARM_SEC: u32 = 0x0004;

/// The magic at ROM address 0x10, 'M', 'u', 0x02: the fixed table addresses are valid (datasheet 5.4.1).
pub const ROM_MAGIC: [u8; 3] = [b'M', b'u', 0x02];

/// What the ROM's USB boot offers in BOOTSEL.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Bootsel {
    /// No USB mass storage (UF2 drag and drop).
    pub no_mass_storage: bool,
    /// No PICOBOOT (`ww dfu rp flash`, picotool).
    pub no_picoboot: bool,
}

impl Bootsel {
    /// The BOOTSEL `p0` flags (datasheet 5.4.8.24): bit 0 disables mass storage, bit 1 PICOBOOT; no activity GPIO.
    pub const fn p0(self) -> u32 {
        (self.no_mass_storage as u32) | (self.no_picoboot as u32) << 1
    }
}

/// PSM.FRCE_OFF's PROC1 bit, the only one RP2350-E19 allows set when the ROM reboots.
pub const FRCE_OFF_PROC1: u32 = 1 << 24;

/// The FRCE_OFF value a reboot may run with (RP2350-E19): `found` with every bit but PROC1 cleared.
pub const fn frce_off_for_reboot(found: u32) -> u32 {
    found & FRCE_OFF_PROC1
}

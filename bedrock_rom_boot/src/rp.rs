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

/// What the ROM's USB boot offers in BOOTSEL, and why the firmware goes there.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Bootsel {
    /// No USB mass storage (UF2 drag and drop).
    pub no_mass_storage: bool,
    /// No PICOBOOT (`ww dfu rp flash`, picotool).
    pub no_picoboot: bool,
    /// Why, for a host to read ([BootselReason])
    pub reason: BootselReason,
}

impl Bootsel {
    /// The BOOTSEL `p0` flags (datasheet 5.4.8.24): bit 0 disables mass storage, bit 1 PICOBOOT; no activity GPIO.
    pub const fn p0(self) -> u32 {
        (self.no_mass_storage as u32) | (self.no_picoboot as u32) << 1
    }

    /// The BOOTSEL `p1`: the activity GPIO, "enabled by flag in p0", which [p0](Self::p0) never sets; it carries
    /// [reason](Self::reason) instead.
    pub const fn p1(self) -> u32 {
        self.reason as u32
    }
}

/// Why firmware rebooted into BOOTSEL, in the reboot's `p1`. The ROM keeps the last reboot's parameters in
/// `get_sys_info` BOOT_INFO (words 2 and 3, datasheet 5.4.8.17), which a host reads over PICOBOOT `GET_INFO`, so
/// `ww dfu rp flash` can say why a board it expected back in its firmware sits in BOOTSEL.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u32)]
pub enum BootselReason {
    /// A host or the firmware asked for it (`device.boot.reboot(Updater)`, `Reboot::Rom`)
    #[default]
    Asked = 0xb007_5e01,
    /// The rescue after a run of crashes, faults or watchdog resets (`rescue`)
    Rescue = 0xb007_5e02,
    /// A key held at reset (`bootsel_if_key_held`)
    Key = 0xb007_5e03,
}

impl BootselReason {
    /// The reason in a BOOTSEL reboot's `p1`, `None` for any other value (an activity GPIO, another firmware).
    pub const fn from_p1(p1: u32) -> Option<Self> {
        match p1 {
            0xb007_5e01 => Some(Self::Asked),
            0xb007_5e02 => Some(Self::Rescue),
            0xb007_5e03 => Some(Self::Key),
            _ => None,
        }
    }
}

/// PSM.FRCE_OFF's PROC1 bit, the only one RP2350-E19 allows set when the ROM reboots.
pub const FRCE_OFF_PROC1: u32 = 1 << 24;

/// The FRCE_OFF value a reboot may run with (RP2350-E19): `found` with every bit but PROC1 cleared.
pub const fn frce_off_for_reboot(found: u32) -> u32 {
    found & FRCE_OFF_PROC1
}

/// A key of a diode matrix that firmware reads with plain GPIO first thing after reset, before the clocks: its row
/// driven low, its column read through the pad's pull-up ([keys_held](crate::keys_held)). Held at reset, one asks
/// for BOOTSEL ([bootsel_if_key_held](crate::bootsel_if_key_held)); the firmware gives the others their meaning.
///
/// RP2350-E9 "Increased leakage current on Bank 0 GPIO when pad input is enabled" (A2) does not bite this read: the
/// erratum's leakage holds an input at about 2.2 V against a pull-down, while "The pad pull-up still works", and a
/// held key pulls the column to the low row through its diode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MatrixKey {
    /// GPIO of the key's row, driven low while the column is read
    pub row: u8,
    /// GPIO of the key's column, an input with the pad's pull-up
    pub column: u8,
}

impl MatrixKey {
    /// The key on `row` and `column`, two different GPIOs of bank 0 (GPIO 0 to 47).
    pub const fn new(row: u8, column: u8) -> Self {
        assert!(row != column, "a key's row and column are two GPIOs");
        assert!(row < 48 && column < 48, "bank 0 has GPIO 0 to 47");
        Self { row, column }
    }
}

/// Reads of the column, each after [KEY_SETTLE]; the key is held when every one reads low.
pub const KEY_READS: u32 = 16;
/// Time for a column to settle after its row goes low, and between two reads: a weak pull-up (up to 86 kΩ) charges
/// the line and anything else on it.
pub const KEY_SETTLE: Duration = Duration::from_micros(100);
/// The fastest clk_ref, which TIMER0's tick generator counts: "The maximum clk_ref frequency is 25 MHz" (datasheet
/// 8.2.2). Before the firmware's clocks the ROM runs it from the ring oscillator, nominally 11 MHz, while clk_sys
/// runs at up to 96 MHz on A3 (datasheet 8.3.1), so ticks bound a wait where cycles of clk_sys cannot.
pub const CLK_REF_MAX_HZ: u64 = 25_000_000;
/// clk_ref cycles a tick when the read starts TIMER0's tick generator itself: 1 us at [CLK_REF_MAX_HZ].
pub const OWN_TICK_CYCLES: u32 = 25;

/// TIMER0's tick generator as found (TICKS.TIMER0_CTRL, TIMER0_CYCLES) gives ticks to wait on: enabled, with a
/// cycle count. The boot ROM leaves it running at 24 clk_ref cycles a tick; otherwise the read starts it with
/// [OWN_TICK_CYCLES] and puts it back after.
pub const fn tick_usable(ctrl: u32, cycles: u32) -> bool {
    ctrl & TICK_ENABLE != 0 && cycles & TICK_CYCLES_MASK != 0
}

/// TICKS.TIMER0_CTRL's ENABLE bit (datasheet 8.5.2)
pub const TICK_ENABLE: u32 = 1;
/// TICKS.TIMER0_CYCLES's count, bits 8:0
pub const TICK_CYCLES_MASK: u32 = 0x1ff;

/// TIMER0 ticks to wait for [KEY_SETTLE] when a tick is `cycles_per_tick` clk_ref cycles: at least [KEY_SETTLE] at
/// [CLK_REF_MAX_HZ], one more for the tick already under way when the wait starts.
pub const fn settle_ticks(cycles_per_tick: u32) -> u32 {
    let cycles = (KEY_SETTLE.as_nanos() as u64 * CLK_REF_MAX_HZ).div_ceil(1_000_000_000);
    let per_tick = if cycles_per_tick == 0 {
        1
    } else {
        cycles_per_tick as u64
    };
    cycles.div_ceil(per_tick) as u32 + 1
}

/// The key is held: `lows` of `reads` read low, and there was a read. A bounce or noise reads high once and the key
/// counts as not held.
pub const fn key_held_after(lows: u32, reads: u32) -> bool {
    reads > 0 && lows == reads
}

/// IO_BANK0 GPIOn_CTRL's FUNCSEL for SIO, the processors' own GPIO
pub const FUNCSEL_SIO: u32 = 5;

/// A pin's SIO output: enabled, and its level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// SIO GPIO_OE
    pub enabled: bool,
    /// SIO GPIO_OUT
    pub high: bool,
}

/// The registers of a key's two pins that one read uses: the chip's in `keys_held`, a model of them in the tests.
pub trait KeyPins {
    /// The PADS_BANK0 register of `gpio`
    fn pad(&mut self, gpio: u8) -> u32;
    /// Writes the PADS_BANK0 register of `gpio`
    fn set_pad(&mut self, gpio: u8, value: u32);
    /// IO_BANK0 GPIOn_CTRL of `gpio`
    fn ctrl(&mut self, gpio: u8) -> u32;
    /// Writes IO_BANK0 GPIOn_CTRL of `gpio`
    fn set_ctrl(&mut self, gpio: u8, value: u32);
    /// The SIO output of `gpio`
    fn output(&mut self, gpio: u8) -> Output;
    /// Sets the SIO output of `gpio`: its level first, then its enable
    fn set_output(&mut self, gpio: u8, output: Output);
    /// SIO GPIO_IN of `gpio` reads low
    fn is_low(&mut self, gpio: u8) -> bool;
    /// Waits [KEY_SETTLE] or longer
    fn settle(&mut self);
}

/// Reads `key` [KEY_READS] times, its row driven low and its column through the pull-up; returns how many read
/// low. Leaves both pins as it found them, the pads last: a pad's ISO bit latches the output enable, level and pulls
/// it is given when set (datasheet 9.7), so the row is released and the pulls are back before it is set again.
pub fn read_key(pins: &mut impl KeyPins, key: MatrixKey) -> u32 {
    let found_ctrl = [pins.ctrl(key.row), pins.ctrl(key.column)];
    let found_pad = [pins.pad(key.row), pins.pad(key.column)];
    let found_output = pins.output(key.row);

    pins.set_pad(key.column, pad_for_column(found_pad[1]));
    pins.set_ctrl(key.column, FUNCSEL_SIO);
    pins.set_output(
        key.row,
        Output {
            enabled: true,
            high: false,
        },
    );
    pins.set_ctrl(key.row, FUNCSEL_SIO);
    pins.set_pad(key.row, pad_for_row(found_pad[0]));

    let mut lows = 0;
    for _ in 0..KEY_READS {
        pins.settle();
        if pins.is_low(key.column) {
            lows += 1;
        }
    }

    pins.set_output(key.row, found_output);
    pins.set_ctrl(key.row, found_ctrl[0]);
    pins.set_ctrl(key.column, found_ctrl[1]);
    for (gpio, found) in [(key.row, found_pad[0]), (key.column, found_pad[1])] {
        // the pulls as found while the latch follows them, then the latch as found
        pins.set_pad(gpio, found & !pad::ISO);
        pins.set_pad(gpio, found);
    }
    lows
}

/// PADS_BANK0 GPIO register bits (datasheet 9.11.3)
pub mod pad {
    /// Pull-down enable
    pub const PDE: u32 = 1 << 2;
    /// Pull-up enable
    pub const PUE: u32 = 1 << 3;
    /// Input enable
    pub const IE: u32 = 1 << 6;
    /// Output disable
    pub const OD: u32 = 1 << 7;
    /// Isolation: the pad keeps its state until cleared
    pub const ISO: u32 = 1 << 8;
}

/// The pad of a column: input with the pull-up, no output, not isolated; drive strength and slew as `found`.
pub const fn pad_for_column(found: u32) -> u32 {
    (found & !(pad::PDE | pad::ISO)) | pad::PUE | pad::IE | pad::OD
}

/// The pad of a row: output, no input buffer and no pulls, not isolated; drive strength and slew as `found`.
pub const fn pad_for_row(found: u32) -> u32 {
    found & !(pad::PDE | pad::PUE | pad::IE | pad::OD | pad::ISO)
}

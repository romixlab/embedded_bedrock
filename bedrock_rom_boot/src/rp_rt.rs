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
    Bootsel, BootselReason, KEY_READS, KeyPins, MatrixKey, OWN_TICK_CYCLES, Output, REBOOT_DELAY,
    REBOOT_NO_RETURN_ON_SUCCESS, REBOOT_TYPE_BOOTSEL, ROM_MAGIC, RT_FLAG_FUNC_ARM_SEC,
    TICK_CYCLES_MASK, TICK_ENABLE, frce_off_for_reboot, key_held_after, read_key, rom_code,
    settle_ticks, tick_usable,
};
use crate::tbyb::{
    BUY_WITHIN, BootInfo, SECTOR, SYS_INFO_BOOT_INFO, TrialState, XIP_UNTRANSLATED_BASE,
    trial_go_on,
};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU8, Ordering};
use cortex_m::peripheral::SCB;
use embedded_storage::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};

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
const RESETS_RESET_SET: usize = 0x4002_0000 + 0x2000;
const RESETS_RESET: usize = 0x4002_0000;
const RESETS_RESET_DONE: usize = 0x4002_0008;
/// RESETS bits of IO_BANK0 and PADS_BANK0
const RESETS_GPIO_BANKS: u32 = 1 << 6 | 1 << 9;
/// RESETS bit of TIMER0
const RESETS_TIMER0: u32 = 1 << 23;
/// TICKS.TIMER0_CTRL and TIMER0_CYCLES (datasheet 8.5.2).
const TICKS_TIMER0_CTRL: usize = 0x4010_8018;
const TICKS_TIMER0_CYCLES: usize = 0x4010_801c;
/// TIMER0.TIMERAWL, the low word of the count, not latched (datasheet 12.8.5).
const TIMER0_TIMERAWL: usize = 0x400b_0028;
/// IO_BANK0 GPIO0_CTRL; GPIOn_CTRL is 8 bytes further per GPIO (datasheet 9.11.1).
const IO_BANK0_GPIO0_CTRL: usize = 0x4002_8004;
/// PADS_BANK0 GPIO0; GPIOn is 4 bytes further per GPIO (datasheet 9.11.3).
const PADS_BANK0_GPIO0: usize = 0x4003_8004;
/// SIO GPIO_IN, GPIO_OUT_CLR, GPIO_OE_SET, GPIO_OE_CLR of GPIO 0 to 31, the next word's of 32 to 47 at +4
/// (datasheet 3.1.11).
const SIO_GPIO_IN: usize = 0xd000_0004;
const SIO_GPIO_OUT: usize = 0xd000_0010;
const SIO_GPIO_OUT_SET: usize = 0xd000_0018;
const SIO_GPIO_OUT_CLR: usize = 0xd000_0020;
const SIO_GPIO_OE: usize = 0xd000_0030;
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
        bootsel.p1(),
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
    reboot_into_bootsel(Bootsel {
        reason: BootselReason::Rescue,
        ..Bootsel::default()
    })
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
/// leaves its two pins as it found them before the next ([read_key]). Works from the reset state, before the clocks.
/// It waits on TIMER0's ticks of clk_ref ([settle_ticks]), not on clk_sys cycles: about 4 ms a key at the ROM's
/// 11 MHz clk_ref, at most 9 ms at its slowest; TIMER0 and its tick are left as found.
pub fn keys_held<const N: usize>(keys: [MatrixKey; N]) -> [bool; N] {
    keys_lows(keys).map(|lows| key_held_after(lows, KEY_READS))
}

/// [keys_held] as counts: how many of each key's [KEY_READS] reads were low, for a log of the early read.
pub fn keys_lows<const N: usize>(keys: [MatrixKey; N]) -> [u32; N] {
    let reset_clr = RESETS_RESET_CLR as *mut u32;
    let reset_done = RESETS_RESET_DONE as *const u32;
    // SAFETY: RESETS' clear alias and RESET_DONE; taking IO_BANK0 and PADS_BANK0 out of reset changes no pin
    unsafe {
        reset_clr.write_volatile(RESETS_GPIO_BANKS);
        while reset_done.read_volatile() & RESETS_GPIO_BANKS != RESETS_GPIO_BANKS {}
    }
    let tick = Tick::start();
    let lows = keys.map(|key| read_key(&mut ChipPins { tick: &tick }, key));
    tick.put_back();
    lows
}

/// TIMER0 counting ticks of clk_ref for the key read, and what to put back after it.
struct Tick {
    /// TICKS.TIMER0_CTRL and TIMER0_CYCLES as found, when the read changed them
    found: Option<(u32, u32)>,
    /// TIMER0 was in reset
    timer_was_reset: bool,
    /// ticks of one [KEY_SETTLE](crate::rp::KEY_SETTLE)
    settle: u32,
}

impl Tick {
    /// The ROM's tick when it runs, else one of [OWN_TICK_CYCLES]; TIMER0 out of reset.
    fn start() -> Self {
        let ctrl_reg = TICKS_TIMER0_CTRL as *mut u32;
        let cycles_reg = TICKS_TIMER0_CYCLES as *mut u32;
        // SAFETY: TICKS' TIMER0 generator and RESETS' TIMER0 bit; nothing else runs yet, and put_back restores them
        unsafe {
            let ctrl = ctrl_reg.read_volatile();
            let cycles = cycles_reg.read_volatile() & TICK_CYCLES_MASK;
            let (found, per_tick) = if tick_usable(ctrl, cycles) {
                (None, cycles)
            } else {
                ctrl_reg.write_volatile(ctrl & !TICK_ENABLE);
                cycles_reg.write_volatile(OWN_TICK_CYCLES);
                ctrl_reg.write_volatile(ctrl | TICK_ENABLE);
                (Some((ctrl, cycles)), OWN_TICK_CYCLES)
            };
            let timer_was_reset = (RESETS_RESET as *const u32).read_volatile() & RESETS_TIMER0 != 0;
            if timer_was_reset {
                (RESETS_RESET_CLR as *mut u32).write_volatile(RESETS_TIMER0);
                while (RESETS_RESET_DONE as *const u32).read_volatile() & RESETS_TIMER0 == 0 {}
            }
            Self {
                found,
                timer_was_reset,
                settle: settle_ticks(per_tick),
            }
        }
    }

    /// Waits [KEY_SETTLE](crate::rp::KEY_SETTLE) or longer.
    fn settle(&self) {
        let now = TIMER0_TIMERAWL as *const u32;
        // SAFETY: a read of TIMER0's count, out of reset since start
        unsafe {
            let from = now.read_volatile();
            while now.read_volatile().wrapping_sub(from) < self.settle {}
        }
    }

    /// TIMER0 and its tick as found.
    fn put_back(self) {
        // SAFETY: the registers start changed, back to their values from before
        unsafe {
            if self.timer_was_reset {
                (RESETS_RESET_SET as *mut u32).write_volatile(RESETS_TIMER0);
            }
            if let Some((ctrl, cycles)) = self.found {
                (TICKS_TIMER0_CTRL as *mut u32).write_volatile(ctrl & !TICK_ENABLE);
                (TICKS_TIMER0_CYCLES as *mut u32).write_volatile(cycles);
                (TICKS_TIMER0_CTRL as *mut u32).write_volatile(ctrl);
            }
        }
    }
}

/// The registers of the early key read on the chip, waiting on `tick`; the GPIO banks out of reset.
struct ChipPins<'a> {
    tick: &'a Tick,
}

// SAFETY (every method): IO_BANK0, PADS_BANK0 and SIO registers of the key's two pins (MatrixKey::new checked them),
// read and written before anything else uses them
impl KeyPins for ChipPins<'_> {
    fn pad(&mut self, gpio: u8) -> u32 {
        unsafe { ((PADS_BANK0_GPIO0 + 4 * gpio as usize) as *const u32).read_volatile() }
    }

    fn set_pad(&mut self, gpio: u8, value: u32) {
        unsafe { ((PADS_BANK0_GPIO0 + 4 * gpio as usize) as *mut u32).write_volatile(value) }
    }

    fn ctrl(&mut self, gpio: u8) -> u32 {
        unsafe { ((IO_BANK0_GPIO0_CTRL + 8 * gpio as usize) as *const u32).read_volatile() }
    }

    fn set_ctrl(&mut self, gpio: u8, value: u32) {
        unsafe { ((IO_BANK0_GPIO0_CTRL + 8 * gpio as usize) as *mut u32).write_volatile(value) }
    }

    fn output(&mut self, gpio: u8) -> Output {
        let (oe, bit) = sio_reg(SIO_GPIO_OE, gpio);
        let (out, _) = sio_reg(SIO_GPIO_OUT, gpio);
        unsafe {
            Output {
                enabled: oe.read_volatile() & bit != 0,
                high: out.read_volatile() & bit != 0,
            }
        }
    }

    fn set_output(&mut self, gpio: u8, output: Output) {
        let level = if output.high {
            SIO_GPIO_OUT_SET
        } else {
            SIO_GPIO_OUT_CLR
        };
        let enable = if output.enabled {
            SIO_GPIO_OE_SET
        } else {
            SIO_GPIO_OE_CLR
        };
        let (level, bit) = sio_reg(level, gpio);
        let (enable, _) = sio_reg(enable, gpio);
        unsafe {
            level.write_volatile(bit);
            enable.write_volatile(bit);
        }
    }

    fn is_low(&mut self, gpio: u8) -> bool {
        let (gpio_in, bit) = sio_reg(SIO_GPIO_IN, gpio);
        unsafe { gpio_in.read_volatile() & bit == 0 }
    }

    fn settle(&mut self) {
        self.tick.settle();
    }
}

/// BOOTSEL when `key` is held now ([key_held]); returns otherwise. Call it first thing after reset, before the
/// clocks and USB, so a firmware that fails anywhere later still gets to BOOTSEL.
pub fn bootsel_if_key_held(key: MatrixKey) {
    if key_held(key) {
        reboot_into_bootsel(Bootsel {
            reason: BootselReason::Key,
            ..Bootsel::default()
        });
    }
}

// --- A/B partitions with try before you buy (ROB-20) ---

type RomGetSysInfo = unsafe extern "C" fn(out: *mut u32, out_words: u32, flags: u32) -> i32;
type RomExplicitBuy = unsafe extern "C" fn(buffer: *mut u8, buffer_size: u32) -> i32;
type RomFlushCache = unsafe extern "C" fn();

/// Boot RAM (datasheet 2.2): holds "a copy of the flash XIP setup function (formerly known as boot2) to quickly
/// re-initialise flash XIP modes following serial programming operations", at its start.
const BOOTRAM_BASE: usize = 0x400e_0000;
/// Words of the XIP setup function copied out of boot RAM, as embassy-rp copies them before its flash writes.
const XIP_SETUP_WORDS: usize = 64;
/// Words of [BUY_SCRATCH]: "you should pass a word aligned buffer of at least 4 kB" (datasheet 5.4.8.4).
const BUY_SCRATCH_WORDS: usize = SECTOR as usize / 4;
const _: () = assert!(XIP_SETUP_WORDS <= BUY_SCRATCH_WORDS);

/// The scratch of [buy]: a static, never on the stack. Used only inside [buy]'s critical section, once a boot.
struct BuyScratch(UnsafeCell<[u32; BUY_SCRATCH_WORDS]>);
// SAFETY: only [buy] touches it, inside one critical section
unsafe impl Sync for BuyScratch {}
static BUY_SCRATCH: BuyScratch = BuyScratch(UnsafeCell::new([0; BUY_SCRATCH_WORDS]));

/// [buy]'s error when the ROM lacks `explicit_buy` or `flash_flush_cache`; other errors are the ROM's negative codes.
pub const BUY_NO_ROM_FUNCTION: i32 = i32::MIN;

/// The ROM's record of this boot, `get_sys_info` BOOT_INFO (datasheet 5.4.8.17); `None` when the ROM lacks the
/// function or leaves BOOT_INFO out.
pub fn boot_info() -> Option<BootInfo> {
    let function = rom_function(*b"GS")?;
    // SAFETY: the ROM's `get_sys_info`, with the C ABI the datasheet gives
    let get_sys_info: RomGetSysInfo =
        unsafe { core::mem::transmute::<usize, RomGetSysInfo>(function) };
    let mut words = [0u32; 5];
    // SAFETY: the buffer holds the 5 words asked for
    let filled =
        unsafe { get_sys_info(words.as_mut_ptr(), words.len() as u32, SYS_INFO_BOOT_INFO) };
    (filled >= words.len() as i32 && words[0] & SYS_INFO_BOOT_INFO != 0)
        .then(|| BootInfo::from_words([words[1], words[2], words[3], words[4]]))
}

/// Buys the running image of a try-before-you-buy boot (datasheet 5.4.8.4 `explicit_buy`): the ROM erases the first
/// sector of the other partition and clears this image's TBYB flag, so it boots from now on. Call it once a trial
/// image has checked what matters ([buy_if_on_trial] does it at most once a boot).
///
/// Flash is out of reach while the ROM rewrites it: the call runs from RAM in a critical section, and core 1 must
/// not run from flash then, nor DMA read it. Afterwards the flash cache is flushed and the XIP setup function the
/// ROM keeps in boot RAM runs again, from SRAM, as after embassy-rp's flash writes.
pub fn buy() -> Result<(), i32> {
    let (Some(buy), Some(flush)) = (rom_function(*b"EB"), rom_function(*b"FC")) else {
        return Err(BUY_NO_ROM_FUNCTION);
    };
    // SAFETY: the ROM's functions with their C ABI; the scratch is ours alone inside the critical section
    let code =
        critical_section::with(|_| unsafe { buy_in_ram(buy, flush, BUY_SCRATCH.0.get().cast()) });
    if code >= 0 { Ok(()) } else { Err(code) }
}

/// [buy] from RAM: nothing here fetches from flash between the ROM's flash writes and the XIP setup.
///
/// # Safety
///
/// `buy` and `flush` are the ROM's `explicit_buy` and `flash_flush_cache`; `scratch` is [BUY_SCRATCH_WORDS] words
/// nothing else uses; interrupts are off.
#[inline(never)]
#[unsafe(link_section = ".data.ram_func")]
unsafe fn buy_in_ram(buy: usize, flush: usize, scratch: *mut u32) -> i32 {
    // SAFETY: as the caller promises
    unsafe {
        let buy = core::mem::transmute::<usize, RomExplicitBuy>(buy);
        let flush = core::mem::transmute::<usize, RomFlushCache>(flush);
        let code = buy(scratch.cast(), SECTOR);
        flush();
        // the XIP setup function, copied into the scratch the buy is done with, run from there (Thumb)
        let setup = BOOTRAM_BASE as *const u32;
        let mut i = 0;
        while i < XIP_SETUP_WORDS {
            scratch.add(i).write_volatile(setup.add(i).read_volatile());
            i += 1;
        }
        core::arch::asm!("dsb", "isb");
        let setup = core::mem::transmute::<usize, RomFlushCache>(scratch as usize | 1);
        setup();
        code
    }
}

/// [TrialState] values in [TRIAL].
const TRIAL_UNKNOWN: u8 = 0;
const TRIAL_NONE: u8 = 1;
const TRIAL_PENDING: u8 = 2;
const TRIAL_BOUGHT: u8 = 3;
static TRIAL: AtomicU8 = AtomicU8::new(TRIAL_UNKNOWN);

/// This boot's [TrialState]; the ROM's record is read on the first call.
pub fn trial() -> TrialState {
    let mut state = TRIAL.load(Ordering::Relaxed);
    if state == TRIAL_UNKNOWN {
        let pending = boot_info().is_some_and(BootInfo::buy_pending);
        state = if pending { TRIAL_PENDING } else { TRIAL_NONE };
        // a buy in between wins
        state = match TRIAL.compare_exchange(
            TRIAL_UNKNOWN,
            state,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => state,
            Err(found) => found,
        };
    }
    match state {
        TRIAL_PENDING => TrialState::Pending,
        TRIAL_BOUGHT => TrialState::Bought,
        _ => TrialState::None,
    }
}

/// [buy] when this boot is a trial not bought yet: `Ok(true)` bought now, `Ok(false)` nothing to buy.
pub fn buy_if_on_trial() -> Result<bool, i32> {
    if trial() != TrialState::Pending {
        return Ok(false);
    }
    buy()?;
    TRIAL.store(TRIAL_BOUGHT, Ordering::Relaxed);
    Ok(true)
}

/// The feeder's `go_on` for this boot's trial ([trial_go_on] with [BUY_WITHIN]): false once a pending trial has run
/// `since_boot` that long without buying.
pub fn trial_go_on_at(since_boot: core::time::Duration) -> bool {
    let state = trial();
    trial_go_on(
        state != TrialState::None,
        state == TrialState::Bought,
        since_boot,
        BUY_WITHIN,
    )
}

/// Reads flash storage at `offset` through the untranslated, uncached XIP window: flash outside the booted
/// partition, which the partition's mapping at 0x1000_0000 does not reach. The caller keeps `offset..offset +
/// bytes.len()` inside the flash.
pub fn read_untranslated(offset: u32, bytes: &mut [u8]) {
    let from = (XIP_UNTRANSLATED_BASE + offset as usize) as *const u8;
    // SAFETY: the untranslated window maps the whole flash device, readable from the Secure state
    // (ACCESSCTRL NO_UNTRANSLATED_SEC is clear after reset)
    unsafe { core::ptr::copy_nonoverlapping(from, bytes.as_mut_ptr(), bytes.len()) };
}

/// A NOR flash whose reads go through the untranslated window ([read_untranslated]) and whose erases and writes go
/// to `F`, which takes flash storage offsets (embassy-rp's `Flash` does): a store outside the partition reads right
/// when the image runs from a partition, and the same without a partition table.
pub struct UntranslatedReads<F> {
    flash: F,
}

impl<F> UntranslatedReads<F> {
    /// Reads of `flash` through the untranslated window.
    pub const fn new(flash: F) -> Self {
        Self { flash }
    }
}

/// [UntranslatedReads]'s error: a read past the flash, or the inner flash's error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum UntranslatedError<E> {
    /// The read reaches past the flash's capacity
    OutOfBounds,
    /// The inner flash failed
    Flash(E),
}

impl<E: NorFlashError> NorFlashError for UntranslatedError<E> {
    fn kind(&self) -> NorFlashErrorKind {
        match self {
            Self::OutOfBounds => NorFlashErrorKind::OutOfBounds,
            Self::Flash(e) => e.kind(),
        }
    }
}

impl<F: ErrorType> ErrorType for UntranslatedReads<F> {
    type Error = UntranslatedError<F::Error>;
}

impl<F: NorFlash> ReadNorFlash for UntranslatedReads<F> {
    const READ_SIZE: usize = 1;

    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Self::Error> {
        let end = offset as usize + bytes.len();
        if end > self.flash.capacity() {
            return Err(UntranslatedError::OutOfBounds);
        }
        read_untranslated(offset, bytes);
        Ok(())
    }

    fn capacity(&self) -> usize {
        self.flash.capacity()
    }
}

impl<F: NorFlash> NorFlash for UntranslatedReads<F> {
    const WRITE_SIZE: usize = F::WRITE_SIZE;
    const ERASE_SIZE: usize = F::ERASE_SIZE;

    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        self.flash.erase(from, to).map_err(UntranslatedError::Flash)
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Self::Error> {
        self.flash
            .write(offset, bytes)
            .map_err(UntranslatedError::Flash)
    }
}

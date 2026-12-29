//! The record in RAM and the Cortex-M side: boot, fault and panic capture, reset.

use crate::call_chain::{self, Stack};
use crate::stacks::{Stacks, search_end};
use crate::{Cause, CortexMRegs, CrashWriter, Record, Snapshot, describe_fault};
use core::fmt::Write as _;
use core::mem::{MaybeUninit, size_of};
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{AtomicUsize, Ordering};
use cortex_m_rt::ExceptionFrame;

/// The record: in `.uninit` (cortex-m-rt's NOLOAD section after `.bss`), so the startup code doesn't touch it.
/// With flip-link, `.uninit` ends at the end of RAM and keeps its address across builds while the sizes of the
/// `.uninit` items stay the same.
#[unsafe(link_section = ".uninit.bedrock_crash")]
static mut RECORD: MaybeUninit<Record> = MaybeUninit::uninit();

/// Build id of the running image, set by [boot], copied into a crash record.
static BUILD_ID_PTR: AtomicUsize = AtomicUsize::new(0);
static BUILD_ID_LEN: AtomicUsize = AtomicUsize::new(0);

/// The stacks given to [set_stacks]: start and end of the interrupts' one, then of thread mode's. The last one is
/// written last; 0 means none were given.
static STACKS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

const WORDS: usize = size_of::<Record>() / 4;

/// Copy the RAM record into `dst` word by word with volatile reads: its content comes from before the reset, the
/// compiler must not assume anything about it. Fills the caller's storage, so the 384-byte record is on the stack
/// once, not copied again on return.
fn load_into(dst: &mut MaybeUninit<Record>) -> &mut Record {
    let src = addr_of!(RECORD) as *const u32;
    let d = dst.as_mut_ptr() as *mut u32;
    for i in 0..WORDS {
        // SAFETY: both are `WORDS` words long and word aligned
        unsafe { d.add(i).write(read_volatile(src.add(i))) };
    }
    // SAFETY: every word written, and every bit pattern is a valid `Record`
    unsafe { dst.assume_init_mut() }
}

/// The empty record in `dst`, built in place.
fn empty_into(dst: &mut MaybeUninit<Record>) -> &mut Record {
    // SAFETY: all fields are integers or integer arrays, so all zeros is a valid `Record`
    let r = unsafe {
        dst.as_mut_ptr().write_bytes(0, 1);
        dst.assume_init_mut()
    };
    r.reset();
    r
}

fn store(r: &Record) {
    let src = r as *const Record as *const u32;
    let dst = addr_of_mut!(RECORD) as *mut u32;
    for i in 0..WORDS {
        // SAFETY: as in `load`
        unsafe { write_volatile(dst.add(i), src.add(i).read()) };
    }
    clean_dcache(dst as usize, size_of::<Record>());
}

/// Call once at boot, before anything can crash and before a `LastReset` server needs it: reads the record kept
/// across the reset (not after power loss, see the [crate] docs), decides the cause of the last reset from `hw`
/// (the reset-cause register, [crate::stm32] / [crate::rp]) and a pending crash, counts the boot and returns a
/// copy for the server.
///
/// `build_id` is the running image's GNU build id (`ww_firmware_info::build_id()`), saved with a crash; empty
/// when the firmware has none.
pub fn boot(hw: Cause, build_id: &'static [u8]) -> Snapshot {
    BUILD_ID_PTR.store(build_id.as_ptr() as usize, Ordering::Relaxed);
    BUILD_ID_LEN.store(build_id.len(), Ordering::Relaxed);
    let mut buf = MaybeUninit::uninit();
    let r = if hw.power_lost() {
        empty_into(&mut buf)
    } else {
        load_into(&mut buf)
    };
    r.on_boot(hw);
    store(r);
    Snapshot::new(*r)
}

/// Forget the crash and zero the boot counter, in RAM and in `snapshot` (the `LastReset::clear` handler).
pub fn clear(snapshot: &mut Snapshot) {
    snapshot.clear_snapshot();
    cortex_m::interrupt::free(|_| store(&snapshot.record));
}

/// Runs `f` on the RAM record in place, with interrupts off, then writes its cache lines back: no copy of the
/// 384-byte record on the stack. `f` seals the record.
fn update_in_place(f: impl FnOnce(&mut Record)) {
    critical_section::with(|_| {
        // SAFETY: every bit pattern is a valid `Record` (integers and integer arrays) and `f` checks it first;
        // interrupts are off, so only a fault handler can preempt, and it copies the record, never keeps a reference
        let r = unsafe { &mut *addr_of_mut!(RECORD).cast::<Record>() };
        f(r);
        clean_dcache(r as *const Record as usize, size_of::<Record>());
    });
}

/// This boot ran [RescuePolicy::healthy_after](crate::RescuePolicy::healthy_after): the run of abnormal resets
/// ends ([Record::healthy]). Call it once per boot, from thread mode.
pub fn mark_healthy() {
    update_in_place(Record::healthy);
}

/// The rescue takes over: both runs of resets start over ([Record::start_over]). Call it right before the reset
/// into the rescue.
pub fn start_over() {
    update_in_place(Record::start_over);
}

/// Mark the coming reset as `cause` (e.g. [Cause::Updated] right before resetting into a new image) and reset.
pub fn reset_with(cause: Cause) -> ! {
    cortex_m::interrupt::disable();
    let mut buf = MaybeUninit::uninit();
    let r = load_into(&mut buf);
    r.prepare_reset(cause);
    store(r);
    cortex_m::peripheral::SCB::sys_reset()
}

/// Says where the two stacks are, for firmware whose thread mode uses the process stack (PSP).
///
/// Call it once at boot, next to [boot]. A crash then reads only the stack it is on, and none when the stack pointer is
/// outside both. Without this call there is one stack, which ends at `_stack_start`.
pub fn set_stacks(stacks: &Stacks) {
    let ends = [
        stacks.interrupts.start,
        stacks.interrupts.end,
        stacks.thread.start,
        stacks.thread.end,
    ];
    for (to, end) in STACKS.iter().zip(ends) {
        to.store(end, Ordering::Release);
    }
}

/// The stacks given to [set_stacks].
fn known_stacks() -> Option<Stacks> {
    let [a, b, c, d] = &STACKS;
    let thread_end = d.load(Ordering::Acquire);
    (thread_end != 0).then(|| Stacks {
        interrupts: a.load(Ordering::Relaxed)..b.load(Ordering::Relaxed),
        thread: c.load(Ordering::Relaxed)..thread_end,
    })
}

/// Where a search of the stack from `address` up ends ([search_end]); 0, so nothing is read, outside every known stack.
fn stack_top(address: usize) -> usize {
    unsafe extern "C" {
        static _stack_start: u32;
    }
    let only_top = addr_of!(_stack_start) as usize;
    search_end(known_stacks().as_ref(), only_top, address).unwrap_or(0)
}

fn build_id() -> &'static [u8] {
    let (ptr, len) = (
        BUILD_ID_PTR.load(Ordering::Relaxed),
        BUILD_ID_LEN.load(Ordering::Relaxed),
    );
    if ptr == 0 {
        return &[];
    }
    // SAFETY: set by `boot` from a `&'static [u8]`
    unsafe { core::slice::from_raw_parts(ptr as *const u8, len) }
}

/// `EXC_RETURN` (the link register) at the entry of an exception handler. Use it as the **first statement** of
/// the `HardFault` handler, before anything can call a function and overwrite `lr`; cortex-m-rt's trampoline
/// enters the handler with a plain branch, so `lr` still holds it. Best effort: [capture_fault] checks the value
/// and assumes a basic frame when it isn't one.
#[macro_export]
macro_rules! exc_return {
    () => {{
        let lr: u32;
        // SAFETY: reads a register, no memory access
        unsafe { core::arch::asm!("mov {}, lr", out(reg) lr, options(nomem, nostack, preserves_flags)) };
        lr
    }};
}

/// Save a `HardFault` (registers, fault status, up to 32 stack words, a short text); then log it and call
/// [reset]. Keeps a crash already captured since boot (a panic that ended in a fault).
///
/// `exc_return` from [exc_return!], `uptime_ms` the time since boot when the firmware has a clock that can be
/// read in a fault handler (`embassy_time::Instant::now().as_millis()`).
///
/// # Safety
///
/// Call it from the `HardFault` handler only, with the frame cortex-m-rt passes.
pub unsafe fn capture_fault(ef: &ExceptionFrame, exc_return: u32, uptime_ms: Option<u64>) {
    save_fault((&raw const *ef).addr(), Ok(ef), exc_return, uptime_ms);
}

/// Save a `HardFault` as [capture_fault] does, also when a stack overflowed and the core had no room for the registers.
///
/// `frame` is where the core put the registers, or tried to: the MSP or the PSP at the entry of the handler, as bit 2 of
/// `exc_return` says. A frame that is not whole in one of the stacks given to [set_stacks] is not read: the message then
/// names the stack that overflowed, `sp` is the stack pointer and the other stacked registers are 0. Returns the frame
/// when it is there. The handler needs a stack of its own, for it can't go on with the full one.
///
/// # Safety
///
/// Call it from the `HardFault` handler only, with the stack pointer at its entry. Without [set_stacks] the frame has to
/// be whole.
pub unsafe fn capture_fault_at(
    frame: *const ExceptionFrame,
    exc_return: u32,
    uptime_ms: Option<u64>,
) -> Option<&'static ExceptionFrame> {
    let no_frame = known_stacks()
        .and_then(|s| s.no_frame(frame.addr(), size_of::<ExceptionFrame>(), exc_return));
    let registers = match no_frame {
        // SAFETY: the frame is whole in a stack, or the caller vouches for it; the handler never returns, so nothing
        // writes over it
        None => Ok(unsafe { &*frame }),
        Some(why) => Err(why),
    };
    save_fault(frame.addr(), registers, exc_return, uptime_ms);
    registers.ok()
}

/// Saves the fault whose frame is at `frame`: the registers in it, or in words why it is not there.
fn save_fault(
    frame: usize,
    registers: Result<&ExceptionFrame, &str>,
    exc_return: u32,
    uptime_ms: Option<u64>,
) {
    let exc_return = if exc_return >> 24 == 0xFF {
        exc_return
    } else {
        0
    };
    // stack pointer before the exception: the frame, its FP part (EXC_RETURN bit 4 clear), the alignment pad
    let extended = exc_return != 0 && exc_return & (1 << 4) == 0;
    let mut sp = frame + if extended { 0x68 } else { 0x20 };
    let (pc, lr, xpsr) = registers.map_or((0, 0, 0), |ef| (ef.pc(), ef.lr(), ef.xpsr()));
    if xpsr & (1 << 9) != 0 {
        sp += 4;
    }
    let (cfsr, hfsr, mmfar, bfar) = fault_status();
    let regs = CortexMRegs {
        pc,
        lr,
        xpsr,
        sp: sp as u32,
        cfsr,
        hfsr,
        mmfar,
        bfar,
        exc_return,
    };
    let mut buf = MaybeUninit::uninit();
    let r = load_into(&mut buf);
    r.capture(Cause::Fault, uptime_ms, build_id(), |w| {
        w.regs(regs);
        dump_stack(w, sp);
        describe_fault(w, cfsr, hfsr);
        if let Err(why) = registers {
            let _ = write!(w, ", {why}");
        }
    });
    store(r);
}

/// Reset after a fault (`SCB::sys_reset`); the next boot reports the saved crash.
pub fn reset() -> ! {
    cortex_m::peripheral::SCB::sys_reset()
}

/// Save a panic (its message, and up to 32 return addresses found on the stack: the call chain that led to the
/// panic, see [crate::Crash::stack]). Then log it and call [panic_reset].
pub fn capture_panic(info: &core::panic::PanicInfo<'_>, uptime_ms: Option<u64>) {
    unsafe extern "C" {
        static __stext: u32;
        static __etext: u32;
    }
    cortex_m::interrupt::disable();
    let text = addr_of!(__stext) as u32..addr_of!(__etext) as u32;
    // SAFETY: `is_return_address` only reads inside `text`, the firmware's own code in flash
    let halfword = |a: u32| unsafe { read_volatile(a as *const u16) };
    let mut buf = MaybeUninit::uninit();
    let r = load_into(&mut buf);
    let stack = Stack {
        top: stack_top((&raw const *r).addr()),
        // SAFETY: `call_chain` reads word aligned addresses between the record on this stack and its top
        word_at: |a: usize| unsafe { read_volatile(a as *const u32) },
        is_return_address: |word| crate::is_return_address(word, text.clone(), halfword),
    };
    call_chain::capture_panic(r, uptime_ms, build_id(), &stack, info);
    store(r);
}

/// End of the panic handler: with a debugger attached a `udf` makes the core fault, so `probe-rs run` halts and
/// shows the backtrace (as panic-probe does); without one, reset.
pub fn panic_reset() -> ! {
    if cortex_m::peripheral::DCB::is_debugger_attached() {
        cortex_m::asm::udf()
    }
    cortex_m::peripheral::SCB::sys_reset()
}

/// Words from `sp` up, until 32 or the top of the stack that `sp` is in ([stack_top], also with flip-link).
fn dump_stack(w: &mut CrashWriter<'_>, sp: usize) {
    let top = stack_top(sp);
    if !sp.is_multiple_of(4) || sp >= top {
        return;
    }
    let mut a = sp;
    while a + 4 <= top {
        // SAFETY: inside the stack region [sp, top)
        let word = unsafe { read_volatile(a as *const u32) };
        if !w.push_stack(word) {
            break;
        }
        a += 4;
    }
}

/// CFSR, HFSR, MMFAR, BFAR; zeros on cores without them.
fn fault_status() -> (u32, u32, u32, u32) {
    #[cfg(bedrock_baseline)]
    {
        (0, 0, 0, 0)
    }
    #[cfg(not(bedrock_baseline))]
    // SAFETY: System Control Block registers of ARMv7-M / ARMv8-M Mainline, read only
    unsafe {
        (
            read_volatile(0xE000_ED28 as *const u32),
            read_volatile(0xE000_ED2C as *const u32),
            read_volatile(0xE000_ED34 as *const u32),
            read_volatile(0xE000_ED38 as *const u32),
        )
    }
}

/// Write the record's cache lines to RAM when the data cache is on (Cortex-M7): a reset drops dirty lines.
fn clean_dcache(addr: usize, len: usize) {
    #[cfg(not(bedrock_baseline))]
    // SAFETY: CCR.DC is only ever set on cores with a data cache, which have DCCMVAC
    unsafe {
        const CCR: *const u32 = 0xE000_ED14 as *const u32;
        const DCCMVAC: *mut u32 = 0xE000_EF68 as *mut u32;
        if read_volatile(CCR) & (1 << 16) == 0 {
            return;
        }
        cortex_m::asm::dsb();
        let mut line = addr & !31;
        while line < addr + len {
            write_volatile(DCCMVAC, line as u32);
            line += 32;
        }
        cortex_m::asm::dsb();
        cortex_m::asm::isb();
    }
    #[cfg(bedrock_baseline)]
    let _ = (addr, len);
}

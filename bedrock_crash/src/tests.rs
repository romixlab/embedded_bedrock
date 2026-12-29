//! The record logic on the host: what a boot, a crash and a clear do to the RAM record.

use super::*;
use core::fmt::Write;

const ID: [u8; 20] = [0xab; 20];

fn regs() -> CortexMRegs {
    CortexMRegs {
        pc: 0x0800_1234,
        lr: 0x0800_5679,
        xpsr: 0x6100_0003,
        sp: 0x2000_3ff0,
        cfsr: 1 << 9 | 1 << 15,
        hfsr: 1 << 30,
        mmfar: 0,
        bfar: 0xdead_beef,
        exc_return: 0xffff_fffd,
    }
}

fn fault(r: &mut Record, uptime: Option<u64>) {
    r.capture(Cause::Fault, uptime, &ID, |w| {
        w.regs(regs());
        for i in 0..3 {
            w.push_stack(0x0800_0000 + i);
        }
        describe_fault(w, regs().cfsr, regs().hfsr);
    });
}

/// RAM content after power-on: anything.
fn garbage(seed: u32) -> Record {
    let mut r = Record::empty();
    let p = &mut r as *mut Record as *mut u8;
    let mut x = seed;
    for i in 0..size_of::<Record>() {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        // SAFETY: any byte pattern is a valid Record
        unsafe { *p.add(i) = (x >> 16) as u8 };
    }
    r
}

#[test]
fn reset_in_place_is_the_empty_record() {
    let empty = Record::empty();
    let mut r = garbage(3);
    r.reset();
    assert_eq!(r.body(), empty.body());
    assert_eq!(r.crc, empty.crc);
    let mut r = Record::empty();
    r.on_boot(Cause::Pin);
    fault(&mut r, Some(5));
    r.reset();
    assert_eq!(r.body(), empty.body());
}

#[test]
fn crc32_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}

#[test]
fn empty_is_valid_garbage_is_not() {
    assert!(Record::empty().is_valid());
    for seed in 0..100 {
        assert!(!garbage(seed).is_valid());
    }
    let mut r = garbage(7);
    r.magic = MAGIC;
    assert!(
        !r.is_valid(),
        "magic alone is not enough, the CRC must match"
    );
}

#[test]
fn power_on_starts_fresh() {
    let mut r = garbage(1);
    assert_eq!(r.on_boot(Cause::PowerOn), Cause::PowerOn);
    assert!(r.is_valid());
    let v = r.view();
    assert_eq!((v.cause, v.boot_count, v.crash), (Cause::PowerOn, 1, None));
}

#[test]
fn invalid_record_after_reset_starts_fresh() {
    let mut r = garbage(2);
    assert_eq!(r.on_boot(Cause::Pin), Cause::Pin);
    assert_eq!(r.view().boot_count, 1);
}

#[test]
fn boots_are_counted() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    r.on_boot(Cause::Software);
    assert_eq!(r.on_boot(Cause::Watchdog), Cause::Watchdog);
    assert_eq!(r.view().boot_count, 3);
}

#[test]
fn fault_is_reported_after_reset_and_kept_until_clear() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    fault(&mut r, Some(1500));
    // the handler's sys_reset: the register says Software (or nothing, on RP)
    assert_eq!(r.on_boot(Cause::Software), Cause::Fault);
    let v = r.view();
    assert_eq!(v.boot_count, 2);
    let c = v.crash.unwrap();
    assert_eq!(c.cause, Cause::Fault);
    assert_eq!(c.uptime_ms, Some(1500));
    assert_eq!(c.regs, Some(regs()));
    assert_eq!(c.stack, &[0x0800_0000, 0x0800_0001, 0x0800_0002]);
    assert_eq!(c.message, "HardFault FORCED PRECISERR BFARVALID");
    assert_eq!(c.build_id, &ID);
    assert_eq!(c.boots_since, 0);

    // a later reset: its own cause, the older crash is still there and one boot old
    assert_eq!(r.on_boot(Cause::Pin), Cause::Pin);
    let v = r.view();
    assert_eq!((v.cause, v.boot_count), (Cause::Pin, 3));
    assert_eq!(v.crash.unwrap().boots_since, 1);
    r.on_boot(Cause::Software);
    assert_eq!(r.view().crash.unwrap().boots_since, 2);

    r.clear();
    let v = r.view();
    assert_eq!((v.boot_count, v.crash), (0, None));
    assert_eq!(r.on_boot(Cause::Software), Cause::Software);
    assert_eq!(r.view().boot_count, 1);
}

#[test]
fn crash_before_power_loss_is_gone() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    fault(&mut r, None);
    assert_eq!(r.on_boot(Cause::Brownout), Cause::Brownout);
    assert_eq!(r.view().crash, None);
}

#[test]
fn first_crash_wins() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    r.capture(Cause::Panic, Some(10), &ID, |w| {
        let _ = write!(w, "panicked at src/main.rs:3:5:\nboom");
    });
    // the panic path ends in a fault (udf with a debugger, or a bug): the panic stays
    fault(&mut r, Some(11));
    assert_eq!(r.on_boot(Cause::Software), Cause::Panic);
    let c = r.view().crash.unwrap();
    assert_eq!(c.message, "panicked at src/main.rs:3:5:\nboom");
    assert_eq!((c.regs, c.uptime_ms), (None, Some(10)));

    // after that boot a new crash replaces the old one
    fault(&mut r, Some(20));
    assert_eq!(r.on_boot(Cause::Software), Cause::Fault);
    assert_eq!(r.view().crash.unwrap().uptime_ms, Some(20));
}

#[test]
fn crash_without_boot_is_kept() {
    let mut r = garbage(3);
    fault(&mut r, None);
    assert!(r.is_valid());
    assert_eq!(r.on_boot(Cause::Software), Cause::Fault);
    assert_eq!(r.view().crash.unwrap().uptime_ms, None);
}

#[test]
fn message_is_cut_on_a_char_boundary() {
    let mut r = Record::empty();
    r.capture(Cause::Panic, None, &[], |w| {
        let _ = w.write_str(&"a".repeat(MESSAGE_LEN - 1));
        let _ = w.write_str("ü and more");
    });
    assert!(r.is_valid());
    let c = r.view().crash.unwrap();
    assert_eq!(c.message.len(), MESSAGE_LEN - 1);
    assert!(c.build_id.is_empty());
}

#[test]
fn stack_and_build_id_are_bounded() {
    let mut r = Record::empty();
    let long_id = [1u8; 40];
    r.capture(Cause::Fault, None, &long_id, |w| {
        let mut n = 0;
        while w.push_stack(n) {
            n += 1;
        }
        assert_eq!(n as usize, STACK_WORDS);
    });
    let c = r.view().crash.unwrap();
    assert_eq!(c.stack.len(), STACK_WORDS);
    assert_eq!(c.build_id.len(), BUILD_ID_LEN);
}

#[test]
fn lengths_out_of_range_are_invalid_even_with_a_crc() {
    let mut r = Record::empty();
    r.message_len = MESSAGE_LEN as u32 + 1;
    r.seal();
    assert!(!r.is_valid());
    let mut r = Record::empty();
    r.message[0] = 0xff;
    r.message_len = 1;
    r.seal();
    assert!(!r.is_valid(), "message must be UTF-8");
    let mut r = Record::empty();
    r.last_cause = 10;
    r.seal();
    assert!(!r.is_valid());
}

#[test]
fn one_flipped_bit_is_caught() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    fault(&mut r, Some(5));
    r.stack[1] ^= 1 << 7;
    assert!(!r.is_valid());
    assert_eq!(r.on_boot(Cause::Software), Cause::Software);
    assert_eq!(r.view().crash, None);
}

#[test]
fn prepared_reset_has_its_cause_and_keeps_an_older_crash() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    fault(&mut r, None);
    r.on_boot(Cause::Software);
    r.prepare_reset(Cause::Updated);
    assert_eq!(r.on_boot(Cause::Software), Cause::Updated);
    assert!(r.view().crash.is_some());
    // next plain reset: the register's cause again
    assert_eq!(r.on_boot(Cause::Software), Cause::Software);
}

#[test]
fn crash_after_prepared_reset_wins() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    r.prepare_reset(Cause::Updated);
    fault(&mut r, None);
    assert_eq!(r.on_boot(Cause::Software), Cause::Fault);
    // and a prepare_reset while a crash is pending doesn't hide it
    fault(&mut r, None);
    r.prepare_reset(Cause::Updated);
    assert_eq!(r.on_boot(Cause::Software), Cause::Fault);
}

#[test]
fn snapshot_clear_keeps_the_last_cause() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    fault(&mut r, None);
    r.on_boot(Cause::Software);
    let mut s = Snapshot::new(r);
    assert_eq!((s.cause(), s.boot_count()), (Cause::Fault, 2));
    s.clear_snapshot();
    assert_eq!(
        (s.cause(), s.boot_count(), s.view().crash),
        (Cause::Fault, 0, None)
    );
    assert!(s.record.is_valid());
}

#[test]
fn fault_text() {
    let mut s = String::new();
    describe_fault(&mut s, 0, 0);
    assert_eq!(s, "HardFault");
    let mut s = String::new();
    describe_fault(&mut s, 1 << 16 | 1 << 25, 1 << 1);
    assert_eq!(s, "HardFault VECTTBL UNDEFINSTR DIVBYZERO");
}

#[test]
fn layout_is_stable() {
    // 96 words; a change here needs a new MAGIC so old records are dropped
    assert_eq!(size_of::<Record>(), 384);
}

#[test]
fn a_new_crash_restarts_the_age() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    fault(&mut r, None);
    r.on_boot(Cause::Software);
    r.on_boot(Cause::Pin);
    assert_eq!(r.view().crash.unwrap().boots_since, 1);
    fault(&mut r, None);
    assert_eq!(r.on_boot(Cause::Software), Cause::Fault);
    assert_eq!(r.view().crash.unwrap().boots_since, 0);
}

/// Code at 0x0800_0100..0x0800_0110: a BL (two halfwords), a BLX r3, a plain `movs` and an `add`.
fn code(a: u32) -> u16 {
    match a {
        0x0800_0100 => 0xF000, // bl ... (first halfword)
        0x0800_0102 => 0xF8A0, // bl ... (second halfword)
        0x0800_0104 => 0x4798, // blx r3
        0x0800_0106 => 0x2001, // movs r0, #1
        0x0800_0108 => 0x1840, // adds r0, r0, r1
        _ => 0,
    }
}

#[test]
fn return_addresses_follow_a_call() {
    let text = 0x0800_0000..0x0800_1000;
    assert!(
        is_return_address(0x0800_0105, text.clone(), code),
        "after the BL"
    );
    assert!(
        is_return_address(0x0800_0107, text.clone(), code),
        "after the BLX r3"
    );
    assert!(
        !is_return_address(0x0800_0109, text.clone(), code),
        "after a movs"
    );
    assert!(
        !is_return_address(0x0800_010B, text.clone(), code),
        "after an add"
    );
    assert!(
        !is_return_address(0x0800_0104, text.clone(), code),
        "no Thumb bit: data"
    );
    assert!(!is_return_address(0x2000_0105, text.clone(), code), "RAM");
    assert!(
        !is_return_address(0x0800_0001, text.clone(), code),
        "start of .text"
    );
    assert!(!is_return_address(0x0800_2001, text, code), "past .text");
}

/// The stack of a panic handler: its copy of the RAM record, then the frames of its callers.
#[repr(C)]
struct PanicStack {
    copy: Record,
    callers: [u32; 6],
}

/// What a panic with these callers makes of the RAM record: the copy, the capture, the reset, as the firmware does it.
fn panic_and_reset(ram: &mut Record, callers: [u32; 6]) {
    let mut stack = PanicStack {
        copy: *ram,
        callers,
    };
    let base = &raw mut stack;
    let scan = call_chain::Stack {
        top: base.addr() + size_of::<PanicStack>(),
        // SAFETY: an aligned word of `stack`, which outlives the scan
        word_at: move |a: usize| unsafe {
            base.cast::<u32>().byte_add(a - base.addr()).read_volatile()
        },
        is_return_address: |word: u32| word >> 24 == 0x08,
    };
    // SAFETY: `stack` is alive, and nothing else uses the copy during the call
    let copy = unsafe { &mut (*base).copy };
    call_chain::capture_panic(copy, Some(5), &ID, &scan, "a panic");
    *ram = stack.copy;
    ram.on_boot(Cause::Software);
}

/// ROB-22: a crash reads the stack it is on, up to that stack's top.
#[test]
fn a_crash_searches_only_the_stack_it_is_on() {
    const TOP: usize = 0x2405_0000;
    let two = Stacks {
        interrupts: 0x2000_0000..0x2000_1C00,
        thread: 0x2400_0000..TOP,
    };
    let end = |address| stacks::search_end(Some(&two), TOP, address);
    for address in [0x2000_0000, 0x2000_1BFC] {
        assert_eq!(end(address), Some(0x2000_1C00), "interrupts {address:#x}");
    }
    for address in [0x2400_0000, TOP - 4] {
        assert_eq!(end(address), Some(TOP), "thread {address:#x}");
    }
    // below each stack, at its top, and in flash
    for address in [0x1FFF_FFFC, 0x2000_1C00, 0x23FF_FFFC, TOP, 0x0800_0000] {
        assert_eq!(end(address), None, "neither {address:#x}");
    }
}

/// ROB-23: the record names the stack that had no room for the registers.
#[test]
fn an_exception_frame_outside_the_stacks_is_explained() {
    const FRAME: usize = 0x20;
    const MSP: u32 = 0xFFFF_FFF1;
    const PSP: u32 = 0xFFFF_FFFD;
    let two = Stacks {
        interrupts: 0x2000_0000..0x2000_1C00,
        thread: 0x2400_0000..0x2405_0000,
    };
    let why = |frame, exc_return| two.no_frame(frame, FRAME, exc_return);
    for (frame, exc_return) in [
        (0x2000_0000, MSP),
        (0x2000_1BE0, MSP),
        (0x2400_0000, PSP),
        (0x2404_FFE0, PSP),
    ] {
        assert_eq!(why(frame, exc_return), None, "whole {frame:#x}");
    }
    let interrupts = Some("the stack of the interrupts overflowed");
    assert_eq!(why(0x1FFF_FFF8, MSP), interrupts);
    let thread = Some("the stack of thread mode overflowed");
    assert_eq!(why(0x23FF_FFF8, PSP), thread);
    let nowhere = Some("the stack pointer is in no stack");
    for (frame, exc_return) in [(0x2405_0000, PSP), (0x3000_0000, MSP)] {
        assert_eq!(why(frame, exc_return), nowhere, "{frame:#x}");
    }
}

/// ROB-22: firmware that never names its stacks has one, and its top does not depend on the address.
#[test]
fn one_stack_ends_at_its_top() {
    for address in [0, 0x2000_0000, 0x2000_7FFC, 0x2400_0000] {
        assert_eq!(
            stacks::search_end(None, 0x2000_8000, address),
            Some(0x2000_8000)
        );
    }
}

/// ROB-21: the handler's copy of the record lies on the stack it searches.
#[test]
fn a_panic_reports_its_own_callers_after_any_crash() {
    const CALLERS: [u32; 6] = [0x0800_0101, 7, 0x0800_0203, 0, 0x2000_0000, 0x0800_0305];
    const FOUND: [u32; 3] = [0x0800_0101, 0x0800_0203, 0x0800_0305];
    // nothing before, a short chain, a full one as after a stack overflow
    for old in [0, 3, STACK_WORDS] {
        for cause in [Cause::Panic, Cause::Fault] {
            let mut ram = Record::empty();
            ram.on_boot(Cause::PowerOn);
            if old > 0 {
                ram.capture(cause, Some(1), &ID, |w| {
                    for i in 0..old as u32 {
                        assert!(w.push_stack(0x0800_1001 + 2 * i));
                    }
                });
                ram.on_boot(Cause::Software);
            }
            panic_and_reset(&mut ram, CALLERS);
            let v = ram.view();
            let crash = v.crash.expect("the panic");
            assert_eq!(crash.stack, FOUND, "after {old} words of a {cause:?}");
            assert_eq!((v.cause, crash.message), (Cause::Panic, "a panic"));

            // and the next one, in other callers
            panic_and_reset(&mut ram, [0x0800_0407, 0, 0, 0, 0, 0]);
            let v = ram.view();
            assert_eq!(v.crash.expect("the second panic").stack, [0x0800_0407_u32]);
        }
    }
}

#[test]
fn a_panic_after_a_clear_reports_its_own_callers() {
    let mut ram = Record::empty();
    ram.on_boot(Cause::PowerOn);
    panic_and_reset(&mut ram, [0x0800_0101; 6]);
    let mut snapshot = Snapshot::new(ram);
    snapshot.clear_snapshot();
    ram = snapshot.record;
    assert!(ram.view().crash.is_none());
    panic_and_reset(&mut ram, [0x0800_0203, 0, 0, 0, 0, 0]);
    assert_eq!(
        ram.view().crash.expect("the panic").stack,
        [0x0800_0203_u32]
    );
}

fn rescue_due(r: &Record) -> bool {
    RescuePolicy::DEFAULT.rescue_due(&r.view())
}

#[test]
fn three_crashes_in_a_row_call_for_the_rescue() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    for n in 1..=3 {
        fault(&mut r, Some(20));
        r.on_boot(Cause::Software);
        assert_eq!(r.view().abnormal_streak, n, "crash {n} counts");
        assert_eq!(rescue_due(&r), n == 3, "rescue only at the third crash");
    }
}

#[test]
fn panic_lockup_and_watchdog_count_together() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    r.capture(Cause::Panic, Some(21), &ID, |_| {});
    r.on_boot(Cause::Software);
    r.on_boot(Cause::Lockup);
    assert!(!rescue_due(&r), "two abnormal resets are not enough");
    r.on_boot(Cause::Watchdog);
    let v = r.view();
    assert_eq!((v.abnormal_streak, v.watchdog_streak), (3, 1));
    assert!(
        rescue_due(&r),
        "a panic, a lockup and a watchdog reset are three in a row"
    );
}

#[test]
fn healthy_mark_ends_the_crash_run_only() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    r.on_boot(Cause::Watchdog);
    r.on_boot(Cause::Watchdog);
    r.healthy();
    assert!(r.is_valid(), "the mark seals the record");
    let v = r.view();
    assert_eq!((v.abnormal_streak, v.watchdog_streak), (0, 2));
    r.on_boot(Cause::Fault);
    r.on_boot(Cause::Fault);
    assert!(!rescue_due(&r), "two crashes after the mark");
}

#[test]
fn watchdog_resets_after_the_healthy_mark_still_call_for_the_rescue() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    for n in 1..=3 {
        r.healthy();
        r.on_boot(Cause::Watchdog);
        assert_eq!(rescue_due(&r), n == 3, "watchdog reset {n}");
    }
}

#[test]
fn other_resets_end_both_runs() {
    for cause in [
        Cause::PowerOn,
        Cause::Brownout,
        Cause::Pin,
        Cause::Software,
        Cause::Updated,
        Cause::Undetermined,
    ] {
        let mut r = Record::empty();
        r.on_boot(Cause::PowerOn);
        r.on_boot(Cause::Watchdog);
        r.on_boot(Cause::Watchdog);
        r.on_boot(cause);
        let v = r.view();
        assert_eq!(
            (v.abnormal_streak, v.watchdog_streak),
            (0, 0),
            "{cause:?} ends the runs"
        );
    }
}

#[test]
fn start_over_gives_the_firmware_its_tries_again() {
    let mut r = Record::empty();
    r.on_boot(Cause::PowerOn);
    for _ in 0..3 {
        r.on_boot(Cause::Watchdog);
    }
    assert!(rescue_due(&r), "three watchdog resets");
    r.start_over();
    assert!(r.is_valid(), "start_over seals the record");
    assert!(
        !rescue_due(&r),
        "the rescue does not repeat at the next boot"
    );
    let v = r.view();
    assert_eq!((v.abnormal_streak, v.watchdog_streak), (0, 0));
}

#[test]
fn healthy_on_garbage_starts_a_valid_record() {
    let mut r = garbage(9);
    r.healthy();
    assert!(
        r.is_valid(),
        "a mark on garbage leaves a valid empty record"
    );
    assert_eq!(r.view().boot_count, 0);
}

#[test]
fn streaks_saturate() {
    let mut r = Record::empty();
    r.abnormal_streak = u32::MAX;
    r.watchdog_streak = u32::MAX;
    r.seal();
    r.on_boot(Cause::Watchdog);
    let v = r.view();
    assert_eq!((v.abnormal_streak, v.watchdog_streak), (u32::MAX, u32::MAX));
}

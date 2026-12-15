//! The feeding rule on the host.

use super::*;

#[test]
fn feeds_when_every_heart_beat() {
    let (a, b) = (Heartbeat::new(), Heartbeat::new());
    a.beat();
    b.beat();
    b.beat();
    assert_eq!(decide(&[&a, &b], true), Decision::Feed, "both beat");
}

#[test]
fn a_silent_heart_skips_the_feed_and_is_named() {
    let (a, b, c) = (Heartbeat::new(), Heartbeat::new(), Heartbeat::new());
    a.beat();
    assert_eq!(
        decide(&[&a, &b, &c], true),
        Decision::Skip(1),
        "b is the first silent heart"
    );
}

#[test]
fn each_period_is_judged_on_its_own_beats() {
    let (a, b) = (Heartbeat::new(), Heartbeat::new());
    a.beat();
    b.beat();
    assert_eq!(decide(&[&a, &b], true), Decision::Feed, "first period");
    a.beat();
    assert_eq!(
        decide(&[&a, &b], true),
        Decision::Skip(1),
        "b's beat of the first period does not count twice"
    );
    b.beat();
    assert_eq!(
        decide(&[&a, &b], true),
        Decision::Skip(0),
        "a's beat was cleared by the skipped period too"
    );
    a.beat();
    b.beat();
    assert_eq!(decide(&[&a, &b], true), Decision::Feed, "both again");
}

#[test]
fn asked_to_stop_wins() {
    let a = Heartbeat::new();
    a.beat();
    assert_eq!(
        decide(&[&a], false),
        Decision::Stop,
        "every heart beat, but the firmware asks to stop"
    );
    assert_eq!(
        decide(&[&a], false),
        Decision::Stop,
        "a silent heart changes nothing"
    );
}

#[test]
fn no_hearts_feed() {
    assert_eq!(
        decide(&[], true),
        Decision::Feed,
        "a firmware without loops to watch"
    );
}

#[test]
fn rule_needs_three_feeds_per_timeout() {
    let rule = Rule::new(Duration::from_millis(750), Duration::from_millis(250));
    assert_eq!(rule.timeout, Duration::from_millis(750));
    let short = std::panic::catch_unwind(|| {
        Rule::new(Duration::from_millis(749), Duration::from_millis(250))
    });
    assert!(short.is_err(), "749 ms is less than three feeds of 250 ms");
    let zero = std::panic::catch_unwind(|| Rule::new(Duration::from_millis(1), Duration::ZERO));
    assert!(zero.is_err(), "a feed period of zero");
}

#[cfg(feature = "rp235x")]
#[test]
fn rp235x_load_is_in_microseconds_up_to_24_bits() {
    use rp235x::{TIMEOUT_MAX, load};
    assert_eq!(load(Duration::from_secs(2)), 2_000_000);
    assert_eq!(load(TIMEOUT_MAX), 0x00FF_FFFF);
    assert!(
        std::panic::catch_unwind(|| load(TIMEOUT_MAX + Duration::from_micros(1))).is_err(),
        "over 24 bits"
    );
    assert!(
        std::panic::catch_unwind(|| load(Duration::ZERO)).is_err(),
        "zero"
    );
}

#[test]
fn a_wait_on_the_outside_is_alive_until_the_next_beat() {
    let (a, b) = (Heartbeat::new(), Heartbeat::new());
    a.waiting();
    b.beat();
    assert_eq!(
        decide(&[&a, &b], true),
        Decision::Feed,
        "a waits on the host"
    );
    b.beat();
    assert_eq!(
        decide(&[&a, &b], true),
        Decision::Feed,
        "the wait lasts over periods"
    );
    a.beat();
    b.beat();
    assert_eq!(
        decide(&[&a, &b], true),
        Decision::Feed,
        "a beat ends the wait"
    );
    b.beat();
    assert_eq!(
        decide(&[&a, &b], true),
        Decision::Skip(0),
        "a is silent again after its beat"
    );
}

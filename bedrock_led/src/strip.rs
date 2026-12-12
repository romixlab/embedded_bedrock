//! Strip effects for addressable pixels (DEV-21): rainbow, wave, reactive ripple and colour breath, next to the
//! status LED's breath and blink.
//!
//! Every effect is a pure function of a [Phase] (shared time folded onto the effect's period), a pixel index and its
//! parameters, and returns an [Rgb]. Nothing is stored, so two boards, or both halves of a keyboard, that read the
//! same shared clock show the same picture without passing anything around, and a pixel can be drawn in any order.
//!
//! Brightness is perceptual, as everywhere in this crate: an [Rgb] channel is a level 0..=65535 on the scale
//! [Animation](crate::Animation::level) uses, a `peak` (0..=255) goes through [scale](crate::scale) per channel, and
//! [Rgb::duty] maps a channel to PWM or a pixel's byte with [duty](crate::duty), gamma 2. Peak 0 gives black.
//!
//! Times are exact_units: periods and ages [Millis], shared time `UnixMicros<u64>`, the same as bedrock_sync's
//! `shared_now`. All per-pixel math is u32; the one 64-bit remainder is [Phase::at], once per frame.

use exact_units::origins::UnixMicros;
use exact_units::prefix::One;
use exact_units::units::{Per, Second};
use exact_units::{Fixed, Millis};

use crate::{FULL, ease, scale};

exact_units::unit! {
    /// A pixel of a strip: a counted thing of its own, so an index, a count and a speed cannot be mixed up with a
    /// time or a plain number.
    pub struct Pixel = "px", base;
}

/// A pixel index or a count of pixels.
pub type Pixels = Fixed<Pixel, One, u16>;
/// Pixels per second, a ripple's speed.
pub type PixelRate = Fixed<Per<Pixel, Second>, One, u16>;

/// Declares a duration or a length that cannot be 0: `new` is the checked constructor, so no effect has to
/// invent a value for a 0 it was handed.
macro_rules! non_zero {
    ($(#[$doc:meta])* $name:ident($inner:ty, $raw:ty)) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $name($inner);

        impl $name {
            /// `None` for 0.
            pub const fn new(value: $inner) -> Option<Self> {
                if value.get() == 0 { None } else { Some(Self(value)) }
            }

            /// The value, never 0.
            pub const fn get(self) -> $inner {
                self.0
            }

            fn raw(self) -> $raw {
                self.0.get()
            }
        }
    };
}

non_zero! {
    /// The period of an effect: more than 0 ms.
    Period(Millis<u32>, u32)
}
non_zero! {
    /// How long a ripple lives: more than 0 ms.
    Lifetime(Millis<u16>, u16)
}
non_zero! {
    /// A number of pixels that cannot be 0: a strip's length, a wavelength, a ring's width.
    Length(Pixels, u16)
}

/// A colour as perceptual levels, 0..=65535 per channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Rgb {
    pub r: u16,
    pub g: u16,
    pub b: u16,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    /// A colour from 8-bit perceptual levels (255 is full).
    pub const fn from_u8(r: u8, g: u8, b: u8) -> Self {
        Rgb {
            r: r as u16 * 257,
            g: g as u16 * 257,
            b: b as u16 * 257,
        }
    }

    /// Every channel times `level` (0..=65535).
    fn times(self, level: u32) -> Self {
        let f = |c: u16| (c as u32 * level.min(FULL) / FULL) as u16;
        Rgb {
            r: f(self.r),
            g: f(self.g),
            b: f(self.b),
        }
    }

    /// A peak brightness (0..=255) applied to each channel.
    pub fn scaled(self, peak: u8) -> Self {
        let f = |c: u16| scale(c as u32, peak) as u16;
        Rgb {
            r: f(self.r),
            g: f(self.g),
            b: f(self.b),
        }
    }

    /// Each channel as a duty (gamma 2) of `max_duty` (at most 65536).
    pub fn duty(self, max_duty: u32) -> [u32; 3] {
        [self.r, self.g, self.b].map(|c| crate::duty(c as u32, max_duty))
    }

    /// Whether every channel is off.
    pub fn is_black(self) -> bool {
        self == Rgb::BLACK
    }
}

/// Where in an effect's period shared time is: one full u32 wrap is one period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Phase(pub u32);

impl Phase {
    /// The phase at shared time `t` for an effect of `period`, with cycles starting on whole multiples of the period
    /// since the Unix epoch like [Animation::align](crate::Animation::align).
    /// One 64-bit remainder: call it once per frame, not per pixel.
    pub fn at(t: UnixMicros<u64>, period: Period) -> Self {
        let period_us = period.raw() as u64 * 1000;
        let pos = t.raw() % period_us;
        // pos < period_us < 2^42: scale in u64, the quotient is below 2^32
        Phase(((pos << 32) / period_us) as u32)
    }

    /// 16 bits of the phase, 0..=65535 per period.
    fn q16(self) -> u32 {
        self.0 >> 16
    }

    /// The phase moved back by `frac` of a period (Q16), for a pixel that runs behind.
    fn behind(self, frac: u32) -> Phase {
        Phase(self.0.wrapping_sub(frac << 16))
    }
}

/// Triangle 0 -> 65535 -> 0 over a phase, then eased: the shape of [Mode::Breath](crate::Mode), to the last bit.
fn breath_level(phase: Phase) -> u32 {
    let p = phase.0 >> 15; // 0..131072
    ease(if p < 65536 { p } else { 131071 - p })
}

/// The pixel's share of one turn (Q16) when `count` pixels share it: an index past `count` wraps, the pattern
/// repeats every `count` pixels.
fn spread(index: Pixels, count: Length) -> u32 {
    let count = count.raw() as u32;
    (index.get() as u32 % count) * 65536 / count
}

/// Fully saturated colour of `hue` (Q16, one turn), red at 0, green at a third, blue at two thirds, at full level.
pub fn hue(hue: u32) -> Rgb {
    let h = (hue & 0xffff) * 6; // 0..393210, six segments of 65536
    let (seg, rise) = (h >> 16, (h & 0xffff).min(FULL));
    let rise = rise as u16;
    let fall = (FULL - rise as u32) as u16;
    const F: u16 = FULL as u16;
    match seg {
        0 => Rgb {
            r: F,
            g: rise,
            b: 0,
        },
        1 => Rgb {
            r: fall,
            g: F,
            b: 0,
        },
        2 => Rgb {
            r: 0,
            g: F,
            b: rise,
        },
        3 => Rgb {
            r: 0,
            g: fall,
            b: F,
        },
        4 => Rgb {
            r: rise,
            g: 0,
            b: F,
        },
        _ => Rgb {
            r: F,
            g: 0,
            b: fall,
        },
    }
}

/// Rainbow: the hue turns once per period and `cycles` full rainbows are spread over `count` pixels (0 cycles give
/// every pixel the same hue). Pixel `index` runs `index / count * cycles` of a turn ahead.
pub fn rainbow(phase: Phase, index: Pixels, count: Length, cycles: u8, peak: u8) -> Rgb {
    let ahead = spread(index, count) * cycles as u32;
    hue(phase.q16().wrapping_add(ahead)).scaled(peak)
}

/// Wave: a soft band of `colour` travelling along the strip once per period, `wavelength` pixels from crest to crest.
/// Pixel `index` runs `index / wavelength` of a turn behind, so the band moves towards higher
/// indices.
pub fn wave(phase: Phase, index: Pixels, wavelength: Length, colour: Rgb, peak: u8) -> Rgb {
    let behind = spread(index, wavelength);
    colour
        .times(breath_level(phase.behind(behind)))
        .scaled(peak)
}

/// Colour breath: the whole strip fades `colour` up and down together, the same curve as a LED's
/// [Mode::Breath](crate::Mode).
pub fn colour_breath(phase: Phase, colour: Rgb, peak: u8) -> Rgb {
    colour.times(breath_level(phase)).scaled(peak)
}

/// A ripple: a ring of `colour` that starts at pixel `origin` when a key goes down and moves outwards at `speed`
/// pixels per second, `width` pixels wide on each side of its centre, fading out over `lifetime`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Ripple {
    pub origin: Pixels,
    pub colour: Rgb,
    pub speed: PixelRate,
    pub width: Length,
    pub lifetime: Lifetime,
}

impl Ripple {
    /// The ripple's colour at pixel `index`, `age` after it started. Black before it starts (`age` is a duration, so
    /// a press in the future is the caller's to skip), after `lifetime`, and outside the ring.
    pub fn at(&self, index: Pixels, age: Millis<u32>, peak: u8) -> Rgb {
        let life = self.lifetime.raw() as u32;
        let age = age.get();
        if age >= life {
            return Rgb::BLACK;
        }
        // age < life <= 65535 ms, speed <= 65535 px/s: the product is below 2^32, in thousandths of a pixel
        let radius = age * self.speed.get() as u32;
        let dist = index.get().abs_diff(self.origin.get()) as u32 * 1000;
        let delta = radius.abs_diff(dist);
        let band = self.width.raw() as u32 * 1000;
        if delta >= band {
            return Rgb::BLACK;
        }
        // 1 at the centre of the ring, 0 at its edge: Q12 then Q16, below 2^32 in every step
        // the band up to 65535 px wide is 26 bits: both drop the same low bits so that (x << 12) fits u32
        let drop = (32 - band.leading_zeros()).saturating_sub(20);
        let ring = ((((band - delta) >> drop) << 12) / (band >> drop)) << 4;
        let fade = FULL - age * FULL / life;
        self.colour
            .times(ease(ring.min(FULL)) * fade / FULL)
            .scaled(peak)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(us: u64) -> UnixMicros<u64> {
        UnixMicros::from_raw(us)
    }
    fn px(n: u16) -> Pixels {
        Pixels::new(n)
    }
    fn len(n: u16) -> Length {
        Length::new(px(n)).unwrap()
    }
    fn ms(n: u32) -> Millis<u32> {
        Millis::new(n)
    }
    fn at_ms(n: u64, period: u32) -> Phase {
        Phase::at(t(n * 1000), Period::new(ms(period)).unwrap())
    }
    const WHITE: Rgb = Rgb::from_u8(255, 255, 255);
    const RED: Rgb = Rgb::from_u8(255, 0, 0);

    #[test]
    fn zero_is_refused_by_the_types() {
        assert!(Period::new(ms(0)).is_none());
        assert!(Lifetime::new(Millis::new(0)).is_none());
        assert!(Length::new(px(0)).is_none());
        assert_eq!(Length::new(px(3)).unwrap().get(), px(3));
    }

    #[test]
    fn wide_ring_does_not_overflow() {
        let r = Ripple {
            origin: px(0),
            colour: WHITE,
            speed: PixelRate::new(1),
            width: len(60000),
            lifetime: Lifetime::new(Millis::new(1000)).unwrap(),
        };
        assert!(r.at(px(30000), ms(10), 255).g > 20000);
        assert!(r.at(px(0), ms(10), 255).g > 60000);
    }

    #[test]
    fn phase_has_the_period() {
        // whole multiples of the period since the epoch are phase 0, wherever the clock is
        assert_eq!(at_ms(0, 2000), Phase(0));
        assert_eq!(at_ms(2000 * 12345, 2000), Phase(0));
        assert_eq!(at_ms(1000, 2000).0, 1 << 31);
        assert_eq!(at_ms(500, 2000).0, 1 << 30);
        // one period later, the same
        for off in [0, 1, 333, 1999] {
            assert_eq!(at_ms(off, 2000), at_ms(off + 2000 * 777, 2000));
        }
    }

    #[test]
    fn phase_is_continuous() {
        // 1 ms steps move the phase by one period / 2000, the last step wraps
        let step = (1u64 << 32) / 2000;
        let mut last = at_ms(0, 2000).0;
        for n in 1..=4000 {
            let p = at_ms(n, 2000).0;
            assert!(p.wrapping_sub(last).abs_diff(step as u32) <= 1, "{n}");
            last = p;
        }
    }

    #[test]
    fn rainbow_is_continuous_and_periodic() {
        let mut last = rainbow(at_ms(0, 3000), px(5), len(30), 1, 255);
        for n in 1..=3000 {
            let c = rainbow(at_ms(n, 3000), px(5), len(30), 1, 255);
            // 1 ms of a 3 s turn moves a hue by 6 / 3000 of the range: no jumps, wrap included
            for (a, b) in [(last.r, c.r), (last.g, c.g), (last.b, c.b)] {
                assert!((a as i32 - b as i32).abs() < 300, "{n}: {last:?} {c:?}");
            }
            last = c;
        }
        assert_eq!(
            rainbow(at_ms(0, 3000), px(5), len(30), 1, 255),
            rainbow(at_ms(3000, 3000), px(5), len(30), 1, 255)
        );
    }

    #[test]
    fn rainbow_runs_across_the_strip() {
        let p = Phase(0);
        assert_eq!(rainbow(p, px(0), len(30), 1, 255), RED);
        // a third of the strip is green, two thirds blue
        assert_eq!(rainbow(p, px(10), len(30), 1, 255).g, 65535);
        assert!(rainbow(p, px(20), len(30), 1, 255).b >= 65534);
        // two rainbows: pixel 15 of 30 is back at red
        assert!(rainbow(p, px(15), len(30), 2, 255).r >= 65534);
        // no cycles or no pixels: one hue
        assert_eq!(
            rainbow(p, px(7), len(30), 0, 255),
            rainbow(p, px(0), len(30), 0, 255)
        );
    }

    #[test]
    fn rainbow_phase_moves_the_hue() {
        // a third of a period on, red has become green
        assert_eq!(
            rainbow(Phase(u32::MAX / 3 + 1), px(0), len(30), 1, 255).g,
            65535
        );
    }

    #[test]
    fn hue_covers_the_wheel() {
        for h in 0..=65535 {
            let c = hue(h);
            // never two channels dark, always one full: fully saturated, full value
            let max = c.r.max(c.g).max(c.b);
            let min = c.r.min(c.g).min(c.b);
            assert!(max >= 65534 && min == 0, "{h}: {c:?}");
        }
    }

    #[test]
    fn wave_period_and_travel() {
        let colour = Rgb::from_u8(0, 200, 255);
        // the band is at pixel 0 at phase 1/2 and one wavelength later, at the same pixel again
        let at = |n, i| wave(at_ms(n, 2000), px(i), len(10), colour, 255);
        assert_eq!(at(0, 3), at(2000, 3));
        assert_eq!(at(777, 3), at(777 + 2000 * 9, 3));
        // dark at phase 0 on pixel 0, brightest half a period later
        assert!(at(0, 0).is_black());
        assert_eq!(at(1000, 0), colour);
        // pixel 5 of a wavelength of 10 is half a turn behind: brightest at phase 0
        assert_eq!(at(0, 5), colour);
        // a wavelength on, the same
        assert_eq!(at(321, 4), at(321, 14));
        // the band moves to higher indices: the crest at pixel 0 at t, at pixel 1 a tenth of a period later
        assert_eq!(at(1200, 1), at(1000, 0));
    }

    #[test]
    fn wave_is_continuous() {
        let mut last = wave(at_ms(0, 1000), px(3), len(12), WHITE, 255);
        for n in 1..=1000 {
            let c = wave(at_ms(n, 1000), px(3), len(12), WHITE, 255);
            assert!((c.g as i32 - last.g as i32).abs() < 700, "{n}");
            last = c;
        }
    }

    #[test]
    fn colour_breath_is_the_led_breath() {
        // the same shape and phase as Animation::align on the same shared time
        use crate::{Animation, Mode, SharedTime};
        let mut a = Animation::new(Mode::Breath { period_ms: 3000 });
        for n in (0..6000).step_by(10) {
            a.align(SharedTime {
                us: n * 1000,
                generation: 0,
            });
            let c = colour_breath(at_ms(n, 3000), WHITE, 255);
            // Animation truncates its phase step, worth up to ~60 counts late in a cycle; this phase is exact
            assert!((c.g as i32 - a.level() as i32).abs() <= 80, "{n}");
            assert_eq!((c.r, c.g), (c.g, c.b));
        }
        let top = colour_breath(at_ms(1500, 3000), RED, 255);
        assert_eq!((top.g, top.b), (0, 0));
        assert!(top.r >= 65534);
        assert!(colour_breath(at_ms(0, 3000), RED, 255).is_black());
    }

    #[test]
    fn brightness_zero_is_black() {
        let r = Ripple {
            origin: px(3),
            colour: WHITE,
            speed: PixelRate::new(20),
            width: len(3),
            lifetime: Lifetime::new(Millis::new(1000)).unwrap(),
        };
        for n in (0..3000).step_by(7) {
            let p = at_ms(n, 3000);
            for i in 0..30 {
                assert!(rainbow(p, px(i), len(30), 1, 0).is_black());
                assert!(wave(p, px(i), len(10), WHITE, 0).is_black());
                assert!(colour_breath(p, WHITE, 0).is_black());
                assert!(r.at(px(i), ms(n as u32 % 900), 0).is_black());
            }
        }
        // and a black colour stays black at full peak
        assert!(colour_breath(at_ms(1500, 3000), Rgb::BLACK, 255).is_black());
        assert!(wave(at_ms(1000, 2000), px(0), len(10), Rgb::BLACK, 255).is_black());
    }

    #[test]
    fn peak_is_respected() {
        let top = |peak| {
            (0..3000)
                .step_by(5)
                .flat_map(|n| {
                    let p = at_ms(n, 3000);
                    (0..30).flat_map(move |i| {
                        let c = rainbow(p, px(i), len(30), 1, peak);
                        [c.r, c.g, c.b]
                    })
                })
                .max()
                .unwrap() as u32
        };
        for peak in [1u8, 64, 128, DEFAULT, 255] {
            assert_eq!(top(peak), scale(FULL, peak));
        }
        // same per channel for the others, and as duty: gamma 2, a quarter at 128
        let c = colour_breath(at_ms(1500, 3000), WHITE, 128);
        assert_eq!(c.g as u32, scale(FULL, 128));
        let d = c.duty(65536);
        assert!(d[0].abs_diff(16384) < 200, "{d:?}");
        assert_eq!(d[0], d[1]);
        // never above the peak for any effect
        for n in (0..2000).step_by(3) {
            let w = wave(at_ms(n, 2000), px(4), len(10), WHITE, 100);
            assert!(w.g as u32 <= scale(FULL, 100));
        }
    }
    const DEFAULT: u8 = crate::DEFAULT_PEAK;

    #[test]
    fn ripple_travels_and_fades() {
        let r = Ripple {
            origin: px(10),
            colour: RED,
            speed: PixelRate::new(10),
            width: len(2),
            lifetime: Lifetime::new(Millis::new(2000)).unwrap(),
        };
        let at = |i, age| r.at(px(i), ms(age), 255);
        // at the start the ring is on the origin, nothing farther away
        assert!(at(10, 0).r > 60000);
        assert!(at(14, 0).is_black());
        // after 1 s the ring is 10 px out, on both sides, and the origin is dark
        assert!(at(10, 1000).is_black());
        let (left, right) = (at(0, 1000), at(20, 1000));
        assert_eq!(left, right);
        // faded to half at half the lifetime, centre
        assert!(left.r > 30000 && left.r < 34000, "{left:?}");
        assert_eq!((left.g, left.b), (0, 0));
        // the ring is soft: a pixel next to the centre is dimmer
        assert!(at(21, 1000).r < left.r && at(21, 1000).r > 0);
        // gone after its lifetime, and never lit beyond width
        assert!(r.at(px(20), ms(2000), 255).is_black());
        assert!(at(23, 1000).is_black());
        // the ring moves out: pixel 15 lights up around 0.5 s, not at 0
        let lit: Vec<u32> = (0..2000)
            .step_by(10)
            .filter(|a| !at(15, *a).is_black())
            .collect();
        assert!(
            lit.first().unwrap().abs_diff(300) <= 20 && lit.last().unwrap().abs_diff(700) <= 20,
            "{lit:?}"
        );
    }

    #[test]
    fn ripple_fades_monotonic_at_the_centre() {
        let r = Ripple {
            origin: px(0),
            colour: WHITE,
            speed: PixelRate::new(0),
            width: len(3),
            lifetime: Lifetime::new(Millis::new(1000)).unwrap(),
        };
        // speed 0: the ring stays on the origin and only fades
        let mut last = u16::MAX;
        for a in 0..1000 {
            let c = r.at(px(0), ms(a), 255).g;
            assert!(c <= last, "{a}");
            last = c;
        }
        assert!(last < 100);
    }

    #[test]
    fn nothing_overflows_at_the_extremes() {
        let r = Ripple {
            origin: px(0),
            colour: WHITE,
            speed: PixelRate::new(u16::MAX),
            width: len(u16::MAX),
            lifetime: Lifetime::new(Millis::new(u16::MAX)).unwrap(),
        };
        for age in [0, 1, 65534, 65535, u32::MAX] {
            for i in [0, 1, u16::MAX] {
                let _ = r.at(px(i), ms(age), 255);
            }
        }
        let _ = Phase::at(t(u64::MAX >> 2), Period::new(ms(1)).unwrap());
        let _ = Phase::at(t(u64::MAX), Period::new(ms(u32::MAX)).unwrap());
        let _ = rainbow(Phase(u32::MAX), px(u16::MAX), len(1), u8::MAX, 255);
        let _ = wave(Phase(u32::MAX), px(u16::MAX), len(1), WHITE, 255);
    }
}

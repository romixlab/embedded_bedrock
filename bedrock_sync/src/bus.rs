//! The shared clock of a node on a bus (feature `bus-time`): [BusSync] gives a [Sync] to wire_weaver's
//! `Server::with_time`, so the node follows its bus's time master, or is the master when its clock is the best one.
//!
//! ```ignore
//! pub static SYNC: bedrock_sync::Sync = bedrock_sync::Sync::new(bedrock_sync::Config::DEFAULT);
//! static TIME: ConstStaticCell<NodeTime> = ConstStaticCell::new(NodeTime::new(ww_chorus::time::PERIOD));
//!
//! let server = server.with_time(TIME.take(), BusSync(&SYNC));
//! ```

use ww_chorus::time::{BusClock, HOLDOVER, Steer as BusSteer, TimeSource};
use ww_chorus::ww_chorus_api::TimeQuality;
use ww_si::origins::{DeviceMicros, UnixMicros};

use crate::{Source, State, Steer, Sync};

/// A [Sync] as the clock of its bus's time.
#[derive(Copy, Clone)]
pub struct BusSync(pub &'static Sync);

impl BusClock for BusSync {
    fn source(&self, now: DeviceMicros<u64>) -> Option<TimeSource> {
        self.0.with(|clock, _| {
            if clock.coasts_us(now.raw())? >= u64::from(HOLDOVER.get()) {
                return Some(TimeSource::Free);
            }
            clock.source().map(|source| match source {
                Source::Line(_) => TimeSource::Line,
                Source::Bus => TimeSource::Bus,
                Source::Host => TimeSource::Host,
            })
        })
    }

    fn line_at(&self, local: DeviceMicros<u64>) -> Option<UnixMicros<u64>> {
        self.0
            .with(|clock, _| clock.line_at(local.raw()))
            .map(UnixMicros::from_raw)
    }

    fn steer(&mut self, steer: BusSteer) {
        let point = Steer {
            local_us: steer.local.raw(),
            shared_us: steer.shared.raw(),
            rate_ppb: steer.rate.get(),
            error_us: steer.error.get(),
            steerer: 0,
            // worse than a host's clock: no master with a time of its own sends it
            carried: steer.quality > TimeQuality::HOST,
        };
        // a rate beyond 3 %, the only refusal, leaves the clock on its last line, which then coasts
        if self.0.steer(point, Source::Bus).is_err() {
            #[cfg(feature = "defmt")]
            defmt::warn!("sync: bus rate {} ppb refused", point.rate_ppb);
        }
    }
}

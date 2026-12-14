//! A power cut at every flash word of an upload, on fake flash with the geometries of real parts.
//!
//! The fake takes a step per word written and per byte erased. Every written word is cut. Erases are cut at each byte
//! on small sectors, and on real ones at both ends of each sector erase and at samples between. Release builds cut the
//! written words again for each order of erasing, and take longer documents.

use bedrock_slot_store::SlotStore;
use embassy_futures::block_on;
use ww_settings::fake_flash::{EraseOrder, FakeFlash, FlashOp};

use crate::support::{active, document, previous, upload};

/// Distance of the cuts within an erase on large sectors; prime, so that they fall on every byte of a word.
const ERASE_SAMPLE: u64 = 211;

/// A full run; the tests of a debug build are many times slower.
const FULL: bool = !cfg!(debug_assertions);

struct Rig<const W: usize, const P: usize> {
    sectors: usize,
    ecc: bool,
    order: EraseOrder,
    buffer_len: usize,
}

impl<const W: usize, const P: usize> Rig<W, P> {
    fn store<'a>(
        &self,
        flash: &'a mut FakeFlash<W, P>,
        buffer: &'a mut [u8],
    ) -> SlotStore<'a, &'a mut FakeFlash<W, P>> {
        SlotStore::new(flash, 0..(self.sectors * P) as u32, buffer).unwrap()
    }

    fn upload(&self, flash: &mut FakeFlash<W, P>, bytes: &[u8]) -> bool {
        let mut buffer = vec![0; self.buffer_len];
        block_on(upload(&mut self.store(flash, &mut buffer), bytes, 100)).is_ok()
    }

    /// The active and the previous document after a restart.
    fn restart(&self, flash: &mut FakeFlash<W, P>) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        flash.power_on();
        let before = flash.stats();
        let mut buffer = vec![0; self.buffer_len];
        let found = block_on(async {
            let mut store = self.store(flash, &mut buffer);
            store.scan().await.unwrap();
            (active(&mut store).await, previous(&mut store).await)
        });
        assert_eq!(flash.stats().steps, before.steps, "a scan only reads");
        found
    }

    /// The steps of an upload to cut at, and the steps that write the first header copy.
    fn cuts(&self, flash: &FakeFlash<W, P>, bytes: &[u8]) -> (Vec<u64>, std::ops::Range<u64>) {
        let mut flash = flash.clone();
        flash.record_ops();
        let before = flash.stats().steps;
        assert!(self.upload(&mut flash, bytes));
        let slot_len = (self.sectors * P / 2) as u32;
        let (mut cuts, mut step) = (Vec::new(), 0);
        let mut header = None;
        for op in flash.take_ops() {
            match op {
                FlashOp::Write { offset, bytes } => {
                    let end = step + (bytes.len() / W) as u64;
                    if offset % slot_len < 256 {
                        header.get_or_insert(step..end);
                    }
                    // how sectors are erased changes nothing for the words of the document
                    if FULL || self.order == EraseOrder::Forward || offset % slot_len < 256 {
                        cuts.extend(step..end);
                    }
                    step = end;
                }
                FlashOp::Erase { from, to } => {
                    assert_eq!((to - from) as usize, P, "one sector per step");
                    // a header copy written before was the repair of the active slot
                    header = None;
                    let sector = P as u64;
                    let cut = |k: &u64| {
                        P <= 1024 || *k < 9 || k + 9 > sector || k.is_multiple_of(ERASE_SAMPLE)
                    };
                    cuts.extend((0..sector).filter(cut).map(|k| step + k));
                    step += sector;
                }
            }
        }
        assert_eq!(step, flash.stats().steps - before, "every step is known");
        (cuts, header.unwrap())
    }

    /// Cuts an upload of `new` at each step, restarts, and checks that the document from before or the new one is
    /// whole. Calls `then` with the flash after each restart and what is active there.
    fn cut_everywhere(
        &self,
        flash: &FakeFlash<W, P>,
        new: &[u8],
        mut then: impl FnMut(u64, &FakeFlash<W, P>, Option<Vec<u8>>),
    ) {
        let old = self.restart(&mut flash.clone()).0;
        let (cuts, header) = self.cuts(flash, new);
        for cut in cuts {
            // the header decides: it is cut with many patterns of torn bits
            let seeds: u64 = if header.contains(&cut) { 40 } else { 1 };
            for seed in 1..=seeds {
                let mut flash = flash.clone();
                flash.seed(seed.wrapping_mul(0x1234_5678_9abc_def1));
                // the fake counts from 1: the step left half done
                flash.cut_after(cut + 1);
                assert!(!self.upload(&mut flash, new), "cut {cut} came too late");
                assert!(flash.is_off());
                let (active, previous) = self.restart(&mut flash);
                if active.as_deref() == Some(new) {
                    assert!(cut >= header.start, "active before its header, cut {cut}");
                    assert_eq!(previous, old, "cut {cut}");
                } else {
                    assert!(cut < header.end, "lost after its header, cut {cut}");
                    assert_eq!(active, old, "cut {cut} seed {seed}");
                }
                if seed == 1 {
                    then(cut, &flash, active);
                }
            }
        }
    }

    /// Cuts the first three uploads of a region, each followed by a whole one.
    fn run(&self, lengths: [usize; 4]) {
        let mut flash = FakeFlash::<W, P>::new(0, self.sectors);
        flash.ecc = self.ecc;
        flash.erase_order = self.order;
        let last = document(99, lengths[3]);
        for (n, len) in lengths.into_iter().take(3).enumerate() {
            let new = document(n as u32 + 1, len);
            self.cut_everywhere(&flash, &new, |cut, flash, active| {
                let mut flash = flash.clone();
                assert!(self.upload(&mut flash, &last), "after a cut at {cut}");
                assert_eq!(self.restart(&mut flash), (Some(last.clone()), active));
                assert_eq!(flash.stats().rewrites, 0, "a word was written twice");
            });
            assert!(self.upload(&mut flash, &new));
        }
    }

    /// Cuts an upload, and the one after the restart too: what was active in between stays whole.
    fn run_twice(&self, lengths: [usize; 3], every: u64) {
        let mut flash = FakeFlash::<W, P>::new(0, self.sectors);
        flash.ecc = self.ecc;
        flash.erase_order = self.order;
        let [old, new, last] = [0, 1, 2].map(|n| document(n as u32 + 1, lengths[n]));
        assert!(self.upload(&mut flash, &old));
        let (cuts, header) = self.cuts(&flash, &new);
        self.cut_everywhere(&flash, &new, |cut, flash, active| {
            // each cut around the headers, samples of the others
            if cut + 20 < header.start && !cut.is_multiple_of(every) {
                return;
            }
            assert!(active.is_some());
            self.cut_everywhere(flash, &last, |_, _, _| {});
        });
        assert!(cuts.len() as u64 > 2 * every);
    }
}

const ORDERS: [EraseOrder; 3] = [
    EraseOrder::Forward,
    EraseOrder::Backward,
    EraseOrder::Random,
];

/// Sectors of 256 and 512 bytes: headers and document in different sectors, a cut at each byte of each erase.
#[test]
fn small_sectors_every_step() {
    for order in ORDERS {
        for ecc in [false, true] {
            let rig = Rig::<8, 256> {
                sectors: 8,
                ecc,
                order,
                buffer_len: 64,
            };
            rig.run([300, 0, 768, 100]);
            let rig = Rig::<4, 512> {
                sectors: 4,
                ecc,
                order,
                buffer_len: 256,
            };
            rig.run([700, 100, 300, 768]);
        }
    }
}

#[test]
fn two_cuts_in_a_row() {
    for order in ORDERS {
        for ecc in [false, true] {
            let rig = Rig::<8, 256> {
                sectors: 4,
                ecc,
                order,
                buffer_len: 64,
            };
            rig.run_twice([100, 200, 150], 47);
            // a header in one word: a torn one has random bits all over
            let rig = Rig::<32, 512> {
                sectors: 2,
                ecc,
                order,
                buffer_len: 64,
            };
            rig.run_twice([100, 200, 150], 47);
        }
    }
}

#[test]
fn stm32g0_geometry() {
    for order in ORDERS {
        let rig = Rig::<8, 2048> {
            sectors: 6,
            ecc: true,
            order,
            buffer_len: 256,
        };
        rig.run([3000, 5800, 1000, 2000]);
    }
}

/// The flash word of an STM32H7; its 128 KiB sectors only make the erase longer, 4 KiB keep the run short.
#[test]
fn stm32h7_word() {
    for order in ORDERS {
        let rig = Rig::<32, 4096> {
            sectors: 4,
            ecc: true,
            order,
            buffer_len: 256,
        };
        rig.run([3000, 7900, 1000, 2000]);
    }
}

/// An RP2350's QSPI flash as its driver shows it: bytes, 4 KiB sectors, no ECC.
#[test]
fn rp2350_geometry() {
    for order in ORDERS {
        let rig = Rig::<1, 4096> {
            sectors: 6,
            ecc: false,
            order,
            buffer_len: 256,
        };
        rig.run([300, if FULL { 8192 } else { 4500 }, 1000, 500]);
    }
}

/// A cut `erase_all` leaves whole documents or none.
#[test]
fn erase_all_is_cut_too() {
    for order in ORDERS {
        let rig = Rig::<8, 256> {
            sectors: 4,
            ecc: true,
            order,
            buffer_len: 64,
        };
        let mut flash = FakeFlash::<8, 256>::new(0, 4);
        flash.ecc = true;
        flash.erase_order = order;
        let (old, new) = (document(1, 100), document(2, 200));
        assert!(rig.upload(&mut flash, &old));
        assert!(rig.upload(&mut flash, &new));
        for cut in 0..512 {
            let mut flash = flash.clone();
            flash.cut_after(cut + 1);
            let mut buffer = [0; 64];
            let result = block_on(async {
                let mut store = rig.store(&mut flash, &mut buffer);
                store.scan().await.unwrap();
                store.erase_all().await
            });
            assert!(result.is_err());
            let (active, _) = rig.restart(&mut flash);
            match active {
                // the active document goes last
                Some(active) => assert_eq!(active, new, "cut {cut}"),
                None => assert!(cut >= 256, "cut {cut}"),
            }
            assert!(rig.upload(&mut flash, &old));
            assert_eq!(rig.restart(&mut flash).0.as_ref(), Some(&old));
        }
    }
}

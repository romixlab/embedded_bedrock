//! Flash contents that no upload of this version left: bit flips, weak headers, other formats.

use bedrock_slot_store::{Crc32c, Error, Slot, SlotState, SlotStore};
use embassy_futures::block_on;
use embedded_storage_async::nor_flash::NorFlash;
use exact_units::Bytes;
use ww_settings::fake_flash::FakeFlash;

use crate::support::{active, document, upload};

type Flash = FakeFlash<8, 512>;

const REGION: std::ops::Range<u32> = 0..2048;
const SLOT_LEN: usize = 1024;

/// A region with `old` in slot 0 and `new` in slot 1.
fn image(old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut flash = Flash::new(0, 4);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
        upload(&mut store, old, 64).await.unwrap();
        upload(&mut store, new, 64).await.unwrap();
    });
    flash.image().to_vec()
}

/// What a scan of the image finds: the active document and both slots.
fn scan(image: &[u8]) -> (Option<Vec<u8>>, [SlotState; 2]) {
    let mut flash = Flash::from_image(0, image);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
        store.scan().await.unwrap();
        let states = [store.slot_state(Slot::Zero), store.slot_state(Slot::One)];
        (active(&mut store).await, states)
    })
}

/// A header by the table of the book, for images no store would write.
fn header(format: u8, document: u8, seq: u32, len: u32, crc: u32) -> [u8; 32] {
    let mut out = [0; 32];
    out[..4].copy_from_slice(b"BSLT");
    (out[4], out[5]) = (format, document);
    out[8..12].copy_from_slice(&seq.to_le_bytes());
    out[12..16].copy_from_slice(&len.to_le_bytes());
    out[16..20].copy_from_slice(&crc.to_le_bytes());
    let crc = Crc32c::of(&out[..28]).get();
    out[28..].copy_from_slice(&crc.to_le_bytes());
    out
}

#[test]
fn every_flipped_bit_gives_the_new_or_the_old_document() {
    let (old, new) = (document(1, 60), document(2, 50));
    let whole = image(&old, &new);
    for bit in 0..whole.len() * 8 {
        let mut image = whole.clone();
        image[bit / 8] ^= 1 << (bit % 8);
        let (active, _) = scan(&image);
        let in_new_document = (SLOT_LEN + 256..SLOT_LEN + 256 + new.len()).contains(&(bit / 8));
        let expected = if in_new_document { &old } else { &new };
        assert_eq!(active.as_ref(), Some(expected), "bit {bit}");
    }
}

#[test]
fn garbage_never_gives_a_wrong_document() {
    let (old, new) = (document(1, 600), document(2, 700));
    let whole = image(&old, &new);
    for seed in 0..2000 {
        let noise = document(seed, whole.len());
        let mut image = whole.clone();
        let from = (seed as usize * 37) % image.len();
        let to = (from + 1 + seed as usize % 900).min(image.len());
        image[from..to].copy_from_slice(&noise[from..to]);
        let (active, _) = scan(&image);
        let known = |bytes: &Vec<u8>| *bytes == old || *bytes == new;
        assert!(active.as_ref().is_none_or(known), "seed {seed}");
        assert_eq!(scan(&noise).0, None);
    }
}

#[test]
fn a_header_with_an_impossible_length_is_a_damaged_document() {
    for len in [769, 0x8000_0000, u32::MAX - 255, u32::MAX] {
        let mut image = image(b"old", b"new");
        for copy in 0..2 {
            let at = SLOT_LEN + copy * 64;
            image[at..at + 32].copy_from_slice(&header(1, 0, 9, len, 0));
        }
        let (active, [_, one]) = scan(&image);
        assert_eq!(active.unwrap(), b"old");
        let SlotState::DamagedDocument(seq) = one else {
            panic!("{one:?}");
        };
        assert_eq!(seq.get(), 9);
    }
}

/// A damaged newest document is never brought back, and its number never used again.
#[test]
fn a_damaged_newest_document_is_replaced() {
    let mut image = image(b"old", b"new");
    image[SLOT_LEN + 256] ^= 1;
    let mut flash = Flash::from_image(0, &image);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
        let document = upload(&mut store, b"next", 64).await.unwrap();
        assert_eq!((document.slot(), document.seq().get()), (Slot::One, 3));
        assert_eq!(store.counters().damaged_documents, 1);
    });
    // with both damaged, the older one goes first
    image[256] ^= 1;
    let mut flash = Flash::from_image(0, &image);
    block_on(async {
        let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
        let document = upload(&mut store, b"next", 64).await.unwrap();
        assert_eq!((document.slot(), document.seq().get()), (Slot::Zero, 3));
    });
}

#[test]
fn sequence_numbers_wrap() {
    let mut image = image(b"old", b"new");
    for (slot, seq, bytes) in [(0, u32::MAX - 1, b"old"), (1, u32::MAX, b"new")] {
        for copy in 0..2 {
            let at = slot * SLOT_LEN + copy * 64;
            let header = header(1, 0, seq, 3, Crc32c::of(bytes).get());
            image[at..at + 32].copy_from_slice(&header);
        }
    }
    let mut flash = Flash::from_image(0, &image);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
        store.scan().await.unwrap();
        assert_eq!(active(&mut store).await.unwrap(), b"new");
        for (n, bytes) in [b"0", b"1", b"2"].into_iter().enumerate() {
            let document = upload(&mut store, bytes, 64).await.unwrap();
            assert_eq!(document.seq().get() as usize, n);
            store.scan().await.unwrap();
            assert_eq!(store.active(), Some(document));
        }
    });
}

#[test]
fn slots_of_other_firmware_are_left_alone() {
    for (format, number) in [(2, 0), (1, 1)] {
        let mut image = image(b"old", b"new");
        image[..32].copy_from_slice(&header(format, number, 3, 3, 0));
        let mut flash = Flash::from_image(0, &image);
        let mut buffer = [0; 64];
        block_on(async {
            let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
            store.scan().await.unwrap();
            assert_eq!(active(&mut store).await.unwrap(), b"new");
            let document = number;
            let foreign = SlotState::Foreign { format, document };
            assert_eq!(store.slot_state(Slot::Zero), foreign);
            let refused = store.begin(Bytes::new(1)).await;
            assert_eq!(refused, Err(Error::Foreign(Slot::Zero)));
            assert_eq!(store.counters().foreign_slots, 2);
            assert_eq!(store.counters().refused, 1);
        });
        assert_eq!(flash.image(), image, "nothing was changed");
        block_on(async {
            let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
            store.erase_all().await.unwrap();
            upload(&mut store, b"next", 64).await.unwrap();
            assert_eq!(active(&mut store).await.unwrap(), b"next");
        });
    }
}

/// The header copy a power cut interrupted read well and fails later: without the repair before the erase, an
/// interrupted upload would then have cost both documents.
#[test]
fn a_weak_header_copy_is_repaired_before_the_other_slot_goes() {
    let (old, new) = (document(1, 60), document(2, 50));
    let mut weak = image(&old, &new);
    // only copy 0 of slot 1 is there, `torn` more places were spoiled by cuts
    for torn in 0..4 {
        weak[SLOT_LEN + 64..SLOT_LEN + 256].fill(0xff);
        for place in 1..=torn {
            weak[SLOT_LEN + place * 64] = 0;
        }
        for by_begin in [false, true] {
            let mut flash = Flash::from_image(0, &weak);
            let mut buffer = [0; 64];
            block_on(async {
                let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
                store.scan().await.unwrap();
                if by_begin {
                    store.begin(Bytes::new(10)).await.unwrap();
                    store.erase_step().await.unwrap();
                } else {
                    store.repair().await.unwrap();
                    store.repair().await.unwrap();
                }
                let repaired = u32::from(torn < 3);
                assert_eq!(store.counters().headers_repaired, repaired, "{torn}");
                assert_eq!(store.counters().weak_headers > 0, torn == 3);
            });
            let mut later = flash.image().to_vec();
            later[SLOT_LEN + 4] ^= 0x10;
            let expected = match (torn, by_begin) {
                (0..3, _) => Some(&new),
                (_, false) => Some(&old),
                // three cuts within the few microseconds of three repairs: no place was left
                (_, true) => None,
            };
            assert_eq!(scan(&later).0.as_ref(), expected, "{torn} {by_begin}");
        }
    }
}

/// On flash with ECC, a place can read as erased and still refuse to be programmed: its word was programmed before, with
/// ones or by a supply that was already failing.
#[test]
fn a_repair_passes_over_a_place_that_only_reads_as_erased() {
    let (old, new) = (document(1, 60), document(2, 50));
    let mut weak = image(&old, &new);
    weak[SLOT_LEN + 64..SLOT_LEN + 256].fill(0xff);
    for spoiled in 0..4 {
        let mut flash = Flash::from_image(0, &weak);
        let mut buffer = [0; 64];
        block_on(async {
            for place in 1..=spoiled {
                let at = (SLOT_LEN + place * 64) as u32;
                flash.write(at, &[0xff; 8]).await.unwrap();
            }
            let mut store = SlotStore::new(&mut flash, REGION, &mut buffer).unwrap();
            store.begin(Bytes::new(10)).await.unwrap();
            let counters = store.counters();
            assert_eq!(counters.header_copies_failed, spoiled as u32);
            assert_eq!(counters.headers_repaired, u32::from(spoiled < 3));
            assert_eq!(counters.weak_headers, u32::from(spoiled == 3));
        });
        assert_eq!(scan(flash.image()).0.as_ref(), Some(&new), "{spoiled}");
    }
}

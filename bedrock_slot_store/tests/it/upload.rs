//! Uploads and reads without faults.

use bedrock_slot_store::{ConfigError, Crc32c, Erase, Slot, SlotState, SlotStore};
use embassy_futures::block_on;
use exact_units::Bytes;
use ww_settings::fake_flash::{FakeFlash, FlashOp};

use crate::support::{Faulty, active, document, erase, previous, read_whole, upload};

/// Uploads documents of many lengths in many chunk sizes and reads them after a restart.
fn lengths_and_chunks<const W: usize, const P: usize>(buffer_len: usize) {
    let mut flash = FakeFlash::<W, P>::new(0, 4);
    flash.ecc = true;
    let capacity = 2 * P - 256;
    let mut before = None;
    block_on(async {
        let lengths = [0, 1, 31, 32, 33, 255, 256, 257, P - 256, P - 255, capacity];
        for (n, len) in lengths.into_iter().enumerate() {
            let chunk = [1, 7, W, 64, 100, 1000, 4096][n % 7];
            let bytes = document(n as u32, len);
            let mut buffer = vec![0; buffer_len];
            let mut store = SlotStore::new(&mut flash, 0..4 * P as u32, &mut buffer).unwrap();
            assert_eq!(store.capacity().get() as usize, capacity);
            store.scan().await.unwrap();
            assert_eq!(active(&mut store).await, before);
            let committed = upload(&mut store, &bytes, chunk).await.unwrap();
            assert_eq!(store.active(), Some(committed));
            assert_eq!(committed.seq().get() as usize, n + 1);
            assert_eq!(committed.is_empty(), len == 0);
            assert_eq!(active(&mut store).await.as_ref(), Some(&bytes));
            assert_eq!(previous(&mut store).await, before);
            assert_eq!(store.counters().commits, 1);
            before = Some(bytes);
        }
    });
    assert_eq!(flash.stats().rewrites, 0);
}

#[test]
fn g0_geometry() {
    lengths_and_chunks::<8, 2048>(256);
    lengths_and_chunks::<8, 2048>(8);
}

#[test]
fn h7_geometry() {
    lengths_and_chunks::<32, 4096>(256);
    lengths_and_chunks::<32, 131_072>(1024);
}

#[test]
fn rp2350_geometry() {
    lengths_and_chunks::<1, 4096>(256);
    lengths_and_chunks::<1, 4096>(100);
}

#[test]
fn qspi_pages_are_programmed_once_and_only_needed_sectors_erased() {
    let mut flash = FakeFlash::<1, 4096>::new(0, 8);
    flash.record_ops();
    let mut buffer = [0; 256];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 0..32768, &mut buffer).unwrap();
        upload(&mut store, &document(1, 5000), 99).await.unwrap();
    });
    let mut pages = Vec::new();
    let mut erased = Vec::new();
    for op in flash.take_ops() {
        match op {
            FlashOp::Erase { from, to } => erased.push(from..to),
            FlashOp::Write { offset, bytes } if offset >= 256 => {
                assert_eq!(offset % 256, 0);
                assert!(bytes.len() <= 256);
                pages.push(offset / 256);
            }
            FlashOp::Write { .. } => {}
        }
    }
    assert_eq!(pages, (1..21).collect::<Vec<_>>());
    assert_eq!(erased, [0..4096, 4096..8192]);
}

#[test]
fn reads_at_any_offset_through_a_read_unit() {
    let bytes = document(3, 101);
    let mut buffer = [0; 64];
    block_on(async {
        let flash = Faulty::<_, 16>::new(FakeFlash::<8, 512>::new(0, 2));
        let mut store = SlotStore::new(flash, 0..1024, &mut buffer).unwrap();
        let document = upload(&mut store, &bytes, 10).await.unwrap();
        for at in 0..=bytes.len() {
            for len in 0..40 {
                let mut out = vec![0xaa; len];
                let got = store.read(&document, Bytes::new(at as u32), &mut out).await;
                let end = (at + len).min(bytes.len());
                assert_eq!(got.unwrap(), &bytes[at..end], "{len} bytes at {at}");
            }
        }
    });
}

#[test]
fn the_active_document_is_readable_during_an_upload() {
    let (old, new) = (document(1, 700), document(2, 900));
    let mut flash = FakeFlash::<8, 512>::new(0, 8);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 0..4096, &mut buffer).unwrap();
        upload(&mut store, &old, 64).await.unwrap();
        store.begin(Bytes::new(900)).await.unwrap();
        while store.erase_step().await.unwrap() == Erase::More {
            assert_eq!(active(&mut store).await.as_ref(), Some(&old));
        }
        for chunk in new.chunks(50) {
            store.write(chunk).await.unwrap();
            assert_eq!(active(&mut store).await.as_ref(), Some(&old));
        }
        let candidate = store.verify(Crc32c::of(&new)).await.unwrap();
        assert_eq!(read_whole(&mut store, &candidate).await, new);
        assert_eq!(active(&mut store).await.as_ref(), Some(&old));
        assert_eq!(store.commit(Crc32c::of(&new)).await, Ok(candidate));
        assert_eq!(active(&mut store).await, Some(new));
        assert_eq!(previous(&mut store).await, Some(old));
    });
}

#[test]
fn a_document_refused_after_verify_leaves_the_old_one() {
    let mut flash = FakeFlash::<8, 512>::new(0, 4);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 0..2048, &mut buffer).unwrap();
        upload(&mut store, b"old", 64).await.unwrap();
        erase(&mut store, 3).await.unwrap();
        store.write(b"bad").await.unwrap();
        store.verify(Crc32c::of(b"bad")).await.unwrap();
        store.abort();
        store.scan().await.unwrap();
        assert_eq!(active(&mut store).await.unwrap(), b"old");
        assert_eq!(store.slot_state(Slot::One), SlotState::Erased);
    });
}

#[test]
fn mapped_bytes_are_the_document() {
    let bytes = document(9, 701);
    let mut flash = FakeFlash::<8, 512>::new(0, 8);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 2048..4096, &mut buffer).unwrap();
        let document = upload(&mut store, &bytes, 64).await.unwrap();
        assert_eq!(store.bytes(&document), None, "no mapping given");
    });
    // the image stands still from here on: scans don't write
    let image = flash.image().to_vec();
    let end = 2048 + 256 + bytes.len();
    assert_eq!(image[end..end + 3], [0xff; 3], "the last word is padded");
    block_on(async {
        let store = SlotStore::new(&mut flash, 2048..4096, &mut buffer).unwrap();
        // SAFETY: `image` outlives the store and holds the same bytes as the flash, which isn't written
        let mut store = unsafe { store.with_mapping(image.as_ptr() as usize) };
        store.scan().await.unwrap();
        let document = store.active().unwrap();
        assert_eq!(document.offset(), 2048 + 256);
        assert_eq!(store.bytes(&document), Some(&bytes[..]));
        store.erase_all().await.unwrap();
        assert_eq!(store.bytes(&document), None);
    });
}

#[test]
fn erase_all_discards_both() {
    let mut flash = FakeFlash::<8, 512>::new(0, 4);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 0..2048, &mut buffer).unwrap();
        upload(&mut store, b"one", 64).await.unwrap();
        upload(&mut store, b"two", 64).await.unwrap();
        store.erase_all().await.unwrap();
        assert_eq!(store.active(), None);
        store.scan().await.unwrap();
        assert_eq!(store.slot_state(Slot::Zero), SlotState::Erased);
        assert_eq!(store.slot_state(Slot::One), SlotState::Erased);
        upload(&mut store, b"three", 64).await.unwrap();
        assert_eq!(active(&mut store).await.unwrap(), b"three");
    });
}

#[test]
fn unsuitable_regions_and_buffers_are_refused() {
    let new = |range, len| {
        let mut buffer = vec![0; len];
        SlotStore::new(FakeFlash::<8, 256>::new(0, 8), range, &mut buffer).err()
    };
    assert_eq!(new(0..2048, 64), None);
    assert_eq!(new(0..1024, 8), None);
    assert_eq!(new(8..1032, 64), Some(ConfigError::NotAligned));
    assert_eq!(new(0..1000, 64), Some(ConfigError::NotAligned));
    assert_eq!(new(0..768, 64), Some(ConfigError::NotAligned));
    assert_eq!(new(1024..3072, 64), Some(ConfigError::OutOfFlash));
    assert_eq!(new(0..512, 64), Some(ConfigError::TooSmall));
    assert_eq!(new(512..512, 64), Some(ConfigError::TooSmall));
    assert_eq!(new(0..2048, 0), Some(ConfigError::Buffer));
    assert_eq!(new(0..2048, 60), Some(ConfigError::Buffer));
}

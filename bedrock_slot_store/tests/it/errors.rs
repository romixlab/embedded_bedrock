//! Each error, its counter, and what it leaves.

use std::task::{Context, Poll, Waker};

use bedrock_slot_store::{Counters, Crc32c, Erase, Error, Slot, SlotStore};
use embassy_futures::block_on;
use exact_units::Bytes;
use ww_settings::fake_flash::{FakeError, FakeFlash};

use crate::support::{Faulty, FaultyError, Op, active, document, erase, previous, upload};

type Flash = FakeFlash<8, 512>;

const INJECTED: Error<FaultyError<FakeError>> = Error::Flash(FaultyError::Injected);

#[test]
fn calls_out_of_order_leave_the_upload() {
    let mut flash = Flash::new(0, 4);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 0..2048, &mut buffer).unwrap();
        let crc = Crc32c::of(b"keymap");
        assert_eq!(store.erase_step().await, Err(Error::OutOfOrder));
        assert_eq!(store.write(b"x").await, Err(Error::OutOfOrder));
        assert_eq!(store.verify(crc).await, Err(Error::OutOfOrder));
        assert_eq!(store.commit(crc).await, Err(Error::OutOfOrder));
        let (len, capacity) = (Bytes::new(769), Bytes::new(768));
        assert_eq!(
            store.begin(len).await,
            Err(Error::TooLong { len, capacity })
        );
        store.begin(Bytes::new(6)).await.unwrap();
        assert_eq!(store.write(b"x").await, Err(Error::OutOfOrder));
        assert_eq!(store.erase_step().await, Ok(Erase::Done));
        assert_eq!(store.erase_step().await, Err(Error::OutOfOrder));
        store.write(b"key").await.unwrap();
        let missing = Bytes::new(3);
        assert_eq!(store.write(b"maps").await, Err(Error::Overrun { missing }));
        assert_eq!(store.commit(crc).await, Err(Error::Incomplete { missing }));
        store.write(b"map").await.unwrap();
        let document = store.commit(crc).await.unwrap();
        let mut out = [0; 4];
        let end = store.read(&document, Bytes::new(6), &mut out).await;
        assert_eq!(end, Ok(&[][..]));
        let beyond = store.read(&document, Bytes::new(7), &mut out).await;
        assert_eq!(beyond, Err(Error::OutOfRange));
        upload(&mut store, b"1", 1).await.unwrap();
        upload(&mut store, b"2", 1).await.unwrap();
        let stale = store.read(&document, Bytes::new(0), &mut out).await;
        assert_eq!(stale, Err(Error::Stale));
        let expected = Counters {
            commits: 3,
            refused: 11,
            ..Counters::default()
        };
        assert_eq!(*store.counters(), expected);
    });
}

#[test]
fn a_wrong_checksum_drops_the_upload() {
    let mut flash = Flash::new(0, 4);
    let mut buffer = [0; 64];
    block_on(async {
        let mut store = SlotStore::new(&mut flash, 0..2048, &mut buffer).unwrap();
        upload(&mut store, b"old", 8).await.unwrap();
        for verified in [false, true] {
            erase(&mut store, 3).await.unwrap();
            store.write(b"new").await.unwrap();
            let (found, expected) = (Crc32c::of(b"new"), Crc32c::of(b"now"));
            if verified {
                store.verify(found).await.unwrap();
            }
            let mismatch = Err(Error::CrcMismatch { expected, found });
            assert_eq!(store.commit(expected).await, mismatch);
            assert_eq!(store.commit(found).await, Err(Error::OutOfOrder));
        }
        assert_eq!(store.counters().crc_mismatches, 2);
        store.scan().await.unwrap();
        assert_eq!(active(&mut store).await.unwrap(), b"old");
    });
}

/// Fails each single operation of an upload in turn: the old or the new document is active, and the next upload works.
#[test]
fn every_flash_error_leaves_a_whole_document() {
    let (old, new) = (document(1, 900), document(2, 1100));
    for op in [Op::Read, Op::Write, Op::Erase] {
        for skip in 0.. {
            let mut buffer = [0; 64];
            let done = block_on(async {
                let flash = Faulty::<_, 8>::new(Flash::new(0, 8));
                let mut store = SlotStore::new(flash, 0..4096, &mut buffer).unwrap();
                upload(&mut store, &old, 64).await.unwrap();
                store.flash().fail(op, skip, 1);
                let result = upload(&mut store, &new, 64).await;
                let unused = std::mem::take(&mut store.flash().fails) == 1;
                match result {
                    // a header copy that can't be written is replaced by the next one
                    Ok(_) if unused => assert_eq!(store.counters().header_copies_failed, 0),
                    Ok(_) => {
                        assert_eq!(op, Op::Write);
                        assert_eq!(store.counters().header_copies_failed, 1);
                    }
                    Err(e) => {
                        assert_eq!(e, INJECTED);
                        assert_eq!(store.counters().flash_errors, 1);
                        assert!(store.active().is_some());
                    }
                }
                store.scan().await.unwrap();
                let now = active(&mut store).await.unwrap();
                assert!(
                    now == new || (result.is_err() && now == old),
                    "{op:?} {skip}"
                );
                upload(&mut store, b"next", 64).await.unwrap();
                assert_eq!(active(&mut store).await.unwrap(), b"next");
                assert_eq!(previous(&mut store).await, Some(now));
                unused
            });
            if done {
                assert!(skip > 2, "{op:?} was never failed");
                break;
            }
        }
    }
}

#[test]
fn a_commit_without_a_header_copy_fails() {
    let mut buffer = [0; 64];
    block_on(async {
        let flash = Faulty::<_, 8>::new(Flash::new(0, 4));
        let mut store = SlotStore::new(flash, 0..2048, &mut buffer).unwrap();
        upload(&mut store, b"old", 8).await.unwrap();
        erase(&mut store, 3).await.unwrap();
        store.write(b"new").await.unwrap();
        store.verify(Crc32c::of(b"new")).await.unwrap();
        store.flash().fail(Op::Write, 0, 4);
        let cause = Some(FaultyError::Injected);
        let result = store.commit(Crc32c::of(b"new")).await;
        assert_eq!(result, Err(Error::Header { cause }));
        assert_eq!(store.counters().header_failures, 1);
        assert_eq!(store.counters().header_copies_failed, 4);
        assert_eq!(active(&mut store).await.unwrap(), b"old");
    });
}

#[test]
fn an_unreadable_slot_is_never_erased() {
    let mut buffer = [0; 64];
    block_on(async {
        let flash = Faulty::<_, 8>::new(Flash::new(0, 4));
        let mut store = SlotStore::new(flash, 0..2048, &mut buffer).unwrap();
        upload(&mut store, b"old", 8).await.unwrap();
        upload(&mut store, b"new", 8).await.unwrap();
        // slot 0 takes four reads for the headers and one for the document
        store.flash().fail(Op::Read, 5, 1);
        assert_eq!(store.scan().await, Err(INJECTED));
        assert_eq!(active(&mut store).await.unwrap(), b"old");
        store.flash().fail(Op::Read, 5, 1);
        assert_eq!(store.begin(Bytes::new(3)).await, Err(INJECTED));
        assert_eq!(store.erase_step().await, Err(Error::OutOfOrder));
        store.scan().await.unwrap();
        assert_eq!(active(&mut store).await.unwrap(), b"new");
        assert_eq!(store.counters().flash_errors, 2);
        store.flash().fail(Op::Erase, 1, 1);
        assert_eq!(store.erase_all().await, Err(INJECTED));
        store.scan().await.unwrap();
        assert_eq!(active(&mut store).await.unwrap(), b"new");
        assert_eq!(store.active().unwrap().slot(), Slot::One);
    });
}

/// Drops the future of an upload after each of its polls.
#[test]
fn a_dropped_future_leaves_a_whole_document() {
    let (old, new) = (document(1, 300), document(2, 400));
    let mut context = Context::from_waker(Waker::noop());
    for polls in 1.. {
        let mut buffer = [0; 64];
        let flash = Faulty::<_, 8>::new(Flash::new(0, 4));
        let mut store = SlotStore::new(flash, 0..2048, &mut buffer).unwrap();
        block_on(upload(&mut store, &old, 64)).unwrap();
        let finished = {
            let mut upload = Box::pin(upload(&mut store, &new, 64));
            (0..polls).any(|_| matches!(upload.as_mut().poll(&mut context), Poll::Ready(_)))
        };
        block_on(async {
            if !finished {
                // an upload never goes on with a part missing
                let crc = Crc32c::of(&new);
                assert_ne!(
                    store.commit(crc).await.map(|d| d.crc()),
                    Ok(Crc32c::of(&old))
                );
            }
            assert!(store.active().is_some());
            store.scan().await.unwrap();
            let now = active(&mut store).await.unwrap();
            assert!(
                now == new || (!finished && now == old),
                "after {polls} polls"
            );
            upload(&mut store, b"next", 64).await.unwrap();
            assert_eq!(previous(&mut store).await, Some(now));
        });
        if finished {
            assert!(polls > 20, "the flash never stalled");
            break;
        }
    }
}

#[test]
fn errors_say_what_happened() {
    let missing = Bytes::new(3);
    let text = Error::<FakeError>::Incomplete { missing }.to_string();
    assert_eq!(text, "3 bytes are missing");
    let (expected, found) = (Crc32c::new(1), Crc32c::new(0xabc));
    let text = Error::<FakeError>::CrcMismatch { expected, found }.to_string();
    assert_eq!(text, "checksum 00000abc, expected 00000001");
}

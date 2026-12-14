//! One large document in NOR flash that survives a power cut (ROB-15): a keymap, a calibration table, an image.
//!
//! The region has two slots. A new document streams into the inactive one, in chunks and without a copy in RAM, and
//! becomes active with the write of its header. A power cut at any flash word leaves the old document or the new one,
//! whole. The on-flash format, the reason for each step and the flash errata behind it are in `book/slot_store.md`.
//!
//! - [SlotStore] is the store, over any `embedded-storage-async` `NorFlash` that erases to `0xFF`.
//! - [SlotStore::scan] finds the active document at boot; it only reads.
//! - [SlotStore::begin], [SlotStore::erase_step], [SlotStore::write] and [SlotStore::commit] replace it.
//! - [Counters] counts every error and every damaged slot.
//!
//! ```
//! # use bedrock_slot_store::{Crc32c, Erase, SlotStore};
//! # use exact_units::Bytes;
//! # use ww_settings::fake_flash::FakeFlash;
//! # let mut flash = FakeFlash::<8, 2048>::new(0, 4);
//! # embassy_futures::block_on(async {
//! let mut buffer = [0; 256]; // a static in firmware
//! let mut store = SlotStore::new(&mut flash, 0..8192, &mut buffer).unwrap();
//! store.scan().await?;
//! assert!(store.active().is_none());
//!
//! let keymap = b"a keymap, as its bytes arrive";
//! store.begin(Bytes::new(29)).await?;
//! while store.erase_step().await? == Erase::More {}
//! for chunk in keymap.chunks(10) {
//!     store.write(chunk).await?;
//! }
//! let document = store.commit(Crc32c::of(keymap)).await?;
//!
//! let mut out = [0; 8];
//! assert_eq!(store.read(&document, Bytes::new(2), &mut out).await?, b"keymap, ");
//! # Ok::<(), bedrock_slot_store::Error<ww_settings::fake_flash::FakeError>>(())
//! # }).unwrap();
//! ```

#![cfg_attr(not(test), no_std)]

mod counters;
mod error;
mod header;
mod region;
mod store;

pub use counters::Counters;
pub use error::{ConfigError, Error};
pub use header::{Crc32c, DOCUMENT_OFFSET, HEADER_COPIES_MAX, Sequence};
pub use region::WORD_LEN_MAX;
pub use store::{Document, Erase, Slot, SlotState, SlotStore};

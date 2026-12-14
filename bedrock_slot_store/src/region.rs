//! The flash region and its two slots.

use core::ops::Range;

use embedded_storage_async::nor_flash::NorFlash;

use crate::{ConfigError, DOCUMENT_OFFSET, Slot, header::HEADER_LEN};

/// Longest flash word (smallest programmable unit) supported, in bytes: an STM32H7's.
pub const WORD_LEN_MAX: usize = HEADER_LEN;

/// A region checked against its flash: two slots of `slot_len` from `start` end within `u32` and the flash, and a slot
/// is a whole number of sectors, longer than its headers. So no sum of a slot's start and a length in it overflows.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Region {
    start: u32,
    slot_len: u32,
}

impl Region {
    /// The unit of every program and of reads through the buffer.
    pub const fn word<S: NorFlash>() -> usize {
        const {
            assert!(
                S::WRITE_SIZE > 0 && WORD_LEN_MAX.is_multiple_of(S::WRITE_SIZE),
                "the write size divides a header"
            );
            assert!(
                S::READ_SIZE > 0 && WORD_LEN_MAX.is_multiple_of(S::READ_SIZE),
                "the read size divides a header"
            );
            // both are powers of two, so the larger one is a multiple of the other
            if S::WRITE_SIZE > S::READ_SIZE {
                S::WRITE_SIZE
            } else {
                S::READ_SIZE
            }
        }
    }

    /// The erase sector.
    pub const fn sector<S: NorFlash>() -> u32 {
        const {
            assert!(
                S::ERASE_SIZE > 0 && S::ERASE_SIZE <= 1 << 30,
                "an erase sector fits into the flash"
            );
            assert!(
                S::ERASE_SIZE.is_multiple_of(WORD_LEN_MAX),
                "an erase sector is a whole number of flash words"
            );
            S::ERASE_SIZE as u32
        }
    }

    pub fn new<S: NorFlash>(flash: &S, range: Range<u32>) -> Result<Self, ConfigError> {
        let sector = Self::sector::<S>();
        let len = range.end.saturating_sub(range.start);
        if !range.start.is_multiple_of(sector) || !len.is_multiple_of(2 * sector) {
            return Err(ConfigError::NotAligned);
        }
        if usize::try_from(range.end).map_or(true, |end| end > flash.capacity()) {
            return Err(ConfigError::OutOfFlash);
        }
        let slot_len = len / 2;
        if slot_len <= DOCUMENT_OFFSET {
            return Err(ConfigError::TooSmall);
        }
        Ok(Self {
            start: range.start,
            slot_len,
        })
    }

    /// Longest document a slot holds.
    pub const fn capacity(&self) -> u32 {
        self.slot_len - DOCUMENT_OFFSET
    }

    /// Where the slot starts in the flash.
    pub const fn slot(&self, slot: Slot) -> u32 {
        match slot {
            Slot::Zero => self.start,
            Slot::One => self.start + self.slot_len,
        }
    }

    /// Where the slot's document starts in the flash.
    pub const fn document(&self, slot: Slot) -> u32 {
        self.slot(slot) + DOCUMENT_OFFSET
    }

    /// The sectors that the headers and `len` bytes of a document take; `len` is at most the capacity.
    pub fn sectors<S: NorFlash>(&self, slot: Slot, len: u32) -> Range<u32> {
        let start = self.slot(slot);
        start..start + (DOCUMENT_OFFSET + len).next_multiple_of(Self::sector::<S>())
    }
}

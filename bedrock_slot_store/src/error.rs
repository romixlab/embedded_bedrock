//! Typed errors.

use core::fmt;

use exact_units::Bytes;

use crate::{Counters, Crc32c, Slot, counters::count};

/// Why a region or a buffer doesn't make a store.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ConfigError {
    /// The region doesn't start at an erase sector, or isn't an even number of them.
    NotAligned,
    /// The region ends beyond the flash.
    OutOfFlash,
    /// A slot has no room for a document after its header.
    TooSmall,
    /// The buffer is empty or not a whole number of flash words.
    Buffer,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAligned => "the region is not an even number of erase sectors",
            Self::OutOfFlash => "the region ends beyond the flash",
            Self::TooSmall => "a slot has no room for a document",
            Self::Buffer => "the buffer is not a whole number of flash words",
        })
    }
}

impl core::error::Error for ConfigError {}

/// Why an operation of the store failed. `E` is the flash driver's error.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// The flash driver failed. An upload under way is dropped.
    Flash(E),
    /// The slot holds a header of a format or document this version doesn't know; nothing was erased.
    Foreign(Slot),
    /// The document doesn't fit into a slot.
    TooLong {
        /// What the upload asked for.
        len: Bytes<u32>,
        /// What a slot holds.
        capacity: Bytes<u32>,
    },
    /// The call doesn't fit the state of the upload, which stays as it was.
    OutOfOrder,
    /// The chunk goes beyond the length given to `begin`. Nothing of it was taken.
    Overrun {
        /// What is still missing of the document.
        missing: Bytes<u32>,
    },
    /// The document isn't complete yet. The upload goes on.
    Incomplete {
        /// What is still missing of the document.
        missing: Bytes<u32>,
    },
    /// The document in flash doesn't have the sender's checksum. The upload is dropped.
    CrcMismatch {
        /// The sender's checksum.
        expected: Crc32c,
        /// The checksum of the bytes in flash.
        found: Crc32c,
    },
    /// No header copy could be written; `cause` is the driver's last error, `None` if the copies read back wrong.
    Header {
        /// The driver's last error.
        cause: Option<E>,
    },
    /// The document is no longer the one in its slot.
    Stale,
    /// The read starts beyond the end of the document.
    OutOfRange,
}

impl<E> Error<E> {
    pub(crate) fn count(&self, counters: &mut Counters) {
        count(match self {
            Self::Flash(_) => &mut counters.flash_errors,
            Self::CrcMismatch { .. } => &mut counters.crc_mismatches,
            Self::Header { .. } => &mut counters.header_failures,
            Self::Foreign(_)
            | Self::TooLong { .. }
            | Self::OutOfOrder
            | Self::Overrun { .. }
            | Self::Incomplete { .. }
            | Self::Stale
            | Self::OutOfRange => &mut counters.refused,
        });
    }
}

impl<E: fmt::Debug> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flash(e) => write!(f, "flash: {e:?}"),
            Self::Foreign(slot) => write!(f, "slot {slot:?} was written by other firmware"),
            Self::TooLong { len, capacity } => {
                write!(f, "{} bytes don't fit into {}", len.get(), capacity.get())
            }
            Self::OutOfOrder => f.write_str("the call doesn't fit the state of the upload"),
            Self::Overrun { missing } => {
                write!(
                    f,
                    "the chunk is longer than the {} bytes missing",
                    missing.get()
                )
            }
            Self::Incomplete { missing } => write!(f, "{} bytes are missing", missing.get()),
            Self::CrcMismatch { expected, found } => {
                write!(
                    f,
                    "checksum {:08x}, expected {:08x}",
                    found.get(),
                    expected.get()
                )
            }
            Self::Header { cause: Some(e) } => write!(f, "no header copy written: {e:?}"),
            Self::Header { cause: None } => f.write_str("no header copy reads back"),
            Self::Stale => f.write_str("the document was replaced"),
            Self::OutOfRange => f.write_str("the read starts beyond the document"),
        }
    }
}

impl<E: fmt::Debug> core::error::Error for Error<E> {}

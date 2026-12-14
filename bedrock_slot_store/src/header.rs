//! The header in front of a document (the table in `book/slot_store.md`).

use ww_crc::CRC32C;

/// Places for copies of the header in a slot.
pub const HEADER_COPIES_MAX: u32 = 4;
/// Where the document starts in its slot: the first QSPI program page after the header copies.
pub const DOCUMENT_OFFSET: u32 = 256;

/// Distance between two header copies.
pub(crate) const COPY_PITCH: u32 = 64;
/// Length of a header copy: one flash word of an STM32H7, four of an STM32G0.
pub(crate) const HEADER_LEN: usize = 32;
/// Header copies a commit writes, and `begin` restores.
pub(crate) const COPIES_WANTED: u32 = 2;

const _: () = assert!(
    HEADER_COPIES_MAX * COPY_PITCH == DOCUMENT_OFFSET,
    "the header copies end where the document starts"
);
const _: () = assert!(
    HEADER_LEN as u32 <= COPY_PITCH,
    "header copies don't overlap"
);

const MAGIC: [u8; 4] = *b"BSLT";
const FORMAT: u8 = 1;
const DOCUMENT: u8 = 0;

/// A CRC-32C (Castagnoli, as in iSCSI) of a document.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Crc32c(u32);

impl Crc32c {
    /// A checksum as the sender computed it.
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// The checksum of `bytes`.
    pub fn of(bytes: &[u8]) -> Self {
        Self(CRC32C.checksum(bytes))
    }

    /// The number.
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// A document's place in the order of commits.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Sequence(u32);

impl Sequence {
    pub(crate) const FIRST: Self = Self(1);

    /// The number.
    pub const fn get(self) -> u32 {
        self.0
    }

    pub(crate) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    /// Whether `self` was committed after `other`, across the wrap from `u32::MAX` to 0.
    pub(crate) const fn is_newer_than(self, other: Self) -> bool {
        let ahead = self.0.wrapping_sub(other.0);
        ahead != 0 && ahead <= u32::MAX / 2
    }
}

/// What a header says about its document.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub seq: Sequence,
    pub len: u32,
    pub crc: Crc32c,
}

/// What the place of a header copy holds.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Erased,
    Valid(Header),
    Foreign { format: u8, document: u8 },
    Damaged,
}

impl Header {
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut out = [0; HEADER_LEN];
        let (body, checksum) = out.split_at_mut(HEADER_LEN - 4);
        let fields = MAGIC
            .into_iter()
            .chain([FORMAT, DOCUMENT, 0, 0])
            .chain(self.seq.0.to_le_bytes())
            .chain(self.len.to_le_bytes())
            .chain(self.crc.0.to_le_bytes());
        for (byte, field) in body.iter_mut().zip(fields) {
            *byte = field;
        }
        let crc = CRC32C.checksum(body).to_le_bytes();
        for (byte, crc) in checksum.iter_mut().zip(crc) {
            *byte = crc;
        }
        out
    }

    pub fn decode(bytes: &[u8; HEADER_LEN]) -> Place {
        if bytes.iter().all(|b| *b == 0xff) {
            return Place::Erased;
        }
        let word = |at: usize| {
            let mut word = [0; 4];
            for (byte, b) in word.iter_mut().zip(bytes.iter().skip(at)) {
                *byte = *b;
            }
            u32::from_le_bytes(word)
        };
        let (body, _) = bytes.split_at(HEADER_LEN - 4);
        if !bytes.starts_with(&MAGIC) || word(HEADER_LEN - 4) != CRC32C.checksum(body) {
            return Place::Damaged;
        }
        let [_, _, _, _, format, document, ..] = *bytes;
        if format != FORMAT || document != DOCUMENT {
            return Place::Foreign { format, document };
        }
        Place::Valid(Self {
            seq: Sequence(word(8)),
            len: word(12),
            crc: Crc32c(word(16)),
        })
    }
}

#[cfg(test)]
#[expect(clippy::indexing_slicing, reason = "tests")]
mod tests {
    use super::*;

    const HEADER: Header = Header {
        seq: Sequence(0x0102_0304),
        len: 0x1122,
        crc: Crc32c(0xe306_9283),
    };

    #[test]
    fn layout_is_the_documented_one() {
        let bytes = HEADER.encode();
        assert_eq!(bytes[..8], *b"BSLT\x01\x00\x00\x00");
        assert_eq!(bytes[8..16], [4, 3, 2, 1, 0x22, 0x11, 0, 0]);
        assert_eq!(bytes[16..28], [0x83, 0x92, 6, 0xe3, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(bytes[28..], CRC32C.checksum(&bytes[..28]).to_le_bytes());
        assert_eq!(Header::decode(&bytes), Place::Valid(HEADER));
        assert_eq!(Crc32c::of(b"123456789").get(), 0xe306_9283);
    }

    #[test]
    fn every_flipped_bit_is_damage() {
        for bit in 0..HEADER_LEN * 8 {
            let mut bytes = HEADER.encode();
            bytes[bit / 8] ^= 1 << (bit % 8);
            assert_eq!(Header::decode(&bytes), Place::Damaged, "bit {bit}");
        }
        assert_eq!(Header::decode(&[0xff; HEADER_LEN]), Place::Erased);
        assert_eq!(Header::decode(&[0; HEADER_LEN]), Place::Damaged);
    }

    #[test]
    fn other_formats_and_documents_are_foreign() {
        for (at, format, document) in [(4, 2, 0), (5, 1, 2)] {
            let mut bytes = HEADER.encode();
            bytes[at] = 2;
            let crc = CRC32C.checksum(&bytes[..28]).to_le_bytes();
            bytes[28..].copy_from_slice(&crc);
            assert_eq!(Header::decode(&bytes), Place::Foreign { format, document });
        }
    }

    #[test]
    fn sequence_numbers_compare_across_the_wrap() {
        assert!(Sequence(2).is_newer_than(Sequence(1)));
        assert!(!Sequence(1).is_newer_than(Sequence(2)));
        assert!(!Sequence(1).is_newer_than(Sequence(1)));
        assert_eq!(Sequence(u32::MAX).next(), Sequence(0));
        assert!(Sequence(0).is_newer_than(Sequence(u32::MAX)));
        assert!(!Sequence(u32::MAX).is_newer_than(Sequence(0)));
    }
}

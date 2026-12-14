//! The store: boot scan, upload, commit.

use core::{mem, ops::Range};

use embedded_storage_async::nor_flash::NorFlash;
use exact_units::Bytes;
use ww_crc::CRC32C;

use crate::{
    ConfigError, Counters, Crc32c, Error, HEADER_COPIES_MAX, Sequence, WORD_LEN_MAX,
    counters::count,
    header::{COPIES_WANTED, COPY_PITCH, HEADER_LEN, Header, Place},
    region::Region,
};

/// One of the two slots of a region.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Slot {
    /// The slot at the start of the region.
    Zero,
    /// The slot in its second half.
    One,
}

impl Slot {
    const ALL: [Self; 2] = [Self::Zero, Self::One];

    const fn other(self) -> Self {
        match self {
            Self::Zero => Self::One,
            Self::One => Self::Zero,
        }
    }
}

/// A whole document in a slot: a handle for [SlotStore::read] and [SlotStore::bytes].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Document {
    slot: Slot,
    offset: u32,
    seq: Sequence,
    len: Bytes<u32>,
    crc: Crc32c,
}

impl Document {
    /// The slot that holds it.
    pub const fn slot(&self) -> Slot {
        self.slot
    }

    /// Where its first byte is in the flash, as the driver counts.
    pub const fn offset(&self) -> u32 {
        self.offset
    }

    /// Its sequence number: one more for each commit.
    pub const fn seq(&self) -> Sequence {
        self.seq
    }

    /// Its length.
    pub const fn len(&self) -> Bytes<u32> {
        self.len
    }

    /// Whether it has no bytes.
    pub const fn is_empty(&self) -> bool {
        self.len.get() == 0
    }

    /// Its checksum.
    pub const fn crc(&self) -> Crc32c {
        self.crc
    }

    const fn header(&self) -> Header {
        Header {
            seq: self.seq,
            len: self.len.get(),
            crc: self.crc,
        }
    }
}

/// What the store knows about a slot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum SlotState {
    /// Not scanned yet, its read failed, or an upload is changing it.
    Unknown,
    /// The places of the header copies are erased: never written, or an upload was cut off.
    Erased,
    /// No header copy is valid: an erase or the write of the header was cut off.
    DamagedHeader,
    /// The header is valid and the document isn't the one it describes.
    DamagedDocument(Sequence),
    /// Written by firmware with another format version or for another document.
    Foreign {
        /// The format version in the header.
        format: u8,
        /// The document number in the header.
        document: u8,
    },
    /// A whole document.
    Document(Document),
}

impl SlotState {
    const fn document(&self) -> Option<Document> {
        match self {
            Self::Document(document) => Some(*document),
            _ => None,
        }
    }

    const fn seq(&self) -> Option<Sequence> {
        match self {
            Self::Document(document) => Some(document.seq),
            Self::DamagedDocument(seq) => Some(*seq),
            _ => None,
        }
    }
}

/// Whether [SlotStore::erase_step] has more to do.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Erase {
    /// Sectors are left: call it again.
    More,
    /// The slot is ready for [SlotStore::write].
    Done,
}

/// An upload's target.
#[derive(Copy, Clone, Debug)]
struct Upload {
    slot: Slot,
    seq: Sequence,
    len: u32,
}

/// Where an upload is. Each call that touches flash takes it and puts it back when done, so a failed call or a dropped
/// future drops the upload.
#[derive(Copy, Clone, Debug)]
enum Phase {
    Idle,
    Erasing {
        upload: Upload,
        next: u32,
    },
    Writing {
        upload: Upload,
        /// Bytes of the document in flash.
        programmed: u32,
        /// Bytes that wait in the buffer.
        buffered: usize,
    },
    /// The document in flash has the sender's checksum, and no header yet.
    Verified(Document),
}

/// Two slots for one document in the flash `S`.
///
/// The store is small (the buffer is the caller's `static`) and has no state that a reset would lose. Dropping the
/// future of any call leaves the flash as a power cut at that moment would; call [scan](Self::scan) after one.
pub struct SlotStore<'b, S> {
    flash: S,
    region: Region,
    buffer: &'b mut [u8],
    mapped_at: Option<usize>,
    zero: SlotState,
    one: SlotState,
    phase: Phase,
    counters: Counters,
}

impl<'b, S: NorFlash> SlotStore<'b, S> {
    /// A store in `range` of `flash` (offsets as the driver counts them). Nothing is read before [scan](Self::scan).
    ///
    /// Flash is programmed in pieces of the buffer's length: 256 bytes program each page of a QSPI flash once.
    pub fn new(flash: S, range: Range<u32>, buffer: &'b mut [u8]) -> Result<Self, ConfigError> {
        let region = Region::new(&flash, range)?;
        if buffer.is_empty() || !buffer.len().is_multiple_of(Region::word::<S>()) {
            return Err(ConfigError::Buffer);
        }
        Ok(Self {
            flash,
            region,
            buffer,
            mapped_at: None,
            zero: SlotState::Unknown,
            one: SlotState::Unknown,
            phase: Phase::Idle,
            counters: Counters::default(),
        })
    }

    /// Tells the store where the flash is mapped into memory, for [bytes](Self::bytes): `address` is the one of flash
    /// offset 0.
    ///
    /// # Safety
    ///
    /// As long as the store lives, the region is readable memory from `address` plus its offset, shows what the flash
    /// holds (no stale data cache), and is changed by nothing but this store.
    #[must_use]
    pub unsafe fn with_mapping(mut self, address: usize) -> Self {
        self.mapped_at = Some(address);
        self
    }

    /// Longest document a slot holds.
    pub const fn capacity(&self) -> Bytes<u32> {
        Bytes::new(self.region.capacity())
    }

    /// What went wrong since boot.
    pub const fn counters(&self) -> &Counters {
        &self.counters
    }

    /// What the last scan or commit found in a slot.
    pub const fn slot_state(&self, slot: Slot) -> SlotState {
        match slot {
            Slot::Zero => self.zero,
            Slot::One => self.one,
        }
    }

    /// The flash driver, for other regions of the same flash.
    pub const fn flash(&mut self) -> &mut S {
        &mut self.flash
    }

    /// Reads both slots and checks their documents; drops an upload under way. Only reads, so a power cut during it
    /// changes nothing.
    ///
    /// Both slots are scanned even if the first one can't be read: [active](Self::active) then gives the document of
    /// the other, and the error says that a newer one may exist.
    pub async fn scan(&mut self) -> Result<(), Error<S::Error>> {
        self.phase = Phase::Idle;
        let mut result = Ok(());
        for slot in Slot::ALL {
            let state = match self.read_slot(slot).await {
                Ok(state) => state,
                Err(e) => {
                    result = Err(self.fail(Error::Flash(e)));
                    SlotState::Unknown
                }
            };
            self.set_state(slot, state);
        }
        result
    }

    /// The newest whole document: the one to use.
    pub fn active(&self) -> Option<Document> {
        match (self.zero.document(), self.one.document()) {
            (Some(zero), Some(one)) if one.seq.is_newer_than(zero.seq) => Some(one),
            (zero, one) => zero.or(one),
        }
    }

    /// The document before the active one, until the next upload erases it.
    pub fn previous(&self) -> Option<Document> {
        let active = self.active()?;
        self.slot_state(active.slot.other()).document()
    }

    /// Gives the active slot its second header copy if a power cut had prevented it. The only copy was then written by a
    /// failing supply and may not last: the store would fall back to the previous document one day.
    ///
    /// Call it after [scan](Self::scan), once the supply is stable. [begin](Self::begin) does it too, before the previous
    /// document is erased. Writes nothing if two copies are there, the normal case.
    pub async fn repair(&mut self) -> Result<(), Error<S::Error>> {
        let Some(active) = self.active() else {
            return Ok(());
        };
        let copies = match self.write_headers(&active).await {
            Ok(copies) => copies,
            Err(e) => return Err(self.fail(Error::Flash(e))),
        };
        if copies.written > 0 {
            count(&mut self.counters.headers_repaired);
        }
        if copies.valid < COPIES_WANTED {
            count(&mut self.counters.weak_headers);
        }
        Ok(())
    }

    /// Starts an upload of `len` bytes and drops an earlier one.
    ///
    /// Scans both slots again, so nothing is erased on an old belief about the flash, and restores the second header
    /// copy of the active slot if a power cut had prevented it. Erases nothing yet: call
    /// [erase_step](Self::erase_step) next.
    pub async fn begin(&mut self, len: Bytes<u32>) -> Result<(), Error<S::Error>> {
        self.phase = Phase::Idle;
        let capacity = self.capacity();
        if len.get() > capacity.get() {
            return Err(self.fail(Error::TooLong { len, capacity }));
        }
        // the active document stays known if a read fails here
        let mut states = [SlotState::Unknown; 2];
        for (slot, state) in Slot::ALL.into_iter().zip(&mut states) {
            *state = match self.read_slot(slot).await {
                Ok(state) => state,
                Err(e) => return Err(self.fail(Error::Flash(e))),
            };
        }
        [self.zero, self.one] = states;
        for slot in Slot::ALL {
            if matches!(self.slot_state(slot), SlotState::Foreign { .. }) {
                return Err(self.fail(Error::Foreign(slot)));
            }
        }
        self.repair().await?;
        let active = self.active();
        let newest = self.newest();
        self.phase = Phase::Erasing {
            upload: Upload {
                // without a whole document, the newer damaged one is kept
                slot: active
                    .map(|active| active.slot)
                    .or(newest.map(|(slot, _)| slot))
                    .map_or(Slot::Zero, Slot::other),
                seq: newest.map_or(Sequence::FIRST, |(_, seq)| seq.next()),
                len: len.get(),
            },
            next: 0,
        };
        Ok(())
    }

    /// Erases the next sector of the inactive slot: call it until it gives [Erase::Done]. One call takes the time of
    /// one sector erase.
    pub async fn erase_step(&mut self) -> Result<Erase, Error<S::Error>> {
        let Phase::Erasing { upload, next } = self.phase else {
            return Err(self.fail(Error::OutOfOrder));
        };
        self.phase = Phase::Idle;
        self.set_state(upload.slot, SlotState::Unknown);
        let sectors = self.region.sectors::<S>(upload.slot, upload.len);
        let from = sectors.start + next;
        let next = next + Region::sector::<S>();
        let to = sectors.start + next;
        // also if the sector reads erased: after a cut erase its cells may not stay so
        if let Err(e) = self.flash.erase(from, to).await {
            return Err(self.fail(Error::Flash(e)));
        }
        if to < sectors.end {
            self.phase = Phase::Erasing { upload, next };
            return Ok(Erase::More);
        }
        self.phase = Phase::Writing {
            upload,
            programmed: 0,
            buffered: 0,
        };
        Ok(Erase::Done)
    }

    /// Appends `chunk`, of any length, to the document.
    pub async fn write(&mut self, chunk: &[u8]) -> Result<(), Error<S::Error>> {
        let Phase::Writing {
            upload,
            mut programmed,
            mut buffered,
        } = self.phase
        else {
            return Err(self.fail(Error::OutOfOrder));
        };
        let missing = missing(&upload, programmed, buffered);
        if u32::try_from(chunk.len()).map_or(true, |len| len > missing) {
            let missing = Bytes::new(missing);
            return Err(self.fail(Error::Overrun { missing }));
        }
        self.phase = Phase::Idle;
        let mut rest = chunk;
        while !rest.is_empty() {
            let taken = copy(self.buffer.get_mut(buffered..).unwrap_or_default(), rest);
            rest = rest.get(taken..).unwrap_or_default();
            buffered += taken;
            if buffered == self.buffer.len() {
                let to = self.region.document(upload.slot) + programmed;
                if let Err(e) = self.flash.write(to, self.buffer).await {
                    return Err(self.fail(Error::Flash(e)));
                }
                programmed += buffered as u32;
                buffered = 0;
            }
        }
        self.phase = Phase::Writing {
            upload,
            programmed,
            buffered,
        };
        Ok(())
    }

    /// Reads the complete upload back from flash and compares it with the sender's checksum. The document can then be
    /// read and checked by its meaning; it becomes active with [commit](Self::commit).
    pub async fn verify(&mut self, crc: Crc32c) -> Result<Document, Error<S::Error>> {
        let document = match self.phase {
            Phase::Writing {
                upload,
                programmed,
                buffered,
            } => {
                let missing = missing(&upload, programmed, buffered);
                if missing > 0 {
                    let missing = Bytes::new(missing);
                    return Err(self.fail(Error::Incomplete { missing }));
                }
                self.phase = Phase::Idle;
                match self.finish(&upload, programmed, buffered).await {
                    Ok(document) => document,
                    Err(e) => return Err(self.fail(Error::Flash(e))),
                }
            }
            Phase::Verified(document) => document,
            Phase::Idle | Phase::Erasing { .. } => return Err(self.fail(Error::OutOfOrder)),
        };
        if document.crc != crc {
            self.phase = Phase::Idle;
            return Err(self.fail(Error::CrcMismatch {
                expected: crc,
                found: document.crc,
            }));
        }
        self.phase = Phase::Verified(document);
        Ok(document)
    }

    /// Makes the upload the active document, after the check of [verify](Self::verify) unless that was done.
    ///
    /// An error after the headers were begun ([Error::Flash], [Error::Header]) is like a power cut at that moment:
    /// after the next scan the old or the new document is active.
    pub async fn commit(&mut self, crc: Crc32c) -> Result<Document, Error<S::Error>> {
        let document = self.verify(crc).await?;
        self.phase = Phase::Idle;
        match self.write_headers(&document).await {
            Err(e) => Err(self.fail(Error::Flash(e))),
            Ok(Copies {
                valid: 0, cause, ..
            }) => Err(self.fail(Error::Header { cause })),
            Ok(_) => {
                self.set_state(document.slot, SlotState::Document(document));
                count(&mut self.counters.commits);
                Ok(document)
            }
        }
    }

    /// Drops the upload. The active document stays; the previous one is gone if a sector was erased.
    pub fn abort(&mut self) {
        self.phase = Phase::Idle;
    }

    /// Discards both documents, also those of other firmware: the first sectors of both slots are erased, the active
    /// one last. The documents' bytes stay in flash until they are overwritten.
    pub async fn erase_all(&mut self) -> Result<(), Error<S::Error>> {
        self.phase = Phase::Idle;
        let last = self.active().map_or(Slot::One, |active| active.slot);
        for slot in [last.other(), last] {
            self.set_state(slot, SlotState::Unknown);
            let Range { start, end } = self.region.sectors::<S>(slot, 0);
            if let Err(e) = self.flash.erase(start, end).await {
                return Err(self.fail(Error::Flash(e)));
            }
            self.set_state(slot, SlotState::Erased);
        }
        Ok(())
    }

    /// Reads the document's bytes from `at` on into `out` and gives the part of it that was filled: shorter at the end
    /// of the document. Works during an upload, for the active document and the one just verified.
    pub async fn read<'o>(
        &mut self,
        document: &Document,
        at: Bytes<u32>,
        out: &'o mut [u8],
    ) -> Result<&'o [u8], Error<S::Error>> {
        if !self.holds(document) {
            return Err(self.fail(Error::Stale));
        }
        let Some(left) = document.len.get().checked_sub(at.get()) else {
            return Err(self.fail(Error::OutOfRange));
        };
        let len = out.len().min(left as usize);
        let out = out.get_mut(..len).unwrap_or_default();
        if let Err(e) = self.read_unaligned(document.offset + at.get(), out).await {
            return Err(self.fail(Error::Flash(e)));
        }
        Ok(out)
    }

    /// The document in mapped flash, without a copy. `None` without [with_mapping](Self::with_mapping), or if the
    /// document was replaced. The slice borrows the store, so no upload can run while it is in use.
    pub fn bytes(&self, document: &Document) -> Option<&[u8]> {
        if !self.holds(document) {
            return None;
        }
        let address = self.mapped_at?.checked_add(document.offset as usize)?;
        // SAFETY: `with_mapping`'s caller promises that the region is readable there, shows the flash's content and is
        // changed only by this store, which is borrowed for as long as the slice. A document the store holds lies
        // within the region (its length was checked against a slot's capacity).
        Some(unsafe {
            core::slice::from_raw_parts(address as *const u8, document.len.get() as usize)
        })
    }

    fn fail(&mut self, error: Error<S::Error>) -> Error<S::Error> {
        error.count(&mut self.counters);
        error
    }

    const fn set_state(&mut self, slot: Slot, state: SlotState) {
        match slot {
            Slot::Zero => self.zero = state,
            Slot::One => self.one = state,
        }
    }

    /// Whether the document is whole in its slot, or verified there.
    fn holds(&self, document: &Document) -> bool {
        self.slot_state(document.slot).document() == Some(*document)
            || matches!(&self.phase, Phase::Verified(verified) if verified == document)
    }

    /// The slot with the newest valid header, its document whole or not.
    fn newest(&self) -> Option<(Slot, Sequence)> {
        let zero = self.zero.seq().map(|seq| (Slot::Zero, seq));
        let one = self.one.seq().map(|seq| (Slot::One, seq));
        match (zero, one) {
            (Some((_, zero)), Some((_, newer))) if newer.is_newer_than(zero) => one,
            _ => zero.or(one),
        }
    }

    async fn read_slot(&mut self, slot: Slot) -> Result<SlotState, S::Error> {
        let mut header = None;
        let mut erased = true;
        for copy in 0..HEADER_COPIES_MAX {
            let place = self.read_place(slot, copy).await?;
            erased &= place == Place::Erased;
            match place {
                Place::Foreign { format, document } => {
                    count(&mut self.counters.foreign_slots);
                    return Ok(SlotState::Foreign { format, document });
                }
                Place::Valid(found) => header = header.or(Some(found)),
                Place::Erased | Place::Damaged => {}
            }
        }
        let Some(header) = header else {
            if erased {
                return Ok(SlotState::Erased);
            }
            count(&mut self.counters.damaged_headers);
            return Ok(SlotState::DamagedHeader);
        };
        if header.len > self.region.capacity()
            || self.document_crc(slot, header.len).await? != header.crc
        {
            count(&mut self.counters.damaged_documents);
            return Ok(SlotState::DamagedDocument(header.seq));
        }
        Ok(SlotState::Document(self.describe(slot, &header)))
    }

    const fn describe(&self, slot: Slot, header: &Header) -> Document {
        Document {
            slot,
            offset: self.region.document(slot),
            seq: header.seq,
            len: Bytes::new(header.len),
            crc: header.crc,
        }
    }

    async fn read_place(&mut self, slot: Slot, copy: u32) -> Result<Place, S::Error> {
        let mut bytes = [0; HEADER_LEN];
        let at = self.region.slot(slot) + copy * COPY_PITCH;
        self.flash.read(at, &mut bytes).await?;
        Ok(Header::decode(&bytes))
    }

    /// The checksum of the first `len` bytes of the slot's document area, at most its capacity. Uses the buffer.
    async fn document_crc(&mut self, slot: Slot, len: u32) -> Result<Crc32c, S::Error> {
        let mut digest = CRC32C.digest();
        let mut at = self.region.document(slot);
        let mut left = len as usize;
        while left > 0 {
            let used = left.min(self.buffer.len());
            let whole = used.next_multiple_of(Region::word::<S>());
            let words = self.buffer.get_mut(..whole).unwrap_or_default();
            self.flash.read(at, words).await?;
            digest.update(words.get(..used).unwrap_or_default());
            at += used as u32;
            left -= used;
        }
        Ok(Crc32c::new(digest.finalize()))
    }

    /// Programs what waits in the buffer and describes the upload as it is in flash.
    async fn finish(
        &mut self,
        upload: &Upload,
        programmed: u32,
        buffered: usize,
    ) -> Result<Document, S::Error> {
        let whole = buffered.next_multiple_of(Region::word::<S>());
        let words = self.buffer.get_mut(..whole).unwrap_or_default();
        words.iter_mut().skip(buffered).for_each(|b| *b = 0xff);
        if !words.is_empty() {
            let to = self.region.document(upload.slot) + programmed;
            self.flash.write(to, words).await?;
        }
        let header = Header {
            seq: upload.seq,
            len: upload.len,
            crc: self.document_crc(upload.slot, upload.len).await?,
        };
        Ok(self.describe(upload.slot, &header))
    }

    /// Writes copies of the document's header into erased places until [COPIES_WANTED] read back. Fails only if a read
    /// does; a failed write is counted and the next place taken.
    async fn write_headers(&mut self, document: &Document) -> Result<Copies<S::Error>, S::Error> {
        let header = document.header();
        let mut copies = Copies {
            valid: 0,
            written: 0,
            cause: None,
        };
        // the valid ones first, so that no copy is written that isn't needed
        for copy in 0..HEADER_COPIES_MAX {
            if self.read_place(document.slot, copy).await? == Place::Valid(header) {
                copies.valid += 1;
            }
        }
        for copy in 0..HEADER_COPIES_MAX {
            if copies.valid >= COPIES_WANTED {
                break;
            }
            if self.read_place(document.slot, copy).await? != Place::Erased {
                continue;
            }
            let at = self.region.slot(document.slot) + copy * COPY_PITCH;
            if let Err(e) = self.flash.write(at, &header.encode()).await {
                copies.cause = Some(e);
            }
            if self.read_place(document.slot, copy).await? == Place::Valid(header) {
                copies.valid += 1;
                copies.written += 1;
            } else {
                count(&mut self.counters.header_copies_failed);
            }
        }
        Ok(copies)
    }

    /// Reads any offset and length through a flash with a read unit.
    async fn read_unaligned(&mut self, mut at: u32, mut out: &mut [u8]) -> Result<(), S::Error> {
        while !out.is_empty() {
            let skew = at as usize % S::READ_SIZE;
            let whole = out.len() - out.len() % S::READ_SIZE;
            let done = if skew == 0 && whole > 0 {
                let words = out.get_mut(..whole).unwrap_or_default();
                self.flash.read(at, words).await?;
                whole
            } else {
                let mut word = [0; WORD_LEN_MAX];
                let word = word.get_mut(..S::READ_SIZE).unwrap_or_default();
                self.flash.read(at - skew as u32, word).await?;
                copy(out, word.get(skew..).unwrap_or_default())
            };
            at += done as u32;
            out = mem::take(&mut out).get_mut(done..).unwrap_or_default();
        }
        Ok(())
    }
}

/// Header copies found and made by `write_headers`.
struct Copies<E> {
    valid: u32,
    written: u32,
    cause: Option<E>,
}

/// Bytes of the upload not yet taken; both parts count towards its length.
const fn missing(upload: &Upload, programmed: u32, buffered: usize) -> u32 {
    upload.len - programmed - buffered as u32
}

/// Copies as much of `from` as fits and says how much that was.
fn copy(to: &mut [u8], from: &[u8]) -> usize {
    to.iter_mut()
        .zip(from)
        .map(|(to, from)| *to = *from)
        .count()
}

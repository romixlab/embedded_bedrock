//! Documents, uploads and a flash that fails or stalls on request.

use std::{fmt::Debug, task::Poll};

use bedrock_slot_store::{Crc32c, Document, Erase, Error, SlotStore};
use embedded_storage_async::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};
use exact_units::Bytes;

/// A document that differs from another `seed`'s in nearly every byte.
pub fn document(seed: u32, len: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9e37_79b9) | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 11) as u8
        })
        .collect()
}

pub async fn erase<S: NorFlash>(
    store: &mut SlotStore<'_, S>,
    len: usize,
) -> Result<(), Error<S::Error>> {
    store.begin(Bytes::new(len as u32)).await?;
    while store.erase_step().await? == Erase::More {}
    Ok(())
}

pub async fn upload<S: NorFlash>(
    store: &mut SlotStore<'_, S>,
    bytes: &[u8],
    chunk: usize,
) -> Result<Document, Error<S::Error>> {
    erase(store, bytes.len()).await?;
    for chunk in bytes.chunks(chunk) {
        store.write(chunk).await?;
    }
    store.commit(Crc32c::of(bytes)).await
}

/// The bytes of a document the store gave, checked against its length and checksum.
pub async fn read_whole<S: NorFlash>(store: &mut SlotStore<'_, S>, document: &Document) -> Vec<u8>
where
    S::Error: Debug,
{
    let mut out = vec![0; document.len().get() as usize];
    let got = store.read(document, Bytes::new(0), &mut out).await.unwrap();
    assert_eq!(got.len(), document.len().get() as usize);
    assert_eq!(Crc32c::of(got), document.crc());
    out
}

pub async fn active<S: NorFlash>(store: &mut SlotStore<'_, S>) -> Option<Vec<u8>>
where
    S::Error: Debug,
{
    let document = store.active()?;
    Some(read_whole(store, &document).await)
}

pub async fn previous<S: NorFlash>(store: &mut SlotStore<'_, S>) -> Option<Vec<u8>>
where
    S::Error: Debug,
{
    let document = store.previous()?;
    Some(read_whole(store, &document).await)
}

/// The operation a [Faulty] flash fails.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Read,
    Write,
    Erase,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FaultyError<E> {
    Injected,
    Inner(E),
}

impl<E: NorFlashError> NorFlashError for FaultyError<E> {
    fn kind(&self) -> NorFlashErrorKind {
        NorFlashErrorKind::Other
    }
}

/// A flash with a read unit of `READ` bytes that fails the operations after `skip` ones, `fails` times, and gives way
/// to the executor before and after each operation.
pub struct Faulty<S, const READ: usize> {
    pub inner: S,
    pub op: Op,
    pub skip: usize,
    pub fails: usize,
}

impl<S, const READ: usize> Faulty<S, READ> {
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            op: Op::Read,
            skip: 0,
            fails: 0,
        }
    }

    /// Lets `skip` more of `op` pass and fails the `fails` after them.
    pub fn fail(&mut self, op: Op, skip: usize, fails: usize) {
        (self.op, self.skip, self.fails) = (op, skip, fails);
    }

    fn faulty(&mut self, op: Op) -> bool {
        if op != self.op || self.fails == 0 {
            return false;
        }
        if self.skip > 0 {
            self.skip -= 1;
            return false;
        }
        self.fails -= 1;
        true
    }
}

/// Pending once.
async fn give_way() {
    let mut polled = false;
    std::future::poll_fn(|_| {
        if std::mem::replace(&mut polled, true) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}

impl<S: ErrorType, const READ: usize> ErrorType for Faulty<S, READ> {
    type Error = FaultyError<S::Error>;
}

impl<S: ReadNorFlash, const READ: usize> ReadNorFlash for Faulty<S, READ> {
    const READ_SIZE: usize = READ;

    async fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Self::Error> {
        assert!((offset as usize).is_multiple_of(READ), "offset {offset}");
        assert!(bytes.len().is_multiple_of(READ), "length {}", bytes.len());
        give_way().await;
        if self.faulty(Op::Read) {
            return Err(FaultyError::Injected);
        }
        let result = self.inner.read(offset, bytes).await;
        give_way().await;
        result.map_err(FaultyError::Inner)
    }

    fn capacity(&self) -> usize {
        self.inner.capacity()
    }
}

impl<S: NorFlash, const READ: usize> NorFlash for Faulty<S, READ> {
    const WRITE_SIZE: usize = S::WRITE_SIZE;
    const ERASE_SIZE: usize = S::ERASE_SIZE;

    async fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Self::Error> {
        give_way().await;
        if self.faulty(Op::Write) {
            return Err(FaultyError::Injected);
        }
        let result = self.inner.write(offset, bytes).await;
        give_way().await;
        result.map_err(FaultyError::Inner)
    }

    async fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        give_way().await;
        if self.faulty(Op::Erase) {
            return Err(FaultyError::Injected);
        }
        let result = self.inner.erase(from, to).await;
        give_way().await;
        result.map_err(FaultyError::Inner)
    }
}

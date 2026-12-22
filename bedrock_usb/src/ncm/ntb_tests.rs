//! Blocks as a host may send them: well formed, malformed in each field, and random.

use std::vec;
use std::vec::Vec;

use super::ntb::*;

const NTB: usize = 2048;

/// A block as Linux builds it: header, datagrams, one table at the end.
pub(super) fn block(frames: &[&[u8]]) -> Vec<u8> {
    let mut b = vec![0; NTH_LEN];
    let mut entries = Vec::new();
    for f in frames {
        b.resize(b.len().next_multiple_of(4), 0);
        entries.extend((b.len() as u16).to_le_bytes());
        entries.extend((f.len() as u16).to_le_bytes());
        b.extend(*f);
    }
    b.resize(b.len().next_multiple_of(4), 0);
    let table = b.len();
    b.extend(b"NCM0");
    b.extend((8 + entries.len() as u16 + 4).to_le_bytes());
    b.extend([0, 0]);
    b.extend(entries);
    b.extend([0; 4]);
    b[..4].copy_from_slice(b"NCMH");
    put(&mut b, 4, 12);
    put(&mut b, 10, table as u16);
    let len = b.len() as u16;
    put(&mut b, 8, len);
    b
}

fn put(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn get(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}

/// A frame of `len` bytes that differ from each other and from other frames.
pub(super) fn frame(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(7) ^ seed).collect()
}

/// The frames of a block, or why it is refused.
fn frames(b: &[u8]) -> Result<Vec<Vec<u8>>, Malformed> {
    let n = check(b)?;
    let mut walk = Walk::new(b)?;
    let mut all = Vec::new();
    while let Some(r) = walk.next(b)? {
        all.push(b[r].to_vec());
    }
    assert_eq!(all.len(), n as usize);
    Ok(all)
}

#[test]
fn every_datagram_is_read() {
    let f = [frame(60, 1), frame(1514, 2), frame(14, 3)];
    let b = block(&[&f[0], &f[1], &f[2]]);
    assert_eq!(frames(&b).unwrap(), f);
    // padding behind the block, and wBlockLength 0: the transfer's length counts
    let mut padded = b.clone();
    padded.resize(NTB, 0);
    assert_eq!(frames(&padded).unwrap(), f);
    let mut open = b.clone();
    put(&mut open, 8, 0);
    assert_eq!(frames(&open).unwrap(), f);
    // no datagram at all is a valid block
    assert_eq!(
        frames(&block(&[])),
        Err(Malformed::Table),
        "12 bytes: no room for the terminator"
    );
    let mut empty = block(&[&f[0]]);
    let table = get(&empty, 10);
    put(&mut empty, table + 8, 0);
    assert_eq!(frames(&empty).unwrap(), Vec::<Vec<u8>>::new());
    put(&mut empty, 10, 0);
    assert_eq!(frames(&empty).unwrap(), Vec::<Vec<u8>>::new());
}

#[test]
fn chained_tables_are_followed() {
    let (f1, f2) = (frame(60, 1), frame(80, 2));
    let mut b = block(&[&f1]);
    let first = get(&b, 10);
    let data = b.len();
    b.extend(&f2);
    let second = b.len();
    b.extend(b"NCM0");
    b.extend([16, 0, 0, 0]);
    b.extend((data as u16).to_le_bytes());
    b.extend([80, 0, 0, 0, 0, 0]);
    put(&mut b, first + 6, second as u16);
    let len = b.len() as u16;
    put(&mut b, 8, len);
    assert_eq!(frames(&b).unwrap(), [f1, f2]);
    // the second one points back to the first: ends, refused
    put(&mut b, second + 6, first as u16);
    assert!(matches!(
        check(&b),
        Err(Malformed::TooManyTables | Malformed::TooManyDatagrams)
    ));
    // and an empty table that points to itself
    put(&mut b, first + 8, 0);
    put(&mut b, first + 6, first as u16);
    assert_eq!(check(&b), Err(Malformed::TooManyTables));
}

#[test]
fn each_bad_field_refuses_the_block() {
    let good = block(&[&frame(60, 1), &frame(100, 2)]);
    let table = get(&good, 10);
    let len = good.len() as u16;
    assert_eq!(check(&good), Ok(2));
    let cases: &[(usize, u16, Malformed)] = &[
        (0, 0, Malformed::Header),
        (4, 16, Malformed::Header),
        (8, len + 1, Malformed::BlockLength),
        (8, 11, Malformed::BlockLength),
        (8, len - 1, Malformed::Table),
        (10, 8, Malformed::Table),
        (10, len, Malformed::Table),
        (10, len - 1, Malformed::Table),
        (10, u16::MAX, Malformed::Table),
        // NCM1: with CRC, not offered
        (table + 2, u16::from_le_bytes(*b"M1"), Malformed::Table),
        (table + 4, 8, Malformed::Table),
        (table + 4, 18, Malformed::Table),
        (table + 4, 24, Malformed::Table),
        (table + 4, 0xfffc, Malformed::Table),
        (table + 6, u16::MAX, Malformed::Table),
        // the second datagram: inside the header, outside the block, too short, too long
        (table + 12, 11, Malformed::Datagram),
        (table + 12, u16::MAX, Malformed::Datagram),
        (table + 14, 13, Malformed::Datagram),
        (table + 14, u16::MAX, Malformed::Datagram),
    ];
    for &(at, v, why) in cases {
        let mut b = good.clone();
        put(&mut b, at, v);
        assert_eq!(check(&b), Err(why), "{v:#x} at {at}");
    }
    let mut long = good.clone();
    long.resize(NTB, 0);
    put(&mut long, 8, NTB as u16);
    put(&mut long, table + 14, 1515);
    assert_eq!(check(&long), Err(Malformed::Datagram));
    for n in 0..NTH_LEN {
        assert_eq!(check(&good[..n]), Err(Malformed::Short));
    }
    let small = frame(14, 0);
    let many = vec![&small[..]; 33];
    assert_eq!(check(&block(&many[..32])), Ok(32));
    assert_eq!(check(&block(&many)), Err(Malformed::TooManyDatagrams));
}

#[test]
fn the_sent_block_reads_back() {
    let f = frame(1514, 9);
    let mut b = vec![0xff; TX_HEADER_LEN + f.len()];
    b[TX_HEADER_LEN..].copy_from_slice(&f);
    let n = write_header(b.first_chunk_mut().unwrap(), 0x1234, f.len() as u16);
    assert_eq!(n, b.len());
    #[rustfmt::skip]
    assert_eq!(b[..TX_HEADER_LEN], [
        b'N', b'C', b'M', b'H', 12, 0, 0x34, 0x12, 0x06, 0x06, 12, 0,
        b'N', b'C', b'M', b'0', 16, 0, 0, 0, 28, 0, 0xea, 0x05, 0, 0, 0, 0,
    ]);
    assert_eq!(frames(&b).unwrap(), [f]);
}

/// Feeds packets as the runner does: each into the assembler's space of one buffer.
struct Stream {
    asm: Assembler,
    buf: Vec<u8>,
}

impl Stream {
    fn new() -> Self {
        Stream {
            asm: Assembler::new(64, NTB),
            buf: vec![0; NTB],
        }
    }

    fn packet(&mut self, p: &[u8]) -> Step {
        let space = self.asm.space(&mut self.buf);
        assert_eq!(space.len(), 64, "room for a whole packet");
        space[..p.len()].copy_from_slice(p);
        self.asm.packet(&self.buf, p.len())
    }

    /// Sends a transfer; gives the blocks and errors it made.
    fn transfer(&mut self, data: &[u8], zlp: bool) -> Vec<Result<Vec<u8>, Malformed>> {
        let mut seen = Vec::new();
        let empty: &[u8] = &[];
        let tail = (zlp && data.len().is_multiple_of(64)).then_some(empty);
        for p in data.chunks(64).chain(tail) {
            match self.packet(p) {
                Step::More => {}
                Step::Block(n) => seen.push(Ok(self.buf[..n].to_vec())),
                Step::Bad(why) => seen.push(Err(why)),
            }
        }
        seen
    }
}

/// A one-frame block of exactly `len` bytes, a multiple of 4.
fn block_of(len: usize, seed: u8) -> Vec<u8> {
    let b = block(&[&frame(len - 28, seed)]);
    assert_eq!(b.len(), len);
    b
}

#[test]
fn a_block_ends_with_or_without_the_zero_length_packet() {
    let (short, even) = (block_of(100, 1), block_of(128, 2));
    for zlp in [true, false] {
        let mut s = Stream::new();
        for _ in 0..3 {
            assert_eq!(s.transfer(&even, zlp), [Ok(even.clone())]);
            assert_eq!(s.transfer(&short, zlp), [Ok(short.clone())]);
        }
        // Windows' one byte of padding, and padding over whole packets
        for pad in [1, 64, 65, 200] {
            let mut padded = even.clone();
            padded.resize(even.len() + pad, 0);
            assert_eq!(s.transfer(&padded, zlp), [Ok(even.clone())], "{pad}");
            assert_eq!(s.transfer(&even, zlp), [Ok(even.clone())]);
        }
    }
}

#[test]
fn a_full_buffer_ends_a_block() {
    let mut b = block_of(1200, 1);
    b.resize(NTB, 0);
    for len in [0, NTB as u16] {
        put(&mut b, 8, len);
        let mut s = Stream::new();
        assert_eq!(s.transfer(&b, false), [Ok(b.clone())]);
        assert_eq!(s.transfer(&b, true), [Ok(b.clone())]);
    }
}

#[test]
fn a_refused_transfer_is_skipped_to_its_end() {
    let good = block_of(300, 4);
    let mut too_long = block_of(400, 1);
    put(&mut too_long, 8, NTB as u16 + 1);
    let mut s = Stream::new();
    assert_eq!(s.transfer(&too_long, true), [Err(Malformed::BlockLength)]);
    assert_eq!(s.transfer(&good, true), [Ok(good.clone())]);
    // garbage: counted once, whatever its length
    assert_eq!(s.transfer(&frame(500, 3), true), [Err(Malformed::Header)]);
    assert_eq!(s.transfer(&good, true), [Ok(good.clone())]);
    assert_eq!(s.transfer(b"NCMH1", true), [Err(Malformed::Short)]);
    assert_eq!(s.transfer(b"x", true), [Err(Malformed::Short)]);
    // garbage that ends on a packet boundary without a zero-length packet: the next header is found
    assert_eq!(s.transfer(&frame(128, 3), false), [Err(Malformed::Header)]);
    assert_eq!(s.transfer(&good, true), [Ok(good.clone())]);
    // garbage right after a block that ended by its length
    let even = block_of(128, 2);
    assert_eq!(s.transfer(&even, false), [Ok(even)]);
    assert_eq!(s.transfer(&frame(70, 3), true), [Err(Malformed::Header)]);
    assert_eq!(s.transfer(&good, true), [Ok(good.clone())]);
    // cut off by a disabled endpoint
    assert_eq!(s.packet(&good[..64]), Step::More);
    s.asm.restart();
    assert_eq!(s.transfer(&good, true), [Ok(good)]);
}

/// xorshift32: the same bytes in every run.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
    /// A value that sits at an edge more often than not.
    fn field(&mut self) -> u16 {
        const EDGES: [u16; 12] = [0, 1, 8, 11, 12, 14, 16, 28, 1514, 2048, 0x7fff, 0xffff];
        match self.below(3) {
            0 => EDGES[self.below(EDGES.len())],
            1 => self.below(NTB) as u16,
            _ => self.next() as u16,
        }
    }
    /// A valid block with up to eight fields overwritten.
    fn mutated(&mut self) -> Vec<u8> {
        let frames: Vec<Vec<u8>> = (0..1 + self.below(6))
            .map(|i| frame(14 + self.below(300), i as u8))
            .collect();
        let refs: Vec<&[u8]> = frames.iter().map(|f| &f[..]).collect();
        let mut b = block(&refs);
        let table = get(&b, 10);
        for _ in 0..self.below(9) {
            // the header or the table, where the pointers are
            let at = if self.below(2) == 0 {
                self.below(NTH_LEN - 1)
            } else {
                table + self.below(b.len() - table - 1)
            };
            let v = self.field();
            put(&mut b, at, v);
        }
        b
    }
}

/// Holds the walk to what the network stack relies on, for any bytes.
fn walk_is_sound(b: &[u8]) -> bool {
    let Ok(n) = check(b) else { return false };
    assert!(n <= MAX_DATAGRAMS);
    let mut walk = Walk::new(b).unwrap();
    for _ in 0..n {
        let r = walk.next(b).unwrap().unwrap();
        assert!(r.start >= NTH_LEN && r.end <= b.len());
        assert!((FRAME_MIN..=FRAME_MAX).contains(&r.len()));
    }
    assert_eq!(walk.next(b), Ok(None));
    true
}

#[test]
fn random_blocks_never_panic() {
    let mut rng = Rng(0x2016_1605);
    let (mut taken, mut refused) = (0, 0);
    for round in 0..60_000 {
        let b = match round % 3 {
            0 => {
                let n = rng.below(200);
                rng.bytes(n)
            }
            // random behind a valid header: reaches the tables
            1 => {
                let n = 32 + rng.below(200);
                let mut b = rng.bytes(n);
                let table = 12 + 4 * rng.below(4);
                b[..4].copy_from_slice(b"NCMH");
                put(&mut b, 4, 12);
                put(&mut b, 8, 0);
                put(&mut b, 10, table as u16);
                b[table..table + 4].copy_from_slice(b"NCM0");
                b
            }
            _ => rng.mutated(),
        };
        if walk_is_sound(&b) {
            taken += 1;
        } else {
            refused += 1;
        }
    }
    // the generator reaches both sides
    assert!(
        taken > 1000 && refused > 1000,
        "{taken} taken, {refused} refused"
    );
}

/// A block whose bytes change between two steps, as a frame overlapping the tables could be written to.
#[test]
fn a_walk_over_changing_bytes_never_panics() {
    let mut rng = Rng(0xbed5_0c4e);
    for _ in 0..10_000 {
        let mut b = rng.mutated();
        let Ok(mut walk) = Walk::new(&b) else {
            continue;
        };
        let mut n = 0;
        while let Ok(Some(r)) = walk.next(&b) {
            assert!(r.end <= b.len());
            n += 1;
            let at = rng.below(b.len() - 1);
            let v = rng.field();
            put(&mut b, at, v);
        }
        assert!(n <= MAX_DATAGRAMS as usize);
    }
}

#[test]
fn a_good_block_is_found_after_any_stream() {
    let mut rng = Rng(0x00dd_ba11);
    let mut s = Stream::new();
    for i in 0..4_000 {
        for _ in 0..rng.below(4) {
            let data = match rng.below(3) {
                0 => {
                    let n = rng.below(3000);
                    rng.bytes(n)
                }
                1 => rng.mutated(),
                _ => vec![0; rng.below(200)],
            };
            for b in s.transfer(&data, rng.below(2) == 0).into_iter().flatten() {
                walk_is_sound(&b);
            }
        }
        // the end of whatever was in progress
        s.packet(&[]);
        let good = block_of(4 * (11 + rng.below(370)), i as u8 | 1);
        assert_eq!(s.transfer(&good, i % 2 == 0), [Ok(good.clone())]);
    }
}

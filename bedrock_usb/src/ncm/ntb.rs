//! NCM Transfer Blocks, the 16-bit format (NCM 1.0 §3): [Walk] checks and reads what the host sent, [Assembler] finds
//! where a block ends in the packet stream, [write_header] writes the one block shape the device sends.
//!
//! Everything in a received block is the host's claim. Offsets and lengths are checked against the bytes received
//! before they are used, loops are bounded by [MAX_DATAGRAMS] and [MAX_TABLES], and nothing here panics on any
//! input. No alignment is required of the host's tables, as every field is read bytewise.

use core::ops::Range;

/// Length of the block header NTH16 (NCM 1.0 Table 3-1).
pub const NTH_LEN: usize = 12;
/// Length of a datagram pointer table NDP16 without its entries (NCM 1.0 Table 3-3).
const NDP_LEN: usize = 8;
/// Length of a table entry: `wDatagramIndex`, `wDatagramLength`.
const ENTRY_LEN: usize = 4;
/// The shortest table: one entry and the terminator (NCM 1.0 Table 3-3, `wLength`).
const NDP_LEN_MIN: usize = NDP_LEN + 2 * ENTRY_LEN;
const NTH_SIGNATURE: [u8; 4] = *b"NCMH";
/// A table of datagrams without CRC; the CRC form `NCM1` needs SetCrcMode, which the device doesn't offer.
const NDP_SIGNATURE: [u8; 4] = *b"NCM0";

/// The longest Ethernet frame: 1500 bytes of payload and the header, no FCS (`wMaxSegmentSize`).
pub const FRAME_MAX: usize = 1514;
/// The shortest one taken: an Ethernet header.
pub const FRAME_MIN: usize = 14;
/// Datagrams the device takes in one block (`wNtbOutMaxDatagrams`).
pub const MAX_DATAGRAMS: u8 = 32;
/// Datagram pointer tables followed in one block, which also ends a chain that loops.
pub const MAX_TABLES: u8 = 32;
/// Bytes in front of the datagram in a block the device sends.
pub const TX_HEADER_LEN: usize = NTH_LEN + NDP_LEN_MIN;

/// Why a block was dropped.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Malformed {
    /// The transfer ended inside the block header.
    // from 1: `None` of an `Option<Malformed>` is then 0, which keeps `State` in .bss
    Short = 1,
    /// It doesn't start with `NCMH`, or `wHeaderLength` isn't 12.
    Header,
    /// `wBlockLength` is shorter than the header, longer than the buffer or longer than the transfer.
    BlockLength,
    /// A datagram pointer table is outside the block, has a bad length, or isn't an `NCM0` one.
    Table,
    /// More than [MAX_TABLES] tables: a chain that loops.
    TooManyTables,
    /// A datagram is outside the block or isn't [FRAME_MIN] to [FRAME_MAX] bytes long.
    Datagram,
    /// More than [MAX_DATAGRAMS] datagrams.
    TooManyDatagrams,
}

/// The little-endian u16 at `at`, `None` past the end.
fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    let end = at.checked_add(2)?;
    match b.get(at..end)? {
        &[lo, hi] => Some(u16::from_le_bytes([lo, hi]) as usize),
        _ => None,
    }
}

/// Walks the datagrams of one block. Holds offsets only, so a datagram can be lent out mutably between two steps;
/// each step checks what it reads again.
#[derive(Copy, Clone, Debug)]
pub struct Walk {
    /// Length of the block, at most that of the buffer it was started on.
    block: usize,
    /// The next entry to read and the end of its table; equal when the table is done.
    entry: usize,
    table_end: usize,
    /// The table after this one, 0 for none.
    next_table: usize,
    tables: u8,
    datagrams: u8,
}

impl Walk {
    /// Starts on `ntb`, the bytes of one transfer. Bytes after `wBlockLength` are padding.
    pub fn new(ntb: &[u8]) -> Result<Self, Malformed> {
        if ntb.len() < NTH_LEN {
            return Err(Malformed::Short);
        }
        let field = |at| u16_at(ntb, at).ok_or(Malformed::Short);
        if !ntb.starts_with(&NTH_SIGNATURE) || field(4)? != NTH_LEN {
            return Err(Malformed::Header);
        }
        // 0: "the length of the block is determined by a short packet" (NCM 1.0 Table 3-1)
        let block = match field(8)? {
            0 => ntb.len(),
            n if (NTH_LEN..=ntb.len()).contains(&n) => n,
            _ => return Err(Malformed::BlockLength),
        };
        Ok(Walk {
            block,
            entry: 0,
            table_end: 0,
            next_table: field(10)?,
            tables: 0,
            datagrams: 0,
        })
    }

    /// The range of the next datagram in `ntb`, the buffer the walk was started on; `None` after the last one.
    pub fn next(&mut self, ntb: &[u8]) -> Result<Option<Range<usize>>, Malformed> {
        let ntb = ntb.get(..self.block).ok_or(Malformed::BlockLength)?;
        loop {
            if self.entry >= self.table_end {
                if self.next_table == 0 {
                    return Ok(None);
                }
                self.open_table(ntb)?;
            }
            let index = u16_at(ntb, self.entry).ok_or(Malformed::Table)?;
            let len = u16_at(ntb, self.entry + 2).ok_or(Malformed::Table)?;
            self.entry += ENTRY_LEN;
            if index == 0 || len == 0 {
                // the terminator: whatever follows it in the table is ignored
                self.entry = self.table_end;
                continue;
            }
            // both came from a u16, the sum can't overflow
            let end = index + len;
            if index < NTH_LEN || end > ntb.len() || !(FRAME_MIN..=FRAME_MAX).contains(&len) {
                return Err(Malformed::Datagram);
            }
            if self.datagrams == MAX_DATAGRAMS {
                return Err(Malformed::TooManyDatagrams);
            }
            self.datagrams += 1;
            return Ok(Some(index..end));
        }
    }

    fn open_table(&mut self, ntb: &[u8]) -> Result<(), Malformed> {
        if self.tables == MAX_TABLES {
            return Err(Malformed::TooManyTables);
        }
        self.tables += 1;
        let at = self.next_table;
        let table = ntb.get(at..).ok_or(Malformed::Table)?;
        let len = u16_at(table, 4).ok_or(Malformed::Table)?;
        if at < NTH_LEN
            || !table.starts_with(&NDP_SIGNATURE)
            || len < NDP_LEN_MIN
            || !len.is_multiple_of(ENTRY_LEN)
            || len > table.len()
        {
            return Err(Malformed::Table);
        }
        self.next_table = u16_at(table, 6).ok_or(Malformed::Table)?;
        self.entry = at + NDP_LEN;
        self.table_end = at + len;
        Ok(())
    }
}

/// Checks a whole block and gives its number of datagrams: one bad offset or length anywhere refuses all of it.
pub fn check(ntb: &[u8]) -> Result<u8, Malformed> {
    let mut walk = Walk::new(ntb)?;
    while walk.next(ntb)?.is_some() {}
    Ok(walk.datagrams)
}

/// Writes the header and pointer table of a block with one datagram of `len` bytes, which starts at
/// [TX_HEADER_LEN]; gives the length of the block.
pub fn write_header(header: &mut [u8; TX_HEADER_LEN], sequence: u16, len: u16) -> usize {
    let block = TX_HEADER_LEN as u16 + len;
    header.fill(0);
    let mut put = |at: usize, bytes: &[u8]| header[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, &NTH_SIGNATURE);
    put(4, &(NTH_LEN as u16).to_le_bytes());
    put(6, &sequence.to_le_bytes());
    put(8, &block.to_le_bytes());
    put(10, &(NTH_LEN as u16).to_le_bytes()); // wNdpIndex: right after the header
    put(12, &NDP_SIGNATURE);
    put(16, &(NDP_LEN_MIN as u16).to_le_bytes());
    // 18: wNextNdpIndex 0, no further table
    put(20, &(TX_HEADER_LEN as u16).to_le_bytes());
    put(22, &len.to_le_bytes());
    // 24: the terminator, zeros
    block as usize
}

/// What a packet did to the block being received.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The block goes on, or the packet was between two blocks and carries nothing.
    More,
    /// The buffer holds a whole transfer of this many bytes, still to be checked.
    Block(usize),
    /// The transfer is no block: dropped, and what is left of it will be skipped.
    Bad(Malformed),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Expect {
    /// A block starts with the next packet.
    Start,
    /// The block in the buffer goes on.
    Middle,
    /// The last block ended by its length on a packet boundary. A zero-length packet or padding may follow.
    Tail,
    /// Inside a transfer that was refused.
    Skip,
}

/// Finds the blocks in the packets of the bulk OUT endpoint.
///
/// A block ends with a short packet, or on a packet boundary once `wBlockLength` bytes are there or the buffer is
/// full. So the end doesn't depend on a zero-length packet: Windows sends none, and pads a block that ends on a
/// packet boundary with one more zero byte, or with nothing when it is `dwNtbOutMaxSize` long
/// (NCM-Driver-for-Windows, `UsbNcmHostDevice::TransmitFrames`). A host that sends the zero-length packet is
/// served the same.
#[derive(Debug)]
pub struct Assembler {
    max_packet: usize,
    capacity: usize,
    pos: usize,
    /// Bytes to wait for before a full packet can end the block.
    end: usize,
    expect: Expect,
}

impl Assembler {
    /// For packets of `max_packet` bytes into a buffer of `capacity`, a multiple of it.
    pub const fn new(max_packet: usize, capacity: usize) -> Self {
        assert!(
            max_packet > NTH_LEN,
            "a full packet holds the NTB header: max_packet 16 or more"
        );
        assert!(
            capacity >= max_packet && capacity.is_multiple_of(max_packet),
            "the NTB buffer is a multiple of the endpoint's max_packet"
        );
        Assembler {
            max_packet,
            capacity,
            pos: 0,
            end: 0,
            expect: Expect::Start,
        }
    }

    /// Forgets the block in progress: the endpoint was disabled.
    pub fn restart(&mut self) {
        self.pos = 0;
        self.expect = Expect::Start;
    }

    /// Where the next packet goes in `buf`, the buffer of `capacity` bytes: always a whole packet's room.
    pub fn space<'a>(&self, buf: &'a mut [u8]) -> &'a mut [u8] {
        // pos is a multiple of max_packet below capacity whenever a packet is awaited
        buf.get_mut(self.pos..self.pos + self.max_packet)
            .unwrap_or_default()
    }

    /// Takes the packet of `len` bytes that was read into [Assembler::space] of `buf`.
    pub fn packet(&mut self, buf: &[u8], len: usize) -> Step {
        let short = len < self.max_packet;
        if self.expect != Expect::Middle {
            let packet = buf.get(..len).unwrap_or_default();
            if !packet.starts_with(&NTH_SIGNATURE) {
                return self.not_a_start(packet, short);
            }
            self.pos = 0;
            self.end = match (u16_at(packet, 8), len < NTH_LEN) {
                (Some(0), false) => self.capacity,
                (Some(n), false) if (NTH_LEN..=self.capacity).contains(&n) => n,
                (_, true) | (None, _) => return self.refuse(Malformed::Short, short),
                _ => return self.refuse(Malformed::BlockLength, short),
            };
        }
        self.pos += len;
        if short || self.pos >= self.end {
            let total = self.pos;
            self.pos = 0;
            self.expect = if short { Expect::Start } else { Expect::Tail };
            Step::Block(total)
        } else {
            self.expect = Expect::Middle;
            Step::More
        }
    }

    fn not_a_start(&mut self, packet: &[u8], short: bool) -> Step {
        let padding = match self.expect {
            Expect::Skip => true,
            Expect::Tail => packet.iter().all(|&b| b == 0),
            Expect::Start | Expect::Middle => packet.is_empty(),
        };
        if !padding {
            let why = if packet.len() < NTH_LEN {
                Malformed::Short
            } else {
                Malformed::Header
            };
            return self.refuse(why, short);
        }
        if short {
            self.expect = Expect::Start;
        }
        Step::More
    }

    fn refuse(&mut self, why: Malformed, short: bool) -> Step {
        self.pos = 0;
        self.expect = if short { Expect::Start } else { Expect::Skip };
        Step::Bad(why)
    }
}

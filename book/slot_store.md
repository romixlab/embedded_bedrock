# Slot store: a document that survives power cuts

Some data is too large for a settings record and too valuable to lose. Examples are a keymap, a calibration table, or an image. The crate `bedrock_slot_store` keeps one such document in the flash memory of a microcontroller. A power cut at any moment leaves either the old document or the new one, whole.

This page describes how the data lies in flash, why each step happens in its order, and how to use the crate on an RP2350, an STM32G0, and an STM32H7.

## Two slots, one of them active

The store owns a region of flash and divides it into two equal slots. Each slot holds a header and a document. The header carries the document's length, its checksum, and a sequence number.

One slot is active: it holds the newest document whose checksum is correct. A new document always goes into the other slot, so the active one stays untouched until the new one is complete. For example, with sequence number 7 in slot 0, an upload goes into slot 1 and gets sequence number 8. Once its header is written, slot 1 is active, and slot 0 still holds the previous version.

The previous version remains readable until the next upload begins, because that upload erases it.

No buffer for the whole document is needed. An 8 KiB document streams into the inactive slot through a buffer of 256 bytes.

## What a slot looks like

Both slots start at an erase sector boundary and have the same whole number of sectors. All numbers are little-endian.

| Offset in the slot | Size | Content |
|---|---|---|
| 0 | 32 bytes | Header, copy 0 |
| 64 | 32 bytes | Header, copy 1 |
| 128 | 32 bytes | Header, copy 2, normally erased |
| 192 | 32 bytes | Header, copy 3, normally erased |
| 256 | up to the end of the slot | Document |

The document starts at offset 256 because that is the program page of a QSPI flash. The document therefore never shares a page with the header. It is also aligned for direct memory access and for every flash word size the crate supports.

A header copy has this layout:

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | 4 | magic | The bytes `BSLT` |
| 4 | 1 | format | Format version, 1 |
| 5 | 1 | document | Which document this is, 0 today |
| 6 | 2 | reserved | 0 |
| 8 | 4 | seq | Sequence number |
| 12 | 4 | len | Length of the document in bytes |
| 16 | 4 | crc | CRC-32C of the document |
| 20 | 8 | reserved | 0 |
| 28 | 4 | header crc | CRC-32C of bytes 0 to 27 |

The field `document` leaves room for a region that holds several documents. The magic, the format version, and the header checksum stay at their offsets in every later format. Old firmware can therefore recognise a newer slot and leave it alone.

CRC-32C is the Castagnoli polynomial, in the form that iSCSI uses. Its value for the text `123456789` is `0xE3069283`.

### Why 32 bytes

Flash with error correction (ECC) stores check bits with each flash word, so a word can be programmed only once after an erase. The flash word is 8 bytes on an STM32G0 and 32 bytes on an STM32H7. A header copy of 32 bytes fills exactly one H7 word or four G0 words, and no word is ever written twice.

The manuals explain what a second write would do:

- STM32G0B1 (RM0444 Rev 6, section 3.3.8): programming a used address with a value other than zero is refused with `PROGERR`. Erratum ES0548 Rev 4, 2.2.3, adds that even zeros fail over a location that was programmed with all ones. There is no workaround, and all silicon revisions are affected.
- STM32H72x and STM32H73x (RM0468 Rev 3, section 4.3.9): overwriting a word that is not erased can leave an inconsistent ECC, which every later read reports.

## Writing a new document

1. `begin(len)` checks that the document fits. It also repairs the active slot's header if a power cut had left it weak (see below).
2. `erase_step()` erases one sector per call, starting with the sector that holds the header. Only the sectors the new document needs are erased. The firmware answers its other work between two calls.
3. `write(chunk)` appends bytes in order. Chunks may have any length. The store collects them in its buffer and programs whole buffers, so each QSPI page is programmed once.
4. `verify(crc)` programs the rest, reads the whole document back from flash, and compares its checksum with the one the sender gave. The firmware may now decode the document and refuse it. Nothing has switched yet.
5. `commit(crc)` runs the same check if `verify` did not. Then it writes header copy 0 and reads it back, and does the same with copy 1. The first header copy is the moment of the switch.

A sector is erased even if it reads as erased. A power cut during an erase can leave cells that read as erased today and differently tomorrow.

### Why the header has copies

A power cut can also strike while a header copy is being written. Its cells may then hold too little charge to be safe: the copy reads correctly at the next start, and fails weeks later. With a single copy, the store would treat the new document as active and would erase the previous one at the next upload. If the weak copy failed after that, both documents would be lost.

The store prevents this in two ways. A commit writes two copies. In addition, `begin` reads both slots again and counts the valid header copies of the active one before anything is erased. If there are fewer than two, it writes another copy into a place that is still erased and reads it back.

The same repair is available as `repair()`. Call it once after the start, when the supply is stable. Without it, a weak copy could fail while no upload happens, and the previous document would become active again.

The four places allow two interrupted repairs after an interrupted commit. If no place is left, the upload goes on with the copy that just read correctly, and `Counters::weak_headers` records it.

## What happens at start

`scan()` reads both slots and never writes. A slot is valid if one of its header copies has a correct magic and checksum. The length in it must fit, and the document's checksum must be correct. If both slots are valid, the one with the higher sequence number is active.

The table lists every moment at which the power can fail, with slot 0 active and an upload into slot 1:

| Power fails | Slot 0 | Slot 1 | Active after the restart |
|---|---|---|---|
| While the header sector of slot 1 is erased | Whole | Previous document, or damaged | Slot 0 |
| Between two sector erases | Whole | No header | Slot 0 |
| While the document is written | Whole | No header | Slot 0 |
| While header copy 0 is written | Whole | Header missing or torn | Slot 0 |
| Same, but the copy happens to read correctly | Whole | Whole | Slot 1 |
| While header copy 1 is written | Whole | Whole, one copy | Slot 1 |
| While `begin` or `repair` adds a header copy | Whole, one copy | Previous document | Slot 0 |

The sequence number of a new document is one more than the highest one found in any valid header. This holds even if that header's document is damaged. Sequence numbers are compared so that the step from 4294967295 to 0 counts as newer.

## Errors the store refuses to guess about

- A slot with a valid header of another format or document number was written by other firmware. `begin` returns `Error::Foreign` and erases nothing.
- If a slot cannot be read, it might hold the newest document. `begin` returns the flash driver's error and erases nothing.

In both cases `erase_all()` is the way out. It discards everything, so the firmware must call it only on an explicit request.

An error during an upload drops that upload and leaves the active document as it was. There is one special case. If `commit` fails after it started to write headers, the new document may still be active after a restart. This equals a power cut at the same moment.

Every error an operation returns is counted in `Counters`, as are damaged headers and documents found by `scan`.

## Flash requirements

The store works on any driver with the `NorFlash` trait of `embedded-storage-async` that meets these conditions:

- Erased flash reads as `0xFF`. The STM32L0 and STM32L1 erase to zero and are not supported.
- A flash word has at most 32 bytes, and its size divides 32.
- The store has the only driver for its region, and the linker script keeps the region out of `FLASH` (checks FLS-2 and MEM-1 in the [check catalogue](checks.md)).

### RP2350

The XIP (execute in place) window is not available while the flash is erased or programmed, so the other core and direct memory access must not use it then (check FLS-3). Each `erase_step` blocks for the time of one 4 KiB sector erase, which the flash's datasheet gives.

Memory-mapped reads depend on how the firmware was started. If the boot ROM started it from a partition, address `0x10000000` shows the start of that partition, not flash offset 0. Addresses past the mapped partition give a bus fault (RP2350 datasheet, section 5.1.19). The firmware must then map the region itself through a free `ATRANS` register and pass `with_mapping` the address that matches. `read` uses the flash driver and does not need the mapping.

Appendix D of the RP2350 datasheet lists one erratum on the XIP cache, RP2350-E11. It affects the silicon revisions A2, A3, and A4: a clean by set and way can modify the tag of dirty lines. Read-only flash has no dirty lines, so the store is not affected. Firmware that also uses writable PSRAM behind the same cache needs the workaround given there.

### STM32G0

After a power cut, a flash word may have an ECC error that cannot be corrected. Reading it raises a non-maskable interrupt (RM0444 Rev 6, section 3.3.3). Wrap the driver in `ww_ecc_flash`, which reads such words as zeros (check FLS-1). The store then sees a damaged header and ignores it.

A place for a header copy can read as erased and still refuse to be programmed, because its word was programmed before the power failed (RM0444 Rev 6, section 3.3.8). The store reads every copy back. If the copy is not there, the store counts it in `Counters::header_copies_failed` and takes the next place.

Dual-bank parts have erratum ES0548 2.2.10: prefetch can fail on a branch between banks. Data in the second bank is explicitly listed there as safe.

### STM32H7

Uncorrectable ECC errors raise a bus error (RM0468 Rev 3, section 4.7.7), so the driver needs `ww_ecc_flash` here too. The errata sheet ES0491 Rev 9 (STM32H72x and STM32H73x) lists no limitation of the embedded flash interface.

An erase sector has 128 KiB, so the two slots take at least 256 KiB, whatever the size of the document. Code that runs from the same bank stops during an erase. The factory constants in system memory, such as the unique ID and the calibration values, belong to bank 1. Reading them waits too while bank 1 is erased ([STM32 gotcha 285](http://www.efton.sk/STM32/gotcha/g285.html)). Keep the region out of the data cache, or invalidate the cache after each write, before you use memory-mapped reads.

## Using the crate

```rust
static BUFFER: StaticCell<[u8; 256]> = StaticCell::new();

// The region's offsets in the flash, as the driver counts them
let mut store = SlotStore::new(flash, 0x1F_0000..0x1F_8000, BUFFER.init([0; 256]))?;
store.scan().await?;
store.repair().await?;

if let Some(document) = store.active() {
    let mut start = [0; 16];
    let start = store.read(&document, Bytes::new(0), &mut start).await?;
}

// A new document, as its bytes arrive from the host
store.begin(Bytes::new(len)).await?;
while store.erase_step().await? == Erase::More {
    // other work of this task
}
store.write(chunk).await?;
store.verify(crc).await?; // decode and check the document here
store.commit(crc).await?;
```

On flash that is mapped into memory, `with_mapping` tells the store the address of flash offset 0. Afterwards `bytes(&document)` returns the document as a `&[u8]` without a copy. The slice borrows the store, so the compiler rejects an upload while the slice is in use. Ask for it again after each step.

A document of length 0 is valid. It replaces the active document as safely as any other, which makes it the way to return to built-in defaults.

## Limits

- The region's position and size are not stored. A firmware update that moves or resizes the region loses the document.
- The checksum detects damage, not tampering. Sign the document if its origin matters.
- `scan` reads both documents completely. The time grows with their length; the feature `table-256` of `ww_crc` makes the checksum faster for 1 KiB of flash.
- The store takes about 4.5 KiB of code on a Cortex-M0+ at `opt-level = "z"`, and its largest stack frame is about 250 bytes.
- Every upload erases one of the slots, so the flash lasts for twice its rated number of erase cycles.

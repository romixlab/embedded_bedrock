//! RP2350 A/B partitions with try before you buy (ROB-20), as values: the partition table firmware puts into its
//! image for the host to install, the ROM's record of a boot, and when a trial image has run out of time. The
//! runtime (feature `rp235x`) reads the record, buys and reads flash outside the partition.
//!
//! The flow (RP2350 datasheet 5.1.16, 5.1.17): the host writes a new image into the partition that would not boot
//! now and reboots with FLASH_UPDATE to its start. The ROM enters the image, which is flagged TBYB in its IMAGE_DEF,
//! "under a watchdog timer, and has 16.7 seconds to mark itself OK via the explicit_buy() function". A buy erases
//! the first sector of the other partition and clears the flag. Without a buy the watchdog resets, and "a non TBYB
//! image will always be chosen over a TBYB image in A/B partitions during a normal non-FLASH_UPDATE boot": the
//! previous image runs again. The firmware's own watchdog replaces the ROM's count ("It can also be extended by
//! reloading the watchdog counter, at the risk of getting stuck in the tentative image"), so its feeder stops
//! feeding a trial that has not bought in [BUY_WITHIN] ([trial_go_on]).
//!
//! A partition is mapped at the start of XIP (0x1000_0000) and sized to the partition: "Accessing flash addresses
//! beyond the size of the booted partition (but below the 0x11000000 chip select watermark) returns a bus fault."
//! (5.1.19). Flash outside the partitions, a settings store, is read through the untranslated window
//! [XIP_UNTRANSLATED_BASE].

use core::time::Duration;

/// A flash sector, the unit of partitions (datasheet 5.9.4.2).
pub const SECTOR: u32 = 4096;
/// "Uncached, untranslated XIP access – bypass QMI address translation" (datasheet 2.2, 4.4): flash storage address
/// 0 seen past the partition's mapping.
pub const XIP_UNTRANSLATED_BASE: usize = 0x1c00_0000;
/// The flash the partition table's sectors can name: two chip selects of 16 MiB (datasheet 5.9.4).
pub const FLASH_MAX: u32 = 32 * 1024 * 1024;

/// Partition permissions (datasheet 5.9.4.2, table 500), the same bits in both words of a partition.
pub mod perm {
    /// Readable by Secure code
    pub const S_R: u32 = 0x0400_0000;
    /// Writable by Secure code
    pub const S_W: u32 = 0x0800_0000;
    /// Readable by Non-secure code
    pub const NS_R: u32 = 0x1000_0000;
    /// Writable by Non-secure code
    pub const NS_W: u32 = 0x2000_0000;
    /// Readable by the boot loader (PICOBOOT, UF2)
    pub const NSBOOT_R: u32 = 0x4000_0000;
    /// Writable by the boot loader (PICOBOOT, UF2)
    pub const NSBOOT_W: u32 = 0x8000_0000;
    /// Everything, as flash without a partition table
    pub const ALL: u32 = S_R | S_W | NS_R | NS_W | NSBOOT_R | NSBOOT_W;
}

/// Partition flags (datasheet 5.9.4.2, table 502).
pub mod flag {
    /// Link type A_PARTITION: this is a B partition; the link value is its A partition's number
    pub const LINK_A_PARTITION: u32 = 0x1 << 1;
    /// Bit position of the link value
    pub const LINK_VALUE_LSB: u32 = 3;
    /// Never booted on RISC-V
    pub const NOT_BOOTABLE_RISCV: u32 = 0x0000_0400;
    /// Unpartitioned space: a UF2 of the ABSOLUTE family is written where it says
    pub const ACCEPTS_ABSOLUTE: u32 = 0x0000_8000;
    /// A UF2 of the RP2350_ARM_S family may be written into this partition
    pub const ACCEPTS_RP2350_ARM_S: u32 = 0x0002_0000;
}

/// Block markers and item types (datasheet 5.9.1; picobin.h). The datasheet's table 499 prints 0x44 for the
/// PARTITION_TABLE item, the ENTRY_POINT item's type; picobin.h, picotool and embassy-rp use 0x0a.
const BLOCK_START: u32 = 0xffff_ded3;
const BLOCK_END: u32 = 0xab12_3579;
const ITEM_PARTITION_TABLE: u32 = 0x0a;
const ITEM_LAST: u32 = 0xff;
/// PARTITION_TABLE item, top byte: singleton flag. With it the ROM looks for no table in slot 1.
const SINGLETON: u32 = 1 << 31;

/// Words of the PARTITION_TABLE item of [AbLayout::table]: its header, the unpartitioned space's flags and two words
/// of each partition.
const TABLE_ITEM_WORDS: u32 = 6;
/// Words of [AbLayout::table]: block header, the item, the last item, the link and the footer.
pub const AB_TABLE_WORDS: usize = 1 + TABLE_ITEM_WORDS as usize + 3;

/// Two partitions of the same size, A and B, for one image; everything else is unpartitioned: slot 0 with the
/// table, and data the firmware keeps outside the images. The A partition comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct AbLayout {
    /// Flash offset of partition A
    pub a: u32,
    /// Flash offset of partition B
    pub b: u32,
    /// Bytes of each partition
    pub size: u32,
}

impl AbLayout {
    /// A at `a`, B at `b`, `size` bytes each; whole sectors, A after slot 0, B after A, inside the flash the table
    /// can name.
    ///
    /// # Panics
    ///
    /// When the layout breaks a rule above; in a `const` the build fails instead.
    pub const fn new(a: u32, b: u32, size: u32) -> Self {
        assert!(
            a.is_multiple_of(SECTOR) && b.is_multiple_of(SECTOR) && size.is_multiple_of(SECTOR),
            "partitions are whole sectors"
        );
        assert!(size > 0, "a partition holds at least one sector");
        assert!(a >= SECTOR, "slot 0, the first sector, holds the table");
        assert!(a + size <= b, "B comes after A");
        assert!(
            b as u64 + size as u64 <= FLASH_MAX as u64,
            "the table names 32 MiB of flash"
        );
        Self { a, b, size }
    }

    /// The partition's permissions_and_location word (datasheet 5.9.4.2, table 501): first and last sector.
    const fn location(start: u32, size: u32) -> u32 {
        let first = start / SECTOR;
        let last = (start + size) / SECTOR - 1;
        perm::ALL | last << 13 | first
    }

    /// The permissions_and_flags word of A, or of B, which links to A, partition 0 (link value 0).
    const fn flags(b: bool) -> u32 {
        let link = if b { flag::LINK_A_PARTITION } else { 0 };
        perm::ALL | flag::ACCEPTS_RP2350_ARM_S | flag::NOT_BOOTABLE_RISCV | link
    }

    /// Partition A's permissions_and_location and permissions_and_flags words, as the ROM reports them.
    pub const fn a_words(self) -> [u32; 2] {
        [Self::location(self.a, self.size), Self::flags(false)]
    }

    /// Partition B's words.
    pub const fn b_words(self) -> [u32; 2] {
        [Self::location(self.b, self.size), Self::flags(true)]
    }

    /// The unpartitioned space's permissions_and_flags word: open to everyone like flash without a table, and UF2s
    /// of the ABSOLUTE family land where they say (the RP2350-E10 workaround for UF2 drag and drop needs it).
    pub const fn unpartitioned_words(self) -> u32 {
        perm::ALL | flag::ACCEPTS_ABSOLUTE
    }

    /// The PARTITION_TABLE block for slot 0 (datasheet 5.9.1, 5.9.4.1): one block in its own loop, the singleton
    /// flag set, partition 0 is A, partition 1 is B linked to A. No version, no hash, no signature.
    pub const fn table(self) -> [u32; AB_TABLE_WORDS] {
        let [a_location, a_flags] = self.a_words();
        let [b_location, b_flags] = self.b_words();
        [
            BLOCK_START,
            SINGLETON | 2 << 24 | TABLE_ITEM_WORDS << 8 | ITEM_PARTITION_TABLE,
            self.unpartitioned_words(),
            a_location,
            a_flags,
            b_location,
            b_flags,
            TABLE_ITEM_WORDS << 8 | ITEM_LAST,
            0,
            BLOCK_END,
        ]
    }

    /// [table](Self::table) as the bytes in flash, little-endian.
    pub const fn table_bytes(self) -> [u8; AB_TABLE_WORDS * 4] {
        let words = self.table();
        let mut bytes = [0; AB_TABLE_WORDS * 4];
        let mut i = 0;
        while i < AB_TABLE_WORDS {
            let w = words[i].to_le_bytes();
            bytes[4 * i] = w[0];
            bytes[4 * i + 1] = w[1];
            bytes[4 * i + 2] = w[2];
            bytes[4 * i + 3] = w[3];
            i += 1;
        }
        bytes
    }

    /// Flash offset of the partition that did not boot: `booted` is [BootInfo::partition], 0 for A, 1 for B; `None`
    /// for a boot from anywhere else. After a buy the firmware erases its first sector when the ROM left it: the
    /// datasheet has the buy erase it (5.1.17) and `explicit_buy` do so only on a downgrade (5.4.8.4), and images
    /// without a VERSION item tie, so the old image could otherwise boot again.
    pub const fn other(self, booted: i8) -> Option<u32> {
        match booted {
            0 => Some(self.b),
            1 => Some(self.a),
            _ => None,
        }
    }

    /// Whether flash `offset..offset + len` lies outside both partitions, where a store may live.
    pub const fn outside(self, offset: u32, len: u32) -> bool {
        apart(offset, len, self.a, self.size) && apart(offset, len, self.b, self.size)
    }
}

/// Whether `offset..offset + len` and `start..start + size` share no byte.
const fn apart(offset: u32, len: u32, start: u32, size: u32) -> bool {
    offset as u64 + len as u64 <= start as u64 || offset as u64 >= start as u64 + size as u64
}

/// `get_sys_info` flag BOOT_INFO (datasheet 5.4.8.20): four words about the most recent boot.
pub const SYS_INFO_BOOT_INFO: u32 = 0x0040;
/// BOOT_INFO TBYB and update flags (bootrom_constants.h `BOOT_TBYB_AND_UPDATE_FLAG_*`).
pub mod tbyb_flag {
    /// The image was entered on trial and has not bought yet
    pub const BUY_PENDING: u8 = 0x1;
    /// A rollback version was written to OTP
    pub const OTP_VERSION_APPLIED: u8 = 0x2;
    /// The other image of the A/B pair was erased
    pub const OTHER_ERASED: u8 = 0x4;
}
/// Boot types (bootrom_constants.h `BOOT_TYPE_*`), the low bits of [BootInfo::boot_type].
pub mod boot_type {
    /// A normal boot
    pub const NORMAL: u8 = 0;
    /// Into BOOTSEL
    pub const BOOTSEL: u8 = 2;
    /// An image in RAM
    pub const RAM_IMAGE: u8 = 3;
    /// The boot after a flash update, which prefers the updated partition
    pub const FLASH_UPDATE: u8 = 4;
    /// Set when a boot loader chained into the image
    pub const CHAINED_FLAG: u8 = 0x80;
}

/// The ROM's record of the most recent boot: `get_sys_info` BOOT_INFO (datasheet 5.4.8.20), "updated on regular non
/// BOOTSEL boots".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct BootInfo {
    /// [tbyb_flag] bits
    pub tbyb_and_update: u8,
    /// The partition booted: 0 to 15, or -1 none, -2 slot 0, -3 slot 1, -4 an image the ROM was handed
    pub partition: i8,
    /// [boot_type] of the most recent boot
    pub boot_type: u8,
    /// The partition (numbered as `partition`) the diagnostic word is about
    pub diagnostic_partition: i8,
    /// Boot diagnostic bits (bootrom_constants.h `BOOT_DIAGNOSTIC_*`)
    pub diagnostic: u32,
    /// The parameters of the last reboot
    pub reboot_params: [u32; 2],
}

impl BootInfo {
    /// From the four words after the flags word: 0xttppbbdd, the diagnostic, two reboot parameters.
    pub const fn from_words(words: [u32; 4]) -> Self {
        let [dd, bb, pp, tt] = words[0].to_le_bytes();
        Self {
            tbyb_and_update: tt,
            partition: pp as i8,
            boot_type: bb,
            diagnostic_partition: dd as i8,
            diagnostic: words[1],
            reboot_params: [words[2], words[3]],
        }
    }

    /// The running image is on trial: it must buy, or the previous image boots after the next reset.
    pub const fn buy_pending(self) -> bool {
        self.tbyb_and_update & tbyb_flag::BUY_PENDING != 0
    }

    /// The boot was a FLASH_UPDATE boot.
    pub const fn flash_update(self) -> bool {
        self.boot_type & !boot_type::CHAINED_FLAG == boot_type::FLASH_UPDATE
    }
}

/// Where this boot stands with try before you buy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum TrialState {
    /// Not on trial: a normal boot, or an image without the TBYB flag
    None,
    /// On trial, not bought yet: the previous image boots after the next reset
    Pending,
    /// On trial and bought in this boot
    Bought,
}

/// How long after boot a trial image may take to buy: below the ROM's 16.7 s, so the firmware's own watchdog,
/// which took over the ROM's, resets in about the same time as the ROM would have.
pub const BUY_WITHIN: Duration = Duration::from_secs(15);

/// The feeder's `go_on` (bedrock_watchdog `decide`) for a trial: true unless a buy is pending, the image has not
/// bought and `since_boot` reached `within`. A trial image that hangs in a way that keeps the feeder going (USB never
/// up, no host) stops being fed and the previous image boots.
pub const fn trial_go_on(
    buy_pending: bool,
    bought: bool,
    since_boot: Duration,
    within: Duration,
) -> bool {
    !buy_pending || bought || since_boot.as_micros() < within.as_micros()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// truekeys' layout: A from sector 2, B after it, 2028 KiB each, stores at the end of 4 MiB outside both.
    const TRUEKEYS: AbLayout = AbLayout::new(0x2000, 0x1f_d000, 0x1f_b000);

    #[test]
    fn table_words() {
        let t = TRUEKEYS.table();
        assert_eq!(t[0], 0xffff_ded3);
        // singleton, two partitions, 6 words, PARTITION_TABLE
        assert_eq!(t[1], 0x8200_060a);
        assert_eq!(t[2], perm::ALL | 0x8000);
        // A: sectors 2..=508; B: sectors 509..=1015
        assert_eq!(t[3], perm::ALL | 508 << 13 | 2);
        assert_eq!(t[4], perm::ALL | 0x0002_0400);
        assert_eq!(t[5], perm::ALL | 1015 << 13 | 509);
        // B links to A, partition 0
        assert_eq!(t[6], perm::ALL | 0x0002_0402);
        // LAST item over the 6 words, the link to itself, the footer
        assert_eq!(&t[7..], &[0x0000_06ff, 0, 0xab12_3579]);
        assert_eq!(TRUEKEYS.a_words(), [t[3], t[4]]);
        assert_eq!(TRUEKEYS.b_words(), [t[5], t[6]]);
        assert_eq!(TRUEKEYS.unpartitioned_words(), t[2]);
    }

    #[test]
    fn table_bytes_are_little_endian() {
        let b = TRUEKEYS.table_bytes();
        assert_eq!(&b[..8], &[0xd3, 0xde, 0xff, 0xff, 0x0a, 0x06, 0x00, 0x82]);
        assert_eq!(&b[36..], &[0x79, 0x35, 0x12, 0xab]);
    }

    #[test]
    fn outside_the_partitions() {
        // the keymap and settings stores at the end of flash
        assert!(TRUEKEYS.outside(0x3f_8000, 0x8000));
        // slot 0 and the gap after it
        assert!(TRUEKEYS.outside(0, 0x2000));
        assert!(!TRUEKEYS.outside(0x1000, 0x1001));
        assert!(!TRUEKEYS.outside(0x1f_c000, 0x1000));
        assert!(!TRUEKEYS.outside(0x3f_7fff, 1));
        assert!(TRUEKEYS.outside(0x3f_8000, 0));
    }

    #[test]
    fn the_other_partition() {
        assert_eq!(TRUEKEYS.other(0), Some(0x1f_d000));
        assert_eq!(TRUEKEYS.other(1), Some(0x2000));
        assert_eq!(TRUEKEYS.other(-2), None);
        assert_eq!(TRUEKEYS.other(2), None);
    }

    #[test]
    #[should_panic(expected = "B comes after A")]
    fn overlapping_partitions() {
        AbLayout::new(0x2000, 0x3000, 0x2000);
    }

    #[test]
    #[should_panic(expected = "slot 0")]
    fn a_over_slot_0() {
        AbLayout::new(0, 0x10_0000, 0x1000);
    }

    #[test]
    #[should_panic(expected = "whole sectors")]
    fn part_sectors() {
        AbLayout::new(0x2000, 0x10_0000, 0x1001);
    }

    #[test]
    fn boot_info_fields() {
        // tt=01 buy pending, pp=01 partition B, bb=04 flash update, dd=ff none
        let i = BootInfo::from_words([0x0101_04ff, 0x4040, 0x1000_2000, 0]);
        assert!(i.buy_pending());
        assert!(i.flash_update());
        assert_eq!(i.partition, 1);
        assert_eq!(i.diagnostic_partition, -1);
        assert_eq!(i.diagnostic, 0x4040);
        assert_eq!(i.reboot_params, [0x1000_2000, 0]);
        // a normal boot of slot 0, chained flag set: neither
        let i = BootInfo::from_words([0x04fe_80fe, 0, 0, 0]);
        assert!(!i.buy_pending());
        assert!(!i.flash_update());
        assert_eq!(i.partition, -2);
        assert_eq!(i.tbyb_and_update, tbyb_flag::OTHER_ERASED);
        assert!(BootInfo::from_words([0x0000_8400, 0, 0, 0]).flash_update());
    }

    #[test]
    fn trial_deadline() {
        let s = Duration::from_secs;
        // not on trial, or bought: always fed
        assert!(trial_go_on(false, false, s(100), BUY_WITHIN));
        assert!(trial_go_on(true, true, s(100), BUY_WITHIN));
        // on trial: fed until the deadline
        assert!(trial_go_on(true, false, s(14), BUY_WITHIN));
        assert!(!trial_go_on(true, false, s(15), BUY_WITHIN));
        assert!(BUY_WITHIN < Duration::from_millis(16_700));
    }
}

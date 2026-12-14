//! What went wrong since boot, for the firmware to report.

/// Events since boot; a full counter stays at its maximum.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Counters {
    /// Documents committed.
    pub commits: u32,
    /// Errors of the flash driver that ended a call.
    pub flash_errors: u32,
    /// Calls refused: out of order, too long, outside the document, over a foreign slot.
    pub refused: u32,
    /// Uploads whose bytes in flash don't have the sender's checksum.
    pub crc_mismatches: u32,
    /// Commits that could not write a single header copy.
    pub header_failures: u32,
    /// Header copies that were written and did not read back.
    pub header_copies_failed: u32,
    /// Active slots that had fewer than two header copies and got another one before an upload.
    pub headers_repaired: u32,
    /// Uploads begun with a single header copy in the active slot, as no place for another was left.
    pub weak_headers: u32,
    /// Slots scanned without a valid header that are not erased: an upload or an erase was cut off.
    pub damaged_headers: u32,
    /// Slots scanned with a valid header and a damaged document.
    pub damaged_documents: u32,
    /// Slots scanned that other firmware wrote.
    pub foreign_slots: u32,
}

/// Counts one event.
pub(crate) fn count(counter: &mut u32) {
    *counter = counter.saturating_add(1);
}

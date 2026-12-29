//! Which stack a crash is on, for firmware with two of them (ROB-22). It needs no Cortex-M, so the host tests run it.

use core::ops::Range;

/// The two stacks of a firmware whose thread mode uses the process stack (PSP), as address ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stacks {
    /// The main stack (MSP), which every exception handler uses.
    pub interrupts: Range<usize>,
    /// The process stack (PSP) of thread mode.
    pub thread: Range<usize>,
}

impl Stacks {
    /// The first address above the stack that holds `address`; `None` when neither does.
    fn top_above(&self, address: usize) -> Option<usize> {
        [&self.interrupts, &self.thread]
            .into_iter()
            .find(|stack| stack.contains(&address))
            .map(|stack| stack.end)
    }

    /// Why the `len` bytes of an exception frame at `frame` are not there, in words for the crash record; `None` when
    /// the whole frame is in one of the two.
    ///
    /// Bit 2 of `exc_return` says which stack the core used.
    pub(crate) fn no_frame(
        &self,
        frame: usize,
        len: usize,
        exc_return: u32,
    ) -> Option<&'static str> {
        let is_whole = self.top_above(frame).is_some_and(|top| len <= top - frame);
        let (used, overflow) = if exc_return & (1 << 2) != 0 {
            (&self.thread, "the stack of thread mode overflowed")
        } else {
            (&self.interrupts, "the stack of the interrupts overflowed")
        };
        match (is_whole, frame < used.end) {
            (true, _) => None,
            (false, true) => Some(overflow),
            (false, false) => Some("the stack pointer is in no stack"),
        }
    }
}

/// Where a search of the stack from `address` up ends.
///
/// With one stack that is `only_top`, wherever `address` is. With two it is the top of the stack that holds `address`.
/// `None`: `address` is in neither, so nothing may be read.
pub(crate) fn search_end(
    stacks: Option<&Stacks>,
    only_top: usize,
    address: usize,
) -> Option<usize> {
    match stacks {
        Some(stacks) => stacks.top_above(address),
        None => Some(only_top),
    }
}

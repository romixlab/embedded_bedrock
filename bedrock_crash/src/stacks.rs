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

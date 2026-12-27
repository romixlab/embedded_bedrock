//! The call chain of a panic: return addresses found on the stack (ROB-13). The search needs no Cortex-M, so the host
//! tests run it as the panic handler does.

use crate::{Cause, Record};
use core::fmt::{Display, Write};
use core::mem::size_of;

/// The stack as the panic handler sees it.
pub(crate) struct Stack<W, R> {
    /// First address above the stack.
    pub top: usize,
    /// Reads the word at an address below `top`.
    pub word_at: W,
    /// Whether a word is a return address ([crate::is_return_address]).
    pub is_return_address: R,
}

impl<W: Fn(usize) -> u32, R: Fn(u32) -> bool> Stack<W, R> {
    /// The return addresses from `start` up.
    fn return_addresses(&self, start: usize) -> impl Iterator<Item = u32> {
        (start..self.top)
            .step_by(4)
            .map(&self.word_at)
            .filter(|word| (self.is_return_address)(*word))
    }
}

/// Stores a panic in `r`, a copy of the RAM record **on the stack that is searched**.
///
/// The copy still holds the 32 stack words of the crash before, return addresses too, and they are below every caller.
/// So the search starts above the copy: from the stack pointer it would find the old call chain first (ROB-21).
pub(crate) fn capture_panic<W: Fn(usize) -> u32, R: Fn(u32) -> bool>(
    r: &mut Record,
    uptime_ms: Option<u64>,
    build_id: &[u8],
    stack: &Stack<W, R>,
    message: impl Display,
) {
    let above_the_copy = (&raw const *r).addr() + size_of::<Record>();
    r.capture(Cause::Panic, uptime_ms, build_id, |w| {
        for word in stack.return_addresses(above_the_copy) {
            if !w.push_stack(word) {
                break;
            }
        }
        // never fails: the writer cuts the message
        let _ = write!(w, "{message}");
    });
}

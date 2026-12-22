//! A queue of whole buffers between two tasks: the producer fills the next free buffer in place, the consumer reads
//! the oldest full one in place. No copy, and no compare-and-swap: the indices sit behind a critical section of a
//! few instructions (thumbv6m), the buffers are touched outside it.

use core::cell::{Cell, UnsafeCell};

use critical_section::Mutex;

/// Word aligned, so copies to and from the USB SRAM run in words.
#[repr(align(4))]
struct Buffer<const LEN: usize>(UnsafeCell<[u8; LEN]>);

#[derive(Copy, Clone)]
struct Ring {
    /// The oldest full buffer.
    tail: usize,
    full: usize,
}

pub(super) struct Queue<const LEN: usize, const N: usize> {
    ring: Mutex<Cell<Ring>>,
    /// Bytes used in each buffer.
    lens: Mutex<[Cell<usize>; N]>,
    buffers: [Buffer<LEN>; N],
}

// SAFETY: a buffer is reached only through the one Producer (while free) and the one Consumer (while full), see
// `ends`; everything else is behind a critical section.
unsafe impl<const LEN: usize, const N: usize> Sync for Queue<LEN, N> {}

impl<const LEN: usize, const N: usize> Queue<LEN, N> {
    pub(super) const fn new() -> Self {
        assert!(N > 0, "a queue has one buffer at least");
        Queue {
            ring: Mutex::new(Cell::new(Ring { tail: 0, full: 0 })),
            lens: Mutex::new([const { Cell::new(0) }; N]),
            buffers: [const { Buffer(UnsafeCell::new([0; LEN])) }; N],
        }
    }

    /// The two ends.
    ///
    /// # Safety
    ///
    /// Call once per queue: the ends rely on being the only ones.
    pub(super) unsafe fn ends(&'static self) -> (Producer<LEN, N>, Consumer<LEN, N>) {
        (Producer { queue: self }, Consumer { queue: self })
    }

    fn ring(&self) -> Ring {
        critical_section::with(|cs| self.ring.borrow(cs).get())
    }
}

pub(super) struct Producer<const LEN: usize, const N: usize> {
    queue: &'static Queue<LEN, N>,
}

impl<const LEN: usize, const N: usize> Producer<LEN, N> {
    pub(super) fn has_free(&self) -> bool {
        self.queue.ring().full < N
    }

    /// The next free buffer, the same one until [Producer::commit].
    pub(super) fn buffer(&mut self) -> Option<&mut [u8; LEN]> {
        let ring = self.queue.ring();
        if ring.full >= N {
            return None;
        }
        // SAFETY: the buffer after the full ones is free. The consumer only reaches full ones, and this is the one
        // producer, borrowed mutably for as long as the reference lives.
        Some(unsafe { &mut *self.queue.buffers[(ring.tail + ring.full) % N].0.get() })
    }

    /// Hands the buffer over with `len` bytes in it.
    pub(super) fn commit(&mut self, len: usize) {
        critical_section::with(|cs| {
            let ring = self.queue.ring.borrow(cs);
            let mut r = ring.get();
            if r.full < N {
                self.queue.lens.borrow(cs)[(r.tail + r.full) % N].set(len.min(LEN));
                r.full += 1;
                ring.set(r);
            }
        })
    }
}

pub(super) struct Consumer<const LEN: usize, const N: usize> {
    queue: &'static Queue<LEN, N>,
}

impl<const LEN: usize, const N: usize> Consumer<LEN, N> {
    /// The oldest full buffer, the same one until [Consumer::release].
    pub(super) fn buffer(&mut self) -> Option<&mut [u8]> {
        let (tail, len) = critical_section::with(|cs| {
            let ring = self.queue.ring.borrow(cs).get();
            (ring.full > 0).then(|| (ring.tail, self.queue.lens.borrow(cs)[ring.tail].get()))
        })?;
        // SAFETY: the buffer is full, so the producer doesn't reach it, and this is the one consumer, borrowed
        // mutably for as long as the reference lives.
        let buffer = unsafe { &mut *self.queue.buffers[tail].0.get() };
        buffer.get_mut(..len)
    }

    /// Frees the oldest full buffer.
    pub(super) fn release(&mut self) {
        critical_section::with(|cs| {
            let ring = self.queue.ring.borrow(cs);
            let r = ring.get();
            if r.full > 0 {
                ring.set(Ring {
                    tail: (r.tail + 1) % N,
                    full: r.full - 1,
                });
            }
        })
    }
}

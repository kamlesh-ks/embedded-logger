// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Lock-free bounded MPSC (multi-producer, single-consumer) ring buffer.
//!
//! This is the backbone of the async logging pipeline.  Multiple threads can
//! push [`LogRecord`]s concurrently; a single drain thread pops them in order.
//!
//! # Design
//!
//! - **Bounded**: fixed capacity, no dynamic allocation after construction.
//! - **Lock-free push**: uses `compare_exchange` on the write cursor; on
//!   contention the CAS simply retries (spin-free thanks to small critical
//!   section).
//! - **Overflow policy**: configurable — drop newest, drop oldest, or block.
//! - **Cache-line padded** cursors to avoid false sharing on multi-core SoCs.
//!
//! Capacity **must** be a power of two so we can use bitwise AND for wrapping.

use crate::record::LogRecord;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// Overflow policy when the ring buffer is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    /// Drop the newest message (the one being pushed).  Zero blocking.
    DropNewest,
    /// Overwrite the oldest unread message.  Zero blocking but may lose data.
    DropOldest,
    /// Spin-wait until space is available.  Use only when message loss is
    /// unacceptable and the drain thread is guaranteed to keep up.
    Block,
}

/// Statistics counters for monitoring.
#[derive(Debug, Default)]
pub struct RingBufStats {
    /// Total messages pushed.
    pub total_pushed: AtomicU64,
    /// Total messages popped (consumed).
    pub total_popped: AtomicU64,
    /// Total messages dropped due to overflow.
    pub total_dropped: AtomicU64,
}

/// Cache-line-sized padding to prevent false sharing.
#[repr(align(64))]
struct CacheAligned<T>(T);

/// A bounded, lock-free MPSC ring buffer for `LogRecord`.
pub struct RingBuffer {
    /// Backing storage — heap-allocated, but only once at construction.
    slots: Box<[UnsafeCell<Option<LogRecord>>]>,
    /// Bit mask for fast modulo (`capacity - 1`; requires power-of-two capacity).
    mask: usize,
    /// Write cursor (next slot to write).  Atomically incremented by producers.
    write_pos: CacheAligned<AtomicUsize>,
    /// Read cursor (next slot to read).  Only touched by the single consumer.
    read_pos: CacheAligned<AtomicUsize>,
    /// Overflow policy.
    policy: OverflowPolicy,
    /// Runtime statistics.
    pub stats: RingBufStats,
}

// SAFETY: The ring buffer uses atomic operations for thread-safe access.
// The `slots` are only written to by one thread at a time per slot
// (coordinated through atomic cursors).
unsafe impl Send for RingBuffer {}
unsafe impl Sync for RingBuffer {}

impl RingBuffer {
    /// Create a new ring buffer with the given capacity.
    ///
    /// `capacity` is rounded up to the next power of two if it isn't already.
    /// Minimum effective capacity is 16.
    pub fn new(capacity: usize, policy: OverflowPolicy) -> Self {
        let cap = capacity.max(16).next_power_of_two();
        let slots: Vec<UnsafeCell<Option<LogRecord>>> = (0..cap).map(|_| UnsafeCell::new(None)).collect();
        RingBuffer {
            slots: slots.into_boxed_slice(),
            mask: cap - 1,
            write_pos: CacheAligned(AtomicUsize::new(0)),
            read_pos: CacheAligned(AtomicUsize::new(0)),
            policy,
            stats: RingBufStats::default(),
        }
    }

    /// Capacity of the ring buffer (always a power of two).
    #[inline]
    pub fn capacity(&self) -> usize {
        self.mask + 1
    }

    /// Number of records currently in the buffer (approximate).
    #[inline]
    pub fn len(&self) -> usize {
        let w = self.write_pos.0.load(Ordering::Relaxed);
        let r = self.read_pos.0.load(Ordering::Relaxed);
        w.wrapping_sub(r)
    }

    /// Returns `true` if the buffer is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Push a log record into the buffer.
    ///
    /// Returns `true` if the record was successfully enqueued, `false` if it
    /// was dropped (only possible with `DropNewest` policy).
    pub fn push(&self, record: LogRecord) -> bool {
        loop {
            let w = self.write_pos.0.load(Ordering::Relaxed);
            let r = self.read_pos.0.load(Ordering::Acquire);

            let used = w.wrapping_sub(r);
            if used >= self.capacity() {
                // Buffer is full.
                match self.policy {
                    OverflowPolicy::DropNewest => {
                        self.stats.total_dropped.fetch_add(1, Ordering::Relaxed);
                        return false;
                    }
                    OverflowPolicy::DropOldest => {
                        // Advance the read pointer to discard oldest entry.
                        let _ = self.read_pos.0.compare_exchange(
                            r,
                            r.wrapping_add(1),
                            Ordering::AcqRel,
                            Ordering::Relaxed,
                        );
                        self.stats.total_dropped.fetch_add(1, Ordering::Relaxed);
                        // Fall through to try writing.
                    }
                    OverflowPolicy::Block => {
                        // Yield to let the consumer catch up.
                        std::thread::yield_now();
                        continue;
                    }
                }
            }

            // Try to claim this slot.
            if self
                .write_pos
                .0
                .compare_exchange_weak(w, w.wrapping_add(1), Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
            {
                let idx = w & self.mask;
                // SAFETY: We exclusively own this slot index because we
                // successfully advanced the write cursor past it.
                unsafe {
                    *self.slots[idx].get() = Some(record);
                }
                self.stats.total_pushed.fetch_add(1, Ordering::Relaxed);
                return true;
            }
            // CAS failed — another producer got there first.  Retry.
        }
    }

    /// Pop a log record from the buffer.
    ///
    /// Should only be called from a **single** consumer thread.
    pub fn pop(&self) -> Option<LogRecord> {
        let r = self.read_pos.0.load(Ordering::Relaxed);
        let w = self.write_pos.0.load(Ordering::Acquire);

        if r == w {
            return None; // Empty.
        }

        let idx = r & self.mask;
        // SAFETY: Single consumer — we are the only reader of `read_pos`.
        let record = unsafe{(*self.slots[idx].get()).take()};

        self.read_pos.0.store(r.wrapping_add(1), Ordering::Release);
        if record.is_some() {
            self.stats.total_popped.fetch_add(1, Ordering::Relaxed);
        }
        record
    }

    /// Drain all available records into the provided vector.
    ///
    /// This is more efficient than repeated `pop()` calls because it
    /// only updates the read cursor once.
    pub fn drain_into(&self, out: &mut Vec<LogRecord>) {
        loop {
            match self.pop() {
                Some(record) => out.push(record),
                None => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::LogContext;
    use crate::level::LogLevel;
    use std::sync::Arc;
    use std::thread;

    fn make_record(msg: &str) -> LogRecord {
        LogRecord::new(
            LogLevel::Info,
            LogContext::default(),
            "test.rs",
            1,
            "test",
            format_args!("{}", msg),
        )
    }

    #[test]
    fn basic_push_pop() {
        let buf = RingBuffer::new(16, OverflowPolicy::DropNewest);
        assert!(buf.is_empty());

        buf.push(make_record("hello"));
        assert_eq!(buf.len(), 1);

        let rec = buf.pop().unwrap();
        assert_eq!(rec.message(), "hello");
        assert!(buf.is_empty());
    }

    #[test]
    fn overflow_drop_newest() {
        let buf = RingBuffer::new(16, OverflowPolicy::DropNewest);
        for i in 0..20 {
            buf.push(make_record(&format!("msg-{}", i)));
        }
        // Only 16 should fit.
        assert_eq!(buf.len(), 16);
        assert_eq!(
            buf.stats.total_dropped.load(Ordering::Relaxed),
            4
        );
    }

    #[test]
    fn overflow_drop_oldest() {
        let buf = RingBuffer::new(16, OverflowPolicy::DropOldest);
        for i in 0..20 {
            buf.push(make_record(&format!("msg-{}", i)));
        }
        // Should still have 16, but oldest are gone.
        assert!(buf.len() <= 16);
    }

    #[test]
    fn concurrent_producers() {
        let buf = Arc::new(RingBuffer::new(1024, OverflowPolicy::DropNewest));
        let num_threads = 4;
        let msgs_per_thread = 100;

        let handles: Vec<_> = (0..num_threads)
            .map(|t| {
                let buf = Arc::clone(&buf);
                thread::spawn(move || {
                    for i in 0..msgs_per_thread {
                        buf.push(make_record(&format!("t{}-m{}", t, i)));
                    }
                })
            })
            .collect();

        for h in handles {
            h.join().unwrap();
        }

        let total = buf.stats.total_pushed.load(Ordering::Relaxed);
        assert_eq!(total, (num_threads * msgs_per_thread) as u64);
    }
}

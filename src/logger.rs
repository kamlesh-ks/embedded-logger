// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Core logger — async pipeline with background drain thread.
//!
//! # Architecture
//!
//! ```text
//!  Thread 1 ──┐
//!  Thread 2 ──┤── push(LogRecord) ──► [Ring Buffer] ──► drain thread ──► Sink 1
//!  Thread 3 ──┘                                                     ├──► Sink 2
//!                                                                   └──► Sink N
//! ```
//!
//! - **Producers** (application threads) call `log()` which captures a
//!   `LogRecord` and pushes it into the lock-free ring buffer.  This is
//!   extremely fast — typically < 200 ns.
//! - **Consumer** (drain thread) pops records in batches and writes them
//!   to all configured sinks.
//! - **Graceful shutdown**: calling `shutdown()` signals the drain thread
//!   to flush remaining records and exit.

use crate::context::LogContext;
use crate::filter::LogFilter;
use crate::level::LogLevel;
use crate::record::LogRecord;
use crate::ringbuf::{OverflowPolicy, RingBuffer};
use crate::sink::Sink;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Default ring buffer capacity (8192 slots ≈ 32 MiB with 4 KiB records).
const DEFAULT_RING_CAPACITY: usize = 8192;

/// Default drain interval when the ring buffer is empty.
const DEFAULT_DRAIN_INTERVAL: Duration = Duration::from_millis(5);

/// The main logger instance.
///
/// Typically created once via [`LoggerBuilder`] and installed as the global
/// logger with [`init_global`].
pub struct Logger {
    inner: Arc<LoggerInner>,
    drain_handle: Option<thread::JoinHandle<()>>,
}

struct LoggerInner {
    ring: RingBuffer,
    filter: LogFilter,
    sinks: Vec<Box<dyn Sink>>,
    running: AtomicBool,
    drain_interval: Duration,
}

// SAFETY: All fields are either `Sync` or protected by atomics / the ring buffer.
unsafe impl Send for LoggerInner {}
unsafe impl Sync for LoggerInner {}

impl Logger {
    /// Log a record (called by the macros).
    ///
    /// This is the hot path — it must be as fast as possible.
    #[inline]
    pub fn log(
        &self,
        level: LogLevel,
        context: &LogContext,
        file: &'static str,
        line: u32,
        module: &'static str,
        args: std::fmt::Arguments<'_>,
    ) {
        // Fast path: check filter before allocating the record.
        if !self.inner.filter.is_enabled(level, module) {
            return;
        }

        let record = LogRecord::new(level, *context, file, line, module, args);

        #[cfg(feature = "async-logging")]
        {
            self.inner.ring.push(record);
        }

        #[cfg(not(feature = "async-logging"))]
        {
            // Synchronous mode — write directly to sinks.
            for sink in &self.inner.sinks {
                let _ = sink.write_record(&record);
            }
        }
    }

    /// Check if a message at the given level/module would be logged.
    #[inline]
    pub fn is_enabled(&self, level: LogLevel, module: &str) -> bool {
        self.inner.filter.is_enabled(level, module)
    }

    /// Access the filter for runtime level changes.
    pub fn filter(&self) -> &LogFilter {
        &self.inner.filter
    }

    /// Flush all sinks (blocks until complete).
    pub fn flush(&self) {
        // First drain any pending records.
        self.drain_once();
        // Then flush each sink.
        for sink in &self.inner.sinks {
            let _ = sink.flush();
        }
    }

    /// Drain pending records (non-blocking, single pass).
    fn drain_once(&self) {
        let mut batch = Vec::with_capacity(256);
        self.inner.ring.drain_into(&mut batch);
        for record in &batch {
            for sink in &self.inner.sinks {
                let _ = sink.write_record(record);
            }
        }
    }

    /// Gracefully shut down the logger.
    ///
    /// Signals the drain thread to exit, waits for it to finish, and
    /// flushes all sinks.
    pub fn shutdown(mut self) {
        self.inner.running.store(false, Ordering::Release);
        if let Some(handle) = self.drain_handle.take() {
            let _ = handle.join();
        }
        // Final flush.
        self.flush();
    }

    /// Get ring buffer statistics for monitoring.
    #[cfg(feature = "async-logging")]
    pub fn stats(&self) -> &crate::ringbuf::RingBufStats {
        &self.inner.ring.stats
    }
}

impl Drop for Logger {
    fn drop(&mut self) {
        self.inner.running.store(false, Ordering::Release);
        // We can't join here if the handle has already been taken,
        // but we try a final drain.
        let mut batch = Vec::new();
        self.inner.ring.drain_into(&mut batch);
        for record in &batch {
            for sink in &self.inner.sinks {
                let _ = sink.write_record(record);
            }
        }
        for sink in &self.inner.sinks {
            let _ = sink.flush();
        }
    }
}

// ── Builder ──────────────────────────────────────────────────────────────────

/// Builder for constructing a [`Logger`] with custom configuration.
pub struct LoggerBuilder {
    sinks: Vec<Box<dyn Sink>>,
    filter: LogFilter,
    ring_capacity: usize,
    overflow_policy: OverflowPolicy,
    drain_interval: Duration,
}

impl LoggerBuilder {
    /// Create a new builder with sensible defaults.
    pub fn new() -> Self {
        LoggerBuilder {
            sinks: Vec::new(),
            filter: LogFilter::new(LogLevel::Info),
            ring_capacity: DEFAULT_RING_CAPACITY,
            overflow_policy: OverflowPolicy::DropNewest,
            drain_interval: DEFAULT_DRAIN_INTERVAL,
        }
    }

    /// Add an output sink.
    pub fn sink(mut self, sink: Box<dyn Sink>) -> Self {
        self.sinks.push(sink);
        self
    }

    /// Set the global log level filter.
    pub fn level(mut self, level: LogLevel) -> Self {
        self.filter = LogFilter::new(level);
        self
    }

    /// Set a filter parsed from a spec string (e.g. `"info,myapp::nav=debug"`).
    pub fn filter_spec(mut self, spec: &str) -> Self {
        self.filter = LogFilter::parse(spec);
        self
    }

    /// Use a pre-built filter.
    pub fn filter(mut self, filter: LogFilter) -> Self {
        self.filter = filter;
        self
    }

    /// Set the ring buffer capacity (rounded to next power of two).
    pub fn ring_capacity(mut self, capacity: usize) -> Self {
        self.ring_capacity = capacity;
        self
    }

    /// Set the overflow policy.
    pub fn overflow_policy(mut self, policy: OverflowPolicy) -> Self {
        self.overflow_policy = policy;
        self
    }

    /// Set the drain thread polling interval.
    pub fn drain_interval(mut self, interval: Duration) -> Self {
        self.drain_interval = interval;
        self
    }

    /// Build and start the logger.
    ///
    /// Spawns the background drain thread (if `async-logging` feature is enabled).
    pub fn build(self) -> Logger {
        let inner = Arc::new(LoggerInner {
            ring: RingBuffer::new(self.ring_capacity, self.overflow_policy),
            filter: self.filter,
            sinks: self.sinks,
            running: AtomicBool::new(true),
            drain_interval: self.drain_interval,
        });

        let drain_handle;

        #[cfg(feature = "async-logging")]
        {
            let inner_clone = Arc::clone(&inner);
            drain_handle = Some(
                thread::Builder::new()
                    .name("elog-drain".to_string())
                    .spawn(move || {
                        drain_loop(inner_clone);
                    })
                    .expect("Failed to spawn logger drain thread"),
            );
        }

        #[cfg(not(feature = "async-logging"))]
        {
            drain_handle = None;
        }

        Logger {
            inner,
            drain_handle,
        }
    }
}

impl Default for LoggerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// ── Drain loop ───────────────────────────────────────────────────────────────

#[cfg(feature = "async-logging")]
fn drain_loop(inner: Arc<LoggerInner>) {
    let mut batch = Vec::with_capacity(256);

    while inner.running.load(Ordering::Acquire) {
        inner.ring.drain_into(&mut batch);

        if batch.is_empty() {
            // No records — sleep briefly to avoid busy-waiting.
            thread::sleep(inner.drain_interval);
            continue;
        }

        for record in batch.drain(..) {
            for sink in &inner.sinks {
                if let Err(e) = sink.write_record(&record) {
                    // Best-effort: print to stderr so we don't lose the error silently.
                    eprintln!("[embedded-logger] sink '{}' error: {}", sink.name(), e);
                }
            }
        }
    }

    // Final drain after shutdown signal.
    inner.ring.drain_into(&mut batch);
    for record in batch.drain(..) {
        for sink in &inner.sinks {
            let _ = sink.write_record(&record);
        }
    }
    for sink in &inner.sinks {
        let _ = sink.flush();
    }
}

// ── Global logger ────────────────────────────────────────────────────────────

use std::sync::OnceLock;

static GLOBAL_LOGGER: OnceLock<Logger> = OnceLock::new();

/// Install a logger as the global instance.
///
/// Can only be called once.  Subsequent calls return an error.
pub fn init_global(logger: Logger) -> Result<(), Logger> {
    GLOBAL_LOGGER.set(logger).map_err(|l| l)
}

/// Get a reference to the global logger.
///
/// Panics if `init_global` was not called.  In production code, prefer
/// the logging macros which handle this safely.
pub fn global() -> &'static Logger {
    GLOBAL_LOGGER
        .get()
        .expect("embedded-logger: global logger not initialized — call init_global() first")
}

/// Try to get a reference to the global logger (returns `None` if not initialized).
pub fn try_global() -> Option<&'static Logger> {
    GLOBAL_LOGGER.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sink::NullSink;

    #[test]
    fn builder_basic() {
        let logger = LoggerBuilder::new()
            .sink(Box::new(NullSink))
            .level(LogLevel::Debug)
            .ring_capacity(64)
            .build();

        let ctx = LogContext::default();
        logger.log(
            LogLevel::Info,
            &ctx,
            file!(),
            line!(),
            module_path!(),
            format_args!("test message"),
        );

        // Give drain thread time to process.
        std::thread::sleep(Duration::from_millis(50));
        logger.shutdown();
    }

    #[test]
    fn filter_prevents_logging() {
        let logger = LoggerBuilder::new()
            .sink(Box::new(NullSink))
            .level(LogLevel::Warn)
            .build();

        assert!(!logger.is_enabled(LogLevel::Debug, "test"));
        assert!(logger.is_enabled(LogLevel::Error, "test"));

        logger.shutdown();
    }
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Log record — the unit of data flowing through the logging pipeline.

use crate::context::LogContext;
use crate::level::LogLevel;
use crate::timestamp::Timestamp;
use std::fmt;

/// Maximum message payload size in bytes.
///
/// Messages exceeding this limit are truncated.  The value is chosen to
/// fit comfortably within a single ring-buffer slot without dynamic allocation.
pub const MAX_MESSAGE_LEN: usize = 4096;

/// A single log record ready for formatting / writing.
///
/// Designed to be stack-allocated and copied into the ring buffer.
/// No heap allocations.
#[derive(Clone)]
pub struct LogRecord {
    /// Severity level.
    pub level: LogLevel,
    /// Timestamp captured at the call site.
    pub timestamp: Timestamp,
    /// DLT-style context identifiers.
    pub context: LogContext,
    /// Thread ID that produced this record.
    pub thread_id: u64,
    /// Source file name (compile-time).
    pub file: &'static str,
    /// Source line number (compile-time).
    pub line: u32,
    /// Module path (compile-time).
    pub module: &'static str,
    /// Message payload (stack-allocated buffer).
    message_buf: [u8; MAX_MESSAGE_LEN],
    /// Actual length of the message in `message_buf`.
    message_len: usize,
}

impl LogRecord {
    /// Create a new log record with the given parameters.
    ///
    /// The message is written via `fmt::Arguments` (from `format_args!`) to
    /// avoid heap allocation.
    pub fn new(
        level: LogLevel,
        context: LogContext,
        file: &'static str,
        line: u32,
        module: &'static str,
        args: fmt::Arguments<'_>,
    ) -> Self {
        let timestamp = Timestamp::now();
        let thread_id = current_thread_id();

        let mut rec = LogRecord {
            level,
            timestamp,
            context,
            thread_id,
            file,
            line,
            module,
            message_buf: [0u8; MAX_MESSAGE_LEN],
            message_len: 0,
        };

        // Write formatted message directly into the stack buffer.
        let mut cursor = BufWriter::new(&mut rec.message_buf);
        let _ = fmt::write(&mut cursor, args);
        rec.message_len = cursor.pos;

        rec
    }

    /// The formatted message as a string slice.
    #[inline]
    pub fn message(&self) -> &str {
        // SAFETY: `fmt::write` produces valid UTF-8.
        unsafe { core::str::from_utf8_unchecked(&self.message_buf[..self.message_len]) }
    }

    /// Raw message bytes (useful for binary sinks).
    #[inline]
    pub fn message_bytes(&self) -> &[u8] {
        &self.message_buf[..self.message_len]
    }

    /// Length of the message in bytes.
    #[inline]
    pub fn message_len(&self) -> usize {
        self.message_len
    }
}

impl fmt::Debug for LogRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogRecord")
            .field("level", &self.level)
            .field("context", &self.context)
            .field("thread_id", &self.thread_id)
            .field("file", &self.file)
            .field("line", &self.line)
            .field("message", &self.message())
            .finish()
    }
}

// ── Stack-buffer writer ──────────────────────────────────────────────────────

/// Writes into a fixed byte slice without allocation.
struct BufWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> BufWriter<'a> {
    #[inline]
    fn new(buf: &'a mut [u8]) -> Self {
        BufWriter { buf, pos: 0 }
    }
}

impl<'a> fmt::Write for BufWriter<'a> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let remaining = self.buf.len() - self.pos;
        let to_copy = bytes.len().min(remaining);
        self.buf[self.pos..self.pos + to_copy].copy_from_slice(&bytes[..to_copy]);
        self.pos += to_copy;
        Ok(())
    }
}

// ── Thread ID helper ─────────────────────────────────────────────────────────

/// Returns the current OS thread ID as a `u64`.
///
/// Uses POSIX `pthread_self()` which is available on both Linux and QNX.
#[inline]
fn current_thread_id() -> u64 {
    unsafe { libc::pthread_self() as u64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::LogContext;

    #[test]
    fn record_creation() {
        let ctx = LogContext::new("ECU1", "APP1", "MOD1");
        let rec = LogRecord::new(
            LogLevel::Info,
            ctx,
            file!(),
            line!(),
            module_path!(),
            format_args!("Hello, {}!", "world"),
        );
        assert_eq!(rec.level, LogLevel::Info);
        assert_eq!(rec.message(), "Hello, world!");
        assert!(rec.thread_id > 0);
    }

    #[test]
    fn message_truncation() {
        let ctx = LogContext::default();
        let long_msg = "A".repeat(MAX_MESSAGE_LEN + 100);
        let rec = LogRecord::new(
            LogLevel::Debug,
            ctx,
            file!(),
            line!(),
            module_path!(),
            format_args!("{}", long_msg),
        );
        assert_eq!(rec.message_len(), MAX_MESSAGE_LEN);
    }
}

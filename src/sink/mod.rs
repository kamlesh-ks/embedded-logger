// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Output sinks — pluggable backends for writing formatted log records.
//!
//! A [`Sink`] receives formatted bytes and writes them to a destination
//! (console, file, syslog, network, etc.).

#[cfg(feature = "console-sink")]
pub mod console;
#[cfg(feature = "file-sink")]
pub mod file;
#[cfg(feature = "syslog-sink")]
pub mod syslog;

use crate::formatter::Formatter;
use crate::record::LogRecord;
use std::io;

/// Trait for log output destinations.
///
/// Sinks are composed with a [`Formatter`] at construction time.
/// The logger calls [`Sink::write_record`] for each record; the sink
/// formats it and writes the result to its backing store.
pub trait Sink: Send + Sync {
    /// Write a single log record.
    fn write_record(&self, record: &LogRecord) -> io::Result<()>;

    /// Flush any buffered data to the underlying store.
    fn flush(&self) -> io::Result<()>;

    /// Human-readable name for diagnostics.
    fn name(&self) -> &str;
}

/// A null sink that discards all records (useful for benchmarks / testing).
pub struct NullSink;

impl Sink for NullSink {
    #[inline]
    fn write_record(&self, _record: &LogRecord) -> io::Result<()> {
        Ok(())
    }

    #[inline]
    fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    fn name(&self) -> &str {
        "null"
    }
}

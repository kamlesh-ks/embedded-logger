// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Log record formatters.
//!
//! A [`Formatter`] converts a [`LogRecord`] into bytes that a sink can write.

use crate::level::LogLevel;
use crate::record::LogRecord;
use std::io::{self, Write};

/// Trait for formatting a log record into an output buffer.
pub trait Formatter: Send + Sync {
    /// Write the formatted representation of `record` into `buf`.
    fn format(&self, record: &LogRecord, buf: &mut Vec<u8>) -> io::Result<()>;
}

// ── Text Formatter ───────────────────────────────────────────────────────────

/// Human-readable text formatter.
///
/// Output pattern:
/// ```text
/// YYYY-MM-DD HH:MM:SS.uuuuuu [LEVEL] [ECU|APP|CTX] (tid:XXXX) module::path — message
/// ```
#[derive(Debug, Clone)]
pub struct TextFormatter {
    /// Include ANSI color codes.
    pub color: bool,
    /// Include source file and line number.
    pub show_source: bool,
    /// Include thread ID.
    pub show_thread: bool,
    /// Include DLT context identifiers.
    pub show_context: bool,
    /// Include monotonic timestamp alongside wall clock.
    pub show_mono_time: bool,
}

impl Default for TextFormatter {
    fn default() -> Self {
        TextFormatter {
            color: !cfg!(feature = "no-color"),
            show_source: true,
            show_thread: true,
            show_context: true,
            show_mono_time: false,
        }
    }
}

impl TextFormatter {
    /// Create a minimal formatter (no color, no extras).
    pub fn minimal() -> Self {
        TextFormatter {
            color: false,
            show_source: false,
            show_thread: false,
            show_context: false,
            show_mono_time: false,
        }
    }
}

impl Formatter for TextFormatter {
    fn format(&self, record: &LogRecord, buf: &mut Vec<u8>) -> io::Result<()> {
        // Timestamp
        write!(buf, "{}", record.timestamp.format_wall())?;

        if self.show_mono_time {
            write!(buf, " (mono:{:.6}s)", 
                record.timestamp.mono_nanos_total() as f64 / 1_000_000_000.0)?;
        }

        // Level
        if self.color {
            write!(
                buf,
                " {}[{}]{}",
                record.level.ansi_color(),
                record.level.as_str(),
                LogLevel::ansi_reset()
            )?;
        } else {
            write!(buf, " [{}]", record.level.as_str())?;
        }

        // Context IDs
        if self.show_context {
            let ecu = record.context.ecu_id.as_str();
            let app = record.context.app_id.as_str();
            let ctx = record.context.ctx_id.as_str();
            if !app.is_empty() || !ctx.is_empty() {
                if !ecu.is_empty() {
                    write!(buf, " [{}|{}|{}]", ecu, app, ctx)?;
                } else {
                    write!(buf, " [{}|{}]", app, ctx)?;
                }
            }
        }

        // Thread ID
        if self.show_thread {
            write!(buf, " (tid:{:x})", record.thread_id)?;
        }

        // Module path
        if !record.module.is_empty() {
            write!(buf, " {}", record.module)?;
        }

        // Source location
        if self.show_source {
            // Extract just the filename from the full path
            let filename = record.file.rsplit('/').next()
                .or_else(|| record.file.rsplit('\\').next())
                .unwrap_or(record.file);
            write!(buf, " ({}:{})", filename, record.line)?;
        }

        // Separator and message
        write!(buf, " — {}\n", record.message())?;

        Ok(())
    }
}

// ── JSON Formatter ───────────────────────────────────────────────────────────

/// JSON formatter for structured log aggregation.
///
/// Each record is a single JSON object terminated by a newline (NDJSON).
#[cfg(feature = "json-format")]
#[derive(Debug, Clone, Default)]
pub struct JsonFormatter;

#[cfg(feature = "json-format")]
impl Formatter for JsonFormatter {
    fn format(&self, record: &LogRecord, buf: &mut Vec<u8>) -> io::Result<()> {
        use std::io::Write;
        // Manual JSON construction to avoid serde overhead in hot path.
        write!(
            buf,
            r#"{{"ts":"{}","mono_ns":{},"level":"{}","ecu":"{}","app":"{}","ctx":"{}","tid":{},"module":"{}","file":"{}","line":{},"msg":"{}"}}"#,
            record.timestamp.format_wall(),
            record.timestamp.mono_nanos_total(),
            record.level.as_str().trim(),
            record.context.ecu_id,
            record.context.app_id,
            record.context.ctx_id,
            record.thread_id,
            record.module,
            record.file,
            record.line,
            // Escape quotes in message for valid JSON
            record.message().replace('\\', "\\\\").replace('"', "\\\""),
        )?;
        buf.push(b'\n');
        Ok(())
    }
}

// ── DLT Binary Formatter ────────────────────────────────────────────────────

/// AUTOSAR DLT-compatible binary formatter (simplified).
///
/// Produces a compact binary representation suitable for offline analysis
/// with standard DLT viewer tools.  This is a simplified subset of the
/// full DLT standard — sufficient for most embedded logging use cases.
///
/// Wire format per message:
/// ```text
/// ┌──────────┬──────┬──────┬──────┬───────────┬───────────┬───────────┬──────────────┐
/// │ magic(4) │ len  │ lvl  │ sid  │ ecu_id(4) │ app_id(4) │ ctx_id(4) │ payload(var) │
/// │ "DLT\x01"│ u32  │ u8   │ u32  │           │           │           │              │
/// └──────────┴──────┴──────┴──────┴───────────┴───────────┴───────────┴──────────────┘
/// ```
#[cfg(feature = "dlt-format")]
#[derive(Debug, Clone, Default)]
pub struct DltBinaryFormatter;

#[cfg(feature = "dlt-format")]
impl Formatter for DltBinaryFormatter {
    fn format(&self, record: &LogRecord, buf: &mut Vec<u8>) -> io::Result<()> {
        let msg = record.message_bytes();
        let total_len: u32 = (4 + 4 + 1 + 4 + 4 + 4 + 4 + 8 + 4 + msg.len()) as u32;

        // Magic + version
        buf.extend_from_slice(b"DLT\x01");
        // Total length (big-endian)
        buf.extend_from_slice(&total_len.to_be_bytes());
        // Log level
        buf.push(record.level.as_u8());
        // Session ID
        buf.extend_from_slice(&record.context.session_id.to_be_bytes());
        // ECU ID
        buf.extend_from_slice(record.context.ecu_id.as_bytes());
        // App ID
        buf.extend_from_slice(record.context.app_id.as_bytes());
        // Ctx ID
        buf.extend_from_slice(record.context.ctx_id.as_bytes());
        // Timestamp (monotonic nanoseconds)
        buf.extend_from_slice(&record.timestamp.mono_nanos_total().to_be_bytes());
        // Payload length
        buf.extend_from_slice(&(msg.len() as u32).to_be_bytes());
        // Payload
        buf.extend_from_slice(msg);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::LogContext;
    use crate::level::LogLevel;

    fn sample_record() -> LogRecord {
        LogRecord::new(
            LogLevel::Warn,
            LogContext::new("ECU1", "NAVI", "ROUT"),
            "src/nav.rs",
            42,
            "myapp::nav",
            format_args!("Route recalculation triggered"),
        )
    }

    #[test]
    fn text_formatter_output() {
        let fmt = TextFormatter {
            color: false,
            show_source: true,
            show_thread: true,
            show_context: true,
            show_mono_time: false,
        };
        let rec = sample_record();
        let mut buf = Vec::new();
        fmt.format(&rec, &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();

        assert!(output.contains("[WARN ]"));
        assert!(output.contains("[ECU1|NAVI|ROUT]"));
        assert!(output.contains("Route recalculation triggered"));
        assert!(output.contains("nav.rs:42"));
        assert!(output.ends_with('\n'));
    }

    #[test]
    fn minimal_formatter() {
        let fmt = TextFormatter::minimal();
        let rec = sample_record();
        let mut buf = Vec::new();
        fmt.format(&rec, &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();

        assert!(output.contains("[WARN ]"));
        assert!(!output.contains("[ECU1|NAVI|ROUT]"));
        assert!(output.contains("Route recalculation triggered"));
    }
}

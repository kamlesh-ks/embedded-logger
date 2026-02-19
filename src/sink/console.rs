// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Console (stdout / stderr) sink.
//!
//! Writes to **stderr** by default (standard practice for diagnostics so
//! that stdout remains available for program output / IPC).
//!
//! Uses a `Mutex<BufWriter>` for correctness under concurrent access,
//! but in the async pipeline the drain thread is the sole writer.

use crate::formatter::{Formatter, TextFormatter};
use crate::level::LogLevel;
use crate::record::LogRecord;
use crate::sink::Sink;
use std::io::{self, BufWriter, Write};
use std::sync::Mutex;

/// Which standard stream to write to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleStream {
    Stdout,
    Stderr,
    /// Route ERROR/FATAL to stderr, everything else to stdout.
    Split,
}

/// Console output sink.
pub struct ConsoleSink {
    stdout: Mutex<BufWriter<io::Stdout>>,
    stderr: Mutex<BufWriter<io::Stderr>>,
    stream: ConsoleStream,
    formatter: Box<dyn Formatter>,
}

impl ConsoleSink {
    /// Create a new console sink writing to the given stream.
    pub fn new(stream: ConsoleStream) -> Self {
        ConsoleSink {
            stdout: Mutex::new(BufWriter::with_capacity(8192, io::stdout())),
            stderr: Mutex::new(BufWriter::with_capacity(8192, io::stderr())),
            stream,
            formatter: Box::new(TextFormatter::default()),
        }
    }

    /// Create with a custom formatter.
    pub fn with_formatter(stream: ConsoleStream, formatter: Box<dyn Formatter>) -> Self {
        ConsoleSink {
            stdout: Mutex::new(BufWriter::with_capacity(8192, io::stdout())),
            stderr: Mutex::new(BufWriter::with_capacity(8192, io::stderr())),
            stream,
            formatter,
        }
    }
}

impl Sink for ConsoleSink {
    fn write_record(&self, record: &LogRecord) -> io::Result<()> {
        let mut buf = Vec::with_capacity(256);
        self.formatter.format(record, &mut buf)?;

        let use_stderr = match self.stream {
            ConsoleStream::Stderr => true,
            ConsoleStream::Stdout => false,
            ConsoleStream::Split => record.level <= LogLevel::Error,
        };

        if use_stderr {
            let mut w = self.stderr.lock().unwrap();
            w.write_all(&buf)?;
        } else {
            let mut w = self.stdout.lock().unwrap();
            w.write_all(&buf)?;
        }

        Ok(())
    }

    fn flush(&self) -> io::Result<()> {
        let _ = self.stdout.lock().unwrap().flush();
        let _ = self.stderr.lock().unwrap().flush();
        Ok(())
    }

    fn name(&self) -> &str {
        "console"
    }
}

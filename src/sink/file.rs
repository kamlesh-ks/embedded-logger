// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! File sink with size-based log rotation.
//!
//! # Rotation Strategy
//!
//! When the current log file exceeds `max_file_size`, it is renamed with a
//! numeric suffix (`.1`, `.2`, …) and a new file is opened.  Old files beyond
//! `max_backups` are deleted.
//!
//! File I/O uses buffered writes and periodic `fsync` to balance throughput
//! and durability — important on automotive ECUs where unexpected power loss
//! is common.

use crate::formatter::{Formatter, TextFormatter};
use crate::record::LogRecord;
use crate::sink::Sink;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Configuration for the file sink.
#[derive(Debug, Clone)]
pub struct FileSinkConfig {
    /// Base path for the log file (e.g. `/var/log/myapp/app.log`).
    pub path: PathBuf,
    /// Maximum size in bytes before rotation (default: 10 MiB).
    pub max_file_size: u64,
    /// Number of rotated backup files to keep (default: 5).
    pub max_backups: u32,
    /// Buffer capacity for the `BufWriter` (default: 64 KiB).
    pub buffer_size: usize,
    /// Call `fsync` after every N records (0 = only on flush).
    pub fsync_interval: u32,
}

impl Default for FileSinkConfig {
    fn default() -> Self {
        FileSinkConfig {
            path: PathBuf::from("/var/log/app.log"),
            max_file_size: 10 * 1024 * 1024,
            max_backups: 5,
            buffer_size: 64 * 1024,
            fsync_interval: 0,
        }
    }
}

/// State held under the mutex.
struct FileState {
    writer: BufWriter<File>,
    current_size: u64,
    records_since_fsync: u32,
}

/// File output sink with rotation support.
pub struct FileSink {
    config: FileSinkConfig,
    state: Mutex<FileState>,
    formatter: Box<dyn Formatter>,
}

impl FileSink {
    /// Create a new file sink.
    ///
    /// Creates parent directories if they don't exist.
    pub fn new(config: FileSinkConfig) -> io::Result<Self> {
        let formatter = Box::new(TextFormatter::default());
        Self::with_formatter(config, formatter)
    }

    /// Create with a custom formatter.
    pub fn with_formatter(
        config: FileSinkConfig,
        formatter: Box<dyn Formatter>,
    ) -> io::Result<Self> {
        // Ensure parent directory exists.
        if let Some(parent) = config.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let file = open_append(&config.path)?;
        let current_size = file.metadata().map(|m| m.len()).unwrap_or(0);

        Ok(FileSink {
            state: Mutex::new(FileState {
                writer: BufWriter::with_capacity(config.buffer_size, file),
                current_size,
                records_since_fsync: 0,
            }),
            config,
            formatter,
        })
    }

    /// Rotate the log file if it exceeds the size limit.
    fn rotate_if_needed(state: &mut FileState, config: &FileSinkConfig) -> io::Result<()> {
        if state.current_size < config.max_file_size {
            return Ok(());
        }

        // Flush and drop the current writer so we can rename the file.
        state.writer.flush()?;

        // Rotate: app.log -> app.log.1 -> app.log.2 -> ...
        // Delete the oldest if it exceeds max_backups.
        let base = &config.path;
        for i in (1..config.max_backups).rev() {
            let from = rotated_path(base, i);
            let to = rotated_path(base, i + 1);
            if from.exists() {
                let _ = fs::rename(&from, &to);
            }
        }
        // Delete file beyond max_backups.
        let oldest = rotated_path(base, config.max_backups + 1);
        if oldest.exists() {
            let _ = fs::remove_file(&oldest);
        }

        // Rename current file to .1
        let backup = rotated_path(base, 1);
        let _ = fs::rename(base, &backup);

        // Open a fresh file.
        let file = open_append(base)?;
        state.writer = BufWriter::with_capacity(config.buffer_size, file);
        state.current_size = 0;
        state.records_since_fsync = 0;

        Ok(())
    }
}

impl Sink for FileSink {
    fn write_record(&self, record: &LogRecord) -> io::Result<()> {
        let mut buf = Vec::with_capacity(256);
        self.formatter.format(record, &mut buf)?;

        let mut state = self.state.lock().unwrap();

        // Check rotation before writing.
        Self::rotate_if_needed(&mut state, &self.config)?;

        state.writer.write_all(&buf)?;
        state.current_size += buf.len() as u64;
        state.records_since_fsync += 1;

        // Periodic fsync for durability.
        if self.config.fsync_interval > 0
            && state.records_since_fsync >= self.config.fsync_interval
        {
            state.writer.flush()?;
            state.writer.get_ref().sync_data()?;
            state.records_since_fsync = 0;
        }

        Ok(())
    }

    fn flush(&self) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        state.writer.flush()?;
        state.writer.get_ref().sync_data()?;
        state.records_since_fsync = 0;
        Ok(())
    }

    fn name(&self) -> &str {
        "file"
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn rotated_path(base: &Path, index: u32) -> PathBuf {
    let mut p = base.as_os_str().to_owned();
    p.push(format!(".{}", index));
    PathBuf::from(p)
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_path_naming() {
        let base = PathBuf::from("/var/log/app.log");
        assert_eq!(
            rotated_path(&base, 1),
            PathBuf::from("/var/log/app.log.1")
        );
        assert_eq!(
            rotated_path(&base, 3),
            PathBuf::from("/var/log/app.log.3")
        );
    }
}

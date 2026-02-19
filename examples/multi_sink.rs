// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Example: multiple sinks (console + rotating file).
//!
//! Run with:
//! ```bash
//! cargo run --example multi_sink
//! ```

use embedded_logger::context::LogContext;
use embedded_logger::logger::{init_global, LoggerBuilder};
use embedded_logger::prelude::*;
use embedded_logger::ringbuf::OverflowPolicy;
use embedded_logger::sink::console::{ConsoleSink, ConsoleStream};
use embedded_logger::sink::file::{FileSink, FileSinkConfig};

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

const APP_CTX: LogContext = LogContext::new("ECU1", "DEMO", "MAIN");

fn main() {
    // ── Console sink (errors to stderr, rest to stdout) ──────────────────
    let console = ConsoleSink::new(ConsoleStream::Split);

    // ── File sink with rotation ──────────────────────────────────────────
    let file_config = FileSinkConfig {
        path: PathBuf::from("/tmp/embedded-logger-demo/app.log"),
        max_file_size: 1024 * 1024,   // 1 MiB per file
        max_backups: 3,
        buffer_size: 32 * 1024,
        fsync_interval: 50,
    };
    let file_sink = FileSink::new(file_config).expect("failed to create file sink");

    // ── Build logger with both sinks ─────────────────────────────────────
    let logger = LoggerBuilder::new()
        .sink(Box::new(console))
        .sink(Box::new(file_sink))
        .filter_spec("info")
        .overflow_policy(OverflowPolicy::DropOldest)
        .ring_capacity(4096)
        .build();

    init_global(logger).expect("failed to init logger");

    // ── Generate some log traffic ────────────────────────────────────────
    for i in 0..20 {
        elog_info!(APP_CTX, "Processing batch {}/20: items={}", i + 1, (i + 1) * 100);
        if i % 5 == 4 {
            elog_warn!(APP_CTX, "Batch {} took longer than expected", i + 1);
        }
    }

    elog_error!(APP_CTX, "Simulated error: disk space low");

    // ── Flush and report ─────────────────────────────────────────────────
    thread::sleep(Duration::from_millis(50));
    embedded_logger::logger::global().flush();

    let stats = embedded_logger::logger::global().stats();
    println!(
        "\n[Stats] pushed={}, popped={}, dropped={}",
        stats.total_pushed.load(std::sync::atomic::Ordering::Relaxed),
        stats.total_popped.load(std::sync::atomic::Ordering::Relaxed),
        stats.total_dropped.load(std::sync::atomic::Ordering::Relaxed),
    );
    println!("[Log file at /tmp/embedded-logger-demo/app.log]");
}

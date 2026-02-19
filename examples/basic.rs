// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Basic usage example — demonstrates all log levels, multiple sinks, and
//! structured key-value logging.
//!
//! Run with:
//! ```bash
//! cargo run --example basic
//! ```

use embedded_logger::context::LogContext;
use embedded_logger::level::LogLevel;
use embedded_logger::logger::{init_global, LoggerBuilder};
use embedded_logger::prelude::*;
use embedded_logger::sink::console::{ConsoleSink, ConsoleStream};

use std::thread;
use std::time::Duration;

// ── Module-level DLT contexts ────────────────────────────────────────────────

/// Navigation module context.
const NAV_CTX: LogContext = LogContext::new("HPC1", "NAVI", "ROUT");

/// Perception / sensor fusion context.
const PERC_CTX: LogContext = LogContext::new("HPC1", "PERC", "FUSN");

/// Vehicle control context.
const CTRL_CTX: LogContext = LogContext::new("HPC1", "CTRL", "STAB");

fn main() {
    // ── Initialize logger ────────────────────────────────────────────────

    let logger = LoggerBuilder::new()
        .sink(Box::new(ConsoleSink::new(ConsoleStream::Stderr)))
        .filter_spec("debug,embedded_logger::examples::basic=verbose")
        .drain_interval(Duration::from_millis(1))
        .build();

    init_global(logger).expect("failed to init global logger");

    // ── Demonstrate all log levels ───────────────────────────────────────

    elog_info!(NAV_CTX, "Navigation module initialized (map v{})", "2025.Q4");
    elog_debug!(NAV_CTX, "Loaded {} waypoints from route cache", 2048);
    elog_warn!(NAV_CTX, "GPS accuracy degraded: HDOP={:.1}", 4.2);
    elog_error!(NAV_CTX, "Route recalculation failed: {}", "graph disconnected");
    elog_verbose!(NAV_CTX, "Dijkstra iteration {}: cost={:.3}", 142, 0.987);

    // ── Multi-threaded logging ───────────────────────────────────────────

    let perception_thread = thread::Builder::new()
        .name("perception".into())
        .spawn(|| {
            for frame in 0..5 {
                elog_info!(PERC_CTX, "Frame {} processed: {} objects detected", frame, frame * 3 + 7);
                elog_kv!(LogLevel::Debug, PERC_CTX, "sensor fusion complete";
                    "lidar_pts" => 64000,
                    "camera_fps" => 30,
                    "radar_targets" => 12,
                );
                thread::sleep(Duration::from_millis(10));
            }
        })
        .unwrap();

    let control_thread = thread::Builder::new()
        .name("control".into())
        .spawn(|| {
            for cycle in 0..5 {
                elog_debug!(CTRL_CTX, "Control cycle {}: steering={:.2}deg, throttle={:.1}%",
                    cycle, -2.3 + cycle as f64 * 0.5, 45.0 + cycle as f64 * 2.0);
                thread::sleep(Duration::from_millis(10));
            }
        })
        .unwrap();

    perception_thread.join().unwrap();
    control_thread.join().unwrap();

    // ── Demonstrate runtime level change ─────────────────────────────────

    elog_info!(NAV_CTX, "--- Changing log level to WARN ---");

    embedded_logger::logger::global()
        .filter()
        .set_default_level(LogLevel::Warn);

    elog_debug!(NAV_CTX, "This debug message should NOT appear");
    elog_warn!(NAV_CTX, "This warning SHOULD appear");

    // ── Graceful shutdown ────────────────────────────────────────────────

    // Give drain thread time to flush.
    thread::sleep(Duration::from_millis(50));
    embedded_logger::logger::global().flush();

    println!("\n[example complete]");
}

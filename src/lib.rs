// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! # embedded-logger
//!
//! Production-grade, low-latency structured logging library for
//! automotive / embedded / robotics software running on POSIX platforms
//! (Linux, QNX).
//!
//! ## Key Features
//!
//! - **Lock-free async pipeline** — log calls return in < 200 ns; a
//!   background drain thread writes to sinks without blocking callers.
//! - **AUTOSAR DLT-compatible** — ECU ID, App ID, Context ID per message;
//!   optional DLT binary output format.
//! - **Multiple output sinks** — console, rotating file, POSIX syslog,
//!   or your own custom sink.
//! - **Per-module filtering** — global + per-module log-level overrides,
//!   changeable at runtime.
//! - **Zero heap allocation in hot path** — log records are stack-allocated
//!   with a fixed 4 KiB message buffer.
//! - **Monotonic + wall-clock timestamps** — nanosecond precision via
//!   `clock_gettime(CLOCK_MONOTONIC)`.
//! - **Ring buffer overflow policies** — drop-newest, drop-oldest, or
//!   block (configurable).
//! - **Graceful shutdown** — drain thread flushes all pending records
//!   before exit.
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use embedded_logger::prelude::*;
//! use embedded_logger::sink::console::{ConsoleSink, ConsoleStream};
//! use embedded_logger::logger::{LoggerBuilder, init_global};
//!
//! // 1. Build the logger
//! let logger = LoggerBuilder::new()
//!     .sink(Box::new(ConsoleSink::new(ConsoleStream::Stderr)))
//!     .filter_spec("info,myapp::nav=debug")
//!     .build();
//!
//! // 2. Install as global
//! init_global(logger).expect("logger already initialized");
//!
//! // 3. Define per-module context
//! const CTX: LogContext = LogContext::new("ECU1", "NAVI", "ROUT");
//!
//! // 4. Log!
//! elog_info!(CTX, "Navigation started for destination {}", "Tokyo");
//! ```

pub mod context;
pub mod filter;
pub mod formatter;
pub mod level;
pub mod logger;
#[doc(hidden)]
pub mod macros;
pub mod record;
pub mod ringbuf;
pub mod sink;
pub mod timestamp;

/// Convenience re-exports for common usage.
pub mod prelude {
    pub use crate::context::LogContext;
    pub use crate::level::LogLevel;
    pub use crate::{elog, elog_debug, elog_error, elog_fatal, elog_info, elog_kv, elog_verbose, elog_warn};
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Logging macros — the primary API for application code.
//!
//! # Usage
//!
//! ```rust
//! use embedded_logger::{elog_info, elog_error, elog_debug};
//! use embedded_logger::context::LogContext;
//!
//! // Define a module-level context (typically one per source file or component).
//! const CTX: LogContext = LogContext::new("ECU1", "NAVI", "ROUT");
//!
//! fn route_calculation() {
//!     elog_info!(CTX, "Route calculation started for destination {}", "Tokyo");
//!     elog_debug!(CTX, "Using algorithm: A*");
//!     elog_error!(CTX, "Satellite signal lost after {} retries", 3);
//! }
//! ```
//!
//! # Compile-time level gate
//!
//! The `ELOG_MAX_LEVEL` environment variable at compile time can disable
//! levels entirely, eliminating them from the binary:
//!
//! ```bash
//! ELOG_MAX_LEVEL=info cargo build --release
//! ```

/// Internal helper — do not use directly.
#[doc(hidden)]
#[macro_export]
macro_rules! __elog_log {
    ($level:expr, $ctx:expr, $($arg:tt)+) => {{
        if let Some(logger) = $crate::logger::try_global() {
            logger.log(
                $level,
                &$ctx,
                file!(),
                line!(),
                module_path!(),
                format_args!($($arg)+),
            );
        }
    }};
}

/// Log at FATAL level.
///
/// Use for unrecoverable conditions that require immediate attention (e.g.
/// hardware failure, critical safety violation).
#[macro_export]
macro_rules! elog_fatal {
    ($ctx:expr, $($arg:tt)+) => {
        $crate::__elog_log!($crate::level::LogLevel::Fatal, $ctx, $($arg)+)
    };
}

/// Log at ERROR level.
///
/// Use for operation failures that are not immediately fatal but indicate
/// a significant problem.
#[macro_export]
macro_rules! elog_error {
    ($ctx:expr, $($arg:tt)+) => {
        $crate::__elog_log!($crate::level::LogLevel::Error, $ctx, $($arg)+)
    };
}

/// Log at WARN level.
///
/// Use for unexpected but recoverable conditions.
#[macro_export]
macro_rules! elog_warn {
    ($ctx:expr, $($arg:tt)+) => {
        $crate::__elog_log!($crate::level::LogLevel::Warn, $ctx, $($arg)+)
    };
}

/// Log at INFO level.
///
/// Use for normal operational events (startup, shutdown, configuration loaded, etc.).
#[macro_export]
macro_rules! elog_info {
    ($ctx:expr, $($arg:tt)+) => {
        $crate::__elog_log!($crate::level::LogLevel::Info, $ctx, $($arg)+)
    };
}

/// Log at DEBUG level.
///
/// Use for detailed diagnostic information during development.
#[macro_export]
macro_rules! elog_debug {
    ($ctx:expr, $($arg:tt)+) => {
        $crate::__elog_log!($crate::level::LogLevel::Debug, $ctx, $($arg)+)
    };
}

/// Log at VERBOSE level.
///
/// Use for the finest-grained tracing output.  Typically disabled in production.
#[macro_export]
macro_rules! elog_verbose {
    ($ctx:expr, $($arg:tt)+) => {
        $crate::__elog_log!($crate::level::LogLevel::Verbose, $ctx, $($arg)+)
    };
}

/// Convenience macro to log without a context (uses default empty context).
#[macro_export]
macro_rules! elog {
    ($level:expr, $($arg:tt)+) => {
        $crate::__elog_log!($level, $crate::context::LogContext::default(), $($arg)+)
    };
}

/// Log with structured key-value pairs alongside the message.
///
/// ```rust
/// use embedded_logger::{elog_kv, context::LogContext, level::LogLevel};
///
/// const CTX: LogContext = LogContext::app("SENS", "LIDR");
///
/// fn process_scan() {
///     elog_kv!(LogLevel::Info, CTX, "scan complete";
///         "points" => 64000,
///         "range_m" => 120.5,
///         "fps" => 20
///     );
/// }
/// ```
#[macro_export]
macro_rules! elog_kv {
    ($level:expr, $ctx:expr, $msg:expr; $($key:expr => $val:expr),+ $(,)?) => {{
        if let Some(logger) = $crate::logger::try_global() {
            logger.log(
                $level,
                &$ctx,
                file!(),
                line!(),
                module_path!(),
                format_args!(
                    concat!($msg, $(" ", $key, "={}"),+),
                    $($val),+
                ),
            );
        }
    }};
}

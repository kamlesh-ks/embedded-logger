// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Log severity levels following automotive conventions (AUTOSAR DLT compatible).

use core::fmt;

/// Log severity level.
///
/// Ordered from most severe (`Fatal`) to least severe (`Verbose`).
/// Numeric values are intentionally compatible with AUTOSAR DLT standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum LogLevel {
    /// System is unusable — immediate shutdown or restart expected.
    Fatal = 1,
    /// Error conditions — the operation failed but the system continues.
    Error = 2,
    /// Warning conditions — something unexpected but recoverable.
    Warn = 3,
    /// Informational messages — normal operational events.
    Info = 4,
    /// Debug-level messages — detailed diagnostic information.
    Debug = 5,
    /// Verbose tracing — finest-grained diagnostic output.
    Verbose = 6,
}

impl LogLevel {
    /// Returns the DLT-compatible numeric value.
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Constructs a `LogLevel` from a DLT-compatible numeric value.
    #[inline]
    pub const fn from_u8(v: u8) -> Option<LogLevel> {
        match v {
            1 => Some(LogLevel::Fatal),
            2 => Some(LogLevel::Error),
            3 => Some(LogLevel::Warn),
            4 => Some(LogLevel::Info),
            5 => Some(LogLevel::Debug),
            6 => Some(LogLevel::Verbose),
            _ => None,
        }
    }

    /// Short label suitable for log output (fixed 5-char width).
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            LogLevel::Fatal => "FATAL",
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN ",
            LogLevel::Info => "INFO ",
            LogLevel::Debug => "DEBUG",
            LogLevel::Verbose => "VERB ",
        }
    }

    /// ANSI color escape for this level (empty string if `no-color` feature).
    #[inline]
    pub const fn ansi_color(self) -> &'static str {
        #[cfg(feature = "no-color")]
        {
            ""
        }
        #[cfg(not(feature = "no-color"))]
        {
            match self {
                LogLevel::Fatal => "\x1b[1;41;97m",   // Bold white on red bg
                LogLevel::Error => "\x1b[1;31m",       // Bold red
                LogLevel::Warn => "\x1b[1;33m",        // Bold yellow
                LogLevel::Info => "\x1b[1;32m",        // Bold green
                LogLevel::Debug => "\x1b[36m",         // Cyan
                LogLevel::Verbose => "\x1b[90m",       // Dark gray
            }
        }
    }

    /// ANSI reset sequence (empty string if `no-color` feature).
    #[inline]
    pub const fn ansi_reset() -> &'static str {
        #[cfg(feature = "no-color")]
        {
            ""
        }
        #[cfg(not(feature = "no-color"))]
        {
            "\x1b[0m"
        }
    }

    /// Returns `true` if a message at this level should be logged given the
    /// configured `max_level` threshold.
    ///
    /// Lower numeric values are more severe, so a message is logged when
    /// `self <= max_level`.
    #[inline]
    pub const fn is_enabled(self, max_level: LogLevel) -> bool {
        (self as u8) <= (max_level as u8)
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Default for LogLevel {
    fn default() -> Self {
        LogLevel::Info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_ordering() {
        assert!(LogLevel::Fatal < LogLevel::Error);
        assert!(LogLevel::Error < LogLevel::Warn);
        assert!(LogLevel::Warn < LogLevel::Info);
        assert!(LogLevel::Info < LogLevel::Debug);
        assert!(LogLevel::Debug < LogLevel::Verbose);
    }

    #[test]
    fn roundtrip_u8() {
        for v in 1..=6u8 {
            let lvl = LogLevel::from_u8(v).unwrap();
            assert_eq!(lvl.as_u8(), v);
        }
        assert!(LogLevel::from_u8(0).is_none());
        assert!(LogLevel::from_u8(7).is_none());
    }

    #[test]
    fn is_enabled_check() {
        assert!(LogLevel::Error.is_enabled(LogLevel::Info));
        assert!(LogLevel::Info.is_enabled(LogLevel::Info));
        assert!(!LogLevel::Debug.is_enabled(LogLevel::Info));
    }
}

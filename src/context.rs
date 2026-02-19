// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Automotive context identifiers (AUTOSAR DLT compatible).
//!
//! In automotive software each log message is associated with:
//! - **ECU ID**  — identifies the electronic control unit (e.g. `"HPC1"`)
//! - **App ID**  — identifies the application / process (e.g. `"NAVI"`)
//! - **Ctx ID**  — identifies the context / module within the app (e.g. `"ROUT"`)
//!
//! These are fixed 4-byte ASCII identifiers per the DLT specification.

use core::fmt;

/// Fixed-length 4-byte ASCII identifier (DLT-compatible).
///
/// Stored inline (no heap allocation).  Shorter strings are NUL-padded.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id4([u8; 4]);

impl Id4 {
    /// Empty / unset identifier.
    pub const EMPTY: Self = Id4([0u8; 4]);

    /// Create from a string slice.  Truncates to 4 bytes; pads with NUL.
    #[inline]
    pub const fn new(s: &str) -> Self {
        let b = s.as_bytes();
        let len = b.len();
        Id4([
            if len > 0 { b[0] } else { 0 },
            if len > 1 { b[1] } else { 0 },
            if len > 2 { b[2] } else { 0 },
            if len > 3 { b[3] } else { 0 },
        ])
    }

    /// Returns the identifier as a byte slice (4 bytes, may include trailing NUL).
    #[inline]
    pub const fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    /// Returns a string view trimming trailing NULs.
    #[inline]
    pub fn as_str(&self) -> &str {
        let end = self.0.iter().position(|&b| b == 0).unwrap_or(4);
        // SAFETY: we only store ASCII bytes via `new`.
        unsafe { core::str::from_utf8_unchecked(&self.0[..end]) }
    }
}

impl fmt::Debug for Id4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id4(\"{}\")", self.as_str())
    }
}

impl fmt::Display for Id4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<&str> for Id4 {
    #[inline]
    fn from(s: &str) -> Self {
        Id4::new(s)
    }
}

/// Full DLT-style context for a log message.
#[derive(Debug, Clone, Copy)]
pub struct LogContext {
    /// ECU identifier (e.g. `"HPC1"`).
    pub ecu_id: Id4,
    /// Application identifier (e.g. `"NAVI"`).
    pub app_id: Id4,
    /// Context / module identifier (e.g. `"ROUT"`).
    pub ctx_id: Id4,
    /// Session ID (optional, 0 = unset).
    pub session_id: u32,
}

impl LogContext {
    /// Create a context with all three IDs.
    #[inline]
    pub const fn new(ecu: &str, app: &str, ctx: &str) -> Self {
        LogContext {
            ecu_id: Id4::new(ecu),
            app_id: Id4::new(app),
            ctx_id: Id4::new(ctx),
            session_id: 0,
        }
    }

    /// Create a minimal context (app + ctx only, ECU auto-detected).
    #[inline]
    pub const fn app(app: &str, ctx: &str) -> Self {
        LogContext {
            ecu_id: Id4::EMPTY,
            app_id: Id4::new(app),
            ctx_id: Id4::new(ctx),
            session_id: 0,
        }
    }

    /// Set the session ID.
    #[inline]
    pub const fn with_session(mut self, sid: u32) -> Self {
        self.session_id = sid;
        self
    }
}

impl Default for LogContext {
    fn default() -> Self {
        LogContext {
            ecu_id: Id4::EMPTY,
            app_id: Id4::EMPTY,
            ctx_id: Id4::EMPTY,
            session_id: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id4_basic() {
        let id = Id4::new("NAV");
        assert_eq!(id.as_str(), "NAV");
        assert_eq!(id.as_bytes(), &[b'N', b'A', b'V', 0]);
    }

    #[test]
    fn id4_truncation() {
        let id = Id4::new("LONGSTRING");
        assert_eq!(id.as_str(), "LONG");
    }

    #[test]
    fn id4_empty() {
        assert_eq!(Id4::EMPTY.as_str(), "");
    }

    #[test]
    fn context_creation() {
        let ctx = LogContext::new("ECU1", "NAVI", "ROUT");
        assert_eq!(ctx.ecu_id.as_str(), "ECU1");
        assert_eq!(ctx.app_id.as_str(), "NAVI");
        assert_eq!(ctx.ctx_id.as_str(), "ROUT");
    }
}

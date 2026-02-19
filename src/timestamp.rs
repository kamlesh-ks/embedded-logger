// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! High-resolution POSIX timestamps using `clock_gettime`.
//!
//! Provides both monotonic (for latency measurement / real-time correlation)
//! and wall-clock (for human-readable output) timestamps with nanosecond
//! precision.  Uses raw `libc` calls — no heavy time-library dependencies.

use core::fmt;

/// A captured timestamp with both monotonic and wall-clock components.
#[derive(Debug, Clone, Copy)]
pub struct Timestamp {
    /// Seconds since an arbitrary epoch (CLOCK_MONOTONIC).
    pub mono_secs: u64,
    /// Nanosecond fraction of the monotonic timestamp.
    pub mono_nanos: u32,
    /// Seconds since Unix epoch (CLOCK_REALTIME).
    pub wall_secs: u64,
    /// Nanosecond fraction of the wall-clock timestamp.
    pub wall_nanos: u32,
}

impl Timestamp {
    /// Capture the current timestamp from the OS.
    ///
    /// Uses `CLOCK_MONOTONIC` (or `CLOCK_MONOTONIC_RAW` on Linux) for the
    /// monotonic component and `CLOCK_REALTIME` for the wall-clock component.
    #[inline]
    pub fn now() -> Self {
        let (mono_secs, mono_nanos) = clock_gettime_mono();
        let (wall_secs, wall_nanos) = clock_gettime_wall();
        Timestamp {
            mono_secs,
            mono_nanos,
            wall_secs,
            wall_nanos,
        }
    }

    /// Monotonic time as a single `u64` in nanoseconds (wraps after ~584 years).
    #[inline]
    pub fn mono_nanos_total(&self) -> u64 {
        self.mono_secs
            .wrapping_mul(1_000_000_000)
            .wrapping_add(self.mono_nanos as u64)
    }

    /// Format the wall-clock component as `YYYY-MM-DD HH:MM:SS.mmmuuu`.
    pub fn format_wall(&self) -> FormattedTimestamp {
        FormattedTimestamp(*self)
    }

    /// Format as compact ISO-8601 `HH:MM:SS.microseconds` (for log lines).
    pub fn format_time_only(&self) -> FormattedTimeOnly {
        FormattedTimeOnly(*self)
    }
}

/// Wrapper for `Display` — full wall-clock format.
pub struct FormattedTimestamp(Timestamp);

impl fmt::Display for FormattedTimestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ts = &self.0;
        let (year, month, day, hour, min, sec) = unix_to_civil(ts.wall_secs);
        let micros = ts.wall_nanos / 1_000;
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:06}",
            year, month, day, hour, min, sec, micros
        )
    }
}

/// Wrapper for `Display` — time-only format.
pub struct FormattedTimeOnly(Timestamp);

impl fmt::Display for FormattedTimeOnly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ts = &self.0;
        let (_, _, _, hour, min, sec) = unix_to_civil(ts.wall_secs);
        let micros = ts.wall_nanos / 1_000;
        write!(f, "{:02}:{:02}:{:02}.{:06}", hour, min, sec, micros)
    }
}

// ── POSIX clock helpers ─────────────────────────────────────────────────────

#[inline]
fn clock_gettime_mono() -> (u64, u32) {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };

    // Prefer CLOCK_MONOTONIC_RAW on Linux (unaffected by NTP slew).
    // QNX and other POSIX systems use CLOCK_MONOTONIC.
    #[cfg(target_os = "linux")]
    let clock_id = libc::CLOCK_MONOTONIC_RAW;
    #[cfg(not(target_os = "linux"))]
    let clock_id = libc::CLOCK_MONOTONIC;

    unsafe {
        libc::clock_gettime(clock_id, &mut ts);
    }
    (ts.tv_sec as u64, ts.tv_nsec as u32)
}

#[inline]
fn clock_gettime_wall() -> (u64, u32) {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut ts);
    }
    (ts.tv_sec as u64, ts.tv_nsec as u32)
}

// ── Civil-time conversion (no external deps) ────────────────────────────────

/// Convert Unix timestamp (seconds since epoch) to `(year, month, day, hour, min, sec)`.
///
/// Algorithm from Howard Hinnant's `chrono`-compatible date library.
fn unix_to_civil(epoch_secs: u64) -> (i32, u32, u32, u32, u32, u32) {
    let secs = epoch_secs as i64;
    let days = (secs / 86400) as i32;
    let time_of_day = (secs % 86400) as u32;

    let hour = time_of_day / 3600;
    let min = (time_of_day % 3600) / 60;
    let sec = time_of_day % 60;

    // Civil date from day count (Hinnant algorithm).
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i32 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    (year, m, d, hour, min, sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_epoch() {
        let (y, m, d, h, mi, s) = unix_to_civil(0);
        assert_eq!((y, m, d, h, mi, s), (1970, 1, 1, 0, 0, 0));
    }

    #[test]
    fn civil_known_date() {
        // 2025-06-15 12:30:45 UTC  → 1750000245
        let (y, m, d, h, mi, s) = unix_to_civil(1750000245);
        assert_eq!(y, 2025);
        assert_eq!(m, 6);
        assert_eq!(d, 15);
        assert_eq!(h, 12);
        assert_eq!(mi, 30);
        assert_eq!(s, 45);
    }
}

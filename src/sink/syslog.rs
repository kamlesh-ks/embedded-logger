// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! POSIX syslog sink.
//!
//! Sends log messages to the system logger via `openlog` / `syslog` / `closelog`.
//! Available on Linux and QNX.
//!
//! This sink maps [`LogLevel`] to syslog priorities:
//!
//! | LogLevel | syslog priority |
//! |----------|-----------------|
//! | Fatal    | LOG_CRIT        |
//! | Error    | LOG_ERR         |
//! | Warn     | LOG_WARNING     |
//! | Info     | LOG_INFO        |
//! | Debug    | LOG_DEBUG       |
//! | Verbose  | LOG_DEBUG       |

use crate::level::LogLevel;
use crate::record::LogRecord;
use crate::sink::Sink;
use std::ffi::CString;
use std::io;
use std::sync::Once;

/// Syslog facility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum SyslogFacility {
    User = libc::LOG_USER,
    Daemon = libc::LOG_DAEMON,
    Local0 = libc::LOG_LOCAL0,
    Local1 = libc::LOG_LOCAL1,
    Local2 = libc::LOG_LOCAL2,
    Local3 = libc::LOG_LOCAL3,
    Local4 = libc::LOG_LOCAL4,
    Local5 = libc::LOG_LOCAL5,
    Local6 = libc::LOG_LOCAL6,
    Local7 = libc::LOG_LOCAL7,
}

/// POSIX syslog output sink.
pub struct SyslogSink {
    facility: SyslogFacility,
    /// Keep the ident string alive for the lifetime of the sink,
    /// because `openlog` stores a pointer to it.
    _ident: CString,
}

static SYSLOG_INIT: Once = Once::new();

impl SyslogSink {
    /// Open a connection to the system logger.
    ///
    /// `ident` is typically the application name.
    pub fn new(ident: &str, facility: SyslogFacility) -> io::Result<Self> {
        let c_ident = CString::new(ident)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

        // openlog is process-global — call only once.
        let ident_ptr = c_ident.as_ptr();
        SYSLOG_INIT.call_once(|| unsafe {
            libc::openlog(
                ident_ptr,
                libc::LOG_PID | libc::LOG_NDELAY,
                facility as libc::c_int,
            );
        });

        Ok(SyslogSink {
            facility,
            _ident: c_ident,
        })
    }
}

impl Sink for SyslogSink {
    fn write_record(&self, record: &LogRecord) -> io::Result<()> {
        let priority = level_to_syslog(record.level) | (self.facility as i32);

        // Build a plain message string (syslog adds its own timestamp/ident).
        let msg = if !record.context.app_id.as_str().is_empty() {
            format!(
                "[{}|{}] {} ({}:{})",
                record.context.app_id,
                record.context.ctx_id,
                record.message(),
                record.file,
                record.line,
            )
        } else {
            format!(
                "{} ({}:{})",
                record.message(),
                record.file,
                record.line,
            )
        };

        let c_msg = CString::new(msg).unwrap_or_else(|_| CString::new("(invalid)").unwrap());

        unsafe {
            // Using "%s" format to avoid interpreting % in the message.
            libc::syslog(priority, b"%s\0".as_ptr() as *const libc::c_char, c_msg.as_ptr());
        }

        Ok(())
    }

    fn flush(&self) -> io::Result<()> {
        // syslog writes are immediately dispatched by the kernel.
        Ok(())
    }

    fn name(&self) -> &str {
        "syslog"
    }
}

impl Drop for SyslogSink {
    fn drop(&mut self) {
        // Note: closelog is process-global.  In practice, logging lives
        // for the lifetime of the process, so this is safe.
        unsafe {
            libc::closelog();
        }
    }
}

/// Map `LogLevel` to POSIX syslog priority.
fn level_to_syslog(level: LogLevel) -> i32 {
    match level {
        LogLevel::Fatal => libc::LOG_CRIT,
        LogLevel::Error => libc::LOG_ERR,
        LogLevel::Warn => libc::LOG_WARNING,
        LogLevel::Info => libc::LOG_INFO,
        LogLevel::Debug | LogLevel::Verbose => libc::LOG_DEBUG,
    }
}

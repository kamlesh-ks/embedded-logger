// SPDX-License-Identifier: MIT
// Copyright (c) 2026 [Kamlesh Kumar Singh]

//! Log level filtering — per-module and global.
//!
//! Allows setting a default level and per-module overrides, similar to
//! environment-variable based filtering (e.g. `RUST_LOG=info,myapp::nav=debug`).

use crate::level::LogLevel;
use std::collections::HashMap;
use std::sync::RwLock;

/// A thread-safe log filter that checks whether a record should be emitted.
pub struct LogFilter {
    /// Default (global) maximum log level.
    default_level: RwLock<LogLevel>,
    /// Per-module overrides.  Key is a module path prefix.
    module_levels: RwLock<HashMap<String, LogLevel>>,
}

impl LogFilter {
    /// Create a new filter with the given default level.
    pub fn new(default: LogLevel) -> Self {
        LogFilter {
            default_level: RwLock::new(default),
            module_levels: RwLock::new(HashMap::new()),
        }
    }

    /// Set the default (global) log level.
    pub fn set_default_level(&self, level: LogLevel) {
        *self.default_level.write().unwrap() = level;
    }

    /// Get the current default level.
    pub fn default_level(&self) -> LogLevel {
        *self.default_level.read().unwrap()
    }

    /// Set a per-module log level override.
    ///
    /// `module_prefix` is matched against the beginning of the module path.
    /// For example, `"myapp::nav"` will match `"myapp::nav::route"` as well.
    pub fn set_module_level(&self, module_prefix: &str, level: LogLevel) {
        self.module_levels
            .write()
            .unwrap()
            .insert(module_prefix.to_string(), level);
    }

    /// Remove a per-module override.
    pub fn remove_module_level(&self, module_prefix: &str) {
        self.module_levels
            .write()
            .unwrap()
            .remove(module_prefix);
    }

    /// Check whether a message at `level` from `module` should be logged.
    #[inline]
    pub fn is_enabled(&self, level: LogLevel, module: &str) -> bool {
        // Check per-module overrides (longest match wins).
        let modules = self.module_levels.read().unwrap();
        let mut best_match_len = 0;
        let mut effective_level = *self.default_level.read().unwrap();

        for (prefix, &mod_level) in modules.iter() {
            if module.starts_with(prefix.as_str()) && prefix.len() > best_match_len {
                best_match_len = prefix.len();
                effective_level = mod_level;
            }
        }

        level.is_enabled(effective_level)
    }

    /// Parse a filter string in `RUST_LOG` style.
    ///
    /// Format: `default_level,module1=level1,module2=level2`
    ///
    /// Examples:
    /// - `"info"` — global info level
    /// - `"warn,myapp::nav=debug,myapp::sensor=verbose"` — warn globally,
    ///   but debug for nav and verbose for sensor
    pub fn parse(spec: &str) -> Self {
        let mut default = LogLevel::Info;
        let mut modules = HashMap::new();

        for part in spec.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((module, level_str)) = part.split_once('=') {
                if let Some(level) = parse_level(level_str.trim()) {
                    modules.insert(module.trim().to_string(), level);
                }
            } else if let Some(level) = parse_level(part) {
                default = level;
            }
        }

        LogFilter {
            default_level: RwLock::new(default),
            module_levels: RwLock::new(modules),
        }
    }
}

impl Default for LogFilter {
    fn default() -> Self {
        LogFilter::new(LogLevel::Info)
    }
}

/// Parse a level name (case-insensitive).
fn parse_level(s: &str) -> Option<LogLevel> {
    match s.to_ascii_lowercase().as_str() {
        "fatal" => Some(LogLevel::Fatal),
        "error" | "err" => Some(LogLevel::Error),
        "warn" | "warning" => Some(LogLevel::Warn),
        "info" => Some(LogLevel::Info),
        "debug" | "dbg" => Some(LogLevel::Debug),
        "verbose" | "verb" | "trace" => Some(LogLevel::Verbose),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_filter() {
        let f = LogFilter::new(LogLevel::Info);
        assert!(f.is_enabled(LogLevel::Error, "any::module"));
        assert!(f.is_enabled(LogLevel::Info, "any::module"));
        assert!(!f.is_enabled(LogLevel::Debug, "any::module"));
    }

    #[test]
    fn module_override() {
        let f = LogFilter::new(LogLevel::Warn);
        f.set_module_level("myapp::nav", LogLevel::Debug);

        assert!(f.is_enabled(LogLevel::Debug, "myapp::nav::route"));
        assert!(!f.is_enabled(LogLevel::Debug, "myapp::sensor"));
        assert!(f.is_enabled(LogLevel::Warn, "myapp::sensor"));
    }

    #[test]
    fn parse_spec() {
        let f = LogFilter::parse("warn,myapp::nav=debug,myapp::sensor=verbose");
        assert_eq!(f.default_level(), LogLevel::Warn);
        assert!(f.is_enabled(LogLevel::Debug, "myapp::nav"));
        assert!(f.is_enabled(LogLevel::Verbose, "myapp::sensor"));
        assert!(!f.is_enabled(LogLevel::Info, "other::module"));
    }

    #[test]
    fn longest_prefix_wins() {
        let f = LogFilter::new(LogLevel::Warn);
        f.set_module_level("myapp", LogLevel::Info);
        f.set_module_level("myapp::nav", LogLevel::Debug);

        // "myapp::nav::route" matches "myapp::nav" (longer) -> Debug
        assert!(f.is_enabled(LogLevel::Debug, "myapp::nav::route"));
        // "myapp::sensor" matches "myapp" (shorter) -> Info
        assert!(f.is_enabled(LogLevel::Info, "myapp::sensor"));
        assert!(!f.is_enabled(LogLevel::Debug, "myapp::sensor"));
    }
}

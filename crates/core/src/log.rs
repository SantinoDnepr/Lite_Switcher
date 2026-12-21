//! The log file of the programs: `[troubleshooting] log_enabled` and `log_level` of the config.
//!
//! Every program writes its own file in the config folder (`%APPDATA%\LiteSwitcher`): the daemon
//! `lite-switcher.log`, the settings `lite-switcher-settings.log`.

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::config::Config;

/// The level of `log_level`: `error`, `warn`, `info` (also any unknown value) or `debug`.
pub fn level(name: &str) -> tracing::Level {
    match name {
        "error" => tracing::Level::ERROR,
        "warn" => tracing::Level::WARN,
        "debug" => tracing::Level::DEBUG,
        _ => tracing::Level::INFO,
    }
}

/// The path of the log file `file_name` in the config folder.
pub fn path(file_name: &str) -> PathBuf {
    Config::dir().join(file_name)
}

/// Starts writing the log to `file_name` if the config enables it, and logs panics too (a program
/// without a console would otherwise vanish without a trace). Returns whether the log is on.
pub fn init(config: &Config, file_name: &str) -> bool {
    if !config.troubleshooting.log_enabled {
        return false;
    }
    let _ = fs::create_dir_all(Config::dir());
    let Ok(file) = OpenOptions::new().create(true).append(true).open(path(file_name)) else {
        return false;
    };
    let ok = tracing_subscriber::fmt()
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .with_max_level(level(&config.troubleshooting.log_level))
        .try_init()
        .is_ok();
    if ok {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            tracing::error!("panic: {info}\n{}", std::backtrace::Backtrace::force_capture());
            previous(info);
        }));
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_of_the_config() {
        assert_eq!(level("error"), tracing::Level::ERROR);
        assert_eq!(level("warn"), tracing::Level::WARN);
        assert_eq!(level("info"), tracing::Level::INFO);
        assert_eq!(level("debug"), tracing::Level::DEBUG);
        assert_eq!(level("verbose"), tracing::Level::INFO, "an unknown value is info");
    }

    #[test]
    fn disabled_log_writes_nothing() {
        let mut config = Config::default();
        config.troubleshooting.log_enabled = false;
        assert!(!init(&config, "never-written.log"));
    }
}

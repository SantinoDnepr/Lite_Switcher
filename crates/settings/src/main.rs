#![windows_subsystem = "windows"]

//! The settings of Lite Switcher (`lite-switcher-settings.exe`) and its About window (`--about`).
//!
//! The windows are made of the standard Windows controls (user32, comctl32): they need no graphics
//! driver, no OpenGL and no DirectX, and work on a fresh Windows, in a virtual machine and over RDP.

mod about;
mod capture;
mod model;
mod win;
mod window;

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;

use lite_switcher_core::config::Config;
use lite_switcher_core::i18n::Translator;

const LOG_FILE: &str = "lite-switcher-settings.log";

/// Starts the log of the settings with the config of the user (the same `log_enabled`, `log_level` as the daemon).
fn init_logging(what: &str) {
    let config = Config::load_or_create().unwrap_or_else(|_| Config::default());
    lite_switcher_core::log::init(&config, LOG_FILE);
    tracing::info!("lite-switcher-settings {} started ({what})", env!("CARGO_PKG_VERSION"));
    tracing::debug!(
        "exe {:?}, config {}, language {}, data folders: Language {:?}, LiteraryLanguages {:?}, ProgrammingLanguages {:?}",
        std::env::current_exe().ok(),
        Config::path().display(),
        config.common.language,
        lite_switcher_core::paths::find_dir("Language"),
        lite_switcher_core::paths::find_dir("LiteraryLanguages"),
        lite_switcher_core::paths::find_dir("ProgrammingLanguages")
    );
}

/// Logs the result of the window and, if it could not be opened, tells the user why: the program has
/// no console, without the message it would just not appear.
fn finish(result: Result<(), String>) {
    match &result {
        Ok(()) => tracing::info!("lite-switcher-settings closed"),
        Err(e) => {
            tracing::error!("the window cannot be opened: {e}");
            let config = Config::load_or_create().unwrap_or_else(|_| Config::default());
            let tr = Translator::new(&config.common.language);
            let mut text = tr.tf("app.start_error", &[("error", e)]);
            text.push_str("\n\n");
            if config.troubleshooting.log_enabled {
                text.push_str(&tr.tf("app.start_error_log", &[("path", &lite_switcher_core::log::path(LOG_FILE).display().to_string())]));
            } else {
                text.push_str(&tr.tf("app.start_error_no_log", &[("path", &Config::path().display().to_string())]));
            }
            win::error_box(None, tr.t("app.title"), &text);
        }
    }
}

/// One window of a kind at a time: `false` if another copy holds the mutex `name`.
fn first_instance(name: windows::core::PCWSTR) -> Option<windows::Win32::Foundation::HANDLE> {
    // SAFETY: a named mutex that lives until the process ends.
    unsafe {
        let handle = CreateMutexW(None, true, name).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(handle)
    }
}

fn main() {
    let about = std::env::args().any(|a| a == "--about");
    init_logging(if about { "about" } else { "settings" });
    win::init_process();
    if about {
        let Some(_mutex) = first_instance(w!("Local\\LiteSwitcher.About")) else {
            tracing::info!("the About window is open already");
            about::activate_existing();
            return;
        };
        finish(about::run());
    } else {
        let Some(_mutex) = first_instance(w!("Local\\LiteSwitcher.Settings")) else {
            tracing::info!("the settings window is open already");
            window::activate_existing();
            return;
        };
        finish(window::run());
    }
}

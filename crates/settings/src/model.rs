//! The state of the settings form and what it does with the config, without any window code.

use std::path::PathBuf;

use lite_switcher_core::config::{Config, Hotkeys, Mode};
use lite_switcher_core::hotkey::Hotkey;
use lite_switcher_core::i18n::{self, Language, Translator};
use lite_switcher_core::{autostart, layout};
use lite_switcher_lang::pack::{self, Discovered, PackStatus};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Common,
    Literary,
    Programming,
    Hotkeys,
    Troubleshooting,
    Sounds,
}

/// The tabs in their order and the keys of their titles.
pub const TABS: [(Tab, &str); 6] = [
    (Tab::Common, "tabs.common"),
    (Tab::Literary, "tabs.literary"),
    (Tab::Programming, "tabs.programming"),
    (Tab::Hotkeys, "tabs.hotkeys"),
    (Tab::Troubleshooting, "tabs.troubleshooting"),
    (Tab::Sounds, "tabs.sounds"),
];

/// The modes in the order of the drop-down list.
pub const MODES: [Mode; 3] = [Mode::AutoLiterary, Mode::AutoProgramming, Mode::Manual];

pub const LOG_LEVELS: [&str; 4] = ["error", "warn", "info", "debug"];

/// The pause between synthetic keys can be 0..=MAX_KEY_DELAY ms.
pub const MAX_KEY_DELAY: u32 = 100;

pub fn mode_text_key(mode: Mode) -> &'static str {
    match mode {
        Mode::AutoLiterary => "tray.mode_auto_literary",
        Mode::AutoProgramming => "tray.mode_auto_programming",
        Mode::Manual => "tray.mode_manual",
    }
}

/// The hotkeys that can be edited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HotkeyField {
    ConvertWord,
    ConvertSelection,
    InvertCase,
    ToggleAutoswitch,
}

impl HotkeyField {
    pub const ALL: [HotkeyField; 4] = [
        HotkeyField::ConvertWord,
        HotkeyField::ConvertSelection,
        HotkeyField::InvertCase,
        HotkeyField::ToggleAutoswitch,
    ];

    /// Key of the label in the language files.
    pub fn label_key(self) -> &'static str {
        match self {
            HotkeyField::ConvertWord => "hotkeys.convert_word",
            HotkeyField::ConvertSelection => "hotkeys.convert_selection",
            HotkeyField::InvertCase => "hotkeys.invert_case",
            HotkeyField::ToggleAutoswitch => "hotkeys.toggle_autoswitch",
        }
    }

    pub fn default_hotkey(self) -> Option<Hotkey> {
        match self {
            HotkeyField::ConvertWord => Some(Hotkey::default()),
            HotkeyField::ConvertSelection => Some(Hotkeys::default_convert_selection()),
            HotkeyField::InvertCase => Some(Hotkeys::default_invert_case()),
            HotkeyField::ToggleAutoswitch => None,
        }
    }

    /// The last word hotkey cannot be empty.
    pub fn optional(self) -> bool {
        self != HotkeyField::ConvertWord
    }
}

pub struct LayoutRow {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub installed: bool,
}

/// The message under the buttons. Kept as a key, so that it is translated again when the language changes.
pub struct Status {
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
}

pub struct Form {
    pub cfg: Config,
    pub tab: Tab,
    pub auto_layouts: bool,
    pub rows: Vec<LayoutRow>,
    pub ignored_text: String,
    pub status: Status,
    pub tr: Translator,
    /// English plus the languages found in the `Language` folder.
    pub languages: Vec<Language>,
    /// Language packs found next to the program (only their manifests are read).
    pub packs: Discovered,
    /// All layouts installed in Windows (a pack needs some of them).
    pub installed: Vec<layout::Layout>,
    /// The check boxes of the literary packs, in the order of `packs.literary`.
    pub literary_checked: Vec<bool>,
}

fn daemon_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("lite-switcher.exe"))
}

impl Form {
    pub fn new() -> Form {
        let (cfg, status) = match Config::load_or_create() {
            Ok(cfg) => (cfg, Status { key: "status.config_path", args: vec![("path", Config::path().display().to_string())] }),
            Err(e) => (Config::default(), Status { key: "status.config_read_error_defaults", args: vec![("error", e)] }),
        };
        let mut form = Form::with_config(cfg, status);
        form.load_form();
        form.load_packs();
        form
    }

    fn with_config(cfg: Config, status: Status) -> Form {
        let tr = Translator::new(&cfg.common.language);
        Form {
            cfg,
            tab: Tab::Common,
            auto_layouts: true,
            rows: Vec::new(),
            ignored_text: String::new(),
            status,
            tr,
            languages: i18n::available(),
            packs: Discovered::default(),
            installed: Vec::new(),
            literary_checked: Vec::new(),
        }
    }

    /// Reads the manifests of the language packs and the installed layouts.
    pub fn load_packs(&mut self) {
        self.packs = pack::discover();
        self.installed = layout::enumerate();
        tracing::debug!(
            "packs: {} literary, {} programming, issues {:?}; layouts {:?}",
            self.packs.literary.len(),
            self.packs.programming.len(),
            self.packs.issues,
            self.installed.iter().map(|l| l.id.as_str()).collect::<Vec<_>>()
        );
        self.literary_checked =
            self.packs.literary.iter().map(|p| self.cfg.literary_language.is_enabled(&p.manifest.code)).collect();
    }

    /// The value of `[literary_language] enabled` for the check boxes: `None` (auto) when every found
    /// pack is checked; codes of packs that are not found now stay in the list.
    fn literary_enabled(&self) -> Option<Vec<String>> {
        let found: Vec<&str> = self.packs.literary.iter().map(|p| p.manifest.code.as_str()).collect();
        if found.is_empty() {
            return self.cfg.literary_language.enabled.clone();
        }
        let mut list: Vec<String> = found
            .iter()
            .zip(&self.literary_checked)
            .filter(|(_, checked)| **checked)
            .map(|(code, _)| code.to_string())
            .collect();
        let unknown: Vec<String> = match &self.cfg.literary_language.enabled {
            Some(saved) => saved.iter().filter(|c| !found.iter().any(|f| f.eq_ignore_ascii_case(c))).cloned().collect(),
            None => Vec::new(),
        };
        if list.len() == found.len() && unknown.is_empty() {
            return None;
        }
        list.extend(unknown);
        Some(list)
    }

    /// Which packs would be active with the current state of the form.
    pub fn pack_statuses(&self) -> (Vec<PackStatus>, Vec<PackStatus>) {
        let mut cfg = self.cfg.clone();
        cfg.literary_language.enabled = self.literary_enabled();
        (
            pack::evaluate(&self.packs.literary, &self.installed, &cfg),
            pack::evaluate(&self.packs.programming, &self.installed, &cfg),
        )
    }

    /// Does the selected mode have a pack to work with?
    pub fn mode_has_pack(&self) -> bool {
        let (literary, programming) = self.pack_statuses();
        match self.cfg.common.mode {
            Mode::Manual => true,
            Mode::AutoLiterary => literary.iter().any(|s| s.active),
            Mode::AutoProgramming => programming.iter().any(|s| s.active),
        }
    }

    pub fn set_status(&mut self, key: &'static str, args: &[(&'static str, String)]) {
        if key.contains("error") || key.contains("not_found") {
            tracing::warn!("{key} {args:?}");
        } else {
            tracing::info!("{key} {args:?}");
        }
        self.status = Status { key, args: args.to_vec() };
    }

    pub fn status_text(&self) -> String {
        let args: Vec<(&str, &str)> = self.status.args.iter().map(|(n, v)| (*n, v.as_str())).collect();
        self.tr.tf(self.status.key, &args)
    }

    /// Switches the texts of the window to the language selected in the config being edited.
    pub fn apply_language(&mut self) {
        self.tr = Translator::new(&self.cfg.common.language);
    }

    /// Fills the form state from `self.cfg` and the layouts installed in the system.
    pub fn load_form(&mut self) {
        let mut system: Vec<layout::Layout> = Vec::new();
        for l in layout::enumerate() {
            if !system.iter().any(|s| s.id.eq_ignore_ascii_case(&l.id)) {
                system.push(l);
            }
        }
        self.fill_rows(&system);
        self.ignored_text = self.cfg.troubleshooting.ignored_apps.join("\r\n");
    }

    fn fill_rows(&mut self, system: &[layout::Layout]) {
        let common = &self.cfg.common;
        self.auto_layouts = common.layouts.is_empty();
        let mut rows: Vec<LayoutRow> = Vec::new();
        if self.auto_layouts {
            for l in system {
                let excluded = common.exclude_layouts.iter().any(|e| e.eq_ignore_ascii_case(&l.id));
                rows.push(LayoutRow { id: l.id.clone(), name: l.name.clone(), enabled: !excluded, installed: true });
            }
        } else {
            for id in &common.layouts {
                let found = system.iter().find(|l| l.id.eq_ignore_ascii_case(id));
                rows.push(LayoutRow {
                    id: id.clone(),
                    name: found.map(|l| l.name.clone()).unwrap_or_default(),
                    enabled: true,
                    installed: found.is_some(),
                });
            }
            for l in system {
                if !rows.iter().any(|r| r.id.eq_ignore_ascii_case(&l.id)) {
                    rows.push(LayoutRow { id: l.id.clone(), name: l.name.clone(), enabled: false, installed: true });
                }
            }
        }
        self.rows = rows;
    }

    /// Copies the form state back to `self.cfg`.
    pub fn store_form(&mut self) {
        self.cfg.literary_language.enabled = self.literary_enabled();
        let common = &mut self.cfg.common;
        if self.auto_layouts {
            common.layouts = Vec::new();
            common.exclude_layouts = self.rows.iter().filter(|r| !r.enabled).map(|r| r.id.clone()).collect();
        } else {
            common.layouts = self.rows.iter().filter(|r| r.enabled).map(|r| r.id.clone()).collect();
            common.exclude_layouts = Vec::new();
        }
        self.cfg.troubleshooting.ignored_apps = parse_ignored(&self.ignored_text);
        self.cfg.troubleshooting.key_delay_ms = self.cfg.troubleshooting.key_delay_ms.min(MAX_KEY_DELAY);
    }

    pub fn hotkey(&self, field: HotkeyField) -> Option<Hotkey> {
        let h = &self.cfg.hotkeys;
        match field {
            HotkeyField::ConvertWord => Some(h.convert_word),
            HotkeyField::ConvertSelection => h.convert_selection,
            HotkeyField::InvertCase => h.invert_case,
            HotkeyField::ToggleAutoswitch => h.toggle_autoswitch,
        }
    }

    pub fn set_hotkey(&mut self, field: HotkeyField, hotkey: Option<Hotkey>) {
        let h = &mut self.cfg.hotkeys;
        match field {
            HotkeyField::ConvertWord => h.convert_word = hotkey.unwrap_or_default(),
            HotkeyField::ConvertSelection => h.convert_selection = hotkey,
            HotkeyField::InvertCase => h.invert_case = hotkey,
            HotkeyField::ToggleAutoswitch => h.toggle_autoswitch = hotkey,
        }
    }

    /// Two actions must not share a hotkey.
    pub fn duplicate_hotkey(&self) -> Option<Hotkey> {
        let all: Vec<Hotkey> = HotkeyField::ALL.iter().filter_map(|f| self.hotkey(*f)).collect();
        all.iter().enumerate().find(|(i, h)| all[..*i].contains(h)).map(|(_, h)| *h)
    }

    pub fn save(&mut self) {
        self.store_form();
        if let Some(hotkey) = self.duplicate_hotkey() {
            self.set_status("status.duplicate_hotkey", &[("hotkey", hotkey.to_string())]);
            return;
        }
        if !self.auto_layouts && self.cfg.common.layouts.is_empty() {
            self.set_status("status.select_layout", &[]);
            return;
        }
        if let Err(e) = self.cfg.save() {
            self.set_status("status.save_error", &[("error", e.to_string())]);
            return;
        }
        self.set_status("status.saved", &[]);
        match daemon_exe() {
            Some(exe) if exe.exists() => {
                if let Err(e) = autostart::set(self.cfg.common.autostart, &exe) {
                    self.set_status("status.autostart_error", &[("error", e)]);
                }
            }
            _ if self.cfg.common.autostart => self.set_status("status.daemon_not_found", &[]),
            _ => {}
        }
    }

    pub fn reload(&mut self) {
        match Config::load_from(&Config::path()) {
            Ok(cfg) => {
                self.cfg = cfg;
                self.load_form();
                self.load_packs();
                self.apply_language();
                self.set_status("status.reloaded", &[]);
            }
            Err(e) => self.set_status("status.reload_error", &[("error", e)]),
        }
    }

    /// Moves the layout row `from` to `to` (the order of the manual list).
    pub fn move_row(&mut self, from: usize, to: usize) {
        if from < self.rows.len() && to < self.rows.len() {
            self.rows.swap(from, to);
        }
    }

    /// The name of the selected language of the program (its code if the file is not found).
    pub fn language_index(&self) -> Option<usize> {
        self.languages.iter().position(|l| l.code.eq_ignore_ascii_case(&self.cfg.common.language))
    }
}

/// The ignored applications: one per line (or separated by commas).
pub fn parse_ignored(text: &str) -> Vec<String> {
    text.split(['\n', '\r', ',']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Form {
        Form::with_config(Config::default(), Status { key: "status.saved", args: Vec::new() })
    }

    fn layout(id: &str) -> layout::Layout {
        layout::Layout { hkl: 0, id: id.into(), name: format!("{id} name") }
    }

    #[test]
    fn ignored_applications_are_split_by_lines_and_commas() {
        assert_eq!(parse_ignored("game.exe\r\n\r\n  other.exe , third.exe\n"), ["game.exe", "other.exe", "third.exe"]);
        assert!(parse_ignored(" \r\n ").is_empty());
    }

    #[test]
    fn duplicate_hotkeys_are_found() {
        let mut f = form();
        assert_eq!(f.duplicate_hotkey(), None);
        let word = f.hotkey(HotkeyField::ConvertWord);
        f.set_hotkey(HotkeyField::ToggleAutoswitch, word);
        assert_eq!(f.duplicate_hotkey(), word);
    }

    #[test]
    fn the_word_hotkey_cannot_be_cleared() {
        let mut f = form();
        f.set_hotkey(HotkeyField::ConvertWord, None);
        assert_eq!(f.hotkey(HotkeyField::ConvertWord), Some(Hotkey::default()));
        assert!(!HotkeyField::ConvertWord.optional() && HotkeyField::InvertCase.optional());
    }

    #[test]
    fn layouts_round_trip_through_the_form() {
        let system = [layout("en-US"), layout("ru-RU"), layout("uk-UA")];
        // all layouts but one
        let mut f = form();
        f.cfg.common.exclude_layouts = vec!["ru-RU".into()];
        f.fill_rows(&system);
        assert!(f.auto_layouts);
        assert_eq!(f.rows.iter().filter(|r| r.enabled).count(), 2);
        f.store_form();
        assert_eq!(f.cfg.common.exclude_layouts, ["ru-RU"]);
        // a manual list keeps its order, and the order can be changed
        f.cfg.common.layouts = vec!["uk-UA".into(), "en-US".into()];
        f.fill_rows(&system);
        assert!(!f.auto_layouts);
        assert_eq!(f.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["uk-UA", "en-US", "ru-RU"]);
        f.move_row(0, 1);
        f.store_form();
        assert_eq!(f.cfg.common.layouts, ["en-US", "uk-UA"]);
    }

    #[test]
    fn the_key_delay_is_limited() {
        let mut f = form();
        f.cfg.troubleshooting.key_delay_ms = 5000;
        f.store_form();
        assert_eq!(f.cfg.troubleshooting.key_delay_ms, MAX_KEY_DELAY);
    }
}

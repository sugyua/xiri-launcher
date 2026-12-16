//! The user's choices, saved between runs by the shell.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use xiri_launcher_core::PackageKind;

use crate::i18n::t;
use crate::theme::ThemeChoice;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    #[default]
    Grid,
    Table,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filter {
    #[default]
    All,
    // These three no longer appear in the toolbar but must remain deserializable from old settings.
    Installed,
    Updates,
    NotInstalled,
    /// Apps the user chose to hide from the other lists.
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortKey {
    /// Suite order: classic apps, then new. Settings saved with the removed "Inspired by" sort load as this.
    #[default]
    #[serde(alias = "InspiredBy")]
    Suite,
    Name,
    Status,
    /// Installed version.
    Installed,
    /// Latest released version.
    Latest,
    /// Release date.
    Released,
    /// How often the app has been opened from here, most first.
    Frequent,
}

impl SortKey {
    /// The direction a first click sorts in: newest and highest first for dates and versions,
    /// A to Z for text.
    pub fn starts_descending(self) -> bool {
        matches!(self, Self::Installed | Self::Latest | Self::Released | Self::Frequent)
    }
}

/// How often to look for updates in the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckEvery {
    Hour,
    FourHours,
    Day,
    Never,
}

impl CheckEvery {
    /// The choices offered. `FourHours` and `Day` are kept so saved settings still load; they now
    /// mean "automatically" too.
    pub const ALL: [Self; 2] = [Self::Hour, Self::Never];

    pub fn label(self) -> String {
        match self {
            Self::Hour | Self::FourHours | Self::Day => t("Automatically").to_string(),
            Self::Never => t("Only when I ask").to_string(),
        }
    }

    /// How often to look. Checks ask ArtCraft's release feed (one cheap request; GitHub only as a
    /// fallback), so automatic checks run every five minutes.
    pub fn seconds(self) -> Option<i64> {
        match self {
            Self::Hour | Self::FourHours | Self::Day => Some(5 * 60),
            Self::Never => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub install_locations: xiri_launcher_core::protocol::InstallLocations,
    pub view: ViewMode,
    pub filter: Filter,
    pub sort: SortKey,
    pub sort_descending: bool,
    pub theme: ThemeChoice,
    /// Interface language: `auto` (follow the system) or a language code from the registry
    /// (`en`, `ru`, `zh-CN`, `de`, `fr`, `pt-BR`, `pl`).
    pub language: String,
    /// Existing Destinia installation selected explicitly by the user.
    pub destinia_folder: Option<String>,
    /// Closing the window keeps the launcher in the tray (menu bar) instead of quitting.
    pub close_to_tray: bool,
    /// macOS: showing the window brings it to the current desktop (Space) instead of switching to
    /// the desktop it was on.
    pub show_on_current_desktop: bool,
    pub check_every: CheckEvery,
    /// Automatically download and install updates when found.
    #[serde(default)]
    pub auto_update: bool,
    /// Show a system notification when an installed app has an update.
    pub notify: bool,
    pub prereleases: bool,
    /// Linux: the package format to prefer for new installs (empty: the system's own).
    pub preferred_kinds: Vec<PackageKind>,
    /// Announcements and alerts from the release feed the user dismissed (by notice id).
    pub dismissed_notices: std::collections::BTreeSet<String>,
    /// Updates already announced, so each version is announced once: app id → version.
    pub notified: BTreeMap<String, String>,
    /// Unix seconds of the last finished check.
    pub last_check: Option<i64>,
    /// Catalog ids of apps hidden from the main lists (`photocraft`, …).
    pub hidden: std::collections::BTreeSet<String>,
    /// How many times each app was opened from the launcher (catalog id → count), for "Frequently used".
    pub launches: BTreeMap<String, u32>,
}

impl Settings {
    /// Machine-readable code for "follow the system language".
    pub const LANGUAGE_AUTO: &'static str = "auto";

    /// Clear saved catalog filters whose controls were removed from the toolbar.
    pub fn migrate(&mut self) {
        if !matches!(self.filter, Filter::All | Filter::Hidden) {
            self.filter = Filter::All;
        }
    }

    /// Display name for a language `code`: a language's name in itself, from the registry
    /// ([`LANGUAGES`](crate::i18n::LANGUAGES)). A language needing a CJK font is named in English,
    /// with its own name added only while `installed` — the CJK face in the current font stack — is
    /// that language (no other face draws it); "Auto" for `auto` and unknown codes, like
    /// [`Lang::from_pref`](crate::i18n::Lang::from_pref).
    pub fn language_label(code: &str, installed: Option<crate::i18n::Lang>) -> String {
        match crate::i18n::Lang::from_code(code) {
            Some(lang) if lang.needs_cjk_font() && installed == Some(lang) => format!("{} ({})", lang.english_name(), lang.name()),
            Some(lang) if lang.needs_cjk_font() => lang.english_name().to_string(),
            Some(lang) => lang.name().to_string(),
            None => t("Auto").to_string(),
        }
    }
}

/// Whether this process is running inside a Flatpak container sandbox.
pub fn is_flatpak_sandbox() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("FLATPAK_ID").is_some() || std::path::Path::new("/.flatpak-info").exists()
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// Whether this process was launched from an AppImage.
pub fn is_appimage() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("APPIMAGE").is_some()
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// Default package kinds preferred on Linux based on how the launcher itself was installed.
pub fn default_preferred_kinds() -> Vec<PackageKind> {
    if is_flatpak_sandbox() {
        vec![PackageKind::Flatpak]
    } else if is_appimage() {
        vec![PackageKind::AppImage]
    } else {
        Vec::new()
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            install_locations: Default::default(),
            view: ViewMode::Grid,
            filter: Filter::All,
            sort: SortKey::Suite,
            sort_descending: false,
            theme: ThemeChoice::System,
            language: "auto".to_string(),
            destinia_folder: None,
            close_to_tray: true,
            show_on_current_desktop: true,
            check_every: CheckEvery::Hour,
            auto_update: false,
            notify: true,
            prereleases: false,
            preferred_kinds: default_preferred_kinds(),
            dismissed_notices: std::collections::BTreeSet::new(),
            notified: BTreeMap::new(),
            last_check: None,
            hidden: std::collections::BTreeSet::new(),
            launches: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn defaults_are_the_first_run_choices() {
        let s = Settings::default();
        assert_eq!(s.view, ViewMode::Grid);
        assert_eq!(s.filter, Filter::All);
        assert_eq!(s.sort, SortKey::Suite);
        assert!(!s.sort_descending);
        assert_eq!(s.theme, ThemeChoice::System);
        assert_eq!(s.language, Settings::LANGUAGE_AUTO);
        assert_eq!(s.destinia_folder, None);
        assert!(s.close_to_tray && s.show_on_current_desktop && s.notify);
        assert_eq!(s.check_every, CheckEvery::Hour);
        assert!(!s.auto_update && !s.prereleases);
        assert_eq!(s.preferred_kinds, default_preferred_kinds());
        assert!(s.dismissed_notices.is_empty() && s.notified.is_empty() && s.hidden.is_empty() && s.launches.is_empty());
        assert_eq!(s.last_check, None);
        assert_eq!(ViewMode::default(), ViewMode::Grid);
        assert_eq!(Filter::default(), Filter::All);
        assert_eq!(SortKey::default(), SortKey::Suite);
    }

    #[test]
    fn migrate_clears_only_the_removed_toolbar_filters() {
        for removed in [Filter::Installed, Filter::Updates, Filter::NotInstalled] {
            let mut s = Settings { filter: removed, notify: false, ..Settings::default() };
            s.hidden.insert("photocraft".to_string());
            s.migrate();
            assert_eq!(s.filter, Filter::All);
            // Nothing else is touched.
            assert!(!s.notify);
            assert!(s.hidden.contains("photocraft"));
        }
        for kept in [Filter::All, Filter::Hidden] {
            let mut s = Settings { filter: kept, ..Settings::default() };
            s.migrate();
            assert_eq!(s.filter, kept);
        }
    }

    #[test]
    fn a_first_click_sorts_newest_and_highest_first() {
        for key in [SortKey::Installed, SortKey::Latest, SortKey::Released, SortKey::Frequent] {
            assert!(key.starts_descending(), "{key:?}");
        }
        for key in [SortKey::Suite, SortKey::Name, SortKey::Status] {
            assert!(!key.starts_descending(), "{key:?}");
        }
    }

    #[test]
    fn old_check_intervals_now_mean_automatically() {
        assert_eq!(CheckEvery::ALL, [CheckEvery::Hour, CheckEvery::Never]);
        for every in [CheckEvery::Hour, CheckEvery::FourHours, CheckEvery::Day] {
            assert_eq!(every.seconds(), Some(5 * 60));
            assert_eq!(every.label(), CheckEvery::Hour.label());
        }
        assert_eq!(CheckEvery::Never.seconds(), None);
        assert_ne!(CheckEvery::Never.label(), CheckEvery::Hour.label());
    }

    #[test]
    fn values_saved_by_old_versions_still_load() {
        // The removed toolbar filters and check intervals stay deserializable, and the removed
        // "Inspired by" sort loads as the suite order.
        for (saved, filter) in [
            ("\"All\"", Filter::All),
            ("\"Installed\"", Filter::Installed),
            ("\"Updates\"", Filter::Updates),
            ("\"NotInstalled\"", Filter::NotInstalled),
            ("\"Hidden\"", Filter::Hidden),
        ] {
            assert_eq!(serde_json::from_str::<Filter>(saved).ok(), Some(filter), "{saved}");
        }
        assert_eq!(serde_json::from_str::<SortKey>("\"InspiredBy\"").ok(), Some(SortKey::Suite));
        assert_eq!(serde_json::from_str::<CheckEvery>("\"FourHours\"").ok(), Some(CheckEvery::FourHours));
        assert_eq!(serde_json::from_str::<CheckEvery>("\"Day\"").ok(), Some(CheckEvery::Day));
        assert_eq!(serde_json::from_str::<ViewMode>("\"Table\"").ok(), Some(ViewMode::Table));
    }

    #[test]
    fn a_partial_settings_file_fills_the_rest_with_defaults() {
        assert_eq!(serde_json::from_str::<Settings>("{}").ok(), Some(Settings::default()));
        let loaded = serde_json::from_str::<Settings>(r#"{"notify":false,"filter":"Hidden","sort":"InspiredBy"}"#).ok();
        let expected = Settings { notify: false, filter: Filter::Hidden, ..Settings::default() };
        assert_eq!(loaded, Some(expected));
        // A field from a newer version does not stop the rest from loading.
        let loaded = serde_json::from_str::<Settings>(r#"{"from_the_future":123,"notify":false}"#).ok();
        assert_eq!(loaded.map(|s| s.notify), Some(false));
    }

    #[test]
    fn settings_round_trip_through_json() {
        let mut s = Settings {
            view: ViewMode::Table,
            filter: Filter::Hidden,
            sort: SortKey::Frequent,
            sort_descending: true,
            language: "pt-BR".to_string(),
            destinia_folder: Some("D:/Jogos/Destinia".to_string()),
            close_to_tray: false,
            show_on_current_desktop: false,
            check_every: CheckEvery::Never,
            auto_update: true,
            notify: false,
            prereleases: true,
            preferred_kinds: vec![PackageKind::Flatpak, PackageKind::AppImage],
            last_check: Some(1_791_500_000),
            ..Settings::default()
        };
        s.dismissed_notices.insert("aviso-1".to_string());
        s.notified.insert("destinia".to_string(), "0.5.7".to_string());
        s.hidden.insert("photocraft".to_string());
        s.launches.insert("destinia".to_string(), 7);
        let saved = serde_json::to_string(&s).ok();
        assert_eq!(saved.as_deref().and_then(|text| serde_json::from_str::<Settings>(text).ok()), Some(s));
    }

    #[test]
    fn a_language_is_named_in_itself() {
        assert_eq!(Settings::language_label("en", None), "English");
        assert_eq!(Settings::language_label("pt-BR", None), "Português (Brasil)");
        // Codes match case-insensitively, as the registry resolves them.
        assert_eq!(Settings::language_label("PT-br", None), "Português (Brasil)");
        // "auto" and an unknown code share the Auto label (translated, so only equality is pinned).
        assert_eq!(Settings::language_label(Settings::LANGUAGE_AUTO, None), Settings::language_label("xx", None));
        assert_ne!(Settings::language_label(Settings::LANGUAGE_AUTO, None), "English");
    }

    #[test]
    fn a_cjk_language_is_named_in_english_until_its_font_is_installed() {
        assert_eq!(Settings::language_label("ja", None), "Japanese");
        assert_eq!(Settings::language_label("ja", Some(Lang::JA)), "Japanese (日本語)");
        // Another CJK face being installed does not draw this language's name.
        assert_eq!(Settings::language_label("ja", Some(Lang::ZH_CN)), "Japanese");
        assert_eq!(Settings::language_label("zh-CN", None), "Simplified Chinese");
        assert_eq!(Settings::language_label("zh-CN", Some(Lang::ZH_CN)), "Simplified Chinese (简体中文)");
        // A language that needs no CJK font is unaffected by the installed face.
        assert_eq!(Settings::language_label("de", Some(Lang::JA)), "Deutsch");
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn flatpak_and_appimage_are_linux_only() {
        assert!(!is_flatpak_sandbox());
        assert!(!is_appimage());
        assert!(default_preferred_kinds().is_empty());
    }
}

//! The tray (menu bar) icon: show the window, check for updates, quit.

use xiri_launcher_ui_egui::i18n;

use std::sync::mpsc::{Receiver, Sender, channel};

use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, PartialEq, Eq)]
pub enum TrayAction {
    Toggle,
    Show,
    Check,
    Open(&'static str),
    Quit,
}

/// Where the menu's "All releases" item goes.
const RELEASES_URL: &str = "https://github.com/sugyua/xiri-launcher/releases";

/// The action a menu item asks for, by its id; `None` for an id that is none of ours (a
/// separator, or a menu rebuilt since the handler was registered), which the handler ignores
/// without waking the UI. The named items win over `links`, and the first link wins over a
/// later one with the same id, so a duplicated id can never open the wrong page.
fn menu_action<T: PartialEq>(id: &T, show: &T, check: &T, quit: &T, releases: &T, links: &[(T, &'static str)]) -> Option<TrayAction> {
    if id == show {
        Some(TrayAction::Show)
    } else if id == check {
        Some(TrayAction::Check)
    } else if id == quit {
        Some(TrayAction::Quit)
    } else if id == releases {
        Some(TrayAction::Open(RELEASES_URL))
    } else {
        links.iter().find(|(link, _)| link == id).map(|(_, url)| TrayAction::Open(url))
    }
}

pub struct Tray {
    icon: TrayIcon,
    show: MenuId,
    check: MenuId,
    quit: MenuId,
    rx: Receiver<TrayAction>,
    tooltip: String,
    language: String,
    labels: Vec<(MenuItem, &'static str)>,
}

fn load_icon() -> Result<tray_icon::Icon, String> {
    // The ArtCraft "A" mark (an ArtCraft trademark, not MIT/Apache: docs/brand/LICENSE-brand.txt).
    // macOS tints the black mark to the menu bar's colours as a template image; elsewhere the
    // blue mark is shown as supplied.
    let bytes: &[u8] = include_bytes!("../../../assets/xiri/mark.png");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?.into_rgba8();
    let (w, h) = img.dimensions();
    tray_icon::Icon::from_rgba(img.into_raw(), w, h).map_err(|e| e.to_string())
}

/// Names the icon for Linux and the BSDs. tray-icon's default id is "<pid>-<n>" and the title is
/// empty, and StatusNotifierItem hosts (KDE, GNOME's AppIndicator extension) fall back to the id
/// when there is no title, so the tray showed a number like "61965-1" instead of the app name.
/// Windows and macOS keep tray-icon's defaults: there the title is drawn next to the icon (macOS)
/// or unsupported (Windows), and the id never reaches the user.
fn identity(builder: TrayIconBuilder) -> TrayIconBuilder {
    if cfg!(any(target_os = "macos", target_os = "windows")) { builder } else { builder.with_id("xiri-launcher").with_title("Xiri Launcher") }
}

/// The tray tooltip: the app name alone, or with how many updates are waiting.
fn tooltip(count: usize, lang: i18n::Lang) -> String {
    if count == 0 {
        "Xiri Launcher".to_string()
    } else {
        i18n::trn(lang, count as u64, "Xiri Launcher · {n} update available", "Xiri Launcher · {n} updates available")
    }
}

impl Tray {
    /// Creates the tray icon. `wake` repaints the UI so it sees the action, even when hidden.
    /// `on_quit` runs when Quit is picked, before the UI can see it: the UI may never get to.
    pub fn new(wake: impl Fn() + Send + Sync + Clone + 'static, on_quit: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let show = MenuItem::new(i18n::t("Show Xiri Launcher"), true, None);
        let check = MenuItem::new(i18n::t("Check for Updates"), true, None);
        use xiri_launcher_core::catalog::{GITHUB_URL, WEBSITE_URL};
        let website = MenuItem::new(i18n::t("GitHub"), true, None);
        let github = MenuItem::new(i18n::t("Xiri Launcher"), true, None);
        let discord = MenuItem::new(i18n::t("All releases"), true, None);
        let quit = MenuItem::new(i18n::t("Quit Xiri Launcher"), true, None);
        let menu = Menu::new();
        menu.append_items(&[&show, &check, &PredefinedMenuItem::separator(), &website, &github, &discord, &PredefinedMenuItem::separator(), &quit])
            .map_err(|e| e.to_string())?;
        let links = [(website.id().clone(), WEBSITE_URL), (github.id().clone(), GITHUB_URL)];
        let discord_id = discord.id().clone();
        let icon = identity(TrayIconBuilder::new())
            .with_menu(Box::new(menu))
            .with_icon(load_icon()?)
            .with_icon_as_template(false)
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_tooltip("Xiri Launcher")
            .build()
            .map_err(|e| e.to_string())?;
        let (tx, rx): (Sender<TrayAction>, Receiver<TrayAction>) = channel();
        let (show_id, check_id, quit_id) = (show.id().clone(), check.id().clone(), quit.id().clone());
        {
            let tx = tx.clone();
            let wake = wake.clone();
            let ids = (show_id.clone(), check_id.clone(), quit_id.clone(), discord_id);
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                let Some(action) = menu_action(&e.id, &ids.0, &ids.1, &ids.2, &ids.3, &links) else { return };
                if matches!(action, TrayAction::Quit) {
                    on_quit();
                }
                let _ = tx.send(action);
                wake();
            }));
        }
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = tx.send(TrayAction::Toggle);
                wake();
            }
        }));
        let labels = vec![
            (show, "Show Xiri Launcher"),
            (check, "Check for Updates"),
            (website, "GitHub"),
            (github, "Xiri Launcher"),
            (discord, "All releases"),
            (quit, "Quit Xiri Launcher"),
        ];
        Ok(Self { icon, show: show_id, check: check_id, quit: quit_id, rx, tooltip: String::new(), language: String::new(), labels })
    }

    pub fn actions(&self) -> Vec<TrayAction> {
        self.rx.try_iter().collect()
    }

    pub fn set_updates(&mut self, count: usize) {
        let lang = i18n::current();
        if self.language != lang.code() {
            for (item, source) in &self.labels {
                item.set_text(i18n::tr(lang, source));
            }
            self.language = lang.code().to_string();
        }
        let tip = tooltip(count, lang);
        if tip != self.tooltip {
            let _ = self.icon.set_tooltip(Some(&tip));
            self.tooltip = tip;
        }
    }

    #[allow(dead_code)]
    pub fn ids(&self) -> (&MenuId, &MenuId, &MenuId) {
        (&self.show, &self.check, &self.quit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_tray_has_a_stable_id_not_the_process_id() {
        let id = identity(TrayIconBuilder::new()).id().clone();
        let pid = std::process::id().to_string();
        if cfg!(any(target_os = "macos", target_os = "windows")) {
            // Left as tray-icon picks it there: "<pid>-<n>".
            assert!(id.as_ref().starts_with(&pid), "{id:?}");
        } else {
            assert_eq!(id.as_ref(), "xiri-launcher");
        }
    }

    #[test]
    fn the_bundled_tray_icon_decodes() {
        // The mark is compiled in, so this only fails if the asset or its format breaks.
        assert!(load_icon().is_ok());
        assert!(load_icon().is_ok(), "loading it again works too");
    }

    #[test]
    fn the_tooltip_names_the_app_and_counts_waiting_updates() {
        let lang = i18n::current();
        assert_eq!(tooltip(0, lang), "Xiri Launcher");
        let one = tooltip(1, lang);
        let two = tooltip(2, lang);
        assert!(one.contains('1'), "{one}");
        assert!(two.contains('2'), "{two}");
        assert_ne!(one, two, "singular and plural read differently");
        assert!(tooltip(10, lang).contains("10"));
    }

    #[test]
    fn the_tooltip_reads_exactly_in_each_plural_system() {
        // Named languages, not the current one: the tray is drawn in whatever language the
        // user picked, and a broken catalog row or plural rule must fail here, not on screen.
        assert_eq!(tooltip(0, i18n::Lang::PT_BR), "Xiri Launcher", "no updates, no count, in any language");
        assert_eq!(tooltip(1, i18n::Lang::EN), "Xiri Launcher · 1 update available");
        assert_eq!(tooltip(2, i18n::Lang::EN), "Xiri Launcher · 2 updates available");
        assert_eq!(tooltip(1, i18n::Lang::PT_BR), "Xiri Launcher · 1 atualização disponível");
        assert_eq!(tooltip(2, i18n::Lang::PT_BR), "Xiri Launcher · 2 atualizações disponíveis");
        // Russian has three forms: one (but not 11), few, many.
        assert_eq!(tooltip(1, i18n::Lang::RU), "Xiri Launcher · 1 обновление");
        assert_eq!(tooltip(21, i18n::Lang::RU), "Xiri Launcher · 21 обновление");
        assert_eq!(tooltip(2, i18n::Lang::RU), "Xiri Launcher · 2 обновления");
        assert_eq!(tooltip(5, i18n::Lang::RU), "Xiri Launcher · 5 обновлений");
        assert_eq!(tooltip(11, i18n::Lang::RU), "Xiri Launcher · 11 обновлений");
        // Japanese does not inflect for number: one form, only the count changes.
        assert_eq!(tooltip(1, i18n::Lang::JA), "Xiri Launcher · 1 件の更新があります");
        assert_eq!(tooltip(3, i18n::Lang::JA), "Xiri Launcher · 3 件の更新があります");
    }

    #[test]
    fn every_menu_item_maps_to_its_own_action() {
        let links = [("website", "https://example.invalid/site"), ("github", "https://example.invalid/repo")];
        let act = |id: &str| menu_action(&id, &"show", &"check", &"quit", &"releases", &links);
        assert_eq!(act("show"), Some(TrayAction::Show));
        assert_eq!(act("check"), Some(TrayAction::Check));
        assert_eq!(act("quit"), Some(TrayAction::Quit));
        assert_eq!(act("releases"), Some(TrayAction::Open(RELEASES_URL)));
        assert_eq!(act("website"), Some(TrayAction::Open("https://example.invalid/site")));
        assert_eq!(act("github"), Some(TrayAction::Open("https://example.invalid/repo")));
        // An id that is none of ours asks for nothing: no action, no wake-up.
        assert_eq!(act("separator"), None);
        assert_eq!(act(""), None);
    }

    #[test]
    fn a_duplicated_menu_id_never_opens_the_wrong_page() {
        // The named items are checked before the links, so even if a link somehow carried
        // Quit's id, picking it would quit rather than open a page.
        let links = [("quit", "https://example.invalid/quit"), ("site", "https://example.invalid/first"), ("site", "https://example.invalid/second")];
        assert_eq!(menu_action(&"quit", &"show", &"check", &"quit", &"releases", &links), Some(TrayAction::Quit));
        // And between two links with one id, the first registered wins.
        assert_eq!(menu_action(&"site", &"show", &"check", &"quit", &"releases", &links), Some(TrayAction::Open("https://example.invalid/first")));
    }
}

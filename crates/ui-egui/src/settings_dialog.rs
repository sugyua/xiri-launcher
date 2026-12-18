//! The Settings dialog: a large card in the shape of the app page (see `sheet.rs`), with the
//! groups of settings in boxes, two columns once the window is wide enough.

use egui::{RichText, Ui, vec2};
use xiri_launcher_core::{Os, PackageKind};

use crate::app::{Host, LauncherUi};
use crate::i18n::fmt;
use crate::settings::{CheckEvery, Settings};
use crate::sheet;
use crate::theme::{self, ThemeChoice, Tokens};
use crate::widgets::{self, Cell, Kind};

/// A label with its control at the right; the control drops under the label when they don't fit.
fn row(ui: &mut Ui, label: &str, control_width: f32, add: &mut dyn FnMut(&mut Ui)) {
    let t = Tokens::get(ui.ctx());
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label_width = ui.painter().layout_no_wrap(label.to_string(), font, t.ink).size().x;
    if label_width + control_width + ui.spacing().item_spacing.x > ui.available_width() {
        ui.label(label);
        add(ui);
    } else {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| add(ui));
        });
    }
}

fn note(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(text).size(12.0).color(t.muted));
}

impl LauncherUi {
    pub(crate) fn settings_dialog(&mut self, ui: &mut Ui, host: &mut dyn Host) -> bool {
        let t = Tokens::get(ui.ctx());
        let size = sheet::size(ui.ctx(), vec2(1000.0, 820.0));
        ui.set_width(size.x);
        ui.set_max_height(size.y);
        let hero_h =
            sheet::hero(ui, Some(crate::icons::artcraft_mark()), tl!("Settings"), &format!("Xiri Launcher {}", env!("CARGO_PKG_VERSION")), |_| {});

        let quit_width = widgets::button_width(ui, tl!("Quit Xiri Launcher"), 0.0);
        let done_width = widgets::button_width(ui, tl!("Done"), 90.0);
        let stack_actions = self.caps.manage_apps && quit_width + done_width + ui.spacing().item_spacing.x + 48.0 > size.x;
        let footer_h = if stack_actions { 2.0 * theme::CONTROL_H + ui.spacing().item_spacing.y } else { theme::CONTROL_H } + 32.0;
        let body_h = (size.y - hero_h - footer_h - 2.0).max(0.0);

        let wide = size.x >= theme::DIALOG_COLUMNS_FROM;
        let saved = sheet::accent_scroll(ui, &t, t.accent);
        egui::ScrollArea::vertical().id_salt("settings-body").max_height(body_h).auto_shrink([false, true]).show(ui, |ui| {
            *ui.visuals_mut() = saved;
            egui::Frame::new().inner_margin(egui::Margin::same(theme::PAD as i8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.settings_contents(ui, host, wide);
            });
        });

        let rule_y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), rule_y, t.hairline());
        let mut close = false;
        egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::PAD as i8, 16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let quit = |ui: &mut Ui, host: &mut dyn Host| {
                if self.caps.manage_apps && widgets::button(ui, tl!("Quit Xiri Launcher"), Kind::Secondary, 0.0).clicked() {
                    host.quit();
                }
            };
            if stack_actions {
                quit(ui, host);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = widgets::button(ui, tl!("Done"), Kind::Primary, 90.0).clicked();
                });
            } else {
                ui.horizontal(|ui| {
                    quit(ui, host);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = widgets::button(ui, tl!("Done"), Kind::Primary, 90.0).clicked();
                    });
                });
            }
        });
        close
    }

    fn settings_contents(&mut self, ui: &mut Ui, host: &mut dyn Host, wide: bool) {
        // The columns are drawn from two closures that both need `self` and `host`: the pieces
        // are drawn one after the other, through a cell, never at the same time (were they ever,
        // the second would be skipped rather than panic).
        let state = std::cell::RefCell::new((&mut *self, host));
        sheet::columns(
            ui,
            wide,
            theme::COLUMN_GAP,
            |ui| {
                let Ok(mut state) = state.try_borrow_mut() else { return };
                let (this, _) = &mut *state;
                this.settings_language(ui);
                this.settings_updates(ui);
                this.settings_appearance(ui);
            },
            |ui| {
                let Ok(mut state) = state.try_borrow_mut() else { return };
                let (this, host) = &mut *state;
                this.settings_install(ui, &mut **host);
                this.settings_background(ui, &mut **host);
                this.settings_community(ui);
            },
        );
    }

    fn settings_language(&mut self, ui: &mut Ui) {
        let t = Tokens::get(ui.ctx());
        let mut lang_code = self.settings.language.clone();
        let installed = self.cjk_font;
        sheet::panel(ui, tl!("Language"), |ui| {
            let width = ui.available_width();
            egui::ComboBox::from_id_salt("language").selected_text(Settings::language_label(&lang_code, installed)).width(width).show_ui(ui, |ui| {
                ui.selectable_value(&mut lang_code, Settings::LANGUAGE_AUTO.to_string(), tl!("Auto"));
                for lang in crate::i18n::Lang::all() {
                    ui.selectable_value(&mut lang_code, lang.code().to_string(), Settings::language_label(lang.code(), installed));
                }
            });
        });
        if lang_code != self.settings.language {
            self.settings.language = lang_code;
            crate::i18n::set_current(crate::app::effective_lang(&self.settings.language));
        }
        let pref = crate::i18n::Lang::from_pref(&self.settings.language);
        if pref.needs_cjk_font() && !theme::cjk_font_available(pref) {
            // In English on purpose: the language asked for can't be drawn.
            let text = "No font for this language was found on this system, so the interface stays in English. \
                        Installing one (for example Noto Sans CJK) and restarting fixes it.";
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(t.warn)).wrap());
            ui.add_space(14.0);
        }
    }

    fn settings_updates(&mut self, ui: &mut Ui) {
        sheet::panel(ui, tl!("Updates"), |ui| {
            let mut every = self.settings.check_every;
            row(ui, tl!("Check for updates"), 150.0, &mut |ui| {
                egui::ComboBox::from_id_salt("every").selected_text(every.label()).width(150.0).show_ui(ui, |ui| {
                    for e in CheckEvery::ALL {
                        ui.selectable_value(&mut every, e, e.label());
                    }
                });
            });
            self.settings.check_every = every;
            if self.caps.manage_apps
                && ui.checkbox(&mut self.settings.auto_update, tl!("Automatically download and install updates")).changed()
                && self.settings.auto_update
            {
                self.trigger_auto_updates();
            }
            ui.checkbox(&mut self.settings.notify, tl!("Notify me when an installed app has an update"));
            if !self.dynamic_catalog {
                ui.checkbox(&mut self.settings.prereleases, tl!("Include pre-releases (betas and release candidates)"));
            }
        });
    }

    /// Where apps go and in what format, for the desktop builds that manage installs.
    fn settings_install(&mut self, ui: &mut Ui, host: &mut dyn Host) {
        if self.dynamic_catalog {
            sheet::panel(ui, tl!("Installing on Windows"), |ui| {
                ui.label(tl!("Xiri installs verified portable ZIP packages in your local application data folder."));
            });
            return;
        }
        if !self.caps.manage_apps {
            return;
        }
        sheet::panel(ui, tl!("Default install folder"), |ui| {
            if self.custom_install_folders() {
                let mut folder = self.settings.install_locations.root.clone().unwrap_or_default();
                Self::folder_field(ui, &mut folder, None, host);
                self.settings.install_locations.root = (!folder.is_empty()).then_some(folder);
                note(ui, tl!("New installs use this folder. Updates stay in their current location."));
                if self.platform.is_some_and(|p| p.os == Os::Linux) {
                    note(ui, tl!("On Linux, custom folders use AppImage format."));
                }
            } else {
                ui.label(tl!("The system manages install locations here."));
            }
        });

        if self.platform.is_some_and(|p| p.os == Os::Windows) {
            sheet::panel(ui, tl!("Installing on Windows"), |ui| {
                let mut choice = self
                    .settings
                    .preferred_kinds
                    .first()
                    .copied()
                    .filter(|kind| matches!(kind, PackageKind::Msi | PackageKind::PortableZip))
                    .or(Some(PackageKind::Msi));
                row(ui, tl!("Install new apps as"), 210.0, &mut |ui| {
                    let label = choice.map_or_else(|| crate::i18n::t(PackageKind::Msi.label()), |kind| crate::i18n::t(kind.label()));
                    egui::ComboBox::from_id_salt("windows-kind").selected_text(label).width(210.0).show_ui(ui, |ui| {
                        for kind in [PackageKind::Msi, PackageKind::PortableZip] {
                            ui.selectable_value(&mut choice, Some(kind), crate::i18n::t(kind.label()));
                        }
                    });
                });
                self.settings.preferred_kinds = choice.into_iter().collect();
                note(ui, tl!("Updates always use the format an app was installed with."));
            });
        }

        if self.platform.is_some_and(|p| p.os == Os::Linux) {
            sheet::panel(ui, tl!("Installing on Linux"), |ui| {
                let is_flatpak = crate::settings::is_flatpak_sandbox();
                let is_appimage = crate::settings::is_appimage();
                let default_kind = if is_flatpak {
                    Some(PackageKind::Flatpak)
                } else if is_appimage {
                    Some(PackageKind::AppImage)
                } else {
                    None
                };
                let mut choice = self.settings.preferred_kinds.first().copied().or(default_kind);
                row(ui, tl!("Install new apps as"), 210.0, &mut |ui| {
                    let default_label = match default_kind {
                        Some(k) => crate::i18n::t(k.label()),
                        None => tl!("System package (recommended)"),
                    };
                    let label = choice.map_or(default_label, |k| crate::i18n::t(k.label()));
                    egui::ComboBox::from_id_salt("kind").selected_text(label).width(210.0).show_ui(ui, |ui| {
                        if !is_flatpak && !is_appimage {
                            ui.selectable_value(&mut choice, None, tl!("System package (recommended)"));
                        }
                        for k in [PackageKind::Deb, PackageKind::Rpm, PackageKind::ArchPkg, PackageKind::Flatpak, PackageKind::AppImage] {
                            ui.selectable_value(&mut choice, Some(k), crate::i18n::t(k.label()));
                        }
                        // The tarball is unpacked and run inside the launcher's own sandbox, so it
                        // is only ever on offer there (as the fallback when the host has no Flatpak).
                        if is_flatpak {
                            ui.selectable_value(&mut choice, Some(PackageKind::TarGz), crate::i18n::t(PackageKind::TarGz.label()));
                        }
                    });
                });
                self.settings.preferred_kinds = choice.into_iter().collect();
                note(ui, tl!("Updates always use the format an app was installed with."));
            });
        }
    }

    fn settings_background(&mut self, ui: &mut Ui, host: &mut dyn Host) {
        // Nothing to show on a host with no tray, desktops or login item: no empty box.
        if !self.caps.manage_apps || !(host.has_tray() || host.has_desktops() || host.login_item().is_some()) {
            return;
        }
        sheet::panel(ui, tl!("Running in the background"), |ui| {
            if host.has_tray() {
                ui.checkbox(&mut self.settings.close_to_tray, tl!("Keep running in the tray when the window is closed"));
            }
            if host.has_desktops() {
                ui.checkbox(&mut self.settings.show_on_current_desktop, tl!("Show the window on the current desktop")).on_hover_text(tl!(
                    "When on, opening the launcher from the menu bar brings its window to the desktop you're on. When off, macOS switches you to the desktop the window was on."
                ));
            }
            if let Some(mut on) = host.login_item()
                && ui.checkbox(&mut on, tl!("Start Xiri Launcher when I log in")).changed()
                && let Err(e) = host.set_login_item(on)
            {
                let ctx = ui.ctx().clone();
                self.toast(&ctx, fmt(tl!("Couldn't change the login item: {e}"), &[("e", &e)]), true);
            }
        });
    }

    fn settings_community(&mut self, ui: &mut Ui) {
        let t = Tokens::get(ui.ctx());
        sheet::panel(ui, tl!("Community"), |ui| {
            ui.label(egui::RichText::new(tl!("Programs and games by sugyua")).color(t.muted));
            widgets::hud_link(ui, tl!("GitHub"), xiri_launcher_core::catalog::GITHUB_URL);
            ui.add_space(8.0);
            ui.label(tl!("Based on the open source ArtCraft Launcher. See NOTICE for credits and licenses."));
        });
    }

    fn settings_appearance(&mut self, ui: &mut Ui) {
        let mut theme_choice = self.settings.theme;
        sheet::panel(ui, tl!("Appearance"), |ui| {
            ui.horizontal(|ui| {
                widgets::cells(ui, &mut theme_choice, &ThemeChoice::ALL.map(|c| (c, Cell { label: c.label(), tip: c.label(), count: None })));
            });
        });
        self.settings.theme = theme_choice;
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use xiri_launcher_core::platform::{Arch, Platform};
    use xiri_launcher_core::protocol::{Backend, Capabilities, Command, Event};

    use super::*;

    const WIN: Option<Platform> = Some(Platform { os: Os::Windows, arch: Arch::X64 });
    const LINUX: Option<Platform> = Some(Platform { os: Os::Linux, arch: Arch::X64 });
    const MAC: Option<Platform> = Some(Platform { os: Os::MacOs, arch: Arch::Arm64 });

    #[derive(Default)]
    struct FakeHost {
        tray: bool,
        desktops: bool,
        login: Option<bool>,
        login_error: Option<String>,
        login_calls: Vec<bool>,
        quits: usize,
        folder: Option<String>,
    }

    impl Host for FakeHost {
        fn has_tray(&self) -> bool {
            self.tray
        }
        fn has_desktops(&self) -> bool {
            self.desktops
        }
        fn login_item(&self) -> Option<bool> {
            self.login
        }
        fn set_login_item(&mut self, on: bool) -> Result<(), String> {
            self.login_calls.push(on);
            match &self.login_error {
                Some(e) => Err(e.clone()),
                None => {
                    self.login = Some(on);
                    Ok(())
                }
            }
        }
        fn pick_folder(&mut self, _initial: Option<&str>) -> Option<String> {
            self.folder.clone()
        }
        fn quit(&mut self) {
            self.quits += 1;
        }
    }

    struct FakeBackend {
        manage_apps: bool,
        platform: Option<Platform>,
        dynamic: bool,
    }

    impl Backend for FakeBackend {
        fn dynamic_catalog(&self) -> bool {
            self.dynamic
        }
        fn send(&mut self, _command: Command) {}
        fn poll(&mut self) -> Vec<Event> {
            Vec::new()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { manage_apps: self.manage_apps, reveal_label: "Show", self_update: false }
        }
        fn platform(&self) -> Option<Platform> {
            self.platform
        }
        fn now(&self) -> i64 {
            0
        }
    }

    type State = (Option<LauncherUi>, FakeHost, bool);

    fn settings() -> Settings {
        Settings { language: "en".into(), preferred_kinds: Vec::new(), ..Settings::default() }
    }

    fn harness(manage_apps: bool, platform: Option<Platform>, dynamic: bool, settings: Settings, host: FakeHost) -> Harness<'static, State> {
        harness_sized(manage_apps, platform, dynamic, settings, host, vec2(1200.0, 1000.0))
    }

    fn harness_sized(
        manage_apps: bool,
        platform: Option<Platform>,
        dynamic: bool,
        settings: Settings,
        host: FakeHost,
        size: egui::Vec2,
    ) -> Harness<'static, State> {
        Harness::builder().with_size(size).build_ui_state(
            move |ui, state: &mut State| {
                if state.0.is_none() {
                    let backend = FakeBackend { manage_apps, platform, dynamic };
                    state.0 = Some(LauncherUi::new(ui.ctx(), Box::new(backend), settings.clone()));
                    return; // the launcher's fonts bind from the next frame
                }
                let (launcher, host, close) = state;
                *close = launcher.as_mut().unwrap().settings_dialog(ui, host);
            },
            (None, host, false),
        )
    }

    /// A combo box carries its selected text as its value, not its label.
    fn click_combo(h: &Harness<'_, State>, value: &str) {
        h.query_all_by_role(egui::accesskit::Role::ComboBox)
            .find(|n| n.accesskit_node().value().as_deref() == Some(value))
            .unwrap_or_else(|| panic!("no combo box showing {value:?}"))
            .click();
    }

    fn launcher<'a>(h: &'a mut Harness<'_, State>) -> &'a mut LauncherUi {
        h.state_mut().0.as_mut().unwrap()
    }

    #[test]
    fn done_closes_and_quit_only_quits_when_apps_are_managed() {
        let mut h = harness(true, WIN, false, settings(), FakeHost::default());
        h.run_steps(3);
        for panel in ["Language", "Updates", "Appearance", "Default install folder", "Installing on Windows", "Community"] {
            h.get_by_label(panel);
        }
        h.get_by_label("Programs and games by sugyua");
        assert!(!h.state().2, "nothing closes the dialog on its own");
        h.get_by_label("Quit Xiri Launcher").click();
        h.run_steps(2);
        assert_eq!(h.state().1.quits, 1);
        assert!(!h.state().2, "quitting is the host's business, not a close");
        h.get_by_label("Done").click();
        h.run_steps(1);
        assert!(h.state().2, "Done asks to close");

        // A download-only build has nothing to quit from here.
        let mut h = harness(false, WIN, false, settings(), FakeHost::default());
        h.run_steps(3);
        assert!(h.query_by_label("Quit Xiri Launcher").is_none());
        assert!(h.query_by_label("Default install folder").is_none(), "no install panels without managed apps");
        assert!(h.query_by_label("Automatically download and install updates").is_none());
        h.get_by_label("Done").click();
        h.run_steps(1);
        assert!(h.state().2);
    }

    #[test]
    fn update_choices_write_back_to_the_settings() {
        let mut h = harness(true, WIN, false, settings(), FakeHost::default());
        h.run_steps(3);
        assert_eq!(launcher(&mut h).settings.check_every, CheckEvery::Hour);
        click_combo(&h, "Automatically");
        h.run_steps(2);
        h.get_by_label("Only when I ask").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.check_every, CheckEvery::Never);

        assert!(launcher(&mut h).settings.notify && !launcher(&mut h).settings.auto_update && !launcher(&mut h).settings.prereleases);
        h.get_by_label("Notify me when an installed app has an update").click();
        h.get_by_label("Automatically download and install updates").click();
        h.get_by_label("Include pre-releases (betas and release candidates)").click();
        h.run_steps(2);
        let s = &launcher(&mut h).settings;
        assert!(!s.notify && s.auto_update && s.prereleases, "every checkbox lands in the settings");

        // The dynamic catalog has no pre-release choice to offer.
        let mut h = harness(true, WIN, true, settings(), FakeHost::default());
        h.run_steps(3);
        assert!(h.query_by_label("Include pre-releases (betas and release candidates)").is_none());
        h.get_by_label("Installing on Windows");
        h.get_by_label_contains("verified portable ZIP packages");
        assert!(h.query_by_label("Default install folder").is_none());
    }

    #[test]
    fn appearance_cells_and_the_language_list() {
        let mut h = harness(true, MAC, false, settings(), FakeHost::default());
        h.run_steps(3);
        assert_eq!(launcher(&mut h).settings.theme, ThemeChoice::System);
        h.get_by_label("Dark").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.theme, ThemeChoice::Dark);
        h.get_by_label("Light").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.theme, ThemeChoice::Light);

        // Opening the language list offers Auto plus every registered language; picking the
        // language already in use changes nothing (and leaves the global UI language alone).
        click_combo(&h, "English");
        h.run_steps(2);
        h.get_by_label("Auto");
        h.get_by_label("Português (Brasil)");
        h.get_by_label("Japanese");
        assert_eq!(launcher(&mut h).settings.language, "en");
    }

    #[test]
    fn install_panels_normalise_the_preferred_kind_per_platform() {
        // Windows: an empty or foreign preference reads as the installer, and opening the
        // dialog writes that back; a portable preference is kept as it is.
        let mut h = harness(true, WIN, false, settings(), FakeHost::default());
        h.run_steps(3);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::Msi]);
        assert!(launcher(&mut h).settings.install_locations.root.is_none(), "an empty folder field means the system default");

        let foreign = Settings { preferred_kinds: vec![PackageKind::Deb], ..settings() };
        let mut h = harness(true, WIN, false, foreign, FakeHost::default());
        h.run_steps(3);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::Msi]);

        let portable = Settings { preferred_kinds: vec![PackageKind::PortableZip, PackageKind::Msi], ..settings() };
        let mut h = harness(true, WIN, false, portable, FakeHost::default());
        h.run_steps(3);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::PortableZip], "only the first kind is the preference");

        // Browsing for the default folder stores the pick; Use default clears it again.
        let host = FakeHost { folder: Some("/picked/apps".into()), ..FakeHost::default() };
        let mut h = harness(true, WIN, false, settings(), host);
        h.run_steps(3);
        h.get_by_label("Browse…").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.install_locations.root.as_deref(), Some("/picked/apps"));
        h.get_by_label("Use default").click();
        h.run_steps(2);
        assert!(launcher(&mut h).settings.install_locations.root.is_none());

        // Linux keeps an empty preference empty (the system package) and a chosen kind as-is.
        let mut h = harness(true, LINUX, false, settings(), FakeHost::default());
        h.run_steps(3);
        h.get_by_label("Installing on Linux");
        h.get_by_label_contains("On Linux, custom folders use AppImage format.");
        assert!(launcher(&mut h).settings.preferred_kinds.is_empty());
        let deb = Settings { preferred_kinds: vec![PackageKind::Deb], ..settings() };
        let mut h = harness(true, LINUX, false, deb, FakeHost::default());
        h.run_steps(3);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::Deb]);

        // macOS manages the folder but offers no kind choice.
        let mut h = harness(true, MAC, false, settings(), FakeHost::default());
        h.run_steps(3);
        h.get_by_label("Default install folder");
        assert!(h.query_by_label("Install new apps as").is_none());
    }

    #[test]
    fn background_panel_only_shows_what_the_host_supports() {
        // No tray, no desktops, no login item: no empty box.
        let mut h = harness(true, MAC, false, settings(), FakeHost::default());
        h.run_steps(3);
        assert!(h.query_by_label("Running in the background").is_none());

        let host = FakeHost { tray: true, desktops: true, login: Some(false), ..FakeHost::default() };
        let mut h = harness(true, MAC, false, settings(), host);
        h.run_steps(3);
        h.get_by_label("Running in the background");
        assert!(launcher(&mut h).settings.close_to_tray && launcher(&mut h).settings.show_on_current_desktop);
        h.get_by_label("Keep running in the tray when the window is closed").click();
        h.get_by_label("Show the window on the current desktop").click();
        h.get_by_label("Start Xiri Launcher when I log in").click();
        h.run_steps(2);
        let s = &launcher(&mut h).settings;
        assert!(!s.close_to_tray && !s.show_on_current_desktop);
        assert_eq!(h.state().1.login_calls, vec![true]);
        assert_eq!(h.state().1.login, Some(true));

        // A login item the host refuses becomes a toast, not a silent failure.
        let host = FakeHost { login: Some(true), login_error: Some("nope".into()), ..FakeHost::default() };
        let mut h = harness(true, MAC, false, settings(), host);
        h.run_steps(3);
        h.get_by_label("Start Xiri Launcher when I log in").click();
        h.run_steps(2);
        assert_eq!(h.state().1.login_calls, vec![false]);
        let toasts = &launcher(&mut h).toasts;
        assert_eq!(toasts.len(), 1);
        assert!(toasts[0].error && toasts[0].text.contains("nope"), "{}", toasts[0].text);
    }

    #[test]
    fn a_row_puts_the_control_beside_the_label_or_under_it() {
        let mut wide = Harness::builder().with_size(vec2(700.0, 200.0)).build_ui(|ui| {
            row(ui, "Short label", 100.0, &mut |ui| {
                let _ = ui.button("Control");
            });
        });
        wide.run_steps(2);
        let label = wide.get_by_label("Short label").rect();
        let control = wide.get_by_label("Control").rect();
        assert!(control.left() > label.right(), "wide enough: side by side");
        assert!((control.center().y - label.center().y).abs() < 12.0, "and on the same line");

        let mut narrow = Harness::builder().with_size(vec2(240.0, 200.0)).build_ui(|ui| {
            row(ui, "A much longer label that will not fit", 150.0, &mut |ui| {
                let _ = ui.button("Control");
            });
        });
        narrow.run_steps(2);
        let label = narrow.get_by_label("A much longer label that will not fit").rect();
        let control = narrow.get_by_label("Control").rect();
        assert!(control.top() >= label.bottom(), "too narrow: the control drops under the label");
    }

    #[test]
    fn kind_choices_can_be_changed_and_changed_back() {
        // Windows offers exactly the installer and the portable ZIP, and either pick sticks.
        let mut h = harness(true, WIN, false, settings(), FakeHost::default());
        h.run_steps(3);
        click_combo(&h, "Installer (.msi)");
        h.run_steps(2);
        h.get_by_label("Portable (.zip)").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::PortableZip]);
        click_combo(&h, "Portable (.zip)");
        h.run_steps(2);
        h.get_by_label("Installer (.msi)").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::Msi]);
        h.get_by_label_contains("Updates always use the format an app was installed with.");

        // Linux offers the system package plus every bundle kind except the tarball, which is
        // only on offer inside the Flatpak sandbox; picking the system package clears the choice.
        let mut h = harness(true, LINUX, false, settings(), FakeHost::default());
        h.run_steps(3);
        click_combo(&h, "System package (recommended)");
        h.run_steps(2);
        for kind in ["Debian package (.deb)", "RPM package (.rpm)", "Arch package (.pkg.tar.zst)", "Flatpak bundle", "AppImage"] {
            h.get_by_label(kind);
        }
        assert!(h.query_by_label("Tarball (.tar.gz)").is_none(), "no tarball outside the Flatpak sandbox");
        h.get_by_label("AppImage").click();
        h.run_steps(2);
        assert_eq!(launcher(&mut h).settings.preferred_kinds, vec![PackageKind::AppImage]);
        click_combo(&h, "AppImage");
        h.run_steps(2);
        h.get_by_label("System package (recommended)").click();
        h.run_steps(2);
        assert!(launcher(&mut h).settings.preferred_kinds.is_empty(), "the system package is no preference at all");
    }

    #[test]
    fn the_dynamic_panel_shows_without_managed_apps_and_background_needs_them() {
        // The dynamic catalog explains itself even on a build that manages nothing, and it
        // never normalises a preferred kind it does not offer.
        let mut h = harness(false, WIN, true, settings(), FakeHost::default());
        h.run_steps(3);
        h.get_by_label("Installing on Windows");
        h.get_by_label_contains("verified portable ZIP packages");
        assert!(h.query_by_label("Default install folder").is_none());
        assert!(h.query_by_label("Quit Xiri Launcher").is_none());
        assert!(h.query_by_label("Automatically download and install updates").is_none());
        assert!(h.query_by_label("Include pre-releases (betas and release candidates)").is_none());
        assert!(launcher(&mut h).settings.preferred_kinds.is_empty());
        h.get_by_label("Done").click();
        h.run_steps(1);
        assert!(h.state().2);

        // A capable host is not enough on its own: without managed apps there is no
        // background panel, and with them each row follows its own capability.
        let host = FakeHost { tray: true, desktops: true, login: Some(false), ..FakeHost::default() };
        let mut h = harness(false, MAC, false, settings(), host);
        h.run_steps(3);
        assert!(h.query_by_label("Running in the background").is_none());

        let host = FakeHost { tray: true, ..FakeHost::default() };
        let mut h = harness(true, MAC, false, settings(), host);
        h.run_steps(3);
        h.get_by_label("Keep running in the tray when the window is closed");
        assert!(h.query_by_label("Show the window on the current desktop").is_none());
        assert!(h.query_by_label("Start Xiri Launcher when I log in").is_none());

        let host = FakeHost { login: Some(true), ..FakeHost::default() };
        let mut h = harness(true, MAC, false, settings(), host);
        h.run_steps(3);
        h.get_by_label("Start Xiri Launcher when I log in");
        assert!(h.query_by_label("Keep running in the tray when the window is closed").is_none());
        assert!(h.query_by_label("Show the window on the current desktop").is_none());
    }

    #[test]
    fn a_narrow_window_stacks_the_actions_and_uses_one_column() {
        let mut h = harness_sized(true, WIN, false, settings(), FakeHost::default(), vec2(360.0, 1000.0));
        h.run_steps(3);
        let language = h.get_by_label("Language").rect();
        let folder = h.get_by_label("Default install folder").rect();
        assert!(folder.left() < language.right() && folder.top() > language.top(), "one column: the right-hand panels follow the left-hand ones");
        let quit = h.get_by_label("Quit Xiri Launcher").rect();
        let done = h.get_by_label("Done").rect();
        assert!(done.top() >= quit.bottom(), "too narrow for both actions: Done drops under Quit");
        h.get_by_label("Quit Xiri Launcher").click();
        h.run_steps(2);
        assert_eq!(h.state().1.quits, 1);
        assert!(!h.state().2);
        h.get_by_label("Done").click();
        h.run_steps(1);
        assert!(h.state().2, "Done still closes from the stacked footer");
    }
}

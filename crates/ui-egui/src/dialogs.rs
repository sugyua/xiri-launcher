//! Modal dialogs: release notes, uninstall confirmation, settings.

use crate::i18n::fmt;
use egui::{RichText, vec2};
use xiri_launcher_core::Os;
use xiri_launcher_core::protocol::Command;

use crate::app::{Dialog, Host, LauncherUi};
use crate::theme::{self, Tokens};
use crate::widgets::{self, Kind};

impl LauncherUi {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some(mut dialog) = self.dialog.clone() else {
            self.alert_popup(ctx);
            return;
        };
        let t = Tokens::get(ctx);
        // An area is laid out in the size it had last frame, so dialogs can't share one id: the
        // uninstall prompt would open as tall as Settings and never shrink (#88).
        // The large dialogs run their header to the card's edges; the small prompts keep a margin.
        let large = matches!(dialog, Dialog::Settings | Dialog::Notes(_));
        let modal = egui::Modal::new(egui::Id::new("dialog").with(dialog.key())).frame(if large {
            crate::sheet::frame(&t)
        } else {
            egui::Frame::new().fill(t.bg).stroke(egui::Stroke::new(1.0, t.line_strong)).shadow(theme::shadow(&t)).inner_margin(theme::PAD as i8)
        });
        let mut close = false;
        let response = match &mut dialog {
            Dialog::Associate(id) => modal.show(ctx, |ui| {
                ui.label(tl!("Select an EXE or PowerShell program to associate with this repository."));
                if ui.button(tl!("Choose program…")).clicked()
                    && let Some(path) = host.pick_program()
                {
                    self.send(Command::Associate { app: id.clone(), path });
                    close = true;
                }
            }),
            Dialog::Notes(id) => modal.show(ctx, |ui| close = self.notes_dialog(ui, id)),
            Dialog::ConfirmUninstall(id) => modal.show(ctx, |ui| close = self.uninstall_dialog(ui, id)),
            Dialog::Install { app, folder } => modal.show(ctx, |ui| close = self.install_dialog(ui, app, folder, host)),
            Dialog::Replace { app, path } => modal.show(ctx, |ui| close = self.replace_dialog(ui, app, path)),
            Dialog::Settings => modal.show(ctx, |ui| close = self.settings_dialog(ui, host)),
            Dialog::LauncherUpdate(r) => modal.show(ctx, |ui| close = self.launcher_update_dialog(ui, r)),
        };
        if close || response.should_close() {
            self.dialog = None;
        } else {
            self.dialog = Some(dialog);
        }
    }

    /// The first alert from the release feed the user hasn't acknowledged, as a popup.
    fn alert_popup(&mut self, ctx: &egui::Context) {
        let Some(alert) = self.alerts.iter().find(|a| !self.settings.dismissed_notices.contains(&a.id)).cloned() else { return };
        let t = Tokens::get(ctx);
        let modal = egui::Modal::new(egui::Id::new("feed_alert").with(&alert.id)).frame(
            egui::Frame::new().fill(t.bg).stroke(egui::Stroke::new(1.0, t.line_strong)).shadow(theme::shadow(&t)).inner_margin(theme::PAD as i8),
        );
        let mut ok = false;
        modal.show(ctx, |ui| {
            ui.set_width(440.0f32.min(ctx.content_rect().width() - 80.0));
            ui.label(RichText::new(&alert.title).size(18.0).family(theme::semibold()).color(t.ink_strong));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.5).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&alert.body).color(t.muted)).wrap());
            });
            ui.add_space(14.0);
            // A row: a right-to-left layout straight in the column would fill the height left.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ok = widgets::button(ui, tl!("OK"), Kind::Primary, 90.0).clicked();
                    if let Some(link) = &alert.link
                        && widgets::button(ui, tl!("Open link"), Kind::Secondary, 110.0).on_hover_text(link.as_str()).clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(link.clone()));
                    }
                });
            });
        });
        // Only OK acknowledges it: Escape or a click outside leaves it for later.
        if ok {
            self.settings.dismissed_notices.insert(alert.id);
        }
    }

    fn title(ui: &mut egui::Ui, icon: Option<egui::ImageSource<'static>>, title: &str, subtitle: &str) {
        let t = Tokens::get(ui.ctx());
        ui.horizontal(|ui| {
            if let Some(icon) = icon {
                ui.add(egui::Image::new(icon).fit_to_exact_size(vec2(40.0, 40.0)));
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(widgets::heading(title, theme::DIALOG_TITLE, t.ink_strong));
                if !subtitle.is_empty() {
                    widgets::hud(ui, subtitle, t.faint);
                }
            });
        });
        ui.add_space(14.0);
    }

    /// An app's release notes: a large card like the app page, the notes in a scrolling body.
    fn notes_dialog(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let Some(entry) = self.entry(id).cloned() else { return true };
        let Some(release) = entry.release().cloned() else { return true };
        let t = Tokens::get(ui.ctx());
        let size = crate::sheet::size(ui.ctx(), vec2(880.0, 760.0));
        ui.set_width(size.x);
        ui.set_max_height(size.y);
        let date = release.published_at.map(|d| fmt(tl!("Released {date}"), &[("date", &crate::views::date_text(d))])).unwrap_or_default();
        let hero_h = crate::sheet::hero(ui, crate::icons::app(id), &format!("{} {}", entry.app.name, release.version_label()), &date, |_| {});
        let footer_h = theme::CONTROL_H + 32.0;
        let body_h = (size.y - hero_h - footer_h - 2.0).max(0.0);
        let saved = crate::sheet::accent_scroll(ui, &t, t.accent);
        egui::ScrollArea::vertical().id_salt("notes-body").max_height(body_h).auto_shrink([false, true]).show(ui, |ui| {
            *ui.visuals_mut() = saved;
            egui::Frame::new().inner_margin(egui::Margin::same(theme::PAD as i8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if release.notes.is_empty() {
                    ui.label(tl!("These notes weren't fetched (GitHub's request limit was reached). They're on the release page."));
                } else {
                    crate::notes::show_scaled(ui, &release.notes, self.notes_zoom);
                }
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), t.hairline());
        let mut close = false;
        egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::PAD as i8, 16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::hud_link(ui, tl!("Open on GitHub"), &release.html_url);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = widgets::button(ui, tl!("Close"), Kind::Secondary, 90.0).clicked();
                });
            });
        });
        close
    }

    fn launcher_update_dialog(&mut self, ui: &mut egui::Ui, r: &xiri_launcher_core::Release) -> bool {
        let t = Tokens::get(ui.ctx());
        ui.set_width(480.0f32.min(ui.ctx().content_rect().width() - 80.0));
        let title = fmt(tl!("Xiri Launcher {version} is available."), &[("version", &r.version_label())]);
        Self::title(ui, Some(crate::icons::artcraft_mark()), &title, "");
        let message = if self.caps.self_update {
            tl!("A new version is available. Would you like to relaunch with the updated version?")
        } else {
            tl!("A new version is available. Download it to replace this version?")
        };
        ui.label(RichText::new(message).color(t.muted));
        ui.add_space(14.0);
        let mut close = false;
        ui.horizontal(|ui| {
            widgets::hud_link(ui, tl!("What's new"), &r.html_url);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.caps.self_update {
                    if widgets::button(ui, tl!("Update and restart"), Kind::Primary, 0.0)
                        .on_hover_text(tl!("Downloads the new version, replaces this one and opens it again"))
                        .clicked()
                    {
                        self.send(Command::UpdateLauncher);
                        close = true;
                    }
                } else {
                    let url = self
                        .platform
                        .and_then(|p| crate::views::launcher_download(r, p, crate::settings::is_flatpak_sandbox()))
                        .unwrap_or_else(|| r.html_url.clone());
                    if widgets::button(ui, tl!("Download"), Kind::Primary, 0.0).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        close = true;
                    }
                }
                if widgets::button(ui, tl!("Later"), Kind::Secondary, 80.0).clicked() {
                    close = true;
                }
            });
        });
        close
    }

    fn uninstall_dialog(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let Some(entry) = self.entry(id).cloned() else { return true };
        let t = Tokens::get(ui.ctx());
        ui.set_width(420.0);
        Self::title(ui, crate::icons::app(id), &fmt(tl!("Uninstall {name}?"), &[("name", &entry.app.name)]), "");
        let how = if self.dynamic_catalog {
            tl!("The program will be removed from the library. Its files and data will stay on this computer.")
        } else {
            match entry.installed.as_ref().map(|i| i.source) {
                Some(xiri_launcher_core::InstallSource::MacApp) => tl!("The app will be moved to the Trash. Your documents and settings stay."),
                Some(xiri_launcher_core::InstallSource::Msi) => {
                    tl!("Windows will remove it like any installed program. Your documents and settings stay.")
                }
                Some(xiri_launcher_core::InstallSource::Deb | xiri_launcher_core::InstallSource::Rpm | xiri_launcher_core::InstallSource::Pacman) => {
                    tl!("Your system's package manager will remove it, and may ask for your password. Your documents and settings stay.")
                }
                _ => tl!("The app will be removed. Your documents and settings stay."),
            }
        };
        ui.label(RichText::new(how).color(t.muted));
        ui.add_space(20.0);
        let mut close = false;
        // A row: a right-to-left layout straight in the column would fill the height left.
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, if self.dynamic_catalog { tl!("Remove from library") } else { tl!("Uninstall") }, Kind::Danger, 110.0)
                    .clicked()
                {
                    self.send(Command::Uninstall { app: id.to_string() });
                    close = true;
                }
                if widgets::button(ui, tl!("Cancel"), Kind::Secondary, 90.0).clicked() {
                    close = true;
                }
            });
        });
        close
    }

    fn replace_dialog(&mut self, ui: &mut egui::Ui, id: &str, path: &str) -> bool {
        let Some(app) = self.entry(id).map(|e| e.app.clone()) else { return true };
        let t = Tokens::get(ui.ctx());
        ui.set_width(440.0f32.min(ui.ctx().content_rect().width() - 80.0));
        Self::title(ui, crate::icons::app(id), tl!("Replace what's there?"), "");
        ui.label(
            RichText::new(fmt(tl!("{path} already exists. Installing {name} will overwrite it."), &[("path", path), ("name", &app.name)]))
                .color(t.muted),
        );
        ui.add_space(20.0);
        let mut close = false;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, tl!("Replace"), Kind::Danger, 110.0).clicked() {
                    self.send(Command::Replace { app: id.to_string() });
                    close = true;
                }
                if widgets::button(ui, tl!("Cancel"), Kind::Secondary, 90.0).clicked() {
                    close = true;
                }
            });
        });
        close
    }

    fn install_dialog(&mut self, ui: &mut egui::Ui, id: &str, folder: &mut String, host: &mut dyn Host) -> bool {
        let Some(app) = self.entry(id).map(|e| e.app.clone()) else { return true };
        ui.set_width(440.0f32.min(ui.ctx().content_rect().width() - 80.0));
        Self::title(ui, None, &app.name, tl!("Install folder"));
        let default = self.settings.install_locations.root.as_deref().unwrap_or(tl!("System default"));
        Self::folder_field(ui, folder, Some(default), host);
        if self.platform.is_some_and(|p| p.os == Os::Linux) {
            ui.label(tl!("Custom folders use AppImage on Linux."));
        }
        ui.add_space(14.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if widgets::button(ui, tl!("Install"), Kind::Primary, 100.0).clicked() {
                if folder.is_empty() {
                    self.settings.install_locations.per_app.remove(id);
                } else {
                    self.settings.install_locations.per_app.insert(id.to_string(), folder.clone());
                }
                self.configure();
                self.send(Command::Install { app: id.to_string() });
                close = true;
            }
            close |= widgets::button(ui, tl!("Cancel"), Kind::Secondary, 90.0).clicked();
        });
        close
    }

    pub(crate) fn folder_field(ui: &mut egui::Ui, folder: &mut String, default: Option<&str>, host: &mut dyn Host) {
        let label = ui.label(tl!("Install folder"));
        ui.add(
            egui::TextEdit::singleline(folder)
                .id_salt("install_folder")
                .hint_text(default.unwrap_or(tl!("System default")))
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        ui.label(tl!("Apps are placed inside this folder."));
        ui.horizontal(|ui| {
            if widgets::button(ui, tl!("Browse…"), Kind::Secondary, 100.0).clicked()
                && let Some(selected) = host.pick_folder(if folder.is_empty() { default } else { Some(folder.as_str()) })
            {
                *folder = selected;
            }
            if widgets::button(ui, tl!("Use default"), Kind::Secondary, 120.0).clicked() {
                folder.clear();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use xiri_launcher_core::feed::Notice;
    use xiri_launcher_core::protocol::{Backend, Capabilities, Event};

    use super::*;
    use crate::settings::Settings;

    #[derive(Default)]
    struct FakeHost {
        program: Option<String>,
        folder: Option<String>,
        folder_initial: Vec<Option<String>>,
    }
    impl Host for FakeHost {
        fn pick_program(&mut self) -> Option<String> {
            self.program.clone()
        }
        fn pick_folder(&mut self, initial: Option<&str>) -> Option<String> {
            self.folder_initial.push(initial.map(str::to_string));
            self.folder.clone()
        }
    }

    struct FakeBackend(Rc<RefCell<Vec<Command>>>);
    impl Backend for FakeBackend {
        fn send(&mut self, command: Command) {
            self.0.borrow_mut().push(command);
        }
        fn poll(&mut self) -> Vec<Event> {
            Vec::new()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { manage_apps: true, reveal_label: "Show", self_update: false }
        }
        fn platform(&self) -> Option<xiri_launcher_core::Platform> {
            None
        }
        fn now(&self) -> i64 {
            0
        }
    }

    type State = (Option<LauncherUi>, FakeHost);

    fn harness(sent: Rc<RefCell<Vec<Command>>>) -> Harness<'static, State> {
        Harness::builder().with_size(vec2(900.0, 700.0)).build_ui_state(
            move |ui, state: &mut State| {
                if state.0.is_none() {
                    let settings = Settings { language: "en".into(), notify: false, ..Default::default() };
                    state.0 = Some(LauncherUi::new(ui.ctx(), Box::new(FakeBackend(sent.clone())), settings));
                }
                let (launcher, host) = state;
                launcher.as_mut().unwrap().dialogs(ui.ctx(), host);
            },
            (None, FakeHost::default()),
        )
    }

    fn launcher<'a>(h: &'a mut Harness<'_, State>) -> &'a mut LauncherUi {
        h.state_mut().0.as_mut().unwrap()
    }

    #[test]
    fn dialogs_for_a_missing_app_close_without_sending_anything() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        for dialog in [
            Dialog::Notes("no-such-app".into()),
            Dialog::ConfirmUninstall("no-such-app".into()),
            Dialog::Replace { app: "no-such-app".into(), path: "/tmp/x".into() },
            Dialog::Install { app: "no-such-app".into(), folder: String::new() },
        ] {
            launcher(&mut h).dialog = Some(dialog);
            h.run_steps(2);
            assert!(launcher(&mut h).dialog.is_none(), "a dialog whose app is gone closes itself");
        }
        assert!(sent.borrow().is_empty());
    }

    #[test]
    fn associate_waits_for_a_program_then_sends_it() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        launcher(&mut h).dialog = Some(Dialog::Associate("some-app".into()));
        h.run_steps(2);
        h.get_by_label_contains("Select an EXE or PowerShell program");
        // Cancelling the picker keeps the dialog open and sends nothing.
        h.get_by_label("Choose program…").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_some());
        assert!(sent.borrow().is_empty());

        h.state_mut().1.program = Some("/opt/prog.exe".into());
        h.get_by_label("Choose program…").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert_eq!(*sent.borrow(), vec![Command::Associate { app: "some-app".into(), path: "/opt/prog.exe".into() }]);
    }

    fn notice(id: &str, link: Option<&str>) -> Notice {
        Notice { id: id.into(), title: format!("Title {id}"), body: format!("Body {id}"), link: link.map(str::to_string), created_at: None }
    }

    #[test]
    fn alert_popup_shows_the_first_undismissed_and_ok_dismisses_only_it() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent);
        h.run_steps(2);
        launcher(&mut h).alerts = vec![notice("a", None), notice("b", Some("https://example.com/b")), notice("c", None)];
        launcher(&mut h).settings.dismissed_notices.insert("a".into());
        h.run_steps(2);
        h.get_by_label("Title b");
        assert!(h.query_by_label("Title a").is_none(), "already dismissed");
        assert!(h.query_by_label("Title c").is_none(), "one at a time");
        h.get_by_label("Open link");

        h.get_by_label("OK").click();
        h.run_steps(2);
        let dismissed = &launcher(&mut h).settings.dismissed_notices;
        assert!(dismissed.contains("b") && !dismissed.contains("c"), "only the shown alert is acknowledged: {dismissed:?}");
        h.get_by_label("Title c");
        assert!(h.query_by_label("Open link").is_none(), "no link, no button");
    }

    #[test]
    fn uninstall_cancel_sends_nothing_and_confirm_sends_uninstall() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        let (id, name) = {
            let e = &launcher(&mut h).entries[0];
            (e.app.id.clone(), e.app.name.clone())
        };
        launcher(&mut h).dialog = Some(Dialog::ConfirmUninstall(id.clone()));
        h.run_steps(2);
        h.get_by_label_contains(&format!("Uninstall {name}?"));
        h.get_by_label("Cancel").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert!(sent.borrow().is_empty());

        launcher(&mut h).dialog = Some(Dialog::ConfirmUninstall(id.clone()));
        h.run_steps(2);
        h.get_by_label("Uninstall").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert_eq!(*sent.borrow(), vec![Command::Uninstall { app: id.clone() }]);

        // With a dynamic catalog the same prompt only removes the library entry.
        launcher(&mut h).dynamic_catalog = true;
        launcher(&mut h).dialog = Some(Dialog::ConfirmUninstall(id));
        h.run_steps(2);
        h.get_by_label_contains("removed from the library");
        h.get_by_label("Remove from library");
        h.get_by_label("Cancel").click();
        h.run_steps(2);
        assert_eq!(sent.borrow().len(), 1, "cancelling sends nothing more");
    }

    #[test]
    fn replace_and_install_dialogs_send_their_commands() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        let id = launcher(&mut h).entries[0].app.id.clone();

        launcher(&mut h).dialog = Some(Dialog::Replace { app: id.clone(), path: "/opt/there".into() });
        h.run_steps(2);
        h.get_by_label_contains("/opt/there already exists");
        h.get_by_label("Cancel").click();
        h.run_steps(2);
        assert!(sent.borrow().is_empty());
        launcher(&mut h).dialog = Some(Dialog::Replace { app: id.clone(), path: "/opt/there".into() });
        h.run_steps(2);
        h.get_by_label("Replace").click();
        h.run_steps(2);
        assert_eq!(*sent.borrow(), vec![Command::Replace { app: id.clone() }]);

        // A chosen folder is remembered per app before Install is sent.
        launcher(&mut h).dialog = Some(Dialog::Install { app: id.clone(), folder: "/custom".into() });
        h.run_steps(2);
        h.get_by_label("Install").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert_eq!(launcher(&mut h).settings.install_locations.per_app.get(&id).map(String::as_str), Some("/custom"));
        assert_eq!(sent.borrow().last(), Some(&Command::Install { app: id.clone() }));

        // An empty folder clears the per-app override again.
        launcher(&mut h).dialog = Some(Dialog::Install { app: id.clone(), folder: String::new() });
        h.run_steps(2);
        h.get_by_label("Install").click();
        h.run_steps(2);
        assert!(!launcher(&mut h).settings.install_locations.per_app.contains_key(&id));
    }

    #[test]
    fn folder_field_browses_from_the_default_then_the_choice_and_can_reset() {
        let mut h = Harness::builder().with_size(vec2(600.0, 300.0)).build_ui_state(
            |ui, state: &mut (String, FakeHost, bool)| {
                if !state.2 {
                    // The field's buttons use the launcher's font families.
                    theme::install_fonts(ui.ctx(), None);
                    state.2 = true;
                    return; // set_fonts applies from the next frame
                }
                let (folder, host, _) = state;
                LauncherUi::folder_field(ui, folder, Some("/default"), host);
            },
            (String::new(), FakeHost { folder: Some("/picked".into()), ..Default::default() }, false),
        );
        h.run_steps(2);
        h.get_by_label("Browse…").click();
        h.run_steps(2);
        assert_eq!(h.state().1.folder_initial, vec![Some("/default".to_string())], "empty field browses from the default");
        assert_eq!(h.state().0, "/picked");

        // Cancelling the picker keeps the current choice.
        h.state_mut().1.folder = None;
        h.get_by_label("Browse…").click();
        h.run_steps(2);
        assert_eq!(h.state().1.folder_initial.last(), Some(&Some("/picked".to_string())), "then from the choice");
        assert_eq!(h.state().0, "/picked");

        h.get_by_label("Use default").click();
        h.run_steps(2);
        assert_eq!(h.state().0, "");
    }
    #[test]
    fn uninstall_wording_follows_the_install_source() {
        use xiri_launcher_core::{InstallSource, Installed};

        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        let id = launcher(&mut h).entries[0].app.id.clone();
        // Each source promises only what its removal really does; the rest get the plain wording.
        let cases: [(Option<InstallSource>, &str); 9] = [
            (Some(InstallSource::MacApp), "moved to the Trash"),
            (Some(InstallSource::Msi), "Windows will remove it like any installed program"),
            (Some(InstallSource::Deb), "package manager will remove it, and may ask for your password"),
            (Some(InstallSource::Rpm), "package manager will remove it, and may ask for your password"),
            (Some(InstallSource::Pacman), "package manager will remove it, and may ask for your password"),
            (Some(InstallSource::Launcher), "The app will be removed. Your documents and settings stay."),
            (Some(InstallSource::Flatpak), "The app will be removed. Your documents and settings stay."),
            (Some(InstallSource::AppImage), "The app will be removed. Your documents and settings stay."),
            (None, "The app will be removed. Your documents and settings stay."),
        ];
        for (source, wording) in cases {
            launcher(&mut h).entries[0].installed = source.map(|source| Installed { version: None, source, location: String::new(), package: None });
            launcher(&mut h).dialog = Some(Dialog::ConfirmUninstall(id.clone()));
            h.run_steps(2);
            h.get_by_label_contains(wording);
            h.get_by_label("Cancel").click();
            h.run_steps(2);
            assert!(launcher(&mut h).dialog.is_none());
        }
        assert!(sent.borrow().is_empty(), "reading the wording and cancelling sends nothing");
    }

    #[test]
    fn launcher_update_offers_restart_only_with_self_update_and_later_sends_nothing() {
        use xiri_launcher_core::Release;

        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        let release = Release { tag: "v9.9.9".into(), html_url: "https://example.com/v9.9.9".into(), ..Release::default() };

        // Without self-update the prompt can only offer the download.
        launcher(&mut h).dialog = Some(Dialog::LauncherUpdate(release.clone()));
        h.run_steps(2);
        h.get_by_label_contains("Xiri Launcher v9.9.9 is available.");
        h.get_by_label_contains("Download it to replace this version?");
        h.get_by_label("Download");
        h.get_by_label("What's new");
        assert!(h.query_by_label("Update and restart").is_none());
        h.get_by_label("Later").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert!(sent.borrow().is_empty(), "Later sends nothing");

        // With self-update, confirming asks the backend to update and restart.
        launcher(&mut h).caps.self_update = true;
        launcher(&mut h).dialog = Some(Dialog::LauncherUpdate(release));
        h.run_steps(2);
        h.get_by_label_contains("relaunch with the updated version?");
        assert!(h.query_by_label("Download").is_none());
        h.get_by_label("Update and restart").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert_eq!(*sent.borrow(), vec![Command::UpdateLauncher]);
    }

    #[test]
    fn notes_dialog_closes_without_a_release_and_says_when_notes_were_not_fetched() {
        use xiri_launcher_core::Release;
        use xiri_launcher_core::protocol::LatestRelease;

        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        let (id, name) = {
            let e = &launcher(&mut h).entries[0];
            (e.app.id.clone(), e.app.name.clone())
        };

        // No release known yet: the dialog closes itself instead of showing an empty card.
        launcher(&mut h).dialog = Some(Dialog::Notes(id.clone()));
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());

        let release = Release { tag: "v1.2.3".into(), html_url: "https://example.com/v1.2.3".into(), ..Release::default() };
        launcher(&mut h).entries[0].latest = Some(LatestRelease::Found(release.clone()));
        launcher(&mut h).dialog = Some(Dialog::Notes(id.clone()));
        h.run_steps(2);
        h.get_by_label_contains(&format!("{name} v1.2.3"));
        h.get_by_label_contains("These notes weren't fetched");
        h.get_by_label("Open on GitHub");
        h.get_by_label("Close").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());

        // Fetched notes replace the placeholder, and the release date joins the header.
        let release = Release { notes: "Shiny new things".into(), published_at: Some(0), ..release };
        launcher(&mut h).entries[0].latest = Some(LatestRelease::Found(release));
        launcher(&mut h).dialog = Some(Dialog::Notes(id));
        h.run_steps(2);
        h.get_by_label_contains("Shiny new things");
        h.get_by_label_contains("Released");
        assert!(h.query_by_label_contains("weren't fetched").is_none());
        assert!(sent.borrow().is_empty());
    }

    #[test]
    fn install_dialog_warns_about_appimage_only_on_linux_and_cancel_keeps_the_folder() {
        use xiri_launcher_core::{Arch, Platform};

        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = harness(sent.clone());
        h.run_steps(2);
        let id = launcher(&mut h).entries[0].app.id.clone();
        launcher(&mut h).settings.install_locations.per_app.insert(id.clone(), "/kept".into());

        launcher(&mut h).platform = Some(Platform { os: Os::Linux, arch: Arch::X64 });
        launcher(&mut h).dialog = Some(Dialog::Install { app: id.clone(), folder: "/other".into() });
        h.run_steps(2);
        h.get_by_label_contains("Custom folders use AppImage on Linux.");
        h.get_by_label("Cancel").click();
        h.run_steps(2);
        assert!(launcher(&mut h).dialog.is_none());
        assert_eq!(
            launcher(&mut h).settings.install_locations.per_app.get(&id).map(String::as_str),
            Some("/kept"),
            "cancelling keeps the saved folder"
        );
        assert!(sent.borrow().is_empty());

        launcher(&mut h).platform = Some(Platform { os: Os::Windows, arch: Arch::X64 });
        launcher(&mut h).dialog = Some(Dialog::Install { app: id, folder: String::new() });
        h.run_steps(2);
        assert!(h.query_by_label_contains("AppImage on Linux").is_none(), "the warning is Linux-only");
    }
}

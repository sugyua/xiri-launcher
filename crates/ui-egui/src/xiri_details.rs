//! Repository details, using the same centered sheet and design tokens as the upstream UI.
use crate::app::LauncherUi;
use crate::theme::{self, Tokens};
use crate::widgets::{self, Kind};
use xiri_launcher_core::protocol::LatestRelease;

impl LauncherUi {
    pub(crate) fn xiri_details_drawer(&mut self, ctx: &egui::Context) {
        let Some(id) = self.detail.clone() else { return };
        let Some(entry) = self.entry(&id).cloned() else {
            self.detail = None;
            return;
        };
        let t = Tokens::get(ctx);
        let size = crate::sheet::size(ctx, egui::vec2(1100.0, 760.0));
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("xiri-details").with(&id)).frame(crate::sheet::frame(&t));
        let response = modal.show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_max_height(size.y);
            crate::sheet::hero(ui, Some(crate::icons::artcraft_mark()), &entry.app.name, &entry.app.tagline, |ui| {
                if widgets::button(ui, tl!("Close"), Kind::Secondary, 80.0).clicked() {
                    close = true;
                }
            });
            egui::Frame::new().inner_margin(theme::PAD as i8).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(size.y - 150.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        widgets::hud_link(ui, tl!("GitHub"), &entry.app.repo_url());
                        widgets::hud_link(ui, tl!("Downloads"), &entry.app.releases_url());
                    });
                    ui.add_space(18.0);
                    ui.label(egui::RichText::new(&entry.app.tagline).size(16.0).color(t.ink));
                    if let Some(error) = entry.app.manifest_error.as_deref().filter(|e| !e.trim().is_empty()) {
                        ui.colored_label(t.accent, error);
                    }
                    if let Some(m) = &entry.app.manifest {
                        let category = match m.category {
                            xiri_launcher_core::xiri::Category::Game => tl!("Game"),
                            _ => tl!("Program"),
                        };
                        widgets::hud(ui, category, t.muted);
                    }
                    ui.add_space(18.0);
                    let status = entry.status(self.platform, self.caps.manage_apps);
                    self.actions_in(ui, &entry, &status, 300.0, true);
                    ui.add_space(20.0);
                    if entry.app.manifest.as_ref().and_then(|m| m.windows.as_ref()).is_none() {
                        ui.label(tl!("Automatic installation is not configured. See the repository for requirements or associate a local program."));
                    }
                    // Pending and failed lookups are not "no release": saying so would
                    // blame the repository for our network or our timing.
                    match &entry.latest {
                        Some(LatestRelease::Found(release)) => {
                            ui.separator();
                            widgets::hud(ui, &format!("{} {}", tl!("Version"), release.version_label()), t.muted);
                            if let Some(at) = release.published_at {
                                ui.label(crate::views::date_text(at));
                            }
                            if !release.notes.trim().is_empty() {
                                ui.add_space(12.0);
                                ui.label(&release.notes);
                            }
                        }
                        Some(LatestRelease::Failed(why)) if !why.trim().is_empty() => {
                            ui.colored_label(t.accent, why);
                        }
                        Some(LatestRelease::Failed(_)) => {
                            ui.label(tl!("Not available here"));
                        }
                        Some(LatestRelease::None) => {
                            ui.label(tl!("No release published yet"));
                        }
                        None => {
                            ui.label(tl!("Checking…"));
                        }
                    }
                });
            });
        });
        if close || response.should_close() {
            self.detail = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use xiri_launcher_core::protocol::{Backend, Capabilities, Command, Event, LatestRelease};
    use xiri_launcher_core::xiri::{AppInfo, Category, EntryKind, PackageEntry, WindowsPackage, XiriManifest};
    use xiri_launcher_core::{Platform, Release, version};

    use crate::app::LauncherUi;
    use crate::i18n::t;
    use crate::settings::Settings;

    struct FakeBackend {
        catalog: Vec<AppInfo>,
    }

    impl Backend for FakeBackend {
        fn catalog(&self) -> Vec<AppInfo> {
            self.catalog.clone()
        }
        fn send(&mut self, _command: Command) {}
        fn poll(&mut self) -> Vec<Event> {
            Vec::new()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { manage_apps: false, reveal_label: "Show", self_update: false }
        }
        fn platform(&self) -> Option<Platform> {
            None
        }
        fn now(&self) -> i64 {
            0
        }
    }

    fn app(windows: bool) -> AppInfo {
        AppInfo {
            id: "destinia".into(),
            name: "Destinia Teste".into(),
            tagline: "Um RPG de teste único".into(),
            repo: "sugyua/destinia".into(),
            color: [0; 3],
            ink_light: [0; 3],
            ink_dark: [0; 3],
            default_branch: "main".into(),
            manifest: Some(XiriManifest {
                schema_version: 1,
                visible: true,
                title: None,
                category: Category::Game,
                description: None,
                icon: None,
                windows: windows.then(|| WindowsPackage {
                    asset: "destinia.zip".into(),
                    entry: PackageEntry { kind: EntryKind::Exe, path: "destinia.exe".into() },
                }),
            }),
            manifest_error: Some("erro único do manifesto".into()),
        }
    }

    fn harness(windows: bool) -> Harness<'static, (LauncherUi, bool)> {
        harness_app(app(windows))
    }

    fn harness_app(app: AppInfo) -> Harness<'static, (LauncherUi, bool)> {
        let ctx = egui::Context::default();
        let ui = LauncherUi::new(&ctx, Box::new(FakeBackend { catalog: vec![app] }), Settings::default());
        // The first frame only attaches to the harness context (fonts exist from the next frame
        // on, as in the real shell); the drawer draws from the second frame.
        Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(
            |ui, state: &mut (LauncherUi, bool)| {
                if state.1 {
                    let ctx = ui.ctx().clone();
                    state.0.xiri_details_drawer(&ctx);
                } else {
                    state.0.attach(ui.ctx());
                    state.1 = true;
                }
            },
            (ui, false),
        )
    }

    #[test]
    fn no_detail_and_an_unknown_id_draw_nothing() {
        let mut h = harness(false);
        h.run_steps(3);
        assert!(h.state().0.detail.is_none());
        assert!(h.query_by_label("Destinia Teste").is_none());

        // An id that left the catalog clears itself instead of drawing a stale drawer.
        h.state_mut().0.detail = Some("sumiu".into());
        h.run_steps(2);
        assert!(h.state().0.detail.is_none());
        assert!(h.query_by_label("Destinia Teste").is_none());
    }

    #[test]
    fn the_drawer_shows_the_entry_and_close_clears_it() {
        let mut h = harness(false);
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label("Destinia Teste").is_some());
        assert!(h.get_all_by_label("Um RPG de teste único").count() >= 1);
        assert!(h.query_by_label("erro único do manifesto").is_some());
        assert!(h.query_by_label(t("Game")).is_some());
        assert!(h.query_by_label(t("GitHub")).is_some());
        assert!(h.query_by_label(t("Downloads")).is_some());
        // No Windows package in the manifest, and the release lookup has not answered
        // yet: that is "checking", not "no release".
        assert!(
            h.query_by_label(t("Automatic installation is not configured. See the repository for requirements or associate a local program."))
                .is_some()
        );
        // Both the disabled action button and the release line say it.
        assert!(h.get_all_by_label(t("Checking…")).count() >= 2);
        assert!(h.query_by_label(t("No release published yet")).is_none());

        h.get_by_label(t("Close")).click();
        h.run_steps(2);
        assert!(h.state().0.detail.is_none());
    }

    #[test]
    fn a_release_shows_its_version_and_notes_without_the_install_warning() {
        let mut h = harness(true);
        h.state_mut().0.entries[0].detected = true;
        h.state_mut().0.entries[0].latest = Some(LatestRelease::Found(Release {
            tag: "v1.2.3".into(),
            version: version::parse("v1.2.3"),
            notes: "Notas únicas desta release".into(),
            ..Release::default()
        }));
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label(&format!("{} 1.2.3", t("Version"))).is_some());
        assert!(h.query_by_label("Notas únicas desta release").is_some());
        assert!(h.query_by_label(t("No release published yet")).is_none());
        assert!(
            h.query_by_label(t("Automatic installation is not configured. See the repository for requirements or associate a local program."))
                .is_none()
        );
        assert_eq!(h.state().0.detail.as_deref(), Some("destinia"));
    }

    #[test]
    fn a_program_category_and_a_missing_manifest_draw_no_game_label() {
        // Anything that is not a game reads as a program, and no manifest error means no
        // error line at all (the fixture normally carries both).
        let mut program = app(false);
        program.manifest.as_mut().unwrap().category = Category::Program;
        program.manifest_error = None;
        let mut h = harness_app(program);
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label(t("Program")).is_some());
        assert!(h.query_by_label(t("Game")).is_none());
        assert!(h.query_by_label("erro único do manifesto").is_none());

        // Without a manifest there is no category to show, but the drawer still opens and
        // still warns that automatic installation is not configured.
        let mut bare = app(false);
        bare.manifest = None;
        let mut h = harness_app(bare);
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label("Destinia Teste").is_some());
        assert!(h.query_by_label(t("Program")).is_none());
        assert!(h.query_by_label(t("Game")).is_none());
        assert!(
            h.query_by_label(t("Automatic installation is not configured. See the repository for requirements or associate a local program."))
                .is_some()
        );
    }

    #[test]
    fn escape_closes_the_drawer_and_a_dated_release_shows_its_date() {
        let mut h = harness(true);
        let published_at = 1_700_000_000;
        h.state_mut().0.entries[0].latest = Some(LatestRelease::Found(Release {
            tag: "v2.0.0".into(),
            version: version::parse("v2.0.0"),
            notes: "Notas datadas".into(),
            published_at: Some(published_at),
            ..Release::default()
        }));
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label(&crate::views::date_text(published_at)).is_some());

        // The modal's own close path (Esc / click outside) clears the detail like Close does.
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert!(h.state().0.detail.is_none());
        assert!(h.query_by_label("Notas datadas").is_none());
    }

    #[test]
    fn a_failed_or_empty_lookup_is_not_reported_as_no_release() {
        // The lookup failed: show why, not "no release published yet".
        let mut h = harness(false);
        h.state_mut().0.entries[0].latest = Some(LatestRelease::Failed("rede caiu única".into()));
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label("rede caiu única").is_some());
        assert!(h.query_by_label(t("No release published yet")).is_none());
        assert!(h.query_by_label(t("Checking…")).is_none());

        // A failure without a reason still must not claim there is no release.
        let mut h = harness(false);
        h.state_mut().0.entries[0].latest = Some(LatestRelease::Failed("  ".into()));
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label(t("Not available here")).is_some());
        assert!(h.query_by_label(t("No release published yet")).is_none());

        // Only an answered empty lookup says there is no release.
        let mut h = harness(false);
        h.state_mut().0.entries[0].latest = Some(LatestRelease::None);
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label(t("No release published yet")).is_some());
        assert!(h.query_by_label(t("Checking…")).is_none());
    }

    #[test]
    fn blank_error_and_notes_draw_nothing_and_an_unparsed_tag_is_the_label() {
        let mut blank = app(true);
        blank.manifest_error = Some("   ".into());
        let mut h = harness_app(blank);
        h.state_mut().0.entries[0].latest =
            Some(LatestRelease::Found(Release { tag: "beta-unica".into(), version: None, notes: "  \n ".into(), ..Release::default() }));
        h.state_mut().0.detail = Some("destinia".into());
        h.run_steps(3);
        // No parsed version: the tag itself labels the release, and blank error/notes
        // leave no stray lines behind.
        assert!(h.query_by_label(&format!("{} beta-unica", t("Version"))).is_some());
        assert!(h.query_by_label("erro único do manifesto").is_none());
        assert_eq!(h.state().0.detail.as_deref(), Some("destinia"));
    }
}

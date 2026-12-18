//! Windows Destinia updater. The chosen directory is persisted in Xiri settings.
//! A destructive file overlay always requires a separate confirmation.
use crate::app::{Host, LauncherUi};
use crate::widgets::{self, Kind};
use xiri_launcher_core::protocol::Command;

impl LauncherUi {
    /// Check for Xiri Releases and install them after a single explicit button click.
    pub(crate) fn xiri_update_controls(&mut self, ui: &mut egui::Ui) {
        if !self.caps.manage_apps {
            return;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Xiri Launcher {}", env!("CARGO_PKG_VERSION")));
                if let Some(release) = self.launcher_update.clone() {
                    ui.label(format!("Nova versão: {}", release.version_label()));
                    if let Some(phase) = self.launcher_job {
                        ui.label(format!("Atualização em andamento: {phase:?}"));
                    } else if widgets::button(ui, "Atualizar Xiri Launcher", Kind::Primary, 0.0).clicked() {
                        self.send(Command::UpdateLauncher);
                    }
                } else if widgets::button(ui, "Verificar atualização do Xiri", Kind::Secondary, 0.0).clicked() {
                    self.send(Command::CheckForUpdates { force: true });
                }
            });
            ui.small("Baixa a Release oficial, valida SHA-256, fecha o Xiri para substituir os arquivos e reabre a versão nova.");
        });
        ui.add_space(9.0);
    }
    pub(crate) fn destinia_controls(&mut self, ui: &mut egui::Ui, host: &mut dyn Host) {
        if !self.caps.manage_apps {
            return;
        }
        let info = self.destinia_release.clone();
        // A blank folder (hand-edited settings, a picker returning "") is no folder:
        // it must not offer the destructive overlay against an empty destination.
        let folder = self.settings.destinia_folder.clone().filter(|dir| !dir.trim().is_empty());
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // APK resource reused byte-for-byte; no generated or redrawn artwork.
                let icon = egui::include_image!("../../../assets/app-icons/destinia-original.png");
                ui.add(egui::Image::new(icon).fit_to_exact_size(egui::vec2(40.0, 40.0)));
                ui.strong("Destinia · atualizações");
                match &info {
                    Some(Ok(release)) => { ui.label(format!("Versão disponível: {}", release.tag)); }
                    Some(Err(error)) => { ui.label(error); }
                    None => { ui.label("Consultando Releases públicas do GitHub"); }
                }
                if self.destinia_busy {
                    // No animated spinner: the egui UI test harness must reach a stable frame.
                    ui.label("Operação em andamento…");
                } else if widgets::button(ui, "Verificar", Kind::Secondary, 0.0).clicked() {
                    self.destinia_busy = true;
                    self.send(Command::DestiniaCheck);
                }
            });
            ui.horizontal_wrapped(|ui| {
                match &folder {
                    Some(dir) => { ui.small(format!("Pasta do jogo: {dir}")); }
                    None => { ui.small("Selecione a pasta que contém VERSION, game, host e host_zoom"); }
                }
                if widgets::button(ui, "Escolher pasta", Kind::Secondary, 0.0).clicked()
                    && let Some(dir) = host.pick_folder(folder.as_deref()).filter(|dir| !dir.trim().is_empty())
                {
                    self.settings.destinia_folder = Some(dir);
                }
                if let Some(Ok(_)) = &info
                    && folder.is_some() && !self.destinia_busy
                    && widgets::button(ui, "Baixar e instalar atualização", Kind::Primary, 0.0).clicked()
                {
                    self.destinia_confirm = true;
                }
            });
            ui.small("O Xiri baixa a Release Windows, valida SHA-256, substitui os arquivos do pacote e mantém arquivos extras e saves. Backup antes de substituir. Feche o jogo.");
        });
        ui.add_space(9.0);

        if self.destinia_confirm {
            let mut approve = false;
            let mut cancel = false;
            egui::Window::new("Confirmar atualização do Destinia")
                .id(egui::Id::new("xiri-destinia-confirm-update"))
                .collapsible(false)
                .resizable(false)
                .default_width(550.0)
                .show(ui.ctx(), |dialog| {
                    if let Some(Ok(release)) = &info {
                        dialog.label(format!("Versão a instalar: {}", release.tag));
                    }
                    if let Some(dir) = &folder {
                        dialog.label(format!("Destino: {dir}"));
                    }
                    dialog.label("A instalação substituirá arquivos com o mesmo caminho presentes no ZIP e adicionará novos arquivos.");
                    dialog.label("Arquivos não incluídos na Release, incluindo game, saves e dados pessoais, serão preservados. Será criado um backup dos arquivos substituídos para reversão.");
                    dialog.label("Feche todas as janelas do Destinia antes de continuar.");
                    dialog.horizontal(|ui| {
                        if widgets::button(ui, "Cancelar", Kind::Secondary, 0.0).clicked() { cancel = true; }
                        if widgets::button(ui, "Confirmar instalação", Kind::Primary, 0.0).clicked() { approve = true; }
                    });
                });
            if cancel {
                self.destinia_confirm = false;
            }
            if approve {
                self.destinia_confirm = false;
                if let (Some(Ok(release)), Some(dir)) = (info, folder) {
                    self.destinia_busy = true;
                    self.send(Command::DestiniaInstall { folder: dir, tag: release.tag });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use xiri_launcher_core::protocol::{Backend, Capabilities, Command, DestiniaReleaseInfo, Event, JobPhase};
    use xiri_launcher_core::{Platform, Release, version};

    use crate::app::{Host, LauncherUi};
    use crate::settings::Settings;

    struct FakeBackend {
        manage_apps: bool,
        sent: Rc<RefCell<Vec<Command>>>,
    }

    impl Backend for FakeBackend {
        fn catalog(&self) -> Vec<xiri_launcher_core::xiri::AppInfo> {
            Vec::new()
        }
        fn send(&mut self, command: Command) {
            self.sent.borrow_mut().push(command);
        }
        fn poll(&mut self) -> Vec<Event> {
            Vec::new()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { manage_apps: self.manage_apps, reveal_label: "Show", self_update: false }
        }
        fn platform(&self) -> Option<Platform> {
            None
        }
        fn now(&self) -> i64 {
            0
        }
    }

    #[derive(Default)]
    struct FakeHost {
        pick: Option<String>,
        picked_from: Vec<Option<String>>,
    }

    impl Host for FakeHost {
        fn pick_folder(&mut self, initial: Option<&str>) -> Option<String> {
            self.picked_from.push(initial.map(str::to_string));
            self.pick.clone()
        }
    }

    struct State {
        ui: LauncherUi,
        host: FakeHost,
        attached: bool,
        sent: Rc<RefCell<Vec<Command>>>,
    }

    fn harness(manage_apps: bool, pick: Option<String>) -> Harness<'static, State> {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let ctx = egui::Context::default();
        let backend = FakeBackend { manage_apps, sent: Rc::clone(&sent) };
        let ui = LauncherUi::new(&ctx, Box::new(backend), Settings::default());
        // The first frame only attaches to the harness context (fonts exist from the next frame
        // on, as in the real shell); the controls draw from the second frame.
        Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(
            |ui, state: &mut State| {
                if state.attached {
                    state.ui.xiri_update_controls(ui);
                    state.ui.destinia_controls(ui, &mut state.host);
                } else {
                    state.ui.attach(ui.ctx());
                    state.attached = true;
                }
            },
            State { ui, host: FakeHost { pick, picked_from: Vec::new() }, attached: false, sent },
        )
    }

    fn sent(h: &Harness<'static, State>) -> Vec<Command> {
        h.state().sent.borrow().clone()
    }

    fn destinia_release() -> DestiniaReleaseInfo {
        DestiniaReleaseInfo { tag: "v0.17.4-beta".into(), asset: "destinia-windows.zip".into(), size: 123 }
    }

    #[test]
    fn without_manage_apps_nothing_is_drawn_or_sent() {
        let mut h = harness(false, None);
        h.state_mut().ui.destinia_release = Some(Ok(destinia_release()));
        h.run_steps(3);
        assert!(h.query_by_label("Destinia · atualizações").is_none());
        assert!(h.query_by_label("Verificar atualização do Xiri").is_none());
        assert!(h.query_by_label("Verificar").is_none());
        assert!(sent(&h).is_empty());
    }

    #[test]
    fn checking_sends_forced_commands_and_marks_destinia_busy() {
        let mut h = harness(true, None);
        h.run_steps(3);
        assert!(h.query_by_label(&format!("Xiri Launcher {}", env!("CARGO_PKG_VERSION"))).is_some());
        assert!(h.query_by_label("Destinia · atualizações").is_some());
        // No answer yet and no folder chosen: both say so, and installing is not offered.
        assert!(h.query_by_label("Consultando Releases públicas do GitHub").is_some());
        assert!(h.query_by_label("Selecione a pasta que contém VERSION, game, host e host_zoom").is_some());
        assert!(h.query_by_label("Baixar e instalar atualização").is_none());

        h.get_by_label("Verificar atualização do Xiri").click();
        h.run_steps(2);
        assert_eq!(sent(&h), vec![Command::CheckForUpdates { force: true }]);

        h.get_by_label("Verificar").click();
        h.run_steps(2);
        assert_eq!(sent(&h), vec![Command::CheckForUpdates { force: true }, Command::DestiniaCheck]);
        assert!(h.state().ui.destinia_busy);
        assert!(h.query_by_label("Operação em andamento…").is_some());
        assert!(h.query_by_label("Verificar").is_none());
    }

    #[test]
    fn a_launcher_update_installs_on_click_unless_a_job_is_running() {
        let mut h = harness(true, None);
        h.state_mut().ui.launcher_update = Some(Release { tag: "v9.9.9".into(), version: version::parse("v9.9.9"), ..Release::default() });
        h.run_steps(3);
        assert!(h.query_by_label("Nova versão: 9.9.9").is_some());
        assert!(h.query_by_label("Verificar atualização do Xiri").is_none());

        h.get_by_label("Atualizar Xiri Launcher").click();
        h.run_steps(2);
        assert_eq!(sent(&h), vec![Command::UpdateLauncher]);

        // While the job runs the phase replaces the button, so it cannot be sent twice.
        h.state_mut().ui.launcher_job = Some(JobPhase::Verifying);
        h.run_steps(2);
        assert!(h.query_by_label("Atualização em andamento: Verifying").is_some());
        assert!(h.query_by_label("Atualizar Xiri Launcher").is_none());
        assert_eq!(sent(&h), vec![Command::UpdateLauncher]);
    }

    #[test]
    fn destinia_install_needs_the_separate_confirmation() {
        let mut h = harness(true, None);
        h.state_mut().ui.destinia_release = Some(Ok(destinia_release()));
        h.state_mut().ui.settings.destinia_folder = Some("D:/Jogos/Destinia".into());
        h.run_steps(3);
        assert!(h.query_by_label("Versão disponível: v0.17.4-beta").is_some());
        assert!(h.query_by_label("Pasta do jogo: D:/Jogos/Destinia").is_some());

        // The first click only opens the confirmation; cancelling sends nothing.
        h.get_by_label("Baixar e instalar atualização").click();
        h.run_steps(2);
        assert!(h.state().ui.destinia_confirm);
        assert!(h.query_by_label("Versão a instalar: v0.17.4-beta").is_some());
        assert!(h.query_by_label("Destino: D:/Jogos/Destinia").is_some());
        h.get_by_label("Cancelar").click();
        h.run_steps(2);
        assert!(!h.state().ui.destinia_confirm);
        assert!(sent(&h).is_empty());

        h.get_by_label("Baixar e instalar atualização").click();
        h.run_steps(2);
        h.get_by_label("Confirmar instalação").click();
        h.run_steps(2);
        assert!(!h.state().ui.destinia_confirm);
        assert!(h.state().ui.destinia_busy);
        assert_eq!(sent(&h), vec![Command::DestiniaInstall { folder: "D:/Jogos/Destinia".into(), tag: "v0.17.4-beta".into() }]);
    }

    #[test]
    fn picking_a_folder_persists_it_and_errors_block_installing() {
        let mut h = harness(true, Some("E:/DestiniaTeste".into()));
        h.state_mut().ui.destinia_release = Some(Err("erro único de consulta".into()));
        h.run_steps(3);
        assert!(h.query_by_label("erro único de consulta").is_some());
        assert!(h.query_by_label("Baixar e instalar atualização").is_none());

        h.get_by_label("Escolher pasta").click();
        h.run_steps(2);
        assert_eq!(h.state().host.picked_from, vec![None]);
        assert_eq!(h.state().ui.settings.destinia_folder.as_deref(), Some("E:/DestiniaTeste"));
        assert!(h.query_by_label("Pasta do jogo: E:/DestiniaTeste").is_some());
        // A folder alone is not enough: the failed check still blocks installing.
        assert!(h.query_by_label("Baixar e instalar atualização").is_none());

        // Busy also blocks it, even with a release and a folder ready.
        h.state_mut().ui.destinia_release = Some(Ok(destinia_release()));
        h.state_mut().ui.destinia_busy = true;
        h.run_steps(2);
        assert!(h.query_by_label("Operação em andamento…").is_some());
        assert!(h.query_by_label("Baixar e instalar atualização").is_none());
        assert!(sent(&h).is_empty());
    }

    #[test]
    fn a_blank_folder_never_offers_installing_and_a_blank_pick_keeps_the_old_one() {
        // Cancelling the picker, or a picker handing back blank text, keeps the saved folder;
        // the picker starts from that folder, not from scratch.
        let mut h = harness(true, None);
        h.state_mut().ui.destinia_release = Some(Ok(destinia_release()));
        h.state_mut().ui.settings.destinia_folder = Some("D:/Jogos/Destinia".into());
        h.run_steps(3);
        h.get_by_label("Escolher pasta").click();
        h.run_steps(2);
        assert_eq!(h.state().host.picked_from, vec![Some("D:/Jogos/Destinia".to_string())]);
        assert_eq!(h.state().ui.settings.destinia_folder.as_deref(), Some("D:/Jogos/Destinia"));

        for blank in ["", "   "] {
            h.state_mut().host.pick = Some(blank.into());
            h.get_by_label("Escolher pasta").click();
            h.run_steps(2);
            assert_eq!(h.state().ui.settings.destinia_folder.as_deref(), Some("D:/Jogos/Destinia"), "{blank:?}");
        }

        // A blank folder already persisted reads as no folder at all: the prompt to pick
        // one returns and installing is not offered against an empty destination.
        h.state_mut().ui.settings.destinia_folder = Some("  ".into());
        h.run_steps(2);
        assert!(h.query_by_label("Selecione a pasta que contém VERSION, game, host e host_zoom").is_some());
        assert!(h.query_by_label("Baixar e instalar atualização").is_none());
        assert!(sent(&h).is_empty());
    }

    #[test]
    fn confirming_without_a_release_or_a_folder_sends_nothing() {
        // The answer can change under an open confirmation (a re-check fails, the folder is
        // cleared): approving then closes the dialog without sending or marking busy.
        let mut h = harness(true, None);
        h.state_mut().ui.destinia_release = Some(Ok(destinia_release()));
        h.state_mut().ui.settings.destinia_folder = Some("D:/Jogos/Destinia".into());
        h.run_steps(3);
        h.get_by_label("Baixar e instalar atualização").click();
        h.run_steps(2);
        assert!(h.state().ui.destinia_confirm);

        h.state_mut().ui.destinia_release = None;
        h.state_mut().ui.settings.destinia_folder = None;
        h.run_steps(2);
        assert!(h.query_by_label("Versão a instalar: v0.17.4-beta").is_none());
        assert!(h.query_by_label("Destino: D:/Jogos/Destinia").is_none());
        h.get_by_label("Confirmar instalação").click();
        h.run_steps(2);
        assert!(!h.state().ui.destinia_confirm);
        assert!(!h.state().ui.destinia_busy);
        assert!(sent(&h).is_empty());

        // Same with a failed re-check instead of no answer, folder restored.
        h.state_mut().ui.destinia_release = Some(Err("erro único de consulta".into()));
        h.state_mut().ui.settings.destinia_folder = Some("D:/Jogos/Destinia".into());
        h.state_mut().ui.destinia_confirm = true;
        h.run_steps(2);
        h.get_by_label("Confirmar instalação").click();
        h.run_steps(2);
        assert!(!h.state().ui.destinia_confirm);
        assert!(!h.state().ui.destinia_busy);
        assert!(sent(&h).is_empty());
    }

    #[test]
    fn every_launcher_job_phase_replaces_the_update_button() {
        let mut h = harness(true, None);
        h.state_mut().ui.launcher_update = Some(Release { tag: "v9.9.9".into(), version: version::parse("v9.9.9"), ..Release::default() });
        for (phase, label) in [
            (JobPhase::Downloading { done: 5, total: 10 }, "Atualização em andamento: Downloading { done: 5, total: 10 }"),
            (JobPhase::Reconnecting { done: 5, total: 10 }, "Atualização em andamento: Reconnecting { done: 5, total: 10 }"),
            (JobPhase::Waiting, "Atualização em andamento: Waiting"),
            (JobPhase::Installing, "Atualização em andamento: Installing"),
            (JobPhase::Removing, "Atualização em andamento: Removing"),
        ] {
            h.state_mut().ui.launcher_job = Some(phase);
            h.run_steps(2);
            assert!(h.query_by_label(label).is_some(), "{label}");
            assert!(h.query_by_label("Atualizar Xiri Launcher").is_none(), "{label}");
            assert!(h.query_by_label("Verificar atualização do Xiri").is_none(), "{label}");
        }
        assert!(sent(&h).is_empty());

        // The job ending brings the button back, still without sending anything by itself.
        h.state_mut().ui.launcher_job = None;
        h.run_steps(2);
        assert!(h.query_by_label("Atualizar Xiri Launcher").is_some());
        assert!(sent(&h).is_empty());
    }
}

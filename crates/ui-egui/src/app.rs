//! [`LauncherUi`]: state, event handling and the page layout.

use std::time::Duration;

use xiri_launcher_core::Platform;
use xiri_launcher_core::protocol::{
    Backend, BackendOptions, CANCELLED, Capabilities, Command, Event, INSTALL_CANCELLED, JobPhase, LatestRelease, PAUSED, Source,
};
use xiri_launcher_core::release::Release;
use xiri_launcher_core::status::AppStatus;

use crate::i18n::set_current;
use crate::model::AppEntry;
use crate::motion;
use crate::settings::{Filter, Settings, SortKey, ViewMode};
use crate::theme::{self, Tokens};

/// Who draws the window's title bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleBar {
    /// Nothing to draw: the OS draws one, or there's no window (the web build).
    #[default]
    Native,
    /// The window has no OS title bar: the header is the title bar (drag it to move the window,
    /// double-click to maximize), with minimize, maximize and close at its right end, and the
    /// window's edges resize it.
    Custom,
    /// macOS: the header runs under a transparent title bar, with the traffic lights at its left.
    MacOs,
}

/// What only the shell can do. Every method has a do-nothing default (the web build).
pub trait Host {
    /// Who draws the title bar.
    fn title_bar(&self) -> TitleBar {
        TitleBar::Native
    }
    /// Shows a system notification.
    fn notify(&mut self, _title: &str, _body: &str) {}
    /// A tray (menu bar) icon exists, so closing the window can keep the launcher running.
    fn has_tray(&self) -> bool {
        false
    }
    /// The OS has desktops (macOS Spaces) the window can be shown on, so the "show on the current
    /// desktop" setting applies.
    fn has_desktops(&self) -> bool {
        false
    }
    /// `Some(enabled)` where starting at login is supported.
    fn login_item(&self) -> Option<bool> {
        None
    }
    fn set_login_item(&mut self, _on: bool) -> Result<(), String> {
        Err("not supported here".into())
    }
    /// The OS asks for fewer animations (Windows' "Animation effects" switched off, macOS'
    /// "Reduce motion"). Asked about once a second while the window draws, so it must be quick.
    fn reduce_motion(&self) -> bool {
        false
    }
    fn pick_program(&mut self) -> Option<String> {
        None
    }
    fn pick_folder(&mut self, _initial: Option<&str>) -> Option<String> {
        None
    }
    /// The URL to open when Discord is clicked. Defaults to the web link.
    fn discord_url(&self) -> &'static str {
        xiri_launcher_core::catalog::DISCORD_URL
    }
    /// Quit the launcher for real (not just hide to the tray).
    fn quit(&mut self) {}
}

pub(crate) struct Toast {
    pub text: String,
    pub error: bool,
    pub until: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Dialog {
    Notes(String),
    ConfirmUninstall(String),
    Install { app: String, folder: String },
    Replace { app: String, path: String },
    Associate(String),
    Settings,
    LauncherUpdate(xiri_launcher_core::Release),
}

impl Dialog {
    /// What sets this dialog apart from the others, for egui's memory: each one keeps its own
    /// size there, so a small prompt never opens at the height of the last dialog shown (#88).
    pub(crate) fn key(&self) -> (&'static str, &str) {
        match self {
            Dialog::Notes(id) => ("notes", id),
            Dialog::ConfirmUninstall(id) => ("uninstall", id),
            Dialog::Install { app, .. } => ("install", app),
            Dialog::Replace { app, .. } => ("replace", app),
            Dialog::Associate(id) => ("associate", id),
            Dialog::Settings => ("settings", ""),
            Dialog::LauncherUpdate(r) => ("launcher-update", &r.tag),
        }
    }
}

pub struct LauncherUi {
    pub(crate) dynamic_catalog: bool,
    pub(crate) backend: Box<dyn Backend>,
    pub settings: Settings,
    pub(crate) entries: Vec<AppEntry>,
    pub(crate) caps: Capabilities,
    pub(crate) platform: Option<Platform>,
    pub(crate) checking: bool,
    pub(crate) catalog_warning: Option<String>,
    pub(crate) destinia_release: Option<Result<xiri_launcher_core::protocol::DestiniaReleaseInfo, String>>,
    pub(crate) destinia_busy: bool,
    pub(crate) destinia_zip: Option<String>,
    pub(crate) destinia_confirm: bool,
    pub(crate) updates_panel_open: bool,
    pub(crate) last_source: Option<Source>,
    pub(crate) rate_limited_until: Option<i64>,
    pub(crate) launcher_update: Option<Release>,
    /// The launcher's own update, while it downloads and installs.
    pub(crate) launcher_job: Option<xiri_launcher_core::protocol::JobPhase>,
    /// The new launcher is in place: quit so it can start.
    restart_requested: bool,
    /// News from ArtCraft's release feed, shown inline until dismissed.
    pub(crate) announcements: Vec<xiri_launcher_core::feed::Notice>,
    /// Alerts from the feed, shown as popups until acknowledged.
    pub(crate) alerts: Vec<xiri_launcher_core::feed::Notice>,
    pub(crate) search: String,
    pub(crate) toasts: Vec<Toast>,
    pub(crate) dialog: Option<Dialog>,
    /// Release-note text scale for this session, independent of the main UI zoom.
    pub(crate) notes_zoom: f32,
    /// The app whose details drawer is open (or closing: see `detail_shown`).
    pub(crate) detail: Option<String>,
    /// The app the drawer is drawn for: it outlives `detail` while the drawer slides out.
    pub(crate) detail_shown: Option<String>,
    /// Which screenshot the drawer shows.
    pub(crate) detail_shot: usize,
    /// The screenshot is enlarged over the whole window.
    pub(crate) detail_zoom: bool,
    /// The details pictures the backend has sent (or been asked for), by app and picture key.
    pub(crate) pictures: std::collections::HashMap<(String, String), crate::details::Picture>,
    started: bool,
    applied_theme: Option<theme::ThemeChoice>,
    /// The OS asks for fewer animations: what the host last said, and the context's time to ask
    /// it again at.
    pub(crate) reduce_motion: bool,
    motion_recheck: f64,
    /// What the context's styles were last set for.
    applied_motion: Option<bool>,
    /// Fonts registered with `set_fonts` only exist from the next frame on; drawing with the named
    /// weights before then would abort.
    fonts_ready: bool,
    /// The CJK language whose system font is installed, if any.
    /// Set when such a language comes into use, then kept for the session.
    pub(crate) cjk_font: Option<crate::i18n::Lang>,
    sent_options: Option<BackendOptions>,
    /// Unix seconds of the last look at what's installed (startup counts).
    last_detect: i64,
    /// Whether the window had focus last frame, to re-check when the user comes back to it.
    was_focused: bool,
    /// Versions of apps or the launcher already queued for auto-update during this session,
    /// preventing repeated install loops if an update fails or is in progress.
    pub(crate) auto_update_attempted: std::collections::BTreeSet<(String, String)>,
    /// The URL or deep link to open when Discord is clicked.
    pub(crate) discord_url: &'static str,
}

/// The language to draw in: the preference, or English where it needs a CJK font the system
/// doesn't have (Settings says so), rather than boxes for every character. The only place the
/// CJK font gets loaded: when such a language is selected, or Auto resolves to it.
pub(crate) fn effective_lang(pref: &str) -> crate::i18n::Lang {
    let lang = crate::i18n::Lang::from_pref(pref);
    if lang.needs_cjk_font() && !theme::cjk_font_available(lang) { crate::i18n::Lang::EN } else { lang }
}

/// How often to look again at what's installed, to notice apps installed or removed outside
/// the launcher. A detection pass lists packages and reads a few files: cheap, but not free.
const RESCAN_EVERY: i64 = 5 * 60;
/// Coming back to the window re-checks, but not more often than this.
const RESCAN_ON_FOCUS_AFTER: i64 = 30;

impl LauncherUi {
    pub fn new(ctx: &egui::Context, backend: Box<dyn Backend>, settings: Settings) -> Self {
        let lang = effective_lang(&settings.language);
        let cjk_font = lang.needs_cjk_font().then_some(lang);
        theme::install_fonts(ctx, cjk_font);
        egui_extras::install_image_loaders(ctx);
        let backend_catalog = backend.catalog();
        let dynamic_catalog = backend.dynamic_catalog();
        let caps = backend.capabilities();
        let platform = backend.platform();
        let mut settings = settings;
        settings.migrate();
        Self {
            backend,
            dynamic_catalog,
            settings,
            entries: backend_catalog.into_iter().map(AppEntry::new).collect(),
            caps,
            platform,
            checking: false,
            catalog_warning: None,
            destinia_release: None,
            destinia_busy: false,
            destinia_zip: None,
            destinia_confirm: false,
            updates_panel_open: false,
            last_source: None,
            rate_limited_until: None,
            launcher_update: None,
            launcher_job: None,
            restart_requested: false,
            announcements: Vec::new(),
            alerts: Vec::new(),
            search: String::new(),
            toasts: Vec::new(),
            dialog: None,
            notes_zoom: 1.0,
            detail: None,
            detail_shown: None,
            detail_shot: 0,
            detail_zoom: false,
            pictures: std::collections::HashMap::new(),
            started: false,
            applied_theme: None,
            reduce_motion: false,
            motion_recheck: 0.0,
            applied_motion: None,
            fonts_ready: false,
            cjk_font,
            sent_options: None,
            last_detect: 0,
            was_focused: true,
            auto_update_attempted: std::collections::BTreeSet::new(),
            discord_url: xiri_launcher_core::catalog::DISCORD_URL,
        }
    }

    /// Moves the UI to another window's context: fonts, image loaders, the theme and the animation
    /// timings belong to a context, and toasts and the next look at the OS's animation setting are
    /// timed on its clock.
    pub fn attach(&mut self, ctx: &egui::Context) {
        theme::install_fonts(ctx, self.cjk_font);
        egui_extras::install_image_loaders(ctx);
        self.fonts_ready = false;
        self.applied_theme = None;
        self.applied_motion = None;
        self.motion_recheck = 0.0;
        self.toasts.clear();
    }

    /// Input on its way to egui (the shell's `raw_input_hook`): with fewer animations asked for,
    /// a mouse wheel scrolls at once instead of gliding.
    pub fn raw_input(&self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.reduce_motion {
            motion::unsmooth_wheel(ctx, raw);
        }
    }

    /// Installed apps with an update waiting (the tray shows the count). Hidden apps are left out,
    /// so the badge matches the Updates list.
    pub fn update_count(&self) -> usize {
        self.entries.iter().filter(|e| self.in_filter(e, Filter::Updates)).count()
    }

    /// Something is downloading or installing, the launcher's own update included: quitting now
    /// would cut it short.
    pub fn busy(&self) -> bool {
        self.launcher_job.is_some() || self.entries.iter().any(|e| e.job.is_some())
    }

    /// Looks for updates now (the tray's "Check for Updates").
    pub fn check_now(&mut self) {
        self.auto_update_attempted.clear();
        self.backend.send(Command::CheckForUpdates { force: true });
        self.backend.send(Command::Detect);
        self.last_detect = self.backend.now();
    }

    pub(crate) fn send(&mut self, command: Command) {
        self.backend.send(command);
    }

    pub(crate) fn toast(&mut self, ctx: &egui::Context, text: impl Into<String>, error: bool) {
        let now = ctx.input(|i| i.time);
        self.toasts.push(Toast { text: text.into(), error, until: now + if error { 8.0 } else { 4.5 } });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub(crate) fn entry(&self, id: &str) -> Option<&AppEntry> {
        self.entries.iter().find(|e| e.app.id == id)
    }

    fn entry_mut(&mut self, id: &str) -> Option<&mut AppEntry> {
        self.entries.iter_mut().find(|e| e.app.id == id)
    }

    pub(crate) fn configure(&mut self) {
        let options = BackendOptions {
            kinds: self.settings.preferred_kinds.clone(),
            prereleases: self.settings.prereleases,
            install_locations: self.settings.install_locations.clone(),
        };
        if self.sent_options.as_ref() != Some(&options) {
            self.backend.send(Command::Configure(options.clone()));
            self.sent_options = Some(options);
        }
    }

    pub(crate) fn custom_install_folders(&self) -> bool {
        !self.dynamic_catalog
            && self.caps.manage_apps
            && self
                .platform
                .is_some_and(|p| matches!(p.os, xiri_launcher_core::Os::Windows | xiri_launcher_core::Os::MacOs | xiri_launcher_core::Os::Linux))
            && !crate::settings::is_flatpak_sandbox()
    }

    pub(crate) fn install_app(&mut self, id: &str) {
        let Some(entry) = self.entry(id) else { return };
        if entry.app.repo.starts_with("sugyua/") || !self.custom_install_folders() || entry.installed.is_some() {
            self.send(Command::Install { app: id.to_string() });
            return;
        }
        self.dialog =
            Some(Dialog::Install { app: id.to_string(), folder: self.settings.install_locations.per_app.get(id).cloned().unwrap_or_default() });
    }

    /// Non-drawing work: runs every frame and also while the window is hidden in the tray.
    pub fn logic(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        set_current(crate::i18n::Lang::from_pref(&self.settings.language));
        self.configure();
        if !self.started {
            self.started = true;
            self.backend.send(Command::CheckForUpdates { force: false });
            if self.caps.manage_apps {
                self.backend.send(Command::DestiniaCheck);
                self.destinia_busy = true;
            }
        }
        let now = self.backend.now();
        if self.last_detect == 0 {
            // The backend looks once at startup by itself.
            self.last_detect = now;
        }
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        let came_back = focused && !self.was_focused && now - self.last_detect >= RESCAN_ON_FOCUS_AFTER;
        self.was_focused = focused;
        if came_back || now - self.last_detect >= RESCAN_EVERY {
            self.last_detect = now;
            self.backend.send(Command::Detect);
        }
        if let Some(every) = self.settings.check_every.seconds()
            && !self.checking
            && self.settings.last_check.is_none_or(|t| now - t >= every)
        {
            self.backend.send(Command::CheckForUpdates { force: false });
            if self.caps.manage_apps && !self.destinia_busy {
                self.backend.send(Command::DestiniaCheck);
                self.destinia_busy = true;
            }
        }
        let mut changed = false;
        for event in self.backend.poll() {
            if let Event::DestiniaChecked(Ok(release)) = &event {
                const ID: &str = "destinia-private";
                if self.settings.notified.get(ID) != Some(&release.tag) {
                    if self.settings.notify {
                        host.notify(
                            "Destinia — nova Release disponível",
                            &format!("{} disponível no Xiri Launcher para download verificado.", release.tag),
                        );
                    }
                    self.settings.notified.insert(ID.into(), release.tag.clone());
                }
            }
            changed |= self.handle(ctx, event);
        }
        if changed {
            self.announce_updates(host);
            if self.settings.auto_update {
                self.trigger_auto_updates();
            }
        }
        if self.restart_requested {
            // The helper is waiting for this process to exit before it starts the new launcher.
            self.restart_requested = false;
            host.quit();
        }
        // Wake up now and then for scheduled checks, even in the tray.
        ctx.request_repaint_after(Duration::from_secs(60));
    }

    /// Returns whether app state changed.
    fn handle(&mut self, ctx: &egui::Context, event: Event) -> bool {
        match event {
            Event::DestiniaChecked(result) => {
                self.destinia_busy = false;
                self.destinia_release = Some(result);
                true
            }
            Event::DestiniaInstalled(result) => {
                self.destinia_busy = false;
                match result {
                    Ok(msg) => self.toast(ctx, msg, false),
                    Err(error) => self.toast(ctx, error, true),
                }
                true
            }
            Event::DestiniaDownloaded(result) => {
                self.destinia_busy = false;
                match result {
                    Ok(file) => {
                        self.destinia_zip = Some(file);
                        self.toast(ctx, "Destinia baixado e SHA-256 verificado. Use Abrir pasta para instalar com seguranca.", false);
                    }
                    Err(error) => self.toast(ctx, error, true),
                }
                true
            }
            Event::AppIcon { app, bytes } => {
                let _ = crate::icons::register_icon(ctx, &app, &bytes);
                true
            }
            Event::CatalogLoaded { apps, warning } => {
                self.catalog_warning = warning.clone();
                let mut old = std::mem::take(&mut self.entries);
                self.entries = apps
                    .into_iter()
                    .map(|app| {
                        if let Some(index) = old.iter().position(|e| e.app.id == app.id) {
                            let mut entry = old.remove(index);
                            entry.app = std::sync::Arc::new(app);
                            entry
                        } else {
                            AppEntry::new(app)
                        }
                    })
                    .collect();
                if let Some(warning) = warning {
                    self.toast(ctx, warning, true);
                }
                true
            }
            Event::Latest { app, latest, from } => {
                if let Some(e) = self.entry_mut(&app) {
                    // A failed check keeps the release we already know about (and where it came from).
                    if !(matches!(latest, LatestRelease::Failed(_)) && matches!(e.latest, Some(LatestRelease::Found(_)))) {
                        e.latest = Some(latest);
                        e.origin = Some(from);
                    }
                }
                true
            }
            Event::Screenshot { app, key, result } => {
                self.pictures.insert((app, key), crate::details::Picture::from_result(result));
                true
            }
            Event::Detected { app, installed } => {
                if let Some(e) = self.entry_mut(&app) {
                    e.installed = installed;
                    e.detected = true;
                }
                true
            }
            Event::Progress { app, phase } => {
                if app == xiri_launcher_core::catalog::LAUNCHER_ID {
                    self.launcher_job = Some(phase);
                    if matches!(self.dialog, Some(Dialog::LauncherUpdate(_))) {
                        self.dialog = None;
                    }
                } else if let Some(e) = self.entry_mut(&app) {
                    e.job = Some(phase);
                }
                false
            }
            Event::LauncherRestarting => {
                self.restart_requested = true;
                false
            }
            Event::Notices { announcements, alerts } => {
                self.announcements = announcements;
                self.alerts = alerts;
                false
            }
            Event::Paused { app, download } => {
                if let Some(e) = self.entry_mut(&app) {
                    e.paused = download;
                }
                false
            }
            Event::ReadyToInstall { app, ready } => {
                if let Some(e) = self.entry_mut(&app) {
                    e.ready = ready;
                }
                false
            }
            Event::Occupied { app, path } => {
                self.dialog = Some(Dialog::Replace { app, path });
                false
            }
            Event::JobFinished { app, result } => {
                let launcher = app == xiri_launcher_core::catalog::LAUNCHER_ID;
                // What the job was doing when it ended says what a cancellation called off.
                let last = if launcher { self.launcher_job.take() } else { self.entry(&app).and_then(|e| e.job) };
                if let Some(e) = self.entry_mut(&app) {
                    e.job = None;
                }
                let kept = self.entry(&app).is_some_and(|e| e.ready);
                match result {
                    Ok(msg) => self.toast(ctx, msg, false),
                    // The paused card says it all.
                    Err(e) if e == PAUSED => {}
                    Err(e) if e == CANCELLED && launcher => self.toast(ctx, tl!("Update cancelled"), false),
                    // An install's own cancellations end as INSTALL_CANCELLED, so past the
                    // download this is a removal called off while it waited for the installer.
                    Err(e) if e == CANCELLED && matches!(last, Some(JobPhase::Waiting | JobPhase::Removing)) => {
                        self.toast(ctx, tl!("Uninstall cancelled"), false);
                    }
                    Err(e) if e == CANCELLED => self.toast(ctx, tl!("Download cancelled"), false),
                    Err(e) if e == INSTALL_CANCELLED && kept => {
                        self.toast(ctx, tl!("Install cancelled. The download is kept for the next try."), false);
                    }
                    Err(e) if e == INSTALL_CANCELLED => self.toast(ctx, tl!("Install cancelled"), false),
                    // The Replace dialog says it all.
                    Err(_) if matches!(&self.dialog, Some(Dialog::Replace { app: a, .. }) if *a == app) => {}
                    Err(e) => self.toast(ctx, e, true),
                }
                true
            }
            Event::LauncherUpdate(r) => {
                // Whether the launcher can replace itself is only known once an update is found.
                self.caps = self.backend.capabilities();
                let fresh = self.launcher_update.as_ref().is_none_or(|cur| cur.version != r.version);
                self.launcher_update = Some(r.clone());
                // Ask once per new version, unless automatic updates will install it anyway.
                let automatic = self.settings.auto_update && self.caps.self_update;
                if fresh && !automatic && self.dialog.is_none() && self.launcher_job.is_none() {
                    self.dialog = Some(Dialog::LauncherUpdate(r));
                }
                fresh
            }
            Event::CheckStarted => {
                self.checking = true;
                false
            }
            Event::CheckFinished { at, source, rate_limited_until } => {
                self.checking = false;
                self.settings.last_check = Some(at);
                self.last_source = Some(source);
                self.rate_limited_until = rate_limited_until;
                true
            }
        }
    }

    /// One notification per new version of an installed app.
    fn announce_updates(&mut self, host: &mut dyn Host) {
        let mut fresh = Vec::new();
        for e in &self.entries {
            if !self.in_filter(e, Filter::Updates) {
                continue;
            }
            let Some(v) = e.latest_label() else { continue };
            if self.settings.notified.get(&e.app.id) != Some(&v) {
                fresh.push((e.app.id.clone(), e.app.name.clone(), v));
            }
        }
        if fresh.is_empty() {
            return;
        }
        if self.settings.notify {
            let (title, body) = match fresh.as_slice() {
                [(_, name, v)] => {
                    let body: String = tl!("Open Xiri Launcher to update.").to_string();
                    (crate::i18n::fmt(tl!("{name} {v} is available"), &[("name", name), ("v", v)]), body)
                }
                many => {
                    let body: String = many.iter().map(|(_, n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(", ");
                    (crate::i18n::fmt(tl!("{count} updates are available"), &[("count", &many.len().to_string())]), body)
                }
            };
            host.notify(&title, &body);
        }
        for (id, _, version) in fresh {
            self.settings.notified.insert(id.to_string(), version);
        }
    }

    /// When auto-updates are enabled, automatically downloads and installs pending updates.
    pub(crate) fn trigger_auto_updates(&mut self) {
        if !self.caps.manage_apps || !self.settings.auto_update {
            return;
        }
        let to_update: Vec<(String, String)> = self
            .entries
            .iter()
            .filter(|e| self.in_filter(e, Filter::Updates) && e.job.is_none() && !e.ready)
            .filter_map(|e| {
                let v = e.latest_label()?;
                if self.auto_update_attempted.contains(&(e.app.id.to_string(), v.clone())) { None } else { Some((e.app.id.to_string(), v)) }
            })
            .collect();
        for (id, version) in to_update {
            log::info!("auto-update: queuing update for {id} to {version}");
            self.auto_update_attempted.insert((id.clone(), version));
            self.send(Command::Install { app: id });
        }
        if self.caps.self_update
            && let Some(r) = &self.launcher_update
            && self.launcher_job.is_none()
        {
            let id = xiri_launcher_core::catalog::LAUNCHER_ID.to_string();
            let v = r.version_label();
            if !self.auto_update_attempted.contains(&(id.clone(), v.clone())) {
                log::info!("auto-update: queuing launcher self-update to {v}");
                self.auto_update_attempted.insert((id, v));
                self.send(Command::UpdateLauncher);
            }
        }
    }

    fn zoom_input(&mut self, ctx: &egui::Context) {
        use egui::gui_zoom::kb_shortcuts;
        let notes_open = matches!(self.dialog, Some(Dialog::Notes(_)));
        let (delta, zoom_in, zoom_out, reset) = ctx.input_mut(|i| {
            let delta = i.zoom_delta();
            let reset = notes_open && i.consume_shortcut(&kb_shortcuts::ZOOM_RESET);
            let zoom_in = notes_open && (i.consume_shortcut(&kb_shortcuts::ZOOM_IN) || i.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY));
            let zoom_out = notes_open && i.consume_shortcut(&kb_shortcuts::ZOOM_OUT);
            (delta, zoom_in, zoom_out, reset)
        });
        let delta = if delta.is_finite() && delta > 0.0 { delta } else { 1.0 };
        if notes_open {
            let step = match (zoom_in, zoom_out) {
                (true, false) => 0.1,
                (false, true) => -0.1,
                _ => 0.0,
            };
            self.notes_zoom = if reset { 1.0 } else { ((self.notes_zoom + step) * delta).clamp(0.5, 3.0) };
        } else if delta != 1.0 {
            ctx.set_zoom_factor((ctx.zoom_factor() * delta).clamp(0.2, 5.0));
        }
    }

    /// Draws the launcher.
    pub fn ui(&mut self, ui: &mut egui::Ui, host: &mut dyn Host) {
        let ctx = ui.ctx().clone();
        if host.title_bar() == TitleBar::MacOs && ctx.input_mut(|i| i.consume_key(egui::Modifiers::MAC_CMD, egui::Key::M)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        // Set the current language for this frame based on settings.
        let lang = effective_lang(&self.settings.language);
        set_current(lang);
        // `effective_lang` only picks a CJK language once its font has loaded.
        if lang.needs_cjk_font() && self.cjk_font != Some(lang) {
            theme::install_fonts(&ctx, Some(lang));
            self.cjk_font = Some(lang);
            self.fonts_ready = false;
        }
        if !self.fonts_ready {
            self.fonts_ready = true;
            ctx.request_repaint();
            return;
        }
        self.zoom_input(&ctx);
        if self.applied_theme != Some(self.settings.theme) {
            theme::apply(&ctx, self.settings.theme);
            self.applied_theme = Some(self.settings.theme);
        }
        let now = ctx.input(|i| i.time);
        if now >= self.motion_recheck {
            self.reduce_motion = host.reduce_motion();
            self.motion_recheck = now + motion::RECHECK_EVERY;
        }
        if self.applied_motion != Some(self.reduce_motion) {
            motion::apply(&ctx, self.reduce_motion);
            self.applied_motion = Some(self.reduce_motion);
        }
        self.discord_url = host.discord_url();
        let tokens = Tokens::get(&ctx);
        if self.entries.iter().any(|e| e.job.is_some()) || self.checking {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // The bars' separator lines are the hairlines under the header and over the footer.
        egui::Panel::top("header")
            .frame(egui::Frame::new().fill(tokens.bg))
            .exact_size(crate::views::HEADER_H)
            .resizable(false)
            .show(ui, |ui| self.header(ui, host.title_bar()));
        egui::Panel::bottom("footer")
            .frame(egui::Frame::new().fill(tokens.bg).inner_margin(egui::Margin::symmetric(20, 0)))
            .exact_size(crate::views::FOOTER_H)
            .resizable(false)
            .show(ui, |ui| self.footer(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(tokens.bg).inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 0 }))
            .show(ui, |ui| {
                self.toolbar(ui);
                if self.updates_panel_open {
                    let mut open = true;
                    egui::Window::new("Atualizações")
                        .id(egui::Id::new("xiri-updates-panel"))
                        .open(&mut open)
                        .resizable(true)
                        .default_width(580.0)
                        .show(&ctx, |panel| {
                            self.xiri_update_controls(panel);
                            self.destinia_controls(panel, host);
                        });
                    self.updates_panel_open = open;
                }
                ui.add_space(18.0);
                let ids = self.visible_ids();
                // The table is wider than a narrow window: let it scroll sideways too.
                let scroll = match self.settings.view {
                    ViewMode::Grid => egui::ScrollArea::vertical(),
                    ViewMode::Table => egui::ScrollArea::both(),
                };
                scroll.auto_shrink(false).show(ui, |ui| {
                    if ids.is_empty() {
                        ui.add_space(40.0);
                        ui.vertical_centered(|ui| {
                            crate::widgets::hud(ui, tl!("No apps match"), tokens.muted);
                        });
                    } else {
                        match self.settings.view {
                            ViewMode::Grid => self.grid(ui, &ids),
                            ViewMode::Table => self.table(ui, &ids),
                        }
                    }
                    ui.add_space(16.0);
                });
            });
        self.details_drawer(&ctx);
        self.dialogs(&ctx, host);
        self.draw_toasts(&ctx);
        if host.title_bar() == TitleBar::Custom {
            crate::widgets::window_edges(&ctx);
        }
    }

    /// The ids to show, filtered and sorted.
    pub(crate) fn visible_ids(&self) -> Vec<String> {
        let needle = self.search.trim().to_lowercase();
        let mut list: Vec<(usize, &AppEntry)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                self.in_filter(e, self.settings.filter)
                    && (needle.is_empty() || e.app.name.to_lowercase().contains(&needle) || e.app.tagline.to_lowercase().contains(&needle))
            })
            .collect();
        let platform = self.platform;
        let manage = self.caps.manage_apps;
        // The grid offers its own few orders (`views::grid_sort_now`); the table sorts by its columns.
        let grid = self.settings.view == ViewMode::Grid;
        let (sort, desc) = if grid { crate::views::grid_sort_now(&self.settings) } else { (self.settings.sort, self.settings.sort_descending) };
        let dir = |o: std::cmp::Ordering| if desc { o.reverse() } else { o };
        // Empty cells (not installed, no release) go last whichever way the column sorts.
        let opt = |a: Option<std::cmp::Ordering>, a_some: bool, b_some: bool| match (a_some, b_some) {
            (true, true) => dir(a.unwrap_or(std::cmp::Ordering::Equal)),
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (false, false) => std::cmp::Ordering::Equal,
        };
        let installed = |e: &AppEntry| e.installed.as_ref().and_then(|i| i.version.clone());
        let latest = |e: &AppEntry| e.release().and_then(|r| r.version.clone());
        list.sort_by(|(ia, a), (ib, b)| {
            let ord = match sort {
                SortKey::Suite => dir(ia.cmp(ib)),
                SortKey::Name => dir(a.app.name.cmp(&b.app.name)),
                SortKey::Status => {
                    dir(crate::model::status_rank(&a.status(platform, manage)).cmp(&crate::model::status_rank(&b.status(platform, manage))))
                }
                SortKey::Installed => {
                    let (x, y) = (installed(a), installed(b));
                    opt(x.as_ref().zip(y.as_ref()).map(|(x, y)| x.cmp_precedence(y)), x.is_some(), y.is_some())
                }
                SortKey::Latest => {
                    let (x, y) = (latest(a), latest(b));
                    opt(x.as_ref().zip(y.as_ref()).map(|(x, y)| x.cmp_precedence(y)), x.is_some(), y.is_some())
                }
                SortKey::Frequent => {
                    let opened = |e: &AppEntry| self.settings.launches.get(&e.app.id).copied().unwrap_or(0);
                    dir(opened(a).cmp(&opened(b)))
                }
                SortKey::Released => {
                    let at = |e: &AppEntry| e.release().and_then(|r| r.published_at);
                    let (x, y) = (at(a), at(b));
                    opt(x.zip(y).map(|(x, y)| x.cmp(&y)), x.is_some(), y.is_some())
                }
            };
            // Ties keep suite order.
            ord.then(ia.cmp(ib))
        });
        // The grid shows installed apps first, then the rest under "Not installed" (the sort holds
        // within each group; the sort is stable). The table keeps the order its column gives.
        if grid {
            list.sort_by_key(|(_, e)| !e.status(platform, manage).is_installed());
        }
        list.into_iter().map(|(_, e)| e.app.id.clone()).collect()
    }

    /// Opens an app, and counts it for "Frequently used".
    pub(crate) fn launch_app(&mut self, id: &str) {
        let opened = self.settings.launches.entry(id.to_string()).or_insert(0);
        *opened = opened.saturating_add(1);
        self.send(Command::Launch { app: id.to_string() });
    }

    /// Whether the app on screen under `id` is installed on this computer.
    pub(crate) fn is_installed(&self, id: &str) -> bool {
        self.entry(id).is_some_and(|e| e.status(self.platform, self.caps.manage_apps).is_installed())
    }

    /// "ArtCraft API", "GitHub" or "ArtCraft API and GitHub": the services behind the releases on
    /// screen right now. `None` until something has loaded.
    pub(crate) fn sources_label(&self) -> Option<String> {
        use xiri_launcher_core::protocol::Origin;
        let mut api = false;
        let mut github = false;
        for e in &self.entries {
            if matches!(e.latest, Some(LatestRelease::Found(_) | LatestRelease::None)) {
                match e.origin {
                    Some(Origin::ArtCraftApi) => api = true,
                    Some(Origin::GitHub) => github = true,
                    None => {}
                }
            }
        }
        match (api, github) {
            (true, true) => Some(crate::i18n::fmt(tl!("{a} and {b}"), &[("a", Origin::ArtCraftApi.label()), ("b", Origin::GitHub.label())])),
            (true, false) => Some(Origin::ArtCraftApi.label().to_string()),
            (false, true) => Some(Origin::GitHub.label().to_string()),
            (false, false) => None,
        }
    }

    pub(crate) fn count(&self, filter: Filter) -> usize {
        self.entries.iter().filter(|e| self.in_filter(e, filter)).count()
    }

    /// Whether `entry` belongs in `filter`. Hidden apps stay out of every list except Hidden.
    pub(crate) fn in_filter(&self, entry: &AppEntry, filter: Filter) -> bool {
        let hidden = self.settings.hidden.contains(&entry.app.id);
        let status = entry.status(self.platform, self.caps.manage_apps);
        match filter {
            Filter::Hidden => hidden,
            Filter::All => !hidden,
            Filter::Installed => !hidden && status.is_installed(),
            Filter::Updates => !hidden && status == AppStatus::UpdateAvailable,
            Filter::NotInstalled => !hidden && !status.is_installed(),
        }
    }

    fn draw_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let t = Tokens::get(ctx);
        let anchor = egui::vec2(-20.0, -(crate::views::FOOTER_H + 12.0));
        egui::Area::new(egui::Id::new("toasts")).anchor(egui::Align2::RIGHT_BOTTOM, anchor).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.set_max_width(380.0);
            let mut dismiss = None;
            for (i, toast) in self.toasts.iter().enumerate() {
                let accent = if toast.error { t.bad } else { t.good };
                let r = egui::Frame::new()
                    .fill(t.bg)
                    .stroke(egui::Stroke::new(1.0, t.line_strong))
                    .shadow(theme::shadow(&t))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, accent);
                            ui.add(egui::Label::new(egui::RichText::new(crate::i18n::msg(&toast.text)).color(t.ink)).wrap());
                        });
                    });
                if r.response.interact(egui::Sense::click()).clicked() {
                    dismiss = Some(i);
                }
                ui.add_space(6.0);
            }
            if let Some(i) = dismiss {
                self.toasts.remove(i);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xiri_launcher_core::xiri::AppInfo;
    struct Empty;
    impl Backend for Empty {
        fn catalog(&self) -> Vec<AppInfo> {
            Vec::new()
        }
        fn send(&mut self, _: Command) {}
        fn poll(&mut self) -> Vec<Event> {
            Vec::new()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { manage_apps: false, reveal_label: "", self_update: false }
        }
        fn platform(&self) -> Option<Platform> {
            None
        }
        fn now(&self) -> i64 {
            1
        }
    }
    #[test]
    fn dynamic_catalog_handles_empty_and_two_hundred_apps_without_fallback() {
        let ctx = egui::Context::default();
        let mut ui = LauncherUi::new(&ctx, Box::new(Empty), Settings::default());
        assert!(ui.entries.is_empty());
        let apps: Vec<_> = (0..200)
            .map(|i| {
                let mut a = AppInfo::from(&xiri_launcher_core::SUITE[0]);
                a.id = format!("app{i:03}");
                a.name = format!("App {i:03}");
                a.repo = format!("sugyua/{}", a.id);
                a
            })
            .collect();
        ui.handle(&ctx, Event::CatalogLoaded { apps: apps.clone(), warning: None });
        assert_eq!(ui.entries.len(), 200);
        assert!(!ui.visible_ids().iter().any(|s| s == "photocraft"));
        ui.search = "App 019".into();
        assert_eq!(ui.visible_ids(), vec!["app019"]);
        ui.settings.view = ViewMode::Table;
        assert_eq!(ui.visible_ids(), vec!["app019"]);
        ui.handle(&ctx, Event::CatalogLoaded { apps, warning: Some("offline".into()) });
        assert_eq!(ui.catalog_warning.as_deref(), Some("offline"));
        assert_eq!(ui.entries.len(), 200);
    }
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use xiri_launcher_core::platform::{Arch, Os};
    use xiri_launcher_core::protocol::{DestiniaReleaseInfo, Origin, PausedDownload};
    use xiri_launcher_core::status::InstallSource;
    use xiri_launcher_core::{Asset, Installed};

    use crate::settings::CheckEvery;

    type Sent = Rc<RefCell<Vec<Command>>>;
    type Events = Rc<RefCell<Vec<Event>>>;
    type Fixture = (egui::Context, LauncherUi, Sent, Events, Rc<Cell<i64>>);

    const WIN: Option<Platform> = Some(Platform { os: Os::Windows, arch: Arch::X64 });

    struct FakeBackend {
        catalog: Vec<AppInfo>,
        sent: Sent,
        events: Events,
        caps: Capabilities,
        platform: Option<Platform>,
        now: Rc<Cell<i64>>,
        dynamic: bool,
    }

    impl Backend for FakeBackend {
        fn dynamic_catalog(&self) -> bool {
            self.dynamic
        }
        fn catalog(&self) -> Vec<AppInfo> {
            self.catalog.clone()
        }
        fn send(&mut self, command: Command) {
            self.sent.borrow_mut().push(command);
        }
        fn poll(&mut self) -> Vec<Event> {
            std::mem::take(&mut self.events.borrow_mut())
        }
        fn capabilities(&self) -> Capabilities {
            self.caps
        }
        fn platform(&self) -> Option<Platform> {
            self.platform
        }
        fn now(&self) -> i64 {
            self.now.get()
        }
    }

    #[derive(Default)]
    struct FakeHost {
        notes: Vec<(String, String)>,
        quits: usize,
    }

    impl Host for FakeHost {
        fn notify(&mut self, title: &str, body: &str) {
            self.notes.push((title.into(), body.into()));
        }
        fn quit(&mut self) {
            self.quits += 1;
        }
    }

    fn caps(manage_apps: bool, self_update: bool) -> Capabilities {
        Capabilities { manage_apps, reveal_label: "Show", self_update }
    }

    fn app(id: &str, repo: &str) -> AppInfo {
        AppInfo {
            id: id.into(),
            name: id.into(),
            tagline: String::new(),
            repo: repo.into(),
            color: [0; 3],
            ink_light: [0; 3],
            ink_dark: [0; 3],
            default_branch: "main".into(),
            manifest: None,
            manifest_error: None,
        }
    }

    fn named(id: &str, name: &str, tagline: &str) -> AppInfo {
        AppInfo { name: name.into(), tagline: tagline.into(), ..app(id, &format!("other/{id}")) }
    }

    fn release(tag: &str, assets: &[&str]) -> Release {
        Release {
            tag: tag.into(),
            version: xiri_launcher_core::version::parse(tag),
            assets: assets.iter().map(|n| Asset { name: (*n).into(), size: 1, url: String::new(), sha256: None }).collect(),
            ..Release::default()
        }
    }

    fn installed(version: Option<&str>) -> Installed {
        Installed {
            version: version.and_then(xiri_launcher_core::version::parse),
            source: InstallSource::Launcher,
            location: String::new(),
            package: None,
        }
    }

    fn make_ui(apps: Vec<AppInfo>, caps: Capabilities, platform: Option<Platform>, settings: Settings) -> Fixture {
        let sent: Sent = Rc::default();
        let events: Events = Rc::default();
        let now = Rc::new(Cell::new(1_000));
        let backend = FakeBackend { catalog: apps, sent: sent.clone(), events: events.clone(), caps, platform, now: now.clone(), dynamic: false };
        let ctx = egui::Context::default();
        let ui = LauncherUi::new(&ctx, Box::new(backend), settings);
        (ctx, ui, sent, events, now)
    }

    fn plain_ui(apps: Vec<AppInfo>) -> Fixture {
        make_ui(apps, caps(true, false), WIN, Settings { language: "en".into(), ..Settings::default() })
    }

    /// Marks `id` detected and installed at `from`, with `to` published for Windows.
    fn set_versions(ui: &mut LauncherUi, id: &str, from: Option<&str>, to: &str) {
        let asset = format!("{id}-{}-windows-x64.msi", to.trim_start_matches('v'));
        let entry = ui.entry_mut(id).unwrap();
        entry.detected = true;
        entry.installed = from.map(|v| installed(Some(v)));
        entry.latest = Some(LatestRelease::Found(release(to, &[&asset])));
    }

    #[test]
    fn host_defaults_do_nothing_and_title_bar_defaults_to_native() {
        struct WebHost;
        impl Host for WebHost {}
        let mut host = WebHost;
        assert_eq!(TitleBar::default(), TitleBar::Native);
        assert_eq!(host.title_bar(), TitleBar::Native);
        assert!(!host.has_tray() && !host.has_desktops() && !host.reduce_motion());
        assert_eq!(host.login_item(), None);
        assert_eq!(host.set_login_item(true), Err("not supported here".to_string()));
        assert_eq!(host.pick_program(), None);
        assert_eq!(host.pick_folder(Some("/tmp")), None);
        assert_eq!(host.discord_url(), xiri_launcher_core::catalog::DISCORD_URL);
        host.notify("t", "b");
        host.quit();
    }

    #[test]
    fn dialog_keys_distinguish_kind_and_app() {
        assert_eq!(Dialog::Notes("a".into()).key(), ("notes", "a"));
        assert_eq!(Dialog::ConfirmUninstall("a".into()).key(), ("uninstall", "a"));
        assert_eq!(Dialog::Install { app: "a".into(), folder: "/x".into() }.key(), ("install", "a"));
        assert_eq!(Dialog::Replace { app: "a".into(), path: "/x".into() }.key(), ("replace", "a"));
        assert_eq!(Dialog::Associate("a".into()).key(), ("associate", "a"));
        assert_eq!(Dialog::Settings.key(), ("settings", ""));
        assert_eq!(Dialog::LauncherUpdate(release("v9.0.0", &[])).key(), ("launcher-update", "v9.0.0"));
        assert_ne!(Dialog::Notes("a".into()), Dialog::Associate("a".into()));
    }

    #[test]
    fn effective_lang_keeps_known_languages_and_falls_back_for_cjk_without_a_font() {
        assert_eq!(effective_lang("en"), crate::i18n::Lang::EN);
        assert_eq!(effective_lang("pt-BR"), crate::i18n::Lang::PT_BR);
        assert_eq!(effective_lang("de"), crate::i18n::Lang::DE);
        let zh = effective_lang("zh-CN");
        assert!(zh == crate::i18n::Lang::ZH_CN || zh == crate::i18n::Lang::EN, "CJK only with its font, else English: {zh:?}");
    }

    #[test]
    fn new_ui_starts_clean_and_migrates_the_removed_filter() {
        let settings = Settings { filter: Filter::Updates, language: "en".into(), ..Settings::default() };
        let apps = vec![app("alpha", "other/alpha"), app("beta", "other/beta")];
        let (_ctx, mut ui, _sent, _events, _now) = make_ui(apps, caps(true, false), WIN, settings);
        assert_eq!(ui.settings.filter, Filter::All, "the removed toolbar filter loads as All");
        assert_eq!(ui.entries.len(), 2);
        assert!(!ui.checking && !ui.destinia_busy && !ui.updates_panel_open && !ui.detail_zoom);
        assert!(ui.search.is_empty() && ui.toasts.is_empty() && ui.dialog.is_none() && ui.detail.is_none());
        assert_eq!(ui.notes_zoom, 1.0);
        assert_eq!(ui.update_count(), 0);
        assert!(!ui.busy());
        assert_eq!(ui.sources_label(), None);
        assert_eq!(ui.count(Filter::All), 2);
        assert_eq!(ui.entry("alpha").map(|e| e.app.id.as_str()), Some("alpha"));
        assert!(ui.entry("nope").is_none() && ui.entry_mut("nope").is_none());
        assert!(!ui.is_installed("alpha") && !ui.is_installed("nope"));
        ui.launcher_job = Some(JobPhase::Verifying);
        assert!(ui.busy(), "the launcher's own job counts as busy");
        ui.launcher_job = None;
        ui.entry_mut("beta").unwrap().job = Some(JobPhase::Waiting);
        assert!(ui.busy());
    }

    #[test]
    fn configure_sends_once_until_options_change_and_check_now_forces() {
        let (_ctx, mut ui, sent, _events, now) = plain_ui(vec![app("alpha", "other/alpha")]);
        ui.configure();
        ui.configure();
        assert_eq!(sent.borrow().len(), 1, "unchanged options are not resent");
        assert!(matches!(sent.borrow()[0], Command::Configure(_)));
        ui.settings.prereleases = true;
        ui.configure();
        assert_eq!(sent.borrow().len(), 2);
        ui.auto_update_attempted.insert(("alpha".into(), "2.0.0".into()));
        now.set(5_000);
        ui.check_now();
        assert!(ui.auto_update_attempted.is_empty(), "a manual check may retry auto-updates");
        assert_eq!(ui.last_detect, 5_000);
        assert_eq!(sent.borrow()[2..], [Command::CheckForUpdates { force: true }, Command::Detect]);
    }

    #[test]
    fn toasts_are_capped_at_four_and_errors_stay_longer() {
        let (ctx, mut ui, _sent, _events, _now) = plain_ui(vec![]);
        ui.toast(&ctx, "ok", false);
        ui.toast(&ctx, "bad", true);
        assert_eq!(ui.toasts[0].until, 4.5);
        assert_eq!(ui.toasts[1].until, 8.0);
        assert!(!ui.toasts[0].error && ui.toasts[1].error);
        for i in 0..4 {
            ui.toast(&ctx, format!("t{i}"), false);
        }
        assert_eq!(ui.toasts.len(), 4);
        assert_eq!(ui.toasts[0].text, "t0", "the oldest toasts fall off");
        ui.attach(&ctx);
        assert!(ui.toasts.is_empty(), "moving windows drops toasts timed on the old clock");
    }

    #[test]
    fn a_failed_latest_check_keeps_the_release_already_known() {
        let (ctx, mut ui, _sent, _events, _now) = plain_ui(vec![app("alpha", "other/alpha")]);
        let latest = |latest, from| Event::Latest { app: "alpha".into(), latest, from };
        assert!(ui.handle(&ctx, latest(LatestRelease::Found(release("v1.0.0", &[])), Origin::GitHub)));
        assert!(ui.handle(&ctx, latest(LatestRelease::Failed("offline".into()), Origin::ArtCraftApi)));
        let entry = ui.entry("alpha").unwrap();
        assert_eq!(entry.latest_label().as_deref(), Some("1.0.0"), "a failed check keeps the known release");
        assert_eq!(entry.origin, Some(Origin::GitHub), "and where it came from");
        assert!(ui.handle(&ctx, latest(LatestRelease::Found(release("v2.0.0", &[])), Origin::ArtCraftApi)));
        assert_eq!(ui.entry("alpha").unwrap().origin, Some(Origin::ArtCraftApi));
        assert!(ui.handle(&ctx, latest(LatestRelease::None, Origin::GitHub)));
        assert!(ui.entry("alpha").unwrap().release().is_none(), "no release at all does replace the known one");
        assert!(ui.handle(&ctx, Event::Latest { app: "ghost".into(), latest: LatestRelease::None, from: Origin::GitHub }));
        assert_eq!(ui.entries.len(), 1);
    }

    #[test]
    fn handle_applies_detection_progress_and_check_events() {
        let (ctx, mut ui, _sent, _events, _now) = plain_ui(vec![app("alpha", "other/alpha")]);
        assert!(ui.handle(&ctx, Event::Detected { app: "alpha".into(), installed: Some(installed(Some("1.0.0"))) }));
        assert!(ui.entry("alpha").unwrap().detected && ui.is_installed("alpha"));
        assert!(!ui.handle(&ctx, Event::Progress { app: "alpha".into(), phase: JobPhase::Verifying }));
        assert_eq!(ui.entry("alpha").unwrap().job, Some(JobPhase::Verifying));
        ui.dialog = Some(Dialog::Settings);
        assert!(!ui.handle(&ctx, Event::Progress { app: xiri_launcher_core::catalog::LAUNCHER_ID.into(), phase: JobPhase::Installing }));
        assert_eq!(ui.launcher_job, Some(JobPhase::Installing));
        assert_eq!(ui.dialog, Some(Dialog::Settings), "only the launcher-update dialog closes on progress");
        ui.dialog = Some(Dialog::LauncherUpdate(release("v9.0.0", &[])));
        ui.handle(&ctx, Event::Progress { app: xiri_launcher_core::catalog::LAUNCHER_ID.into(), phase: JobPhase::Verifying });
        assert!(ui.dialog.is_none());
        assert!(!ui.handle(&ctx, Event::Paused { app: "alpha".into(), download: Some(PausedDownload { done: 3, total: 9 }) }));
        assert_eq!(ui.entry("alpha").unwrap().paused, Some(PausedDownload { done: 3, total: 9 }));
        assert!(!ui.handle(&ctx, Event::ReadyToInstall { app: "alpha".into(), ready: true }));
        assert!(ui.entry("alpha").unwrap().ready);
        assert!(!ui.handle(&ctx, Event::Occupied { app: "alpha".into(), path: "/games/alpha".into() }));
        assert_eq!(ui.dialog, Some(Dialog::Replace { app: "alpha".into(), path: "/games/alpha".into() }));
        let notice = xiri_launcher_core::feed::Notice { id: "n1".into(), title: "Hi".into(), body: "Body".into(), link: None, created_at: None };
        assert!(!ui.handle(&ctx, Event::Notices { announcements: vec![notice.clone()], alerts: vec![] }));
        assert_eq!(ui.announcements, vec![notice]);
        assert!(ui.alerts.is_empty());
        assert!(ui.handle(&ctx, Event::Screenshot { app: "alpha".into(), key: "lead".into(), result: Ok(vec![1, 2]) }));
        assert!(matches!(ui.pictures.get(&("alpha".into(), "lead".into())), Some(crate::details::Picture::Ready(_))));
        assert!(ui.handle(&ctx, Event::Screenshot { app: "alpha".into(), key: "lead".into(), result: Err("nope".into()) }));
        assert!(matches!(ui.pictures.get(&("alpha".into(), "lead".into())), Some(crate::details::Picture::Failed(_))));
        assert!(!ui.handle(&ctx, Event::CheckStarted));
        assert!(ui.checking);
        assert!(ui.handle(&ctx, Event::CheckFinished { at: 42, source: Source::Cache, rate_limited_until: Some(99) }));
        assert!(!ui.checking);
        assert_eq!(ui.settings.last_check, Some(42));
        assert_eq!(ui.last_source, Some(Source::Cache));
        assert_eq!(ui.rate_limited_until, Some(99));
    }

    #[test]
    fn catalog_reload_keeps_entry_state_and_warns() {
        let (ctx, mut ui, _sent, _events, _now) = plain_ui(vec![named("alpha", "Alpha", ""), named("beta", "Beta", "")]);
        set_versions(&mut ui, "alpha", Some("1.0.0"), "v2.0.0");
        ui.entry_mut("alpha").unwrap().job = Some(JobPhase::Waiting);
        let apps = vec![named("alpha", "Alpha Renamed", ""), named("gamma", "Gamma", "")];
        assert!(ui.handle(&ctx, Event::CatalogLoaded { apps, warning: Some("offline catalog".into()) }));
        assert_eq!(ui.entries.len(), 2);
        assert!(ui.entry("beta").is_none(), "apps gone from the catalog leave the list");
        let alpha = ui.entry("alpha").unwrap();
        assert_eq!(alpha.app.name, "Alpha Renamed");
        assert!(alpha.detected && alpha.installed.is_some() && alpha.job.is_some(), "known state survives a reload");
        assert_eq!(alpha.latest_label().as_deref(), Some("2.0.0"));
        assert!(!ui.entry("gamma").unwrap().detected);
        assert_eq!(ui.catalog_warning.as_deref(), Some("offline catalog"));
        assert_eq!(ui.toasts.len(), 1);
        assert!(ui.toasts[0].error && ui.toasts[0].text == "offline catalog");
    }

    #[test]
    fn job_finished_toasts_say_what_was_called_off() {
        let (ctx, mut ui, _sent, _events, _now) = plain_ui(vec![app("alpha", "other/alpha")]);
        let finish = |ui: &mut LauncherUi, app: &str, result: Result<String, String>| {
            ui.toasts.clear();
            assert!(ui.handle(&ctx, Event::JobFinished { app: app.into(), result }));
        };
        ui.entry_mut("alpha").unwrap().job = Some(JobPhase::Downloading { done: 1, total: 2 });
        finish(&mut ui, "alpha", Ok("Installed".into()));
        assert_eq!(ui.toasts.len(), 1);
        assert_eq!(ui.toasts[0].text, "Installed");
        assert!(!ui.toasts[0].error && ui.entry("alpha").unwrap().job.is_none());
        finish(&mut ui, "alpha", Err(PAUSED.into()));
        assert!(ui.toasts.is_empty(), "the paused card says it all");
        ui.entry_mut("alpha").unwrap().job = Some(JobPhase::Downloading { done: 1, total: 2 });
        finish(&mut ui, "alpha", Err(CANCELLED.into()));
        let download = ui.toasts[0].text.clone();
        assert!(!ui.toasts[0].error && !download.is_empty());
        for phase in [JobPhase::Waiting, JobPhase::Removing] {
            ui.entry_mut("alpha").unwrap().job = Some(phase);
            finish(&mut ui, "alpha", Err(CANCELLED.into()));
            assert_ne!(ui.toasts[0].text, download, "a removal called off is not a download called off");
        }
        ui.launcher_job = Some(JobPhase::Downloading { done: 1, total: 2 });
        finish(&mut ui, xiri_launcher_core::catalog::LAUNCHER_ID, Err(CANCELLED.into()));
        assert_ne!(ui.toasts[0].text, download);
        assert!(ui.launcher_job.is_none());
        finish(&mut ui, "alpha", Err(INSTALL_CANCELLED.into()));
        let dropped = ui.toasts[0].text.clone();
        ui.entry_mut("alpha").unwrap().ready = true;
        finish(&mut ui, "alpha", Err(INSTALL_CANCELLED.into()));
        assert_ne!(ui.toasts[0].text, dropped, "a kept download is mentioned");
        finish(&mut ui, "alpha", Err("boom".into()));
        assert!(ui.toasts[0].error && ui.toasts[0].text == "boom");
        ui.dialog = Some(Dialog::Replace { app: "alpha".into(), path: "/x".into() });
        finish(&mut ui, "alpha", Err("occupied".into()));
        assert!(ui.toasts.is_empty(), "the Replace dialog says it all");
        finish(&mut ui, "beta", Err("occupied".into()));
        assert_eq!(ui.toasts.len(), 1, "another app's failure still toasts");
    }

    #[test]
    fn launcher_update_asks_once_per_version_unless_automatic() {
        let (ctx, mut ui, _sent, _events, _now) = make_ui(vec![], caps(true, true), WIN, Settings { language: "en".into(), ..Settings::default() });
        assert!(ui.handle(&ctx, Event::LauncherUpdate(release("v9.0.0", &[]))));
        assert!(matches!(ui.dialog, Some(Dialog::LauncherUpdate(_))));
        ui.dialog = None;
        assert!(!ui.handle(&ctx, Event::LauncherUpdate(release("v9.0.0", &[]))), "the same version is not fresh again");
        assert!(ui.dialog.is_none(), "and does not ask again");
        ui.dialog = Some(Dialog::Settings);
        assert!(ui.handle(&ctx, Event::LauncherUpdate(release("v9.1.0", &[]))));
        assert_eq!(ui.dialog, Some(Dialog::Settings), "an open dialog is not replaced");
        ui.dialog = None;
        ui.launcher_job = Some(JobPhase::Verifying);
        assert!(ui.handle(&ctx, Event::LauncherUpdate(release("v9.2.0", &[]))));
        assert!(ui.dialog.is_none(), "no asking while the update is already running");
        ui.launcher_job = None;
        ui.settings.auto_update = true;
        assert!(ui.handle(&ctx, Event::LauncherUpdate(release("v9.3.0", &[]))));
        assert!(ui.dialog.is_none(), "automatic updates install without asking");
        assert_eq!(ui.launcher_update.map(|r| r.tag), Some("v9.3.0".to_string()));
    }

    #[test]
    fn destinia_events_clear_busy_and_toast() {
        let (ctx, mut ui, _sent, _events, _now) = plain_ui(vec![]);
        ui.destinia_busy = true;
        assert!(ui.handle(&ctx, Event::DestiniaInstalled(Ok("done".into()))));
        assert!(!ui.destinia_busy && ui.toasts[0].text == "done" && !ui.toasts[0].error);
        ui.destinia_busy = true;
        assert!(ui.handle(&ctx, Event::DestiniaDownloaded(Ok("/dl/destinia.zip".into()))));
        assert!(!ui.destinia_busy);
        assert_eq!(ui.destinia_zip.as_deref(), Some("/dl/destinia.zip"));
        assert!(!ui.toasts.last().unwrap().error);
        ui.destinia_busy = true;
        assert!(ui.handle(&ctx, Event::DestiniaDownloaded(Err("bad hash".into()))));
        assert!(!ui.destinia_busy && ui.toasts.last().unwrap().error);
        assert_eq!(ui.destinia_zip.as_deref(), Some("/dl/destinia.zip"), "a failed download keeps the earlier zip");
        assert!(ui.handle(&ctx, Event::DestiniaInstalled(Err("no".into()))));
        assert!(ui.toasts.last().unwrap().error);
    }

    #[test]
    fn filters_counts_and_sources_skip_hidden_apps() {
        let apps = vec![app("alpha", "other/alpha"), app("beta", "other/beta"), app("gamma", "other/gamma"), app("delta", "other/delta")];
        let (_ctx, mut ui, _sent, _events, _now) = plain_ui(apps);
        set_versions(&mut ui, "alpha", Some("1.0.0"), "v2.0.0");
        set_versions(&mut ui, "beta", Some("1.0.0"), "v1.0.0");
        set_versions(&mut ui, "gamma", None, "v1.0.0");
        set_versions(&mut ui, "delta", Some("1.0.0"), "v2.0.0");
        ui.entry_mut("alpha").unwrap().origin = Some(Origin::ArtCraftApi);
        ui.entry_mut("gamma").unwrap().origin = Some(Origin::GitHub);
        ui.settings.hidden.insert("delta".into());
        assert_eq!(ui.count(Filter::All), 3);
        assert_eq!(ui.count(Filter::Installed), 2);
        assert_eq!(ui.count(Filter::Updates), 1);
        assert_eq!(ui.count(Filter::NotInstalled), 1);
        assert_eq!(ui.count(Filter::Hidden), 1);
        assert_eq!(ui.update_count(), 1, "the badge matches the Updates list, hidden apps out");
        assert!(ui.is_installed("alpha") && !ui.is_installed("gamma"));
        let label = ui.sources_label().unwrap();
        assert!(label.contains("ArtCraft API") && label.contains("GitHub"), "{label}");
        ui.entry_mut("gamma").unwrap().latest = Some(LatestRelease::Failed("offline".into()));
        assert_eq!(ui.sources_label().as_deref(), Some("ArtCraft API"));
        ui.entry_mut("alpha").unwrap().latest = Some(LatestRelease::Failed("offline".into()));
        assert_eq!(ui.sources_label(), None, "failed answers name no source");
    }

    #[test]
    fn visible_ids_searches_and_sorts_every_column() {
        let apps = vec![
            named("beta", "Beta", "photo editor"),
            named("alpha", "Alpha", "music"),
            named("gamma", "Gamma", "photo viewer"),
            named("delta", "Delta", ""),
        ];
        let (_ctx, mut ui, _sent, _events, _now) = plain_ui(apps);
        set_versions(&mut ui, "beta", Some("1.0.0"), "v1.0.0");
        set_versions(&mut ui, "alpha", Some("2.0.0"), "v3.0.0");
        set_versions(&mut ui, "gamma", None, "v1.5.0");
        let delta = ui.entry_mut("delta").unwrap();
        delta.detected = true;
        delta.installed = Some(installed(None));
        for (id, at) in [("beta", 100), ("alpha", 300), ("gamma", 200)] {
            if let Some(LatestRelease::Found(r)) = &mut ui.entry_mut(id).unwrap().latest {
                r.published_at = Some(at);
            }
        }
        ui.search = " PHOTO ".into();
        assert_eq!(ui.visible_ids(), vec!["beta", "gamma"], "search trims, ignores case and reads taglines");
        ui.search.clear();
        assert_eq!(ui.visible_ids(), vec!["alpha", "beta", "delta", "gamma"], "the grid puts installed apps first, by name");
        ui.settings.view = ViewMode::Table;
        let sorted = |ui: &mut LauncherUi, sort: SortKey, desc: bool| {
            ui.settings.sort = sort;
            ui.settings.sort_descending = desc;
            ui.visible_ids()
        };
        assert_eq!(sorted(&mut ui, SortKey::Name, false), vec!["alpha", "beta", "delta", "gamma"]);
        assert_eq!(sorted(&mut ui, SortKey::Name, true), vec!["gamma", "delta", "beta", "alpha"]);
        assert_eq!(sorted(&mut ui, SortKey::Suite, false), vec!["beta", "alpha", "gamma", "delta"]);
        assert_eq!(sorted(&mut ui, SortKey::Suite, true), vec!["delta", "gamma", "alpha", "beta"]);
        assert_eq!(sorted(&mut ui, SortKey::Installed, false), vec!["beta", "alpha", "gamma", "delta"], "empty cells last");
        assert_eq!(sorted(&mut ui, SortKey::Installed, true), vec!["alpha", "beta", "gamma", "delta"], "empty cells last either way");
        assert_eq!(sorted(&mut ui, SortKey::Latest, false), vec!["beta", "gamma", "alpha", "delta"]);
        assert_eq!(sorted(&mut ui, SortKey::Latest, true), vec!["alpha", "gamma", "beta", "delta"]);
        assert_eq!(sorted(&mut ui, SortKey::Released, false), vec!["beta", "gamma", "alpha", "delta"]);
        assert_eq!(sorted(&mut ui, SortKey::Released, true), vec!["alpha", "gamma", "beta", "delta"]);
        assert_eq!(sorted(&mut ui, SortKey::Status, false), vec!["alpha", "delta", "beta", "gamma"], "updates first");
        ui.settings.launches.insert("alpha".into(), 5);
        ui.settings.launches.insert("beta".into(), 5);
        ui.settings.launches.insert("gamma".into(), 9);
        assert_eq!(sorted(&mut ui, SortKey::Frequent, true), vec!["gamma", "beta", "alpha", "delta"], "ties keep suite order");
        assert_eq!(sorted(&mut ui, SortKey::Frequent, false), vec!["delta", "beta", "alpha", "gamma"]);
        ui.settings.filter = Filter::Hidden;
        ui.settings.hidden.insert("beta".into());
        assert_eq!(ui.visible_ids(), vec!["beta"]);
    }

    #[test]
    fn install_app_asks_for_a_folder_only_where_it_can() {
        let apps = vec![app("destinia", "sugyua/destinia"), app("alpha", "other/alpha"), app("beta", "other/beta")];
        let (_ctx, mut ui, sent, _events, _now) = plain_ui(apps);
        assert!(ui.custom_install_folders());
        ui.settings.install_locations.per_app.insert("alpha".into(), "/games/alpha".into());
        ui.install_app("alpha");
        assert_eq!(ui.dialog, Some(Dialog::Install { app: "alpha".into(), folder: "/games/alpha".into() }), "the saved folder is offered");
        assert!(sent.borrow().is_empty());
        ui.dialog = None;
        ui.install_app("destinia");
        assert!(ui.dialog.is_none(), "sugyua apps install straight away");
        ui.entry_mut("beta").unwrap().installed = Some(installed(Some("1.0.0")));
        ui.install_app("beta");
        assert!(ui.dialog.is_none(), "updates keep their folder");
        ui.install_app("ghost");
        assert!(ui.dialog.is_none(), "an unknown app does nothing");
        assert_eq!(sent.borrow().as_slice(), [Command::Install { app: "destinia".into() }, Command::Install { app: "beta".into() }]);
        ui.dynamic_catalog = true;
        assert!(!ui.custom_install_folders());
        ui.dynamic_catalog = false;
        ui.caps.manage_apps = false;
        assert!(!ui.custom_install_folders());
        ui.caps.manage_apps = true;
        ui.platform = None;
        assert!(!ui.custom_install_folders());
        ui.platform = Some(Platform { os: Os::FreeBsd, arch: Arch::X64 });
        assert!(!ui.custom_install_folders());
        for os in [Os::Windows, Os::MacOs, Os::Linux] {
            ui.platform = Some(Platform { os, arch: Arch::Arm64 });
            assert!(ui.custom_install_folders(), "{os:?}");
        }
    }

    #[test]
    fn launch_app_counts_openings_without_overflowing() {
        let (_ctx, mut ui, sent, _events, _now) = plain_ui(vec![app("alpha", "other/alpha")]);
        ui.launch_app("alpha");
        ui.launch_app("alpha");
        assert_eq!(ui.settings.launches.get("alpha"), Some(&2));
        ui.settings.launches.insert("alpha".into(), u32::MAX);
        ui.launch_app("alpha");
        assert_eq!(ui.settings.launches.get("alpha"), Some(&u32::MAX));
        assert_eq!(sent.borrow().len(), 3);
        assert!(sent.borrow().iter().all(|c| *c == Command::Launch { app: "alpha".into() }));
    }

    #[test]
    fn auto_updates_queue_each_version_once() {
        let apps = vec![app("alpha", "other/alpha"), app("beta", "other/beta"), app("gamma", "other/gamma"), app("delta", "other/delta")];
        let settings = Settings { language: "en".into(), auto_update: true, ..Settings::default() };
        let (_ctx, mut ui, sent, _events, _now) = make_ui(apps, caps(true, true), WIN, settings);
        for id in ["alpha", "beta", "gamma", "delta"] {
            set_versions(&mut ui, id, Some("1.0.0"), "v2.0.0");
        }
        ui.entry_mut("beta").unwrap().ready = true;
        ui.entry_mut("gamma").unwrap().job = Some(JobPhase::Waiting);
        ui.settings.hidden.insert("delta".into());
        ui.launcher_update = Some(release("v9.0.0", &[]));
        ui.trigger_auto_updates();
        assert_eq!(sent.borrow().as_slice(), [Command::Install { app: "alpha".into() }, Command::UpdateLauncher], "ready, busy and hidden apps wait");
        ui.trigger_auto_updates();
        assert_eq!(sent.borrow().len(), 2, "each version is queued once per session");
        ui.auto_update_attempted.clear();
        ui.launcher_job = Some(JobPhase::Verifying);
        ui.trigger_auto_updates();
        assert_eq!(sent.borrow().len(), 3, "the app retries, the running launcher update does not queue again");
        ui.settings.auto_update = false;
        ui.auto_update_attempted.clear();
        ui.trigger_auto_updates();
        assert_eq!(sent.borrow().len(), 3);
        ui.settings.auto_update = true;
        ui.caps.manage_apps = false;
        ui.trigger_auto_updates();
        assert_eq!(sent.borrow().len(), 3, "a backend that cannot manage apps queues nothing");
    }

    #[test]
    fn update_notifications_fire_once_per_version() {
        let (_ctx, mut ui, _sent, _events, _now) = plain_ui(vec![named("alpha", "Alpha", ""), named("beta", "Beta", "")]);
        set_versions(&mut ui, "alpha", Some("1.0.0"), "v2.0.0");
        let mut host = FakeHost::default();
        ui.announce_updates(&mut host);
        assert_eq!(host.notes.len(), 1);
        assert!(host.notes[0].0.contains("Alpha") && host.notes[0].0.contains("2.0.0"), "{}", host.notes[0].0);
        ui.announce_updates(&mut host);
        assert_eq!(host.notes.len(), 1, "the same version is announced once");
        set_versions(&mut ui, "beta", Some("1.0.0"), "v3.0.0");
        set_versions(&mut ui, "alpha", Some("1.0.0"), "v2.1.0");
        ui.announce_updates(&mut host);
        assert_eq!(host.notes.len(), 2, "several fresh updates share one notification");
        assert!(host.notes[1].1.contains("Alpha 2.1.0") && host.notes[1].1.contains("Beta 3.0.0"), "{}", host.notes[1].1);
        ui.settings.notify = false;
        set_versions(&mut ui, "alpha", Some("1.0.0"), "v2.2.0");
        ui.announce_updates(&mut host);
        assert_eq!(host.notes.len(), 2);
        assert_eq!(ui.settings.notified.get("alpha").map(String::as_str), Some("2.2.0"), "still recorded, so turning notify on does not replay it");
    }

    #[test]
    fn logic_starts_once_rescans_and_announces_destinia() {
        let settings = Settings { language: "en".into(), check_every: CheckEvery::Never, last_check: Some(1_000), ..Settings::default() };
        let (ctx, mut ui, sent, events, now) = make_ui(vec![app("alpha", "other/alpha")], caps(true, false), WIN, settings);
        let mut host = FakeHost::default();
        ui.logic(&ctx, &mut host);
        assert_eq!(sent.borrow().len(), 3);
        assert!(matches!(sent.borrow()[0], Command::Configure(_)));
        assert_eq!(sent.borrow()[1..], [Command::CheckForUpdates { force: false }, Command::DestiniaCheck]);
        assert!(ui.destinia_busy);
        assert_eq!(ui.last_detect, 1_000);
        ui.logic(&ctx, &mut host);
        assert_eq!(sent.borrow().len(), 3, "startup work runs once");
        now.set(1_000 + RESCAN_EVERY);
        ui.logic(&ctx, &mut host);
        assert_eq!(sent.borrow().last(), Some(&Command::Detect), "installed apps are looked at again now and then");
        let info = |tag: &str| DestiniaReleaseInfo { tag: tag.into(), asset: "destinia.zip".into(), size: 7 };
        events.borrow_mut().push(Event::DestiniaChecked(Ok(info("v0.5.7"))));
        ui.logic(&ctx, &mut host);
        assert!(!ui.destinia_busy);
        assert_eq!(host.notes.len(), 1);
        assert!(host.notes[0].1.contains("v0.5.7"), "{}", host.notes[0].1);
        events.borrow_mut().push(Event::DestiniaChecked(Ok(info("v0.5.7"))));
        ui.logic(&ctx, &mut host);
        assert_eq!(host.notes.len(), 1, "the same Destinia release is announced once");
        ui.settings.notify = false;
        events.borrow_mut().push(Event::DestiniaChecked(Ok(info("v0.5.8"))));
        ui.logic(&ctx, &mut host);
        assert_eq!(host.notes.len(), 1);
        assert_eq!(ui.settings.notified.get("destinia-private").map(String::as_str), Some("v0.5.8"));
        events.borrow_mut().push(Event::LauncherRestarting);
        ui.logic(&ctx, &mut host);
        assert_eq!(host.quits, 1);
        ui.logic(&ctx, &mut host);
        assert_eq!(host.quits, 1, "restart is requested once");
    }

}

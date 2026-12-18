//! Xiri's backend. Network and disk work run away from egui's frame thread.
use crate::destinia_updates;
#[cfg(windows)]
use crate::http::Transfer;
use crate::http::{Http, Stop};
use crate::source::{GitHubSource, ReleaseSource};
use crate::xiri_repositories::{self, CatalogCache};
use crate::xiri_self_update;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(windows)]
use xiri_launcher_core::protocol::JobPhase;
use xiri_launcher_core::protocol::{Backend, Capabilities, Command, DestiniaReleaseInfo, Event, LatestRelease, Origin, Source};
#[cfg(windows)]
use xiri_launcher_core::xiri::package_asset;
use xiri_launcher_core::xiri::{AppInfo, EntryKind, PackageEntry};
use xiri_launcher_core::{Arch, InstallSource, Installed, Os, Platform, Release};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LocalApp {
    app: AppInfo,
    installed: Installed,
    entry: PackageEntry,
    managed: bool,
}
struct Shared {
    events: Mutex<Vec<Event>>,
    catalog: Mutex<CatalogCache>,
    installed: Mutex<BTreeMap<String, LocalApp>>,
    releases: Mutex<BTreeMap<String, Release>>,
    jobs: Mutex<BTreeMap<String, Arc<Stop>>>,
    processes: Mutex<BTreeMap<String, std::process::Child>>,
    checking: AtomicBool,
    destinia_busy: AtomicBool,
    xiri_busy: AtomicBool,
    xiri_latest: Mutex<Option<Release>>,
    destinia_latest: Mutex<Option<DestiniaReleaseInfo>>,
    destinia_download: Mutex<Option<PathBuf>>,
    warning: Mutex<Option<String>>,
    wake: Box<dyn Fn() + Send + Sync>,
    root: PathBuf,
}
impl Shared {
    fn emit(&self, event: Event) {
        self.events.lock().unwrap_or_else(PoisonError::into_inner).push(event);
        (self.wake)();
    }
    fn commit_local(&self, id: &str, local: Option<LocalApp>) -> Result<(), String> {
        let mut installed = self.installed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = installed.clone();
        match local {
            Some(local) => {
                next.insert(id.into(), local);
            }
            None => {
                next.remove(id);
            }
        }
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        crate::paths::write_atomic(&self.root.join("installed-xiri.json"), &bytes)?;
        *installed = next;
        Ok(())
    }
    fn app(&self, id: &str) -> Option<AppInfo> {
        self.catalog
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .apps
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .or_else(|| self.installed.lock().unwrap_or_else(PoisonError::into_inner).get(id).map(|a| a.app.clone()))
    }
    fn busy(&self, id: &str) -> bool {
        let mut processes = self.processes.lock().unwrap_or_else(PoisonError::into_inner);
        match processes.get_mut(id) {
            Some(child) => !matches!(child.try_wait(), Ok(Some(_))),
            None => false,
        }
    }
    fn detected(&self) {
        let mut apps = self.catalog.lock().unwrap_or_else(PoisonError::into_inner).apps.clone();
        let installed = self.installed.lock().unwrap_or_else(PoisonError::into_inner);
        for local in installed.values() {
            if !apps.iter().any(|a| a.id == local.app.id) {
                apps.push(local.app.clone());
            }
        }
        for app in apps {
            self.emit(Event::Detected {
                app: app.id.clone(),
                installed: installed.get(&app.id).filter(|l| Path::new(&l.installed.location).is_file()).map(|l| l.installed.clone()),
            });
        }
    }
    fn catalog_event(&self, warning: Option<String>) {
        if warning.is_some() {
            *self.warning.lock().unwrap_or_else(PoisonError::into_inner) = warning;
        }
        let warning = self.warning.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let mut apps = self.catalog.lock().unwrap_or_else(PoisonError::into_inner).apps.clone();
        for local in self.installed.lock().unwrap_or_else(PoisonError::into_inner).values() {
            if !apps.iter().any(|a| a.id == local.app.id) {
                apps.push(local.app.clone());
            }
        }
        self.emit(Event::CatalogLoaded { apps, warning });
        self.detected();
    }
}

pub struct XiriBackend {
    shared: Arc<Shared>,
}
fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    use std::io::Read;
    std::fs::File::open(path)
        .ok()
        .and_then(|file| {
            let mut bytes = Vec::new();
            file.take(16 * 1024 * 1024 + 1).read_to_end(&mut bytes).ok()?;
            if bytes.len() > 16 * 1024 * 1024 {
                return None;
            }
            serde_json::from_slice(&bytes).ok()
        })
        .unwrap_or_default()
}
impl XiriBackend {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let root = dirs::data_local_dir().map(|p| p.join("Xiri Launcher"));
        let failure = root.is_none();
        let root = root.unwrap_or_default();
        let shared = Arc::new(Shared {
            events: Mutex::new(Vec::new()),
            catalog: Mutex::new(if failure { CatalogCache::default() } else { read_json(&root.join("catalog-xiri.json")) }),
            installed: Mutex::new(if failure { BTreeMap::new() } else { read_json(&root.join("installed-xiri.json")) }),
            releases: Mutex::new(BTreeMap::new()),
            jobs: Mutex::new(BTreeMap::new()),
            processes: Mutex::new(BTreeMap::new()),
            checking: AtomicBool::new(false),
            destinia_busy: AtomicBool::new(false),
            xiri_busy: AtomicBool::new(false),
            xiri_latest: Mutex::new(None),
            destinia_latest: Mutex::new(None),
            destinia_download: Mutex::new(None),
            warning: Mutex::new(None),
            wake: Box::new(wake),
            root,
        });
        {
            let mut cache = shared.catalog.lock().unwrap_or_else(PoisonError::into_inner);
            cache.apps.retain(AppInfo::trusted);
            cache.apps.truncate(2000);
        }
        shared.catalog_event(if failure { Some("Pasta de dados do Windows indisponível".into()) } else { None });
        Self { shared }
    }
    fn check(&self) {
        if self.shared.root.as_os_str().is_empty() {
            return;
        }
        if self.shared.checking.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            shared.emit(Event::CheckStarted);
            let answer = Http::new().and_then(|http| {
                let old = shared.catalog.lock().unwrap_or_else(PoisonError::into_inner).clone();
                match xiri_repositories::refresh(&http, &old) {
                    Ok(next) => {
                        let bytes = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
                        crate::paths::write_atomic(&shared.root.join("catalog-xiri.json"), &bytes)?;
                        *shared.catalog.lock().unwrap_or_else(PoisonError::into_inner) = next;
                        *shared.warning.lock().unwrap_or_else(PoisonError::into_inner) = None;
                        shared.catalog_event(None);
                    }
                    Err(e) => shared.catalog_event(Some(e)),
                }
                let source = GitHubSource::new(http, shared.root.join("releases-xiri.json"));
                let apps = shared.catalog.lock().unwrap_or_else(PoisonError::into_inner).apps.clone();
                for app in apps {
                    let answer = source.latest(&app.repo, false);
                    if let Some(icon) = app.manifest.as_ref().and_then(|m| m.icon.as_ref())
                        && let Ok(Some(bytes)) = Http::new()
                            .and_then(|http| http.get_bytes(&format!("https://raw.githubusercontent.com/{}/HEAD/{icon}", app.repo), 512 * 1024))
                    {
                        shared.emit(Event::AppIcon { app: app.id.clone(), bytes });
                    }
                    if let LatestRelease::Found(r) = &answer.latest {
                        shared.releases.lock().unwrap_or_else(PoisonError::into_inner).insert(app.id.clone(), r.clone());
                    }
                    shared.emit(Event::Latest { app: app.id, latest: answer.latest, from: Origin::GitHub });
                }
                source.save();
                Ok(())
            });
            if let Err(e) = answer {
                shared.catalog_event(Some(e));
            }
            match xiri_self_update::latest() {
                Ok(Some(release)) => {
                    *shared.xiri_latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(release.clone());
                    shared.emit(Event::LauncherUpdate(release));
                }
                Ok(None) => {}
                Err(e) => log::info!("Xiri self-update check: {e}"),
            }
            shared.emit(Event::CheckFinished { at: crate::now(), source: Source::GitHubApi, rate_limited_until: None });
            shared.checking.store(false, Ordering::SeqCst);
        });
    }
    fn update_xiri(&self) {
        if self.shared.xiri_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let release = shared.xiri_latest.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let result = match release {
                Some(release)
                    if !shared.destinia_busy.load(Ordering::SeqCst) && shared.jobs.lock().unwrap_or_else(PoisonError::into_inner).is_empty() =>
                {
                    xiri_self_update::schedule(&release, &shared.root, |phase| {
                        shared.emit(Event::Progress { app: xiri_launcher_core::catalog::LAUNCHER_ID.to_string(), phase });
                    })
                }
                Some(_) => Err("Feche programas e conclua outros downloads antes de atualizar o Xiri".into()),
                None => Err("Nenhuma atualização mais recente do Xiri foi encontrada. Verifique as versões primeiro.".into()),
            };
            shared.xiri_busy.store(false, Ordering::SeqCst);
            match result {
                Ok(()) => shared.emit(Event::LauncherRestarting),
                Err(error) => shared.emit(Event::JobFinished { app: xiri_launcher_core::catalog::LAUNCHER_ID.into(), result: Err(error) }),
            }
        });
    }
    fn check_destinia(&self) {
        if self.shared.destinia_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let result = destinia_updates::check();
            *shared.destinia_latest.lock().unwrap_or_else(PoisonError::into_inner) = result.as_ref().ok().cloned();
            shared.emit(Event::DestiniaChecked(result));
            shared.destinia_busy.store(false, Ordering::SeqCst);
        });
    }
    fn download_destinia(&self) {
        if self.shared.destinia_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let release = shared.destinia_latest.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let result = match release {
                Some(release) => destinia_updates::download(&shared.root, &release),
                None => Err("Verifique primeiro a versao do Destinia".into()),
            };
            if let Ok(path) = &result {
                *shared.destinia_download.lock().unwrap_or_else(PoisonError::into_inner) = Some(path.clone());
            }
            shared.emit(Event::DestiniaDownloaded(result.map(|p| p.display().to_string())));
            shared.destinia_busy.store(false, Ordering::SeqCst);
        });
    }
    fn install_destinia(&self, folder: String, tag: String) {
        if self.shared.destinia_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let release = shared.destinia_latest.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let result = match release {
                Some(release) if release.tag == tag => destinia_updates::install(&shared.root, Path::new(&folder), &release),
                _ => Err("A versão do Destinia mudou. Verifique novamente antes de instalar.".into()),
            };
            shared.emit(Event::DestiniaInstalled(result));
            shared.destinia_busy.store(false, Ordering::SeqCst);
        });
    }
    fn reveal_destinia(&self) {
        let file = self.shared.destinia_download.lock().unwrap_or_else(PoisonError::into_inner).clone();
        #[cfg(windows)]
        if let Some(file) = file
            && let Some(folder) = file.parent()
        {
            let result = std::process::Command::new("explorer.exe").arg(folder).spawn();
            if result.is_err() {
                self.shared.emit(Event::DestiniaDownloaded(Err("Nao foi possivel abrir a pasta de downloads".into())));
            }
        }
        #[cfg(not(windows))]
        let _ = file;
    }
    fn run_job(&self, id: String, operation: impl FnOnce(&Arc<Shared>, &str, &Stop) -> Result<String, String> + Send + 'static) {
        if self.shared.root.as_os_str().is_empty() || !xiri_launcher_core::xiri::valid_entry_path(&id) || id.contains('/') {
            self.shared.emit(Event::JobFinished { app: id, result: Err("Pasta ou identificador inválido".into()) });
            return;
        }
        let stop = Arc::new(Stop::default());
        {
            let mut jobs = self.shared.jobs.lock().unwrap_or_else(PoisonError::into_inner);
            if jobs.contains_key(&id) {
                return;
            }
            jobs.insert(id.clone(), stop.clone());
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let result = operation(&shared, &id, &stop);
            shared.jobs.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
            shared.emit(Event::JobFinished { app: id, result });
            shared.catalog_event(None);
        });
    }
}

fn associate(shared: &Arc<Shared>, id: &str, path: &str) -> Result<String, String> {
    let app = shared.app(id).ok_or("Aplicativo desconhecido")?;
    if !app.trusted() {
        return Err("Repositório fora do perfil sugyua".into());
    }
    #[cfg(windows)]
    let target = dunce::canonicalize(path).map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    let target = Path::new(path).canonicalize().map_err(|e| e.to_string())?;
    if !target.is_file() {
        return Err("Selecione um arquivo EXE ou PS1".into());
    }
    let kind = match target.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("exe") => EntryKind::Exe,
        Some("ps1") => EntryKind::Powershell,
        _ => return Err("Selecione um arquivo EXE ou PS1".into()),
    };
    let entry = PackageEntry { kind, path: target.file_name().and_then(|s| s.to_str()).ok_or("Nome de arquivo inválido")?.into() };
    let installed = Installed { version: None, source: InstallSource::Binary, location: target.to_string_lossy().into(), package: None };
    shared.commit_local(id, Some(LocalApp { app, installed, entry, managed: false }))?;
    Ok("Programa local associado".into())
}

fn launch(shared: &Arc<Shared>, id: &str) -> Result<String, String> {
    if shared.busy(id) {
        return Err("Este programa já está em execução".into());
    }
    let local = shared.installed.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned().ok_or("Programa não instalado")?;
    let target = PathBuf::from(&local.installed.location);
    if !target.is_file() {
        return Err("Arquivo não encontrado; associe o programa novamente".into());
    }
    let mut command = match local.entry.kind {
        EntryKind::Exe => std::process::Command::new(&target),
        EntryKind::Powershell => {
            let system = std::env::var_os("SystemRoot").ok_or("Pasta Windows indisponível")?;
            let mut command = std::process::Command::new(PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
            command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&target);
            command
        }
    };
    if let Some(folder) = target.parent() {
        command.current_dir(folder);
    }
    let data = shared.root.join("apps").join(id).join("data");
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    command.env("XIRI_APP_DATA", &data);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let child = command.spawn().map_err(|e| format!("Não foi possível abrir o programa: {e}"))?;
    shared.processes.lock().unwrap_or_else(PoisonError::into_inner).insert(id.into(), child);
    Ok("Programa aberto".into())
}

#[cfg(windows)]
fn install(shared: &Arc<Shared>, id: &str, stop: &Stop) -> Result<String, String> {
    if shared.busy(id) {
        return Err("Feche o programa antes de atualizar".into());
    }
    let app = shared.app(id).ok_or("Aplicativo desconhecido")?;
    if !app.trusted() {
        return Err("Repositório fora do perfil sugyua".into());
    }
    let release = shared.releases.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned().ok_or("Sem release disponível")?;
    let asset = package_asset(&app, &release).ok_or("Pacote incompatível: requer manifesto, ZIP e SHA256SUMS.txt")?;
    if asset.size == 0 || asset.size > 2 * 1024 * 1024 * 1024 {
        return Err("Tamanho de pacote inválido".into());
    }
    if !xiri_launcher_core::release::download_url_under(&asset.url, &xiri_launcher_core::release::download_prefix(&app.repo)) {
        return Err("Origem do pacote não autorizada".into());
    }
    let http = Http::xiri()?;
    let sums_asset = release.assets.iter().find(|a| a.name == "SHA256SUMS.txt").ok_or("Checksum não publicado")?;
    let sums = http.get_text(&sums_asset.url)?.ok_or("Arquivo de checksums ausente")?;
    let hash = xiri_launcher_core::release::parse_sha256sums(&sums)
        .into_iter()
        .find(|(_, name)| name == &asset.name)
        .map(|(hash, _)| hash)
        .ok_or("Pacote não consta no SHA256SUMS.txt")?;
    let download = shared.root.join("downloads").join(format!("{id}-{hash}.zip"));
    shared.emit(Event::Progress { app: id.into(), phase: JobPhase::Downloading { done: 0, total: asset.size } });
    let pinned_url = http.pinned_release_url(&app.repo, &asset.url)?;
    let download_result = http.download(&pinned_url, &download, asset.size, &hash, stop, &mut |progress| {
        if let Transfer::Bytes { done, total } = progress {
            shared.emit(Event::Progress { app: id.into(), phase: JobPhase::Downloading { done, total } });
        }
    });
    if download_result.as_ref().is_err_and(|e| e == xiri_launcher_core::protocol::PAUSED) {
        shared.emit(Event::Paused {
            app: id.into(),
            download: Some(xiri_launcher_core::protocol::PausedDownload {
                done: crate::http::partial_bytes(&download, asset.size).unwrap_or(0),
                total: asset.size,
            }),
        });
    }
    download_result?;
    shared.emit(Event::Paused { app: id.into(), download: None });
    stop.check()?;
    shared.emit(Event::Progress { app: id.into(), phase: JobPhase::Verifying });
    let app_root = shared.root.join("apps").join(id);
    std::fs::create_dir_all(&app_root).map_err(|e| e.to_string())?;
    let staging = tempfile::Builder::new().prefix("staging-").tempdir_in(&app_root).map_err(|e| e.to_string())?;
    let file = std::fs::File::open(&download).map_err(|e| e.to_string())?;
    crate::xiri_package::extract_verified(file, staging.path())?;
    let manifest = app.manifest.as_ref().ok_or("Manifesto ausente")?;
    crate::xiri_package::validate_package(staging.path(), manifest)?;
    stop.check()?;
    if shared.busy(id) {
        return Err("Feche o programa antes de atualizar".into());
    }
    shared.emit(Event::Progress { app: id.into(), phase: JobPhase::Installing });
    let destination = app_root.join(&hash);
    if !destination.exists() {
        std::fs::rename(staging.path(), &destination).map_err(|e| e.to_string())?;
    }
    let target = crate::xiri_package::validate_package(&destination, manifest)?;
    let entry = manifest.windows.as_ref().ok_or("Sem entrada Windows")?.entry.clone();
    let installed = Installed {
        version: release.version.clone(),
        source: InstallSource::Launcher,
        location: target.to_string_lossy().into(),
        package: Some(hash),
    };
    shared.commit_local(id, Some(LocalApp { app, installed, entry, managed: true }))?;
    Ok("Programa instalado. Dados e versões anteriores foram preservados.".into())
}
#[cfg(not(windows))]
fn install(_: &Arc<Shared>, _: &str, _: &Stop) -> Result<String, String> {
    Err("Instalação Xiri disponível inicialmente no Windows x64".into())
}

impl Backend for XiriBackend {
    fn dynamic_catalog(&self) -> bool {
        true
    }
    fn catalog(&self) -> Vec<AppInfo> {
        self.shared.catalog.lock().unwrap_or_else(PoisonError::into_inner).apps.clone()
    }
    fn send(&mut self, command: Command) {
        match command {
            Command::CheckForUpdates { .. } => self.check(),
            Command::DestiniaCheck => self.check_destinia(),
            Command::DestiniaDownload => self.download_destinia(),
            Command::DestiniaInstall { folder, tag } => self.install_destinia(folder, tag),
            Command::DestiniaReveal => self.reveal_destinia(),
            Command::Detect => self.shared.catalog_event(None),
            Command::Install { app } | Command::Replace { app } => self.run_job(app, install),
            Command::Launch { app } => self.run_job(app, |shared, id, _| launch(shared, id)),
            Command::Associate { app, path } => self.run_job(app, move |shared, id, _| associate(shared, id, &path)),
            Command::Uninstall { app } => self.run_job(app, |shared, id, _| {
                if shared.busy(id) {
                    return Err("Feche o programa antes de removê-lo".into());
                }
                if !shared.installed.lock().unwrap_or_else(PoisonError::into_inner).contains_key(id) {
                    return Err("Não instalado".into());
                }
                shared.commit_local(id, None)?;
                Ok("Associação removida; arquivos e dados foram preservados".into())
            }),
            Command::Reveal { app } => self.run_job(app, |shared, id, _| {
                let local = shared.installed.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned().ok_or("Não instalado")?;
                #[cfg(windows)]
                std::process::Command::new("explorer.exe")
                    .arg(Path::new(&local.installed.location).parent().ok_or("Pasta inválida")?)
                    .spawn()
                    .map_err(|e| e.to_string())?;
                #[cfg(not(windows))]
                let _ = local;
                Ok("Pasta aberta".into())
            }),
            Command::Pause { app } => {
                if let Some(stop) = self.shared.jobs.lock().unwrap_or_else(PoisonError::into_inner).get(&app) {
                    stop.pause();
                }
            }
            Command::Cancel { app } => {
                if let Some(stop) = self.shared.jobs.lock().unwrap_or_else(PoisonError::into_inner).get(&app) {
                    stop.cancel();
                }
                self.shared.emit(Event::Paused { app, download: None });
            }
            Command::UpdateLauncher => self.update_xiri(),
            Command::Configure(_) | Command::FetchScreenshots { .. } => {}
        }
    }
    fn poll(&mut self) -> Vec<Event> {
        std::mem::take(&mut *self.shared.events.lock().unwrap_or_else(PoisonError::into_inner))
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            manage_apps: cfg!(all(windows, target_arch = "x86_64")),
            reveal_label: "Show in file manager",
            self_update: xiri_self_update::available(),
        }
    }
    fn platform(&self) -> Option<Platform> {
        Some(Platform { os: Os::Windows, arch: Arch::X64 })
    }
    fn now(&self) -> i64 {
        crate::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shared(root: &Path) -> Arc<Shared> {
        Arc::new(Shared {
            events: Mutex::new(Vec::new()),
            catalog: Mutex::new(CatalogCache::default()),
            installed: Mutex::new(BTreeMap::new()),
            releases: Mutex::new(BTreeMap::new()),
            jobs: Mutex::new(BTreeMap::new()),
            processes: Mutex::new(BTreeMap::new()),
            checking: AtomicBool::new(false),
            destinia_busy: AtomicBool::new(false),
            xiri_busy: AtomicBool::new(false),
            xiri_latest: Mutex::new(None),
            destinia_latest: Mutex::new(None),
            destinia_download: Mutex::new(None),
            warning: Mutex::new(None),
            wake: Box::new(|| {}),
            root: root.into(),
        })
    }
    fn local(path: &Path) -> LocalApp {
        let mut app = AppInfo::from(&xiri_launcher_core::SUITE[0]);
        app.id = "sensor-panel".into();
        app.repo = "sugyua/sensor-panel".into();
        LocalApp {
            app,
            installed: Installed { version: None, source: InstallSource::Binary, location: path.to_string_lossy().into(), package: None },
            entry: PackageEntry { kind: EntryKind::Exe, path: "app.exe".into() },
            managed: false,
        }
    }
    #[test]
    fn failed_state_write_preserves_the_previous_installation() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("file");
        std::fs::write(&blocked, b"not a directory").unwrap();
        let shared = shared(&blocked);
        let old = local(&blocked);
        shared.installed.lock().unwrap().insert("sensor-panel".into(), old);
        assert!(shared.commit_local("sensor-panel", None).is_err());
        assert!(shared.installed.lock().unwrap().contains_key("sensor-panel"));
    }
    #[test]
    fn missing_remote_repository_keeps_local_launch_metadata_and_offline_warning() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("app.exe");
        std::fs::write(&target, b"fixture").unwrap();
        let shared = shared(dir.path());
        shared.commit_local("sensor-panel", Some(local(&target))).unwrap();
        shared.catalog_event(Some("offline".into()));
        shared.catalog_event(None);
        let events = shared.events.lock().unwrap();
        assert!(
            events.iter().any(|event| matches!(event,Event::CatalogLoaded {apps,warning} if apps.len()==1 && warning.as_deref()==Some("offline")))
        );
        assert!(events.iter().any(|event| matches!(event,Event::Detected {app,installed:Some(_)} if app=="sensor-panel")));
        assert!(target.exists());
    }
    fn backend(shared: &Arc<Shared>) -> XiriBackend {
        XiriBackend { shared: shared.clone() }
    }
    fn wait_for(shared: &Arc<Shared>, pred: impl Fn(&Event) -> bool) {
        for _ in 0..500 {
            if shared.events.lock().unwrap().iter().any(&pred) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("evento esperado não chegou: {:?}", shared.events.lock().unwrap());
    }
    #[test]
    fn read_json_defaults_on_missing_invalid_and_oversized_files() {
        let dir = tempfile::tempdir().unwrap();
        let missing: BTreeMap<String, String> = read_json(&dir.path().join("missing.json"));
        assert!(missing.is_empty());
        let invalid = dir.path().join("invalid.json");
        std::fs::write(&invalid, b"{not json").unwrap();
        let parsed: BTreeMap<String, String> = read_json(&invalid);
        assert!(parsed.is_empty());
        let valid = dir.path().join("valid.json");
        std::fs::write(&valid, br#"{"a":"b"}"#).unwrap();
        let parsed: BTreeMap<String, String> = read_json(&valid);
        assert_eq!(parsed.get("a").map(String::as_str), Some("b"));
        let at_cap = dir.path().join("at-cap.json");
        let mut bytes = b"{}".to_vec();
        bytes.resize(16 * 1024 * 1024, b' ');
        std::fs::write(&at_cap, &bytes).unwrap();
        let parsed: serde_json::Value = read_json(&at_cap);
        assert!(parsed.is_object());
        bytes.push(b' ');
        std::fs::write(&at_cap, &bytes).unwrap();
        let parsed: serde_json::Value = read_json(&at_cap);
        assert!(parsed.is_null());
    }
    #[test]
    fn commit_local_persists_insert_replace_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let first = dir.path().join("first.exe");
        let second = dir.path().join("second.exe");
        shared.commit_local("sensor-panel", Some(local(&first))).unwrap();
        let saved: BTreeMap<String, LocalApp> = read_json(&dir.path().join("installed-xiri.json"));
        assert_eq!(saved["sensor-panel"].installed.location, first.to_string_lossy());
        shared.commit_local("sensor-panel", Some(local(&second))).unwrap();
        assert_eq!(shared.installed.lock().unwrap()["sensor-panel"].installed.location, second.to_string_lossy());
        shared.commit_local("sensor-panel", None).unwrap();
        let saved: BTreeMap<String, LocalApp> = read_json(&dir.path().join("installed-xiri.json"));
        assert!(saved.is_empty());
        shared.commit_local("sensor-panel", None).unwrap();
    }
    #[test]
    fn app_prefers_the_catalog_and_falls_back_to_the_local_record() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        assert!(shared.app("sensor-panel").is_none());
        let mut local_app = local(&dir.path().join("app.exe"));
        local_app.app.name = "Local".into();
        shared.installed.lock().unwrap().insert("sensor-panel".into(), local_app);
        assert_eq!(shared.app("sensor-panel").unwrap().name, "Local");
        let mut catalog_app = local(&dir.path().join("app.exe")).app;
        catalog_app.name = "Catálogo".into();
        shared.catalog.lock().unwrap().apps.push(catalog_app);
        assert_eq!(shared.app("sensor-panel").unwrap().name, "Catálogo");
    }
    #[test]
    fn detected_reports_missing_files_as_not_installed_without_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let catalog_app = local(&dir.path().join("app.exe")).app;
        shared.catalog.lock().unwrap().apps.push(catalog_app);
        shared.installed.lock().unwrap().insert("sensor-panel".into(), local(&dir.path().join("gone.exe")));
        let mut other = local(&dir.path().join("also-gone.exe"));
        other.app.id = "destinia".into();
        other.app.repo = "sugyua/destinia".into();
        shared.installed.lock().unwrap().insert("destinia".into(), other);
        shared.detected();
        let events = shared.events.lock().unwrap();
        let detected: Vec<&Event> = events.iter().filter(|event| matches!(event, Event::Detected { .. })).collect();
        assert_eq!(detected.len(), 2);
        assert!(detected.iter().all(|event| matches!(event, Event::Detected { installed: None, .. })));
    }
    #[test]
    fn catalog_warning_is_replaced_by_a_newer_one_and_kept_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        shared.catalog_event(Some("primeiro".into()));
        shared.catalog_event(Some("segundo".into()));
        shared.catalog_event(None);
        let events = shared.events.lock().unwrap();
        let warnings: Vec<Option<&str>> = events
            .iter()
            .filter_map(|event| match event {
                Event::CatalogLoaded { warning, .. } => Some(warning.as_deref()),
                _ => None,
            })
            .collect();
        assert_eq!(warnings, vec![Some("primeiro"), Some("segundo"), Some("segundo")]);
    }
    #[test]
    fn emit_wakes_the_ui_once_per_event() {
        let dir = tempfile::tempdir().unwrap();
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = wakes.clone();
        let shared = Arc::new(Shared {
            events: Mutex::new(Vec::new()),
            catalog: Mutex::new(CatalogCache::default()),
            installed: Mutex::new(BTreeMap::new()),
            releases: Mutex::new(BTreeMap::new()),
            jobs: Mutex::new(BTreeMap::new()),
            processes: Mutex::new(BTreeMap::new()),
            checking: AtomicBool::new(false),
            destinia_busy: AtomicBool::new(false),
            xiri_busy: AtomicBool::new(false),
            xiri_latest: Mutex::new(None),
            destinia_latest: Mutex::new(None),
            destinia_download: Mutex::new(None),
            warning: Mutex::new(None),
            wake: Box::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
            root: dir.path().into(),
        });
        shared.emit(Event::CheckStarted);
        shared.emit(Event::CheckStarted);
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        assert_eq!(shared.events.lock().unwrap().len(), 2);
    }
    #[test]
    fn associate_rejects_unknown_untrusted_and_wrong_targets() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let exe = dir.path().join("app.exe");
        std::fs::write(&exe, b"fixture").unwrap();
        assert_eq!(associate(&shared, "sensor-panel", &exe.to_string_lossy()).unwrap_err(), "Aplicativo desconhecido");
        let mut untrusted = local(&exe).app;
        untrusted.repo = "outro/sensor-panel".into();
        shared.catalog.lock().unwrap().apps.push(untrusted);
        assert_eq!(associate(&shared, "sensor-panel", &exe.to_string_lossy()).unwrap_err(), "Repositório fora do perfil sugyua");
        shared.catalog.lock().unwrap().apps[0].repo = "sugyua/sensor-panel".into();
        let txt = dir.path().join("notes.txt");
        std::fs::write(&txt, b"fixture").unwrap();
        assert_eq!(associate(&shared, "sensor-panel", &txt.to_string_lossy()).unwrap_err(), "Selecione um arquivo EXE ou PS1");
        let folder = dir.path().join("folder.exe");
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(associate(&shared, "sensor-panel", &folder.to_string_lossy()).unwrap_err(), "Selecione um arquivo EXE ou PS1");
        assert!(associate(&shared, "sensor-panel", &dir.path().join("missing.exe").to_string_lossy()).is_err());
        assert!(shared.installed.lock().unwrap().is_empty());
    }
    #[test]
    fn associate_records_exe_and_powershell_targets_as_unmanaged() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        shared.catalog.lock().unwrap().apps.push(local(&dir.path().join("app.exe")).app);
        let exe = dir.path().join("Sensor.EXE");
        std::fs::write(&exe, b"fixture").unwrap();
        assert_eq!(associate(&shared, "sensor-panel", &exe.to_string_lossy()).unwrap(), "Programa local associado");
        {
            let installed = shared.installed.lock().unwrap();
            let record = &installed["sensor-panel"];
            assert!(matches!(record.entry.kind, EntryKind::Exe));
            assert_eq!(record.entry.path, "Sensor.EXE");
            assert!(!record.managed);
            assert!(matches!(record.installed.source, InstallSource::Binary));
            assert!(record.installed.version.is_none());
            assert!(Path::new(&record.installed.location).is_file());
        }
        let script = dir.path().join("run.PS1");
        std::fs::write(&script, b"fixture").unwrap();
        associate(&shared, "sensor-panel", &script.to_string_lossy()).unwrap();
        let installed = shared.installed.lock().unwrap();
        assert!(matches!(installed["sensor-panel"].entry.kind, EntryKind::Powershell));
        assert_eq!(installed["sensor-panel"].entry.path, "run.PS1");
    }
    #[test]
    fn launch_rejects_unknown_missing_and_running_programs() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        assert_eq!(launch(&shared, "sensor-panel").unwrap_err(), "Programa não instalado");
        shared.installed.lock().unwrap().insert("sensor-panel".into(), local(&dir.path().join("gone.exe")));
        assert!(launch(&shared, "sensor-panel").unwrap_err().contains("Arquivo não encontrado"));
        assert!(!shared.busy("sensor-panel"));
        #[cfg(unix)]
        let child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("cmd").args(["/C", "ping -n 30 127.0.0.1"]).spawn().unwrap();
        let target = dir.path().join("app.exe");
        std::fs::write(&target, b"fixture").unwrap();
        shared.installed.lock().unwrap().insert("sensor-panel".into(), local(&target));
        shared.processes.lock().unwrap().insert("sensor-panel".into(), child);
        assert!(shared.busy("sensor-panel"));
        assert_eq!(launch(&shared, "sensor-panel").unwrap_err(), "Este programa já está em execução");
        let mut child = shared.processes.lock().unwrap().remove("sensor-panel").unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        shared.processes.lock().unwrap().insert("sensor-panel".into(), child);
        assert!(!shared.busy("sensor-panel"));
    }
    #[cfg(unix)]
    #[test]
    fn launch_starts_the_program_with_its_data_folder() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let script = dir.path().join("app.exe");
        std::fs::write(&script, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        shared.installed.lock().unwrap().insert("sensor-panel".into(), local(&script));
        assert_eq!(launch(&shared, "sensor-panel").unwrap(), "Programa aberto");
        assert!(dir.path().join("apps/sensor-panel/data").is_dir());
        assert!(shared.busy("sensor-panel"));
        let mut child = shared.processes.lock().unwrap().remove("sensor-panel").unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
    }
    #[test]
    fn run_job_rejects_invalid_ids_and_duplicates_without_spawning() {
        let dir = tempfile::tempdir().unwrap();
        let empty_root = shared(Path::new(""));
        let shared = shared(dir.path());
        backend(&shared).run_job("a/b".into(), |_, _, _| Ok("nunca".into()));
        {
            let events = shared.events.lock().unwrap();
            assert!(matches!(&events[0], Event::JobFinished { app, result: Err(error) } if app == "a/b" && error.contains("inválido")));
        }
        shared.jobs.lock().unwrap().insert("sensor-panel".into(), Arc::new(Stop::default()));
        backend(&shared).run_job("sensor-panel".into(), |_, _, _| Ok("nunca".into()));
        assert_eq!(shared.events.lock().unwrap().len(), 1);
        backend(&empty_root).run_job("sensor-panel".into(), |_, _, _| Ok("nunca".into()));
        assert!(matches!(&empty_root.events.lock().unwrap()[0], Event::JobFinished { result: Err(_), .. }));
    }
    #[test]
    fn run_job_reports_the_result_and_refreshes_the_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        backend(&shared).run_job("sensor-panel".into(), |_, id, _| Ok(format!("feito {id}")));
        wait_for(
            &shared,
            |event| matches!(event, Event::JobFinished { app, result: Ok(message) } if app == "sensor-panel" && message == "feito sensor-panel"),
        );
        wait_for(&shared, |event| matches!(event, Event::CatalogLoaded { .. }));
        assert!(shared.jobs.lock().unwrap().is_empty());
        backend(&shared).run_job("sensor-panel".into(), |_, _, _| Err("falhou".into()));
        wait_for(&shared, |event| matches!(event, Event::JobFinished { result: Err(error), .. } if error == "falhou"));
    }
    #[test]
    fn send_detect_pause_cancel_and_noops_behave_without_jobs() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        shared.catalog.lock().unwrap().apps.push(local(&dir.path().join("app.exe")).app);
        let mut backend = backend(&shared);
        assert!(backend.dynamic_catalog());
        assert_eq!(backend.catalog().len(), 1);
        backend.send(Command::Detect);
        backend.send(Command::Pause { app: "sensor-panel".into() });
        backend.send(Command::Configure(xiri_launcher_core::protocol::BackendOptions::default()));
        backend.send(Command::FetchScreenshots { app: "sensor-panel".into() });
        let events = backend.poll();
        assert!(events.iter().any(|event| matches!(event, Event::CatalogLoaded { apps, .. } if apps.len() == 1)));
        assert!(events.iter().any(|event| matches!(event, Event::Detected { app, .. } if app == "sensor-panel")));
        assert_eq!(events.len(), 2);
        assert!(backend.poll().is_empty());
        backend.send(Command::Cancel { app: "sensor-panel".into() });
        let events = backend.poll();
        assert!(matches!(&events[0], Event::Paused { app, download: None } if app == "sensor-panel"));
        let platform = backend.platform().unwrap();
        assert!(matches!(platform.os, Os::Windows));
        assert!(matches!(platform.arch, Arch::X64));
        assert_eq!(backend.capabilities().reveal_label, "Show in file manager");
        assert!(backend.now() > 0);
    }
    #[test]
    fn uninstall_and_reveal_require_an_installed_record() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let mut backend = backend(&shared);
        backend.send(Command::Uninstall { app: "sensor-panel".into() });
        wait_for(&shared, |event| matches!(event, Event::JobFinished { result: Err(error), .. } if error == "Não instalado"));
        // Drain before the next command: both jobs report the same error, so
        // waiting on the undrained list would match the uninstall's event,
        // race ahead of the reveal job and get the final uninstall dropped
        // as a duplicate while the reveal is still registered.
        backend.poll();
        backend.send(Command::Reveal { app: "sensor-panel".into() });
        wait_for(
            &shared,
            |event| matches!(event, Event::JobFinished { app, result: Err(error) } if app == "sensor-panel" && error == "Não instalado"),
        );
        let target = dir.path().join("app.exe");
        std::fs::write(&target, b"fixture").unwrap();
        shared.commit_local("sensor-panel", Some(local(&target))).unwrap();
        backend.send(Command::Uninstall { app: "sensor-panel".into() });
        wait_for(&shared, |event| matches!(event, Event::JobFinished { result: Ok(message), .. } if message.contains("Associação removida")));
        assert!(shared.installed.lock().unwrap().is_empty());
        assert!(target.exists());
    }
    #[cfg(not(windows))]
    #[test]
    fn install_and_reveal_report_the_windows_limit_off_windows() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let mut backend = backend(&shared);
        backend.send(Command::Install { app: "sensor-panel".into() });
        wait_for(&shared, |event| matches!(event, Event::JobFinished { result: Err(error), .. } if error.contains("Windows x64")));
        let target = dir.path().join("app.exe");
        std::fs::write(&target, b"fixture").unwrap();
        shared.commit_local("sensor-panel", Some(local(&target))).unwrap();
        backend.send(Command::Reveal { app: "sensor-panel".into() });
        wait_for(&shared, |event| matches!(event, Event::JobFinished { result: Ok(message), .. } if message == "Pasta aberta"));
    }
    #[test]
    fn busy_guards_skip_destinia_xiri_and_catalog_checks() {
        let dir = tempfile::tempdir().unwrap();
        let empty_root = shared(Path::new(""));
        let empty_backend = backend(&empty_root);
        let shared = shared(dir.path());
        shared.destinia_busy.store(true, Ordering::SeqCst);
        shared.xiri_busy.store(true, Ordering::SeqCst);
        shared.checking.store(true, Ordering::SeqCst);
        let backend = backend(&shared);
        backend.check();
        backend.check_destinia();
        backend.download_destinia();
        backend.install_destinia("pasta".into(), "v1".into());
        backend.update_xiri();
        assert!(shared.events.lock().unwrap().is_empty());
        empty_backend.check();
        assert!(empty_root.events.lock().unwrap().is_empty());
    }
    #[test]
    fn destinia_and_xiri_actions_without_a_release_report_and_release_the_guard() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let backend = backend(&shared);
        backend.download_destinia();
        wait_for(&shared, |event| matches!(event, Event::DestiniaDownloaded(Err(error)) if error.contains("Verifique primeiro")));
        assert!(!shared.destinia_busy.load(Ordering::SeqCst));
        backend.install_destinia("pasta".into(), "v1".into());
        wait_for(&shared, |event| matches!(event, Event::DestiniaInstalled(Err(error)) if error.contains("mudou")));
        assert!(!shared.destinia_busy.load(Ordering::SeqCst));
        backend.update_xiri();
        wait_for(
            &shared,
            |event| matches!(event, Event::JobFinished { app, result: Err(error) } if app == xiri_launcher_core::catalog::LAUNCHER_ID && error.contains("Nenhuma atualização")),
        );
        assert!(!shared.xiri_busy.load(Ordering::SeqCst));
    }
}

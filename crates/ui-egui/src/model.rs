//! What the UI knows about each app.

use xiri_launcher_core::Installed;
use xiri_launcher_core::platform::{Platform, pick_asset};
use xiri_launcher_core::protocol::{JobPhase, LatestRelease, PausedDownload};
use xiri_launcher_core::release::Release;
use xiri_launcher_core::status::{self, AppStatus, Latest};
use xiri_launcher_core::xiri::AppInfo;

use crate::i18n::t;

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub app: std::sync::Arc<AppInfo>,
    pub latest: Option<LatestRelease>,
    pub installed: Option<Installed>,
    /// Detection has answered at least once.
    pub detected: bool,
    pub job: Option<JobPhase>,
    /// The service `latest` came from.
    pub origin: Option<xiri_launcher_core::protocol::Origin>,
    /// A download waiting to be resumed.
    pub paused: Option<PausedDownload>,
    /// A finished download waiting for another try at installing it.
    pub ready: bool,
}

impl AppEntry {
    pub fn new(app: impl Into<AppInfo>) -> Self {
        let app = std::sync::Arc::new(app.into());
        Self { app, latest: None, installed: None, detected: false, job: None, origin: None, paused: None, ready: false }
    }

    pub fn release(&self) -> Option<&Release> {
        match &self.latest {
            Some(LatestRelease::Found(r)) => Some(r),
            _ => None,
        }
    }

    /// Whether the latest release has something for `platform`.
    pub fn has_download(&self, platform: Option<Platform>) -> bool {
        let (Some(r), Some(p)) = (self.release(), platform) else { return false };
        let stems: Vec<&str> = self.app.stems().collect();
        if self.app.repo.starts_with("sugyua/") {
            p.os == xiri_launcher_core::Os::Windows
                && p.arch == xiri_launcher_core::Arch::X64
                && xiri_launcher_core::xiri::package_asset(&self.app, r).is_some()
        } else {
            pick_asset(r, &stems, p, p.download_kinds()).is_some()
        }
    }

    pub fn status(&self, platform: Option<Platform>, manage_apps: bool) -> AppStatus {
        if manage_apps && !self.detected {
            return AppStatus::Checking;
        }
        if self.app.repo.starts_with("sugyua/") && self.installed.is_some() && self.release().is_some() && !self.has_download(platform) {
            return AppStatus::Installed;
        }
        let latest = match &self.latest {
            None => Latest::Pending,
            Some(LatestRelease::Failed(_)) => Latest::Failed,
            Some(LatestRelease::None) => Latest::NoRelease,
            Some(LatestRelease::Found(r)) => Latest::Found { version: r.version.as_ref(), has_asset: self.has_download(platform) },
        };
        status::status(self.installed.as_ref(), latest)
    }

    pub fn installed_label(&self) -> Option<String> {
        self.installed.as_ref().map(|i| i.version.as_ref().map(ToString::to_string).unwrap_or_else(|| t("Installed").to_string()))
    }

    pub fn latest_label(&self) -> Option<String> {
        self.release().map(Release::version_label)
    }

    pub fn failure(&self) -> Option<&str> {
        match &self.latest {
            Some(LatestRelease::Failed(why)) => Some(why),
            _ => None,
        }
    }
}

/// The colour role of a status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Info,
    Neutral,
    Faint,
}

pub fn status_text(status: &AppStatus, manage_apps: bool) -> (String, Tone) {
    match status {
        AppStatus::Checking => (t("Checking…").to_string(), Tone::Faint),
        AppStatus::Available if manage_apps => (t("Available to install").to_string(), Tone::Info),
        AppStatus::Available => (t("Available").to_string(), Tone::Info),
        AppStatus::UpToDate => (t("Installed · up to date").to_string(), Tone::Good),
        AppStatus::UpdateAvailable => (t("Update available").to_string(), Tone::Warn),
        AppStatus::Installed => (t("Installed").to_string(), Tone::Neutral),
        AppStatus::Unavailable => (t("Not available here").to_string(), Tone::Faint),
        AppStatus::NoRelease => (t("No release published yet").to_string(), Tone::Faint),
    }
}

/// [`status_text`], but saying so when a download is paused or reconnecting.
pub fn entry_status_text(e: &AppEntry, status: &AppStatus, manage_apps: bool) -> (String, Tone) {
    match (e.job, e.paused) {
        (Some(JobPhase::Reconnecting { .. }), _) => (t("Reconnecting…").to_string(), Tone::Warn),
        (Some(JobPhase::Downloading { .. }), _) if status.is_installed() => (t("Updating…").to_string(), Tone::Info),
        (Some(JobPhase::Downloading { .. }), _) => (t("Downloading…").to_string(), Tone::Info),
        (None, Some(_)) if status.is_installed() => (t("Update paused").to_string(), Tone::Warn),
        (None, Some(_)) => (t("Download paused").to_string(), Tone::Warn),
        _ => status_text(status, manage_apps),
    }
}

/// Sort rank for "by status": things needing attention first.
pub fn status_rank(status: &AppStatus) -> u8 {
    match status {
        AppStatus::UpdateAvailable => 7,
        AppStatus::Installed => 1,
        AppStatus::UpToDate => 2,
        AppStatus::Available => 3,
        AppStatus::Checking => 4,
        AppStatus::Unavailable => 5,
        AppStatus::NoRelease => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xiri_launcher_core::platform::{Arch, Os};
    use xiri_launcher_core::status::InstallSource;
    use xiri_launcher_core::version;
    use xiri_launcher_core::xiri::{Category, EntryKind, PackageEntry, WindowsPackage, XiriManifest};
    use xiri_launcher_core::{Asset, Release};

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

    fn release(tag: &str, assets: &[&str]) -> Release {
        Release {
            tag: tag.into(),
            version: version::parse(tag),
            assets: assets.iter().map(|n| Asset { name: (*n).into(), size: 1, url: String::new(), sha256: None }).collect(),
            ..Release::default()
        }
    }

    fn installed(v: Option<&str>) -> Installed {
        Installed { version: v.and_then(version::parse), source: InstallSource::Launcher, location: String::new(), package: None }
    }

    const WIN_X64: Option<Platform> = Some(Platform { os: Os::Windows, arch: Arch::X64 });
    const LINUX_X64: Option<Platform> = Some(Platform { os: Os::Linux, arch: Arch::X64 });

    #[test]
    fn a_new_entry_knows_nothing_yet() {
        let e = AppEntry::new(app("destinia", "sugyua/destinia"));
        assert!(e.latest.is_none() && e.installed.is_none() && e.job.is_none() && e.origin.is_none() && e.paused.is_none());
        assert!(!e.detected && !e.ready);
        assert!(e.release().is_none() && e.failure().is_none());
        assert!(e.installed_label().is_none() && e.latest_label().is_none());
        assert!(!e.has_download(WIN_X64));
    }

    #[test]
    fn release_failure_and_labels_follow_the_lookup_answer() {
        let mut e = AppEntry::new(app("destinia", "sugyua/destinia"));
        e.latest = Some(LatestRelease::Found(release("v0.5.7", &[])));
        assert_eq!(e.release().map(|r| r.tag.as_str()), Some("v0.5.7"));
        assert_eq!(e.latest_label().as_deref(), Some("0.5.7"));
        assert!(e.failure().is_none());

        e.latest = Some(LatestRelease::Failed("offline".into()));
        assert!(e.release().is_none() && e.latest_label().is_none());
        assert_eq!(e.failure(), Some("offline"));

        e.latest = Some(LatestRelease::None);
        assert!(e.release().is_none() && e.failure().is_none() && e.latest_label().is_none());

        // A tag that is not a version is shown as the tag itself.
        e.latest = Some(LatestRelease::Found(release("beta-2", &[])));
        assert_eq!(e.latest_label().as_deref(), Some("beta-2"));
    }

    #[test]
    fn installed_label_is_the_version_or_a_plain_installed() {
        let mut e = AppEntry::new(app("destinia", "sugyua/destinia"));
        e.installed = Some(installed(Some("0.5.7")));
        assert_eq!(e.installed_label().as_deref(), Some("0.5.7"));
        e.installed = Some(installed(None));
        let label = e.installed_label();
        assert!(label.as_deref().is_some_and(|s| !s.is_empty() && s != "0.5.7"));
    }

    #[test]
    fn a_sugyua_app_downloads_only_its_windows_package() {
        let mut a = app("destinia", "sugyua/destinia");
        a.manifest = Some(XiriManifest {
            schema_version: 1,
            visible: true,
            title: None,
            category: Category::Game,
            description: None,
            icon: None,
            windows: Some(WindowsPackage { asset: "destinia.zip".into(), entry: PackageEntry { kind: EntryKind::Exe, path: "destinia.exe".into() } }),
        });
        let mut e = AppEntry::new(a);
        e.latest = Some(LatestRelease::Found(release("v1.0.0", &["destinia.zip", "SHA256SUMS.txt"])));
        assert!(e.has_download(WIN_X64));
        // The package contract is Windows x64 only, whatever else the release carries.
        assert!(!e.has_download(LINUX_X64));
        assert!(!e.has_download(Some(Platform { os: Os::Windows, arch: Arch::Arm64 })));
        assert!(!e.has_download(None));

        // Without the checksum file the package is not offered.
        e.latest = Some(LatestRelease::Found(release("v1.0.0", &["destinia.zip"])));
        assert!(!e.has_download(WIN_X64));
    }

    #[test]
    fn another_owners_app_downloads_by_asset_name() {
        let mut e = AppEntry::new(app("photocraft", "storytold/photocraft"));
        e.latest = Some(LatestRelease::Found(release("v0.5.0", &["photocraft-0.5.0-windows-x64.msi"])));
        assert!(e.has_download(WIN_X64));
        assert!(!e.has_download(LINUX_X64));
        assert!(!e.has_download(None));
    }

    #[test]
    fn status_waits_for_detection_only_when_managing_apps() {
        let e = AppEntry::new(app("photocraft", "storytold/photocraft"));
        assert_eq!(e.status(WIN_X64, true), AppStatus::Checking);
        assert_eq!(e.status(WIN_X64, false), AppStatus::Checking);

        let mut e = AppEntry::new(app("photocraft", "storytold/photocraft"));
        e.latest = Some(LatestRelease::Found(release("v0.5.0", &["photocraft-0.5.0-windows-x64.msi"])));
        // Not detected yet: managing waits, browsing already answers.
        assert_eq!(e.status(WIN_X64, true), AppStatus::Checking);
        assert_eq!(e.status(WIN_X64, false), AppStatus::Available);
        e.detected = true;
        assert_eq!(e.status(WIN_X64, true), AppStatus::Available);
        assert_eq!(e.status(LINUX_X64, true), AppStatus::Unavailable);
    }

    #[test]
    fn status_maps_each_lookup_answer() {
        let mut e = AppEntry::new(app("photocraft", "storytold/photocraft"));
        e.detected = true;
        e.latest = Some(LatestRelease::None);
        assert_eq!(e.status(WIN_X64, true), AppStatus::NoRelease);
        e.latest = Some(LatestRelease::Failed("offline".into()));
        assert_eq!(e.status(WIN_X64, true), AppStatus::Unavailable);

        e.installed = Some(installed(Some("0.4.0")));
        assert_eq!(e.status(WIN_X64, true), AppStatus::Installed);
        e.latest = Some(LatestRelease::Found(release("v0.5.0", &["photocraft-0.5.0-windows-x64.msi"])));
        assert_eq!(e.status(WIN_X64, true), AppStatus::UpdateAvailable);
        e.installed = Some(installed(Some("0.5.0")));
        assert_eq!(e.status(WIN_X64, true), AppStatus::UpToDate);
    }

    #[test]
    fn an_installed_sugyua_app_without_a_package_is_not_an_update() {
        // Installed, a newer release exists, but it carries no Windows package for this
        // machine: plain "installed", never an update that cannot be downloaded.
        let mut e = AppEntry::new(app("destinia", "sugyua/destinia"));
        e.detected = true;
        e.installed = Some(installed(Some("0.5.7")));
        e.latest = Some(LatestRelease::Found(release("v0.6.0", &["notes.txt"])));
        assert_eq!(e.status(WIN_X64, true), AppStatus::Installed);
        assert_eq!(e.status(None, true), AppStatus::Installed);
    }

    #[test]
    fn every_status_has_its_own_tone_and_rank() {
        let cases = [
            (AppStatus::Checking, Tone::Faint, 4),
            (AppStatus::Available, Tone::Info, 3),
            (AppStatus::UpToDate, Tone::Good, 2),
            (AppStatus::UpdateAvailable, Tone::Warn, 0),
            (AppStatus::Installed, Tone::Neutral, 1),
            (AppStatus::Unavailable, Tone::Faint, 5),
            (AppStatus::NoRelease, Tone::Faint, 6),
        ];
        for (status, tone, rank) in &cases {
            for manage in [true, false] {
                let (text, got) = status_text(status, manage);
                assert!(!text.is_empty());
                assert_eq!(got, *tone);
            }
            assert_eq!(status_rank(status), *rank);
        }
        // "By status" puts what needs attention first and never ties.
        let mut ranks: Vec<u8> = cases.iter().map(|(s, _, _)| status_rank(s)).collect();
        ranks.sort_unstable();
        assert_eq!(ranks, vec![0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn a_job_or_a_pause_outranks_the_plain_status() {
        let mut e = AppEntry::new(app("photocraft", "storytold/photocraft"));
        let plain = status_text(&AppStatus::Available, true);

        e.job = Some(JobPhase::Downloading { done: 1, total: 2 });
        assert_eq!(entry_status_text(&e, &AppStatus::Available, true).1, Tone::Info);
        assert_ne!(entry_status_text(&e, &AppStatus::Available, true).0, plain.0);
        // Downloading over an installed copy reads as updating, not a fresh download.
        let updating = entry_status_text(&e, &AppStatus::UpdateAvailable, true);
        assert_ne!(updating.0, entry_status_text(&e, &AppStatus::Available, true).0);

        // Reconnecting wins over a paused download recorded at the same time.
        e.job = Some(JobPhase::Reconnecting { done: 1, total: 2 });
        e.paused = Some(PausedDownload { done: 1, total: 2 });
        assert_eq!(entry_status_text(&e, &AppStatus::Available, true).1, Tone::Warn);

        e.job = None;
        assert_eq!(entry_status_text(&e, &AppStatus::Available, true).1, Tone::Warn);
        let paused_update = entry_status_text(&e, &AppStatus::UpdateAvailable, true);
        assert_ne!(paused_update.0, entry_status_text(&e, &AppStatus::Available, true).0);

        // Other job phases fall back to the plain status text.
        e.paused = None;
        e.job = Some(JobPhase::Installing);
        assert_eq!(entry_status_text(&e, &AppStatus::Available, true), plain);
    }
}

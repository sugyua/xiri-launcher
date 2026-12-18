//! How the UI talks to a backend: the desktop backend installs apps; the web backend can only
//! look up releases and hand out download links.
//!
//! The UI sends [`Command`]s and drains [`Event`]s once per frame, so backends do their work on
//! threads (desktop) or futures (web) and never block a frame.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::platform::{PackageKind, Platform};
use crate::release::Release;
use crate::status::Installed;

/// Asks the backend to do something. Results arrive later as [`Event`]s.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Associate {
        app: String,
        path: String,
    },
    /// Look up the latest releases. `force` skips the freshness window (the user pressed Refresh).
    CheckForUpdates {
        force: bool,
    },
    /// Query published public Destinia Windows releases without user credentials.
    DestiniaCheck,
    /// Download a verified Destinia Windows ZIP into Xiri's local download folder.
    DestiniaDownload,
    /// Apply verified package over an existing Destinia folder after a user confirmation.
    DestiniaInstall {
        folder: String,
        tag: String,
    },
    /// Show the verified ZIP in Explorer; never extract or overwrite game files.
    DestiniaReveal,
    /// Look again at what's installed.
    Detect,
    /// Install or update an app to its latest release.
    Install {
        app: String,
    },
    /// `Install`, writing over what [`Event::Occupied`] reported.
    Replace {
        app: String,
    },
    Uninstall {
        app: String,
    },
    Launch {
        app: String,
    },
    /// Show the installed app in the file manager.
    Reveal {
        app: String,
    },
    /// Pause a running download, keeping what's downloaded so far (`Install` resumes it).
    Pause {
        app: String,
    },
    /// Stop a running download, or throw away a paused one or one kept after a failed install.
    Cancel {
        app: String,
    },
    /// Download the newer Xiri Launcher, put it in place and restart into it.
    UpdateLauncher,
    /// Fetch the pictures of an app's details page (`core::details`), one [`Event::Screenshot`]
    /// each, the lead picture first. Pictures already saved on this machine arrive without
    /// touching the network. Asking again while they are on their way does nothing.
    FetchScreenshots {
        app: String,
    },
    /// Change how the backend behaves.
    Configure(BackendOptions),
}

/// Parent folders for new installs. Existing installations keep their recorded location.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstallLocations {
    pub root: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub per_app: BTreeMap<String, String>,
}

/// A saved `null` reads as the default instead of failing the whole struct:
/// one nulled field must not throw away every other setting beside it.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

impl InstallLocations {
    pub fn folder(&self, app: &str) -> Option<&str> {
        self.per_app.get(app).map(String::as_str).or(self.root.as_deref())
    }
}

/// Settings the backend needs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackendOptions {
    #[serde(default, deserialize_with = "null_as_default")]
    pub install_locations: InstallLocations,
    /// Package formats to install, best first (empty: the platform default).
    #[serde(default, deserialize_with = "null_as_default")]
    pub kinds: Vec<PackageKind>,
    /// Offer pre-releases (`0.6.0-rc.1`) as updates.
    #[serde(default, deserialize_with = "null_as_default")]
    pub prereleases: bool,
}

/// The answer to "what's the latest release of this app?".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LatestRelease {
    Found(Release),
    /// The repo exists but has no published release.
    None,
    /// Couldn't find out (offline, rate-limited, unreadable answer).
    Failed(String),
}

/// What a running job is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobPhase {
    Downloading {
        done: u64,
        total: u64,
    },
    /// The connection dropped; trying again shortly, from where it stopped.
    Reconnecting {
        done: u64,
        total: u64,
    },
    Verifying,
    /// The system's installer is busy with another app; this one goes next.
    Waiting,
    /// Waiting on the OS installer (MSI) or copying files.
    Installing,
    Removing,
}

/// A partly downloaded file waiting to be resumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PausedDownload {
    pub done: u64,
    /// 0 when unknown.
    pub total: u64,
}

/// The `JobFinished` error a paused job ends with (not a failure).
pub const PAUSED: &str = "paused";
/// The `JobFinished` error a cancelled job ends with (not a failure).
pub const CANCELLED: &str = "cancelled";
/// The `JobFinished` error of an install whose system prompt (password, Windows Installer) the
/// user dismissed after the download finished (not a failure).
pub const INSTALL_CANCELLED: &str = "install cancelled";

/// Which service an app's release information came from (the footer names them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Origin {
    /// ArtCraft's release feed (storyteller-web), which polls GitHub for everyone.
    ArtCraftApi,
    /// GitHub directly: the fallback.
    GitHub,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Self::ArtCraftApi => "ArtCraft API",
            Self::GitHub => "GitHub",
        }
    }
}

/// Where release information came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// ArtCraft's release feed (storyteller-web), which polls GitHub for everyone.
    Feed,
    /// The GitHub REST API.
    GitHubApi,
    /// github.com release pages (no API quota; used when the API is rate-limited).
    GitHubPages,
    /// Saved answers from an earlier check.
    Cache,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Feed => "ArtCraft",
            Self::GitHubApi => "GitHub",
            Self::GitHubPages => "GitHub (release pages)",
            Self::Cache => "saved results",
        }
    }
}

/// A vetted, downloadable Windows release of the public Destinia project.
/// Only release tags and filenames are carried to the UI, never credentials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestiniaReleaseInfo {
    pub tag: String,
    pub asset: String,
    pub size: u64,
}

/// Something the backend wants the UI to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    DestiniaChecked(Result<DestiniaReleaseInfo, String>),
    DestiniaDownloaded(Result<String, String>),
    DestiniaInstalled(Result<String, String>),
    AppIcon {
        app: String,
        bytes: Vec<u8>,
    },
    CatalogLoaded {
        apps: Vec<crate::xiri::AppInfo>,
        warning: Option<String>,
    },
    Latest {
        app: String,
        latest: LatestRelease,
        /// The service this answer came from.
        from: Origin,
    },
    /// The latest Xiri Launcher release, when it's newer than this one.
    LauncherUpdate(Release),
    /// The new launcher is in place (or will be, once this one exits): quit now so it can start.
    LauncherRestarting,
    /// News and alerts from ArtCraft's release feed (replaces any earlier set).
    Notices {
        announcements: Vec<crate::feed::Notice>,
        alerts: Vec<crate::feed::Notice>,
    },
    Detected {
        app: String,
        installed: Option<Installed>,
    },
    Progress {
        app: String,
        phase: JobPhase,
    },
    /// A download is paused (by the user, by a lost connection, or left over from an earlier
    /// run) and can be resumed; `None` once there's no paused download.
    Paused {
        app: String,
        download: Option<PausedDownload>,
    },
    /// Whether a finished download is waiting because its install step failed; `Install` checks
    /// it again and goes straight to installing.
    ReadyToInstall {
        app: String,
        ready: bool,
    },
    /// A new install stopped before downloading because `path` already exists and the launcher
    /// didn't put it there. `Command::Replace` installs over it.
    Occupied {
        app: String,
        path: String,
    },
    /// A job ended: `Ok` carries a short success message, `Err` what went wrong.
    JobFinished {
        app: String,
        result: Result<String, String>,
    },
    /// One picture of an app's details page, or why it couldn't be had (offline, not published,
    /// not a JPEG). `key` is the [`crate::details::Shot::key`].
    Screenshot {
        app: String,
        key: String,
        result: Result<Vec<u8>, String>,
    },
    CheckStarted,
    CheckFinished {
        /// Unix seconds.
        at: i64,
        source: Source,
        /// GitHub refused more API calls until this time (Unix seconds).
        rate_limited_until: Option<i64>,
    },
}

/// What a backend can do on this platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// Install, update, remove and launch apps (desktop). Without it the UI offers downloads.
    pub manage_apps: bool,
    /// What "show in file manager" is called here (`Show in Finder`).
    pub reveal_label: &'static str,
    /// The launcher can update itself in place and restart (an installed build, not a dev build or
    /// a Flatpak from anywhere but the release bundle). Without it the UI offers the download
    /// instead. A backend may only know this once it has found a newer launcher, so the UI reads
    /// it again on [`Event::LauncherUpdate`].
    pub self_update: bool,
}

/// The UI's view of a backend.
pub trait Backend {
    fn dynamic_catalog(&self) -> bool {
        false
    }
    fn catalog(&self) -> Vec<crate::xiri::AppInfo> {
        crate::SUITE.iter().map(crate::xiri::AppInfo::from).collect()
    }
    fn send(&mut self, command: Command);
    /// Events since the last call, oldest first.
    fn poll(&mut self) -> Vec<Event>;
    fn capabilities(&self) -> Capabilities;
    /// The machine apps would be installed on (on the web: the visitor's, best guess).
    fn platform(&self) -> Option<Platform>;
    /// Unix seconds now.
    fn now(&self) -> i64;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_folders_inherit_the_default_unless_the_app_has_an_override() {
        let mut locations = InstallLocations::default();
        assert_eq!(locations.folder("photocraft"), None);
        locations.root = Some("/Volumes/Craft".into());
        locations.per_app.insert("photocraft".into(), "/Volumes/Photo".into());
        assert_eq!(locations.folder("photocraft"), Some("/Volumes/Photo"));
        assert_eq!(locations.folder("filmcraft"), Some("/Volumes/Craft"));
        locations.per_app.remove("photocraft");
        assert_eq!(locations.folder("photocraft"), Some("/Volumes/Craft"));
    }

    #[test]
    fn old_backend_options_keep_system_install_locations() {
        let options: BackendOptions = serde_json::from_str(r#"{"kinds":[],"prereleases":true}"#).unwrap();
        assert!(options.prereleases);
        assert_eq!(options.install_locations, InstallLocations::default());
    }

    #[test]
    fn origin_and_source_labels_and_saved_names_are_stable() {
        assert_eq!(Origin::ArtCraftApi.label(), "ArtCraft API");
        assert_eq!(Origin::GitHub.label(), "GitHub");
        assert_eq!(Source::Feed.label(), "ArtCraft");
        assert_eq!(Source::GitHubApi.label(), "GitHub");
        assert_eq!(Source::GitHubPages.label(), "GitHub (release pages)");
        assert_eq!(Source::Cache.label(), "saved results");
        // These names land in saved answers, so renaming a variant must fail here first.
        for (origin, saved) in [(Origin::ArtCraftApi, "\"ArtCraftApi\""), (Origin::GitHub, "\"GitHub\"")] {
            assert_eq!(serde_json::to_string(&origin).unwrap(), saved);
            assert_eq!(serde_json::from_str::<Origin>(saved).unwrap(), origin);
        }
        for (source, saved) in
            [(Source::Feed, "\"Feed\""), (Source::GitHubApi, "\"GitHubApi\""), (Source::GitHubPages, "\"GitHubPages\""), (Source::Cache, "\"Cache\"")]
        {
            assert_eq!(serde_json::to_string(&source).unwrap(), saved);
            assert_eq!(serde_json::from_str::<Source>(saved).unwrap(), source);
        }
        assert!(serde_json::from_str::<Origin>("\"Mirror\"").is_err());
        assert!(serde_json::from_str::<Source>("\"Mirror\"").is_err());
        // The three "not a failure" job endings must stay distinct for the UI to tell apart.
        assert_ne!(PAUSED, CANCELLED);
        assert_ne!(PAUSED, INSTALL_CANCELLED);
        assert_ne!(CANCELLED, INSTALL_CANCELLED);
    }

    #[test]
    fn backend_options_default_empty_and_round_trip() {
        let default = BackendOptions::default();
        assert_eq!(default.install_locations, InstallLocations::default());
        assert!(default.kinds.is_empty());
        assert!(!default.prereleases);
        assert_eq!(serde_json::from_str::<BackendOptions>("{}").unwrap(), default);
        // Unknown fields from a newer build are ignored, not fatal.
        assert_eq!(serde_json::from_str::<BackendOptions>(r#"{"future":true}"#).unwrap(), default);
        let mut options = BackendOptions { kinds: vec![PackageKind::Msi, PackageKind::PortableZip], prereleases: true, ..Default::default() };
        options.install_locations.root = Some("/Apps".into());
        options.install_locations.per_app.insert("wordcraft".into(), "/W".into());
        options.install_locations.per_app.insert("cadcraft".into(), "/C".into());
        let saved = serde_json::to_string(&options).unwrap();
        assert_eq!(serde_json::from_str::<BackendOptions>(&saved).unwrap(), options);
        // Per-app folders serialize in app order (BTreeMap), whatever the insert order was.
        assert!(saved.find("cadcraft").unwrap() < saved.find("wordcraft").unwrap(), "{saved}");
    }

    #[test]
    fn install_locations_parse_partially_and_an_empty_override_still_wins() {
        assert_eq!(serde_json::from_str::<InstallLocations>("{}").unwrap(), InstallLocations::default());
        let root_only: InstallLocations = serde_json::from_str(r#"{"root":"/Apps"}"#).unwrap();
        assert_eq!(root_only.folder("photocraft"), Some("/Apps"));
        let app_only: InstallLocations = serde_json::from_str(r#"{"per_app":{"photocraft":"/P"}}"#).unwrap();
        assert_eq!(app_only.folder("photocraft"), Some("/P"));
        assert_eq!(app_only.folder("filmcraft"), None);
        // An override that is present but empty is still the answer: folder() never falls through.
        let mut locations = InstallLocations { root: Some("/Apps".into()), ..Default::default() };
        locations.per_app.insert("photocraft".into(), String::new());
        assert_eq!(locations.folder("photocraft"), Some(""));
    }

    #[test]
    fn a_nulled_saved_field_reads_as_default_and_keeps_the_rest() {
        // `null` is not "missing": without care it fails the whole struct and
        // every setting saved beside it is lost with it.
        assert_eq!(
            serde_json::from_str::<BackendOptions>(r#"{"install_locations":null,"kinds":null,"prereleases":null}"#).unwrap(),
            BackendOptions::default()
        );
        let mixed: BackendOptions = serde_json::from_str(r#"{"kinds":null,"prereleases":true}"#).unwrap();
        assert!(mixed.kinds.is_empty());
        assert!(mixed.prereleases);
        let locations: InstallLocations = serde_json::from_str(r#"{"root":"/Apps","per_app":null}"#).unwrap();
        assert_eq!(locations.folder("photocraft"), Some("/Apps"));
        let locations: InstallLocations = serde_json::from_str(r#"{"root":null,"per_app":{"photocraft":"/P"}}"#).unwrap();
        assert_eq!(locations.folder("photocraft"), Some("/P"));
        assert_eq!(locations.folder("filmcraft"), None);
    }

    #[test]
    fn latest_release_variants_round_trip() {
        for latest in [LatestRelease::None, LatestRelease::Failed("offline".into()), LatestRelease::Found(Release::default())] {
            let saved = serde_json::to_string(&latest).unwrap();
            assert_eq!(serde_json::from_str::<LatestRelease>(&saved).unwrap(), latest);
        }
        assert_eq!(serde_json::to_string(&LatestRelease::None).unwrap(), "\"None\"");
        assert!(serde_json::from_str::<LatestRelease>("\"Unknown\"").is_err());
    }

    #[test]
    fn backend_trait_defaults_serve_the_builtin_catalog() {
        struct Fake;
        impl Backend for Fake {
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
        let fake = Fake;
        assert!(!fake.dynamic_catalog());
        let catalog = fake.catalog();
        assert_eq!(catalog.len(), crate::SUITE.len());
        for (info, app) in catalog.iter().zip(crate::SUITE.iter()) {
            assert_eq!(info.id, app.id);
            assert_eq!(info.name, app.name);
            assert_eq!(info.repo, app.repo);
        }
    }
}

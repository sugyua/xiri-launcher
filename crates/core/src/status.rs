//! What's installed plus what's released → what to tell the user.

use serde::{Deserialize, Serialize};

use crate::version::{self, Version};

/// How an installed copy got onto the machine, which decides how to update and remove it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstallSource {
    /// Installed by this launcher (it keeps a record and can update or remove it).
    Launcher,
    /// A macOS `.app` the user put in Applications.
    MacApp,
    /// A Windows Installer (MSI) install.
    Msi,
    /// A Debian package.
    Deb,
    /// An RPM package.
    Rpm,
    /// An Arch Linux package: the release's own (`ai.storyteller.<app>`), or `<app>`, `<app>-bin`
    /// or `<app>-git` from the AUR or a repository.
    Pacman,
    /// A Flatpak.
    Flatpak,
    /// An AppImage file found on disk.
    AppImage,
    /// A binary found on `PATH` or in a system prefix.
    Binary,
}

impl InstallSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Launcher => "Xiri Launcher",
            Self::MacApp => "Applications folder",
            Self::Msi => "Windows Installer",
            Self::Deb => "Debian package",
            Self::Rpm => "RPM package",
            Self::Pacman => "Arch package",
            Self::Flatpak => "Flatpak",
            Self::AppImage => "AppImage",
            Self::Binary => "System binary",
        }
    }

    /// Whether the launcher may replace or remove this copy itself. Packages owned by a system
    /// package manager (deb, rpm, Flatpak) are updated through that manager instead.
    pub fn launcher_can_update(self) -> bool {
        matches!(self, Self::Launcher | Self::MacApp | Self::Msi | Self::AppImage | Self::Deb)
    }
}

/// An installed copy of an app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    /// `None` when the copy is there but its version couldn't be read.
    pub version: Option<Version>,
    pub source: InstallSource,
    /// Where it lives: the `.app`, the exe, the AppImage, or the binary of a package.
    pub location: String,
    /// The package that installed it, for package-manager installs (`photocraft-bin`).
    #[serde(default)]
    pub package: Option<String>,
}

/// The status shown on an app's card or row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppStatus {
    /// Still waiting for the first answer.
    Checking,
    /// Released and not installed.
    Available,
    /// Installed, and the installed version is the latest.
    UpToDate,
    /// Installed, and a newer version is out.
    UpdateAvailable,
    /// Installed, but the latest release couldn't be checked (offline, rate-limited).
    Installed,
    /// Not installed and nothing is published for this platform.
    Unavailable,
    /// The app has no releases yet.
    NoRelease,
}

impl AppStatus {
    pub fn is_installed(&self) -> bool {
        matches!(self, Self::UpToDate | Self::UpdateAvailable | Self::Installed)
    }
}

/// What the latest-release lookup produced for an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Latest<'a> {
    Pending,
    Failed,
    NoRelease,
    Found { version: Option<&'a Version>, has_asset: bool },
}

pub fn status(installed: Option<&Installed>, latest: Latest<'_>) -> AppStatus {
    match (installed, latest) {
        (None, Latest::Pending) => AppStatus::Checking,
        (None, Latest::NoRelease) => AppStatus::NoRelease,
        (None, Latest::Failed) => AppStatus::Unavailable,
        (None, Latest::Found { has_asset, .. }) => {
            if has_asset {
                AppStatus::Available
            } else {
                AppStatus::Unavailable
            }
        }
        (Some(_), Latest::Pending | Latest::Failed | Latest::NoRelease) => AppStatus::Installed,
        (Some(inst), Latest::Found { version: latest, .. }) => match (latest, inst.version.as_ref()) {
            (Some(l), Some(i)) if version::is_update(l, i) => AppStatus::UpdateAvailable,
            (Some(_), Some(_)) => AppStatus::UpToDate,
            // Version unknown on one side: we can't promise "up to date".
            _ => AppStatus::Installed,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(v: &str) -> Installed {
        Installed { version: version::parse(v), source: InstallSource::Launcher, location: String::new(), package: None }
    }

    #[test]
    fn status_covers_every_case() {
        let v5 = Version::new(0, 5, 0);
        let found = |has_asset| Latest::Found { version: Some(&v5), has_asset };
        assert_eq!(status(None, Latest::Pending), AppStatus::Checking);
        assert_eq!(status(None, found(true)), AppStatus::Available);
        assert_eq!(status(None, found(false)), AppStatus::Unavailable);
        assert_eq!(status(None, Latest::NoRelease), AppStatus::NoRelease);
        assert_eq!(status(Some(&inst("0.4.0")), found(true)), AppStatus::UpdateAvailable);
        assert_eq!(status(Some(&inst("0.5.0")), found(true)), AppStatus::UpToDate);
        // Newer than the latest release (a local build): not an update, still current.
        assert_eq!(status(Some(&inst("0.6.0")), found(true)), AppStatus::UpToDate);
        assert_eq!(status(Some(&inst("0.4.0")), Latest::Failed), AppStatus::Installed);
        assert_eq!(status(Some(&inst("garbage")), found(true)), AppStatus::Installed);
        assert!(AppStatus::UpdateAvailable.is_installed() && !AppStatus::Available.is_installed());
    }

    #[test]
    fn status_without_a_version_on_either_side_never_promises_up_to_date() {
        let v5 = Version::new(0, 5, 0);
        // Not installed and the lookup failed: nothing to offer, unlike `Checking`.
        assert_eq!(status(None, Latest::Failed), AppStatus::Unavailable);
        // Installed, but the latest release is unknown for three different reasons.
        for latest in [Latest::Pending, Latest::Failed, Latest::NoRelease] {
            assert_eq!(status(Some(&inst("0.4.0")), latest), AppStatus::Installed);
        }
        // A release was found but its version couldn't be read.
        let unversioned = Latest::Found { version: None, has_asset: true };
        assert_eq!(status(Some(&inst("0.4.0")), unversioned.clone()), AppStatus::Installed);
        // Neither side has a version.
        assert_eq!(status(Some(&inst("garbage")), unversioned), AppStatus::Installed);
        // For an installed copy the asset list doesn't hide the verdict: a newer
        // release with no asset for this platform is still an update, and the
        // same version is still up to date.
        let no_asset = Latest::Found { version: Some(&v5), has_asset: false };
        assert_eq!(status(Some(&inst("0.4.0")), no_asset.clone()), AppStatus::UpdateAvailable);
        assert_eq!(status(Some(&inst("0.5.0")), no_asset), AppStatus::UpToDate);
    }

    #[test]
    fn only_the_launcher_managed_sources_can_be_updated_by_the_launcher() {
        let cases = [
            (InstallSource::Launcher, "Xiri Launcher", true),
            (InstallSource::MacApp, "Applications folder", true),
            (InstallSource::Msi, "Windows Installer", true),
            (InstallSource::Deb, "Debian package", false),
            (InstallSource::Rpm, "RPM package", false),
            (InstallSource::Pacman, "Arch package", false),
            (InstallSource::Flatpak, "Flatpak", false),
            (InstallSource::AppImage, "AppImage", true),
            (InstallSource::Binary, "System binary", false),
        ];
        let mut labels: Vec<&str> = cases.iter().map(|(_, label, _)| *label).collect();
        for (source, label, can_update) in cases {
            assert_eq!(source.label(), label, "{source:?}");
            assert_eq!(source.launcher_can_update(), can_update, "{source:?}");
        }
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), cases.len(), "every source needs its own label");
    }

    #[test]
    fn is_installed_only_for_the_three_installed_statuses() {
        for status in [AppStatus::UpToDate, AppStatus::UpdateAvailable, AppStatus::Installed] {
            assert!(status.is_installed(), "{status:?}");
        }
        for status in [AppStatus::Checking, AppStatus::Available, AppStatus::Unavailable, AppStatus::NoRelease] {
            assert!(!status.is_installed(), "{status:?}");
        }
    }

    #[test]
    fn installed_record_round_trips_and_old_records_without_package_still_load() {
        let record = Installed {
            version: version::parse("0.5.0"),
            source: InstallSource::Pacman,
            location: "/usr/bin/app".into(),
            package: Some("app-bin".into()),
        };
        let json = serde_json::to_string(&record).unwrap();
        assert_eq!(serde_json::from_str::<Installed>(&json).unwrap(), record);
        // Records written before `package` existed load with it empty.
        let old: Installed = serde_json::from_str(r#"{"version":"0.5.0","source":"Deb","location":"/usr/bin/app"}"#).unwrap();
        assert_eq!(old.source, InstallSource::Deb);
        assert_eq!(old.version, version::parse("0.5.0"));
        assert_eq!(old.package, None);
        // An unreadable version is stored as null, not dropped.
        let unversioned: Installed = serde_json::from_str(r#"{"version":null,"source":"Binary","location":"/opt/app","package":null}"#).unwrap();
        assert_eq!(unversioned.version, None);
        assert_eq!(unversioned.package, None);
        // A source this build doesn't know is an error, not a guess.
        assert!(serde_json::from_str::<Installed>(r#"{"version":null,"source":"Snap","location":"/snap/app"}"#).is_err());
    }
}

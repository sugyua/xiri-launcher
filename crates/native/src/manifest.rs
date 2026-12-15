//! The launcher's record of what it installed itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xiri_launcher_core::PackageKind;

/// One app the launcher installed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub version: String,
    pub kind: PackageKind,
    /// The `.app`, the exe, the AppImage, or the folder of an unpacked tarball.
    pub path: PathBuf,
    /// Unix seconds.
    pub installed_at: i64,
    /// Every file installed, for tree installs (FreeBSD), so removal takes exactly those.
    #[serde(default)]
    pub files: Vec<PathBuf>,
    /// The files are in a system prefix and removing them needs root.
    #[serde(default)]
    pub needs_root: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub apps: BTreeMap<String, Record>,
}

impl Manifest {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::paths::write_atomic(path, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_survives_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        assert_eq!(Manifest::load(&path), Manifest::default());
        let mut m = Manifest::default();
        m.apps.insert(
            "photocraft".into(),
            Record { version: "0.5.0".into(), kind: PackageKind::AppImage, path: "/x/y".into(), installed_at: 1, files: vec![], needs_root: false },
        );
        m.save(&path).unwrap();
        assert_eq!(Manifest::load(&path), m);
        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(Manifest::load(&path), Manifest::default());
    }

    #[test]
    fn an_old_record_without_files_or_needs_root_gets_defaults() {
        let record: Record = serde_json::from_str(
            r#"{"version":"0.4.0","kind":"AppImage","path":"/x/y","installed_at":7}"#,
        )
        .unwrap();
        assert_eq!(record.version, "0.4.0");
        assert_eq!(record.kind, PackageKind::AppImage);
        assert!(record.files.is_empty());
        assert!(!record.needs_root);
    }

    #[test]
    fn a_manifest_with_an_unknown_kind_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        std::fs::write(
            &path,
            br#"{"apps":{"x":{"version":"1","kind":"NoSuchKind","path":"/x","installed_at":1}}}"#,
        )
        .unwrap();
        assert_eq!(Manifest::load(&path), Manifest::default());
        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(Manifest::load(&path), Manifest::default());
    }

    #[test]
    fn save_creates_the_parent_folder_and_keeps_every_app() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("installed.json");
        let mut m = Manifest::default();
        for name in ["zeta", "alfa"] {
            m.apps.insert(
                name.into(),
                Record {
                    version: "1.0.0".into(),
                    kind: PackageKind::TarGz,
                    path: format!("/x/{name}").into(),
                    installed_at: 3,
                    files: vec![format!("/x/{name}/bin").into()],
                    needs_root: true,
                },
            );
        }
        m.save(&path).unwrap();
        let loaded = Manifest::load(&path);
        assert_eq!(loaded, m);
        assert_eq!(loaded.apps.keys().collect::<Vec<_>>(), ["alfa", "zeta"]);
    }
}

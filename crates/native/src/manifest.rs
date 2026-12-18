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
    /// Reads the record, keeping every app whose entry still parses. One entry this build
    /// can't read (a package kind from a newer launcher, a field of the wrong type) must not
    /// lose the rest: this file is the only note of what to uninstall, and the next save
    /// would otherwise write the loss back over all of it. A file that isn't a manifest at
    /// all still reads as empty, as before.
    pub fn load(path: &Path) -> Self {
        let Some(apps) = std::fs::read(path)
            .ok()
            .and_then(|b| {
                // A UTF-8 byte order mark (a Windows editor saving the file) is not part of
                // the JSON; without stripping it every record would read as lost.
                let b = if b.starts_with(&[0xef, 0xbb, 0xbf]) { &b[3..] } else { &b[..] };
                serde_json::from_slice::<serde_json::Value>(b).ok()
            })
            .and_then(|v| v.get("apps").and_then(serde_json::Value::as_object).cloned())
        else {
            return Self::default();
        };
        let apps = apps
            .into_iter()
            .filter_map(|(id, entry)| match serde_json::from_value::<Record>(entry) {
                Ok(record) => Some((id, record)),
                Err(e) => {
                    log::warn!("installed record for {id} can't be read and is skipped: {e}");
                    None
                }
            })
            .collect();
        Self { apps }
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
        let record: Record = serde_json::from_str(r#"{"version":"0.4.0","kind":"AppImage","path":"/x/y","installed_at":7}"#).unwrap();
        assert_eq!(record.version, "0.4.0");
        assert_eq!(record.kind, PackageKind::AppImage);
        assert!(record.files.is_empty());
        assert!(!record.needs_root);
    }

    #[test]
    fn a_manifest_with_an_unknown_kind_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        std::fs::write(&path, br#"{"apps":{"x":{"version":"1","kind":"NoSuchKind","path":"/x","installed_at":1}}}"#).unwrap();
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
        assert_eq!(loaded.apps.keys().map(String::as_str).collect::<Vec<_>>(), ["alfa", "zeta"]);
    }

    #[test]
    fn one_unreadable_record_does_not_lose_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        // A kind from a newer launcher, a version of the wrong type and a non-object entry
        // sit beside two good records; only the good ones come back.
        std::fs::write(
            &path,
            br#"{"apps":{
                "good":{"version":"1.0.0","kind":"AppImage","path":"/x/good","installed_at":1},
                "future":{"version":"2.0.0","kind":"NoSuchKind","path":"/x/future","installed_at":2},
                "typed":{"version":3,"kind":"TarGz","path":"/x/typed","installed_at":3},
                "junk":"not a record",
                "also-good":{"version":"1.1.0","kind":"Msi","path":"/x/also","installed_at":4,"files":[],"needs_root":true}
            }}"#,
        )
        .unwrap();
        let loaded = Manifest::load(&path);
        assert_eq!(loaded.apps.keys().map(String::as_str).collect::<Vec<_>>(), ["also-good", "good"]);
        assert_eq!(loaded.apps["good"].kind, PackageKind::AppImage);
        assert!(loaded.apps["also-good"].needs_root);
    }

    #[test]
    fn a_file_that_is_not_a_manifest_reads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        for text in ["[]", "null", "42", r#"{"apps":[]}"#, r#"{"apps":null}"#, r#"{"other":{}}"#] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(Manifest::load(&path), Manifest::default(), "{text}");
        }
        // Unknown fields, top-level and per record, are a newer launcher's business.
        std::fs::write(&path, br#"{"format":2,"apps":{"x":{"version":"1","kind":"Deb","path":"/x","installed_at":1,"channel":"beta"}}}"#).unwrap();
        let loaded = Manifest::load(&path);
        assert_eq!(loaded.apps.len(), 1);
        assert_eq!(loaded.apps["x"].kind, PackageKind::Deb);
    }

    #[test]
    fn a_byte_order_mark_does_not_lose_every_record() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        let mut m = Manifest::default();
        m.apps.insert(
            "photocraft".into(),
            Record { version: "0.5.0".into(), kind: PackageKind::AppImage, path: "/x/y".into(), installed_at: 1, files: vec![], needs_root: false },
        );
        m.save(&path).unwrap();
        // The same file after a Windows editor saved it: BOM in front, CRLF line endings.
        let text = std::fs::read_to_string(&path).unwrap().replace('\n', "\r\n");
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend_from_slice(text.as_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(Manifest::load(&path), m);
    }

    #[test]
    fn records_with_wrongly_typed_fields_are_skipped_not_fatal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        std::fs::write(
            &path,
            br#"{"apps":{
                "good":{"version":"1.0.0","kind":"Deb","path":"/x/good","installed_at":1},
                "float-time":{"version":"1","kind":"Deb","path":"/x/a","installed_at":1.5},
                "string-files":{"version":"1","kind":"Deb","path":"/x/b","installed_at":1,"files":[42]},
                "string-root":{"version":"1","kind":"Deb","path":"/x/c","installed_at":1,"needs_root":"yes"},
                "no-path":{"version":"1","kind":"Deb","installed_at":1}
            }}"#,
        )
        .unwrap();
        let loaded = Manifest::load(&path);
        assert_eq!(loaded.apps.keys().map(String::as_str).collect::<Vec<_>>(), ["good"]);
    }

    #[test]
    fn load_and_save_fail_softly_on_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.json");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("keep.txt"), b"keep").unwrap();
        // A directory where the manifest belongs reads as empty and refuses the save,
        // leaving whatever is inside untouched.
        assert_eq!(Manifest::load(&path), Manifest::default());
        assert!(Manifest::default().save(&path).is_err());
        assert_eq!(std::fs::read(path.join("keep.txt")).unwrap(), b"keep");
        // Saving over garbage replaces it whole and leaves no temporary file behind.
        let file = dir.path().join("other.json");
        std::fs::write(&file, b"{not json").unwrap();
        Manifest::default().save(&file).unwrap();
        assert_eq!(Manifest::load(&file), Manifest::default());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

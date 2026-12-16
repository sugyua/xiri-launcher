//! Owned GitHub catalog and the versioned Xiri package contract.
use serde::{Deserialize, Serialize};

pub const OWNER: &str = "sugyua";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub repo: String,
    pub color: [u8; 3],
    pub ink_light: [u8; 3],
    pub ink_dark: [u8; 3],
    #[serde(default)]
    pub default_branch: String,
    #[serde(default)]
    pub manifest: Option<XiriManifest>,
    #[serde(default)]
    pub manifest_error: Option<String>,
}

impl AppInfo {
    pub fn trusted(&self) -> bool {
        valid_entry_path(&self.id) && !self.id.contains('/') && self.repo.eq_ignore_ascii_case(&format!("{OWNER}/{}", self.id))
    }
    pub fn repo_url(&self) -> String {
        format!("https://github.com/{}", self.repo)
    }
    pub fn releases_url(&self) -> String {
        format!("{}/releases", self.repo_url())
    }
    pub fn website(&self) -> String {
        self.repo_url()
    }
    pub fn stems(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.id.as_str())
    }
}

impl From<&crate::CraftApp> for AppInfo {
    fn from(a: &crate::CraftApp) -> Self {
        Self {
            id: a.id.into(),
            name: a.name.into(),
            tagline: a.tagline.into(),
            repo: a.repo.into(),
            color: a.color,
            ink_light: a.ink_light,
            ink_dark: a.ink_dark,
            default_branch: "main".into(),
            manifest: None,
            manifest_error: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Exe,
    Powershell,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageEntry {
    pub kind: EntryKind,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsPackage {
    pub asset: String,
    pub entry: PackageEntry,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    #[default]
    Program,
    Game,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XiriManifest {
    pub schema_version: u32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub category: Category,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub windows: Option<WindowsPackage>,
}
fn yes() -> bool {
    true
}

pub fn valid_entry_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 240 || path.contains(['\\', ':', '\0']) {
        return false;
    }
    path.split('/').all(|part| {
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        !part.is_empty()
            && part != "."
            && part != ".."
            && !part.ends_with(['.', ' '])
            && !part.chars().any(|c| c.is_control() || "<>\"|?*".contains(c))
            && !matches!(
                stem.as_str(),
                "CON"
                    | "PRN"
                    | "AUX"
                    | "NUL"
                    | "CONIN$"
                    | "CONOUT$"
                    | "COM\u{b9}"
                    | "COM\u{b2}"
                    | "COM\u{b3}"
                    | "LPT\u{b9}"
                    | "LPT\u{b2}"
                    | "LPT\u{b3}"
            )
            && !(stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes().get(3).is_some_and(|b| b.is_ascii_digit()))
    })
}

pub fn parse_manifest(bytes: &[u8]) -> Result<XiriManifest, String> {
    if bytes.len() > 65536 {
        return Err("O manifesto excede 64 KiB".into());
    }
    let m: XiriManifest = serde_json::from_slice(bytes).map_err(|e| format!("Manifesto inválido: {e}"))?;
    if m.schema_version != 1 {
        return Err("Versão de manifesto não suportada".into());
    }
    if m.icon.as_ref().is_some_and(|icon| !valid_entry_path(icon) || !icon.ends_with(".png")) {
        return Err("Ícone deve ser um PNG com caminho relativo no repositório".into());
    }
    if let Some(w) = &m.windows {
        if !valid_entry_path(&w.entry.path) || !valid_entry_path(&w.asset) || w.asset.contains('/') || !w.asset.ends_with(".zip") {
            return Err("Caminho ou pacote Windows inválido".into());
        }
        let extension = match w.entry.kind {
            EntryKind::Exe => ".exe",
            EntryKind::Powershell => ".ps1",
        };
        if !w.entry.path.to_ascii_lowercase().ends_with(extension) {
            return Err("Tipo de entrada incompatível com a extensão".into());
        }
    }
    Ok(m)
}

#[derive(Clone, Debug, Deserialize)]
pub struct Owner {
    pub login: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Repository {
    pub name: String,
    pub full_name: String,
    pub owner: Owner,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub default_branch: String,
    #[serde(default)]
    pub fork: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub private: bool,
}

pub fn catalog(repositories: Vec<Repository>) -> Vec<AppInfo> {
    let mut apps: Vec<_> = repositories
        .into_iter()
        .filter(|r| {
            r.owner.login.eq_ignore_ascii_case(OWNER)
                && r.full_name.eq_ignore_ascii_case(&format!("{}/{}", r.owner.login, r.name))
                && !r.fork
                && !r.archived
                && !r.private
                && !["xiri-launcher", OWNER].iter().any(|n| r.name.eq_ignore_ascii_case(n))
                && valid_entry_path(&r.name)
                && !r.name.contains('/')
        })
        .map(|r| AppInfo {
            id: r.name.clone(),
            name: r.name,
            tagline: r.description.unwrap_or_default(),
            repo: r.full_name,
            color: [113, 83, 230],
            ink_light: [91, 57, 190],
            ink_dark: [181, 157, 255],
            default_branch: r.default_branch,
            manifest: None,
            manifest_error: None,
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.repo.eq_ignore_ascii_case(&b.repo));
    apps
}

pub fn package_asset<'a>(app: &AppInfo, release: &'a crate::Release) -> Option<&'a crate::Asset> {
    let windows = app.manifest.as_ref()?.windows.as_ref()?;
    let checksum = release.assets.iter().any(|a| a.name == "SHA256SUMS.txt");
    if !checksum || app.manifest_error.is_some() {
        return None;
    }
    release.assets.iter().find(|a| a.name == windows.asset)
}

pub fn trusted_download_url(url: &str, repo: &str) -> bool {
    if url.len() > 16_384 || url.chars().any(|c| c.is_whitespace() || c.is_control()) || url.contains('\\') {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    match host {
        "github.com" => crate::release::download_url_under(url, &crate::release::download_prefix(repo)),
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com" | "github-releases.githubusercontent.com" => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Asset, Release};

    fn app(id: &str, repo: &str) -> AppInfo {
        AppInfo {
            id: id.into(),
            name: id.into(),
            tagline: String::new(),
            repo: repo.into(),
            color: [0, 0, 0],
            ink_light: [0, 0, 0],
            ink_dark: [0, 0, 0],
            default_branch: "main".into(),
            manifest: None,
            manifest_error: None,
        }
    }

    fn repo(name: &str, owner: &str) -> Repository {
        Repository {
            name: name.into(),
            full_name: format!("{owner}/{name}"),
            owner: Owner { login: owner.into() },
            description: None,
            default_branch: "main".into(),
            fork: false,
            archived: false,
            private: false,
        }
    }

    #[test]
    fn trusted_only_for_the_owners_repo_matching_the_id() {
        assert!(app("destinia", "sugyua/destinia").trusted());
        // Owner/repo case does not matter; the id must still be the repo name.
        assert!(app("destinia", "Sugyua/Destinia").trusted());
        assert!(!app("destinia", "other/destinia").trusted());
        assert!(!app("destinia", "sugyua/other").trusted());
        assert!(!app("../destinia", "sugyua/../destinia").trusted());
        assert!(!app("a/b", "sugyua/a/b").trusted());
        assert!(!app("", "sugyua/").trusted());
    }

    #[test]
    fn app_urls_and_stems_come_from_the_repo_and_id() {
        let a = app("sensor-panel", "sugyua/sensor-panel");
        assert_eq!(a.repo_url(), "https://github.com/sugyua/sensor-panel");
        assert_eq!(a.releases_url(), "https://github.com/sugyua/sensor-panel/releases");
        assert_eq!(a.website(), a.repo_url());
        assert_eq!(a.stems().collect::<Vec<_>>(), ["sensor-panel"]);
    }

    #[test]
    fn craft_app_conversion_keeps_identity_and_starts_without_a_manifest() {
        let launcher = AppInfo::from(&crate::catalog::LAUNCHER);
        assert_eq!(launcher.id, "xiri-launcher");
        assert_eq!(launcher.default_branch, "main");
        assert!(launcher.manifest.is_none() && launcher.manifest_error.is_none());
        assert!(launcher.trusted());
        // The built-in suite lives under another owner, so it is never "owned".
        let suite = AppInfo::from(&crate::SUITE[0]);
        assert_eq!(suite.repo, format!("storytold/{}", suite.id));
        assert!(!suite.trusted());
    }

    #[test]
    fn manifest_defaults_are_visible_program_without_windows_package() {
        let m = parse_manifest(br#"{"schema_version":1}"#).unwrap();
        assert!(m.visible);
        assert_eq!(m.category, Category::Program);
        assert!(m.title.is_none() && m.description.is_none() && m.icon.is_none() && m.windows.is_none());
    }

    #[test]
    fn manifest_accepts_a_hidden_game_with_icon_and_exe_entry() {
        let m = parse_manifest(
            br#"{"schema_version":1,"visible":false,"category":"game","description":"d","icon":"icons/app.png","windows":{"asset":"app-windows.zip","entry":{"kind":"exe","path":"App/APP.EXE"}}}"#,
        )
        .unwrap();
        assert!(!m.visible);
        assert_eq!(m.category, Category::Game);
        assert_eq!(m.icon.as_deref(), Some("icons/app.png"));
        let windows = m.windows.unwrap();
        assert_eq!(windows.entry.kind, EntryKind::Exe);
        assert_eq!(windows.asset, "app-windows.zip");
    }

    #[test]
    fn manifest_rejects_oversize_bad_json_schema_and_unknown_enums() {
        assert!(parse_manifest(&vec![b' '; 65_537]).is_err());
        assert!(parse_manifest(b"not json").is_err());
        assert!(parse_manifest(br#"{"schema_version":0}"#).is_err());
        assert!(parse_manifest(br#"{}"#).is_err());
        assert!(parse_manifest(br#"{"schema_version":1,"category":"tool"}"#).is_err());
        assert!(parse_manifest(br#"{"schema_version":1,"windows":{"asset":"x.zip","entry":{"kind":"bat","path":"x.bat"}}}"#).is_err());
    }

    #[test]
    fn manifest_icon_must_be_a_relative_lowercase_png() {
        assert!(parse_manifest(br#"{"schema_version":1,"icon":"a/b.png"}"#).is_ok());
        // The extension check is case-sensitive on purpose: the path is fetched as written.
        assert!(parse_manifest(br#"{"schema_version":1,"icon":"icon.PNG"}"#).is_err());
        assert!(parse_manifest(br#"{"schema_version":1,"icon":"/icon.png"}"#).is_err());
        assert!(parse_manifest(br#"{"schema_version":1,"icon":"icons\\app.png"}"#).is_err());
    }

    #[test]
    fn manifest_windows_package_must_be_a_flat_zip_with_matching_entry() {
        let manifest = |asset: &str, kind: &str, path: &str| {
            parse_manifest(
                format!(r#"{{"schema_version":1,"windows":{{"asset":"{asset}","entry":{{"kind":"{kind}","path":"{path}"}}}}}}"#).as_bytes(),
            )
        };
        assert!(manifest("app.zip", "powershell", "Painel.PS1").is_ok());
        assert!(manifest("dir/app.zip", "exe", "app.exe").is_err());
        assert!(manifest("app.tar", "exe", "app.exe").is_err());
        assert!(manifest("../app.zip", "exe", "app.exe").is_err());
        assert!(manifest("app.zip", "exe", "app.ps1").is_err());
        assert!(manifest("app.zip", "powershell", "app.exe").is_err());
        assert!(manifest("app.zip", "exe", "CON.exe").is_err());
    }

    #[test]
    fn entry_paths_reject_reserved_names_controls_and_overlong_paths() {
        for path in ["COM1", "lpt9.txt", "a\u{7}b", "a<b", "a|b", "a?b", "a*b", "a\"b", "app.", "app "] {
            assert!(!valid_entry_path(path), "{path:?}");
        }
        // Only the exact reserved stems are blocked, not names that merely start alike.
        for path in ["COM10", "console", "contact.txt", ".hidden/app.exe"] {
            assert!(valid_entry_path(path), "{path:?}");
        }
        assert!(valid_entry_path(&"a".repeat(240)));
        assert!(!valid_entry_path(&"a".repeat(241)));
    }

    #[test]
    fn catalog_sorts_dedups_and_filters_untrusted_rows() {
        let mut private = repo("secret", OWNER);
        private.private = true;
        let mut mismatched = repo("renamed", OWNER);
        mismatched.full_name = format!("{OWNER}/other");
        let mut described = repo("beta", "Sugyua");
        described.description = Some("Beta app".into());
        described.default_branch = "dev".into();
        let apps = catalog(vec![
            repo("zebra", OWNER),
            repo("alpha", OWNER),
            repo("Alpha", OWNER),
            described,
            private,
            mismatched,
            repo("..", OWNER),
            repo("bad:name", OWNER),
        ]);
        let ids: Vec<_> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["alpha", "beta", "zebra"]);
        assert_eq!(apps[1].tagline, "Beta app");
        assert_eq!(apps[1].default_branch, "dev");
        assert_eq!(apps[0].tagline, "");
        assert!(apps.iter().all(|a| a.manifest.is_none() && a.trusted()));
    }

    #[test]
    fn package_asset_needs_manifest_checksum_and_no_manifest_error() {
        let asset = |name: &str| Asset { name: name.into(), size: 0, url: String::new(), sha256: None };
        let release = |names: &[&str]| Release { assets: names.iter().map(|n| asset(n)).collect(), ..Release::default() };
        let mut a = app("destinia", "sugyua/destinia");
        a.manifest = parse_manifest(br#"{"schema_version":1,"windows":{"asset":"app.zip","entry":{"kind":"exe","path":"app.exe"}}}"#).ok();
        let full = release(&["app.zip", "SHA256SUMS.txt"]);
        assert_eq!(package_asset(&a, &full).map(|x| x.name.as_str()), Some("app.zip"));
        // No checksum file, a differently-cased one, or the asset itself missing: no download.
        assert!(package_asset(&a, &release(&["app.zip"])).is_none());
        assert!(package_asset(&a, &release(&["app.zip", "sha256sums.txt"])).is_none());
        assert!(package_asset(&a, &release(&["SHA256SUMS.txt"])).is_none());
        a.manifest_error = Some("broken".into());
        assert!(package_asset(&a, &full).is_none());
        a.manifest_error = None;
        a.manifest = None;
        assert!(package_asset(&a, &full).is_none());
    }

    #[test]
    fn trusted_download_url_rejects_whitespace_backslashes_and_lookalike_hosts() {
        let repo = "sugyua/sensor-panel";
        assert!(trusted_download_url("https://objects.githubusercontent.com/a?signature=abc", repo));
        assert!(trusted_download_url("https://github-releases.githubusercontent.com/a", repo));
        for url in [
            "",
            "https://",
            "https://github.com@evil.test/sugyua/sensor-panel/releases/download/v1/a.zip",
            "https://github.com.evil.test/sugyua/sensor-panel/releases/download/v1/a.zip",
            "https://github.com/sugyua/sensor-panel/releases/download/v1/a b.zip",
            "https://github.com\\sugyua\\sensor-panel\\a.zip",
            "https://evil.test/a.zip",
        ] {
            assert!(!trusted_download_url(url, repo), "{url}");
        }
        let long = format!("https://objects.githubusercontent.com/{}", "a".repeat(16_384));
        assert!(!trusted_download_url(&long, repo));
    }

    #[test]
    fn entry_paths_reject_windows_console_devices_and_superscript_ports() {
        // Windows also reserves the console devices and the superscript
        // spellings of COM1-3/LPT1-3, with or without an extension.
        for path in ["CONIN$", "conout$.txt", "app/CONIN$.exe", "COM\u{b9}", "lpt\u{b2}.txt", "COM0", "LPT0"] {
            assert!(!valid_entry_path(path), "{path:?}");
        }
        for path in ["conin", "conout", "console$", "comin$.txt"] {
            assert!(valid_entry_path(path), "{path:?}");
        }
        assert!(!app("CON", "sugyua/CON").trusted());
    }

    #[test]
    fn catalog_accepts_full_name_case_difference_and_excludes_the_launcher() {
        // GitHub logins and repo names are case-insensitive, so a full_name
        // whose case differs from the login is still the same owned repo.
        let mut beta = repo("beta", "Sugyua");
        beta.full_name = "sugyua/beta".into();
        let apps = catalog(vec![beta, repo("XIRI-LAUNCHER", OWNER), repo("Sugyua", OWNER)]);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].repo, "sugyua/beta");
        assert!(apps[0].trusted());
        assert_eq!(apps[0].color, [113, 83, 230]);
    }

    #[test]
    fn manifest_tolerates_unknown_fields_and_the_exact_size_limit() {
        let m = parse_manifest(br#"{"schema_version":1,"title":"Painel","future_field":{"x":1}}"#).unwrap();
        assert_eq!(m.title.as_deref(), Some("Painel"));
        let mut padded = br#"{"schema_version":1}"#.to_vec();
        padded.resize(65_536, b' ');
        assert!(parse_manifest(&padded).is_ok());
        for bad in
            [br#"{"schema_version":"1"}"#.as_slice(), br#"{"schema_version":1.0}"#.as_slice(), br#"{"schema_version":1,"visible":null}"#.as_slice()]
        {
            assert!(parse_manifest(bad).is_err());
        }
        // Like the icon, the asset name is fetched as written: ".ZIP" is not ".zip".
        let upper = br#"{"schema_version":1,"windows":{"asset":"APP.ZIP","entry":{"kind":"exe","path":"app.exe"}}}"#;
        assert!(parse_manifest(upper).is_err());
    }

    #[test]
    fn package_asset_without_windows_package_or_with_duplicates() {
        let asset = |name: &str| Asset { name: name.into(), size: 0, url: String::new(), sha256: None };
        let mut a = app("destinia", "sugyua/destinia");
        a.manifest = parse_manifest(br#"{"schema_version":1}"#).ok();
        let full = Release { assets: vec![asset("app.zip"), asset("SHA256SUMS.txt")], ..Release::default() };
        assert!(package_asset(&a, &full).is_none());
        a.manifest = parse_manifest(br#"{"schema_version":1,"windows":{"asset":"app.zip","entry":{"kind":"exe","path":"app.exe"}}}"#).ok();
        let mut first = asset("app.zip");
        first.size = 1;
        let mut second = asset("app.zip");
        second.size = 2;
        let dup = Release { assets: vec![first, second, asset("SHA256SUMS.txt")], ..Release::default() };
        assert_eq!(package_asset(&a, &dup).map(|x| x.size), Some(1));
    }

    #[test]
    fn trusted_download_url_cdn_host_must_be_exact() {
        let repo = "sugyua/sensor-panel";
        assert!(trusted_download_url("https://release-assets.githubusercontent.com/a?signature=abc#frag", repo));
        for url in [
            "https://objects.githubusercontent.com:443/a",
            "https://user@objects.githubusercontent.com/a",
            "https://OBJECTS.githubusercontent.com/a",
            "HTTPS://objects.githubusercontent.com/a",
            "https://objects.githubusercontent.com\u{7f}/a",
        ] {
            assert!(!trusted_download_url(url, repo), "{url}");
        }
        let base = "https://objects.githubusercontent.com/";
        let exact = format!("{base}{}", "a".repeat(16_384 - base.len()));
        assert_eq!(exact.len(), 16_384);
        assert!(trusted_download_url(&exact, repo));
    }

    #[test]
    fn serde_defaults_fill_optional_fields() {
        let a: AppInfo = serde_json::from_str(
            r#"{"id":"a","name":"A","tagline":"","repo":"sugyua/a","color":[1,2,3],"ink_light":[0,0,0],"ink_dark":[255,255,255]}"#,
        )
        .unwrap();
        assert_eq!(a.default_branch, "");
        assert!(a.manifest.is_none() && a.manifest_error.is_none() && a.trusted());
        let r: Repository = serde_json::from_str(r#"{"name":"a","full_name":"sugyua/a","owner":{"login":"sugyua"}}"#).unwrap();
        assert!(!r.fork && !r.archived && !r.private && r.description.is_none());
        assert_eq!(Category::default(), Category::Program);
        assert_eq!(serde_json::to_string(&EntryKind::Powershell).unwrap(), "\"powershell\"");
        assert_eq!(serde_json::from_str::<Category>("\"game\"").unwrap(), Category::Game);
    }
}

//! GitHub releases: reading the API's answer and `SHA256SUMS.txt`.
//!
//! Everything here is untrusted input. Sizes are bounded by the caller, download links must point
//! at the app's own release downloads, and checksums must look like checksums.

use serde::{Deserialize, Serialize};

use crate::version::{self, Version};

/// One downloadable file of a release.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    /// Bytes; 0 when unknown.
    pub size: u64,
    /// `https://github.com/<repo>/releases/download/<tag>/<name>`.
    pub url: String,
    /// Lowercase hex SHA-256, when GitHub or `SHA256SUMS.txt` told us.
    pub sha256: Option<String>,
}

/// A published release of one app.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub version: Option<Version>,
    /// `PhotoCraft v0.5.0`
    pub name: String,
    /// Unix seconds; `None` when only the tag is known.
    pub published_at: Option<i64>,
    pub html_url: String,
    /// Release notes (Markdown), capped.
    pub notes: String,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn version_label(&self) -> String {
        self.version.as_ref().map_or_else(|| self.tag.clone(), ToString::to_string)
    }

    /// Fills in checksums from a `SHA256SUMS.txt` for assets that don't have one.
    pub fn apply_sums(&mut self, sums: &[(String, String)]) {
        for asset in &mut self.assets {
            if asset.sha256.is_none() {
                asset.sha256 = sums.iter().find(|(_, n)| *n == asset.name).map(|(h, _)| h.clone());
            }
        }
    }

    pub fn sums_asset(&self) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == "SHA256SUMS.txt")
    }
}

const MAX_NOTES: usize = 64 * 1024;

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether `url` is safe to hand to the system browser from untrusted text (release notes):
/// `https` only, a host, no user-info, no spaces or control characters, and no shell metacharacters.
///
/// The system opener is not always a direct `open`: the pinned `webbrowser` crate's WSL fallback
/// passes the URL to `cmd.exe /c start` while escaping only `^` and `&`, so a character like `|`
/// in an otherwise valid URL becomes a command separator (CWE-78). Because a legitimate
/// `https://` web link never needs these characters unescaped, we refuse any URL that contains a
/// shell/cmd metacharacter rather than rely on the opener to neutralise it.
pub fn safe_web_link(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    url.len() <= 2000
        && !authority.is_empty()
        && !authority.contains(['@', '\\'])
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
        && !url.chars().any(is_shell_meta)
}

/// Characters a command interpreter (POSIX shells or `cmd.exe`) may treat specially. A real
/// `https` URL never needs any of them unescaped in a browser-opened link. `%` matters because
/// `cmd.exe` expands `%NAME%` references, and an expanded value could itself carry metacharacters.
pub fn is_shell_meta(c: char) -> bool {
    matches!(c, '|' | '&' | ';' | '<' | '>' | '(' | ')' | '$' | '`' | '"' | '\'' | '^' | '!' | '*' | '%' | '{' | '}' | '[' | ']')
}

/// The prefix every download of `repo` must start with.
pub fn download_prefix(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/download/")
}

/// Whether `url` is a download that truly belongs to `repo`.
///
/// A raw `starts_with(prefix)` check is not enough: a value such as
/// `https://github.com/storytold/craft-launcher/releases/download/../../../ATTACKER/REPO/releases/download/v1/x`
/// shares the prefix textually, yet its interpreted path escapes the repository. The link is
/// accepted only when the text after the prefix is exactly `<tag>/<name>` — two non-empty path
/// segments with no traversal (`.`/`..`), no additional slashes, no query or fragment, and no
/// backslash or percent-encoded separators that a client could later re-interpret.
pub fn download_url_under(url: &str, prefix: &str) -> bool {
    let Some(rest) = url.strip_prefix(prefix) else { return false };
    download_suffix_ok(rest)
}

/// Whether `url` sits under a developer mirror `base` (ending in `/`) without escaping it.
pub fn download_url_under_mirror(url: &str, base: &str) -> bool {
    let Some(rest) = url.strip_prefix(base) else { return false };
    // A mirror serves `<tag>/<name>` just like GitHub, but we only require that it can't climb out
    // of its own folder; its layout is otherwise the developer's business.
    !rest.is_empty() && !url.contains(['?', '#', '\\']) && !contains_traversal(rest) && !contains_encoded_separator(rest)
}

/// `<tag>/<name>`: exactly two non-empty segments, no traversal, no re-interpretable separators.
fn download_suffix_ok(rest: &str) -> bool {
    if rest.contains(['?', '#', '\\']) || contains_encoded_separator(rest) || contains_traversal(rest) {
        return false;
    }
    let mut parts = rest.split('/');
    let (Some(tag), Some(name), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    !tag.is_empty() && tag != "." && tag != ".." && tag.len() <= 64 && !tag.contains('\\') && valid_file_name(name)
}

/// Any `.` or `..` path segment that could climb out of the repository, including the
/// percent-encoded spellings (`%2e`, `.%2e`, `%2e.`, `%2e%2e`) a client may decode first.
fn contains_traversal(rest: &str) -> bool {
    rest.split('/').any(|seg| {
        let decoded = seg.to_ascii_lowercase().replace("%2e", ".");
        decoded == "." || decoded == ".."
    })
}

/// Percent-encoded slash or backslash (`%2f`, `%5c`): a client could decode these back into
/// separators after the check, so a confined URL must not contain them.
fn contains_encoded_separator(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    bytes.windows(3).any(|w| w[0] == b'%' && matches!(&w[1..].to_ascii_lowercase()[..], b"2f" | b"5c"))
}

/// Reads `GET /repos/<repo>/releases/latest` (or one element of `/releases`).
pub fn parse_github_release(json: &str, repo: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("unreadable answer from GitHub ({e})"))?;
    release_from_value(&v, repo)
}

/// Reads `GET /repos/<repo>/releases` and returns the newest stable (or any, with
/// `allow_prerelease`) published release.
pub fn parse_github_release_list(json: &str, repo: &str, allow_prerelease: bool) -> Result<Option<Release>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("unreadable answer from GitHub ({e})"))?;
    let list = v.as_array().ok_or("unexpected answer from GitHub")?;
    let mut best: Option<Release> = None;
    for item in list {
        if item["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Ok(r) = release_from_value(item, repo) else { continue };
        let Some(ver) = r.version.as_ref() else { continue };
        if !allow_prerelease && (r.prerelease || !version::is_stable(ver)) {
            continue;
        }
        let newer = best.as_ref().and_then(|b| b.version.as_ref()).is_none_or(|b| version::is_newer(ver, b));
        if newer {
            best = Some(r);
        }
    }
    Ok(best)
}

fn release_from_value(v: &serde_json::Value, repo: &str) -> Result<Release, String> {
    if let Some(msg) = v["message"].as_str() {
        return Err(if msg == "Not Found" { "no releases yet".into() } else { format!("GitHub says: {}", truncate(msg, 200)) });
    }
    let tag = v["tag_name"].as_str().filter(|t| !t.is_empty() && t.len() <= 64).ok_or("no release found")?.to_string();
    let releases = format!("https://github.com/{repo}/releases");
    let html_url = v["html_url"]
        .as_str()
        .filter(|u| {
            u.strip_prefix(&releases).is_some_and(|rest| {
                rest.starts_with('/') && !rest.contains(['?', '#', '\\']) && !contains_traversal(rest) && !contains_encoded_separator(rest)
            })
        })
        .map_or_else(|| releases.clone(), str::to_string);
    let prefix = download_prefix(repo);
    let assets = v["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    let name = a["name"].as_str().filter(|n| valid_file_name(n))?.to_string();
                    let url = a["browser_download_url"].as_str().filter(|u| download_url_under(u, &prefix))?.to_string();
                    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|h| is_hex64(h)).map(str::to_ascii_lowercase);
                    Some(Asset { name, size: a["size"].as_u64().unwrap_or(0), url, sha256 })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Release {
        version: version::parse(&tag),
        name: v["name"].as_str().map(|n| truncate(n, 120)).filter(|n| !n.is_empty()).unwrap_or_else(|| tag.clone()),
        tag,
        published_at: v["published_at"].as_str().and_then(crate::time::parse_rfc3339),
        html_url,
        notes: v["body"].as_str().map(|b| truncate(b, MAX_NOTES)).unwrap_or_default(),
        prerelease: v["prerelease"].as_bool().unwrap_or(false),
        assets,
    })
}

/// A release known only from its tag and `SHA256SUMS.txt` (the quota-free route: the
/// `releases/latest` redirect names the tag, and the sums list every file).
pub fn release_from_sums(repo: &str, tag: &str, sums: &[(String, String)]) -> Release {
    let prefix = download_prefix(repo);
    let mut assets: Vec<Asset> = sums
        .iter()
        .map(|(hash, name)| Asset { name: name.clone(), size: 0, url: format!("{prefix}{tag}/{name}"), sha256: Some(hash.clone()) })
        .collect();
    assets.push(Asset { name: "SHA256SUMS.txt".into(), size: 0, url: format!("{prefix}{tag}/SHA256SUMS.txt"), sha256: None });
    Release {
        tag: tag.to_string(),
        version: version::parse(tag),
        name: tag.to_string(),
        published_at: None,
        html_url: format!("https://github.com/{repo}/releases/tag/{tag}"),
        notes: String::new(),
        prerelease: false,
        assets,
    }
}

/// The tag in a `https://github.com/<repo>/releases/tag/<tag>` redirect target.
pub fn tag_from_redirect(location: &str, repo: &str) -> Option<String> {
    let rest = location.strip_prefix(&format!("https://github.com/{repo}/releases/tag/"))?;
    (!rest.is_empty() && rest.len() <= 64 && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))).then(|| rest.to_string())
}

/// Reads `sha256sum` output: `<hex>  <name>` (or `<hex> *<name>`) per line.
pub fn parse_sha256sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (hash, rest) = line.trim().split_once(char::is_whitespace)?;
            let name = rest.trim_start().trim_start_matches('*');
            (is_hex64(hash) && valid_file_name(name)).then(|| (hash.to_ascii_lowercase(), name.to_string()))
        })
        .collect()
}

/// A bare file name we'd be willing to save: no paths, no control characters.
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'))
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = "storytold/photocraft";

    #[test]
    fn only_plain_https_links_pass() {
        assert!(safe_web_link("https://github.com/storytold/photocraft/releases/tag/v1"));
        for bad in [
            "http://example.com/",
            "javascript:alert(1)",
            "file:///C:/Windows/System32/calc.exe",
            "ms-msdt:/id",
            "https://",
            "https://user@evil.example/",
            "https://example.com/a b",
            "https://example.com/\nx",
            "https:///path",
            // Shell/cmd metacharacters: the WSL opener fallback shells out, so these must be
            // refused even inside an otherwise valid https URL (CWE-78).
            "https://example.com/a|calc",
            "https://example.com/p?x=1&y=2",
            "https://example.com/`id`",
            "https://example.com/$(whoami)",
            "https://example.com/a;b",
            "https://example.com/a>b",
            "https://example.com/%COMSPEC%",
            "https://example.com/%PATH%",
        ] {
            assert!(!safe_web_link(bad), "{bad:?}");
        }
    }
    const HASH: &str = "8a5edab282632443219e051e4ade2d1d5bbc671c781051bf1437897cbdfea0f1";

    fn api_json(url: &str) -> String {
        format!(
            r#"{{"tag_name":"v0.5.0","name":"PhotoCraft v0.5.0","html_url":"https://github.com/storytold/photocraft/releases/tag/v0.5.0",
            "published_at":"2026-10-08T14:52:50Z","prerelease":false,"body":"Notes",
            "assets":[{{"name":"photocraft-0.5.0-macos-universal.dmg","size":123,"browser_download_url":"{url}","digest":"sha256:{HASH}"}}]}}"#
        )
    }

    #[test]
    fn reads_the_latest_release() {
        let r = parse_github_release(
            &api_json("https://github.com/storytold/photocraft/releases/download/v0.5.0/photocraft-0.5.0-macos-universal.dmg"),
            REPO,
        )
        .unwrap();
        assert_eq!(r.version, Some(Version::new(0, 5, 0)));
        assert_eq!(r.name, "PhotoCraft v0.5.0");
        assert_eq!(r.published_at, Some(1_791_471_170));
        assert_eq!(r.assets.len(), 1);
        assert_eq!(r.assets[0].sha256.as_deref(), Some(HASH));
        assert_eq!(r.assets[0].size, 123);
    }

    #[test]
    fn drops_downloads_that_point_elsewhere() {
        for url in ["https://evil.example/photocraft.dmg", "https://github.com/storytold/other/releases/download/v1/x.dmg", "javascript:alert(1)"] {
            let r = parse_github_release(&api_json(url), REPO).unwrap();
            assert!(r.assets.is_empty(), "{url}");
        }
        assert_eq!(parse_github_release(r#"{"message":"Not Found"}"#, REPO).unwrap_err(), "no releases yet");
        assert!(parse_github_release("<html>", REPO).is_err());
    }

    #[test]
    fn traversal_cannot_escape_the_repository() {
        // Raw-prefix matches but the interpreted path climbs into another repository (CWE-180).
        for url in [
            "https://github.com/storytold/photocraft/releases/download/../../../../attacker/repo/releases/download/v99/photocraft-99.0.0-linux-x86_64.AppImage",
            "https://github.com/storytold/photocraft/releases/download/v1/../../../attacker/repo/x.dmg",
            "https://github.com/storytold/photocraft/releases/download/./v1/x.dmg",
            "https://github.com/storytold/photocraft/releases/download/v1/sub/x.dmg",
            "https://github.com/storytold/photocraft/releases/download/v1%2f..%2f..%2fx.dmg",
            "https://github.com/storytold/photocraft/releases/download/v1/x%2fy.dmg",
        ] {
            let prefix = download_prefix(REPO);
            assert!(!download_url_under(url, &prefix), "{url}");
            let r = parse_github_release(&api_json(url), REPO).unwrap();
            assert!(r.assets.is_empty(), "{url}");
        }
        // A plain, confined download still passes.
        let prefix = download_prefix(REPO);
        assert!(download_url_under("https://github.com/storytold/photocraft/releases/download/v0.5.0/photocraft-0.5.0-macos-universal.dmg", &prefix));
    }

    #[test]
    fn list_picks_the_newest_stable_release() {
        let json = r#"[
            {"tag_name":"v0.6.0-rc.1","prerelease":false,"draft":false,"assets":[]},
            {"tag_name":"v0.5.1","prerelease":true,"draft":false,"assets":[]},
            {"tag_name":"v0.7.0","draft":true,"assets":[]},
            {"tag_name":"v0.5.0","prerelease":false,"draft":false,"assets":[]},
            {"tag_name":"v0.4.0","prerelease":false,"draft":false,"assets":[]}]"#;
        assert_eq!(parse_github_release_list(json, REPO, false).unwrap().unwrap().tag, "v0.5.0");
        assert_eq!(parse_github_release_list(json, REPO, true).unwrap().unwrap().tag, "v0.6.0-rc.1");
        assert_eq!(parse_github_release_list("[]", REPO, false).unwrap(), None);
    }

    #[test]
    fn reads_checksums_and_redirects() {
        let sums = parse_sha256sums(&format!("{HASH}  photocraft-0.5.0-macos-universal.dmg\n{HASH} *b.zip\nnot a line\n{HASH}  ../escape\n"));
        assert_eq!(sums, [(HASH.to_string(), "photocraft-0.5.0-macos-universal.dmg".to_string()), (HASH.to_string(), "b.zip".to_string())]);
        assert_eq!(tag_from_redirect("https://github.com/storytold/photocraft/releases/tag/v0.5.0", REPO).as_deref(), Some("v0.5.0"));
        assert_eq!(tag_from_redirect("https://github.com/storytold/photocraft/releases", REPO), None);
        assert_eq!(tag_from_redirect("https://evil/storytold/photocraft/releases/tag/v1", REPO), None);
        let r = release_from_sums(REPO, "v0.5.0", &sums);
        assert_eq!(r.assets[0].url, "https://github.com/storytold/photocraft/releases/download/v0.5.0/photocraft-0.5.0-macos-universal.dmg");
        assert_eq!(r.version, Some(Version::new(0, 5, 0)));
    }

    #[test]
    fn file_names_cannot_escape() {
        for bad in ["", "..", "a/b", "a\\b", ".hidden", "c:x", "x\u{0}"] {
            assert!(!valid_file_name(bad), "{bad:?}");
        }
        assert!(valid_file_name("photocraft-0.5.0-linux-x86_64.AppImage"));
    }

    #[test]
    fn labels_sums_and_the_sums_asset() {
        let mut r = Release { tag: "nightly".into(), ..Default::default() };
        assert_eq!(r.version_label(), "nightly");
        r.version = Some(Version::new(1, 2, 3));
        assert_eq!(r.version_label(), "1.2.3");
        assert!(r.sums_asset().is_none());
        r.assets = vec![
            Asset { name: "a.zip".into(), sha256: Some("kept".into()), ..Default::default() },
            Asset { name: "b.zip".into(), ..Default::default() },
            Asset { name: "SHA256SUMS.txt".into(), ..Default::default() },
            Asset { name: "sha256sums.txt".into(), ..Default::default() },
        ];
        let sums = vec![
            ("first".to_string(), "b.zip".to_string()),
            ("second".to_string(), "b.zip".to_string()),
            ("other".to_string(), "a.zip".to_string()),
            ("case".to_string(), "B.ZIP".to_string()),
        ];
        r.apply_sums(&sums);
        assert_eq!(r.assets[0].sha256.as_deref(), Some("kept"));
        assert_eq!(r.assets[1].sha256.as_deref(), Some("first"));
        assert_eq!(r.sums_asset().unwrap().name, "SHA256SUMS.txt");
        r.apply_sums(&[("late".to_string(), "b.zip".to_string())]);
        assert_eq!(r.assets[1].sha256.as_deref(), Some("first"));
    }

    #[test]
    fn safe_web_link_limits_and_metacharacters() {
        let base = "https://example.com/";
        let exact = format!("{base}{}", "a".repeat(2000 - base.len()));
        assert_eq!(exact.len(), 2000);
        assert!(safe_web_link(&exact));
        assert!(!safe_web_link(&format!("{exact}a")));
        assert!(safe_web_link("https://example.com/a-b_c.d~e,f:g@h=i+j"));
        for bad in ["HTTPS://example.com/", "https://example.com\\@evil.example/", "https://exa mple.com/", "https://example.com/\u{7f}"] {
            assert!(!safe_web_link(bad), "{bad:?}");
        }
        for c in ['|', '&', ';', '<', '>', '(', ')', '$', '`', '"', '\'', '^', '!', '*', '%', '{', '}', '[', ']'] {
            assert!(is_shell_meta(c), "{c:?}");
            assert!(!safe_web_link(&format!("https://example.com/a{c}b")), "{c:?}");
        }
        for c in ['-', '_', '.', '~', ',', ':', '@', '=', '+', '/', '?', '#'] {
            assert!(!is_shell_meta(c), "{c:?}");
        }
    }

    #[test]
    fn mirror_and_encoded_traversal_stay_confined() {
        let base = "https://mirror.example/releases/";
        for ok in ["v1/x.zip", "v1/sub/x.zip", "v1/..hidden", "v1/a..b", "v1/.hidden/x.zip"] {
            assert!(download_url_under_mirror(&format!("{base}{ok}"), base), "{ok}");
        }
        for bad in [
            "",
            "../x.zip",
            "v1/../x.zip",
            "v1/./x.zip",
            "%2e%2e/x.zip",
            "v1/%2E%2E/x.zip",
            "v1/.%2e/x.zip",
            "v1/%2e./x.zip",
            "v1/x.zip?y=1",
            "v1/x.zip#y",
            "v1\\x.zip",
            "v1%2fx.zip",
            "v1%5cx.zip",
        ] {
            assert!(!download_url_under_mirror(&format!("{base}{bad}"), base), "{bad:?}");
        }
        assert!(!download_url_under_mirror("https://other.example/releases/v1/x.zip", base));
        let prefix = download_prefix(REPO);
        for bad in ["%2e%2e/x.zip", "v1/%2e%2e", ".%2e/x.zip", "v1/.%2e", "%2e/x.zip"] {
            assert!(!download_url_under(&format!("{prefix}{bad}"), &prefix), "{bad:?}");
        }
        assert!(download_url_under(&format!("{prefix}v1/a..b.zip"), &prefix));
    }

    #[test]
    fn parse_fallbacks_truncation_and_html_url_confinement() {
        assert_eq!(parse_github_release(r#"{"message":"API rate limit exceeded"}"#, REPO).unwrap_err(), "GitHub says: API rate limit exceeded");
        for json in [r#"{}"#, r#"{"tag_name":""}"#, &format!(r#"{{"tag_name":"{}"}}"#, "v".repeat(65))] {
            assert_eq!(parse_github_release(json, REPO).unwrap_err(), "no release found", "{json}");
        }
        let r = parse_github_release(r#"{"tag_name":"v1.0.0","name":"","published_at":"not-a-date"}"#, REPO).unwrap();
        assert_eq!(r.name, "v1.0.0");
        assert_eq!(r.published_at, None);
        assert!(!r.prerelease && r.assets.is_empty() && r.notes.is_empty());
        assert_eq!(r.html_url, "https://github.com/storytold/photocraft/releases");
        // A name cut inside a multi-byte character backs up to the boundary.
        let name = format!("{}é", "a".repeat(119));
        let r = parse_github_release(&format!(r#"{{"tag_name":"v1","name":"{name}"}}"#), REPO).unwrap();
        assert_eq!(r.name, format!("{}…", "a".repeat(119)));
        let body = "b".repeat(70_000);
        let r = parse_github_release(&format!(r#"{{"tag_name":"v1","body":"{body}"}}"#), REPO).unwrap();
        assert_eq!(r.notes.chars().count(), MAX_NOTES + 1);
        assert!(r.notes.ends_with('…'));
        for html in [
            "https://evil.example/storytold/photocraft/releases/tag/v1",
            "https://github.com/storytold/photocraft/releases/tag/v1?x=1",
            "https://github.com/storytold/photocraft/releases/../../evil",
            "https://github.com/storytold/photocraft/releases/%2e%2e/%2e%2e/evil",
            "https://github.com/storytold/photocraft/releases/tag%2fv1",
            "https://github.com/storytold/photocraft/releases",
        ] {
            let json = format!(r#"{{"tag_name":"v1","html_url":"{html}"}}"#);
            assert_eq!(parse_github_release(&json, REPO).unwrap().html_url, "https://github.com/storytold/photocraft/releases", "{html}");
        }
        let json = r#"{"tag_name":"v1","html_url":"https://github.com/storytold/photocraft/releases/tag/v1"}"#;
        assert_eq!(parse_github_release(json, REPO).unwrap().html_url, "https://github.com/storytold/photocraft/releases/tag/v1");
    }

    #[test]
    fn asset_fields_are_filtered_one_by_one() {
        let url = "https://github.com/storytold/photocraft/releases/download/v1/a.zip";
        let upper = HASH.to_ascii_uppercase();
        let json = format!(
            r#"{{"tag_name":"v1","assets":[
                {{"name":"a.zip","browser_download_url":"{url}","digest":"sha256:{upper}"}},
                {{"name":"b.zip","size":-1,"browser_download_url":"https://github.com/storytold/photocraft/releases/download/v1/b.zip","digest":"md5:{HASH}"}},
                {{"name":"../c.zip","browser_download_url":"https://github.com/storytold/photocraft/releases/download/v1/c.zip"}},
                {{"name":"d.zip","browser_download_url":"https://github.com/storytold/photocraft/releases/download/v1/d.zip","digest":"sha256:short"}}]}}"#
        );
        let r = parse_github_release(&json, REPO).unwrap();
        assert_eq!(r.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["a.zip", "b.zip", "d.zip"]);
        assert_eq!(r.assets[0].sha256.as_deref(), Some(HASH));
        assert_eq!(r.assets[0].size, 0);
        assert_eq!(r.assets[1].size, 0);
        assert_eq!(r.assets[1].sha256, None);
        assert_eq!(r.assets[2].sha256, None);
    }

    #[test]
    fn sums_names_and_redirect_edges() {
        let upper = HASH.to_ascii_uppercase();
        let text = format!("  {upper}\tspaced name.zip\r\n{HASH}  .hidden\n{}  short.zip\n{}  nonhex.zip\n\n", &HASH[..63], "g".repeat(64));
        assert_eq!(parse_sha256sums(&text), [(HASH.to_string(), "spaced name.zip".to_string())]);
        assert_eq!(tag_from_redirect("https://github.com/storytold/photocraft/releases/tag/v1.0+build-2", REPO).as_deref(), Some("v1.0+build-2"));
        let tag64 = "v".repeat(64);
        let url64 = format!("https://github.com/storytold/photocraft/releases/tag/{tag64}");
        assert_eq!(tag_from_redirect(&url64, REPO).as_deref(), Some(tag64.as_str()));
        for bad in ["", "v1/extra", "v1?x=1", "v1%2fextra", "vé", &"v".repeat(65)] {
            assert_eq!(tag_from_redirect(&format!("https://github.com/storytold/photocraft/releases/tag/{bad}"), REPO), None, "{bad:?}");
        }
        assert!(valid_file_name(&"a".repeat(200)));
        assert!(!valid_file_name(&"a".repeat(201)));
        assert!(valid_file_name("a."));
        assert!(valid_file_name("a b.zip"));
        for c in ['/', '\\', ':', '<', '>', '"', '|', '?', '*', '\u{1f}'] {
            assert!(!valid_file_name(&format!("a{c}b")), "{c:?}");
        }
        let r = release_from_sums(REPO, "v2.0.0-rc.1", &[]);
        assert_eq!(r.assets.len(), 1);
        assert_eq!(r.assets[0].name, "SHA256SUMS.txt");
        assert_eq!(r.name, "v2.0.0-rc.1");
        assert_eq!(r.published_at, None);
        assert!(!r.prerelease);
        assert_eq!(r.html_url, "https://github.com/storytold/photocraft/releases/tag/v2.0.0-rc.1");
    }

    #[test]
    fn list_edges_drafts_ties_and_unversioned() {
        assert_eq!(parse_github_release_list("{}", REPO, false).unwrap_err(), "unexpected answer from GitHub");
        assert!(parse_github_release_list("<html>", REPO, false).is_err());
        let json = r#"[
            {"tag_name":"nightly","prerelease":false,"draft":false,"assets":[]},
            {"tag_name":"v1.0.0","name":"first","prerelease":false,"draft":false,"assets":[]},
            {"tag_name":"v1.0.0","name":"second","prerelease":false,"draft":false,"assets":[]},
            {"tag_name":"v0.9.0","prerelease":false,"draft":false,"assets":[]}]"#;
        assert_eq!(parse_github_release_list(json, REPO, false).unwrap().unwrap().name, "first");
        let json = r#"[
            {"tag_name":"v0.9.0","prerelease":false,"draft":false,"assets":[]},
            {"tag_name":"v2.0.0","prerelease":true,"draft":true,"assets":[]},
            {"tag_name":"v1.5.0","prerelease":true,"draft":false,"assets":[]}]"#;
        assert_eq!(parse_github_release_list(json, REPO, false).unwrap().unwrap().tag, "v0.9.0");
        assert_eq!(parse_github_release_list(json, REPO, true).unwrap().unwrap().tag, "v1.5.0");
    }
}

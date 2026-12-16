//! The release feed from storyteller-web: `GET https://api.storyteller.ai/v1/craft_apps/release_info`.
//!
//! storyteller-web polls GitHub for every Craft App on a schedule and serves the result, so the
//! launcher doesn't have to (GitHub allows 60 unauthenticated requests an hour). GitHub stays the
//! fallback: for apps the feed doesn't list, apps it hasn't fetched within [`MAX_AGE`], or when
//! the feed doesn't answer.
//!
//! The feed is input like any other: every field is optional, unknown fields are ignored, a field
//! of the wrong type reads as missing, one bad entry never spoils the others, and download links
//! must still point at the app's own GitHub releases.
//!
//! A developer can serve the feed and the builds from their own machine instead (see
//! [`Feed::with_mirror`]): then links under the mirror are accepted too, and entries never go stale.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer};

use crate::catalog::{CraftApp, GITHUB_OWNER};
use crate::release::{self, Asset, Release};
use crate::time::parse_rfc3339;
use crate::version;

/// Where the feed lives.
pub const FEED_URL: &str = "https://api.storyteller.ai/v1/craft_apps/release_info";

/// An app's entry is trusted for this long after storyteller-web fetched it.
pub const MAX_AGE: i64 = 24 * 3600;

/// The feed, read leniently.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    /// By lowercase app name.
    pub apps: BTreeMap<String, FeedApp>,
    /// When the least recently fetched app was fetched (Unix seconds).
    pub last_fetched: Option<i64>,
    pub app_renames: Vec<AppRename>,
    /// Repositories that moved, both under [`GITHUB_OWNER`]: a rename anywhere else is dropped.
    pub repo_renames: Vec<RepoRename>,
    pub announcements: Vec<Notice>,
    pub alerts: Vec<Notice>,
    /// A local mirror's address (ending in `/`): downloads under it are accepted alongside GitHub's.
    /// Never read from the feed itself; the caller sets it with [`Feed::with_mirror`].
    pub mirror: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedApp {
    pub repo: Option<String>,
    /// Present when the repo has a published release. Meaningless unless `fetched_at` is set.
    pub release: Option<FeedRelease>,
    /// When storyteller-web last fetched this app (Unix seconds).
    pub fetched_at: Option<i64>,
}

/// A release as the feed describes it, before it's checked against the app's repo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedRelease {
    pub tag: String,
    pub name: String,
    pub published_at: Option<i64>,
    pub html_url: String,
    pub prerelease: bool,
    pub notes: String,
    pub assets: Vec<(String, u64, String, Option<String>)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppRename {
    pub old_name: String,
    pub old_name_lower: String,
    pub new_name: String,
    pub new_name_lower: String,
    pub description: String,
    pub renamed_at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoRename {
    pub old_repo: String,
    pub new_repo: String,
    pub renamed_at: Option<i64>,
}

/// An announcement (shown inline, dismissible) or an alert (a popup the user acknowledges).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    /// Stable, so a dismissal sticks across launches and refreshes.
    pub id: String,
    pub title: String,
    pub body: String,
    /// Only `https://` / `http://` links survive parsing.
    pub link: Option<String>,
    pub created_at: Option<i64>,
}

/// What the feed says about one app, once checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedAnswer {
    /// Fresh: the app's latest release, or `None` when it has none.
    Fresh(Option<Release>),
    /// Not listed, never fetched, or older than [`MAX_AGE`]: ask GitHub.
    AskGitHub,
}

const MAX_NOTICES: usize = 20;
const MAX_TEXT: usize = 4000;

impl Feed {
    /// Reads the feed. `None` only when the answer isn't JSON (or isn't an object) at all.
    pub fn parse(json: &str) -> Option<Self> {
        let raw: RawResponse = serde_json::from_str(json).ok()?;
        let mut feed = Feed {
            apps: raw.release_info.apps.into_iter().map(|(k, v)| (k.to_lowercase(), v.into_app())).collect(),
            last_fetched: raw.release_info.last_fetched.as_deref().and_then(parse_rfc3339),
            app_renames: raw.app_renames.into_iter().filter_map(RawAppRename::into_rename).take(MAX_NOTICES).collect(),
            repo_renames: raw.repo_renames.into_iter().filter_map(RawRepoRename::into_rename).take(MAX_NOTICES).collect(),
            announcements: raw.important_notices.announcements.into_iter().filter_map(|n| n.into_notice("announcement")).take(MAX_NOTICES).collect(),
            alerts: raw.important_notices.alerts.into_iter().filter_map(|n| n.into_notice("alert")).take(MAX_NOTICES).collect(),
            mirror: None,
        };
        // App renames are news too: show them with the announcements.
        for r in &feed.app_renames {
            feed.announcements.push(Notice {
                id: format!("rename:{}:{}", r.old_name_lower, r.new_name_lower),
                title: format!("{} is now {}", r.old_name, r.new_name),
                body: r.description.clone(),
                link: None,
                created_at: r.renamed_at,
            });
        }
        Some(feed)
    }

    /// Trusts downloads under `base` (which must end in `/`) and keeps every entry fresh: a feed
    /// served by `cargo xtask local serve` on the developer's own machine.
    #[must_use]
    pub fn with_mirror(mut self, base: &str) -> Self {
        self.mirror = base.ends_with('/').then(|| base.to_string());
        self
    }

    /// The repo to ask GitHub about for `app`, following the feed's repo renames. Always under
    /// [`GITHUB_OWNER`]: the feed can move an app within ArtCraft's account, never out of it.
    pub fn repo_for(&self, app: &CraftApp) -> String {
        let mut repo = app.repo.to_string();
        // Follow a chain of moves (a → b → c), without looping forever.
        for _ in 0..8 {
            match self.repo_renames.iter().find(|r| r.old_repo.eq_ignore_ascii_case(&repo)) {
                Some(r) if !r.new_repo.eq_ignore_ascii_case(&repo) => repo = r.new_repo.clone(),
                _ => break,
            }
        }
        repo
    }

    /// What the feed says about `app` at `now`.
    pub fn answer(&self, app: &CraftApp, now: i64) -> FeedAnswer {
        let Some(entry) = self.apps.get(app.id) else { return FeedAnswer::AskGitHub };
        let Some(fetched_at) = entry.fetched_at else { return FeedAnswer::AskGitHub };
        // A timestamp from the future (clock skew) counts as just now; one too old doesn't count.
        // A local mirror is as fresh as its last sync.
        if self.mirror.is_none() && now.saturating_sub(fetched_at) > MAX_AGE {
            return FeedAnswer::AskGitHub;
        }
        // The feed's repo must be the app's, or one the feed says it moved to.
        let repo = self.repo_for(app);
        if let Some(feed_repo) = &entry.repo
            && !feed_repo.eq_ignore_ascii_case(&repo)
        {
            return FeedAnswer::AskGitHub;
        }
        match &entry.release {
            None => FeedAnswer::Fresh(None),
            Some(r) => match r.to_release(&repo, self.mirror.as_deref()) {
                Some(release) => FeedAnswer::Fresh(Some(release)),
                None => FeedAnswer::AskGitHub,
            },
        }
    }
}

impl FeedRelease {
    /// The release with only the downloads that belong to `repo` (or sit under `mirror`). `None`
    /// when it doesn't hold up (no tag, or not a version).
    fn to_release(&self, repo: &str, mirror: Option<&str>) -> Option<Release> {
        let version = version::parse(&self.tag)?;
        let allowed = |url: &str| {
            release::download_url_under(url, &release::download_prefix(repo)) || mirror.is_some_and(|m| release::download_url_under_mirror(url, m))
        };
        let releases_page = format!("https://github.com/{repo}/releases/");
        let assets = self
            .assets
            .iter()
            .filter(|(name, _, url, _)| release::valid_file_name(name) && allowed(url))
            .map(|(name, size, url, sha)| Asset {
                name: name.clone(),
                size: *size,
                url: url.clone(),
                sha256: sha.clone().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).map(|h| h.to_ascii_lowercase()),
            })
            .collect();
        // The page link must stay under this repo's releases: a raw prefix check lets
        // `…/releases/../../../../attacker/repo/…` (or the backslash spelling browsers
        // normalise the same way) climb out, and shell metacharacters must not reach
        // the system opener. Anything doubtful falls back to the tag page.
        let page_ok = self.html_url.strip_prefix(&releases_page).is_some_and(|rest| {
            !rest.contains(['?', '#', '\\']) && !rest.split('/').any(|seg| seg == "." || seg == "..") && release::safe_web_link(&self.html_url)
        });
        Some(Release {
            version: Some(version),
            name: if self.name.is_empty() { self.tag.clone() } else { truncate(&self.name, 120) },
            tag: self.tag.clone(),
            published_at: self.published_at,
            html_url: if page_ok { self.html_url.clone() } else { format!("{releases_page}tag/{}", self.tag.trim()) },
            notes: truncate(&self.notes, 64 * 1024),
            prerelease: self.prerelease,
            assets,
        })
    }
}

// ---- lenient wire format ----------------------------------------------------------------------

/// Reads `T`, or its default when the value is missing, `null` or the wrong shape.
fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// A list where entries of the wrong shape are dropped rather than spoiling the rest.
fn lenient_vec<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    let items = match value {
        serde_json::Value::Array(items) => items,
        _ => return Ok(Vec::new()),
    };
    Ok(items.into_iter().filter_map(|v| T::deserialize(v).ok()).collect())
}

/// A map where entries of the wrong shape are dropped.
fn lenient_map<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<BTreeMap<String, T>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    let entries = match value {
        serde_json::Value::Object(entries) => entries,
        _ => return Ok(BTreeMap::new()),
    };
    Ok(entries.into_iter().filter_map(|(k, v)| T::deserialize(v).ok().map(|t| (k, t))).collect())
}

#[derive(Deserialize, Default)]
struct RawResponse {
    #[serde(default, deserialize_with = "lenient")]
    release_info: RawReleaseInfo,
    #[serde(default, deserialize_with = "lenient_vec")]
    app_renames: Vec<RawAppRename>,
    #[serde(default, deserialize_with = "lenient_vec")]
    repo_renames: Vec<RawRepoRename>,
    #[serde(default, deserialize_with = "lenient")]
    important_notices: RawNotices,
}

#[derive(Deserialize, Default)]
struct RawReleaseInfo {
    #[serde(default, deserialize_with = "lenient_map")]
    apps: BTreeMap<String, RawApp>,
    #[serde(default, deserialize_with = "lenient")]
    last_fetched: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawApp {
    #[serde(default, deserialize_with = "lenient")]
    repo: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    latest_release: Option<RawRelease>,
    #[serde(default, deserialize_with = "lenient")]
    app_last_fetched: Option<String>,
}

impl RawApp {
    fn into_app(self) -> FeedApp {
        let had_release = self.latest_release.is_some();
        let release = self.latest_release.and_then(RawRelease::into_release);
        FeedApp {
            repo: self.repo.filter(|r| r.split('/').count() == 2),
            // A release that doesn't hold up (missing/empty/overlong tag) is not
            // "no release": dropping `fetched_at` makes the answer AskGitHub
            // instead of Fresh(None) suppressing the fallback for a day.
            fetched_at: if had_release && release.is_none() { None } else { self.app_last_fetched.as_deref().and_then(parse_rfc3339) },
            release,
        }
    }
}

#[derive(Deserialize, Default)]
struct RawRelease {
    #[serde(default, deserialize_with = "lenient")]
    tag: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    published_at: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    html_url: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    prerelease: bool,
    #[serde(default, deserialize_with = "lenient")]
    notes_markdown: Option<String>,
    #[serde(default, deserialize_with = "lenient_vec")]
    assets: Vec<RawAsset>,
}

impl RawRelease {
    fn into_release(self) -> Option<FeedRelease> {
        let tag = self.tag.filter(|t| !t.is_empty() && t.len() <= 64)?;
        Some(FeedRelease {
            tag,
            name: truncate(&self.name.unwrap_or_default(), 120),
            published_at: self.published_at.as_deref().and_then(parse_rfc3339),
            html_url: self.html_url.filter(|u| u.len() <= 2000).unwrap_or_default(),
            prerelease: self.prerelease,
            notes: truncate(&self.notes_markdown.unwrap_or_default(), 64 * 1024),
            assets: self.assets.into_iter().filter_map(|a| Some((a.name?, a.size_bytes, a.download_url?, a.sha256))).take(300).collect(),
        })
    }
}

#[derive(Deserialize, Default)]
struct RawAsset {
    #[serde(default, deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    size_bytes: u64,
    #[serde(default, deserialize_with = "lenient")]
    download_url: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    sha256: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawAppRename {
    #[serde(default, deserialize_with = "lenient")]
    old_name: String,
    #[serde(default, deserialize_with = "lenient")]
    old_name_lower: String,
    #[serde(default, deserialize_with = "lenient")]
    new_name: String,
    #[serde(default, deserialize_with = "lenient")]
    new_name_lower: String,
    #[serde(default, deserialize_with = "lenient")]
    description: String,
    #[serde(default, deserialize_with = "lenient")]
    renamed_at: Option<String>,
}

impl RawAppRename {
    fn into_rename(self) -> Option<AppRename> {
        // The lowercase names become map keys and notice ids, so they are bounded too,
        // not just the display names.
        let bounded = |s: &str| !s.is_empty() && s.len() <= 80;
        (bounded(&self.old_name_lower) && bounded(&self.new_name_lower)).then(|| AppRename {
            old_name: if self.old_name.is_empty() { self.old_name_lower.clone() } else { truncate(&self.old_name, 80) },
            new_name: if self.new_name.is_empty() { self.new_name_lower.clone() } else { truncate(&self.new_name, 80) },
            old_name_lower: self.old_name_lower.to_lowercase(),
            new_name_lower: self.new_name_lower.to_lowercase(),
            description: truncate(&self.description, MAX_TEXT),
            renamed_at: self.renamed_at.as_deref().and_then(parse_rfc3339),
        })
    }
}

#[derive(Deserialize, Default)]
struct RawRepoRename {
    #[serde(default, deserialize_with = "lenient")]
    old_name: String,
    #[serde(default, deserialize_with = "lenient")]
    new_name: String,
    #[serde(default, deserialize_with = "lenient")]
    renamed_at: Option<String>,
}

impl RawRepoRename {
    /// `None` unless both names are `owner/name` under [`GITHUB_OWNER`]. A feed that could send
    /// an app's downloads to someone else's repository would make its checksums worthless (#90).
    fn into_rename(self) -> Option<RepoRename> {
        let ok = |r: &str| {
            let mut parts = r.split('/');
            r.len() <= 140
                && matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if a.eq_ignore_ascii_case(GITHUB_OWNER) && !b.is_empty()
          && r.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_./".contains(&c)))
        };
        (ok(&self.old_name) && ok(&self.new_name)).then(|| RepoRename {
            old_repo: self.old_name,
            new_repo: self.new_name,
            renamed_at: self.renamed_at.as_deref().and_then(parse_rfc3339),
        })
    }
}

#[derive(Deserialize, Default)]
struct RawNotices {
    #[serde(default, deserialize_with = "lenient_vec")]
    announcements: Vec<RawNotice>,
    #[serde(default, deserialize_with = "lenient_vec")]
    alerts: Vec<RawNotice>,
}

#[derive(Deserialize, Default)]
struct RawNotice {
    #[serde(default, deserialize_with = "lenient")]
    title: String,
    #[serde(default, deserialize_with = "lenient")]
    body: String,
    #[serde(default, deserialize_with = "lenient")]
    maybe_web_link: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    created_at: Option<String>,
}

impl RawNotice {
    fn into_notice(self, kind: &str) -> Option<Notice> {
        if self.title.trim().is_empty() && self.body.trim().is_empty() {
            return None;
        }
        // The link may reach the system opener (whose WSL fallback shells out), so refuse any
        // shell/cmd metacharacter or control character in it as well as whitespace (CWE-78).
        let link = self.maybe_web_link.filter(|l| {
            (l.starts_with("https://") || l.starts_with("http://"))
                && l.len() <= 2000
                && !l.chars().any(|c| c.is_whitespace() || c.is_control() || release::is_shell_meta(c))
        });
        // The id is persisted with dismissals: keep it bounded even when the feed
        // sends a huge title or a non-date `created_at`.
        let created = self.created_at.as_deref().filter(|c| c.len() <= 64).unwrap_or("");
        let title = truncate(self.title.trim(), 200);
        Some(Notice {
            id: format!("{kind}:{created}:{title}"),
            title,
            body: truncate(self.body.trim(), MAX_TEXT),
            link,
            created_at: self.created_at.as_deref().and_then(parse_rfc3339),
        })
    }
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
    use crate::catalog::{CraftApp, LAUNCHER};

    const NOW: i64 = 1_791_500_000; // 2026-10-09T…
    const HASH: &str = "8a5edab282632443219e051e4ade2d1d5bbc671c781051bf1437897cbdfea0f1";

    /// What storyteller-web serves (its `GetCraftAppsReleaseInfoResponse`), abridged.
    fn sample() -> String {
        format!(
            r#"{{
        "success": true,
        "release_info": {{
          "apps": {{
            "photocraft": {{
              "name": "PhotoCraft", "repo": "storytold/photocraft",
              "latest_release": {{
                "tag": "v0.6.0", "version": "0.6.0", "name": "PhotoCraft v0.6.0",
                "published_at": "2026-10-09T10:00:00Z",
                "html_url": "https://github.com/storytold/photocraft/releases/tag/v0.6.0",
                "prerelease": false, "notes_markdown": "Notes",
                "assets": [
                  {{ "name": "photocraft-0.6.0-macos-universal.dmg", "size_bytes": 123,
                     "download_url": "https://github.com/storytold/photocraft/releases/download/v0.6.0/photocraft-0.6.0-macos-universal.dmg",
                     "sha256": "{HASH}", "platform": {{ "os": "macos", "arch": "universal", "package_type": "dmg" }} }},
                  {{ "name": "evil.dmg", "size_bytes": 1, "download_url": "https://evil.example/evil.dmg", "sha256": null }}
                ]
              }},
              "app_last_fetched": "2026-10-09T13:00:00Z"
            }},
            "soundcraft": {{ "name": "SoundCraft", "repo": "storytold/soundcraft", "latest_release": null,
                             "app_last_fetched": "2026-10-09T13:00:00Z" }},
            "filmcraft": {{ "name": "FilmCraft", "repo": "storytold/filmcraft", "latest_release": null, "app_last_fetched": null }},
            "vectorcraft": {{ "repo": "storytold/vectorcraft", "app_last_fetched": "2026-10-01T00:00:00Z",
                              "latest_release": {{ "tag": "v0.7.0" }} }},
            "brandnewcraft": {{ "repo": "storytold/brandnewcraft", "app_last_fetched": "2026-10-09T13:00:00Z" }}
          }},
          "last_fetched": "2026-10-09T13:00:00Z",
          "some_future_field": {{ "whatever": [1, 2, 3] }}
        }},
        "app_renames": [],
        "repo_renames": [],
        "important_notices": {{ "announcements": [], "alerts": [] }}
      }}"#
        )
    }

    fn app(id: &str) -> &'static CraftApp {
        CraftApp::by_id(id).unwrap()
    }

    #[test]
    fn uses_fresh_entries_and_falls_back_for_everything_else() {
        let feed = Feed::parse(&sample()).unwrap();
        // Fresh, with a release: only the download that belongs to the repo survives.
        let FeedAnswer::Fresh(Some(r)) = feed.answer(app("photocraft"), NOW) else { panic!() };
        assert_eq!(r.version_label(), "0.6.0");
        assert_eq!(r.assets.len(), 1);
        assert_eq!(r.assets[0].sha256.as_deref(), Some(HASH));
        assert_eq!(r.published_at, parse_rfc3339("2026-10-09T10:00:00Z"));
        // Fresh, and no release yet.
        assert_eq!(feed.answer(app("soundcraft"), NOW), FeedAnswer::Fresh(None));
        // Never fetched, more than a day old, or not listed: ask GitHub.
        assert_eq!(feed.answer(app("filmcraft"), NOW), FeedAnswer::AskGitHub);
        assert_eq!(feed.answer(app("vectorcraft"), NOW), FeedAnswer::AskGitHub);
        assert_eq!(feed.answer(app("wordcraft"), NOW), FeedAnswer::AskGitHub);
        assert_eq!(feed.answer(&LAUNCHER, NOW), FeedAnswer::AskGitHub);
        // An app the launcher doesn't know is simply carried along.
        assert!(feed.apps.contains_key("brandnewcraft"));
    }

    #[test]
    fn survives_anything_the_server_might_send() {
        for junk in ["", "null", "[]", "42", "<html>502 Bad Gateway</html>", "{\"success\":tru"] {
            let feed = Feed::parse(junk);
            if let Some(feed) = feed {
                assert!(feed.apps.is_empty(), "{junk}");
            }
        }
        // Every field the wrong type: nothing panics, nothing is trusted.
        let weird = r#"{"release_info": {"apps": {"photocraft": {"repo": 7, "latest_release": "yes",
        "app_last_fetched": ["no"]}, "pdfcraft": 5}, "last_fetched": {}},
        "app_renames": "none", "repo_renames": [1, {"old_name": "a/b"}],
        "important_notices": {"announcements": [null, {"title": 3}], "alerts": "x"}}"#;
        let feed = Feed::parse(weird).unwrap();
        assert_eq!(feed.answer(app("photocraft"), NOW), FeedAnswer::AskGitHub);
        assert!(feed.repo_renames.is_empty() && feed.announcements.is_empty() && feed.alerts.is_empty());
        // An empty object is a feed that knows nothing.
        assert_eq!(Feed::parse("{}").unwrap(), Feed::default());
    }

    #[test]
    fn follows_repo_renames_but_never_trusts_a_repo_it_was_not_told_about() {
        let moved = sample()
            .replace(
                "\"repo_renames\": []",
                r#""repo_renames": [{"old_name": "Storytold/photocraft", "new_name": "storytold/photocraft-app", "renamed_at": null}]"#,
            )
            .replace(
                "\"name\": \"PhotoCraft\", \"repo\": \"storytold/photocraft\"",
                "\"name\": \"PhotoCraft\", \"repo\": \"storytold/photocraft-app\"",
            )
            .replace("github.com/storytold/photocraft/releases", "github.com/storytold/photocraft-app/releases");
        let feed = Feed::parse(&moved).unwrap();
        assert_eq!(feed.repo_for(app("photocraft")), "storytold/photocraft-app");
        let FeedAnswer::Fresh(Some(r)) = feed.answer(app("photocraft"), NOW) else { panic!() };
        assert!(r.assets[0].url.starts_with("https://github.com/storytold/photocraft-app/releases/download/"));
        // The same entry without the rename: the repo doesn't match, so GitHub decides.
        let unannounced = moved.replace(r#"{"old_name": "Storytold/photocraft", "new_name": "storytold/photocraft-app", "renamed_at": null}"#, "");
        let feed = Feed::parse(&unannounced).unwrap();
        assert_eq!(feed.answer(app("photocraft"), NOW), FeedAnswer::AskGitHub);
    }

    #[test]
    fn a_rename_out_of_storytold_is_dropped() {
        // Even a feed that vouches for the new repository, with matching links and checksums,
        // can't send an app's downloads to another account (#90).
        let moved = sample()
            .replace(
                "\"repo_renames\": []",
                r#""repo_renames": [{"old_name": "storytold/photocraft", "new_name": "art/photocraft", "renamed_at": null},
                                  {"old_name": "art/photocraft", "new_name": "storytold/photocraft", "renamed_at": null},
                                  {"old_name": "storytold/photocraft", "new_name": "storytold.evil.example/photocraft", "renamed_at": null}]"#,
            )
            .replace("\"name\": \"PhotoCraft\", \"repo\": \"storytold/photocraft\"", "\"name\": \"PhotoCraft\", \"repo\": \"art/photocraft\"")
            .replace("github.com/storytold/photocraft/releases", "github.com/art/photocraft/releases");
        let feed = Feed::parse(&moved).unwrap();
        assert!(feed.repo_renames.is_empty(), "{:?}", feed.repo_renames);
        assert_eq!(feed.repo_for(app("photocraft")), "storytold/photocraft");
        assert_eq!(feed.answer(app("photocraft"), NOW), FeedAnswer::AskGitHub);
    }

    #[test]
    fn a_feed_url_cannot_traverse_out_of_the_repository() {
        // The feed advertises a legitimate tag but points the asset at another repository by
        // climbing out with `../` after the approved prefix (CWE-180).
        let escaped = sample().replace(
            "https://github.com/storytold/photocraft/releases/download/v0.6.0/photocraft-0.6.0-macos-universal.dmg",
            "https://github.com/storytold/photocraft/releases/download/../../../../attacker/repo/releases/download/v99/photocraft-0.6.0-macos-universal.dmg",
        );
        let FeedAnswer::Fresh(Some(r)) = Feed::parse(&escaped).unwrap().answer(app("photocraft"), NOW) else { panic!() };
        assert!(r.assets.is_empty(), "the traversing download must be rejected");
    }

    #[test]
    fn a_local_mirror_is_trusted_only_when_asked_for_and_never_goes_stale() {
        const MIRROR: &str = "http://127.0.0.1:8787/";
        let local = sample().replace("https://github.com/storytold/photocraft/releases/download/v0.6.0/", "http://127.0.0.1:8787/photocraft/v0.6.0/");
        // Without the mirror, the local link is dropped like any other stranger's.
        let FeedAnswer::Fresh(Some(r)) = Feed::parse(&local).unwrap().answer(app("photocraft"), NOW) else { panic!() };
        assert!(r.assets.is_empty());
        let feed = Feed::parse(&local).unwrap().with_mirror(MIRROR);
        let FeedAnswer::Fresh(Some(r)) = feed.answer(app("photocraft"), NOW) else { panic!() };
        assert_eq!(r.assets.len(), 1, "the mirror's file is kept, evil.example's still isn't");
        assert_eq!(r.assets[0].url, "http://127.0.0.1:8787/photocraft/v0.6.0/photocraft-0.6.0-macos-universal.dmg");
        // A week-old sync still counts.
        assert!(matches!(feed.answer(app("photocraft"), NOW + 7 * 86_400), FeedAnswer::Fresh(Some(_))));
        // Escaping the mirror's folder isn't allowed, and a base without its trailing slash isn't a mirror.
        let escaping = local.replace("http://127.0.0.1:8787/photocraft/", "http://127.0.0.1:8787/../photocraft/");
        let FeedAnswer::Fresh(Some(r)) = Feed::parse(&escaping).unwrap().with_mirror(MIRROR).answer(app("photocraft"), NOW) else { panic!() };
        assert!(r.assets.is_empty());
        assert_eq!(Feed::default().with_mirror("http://127.0.0.1:8787").mirror, None);
    }

    /// Contract check against what storyteller-web really serves: point `CRAFT_APPS_FEED_SAMPLE`
    /// at a response it produced (its `live_round_fetches_real_releases` test writes one).
    #[test]
    #[ignore = "needs a sample written by storyteller-web"]
    fn reads_what_storyteller_web_serves() {
        let Ok(path) = std::env::var("CRAFT_APPS_FEED_SAMPLE") else { return };
        let json = std::fs::read_to_string(path).unwrap();
        let feed = Feed::parse(&json).unwrap();
        let now = feed.last_fetched.unwrap();
        for app in [app("photocraft"), &LAUNCHER] {
            let FeedAnswer::Fresh(Some(r)) = feed.answer(app, now) else { panic!("{} wasn't fresh", app.id) };
            assert!(r.version.is_some(), "{}", app.id);
            assert!(!r.assets.is_empty() && r.assets.iter().all(|a| a.sha256.is_some()), "{}", app.id);
            assert!(r.assets.iter().all(|a| a.url.starts_with(&format!("https://github.com/{}/releases/download/", app.repo))));
        }
    }

    #[test]
    fn reads_notices_and_renames() {
        let with_notices = sample()
            .replace(
                "\"announcements\": []",
                r#""announcements": [{"title": "New: CADCraft 1.0", "body": "It's here.", "created_at": "2026-10-09T09:00:00Z"}]"#,
            )
            .replace(
                "\"alerts\": []",
                r#""alerts": [
            {"title": "Security update", "body": "Update PdfCraft now.", "maybe_web_link": "https://getartcraft.com/security", "created_at": null},
            {"title": "Bad link", "body": "x", "maybe_web_link": "javascript:alert(1)"},
            {"title": "Shell link", "body": "x", "maybe_web_link": "https://getartcraft.com/a|calc.exe"}]"#,
            )
            .replace(
                "\"app_renames\": []",
                r#""app_renames": [{"old_name": "PdfCraft", "old_name_lower": "pdfcraft", "new_name": "DocuCraft",
            "new_name_lower": "docucraft", "description": "Same app, new name.", "renamed_at": "2026-10-09T08:00:00Z"}]"#,
            );
        let feed = Feed::parse(&with_notices).unwrap();
        assert_eq!(feed.alerts.len(), 3);
        assert_eq!(feed.alerts[0].link.as_deref(), Some("https://getartcraft.com/security"));
        assert_eq!(feed.alerts[1].link, None, "only web links are kept");
        assert_eq!(feed.alerts[2].link, None, "a link with shell metacharacters is dropped");
        let titles: Vec<&str> = feed.announcements.iter().map(|n| n.title.as_str()).collect();
        assert_eq!(titles, ["New: CADCraft 1.0", "PdfCraft is now DocuCraft"]);
        // Ids are stable across parses, so dismissals stick.
        assert_eq!(Feed::parse(&with_notices).unwrap().alerts[0].id, feed.alerts[0].id);
    }

    #[test]
    fn freshness_boundary_future_and_mirror_spelling() {
        // fetched 2026-10-09T13:00:00Z; exactly MAX_AGE later is still fresh.
        let fetched = parse_rfc3339("2026-10-09T13:00:00Z").unwrap();
        let feed = Feed::parse(&sample()).unwrap();
        assert!(matches!(feed.answer(app("photocraft"), fetched + MAX_AGE), FeedAnswer::Fresh(Some(_))));
        assert_eq!(feed.answer(app("photocraft"), fetched + MAX_AGE + 1), FeedAnswer::AskGitHub);
        // Clock skew: a future fetch time counts as just now, however far ahead.
        assert!(matches!(feed.answer(app("photocraft"), fetched - 10 * MAX_AGE), FeedAnswer::Fresh(Some(_))));
        // A mirror base without the trailing slash is not a mirror, so staleness applies.
        let no_slash = Feed::parse(&sample()).unwrap().with_mirror("http://127.0.0.1:8787");
        assert_eq!(no_slash.mirror, None);
        assert_eq!(no_slash.answer(app("photocraft"), fetched + MAX_AGE + 1), FeedAnswer::AskGitHub);
        // An empty mirror base is not one either.
        assert_eq!(Feed::default().with_mirror("").mirror, None);
    }

    #[test]
    fn repo_rename_chains_cycles_and_hop_limit() {
        let mut feed = Feed::default();
        let rename = |old: &str, new: &str| RepoRename { old_repo: old.into(), new_repo: new.into(), renamed_at: None };
        feed.repo_renames = vec![rename("storytold/photocraft", "storytold/photo2"), rename("STORYTOLD/PHOTO2", "storytold/photo3")];
        assert_eq!(feed.repo_for(app("photocraft")), "storytold/photo3", "chains are followed case-insensitively");
        // A cycle stops instead of looping; a self-rename is a no-op.
        feed.repo_renames = vec![rename("storytold/photocraft", "storytold/photo2"), rename("storytold/photo2", "storytold/photocraft")];
        assert!(["storytold/photocraft", "storytold/photo2"].contains(&feed.repo_for(app("photocraft")).as_str()));
        feed.repo_renames = vec![rename("storytold/photocraft", "Storytold/PhotoCraft")];
        assert_eq!(feed.repo_for(app("photocraft")), "storytold/photocraft");
        // More hops than the limit: it stops part-way rather than following forever.
        feed.repo_renames = (0..12).map(|i| rename(&format!("storytold/r{i}"), &format!("storytold/r{}", i + 1))).collect();
        feed.repo_renames.insert(0, rename("storytold/photocraft", "storytold/r0"));
        assert_eq!(feed.repo_for(app("photocraft")), "storytold/r7");
    }

    #[test]
    fn page_link_cannot_traverse_or_carry_shell_metacharacters() {
        let page = "https://github.com/storytold/photocraft/releases/tag/v0.6.0";
        for bad in [
            "https://github.com/storytold/photocraft/releases/../../../../attacker/repo/releases/tag/v9",
            "https://github.com/storytold/photocraft/releases/%2e%2e/%2e%2e/attacker/repo",
            "https://github.com/storytold/photocraft/releases\\\\..\\\\..\\\\attacker\\\\repo",
            "https://github.com/storytold/photocraft/releases/tag/v0.6.0|calc.exe",
            "https://github.com/storytold/photocraft/releases/tag/v0.6.0?x=1",
            "https://github.com/storytold/photocraft/releases/tag/v0.6.0#frag",
            "https://github.com/storytold/photocraft/releases",
            "https://github.com/storytold/other/releases/tag/v0.6.0",
        ] {
            let json = sample().replace(page, bad);
            let FeedAnswer::Fresh(Some(r)) = Feed::parse(&json).unwrap().answer(app("photocraft"), NOW) else { panic!("{bad}") };
            assert_eq!(r.html_url, page, "{bad} must fall back to the tag page");
        }
        // The genuine page link is kept as sent.
        let FeedAnswer::Fresh(Some(r)) = Feed::parse(&sample()).unwrap().answer(app("photocraft"), NOW) else { panic!() };
        assert_eq!(r.html_url, page);
    }

    #[test]
    fn renames_and_notices_are_capped_and_bounded() {
        let app_renames: Vec<String> = (0..30).map(|i| format!(r#"{{"old_name_lower":"old{i}","new_name_lower":"new{i}"}}"#)).collect();
        let repo_renames: Vec<String> = (0..30).map(|i| format!(r#"{{"old_name":"storytold/r{i}","new_name":"storytold/s{i}"}}"#)).collect();
        let notices: Vec<String> = (0..30).map(|i| format!(r#"{{"title":"n{i}"}}"#)).collect();
        let json = format!(
            r#"{{"app_renames":[{}],"repo_renames":[{}],"important_notices":{{"announcements":[{}],"alerts":[{}]}}}}"#,
            app_renames.join(","),
            repo_renames.join(","),
            notices.join(","),
            notices.join(",")
        );
        let feed = Feed::parse(&json).unwrap();
        assert_eq!(feed.app_renames.len(), MAX_NOTICES);
        assert_eq!(feed.repo_renames.len(), MAX_NOTICES);
        assert_eq!(feed.alerts.len(), MAX_NOTICES);
        // Announcements are the capped list plus at most one notice per capped rename.
        assert_eq!(feed.announcements.len(), 2 * MAX_NOTICES);
        // Oversized rename names are dropped, not stored.
        let long = "x".repeat(81);
        let json = format!(
            r#"{{"app_renames":[{{"old_name_lower":"{long}","new_name_lower":"new"}}],
            "repo_renames":[{{"old_name":"storytold/{long}{long}","new_name":"storytold/new"}}]}}"#
        );
        let feed = Feed::parse(&json).unwrap();
        assert!(feed.app_renames.is_empty() && feed.repo_renames.is_empty());
        // A huge title / bogus created_at cannot bloat the persisted notice id.
        let json = format!(r#"{{"important_notices":{{"alerts":[{{"title":"{}","created_at":"{}"}}]}}}}"#, "t".repeat(5000), "c".repeat(5000));
        let feed = Feed::parse(&json).unwrap();
        assert!(feed.alerts[0].id.len() <= 220, "{}", feed.alerts[0].id.len());
        assert!(feed.alerts[0].title.len() <= 203);
    }

    #[test]
    fn release_fields_are_bounded_and_hashes_normalised() {
        let json = sample()
            .replace(HASH, &HASH.to_uppercase())
            .replace("\"notes_markdown\": \"Notes\"", &format!("\"notes_markdown\": \"{}\"", "n".repeat(200_000)));
        let feed = Feed::parse(&json).unwrap();
        let entry = &feed.apps["photocraft"];
        assert!(entry.release.as_ref().unwrap().notes.len() <= 64 * 1024 + 3);
        let FeedAnswer::Fresh(Some(r)) = feed.answer(app("photocraft"), NOW) else { panic!() };
        assert_eq!(r.assets[0].sha256.as_deref(), Some(HASH), "uppercase hash is normalised");
        assert!(r.notes.len() <= 64 * 1024 + 3);
        // A malformed hash drops only the hash, not the asset; a wrong-typed size reads as 0.
        let json = sample().replace(HASH, "not-a-hash").replace("\"size_bytes\": 123", "\"size_bytes\": \"big\"");
        let FeedAnswer::Fresh(Some(r)) = Feed::parse(&json).unwrap().answer(app("photocraft"), NOW) else { panic!() };
        assert_eq!(r.assets.len(), 1);
        assert_eq!(r.assets[0].sha256, None);
        assert_eq!(r.assets[0].size, 0);
        // An overlong tag is not a release at all; the entry then asks GitHub.
        let json = sample().replace("\"tag\": \"v0.6.0\"", &format!("\"tag\": \"v{}\"", "1".repeat(100)));
        assert_eq!(Feed::parse(&json).unwrap().answer(app("photocraft"), NOW), FeedAnswer::AskGitHub);
    }

    #[test]
    fn notice_links_titles_and_empty_notices() {
        let json = r#"{"important_notices":{"announcements":[
            {"title":"  ","body":"  "},
            {"title":" http ok ","body":" b ","maybe_web_link":"http://example.com/x"},
            {"title":"space","maybe_web_link":"https://example.com/a b"},
            {"title":"long","maybe_web_link":"https://example.com/PLACEHOLDER"},
            {"body":"body only"}],
            "alerts":[]}}"#
            .replace("PLACEHOLDER", &"a".repeat(2100));
        let feed = Feed::parse(&json).unwrap();
        assert_eq!(feed.announcements.len(), 4, "the blank notice is dropped");
        assert_eq!(feed.announcements[0].title, "http ok");
        assert_eq!(feed.announcements[0].body, "b");
        assert_eq!(feed.announcements[0].link.as_deref(), Some("http://example.com/x"));
        assert_eq!(feed.announcements[1].link, None, "whitespace in a link drops it");
        assert_eq!(feed.announcements[2].link, None, "an overlong link drops it");
        assert_eq!(feed.announcements[3].title, "");
        assert_eq!(feed.announcements[3].body, "body only");
    }

    #[test]
    fn truncate_respects_char_boundaries() {
        assert_eq!(truncate("abc", 3), "abc");
        assert_eq!(truncate("abcd", 3), "abc…");
        // 'é' is two bytes: cutting at 3 would split it, so it backs off.
        assert_eq!(truncate("abéx", 3), "ab…");
        assert_eq!(truncate("", 0), "");
        assert_eq!(truncate("a", 0), "…");
    }
}

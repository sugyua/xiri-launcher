//! Where release information comes from.
//!
//! [`GitHubSource`] asks the GitHub REST API (one request per app, revalidated with ETags) and,
//! when the API is out of quota, falls back to github.com's release pages: the
//! `releases/latest` redirect names the tag and `SHA256SUMS.txt` lists every file with its
//! checksum, which costs no API quota at all. A later [`ReleaseSource`] will ask the ArtCraft
//! catalog API for every app in one request.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use xiri_launcher_core::protocol::{LatestRelease, Source};
use xiri_launcher_core::release::{self, Release};

use crate::http::{Fetched, Http};

/// One answer from a source.
#[derive(Clone, Debug)]
pub struct Answer {
    pub latest: LatestRelease,
    pub source: Source,
}

/// Looks up latest releases. Called from worker threads.
pub trait ReleaseSource: Send + Sync {
    fn latest(&self, repo: &str, prereleases: bool) -> Answer;
    /// The last answer saved for `repo`, for an instant first paint.
    fn cached(&self, repo: &str, prereleases: bool) -> Option<LatestRelease>;
    /// API refused until this time (Unix seconds).
    fn rate_limited_until(&self) -> Option<i64>;
    /// Persist anything worth keeping.
    fn save(&self);
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Entry {
    etag: Option<String>,
    /// `None`: the repo has no releases.
    release: Option<Release>,
    prereleases: bool,
    fetched_at: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct CacheFile {
    entries: BTreeMap<String, Entry>,
}

pub struct GitHubSource {
    http: Http,
    cache: Mutex<CacheFile>,
    cache_path: std::path::PathBuf,
    limited_until: Mutex<Option<i64>>,
}

impl GitHubSource {
    pub fn new(http: Http, cache_path: std::path::PathBuf) -> Self {
        let cache = std::fs::read(&cache_path).ok().and_then(|b| serde_json::from_slice::<CacheFile>(&b).ok()).unwrap_or_default();
        Self { http, cache: Mutex::new(cache), cache_path, limited_until: Mutex::new(None) }
    }

    fn entry(&self, repo: &str, prereleases: bool) -> Option<Entry> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache.entries.get(repo).filter(|e| e.prereleases == prereleases).cloned()
    }

    fn store(&self, repo: &str, entry: Entry) {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner).entries.insert(repo.to_string(), entry);
    }

    fn limited(&self) -> bool {
        let until = *self.limited_until.lock().unwrap_or_else(PoisonError::into_inner);
        until.is_some_and(|u| u > crate::now())
    }

    fn ask_api(&self, repo: &str, prereleases: bool) -> Result<Option<Answer>, String> {
        let url = if prereleases {
            format!("https://api.github.com/repos/{repo}/releases?per_page=30")
        } else {
            format!("https://api.github.com/repos/{repo}/releases/latest")
        };
        let saved = self.entry(repo, prereleases);
        let found =
            |release: Option<Release>| Answer { latest: release.map_or(LatestRelease::None, LatestRelease::Found), source: Source::GitHubApi };
        match self.http.get_api(&url, saved.as_ref().and_then(|e| e.etag.as_deref()))? {
            Fetched::Body { text, etag } => {
                let release = if prereleases {
                    release::parse_github_release_list(&text, repo, true)?
                } else {
                    Some(release::parse_github_release(&text, repo)?)
                };
                self.store(repo, Entry { etag, release: release.clone(), prereleases, fetched_at: crate::now() });
                Ok(Some(found(release)))
            }
            Fetched::NotModified => match saved {
                Some(e) => {
                    self.store(repo, Entry { fetched_at: crate::now(), ..e.clone() });
                    Ok(Some(found(e.release)))
                }
                None => Err("GitHub said nothing changed, but there's no saved answer".into()),
            },
            Fetched::NotFound => {
                self.store(repo, Entry { etag: None, release: None, prereleases, fetched_at: crate::now() });
                Ok(Some(found(None)))
            }
            Fetched::RateLimited { reset } => {
                *self.limited_until.lock().unwrap_or_else(PoisonError::into_inner) = Some(reset.unwrap_or_else(|| crate::now() + 15 * 60));
                Ok(None)
            }
        }
    }

    /// The quota-free route through github.com (stable releases only).
    fn ask_pages(&self, repo: &str) -> Result<Answer, String> {
        let location = self.http.redirect_target(&format!("https://github.com/{repo}/releases/latest"))?;
        let Some(tag) = location.as_deref().and_then(|l| release::tag_from_redirect(l, repo)) else {
            // No published release: github.com sends us to the release list instead.
            return Ok(Answer { latest: LatestRelease::None, source: Source::GitHubPages });
        };
        if let Some(e) = self.entry(repo, false)
            && let Some(r) = e.release.as_ref().filter(|r| r.tag == tag)
        {
            return Ok(Answer { latest: LatestRelease::Found(r.clone()), source: Source::GitHubPages });
        }
        let sums_url = format!("{}{tag}/SHA256SUMS.txt", release::download_prefix(repo));
        let sums = self.http.get_text(&sums_url)?.map(|t| release::parse_sha256sums(&t)).unwrap_or_default();
        let r = release::release_from_sums(repo, &tag, &sums);
        self.store(repo, Entry { etag: None, release: Some(r.clone()), prereleases: false, fetched_at: crate::now() });
        Ok(Answer { latest: LatestRelease::Found(r), source: Source::GitHubPages })
    }
}

impl ReleaseSource for GitHubSource {
    fn latest(&self, repo: &str, prereleases: bool) -> Answer {
        let api_error = if self.limited() {
            None
        } else {
            match self.ask_api(repo, prereleases) {
                Ok(Some(answer)) => return answer,
                Ok(None) => None,
                Err(e) => Some(e),
            }
        };
        if !prereleases && api_error.is_none() {
            match self.ask_pages(repo) {
                Ok(answer) => return answer,
                Err(e) => log::warn!("{repo}: release pages: {e}"),
            }
        }
        let why = api_error.unwrap_or_else(|| "GitHub's request limit was reached".into());
        match self.cached(repo, prereleases) {
            Some(latest) => Answer { latest, source: Source::Cache },
            None => Answer { latest: LatestRelease::Failed(why), source: Source::Cache },
        }
    }

    fn cached(&self, repo: &str, prereleases: bool) -> Option<LatestRelease> {
        self.entry(repo, prereleases).map(|e| e.release.map_or(LatestRelease::None, LatestRelease::Found))
    }

    fn rate_limited_until(&self) -> Option<i64> {
        let until = *self.limited_until.lock().unwrap_or_else(PoisonError::into_inner);
        until.filter(|u| *u > crate::now())
    }

    fn save(&self) {
        let json = {
            let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            serde_json::to_vec(&*cache)
        };
        match json {
            Ok(bytes) => {
                if let Err(e) = crate::paths::write_atomic(&self.cache_path, &bytes) {
                    log::warn!("release cache: {e}");
                }
            }
            Err(e) => log::warn!("release cache: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release {
            tag: tag.into(),
            version: None,
            name: tag.into(),
            published_at: None,
            html_url: String::new(),
            notes: String::new(),
            prerelease: false,
            assets: vec![],
        }
    }

    fn entry(release: Option<Release>, prereleases: bool) -> Entry {
        Entry { etag: Some("\"abc\"".into()), release, prereleases, fetched_at: 42 }
    }

    fn source(dir: &tempfile::TempDir) -> GitHubSource {
        GitHubSource::new(Http::new().unwrap(), dir.path().join("releases.json"))
    }

    #[test]
    fn cached_is_empty_until_stored_and_filters_by_prereleases() {
        let dir = tempfile::tempdir().unwrap();
        let s = source(&dir);
        assert_eq!(s.cached("sugyua/destinia", false), None);
        s.store("sugyua/destinia", entry(Some(release("v1.0.0")), false));
        assert_eq!(s.cached("sugyua/destinia", false), Some(LatestRelease::Found(release("v1.0.0"))));
        // An answer fetched without prereleases must not serve a prerelease check, or vice versa.
        assert_eq!(s.cached("sugyua/destinia", true), None);
        assert_eq!(s.cached("sugyua/outro", false), None);
    }

    #[test]
    fn cached_no_releases_is_an_answer_not_a_miss() {
        let dir = tempfile::tempdir().unwrap();
        let s = source(&dir);
        s.store("sugyua/sem-release", entry(None, true));
        assert_eq!(s.cached("sugyua/sem-release", true), Some(LatestRelease::None));
        assert_eq!(s.cached("sugyua/sem-release", false), None);
    }

    #[test]
    fn storing_replaces_the_previous_entry_for_the_same_repo() {
        let dir = tempfile::tempdir().unwrap();
        let s = source(&dir);
        s.store("sugyua/destinia", entry(Some(release("v1.0.0")), false));
        s.store("sugyua/destinia", entry(Some(release("v2.0.0")), false));
        assert_eq!(s.cached("sugyua/destinia", false), Some(LatestRelease::Found(release("v2.0.0"))));
    }

    #[test]
    fn save_and_reload_round_trips_entries_with_etags() {
        let dir = tempfile::tempdir().unwrap();
        let s = source(&dir);
        s.store("sugyua/destinia", entry(Some(release("v1.0.0")), false));
        s.store("sugyua/sem-release", entry(None, true));
        s.save();
        let reloaded = source(&dir);
        assert_eq!(reloaded.cached("sugyua/destinia", false), Some(LatestRelease::Found(release("v1.0.0"))));
        assert_eq!(reloaded.cached("sugyua/sem-release", true), Some(LatestRelease::None));
        assert_eq!(reloaded.entry("sugyua/destinia", false).unwrap().etag.as_deref(), Some("\"abc\""));
    }

    #[test]
    fn a_garbage_or_partial_cache_file_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("releases.json");
        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(source(&dir).cached("sugyua/destinia", false), None);
        // An entry from an older format (missing fields) must not half-load.
        std::fs::write(&path, br#"{"entries":{"sugyua/destinia":{"etag":null,"release":null}}}"#).unwrap();
        assert_eq!(source(&dir).cached("sugyua/destinia", false), None);
    }

    #[test]
    fn one_slot_per_repo_and_a_failed_save_keeps_the_memory_answer() {
        let dir = tempfile::tempdir().unwrap();
        // A garbage file from an earlier run is replaced by the next save.
        std::fs::write(dir.path().join("releases.json"), b"{not json").unwrap();
        let s = source(&dir);
        s.store("sugyua/destinia", entry(Some(release("v1.0.0")), false));
        // The cache holds one entry per repo: storing the prerelease answer
        // evicts the stable one instead of keeping both.
        s.store("sugyua/destinia", entry(Some(release("v2.0.0-rc.1")), true));
        assert_eq!(s.cached("sugyua/destinia", false), None);
        assert_eq!(s.cached("sugyua/destinia", true), Some(LatestRelease::Found(release("v2.0.0-rc.1"))));
        s.save();
        assert_eq!(source(&dir).cached("sugyua/destinia", true), Some(LatestRelease::Found(release("v2.0.0-rc.1"))));
        // A cache path that cannot be written (a folder sits there) starts
        // empty, and saving over it fails quietly: the in-memory answer stays.
        let blocked = GitHubSource::new(Http::new().unwrap(), dir.path().to_path_buf());
        assert_eq!(blocked.cached("sugyua/destinia", false), None);
        blocked.store("sugyua/destinia", entry(Some(release("v1.0.0")), false));
        blocked.save();
        assert_eq!(blocked.cached("sugyua/destinia", false), Some(LatestRelease::Found(release("v1.0.0"))));
    }

    #[test]
    fn rate_limit_window_only_counts_while_it_is_in_the_future() {
        let dir = tempfile::tempdir().unwrap();
        let s = source(&dir);
        assert_eq!(s.rate_limited_until(), None);
        assert!(!s.limited());
        *s.limited_until.lock().unwrap() = Some(crate::now() - 60);
        assert_eq!(s.rate_limited_until(), None);
        assert!(!s.limited());
        let until = crate::now() + 3600;
        *s.limited_until.lock().unwrap() = Some(until);
        assert_eq!(s.rate_limited_until(), Some(until));
        assert!(s.limited());
    }

    #[test]
    fn latest_while_rate_limited_answers_from_cache_without_the_network() {
        let dir = tempfile::tempdir().unwrap();
        let s = source(&dir);
        *s.limited_until.lock().unwrap() = Some(crate::now() + 3600);
        // Prerelease checks have no quota-free fallback, so a rate limit plus an
        // empty cache is a failure answer, never a network call.
        let answer = s.latest("sugyua/destinia", true);
        assert_eq!(answer.source, Source::Cache);
        assert_eq!(answer.latest, LatestRelease::Failed("GitHub's request limit was reached".into()));
        s.store("sugyua/destinia", entry(Some(release("v1.0.0")), true));
        let answer = s.latest("sugyua/destinia", true);
        assert_eq!(answer.source, Source::Cache);
        assert_eq!(answer.latest, LatestRelease::Found(release("v1.0.0")));
    }
}

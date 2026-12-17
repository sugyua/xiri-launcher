//! Transactional public GitHub catalog, separate from installed applications.
use crate::http::{Fetched, Http};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use xiri_launcher_core::xiri::{AppInfo, Repository, catalog, parse_manifest};

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct CatalogCache {
    pub apps: Vec<AppInfo>,
    pub pages: BTreeMap<usize, CachedPage>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedPage {
    pub text: String,
    pub etag: Option<String>,
}

pub fn fetch_pages(cache: &CatalogCache, mut get: impl FnMut(&str, Option<&str>) -> Result<Fetched, String>) -> Result<CatalogCache, String> {
    let mut next = CatalogCache::default();
    let mut repositories = Vec::new();
    for page in 1..=20 {
        let saved = cache.pages.get(&page);
        let fetched = get(&format!("https://api.github.com/users/sugyua/repos?per_page=100&page={page}"), saved.and_then(|p| p.etag.as_deref()))?;
        let value = match fetched {
            Fetched::Body { text, etag } => CachedPage { text, etag },
            Fetched::NotModified => saved.cloned().ok_or("GitHub retornou 304 sem cache local")?,
            Fetched::RateLimited { .. } => return Err("Limite do GitHub atingido. O catálogo salvo foi mantido.".into()),
            Fetched::NotFound => return Err("Perfil GitHub não encontrado".into()),
        };
        if value.text.len() > 4 * 1024 * 1024 {
            return Err("Resposta GitHub muito grande".into());
        }
        let rows: Vec<Repository> = serde_json::from_str(&value.text).map_err(|e| format!("Catálogo inválido: {e}"))?;
        let done = rows.len() < 100;
        repositories.extend(rows);
        next.pages.insert(page, value);
        if done {
            next.apps = catalog(repositories);
            return Ok(next);
        }
    }
    Err("O perfil excede o limite de 2.000 repositórios".into())
}

pub fn refresh(http: &Http, cache: &CatalogCache) -> Result<CatalogCache, String> {
    let mut next = fetch_pages(cache, |url, etag| http.get_api(url, etag))?;
    for app in &mut next.apps {
        // GitHub's HEAD alias avoids interpolating an untrusted branch into a URL.
        let url = format!("https://raw.githubusercontent.com/{}/HEAD/xiri.json", app.repo);
        match http.get_bytes(&url, 65536) {
            Ok(Some(bytes)) => match parse_manifest(&bytes) {
                Ok(m) => {
                    if let Some(title) = &m.title {
                        app.name = title.clone();
                    }
                    if let Some(description) = &m.description {
                        app.tagline = description.clone();
                    }
                    app.manifest = Some(m);
                }
                Err(e) => app.manifest_error = Some(e),
            },
            Ok(None) => {}
            Err(e) => app.manifest_error = Some(e),
        }
    }
    next.apps.retain(|a| a.manifest.as_ref().is_none_or(|m| m.visible));
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    fn page_json(names: &[String]) -> String {
        let rows: Vec<String> = names
            .iter()
            .map(|n| {
                format!(r#"{{"name":"{n}","full_name":"sugyua/{n}","owner":{{"login":"sugyua"}},"description":"desc {n}","default_branch":"main"}}"#)
            })
            .collect();
        format!("[{}]", rows.join(","))
    }

    fn names(prefix: &str, count: usize) -> Vec<String> {
        (0..count).map(|i| format!("{prefix}{i:03}")).collect()
    }

    fn body(text: String, etag: Option<&str>) -> Result<Fetched, String> {
        Ok(Fetched::Body { text, etag: etag.map(str::to_string) })
    }

    /// Runs `fetch_pages` against a scripted queue, recording (url, etag) per call.
    type Script = Vec<Result<Fetched, String>>;
    type Calls = Vec<(String, Option<String>)>;

    fn run(cache: &CatalogCache, script: Script) -> (Result<CatalogCache, String>, Calls) {
        let queue = RefCell::new(VecDeque::from(script));
        let calls = RefCell::new(Vec::new());
        let result = fetch_pages(cache, |url, etag| {
            calls.borrow_mut().push((url.to_string(), etag.map(str::to_string)));
            queue.borrow_mut().pop_front().unwrap_or_else(|| panic!("unexpected extra fetch: {url}"))
        });
        (result, calls.into_inner())
    }

    #[test]
    fn short_first_page_builds_catalog_and_stores_etag() {
        let cache = CatalogCache::default();
        let (result, calls) = run(&cache, vec![body(page_json(&names("app", 2)), Some("\"v1\""))]);
        let next = result.unwrap();
        assert_eq!(calls, vec![("https://api.github.com/users/sugyua/repos?per_page=100&page=1".to_string(), None)]);
        assert_eq!(next.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["app000", "app001"]);
        assert_eq!(next.pages.len(), 1);
        assert_eq!(next.pages[&1].etag.as_deref(), Some("\"v1\""));
    }

    #[test]
    fn full_page_continues_and_cached_etags_are_sent_per_page() {
        let mut cache = CatalogCache::default();
        cache.pages.insert(1, CachedPage { text: "old".into(), etag: Some("\"p1\"".into()) });
        cache.pages.insert(2, CachedPage { text: "old".into(), etag: Some("\"p2\"".into()) });
        // A stale third page from a larger catalog must not survive a shorter one.
        cache.pages.insert(3, CachedPage { text: "stale".into(), etag: None });
        let (result, calls) = run(&cache, vec![body(page_json(&names("app", 100)), Some("\"p1-new\"")), body(page_json(&names("zed", 1)), None)]);
        let next = result.unwrap();
        assert_eq!(calls.len(), 2);
        assert!(calls[0].0.ends_with("page=1") && calls[0].1.as_deref() == Some("\"p1\""));
        assert!(calls[1].0.ends_with("page=2") && calls[1].1.as_deref() == Some("\"p2\""));
        assert_eq!(next.apps.len(), 101);
        assert_eq!(next.pages.keys().copied().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(next.pages[&1].etag.as_deref(), Some("\"p1-new\""));
        assert_eq!(next.pages[&2].etag, None);
    }

    #[test]
    fn exactly_one_full_page_then_empty_page_succeeds() {
        let cache = CatalogCache::default();
        let (result, calls) = run(&cache, vec![body(page_json(&names("app", 100)), None), body("[]".into(), None)]);
        let next = result.unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(next.apps.len(), 100);
        assert_eq!(next.pages.len(), 2);
    }

    #[test]
    fn not_modified_reuses_the_cached_page_and_its_etag() {
        let mut cache = CatalogCache::default();
        cache.pages.insert(1, CachedPage { text: page_json(&names("app", 1)), etag: Some("\"v1\"".into()) });
        let (result, calls) = run(&cache, vec![Ok(Fetched::NotModified)]);
        let next = result.unwrap();
        assert_eq!(calls[0].1.as_deref(), Some("\"v1\""));
        assert_eq!(next.apps.len(), 1);
        assert_eq!(next.pages[&1].etag.as_deref(), Some("\"v1\""));
    }

    #[test]
    fn not_modified_without_cache_is_an_error() {
        let cache = CatalogCache::default();
        let (result, _) = run(&cache, vec![Ok(Fetched::NotModified)]);
        assert_eq!(result.unwrap_err(), "GitHub retornou 304 sem cache local");
    }

    #[test]
    fn rate_limit_not_found_and_transport_errors_abort_the_whole_fetch() {
        let cache = CatalogCache::default();
        // Even after a full first page, a refusal discards the partial catalog:
        // the caller keeps the previously saved cache untouched.
        let (result, calls) = run(&cache, vec![body(page_json(&names("app", 100)), None), Ok(Fetched::RateLimited { reset: Some(1) })]);
        assert_eq!(result.unwrap_err(), "Limite do GitHub atingido. O catálogo salvo foi mantido.");
        assert_eq!(calls.len(), 2);

        let (result, _) = run(&cache, vec![Ok(Fetched::NotFound)]);
        assert_eq!(result.unwrap_err(), "Perfil GitHub não encontrado");

        let (result, _) = run(&cache, vec![Err("rede caiu".into())]);
        assert_eq!(result.unwrap_err(), "rede caiu");
    }

    #[test]
    fn oversized_and_malformed_pages_are_rejected() {
        let cache = CatalogCache::default();
        let (result, _) = run(&cache, vec![body("x".repeat(4 * 1024 * 1024 + 1), None)]);
        assert_eq!(result.unwrap_err(), "Resposta GitHub muito grande");

        // A cached page that grew past the cap is rejected on reuse too.
        let mut cache = CatalogCache::default();
        cache.pages.insert(1, CachedPage { text: "x".repeat(4 * 1024 * 1024 + 1), etag: Some("\"v1\"".into()) });
        let (result, _) = run(&cache, vec![Ok(Fetched::NotModified)]);
        assert_eq!(result.unwrap_err(), "Resposta GitHub muito grande");

        let cache = CatalogCache::default();
        let (result, _) = run(&cache, vec![body("not json".into(), None)]);
        assert!(result.unwrap_err().starts_with("Catálogo inválido: "));
        // Valid JSON of the wrong shape is invalid too, not an empty catalog.
        let (result, _) = run(&cache, vec![body("{}".into(), None)]);
        assert!(result.unwrap_err().starts_with("Catálogo inválido: "));
    }

    #[test]
    fn twenty_full_pages_hit_the_repository_limit() {
        let cache = CatalogCache::default();
        let script: Vec<_> = (0..20).map(|_| body(page_json(&names("app", 100)), None)).collect();
        let (result, calls) = run(&cache, script);
        assert_eq!(result.unwrap_err(), "O perfil excede o limite de 2.000 repositórios");
        assert_eq!(calls.len(), 20);
        assert!(calls[19].0.ends_with("page=20"));
    }
}

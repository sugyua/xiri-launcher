use xiri_launcher_native::http::Fetched;
use xiri_launcher_native::xiri_repositories::{CachedPage, CatalogCache, fetch_pages};

/// One repository row as the GitHub API returns it, owned by `sugyua`.
fn repo(name: &str) -> serde_json::Value {
    serde_json::json!({"name": name, "full_name": format!("sugyua/{name}"), "owner": {"login": "sugyua"}})
}

/// A page body with `count` repositories named `app-<start>` .. `app-<start + count - 1>`.
fn page(start: usize, count: usize) -> String {
    let rows: Vec<_> = (start..start + count).map(|i| repo(&format!("app-{i}"))).collect();
    serde_json::to_string(&rows).unwrap()
}

fn body(text: String, etag: Option<&str>) -> Fetched {
    Fetched::Body { text, etag: etag.map(str::to_owned) }
}

#[test]
fn pagination_is_complete_before_cache_is_replaced() {
    let mut calls = 0;
    let result = fetch_pages(&CatalogCache::default(), |_, _| {
        calls += 1;
        if calls == 1 {
            let rows: Vec<_> = (0..100)
                .map(|i| serde_json::json!({"name":format!("app-{i}"),"full_name":format!("sugyua/app-{i}"),"owner":{"login":"sugyua"}}))
                .collect();
            Ok(Fetched::Body { text: serde_json::to_string(&rows).unwrap(), etag: Some("page1".into()) })
        } else {
            Err("offline".into())
        }
    });
    assert!(result.is_err());
    assert_eq!(calls, 2);
}

#[test]
fn not_modified_needs_a_cached_page() {
    assert!(fetch_pages(&CatalogCache::default(), |_, _| Ok(Fetched::NotModified)).is_err());
}

#[test]
fn valid_empty_profile_is_a_complete_catalog() {
    let cache = fetch_pages(&CatalogCache::default(), |_, _| Ok(Fetched::Body { text: "[]".into(), etag: None })).unwrap();
    assert!(cache.apps.is_empty());
    let revalidated = fetch_pages(&cache, |_, _| Ok(Fetched::NotModified)).unwrap();
    assert!(revalidated.apps.is_empty());
}

#[test]
fn requests_each_page_of_the_owners_profile_with_the_saved_etag() {
    let mut cache = CatalogCache::default();
    cache.pages.insert(1, CachedPage { text: page(0, 100), etag: Some("etag-1".into()) });
    cache.pages.insert(2, CachedPage { text: page(100, 1), etag: Some("etag-2".into()) });
    let mut seen: Vec<(String, Option<String>)> = Vec::new();
    let next = fetch_pages(&cache, |url, etag| {
        seen.push((url.to_owned(), etag.map(str::to_owned)));
        Ok(Fetched::NotModified)
    })
    .unwrap();
    assert_eq!(
        seen,
        vec![
            ("https://api.github.com/users/sugyua/repos?per_page=100&page=1".to_owned(), Some("etag-1".to_owned())),
            ("https://api.github.com/users/sugyua/repos?per_page=100&page=2".to_owned(), Some("etag-2".to_owned())),
        ]
    );
    // A 304 keeps the saved page (text and etag) in the new cache.
    assert_eq!(next.pages.len(), 2);
    assert_eq!(next.pages[&1].etag.as_deref(), Some("etag-1"));
    assert_eq!(next.pages[&2].text, page(100, 1));
    assert_eq!(next.apps.len(), 101);
}

#[test]
fn a_short_first_page_drops_stale_saved_pages() {
    let mut cache = CatalogCache::default();
    cache.pages.insert(1, CachedPage { text: page(0, 100), etag: Some("old-1".into()) });
    cache.pages.insert(2, CachedPage { text: page(100, 50), etag: Some("old-2".into()) });
    let next = fetch_pages(&cache, |_, _| Ok(body(page(0, 3), Some("new-1")))).unwrap();
    assert_eq!(next.pages.len(), 1);
    assert_eq!(next.pages[&1].etag.as_deref(), Some("new-1"));
    assert_eq!(next.apps.len(), 3);
}

#[test]
fn full_pages_are_followed_until_a_short_page_ends_the_catalog() {
    let mut calls = 0;
    let next = fetch_pages(&CatalogCache::default(), |_, etag| {
        calls += 1;
        assert_eq!(etag, None);
        match calls {
            1 => Ok(body(page(0, 100), Some("p1"))),
            2 => Ok(body(page(100, 100), Some("p2"))),
            _ => Ok(body(page(200, 7), None)),
        }
    })
    .unwrap();
    assert_eq!(calls, 3);
    assert_eq!(next.pages.len(), 3);
    assert_eq!(next.apps.len(), 207);
    assert_eq!(next.pages[&3].etag, None);
}

#[test]
fn rate_limited_and_not_found_keep_the_saved_catalog() {
    let mut cache = CatalogCache::default();
    cache.pages.insert(1, CachedPage { text: page(0, 2), etag: Some("keep".into()) });
    let limited = fetch_pages(&cache, |_, _| Ok(Fetched::RateLimited { reset: Some(1_700_000_000) })).unwrap_err();
    assert!(limited.contains("Limite do GitHub"), "{limited}");
    let missing = fetch_pages(&cache, |_, _| Ok(Fetched::NotFound)).unwrap_err();
    assert!(missing.contains("não encontrado"), "{missing}");
    // The caller's cache is untouched, so the saved catalog stays usable.
    assert_eq!(cache.pages.len(), 1);
    assert_eq!(cache.pages[&1].etag.as_deref(), Some("keep"));
}

#[test]
fn an_oversized_page_is_rejected_before_parsing() {
    let huge = " ".repeat(4 * 1024 * 1024 + 1);
    let err = fetch_pages(&CatalogCache::default(), |_, _| Ok(body(huge.clone(), None))).unwrap_err();
    assert!(err.contains("muito grande"), "{err}");
    // Exactly at the limit the size check passes and the JSON check is what fails.
    let at_limit = " ".repeat(4 * 1024 * 1024);
    let err = fetch_pages(&CatalogCache::default(), |_, _| Ok(body(at_limit.clone(), None))).unwrap_err();
    assert!(err.contains("Catálogo inválido"), "{err}");
}

#[test]
fn invalid_catalog_json_is_an_error_not_an_empty_catalog() {
    for text in ["{not json", "{}", "[{\"name\": 1}]", ""] {
        let err = fetch_pages(&CatalogCache::default(), |_, _| Ok(body(text.to_owned(), None))).unwrap_err();
        assert!(err.contains("Catálogo inválido"), "{text:?}: {err}");
    }
}

#[test]
fn twenty_full_pages_hit_the_repository_ceiling() {
    let mut calls = 0;
    let err = fetch_pages(&CatalogCache::default(), |_, _| {
        calls += 1;
        Ok(body(page((calls - 1) * 100, 100), None))
    })
    .unwrap_err();
    assert_eq!(calls, 20);
    assert!(err.contains("2.000"), "{err}");
}

#[test]
fn a_failure_on_a_later_page_discards_the_partial_catalog() {
    let mut cache = CatalogCache::default();
    cache.pages.insert(1, CachedPage { text: page(0, 2), etag: Some("keep".into()) });
    let mut calls = 0;
    let err = fetch_pages(&cache, |_, _| {
        calls += 1;
        if calls == 1 { Ok(body(page(0, 100), Some("fresh"))) } else { Ok(Fetched::RateLimited { reset: None }) }
    })
    .unwrap_err();
    assert!(err.contains("Limite do GitHub"), "{err}");
    assert_eq!(cache.pages[&1].etag.as_deref(), Some("keep"));
}

#[test]
fn catalog_filtering_applies_to_fetched_pages() {
    let rows = serde_json::json!([
        repo("zeta"),
        repo("Alpha"),
        {"name": "forked", "full_name": "sugyua/forked", "owner": {"login": "sugyua"}, "fork": true},
        {"name": "archived", "full_name": "sugyua/archived", "owner": {"login": "sugyua"}, "archived": true},
        {"name": "hidden", "full_name": "sugyua/hidden", "owner": {"login": "sugyua"}, "private": true},
        {"name": "xiri-launcher", "full_name": "sugyua/xiri-launcher", "owner": {"login": "sugyua"}},
        {"name": "other", "full_name": "someone/other", "owner": {"login": "someone"}},
    ]);
    let next = fetch_pages(&CatalogCache::default(), |_, _| Ok(body(rows.to_string(), None))).unwrap();
    let names: Vec<_> = next.apps.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, vec!["Alpha", "zeta"]);
}

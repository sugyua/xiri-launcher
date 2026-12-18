//! The pictures on an app's details page. They are not part of the launcher: opening a page
//! fetches them once and keeps them in the cache folder, so the next time (and any time offline)
//! they come from disk.

use std::path::Path;

use xiri_launcher_core::details::{AppDetails, MAX_SCREENSHOT_BYTES, looks_like_jpeg};

use crate::http::Http;
use crate::paths::{Paths, write_atomic};

/// The picture saved at `saved`, if there is one and it's still a JPEG of a sane size. A damaged or
/// swapped file is ignored, and the picture is fetched again over it.
fn saved_copy(saved: &Path) -> Option<Vec<u8>> {
    if std::fs::metadata(saved).ok()?.len() > MAX_SCREENSHOT_BYTES as u64 {
        return None;
    }
    std::fs::read(saved).ok().filter(|bytes| looks_like_jpeg(bytes))
}

/// Why a picture couldn't be had.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    /// This picture only: it isn't published, or what came back isn't a picture.
    Picture(String),
    /// The network or the server: the other pictures would fail the same way.
    Network(String),
}

/// Downloads the picture at `url` and saves it at `saved`. A saved file that can't be written is
/// only a missed cache: the picture is still shown.
fn download(http: &Http, url: &str, saved: &Path) -> Result<Vec<u8>, Failure> {
    let bytes = match http.get_bytes(url, MAX_SCREENSHOT_BYTES) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Err(Failure::Picture("this picture isn't published".into())),
        Err(why) => return Err(Failure::Network(why)),
    };
    // A captive portal's login page or a proxy's error page arrives as a 200: don't keep it.
    if !looks_like_jpeg(&bytes) {
        return Err(Failure::Picture("the answer isn't a JPEG picture".into()));
    }
    if let Err(e) = write_atomic(saved, &bytes) {
        log::warn!("couldn't keep {}: {e}", saved.display());
    }
    Ok(bytes)
}

/// Every picture of `details`, lead first, handed to `emit` one by one as it is had. Saved copies
/// need no network. Once the network or the server has failed, the pictures still to fetch fail at
/// once with the same reason instead of each waiting for its own timeout; saved ones are still
/// served. A picture that is merely missing doesn't hold the others back.
pub fn fetch_all(http: Option<&Http>, paths: &Paths, details: &AppDetails, mut emit: impl FnMut(&'static str, Result<Vec<u8>, String>)) {
    let mut failed: Option<String> = None;
    for shot in details.shots {
        let saved = paths.screenshot(details.id, shot.key);
        if let Some(bytes) = saved_copy(&saved) {
            emit(shot.key, Ok(bytes));
            continue;
        }
        if let Some(why) = &failed {
            emit(shot.key, Err(why.clone()));
            continue;
        }
        let result = match (http, details.screenshot_url(shot.key)) {
            (Some(http), Some(url)) => download(http, &url, &saved),
            (None, _) => Err(Failure::Network("HTTPS isn't available".into())),
            (_, None) => Err(Failure::Picture("this page has no such picture".into())),
        };
        let result = result.map_err(|failure| {
            let why = match failure {
                Failure::Network(why) => {
                    failed = Some(why.clone());
                    why
                }
                Failure::Picture(why) => why,
            };
            log::warn!("picture {}/{} unavailable: {why}", details.id, shot.key);
            why
        });
        emit(shot.key, result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::tests::{Reply, serve};

    /// A body that starts like a JPEG, and its address on the test server.
    fn jpeg() -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0];
        bytes.extend((0..5_000u32).map(|i| (i % 251) as u8));
        bytes
    }

    #[test]
    fn a_downloaded_picture_is_saved_where_it_will_be_read_from() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("x").join("pic.jpg");
        let http = Http::new().unwrap();
        let (url, _) = serve(jpeg(), vec![Reply::Full]);
        assert_eq!(download(&http, &url, &saved).unwrap(), jpeg());
        assert_eq!(saved_copy(&saved), Some(jpeg()));
    }

    #[test]
    fn what_is_not_a_picture_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("pic.jpg");
        let http = Http::new().unwrap();
        let (url, _) = serve(b"<html>Sign in to the Wi-Fi</html>".to_vec(), vec![Reply::Full]);
        assert_eq!(download(&http, &url, &saved), Err(Failure::Picture("the answer isn't a JPEG picture".into())));
        assert!(!saved.exists());
        let (url, _) = serve(Vec::new(), vec![Reply::Missing]);
        assert_eq!(download(&http, &url, &saved), Err(Failure::Picture("this picture isn't published".into())));
        assert!(!saved.exists());
        // A server that can't be reached is the network's failure, not this picture's.
        let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(matches!(download(&http, &format!("http://{gone}/pic.jpg"), &saved), Err(Failure::Network(_))));
    }

    #[test]
    fn a_damaged_saved_copy_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("pic.jpg");
        assert_eq!(saved_copy(&saved), None, "nothing saved");
        std::fs::write(&saved, b"<html>oops</html>").unwrap();
        assert_eq!(saved_copy(&saved), None, "not a JPEG");
        std::fs::write(&saved, vec![0xFF; MAX_SCREENSHOT_BYTES + 1]).unwrap();
        assert_eq!(saved_copy(&saved), None, "too big");
        std::fs::write(&saved, jpeg()).unwrap();
        assert_eq!(saved_copy(&saved), Some(jpeg()));
    }

    #[test]
    fn a_download_replaces_a_damaged_saved_copy() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("pic.jpg");
        std::fs::write(&saved, b"<html>oops</html>").unwrap();
        assert_eq!(saved_copy(&saved), None, "the damaged copy is not served");
        let http = Http::new().unwrap();
        let (url, _) = serve(jpeg(), vec![Reply::Full]);
        assert_eq!(download(&http, &url, &saved).unwrap(), jpeg());
        assert_eq!(saved_copy(&saved), Some(jpeg()), "the next visit reads the fresh copy from disk");
    }

    #[test]
    fn a_cache_that_cannot_be_written_still_shows_the_picture() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the picture would be kept: the atomic write cannot replace it.
        let saved = dir.path().join("pic.jpg");
        std::fs::create_dir(&saved).unwrap();
        std::fs::write(saved.join("keep.txt"), b"keep").unwrap();
        let http = Http::new().unwrap();
        let (url, _) = serve(jpeg(), vec![Reply::Full]);
        assert_eq!(download(&http, &url, &saved).unwrap(), jpeg(), "a missed cache is not a missing picture");
        assert_eq!(std::fs::read(saved.join("keep.txt")).unwrap(), b"keep", "nothing already there is disturbed");
    }

    #[test]
    fn saved_pictures_need_no_network_and_a_failure_ends_the_run() {
        let paths = Paths::under(tempfile::tempdir().unwrap().path());
        let page = AppDetails::by_id("photocraft").unwrap();
        // The second picture is saved already; the first and the others need the network, which is not there.
        let second = paths.screenshot(page.id, page.shots[1].key);
        write_atomic(&second, &jpeg()).unwrap();
        let mut seen = Vec::new();
        fetch_all(None, &paths, page, |key, result| seen.push((key, result)));
        let keys: Vec<_> = seen.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, page.shots.iter().map(|s| s.key).collect::<Vec<_>>(), "every picture is answered, in order");
        assert!(seen[0].1.is_err() && seen[2].1.is_err() && seen[3].1.is_err());
        assert_eq!(seen[1].1.as_ref().unwrap(), &jpeg());
    }
    #[test]
    fn a_saved_copy_at_the_size_limit_is_kept_and_a_stub_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("pic.jpg");
        std::fs::write(&saved, Vec::<u8>::new()).unwrap();
        assert_eq!(saved_copy(&saved), None, "empty");
        std::fs::write(&saved, [0xFF, 0xD8]).unwrap();
        assert_eq!(saved_copy(&saved), None, "half a JPEG header");
        std::fs::write(&saved, [0xFF, 0xD8, 0xFF]).unwrap();
        assert_eq!(saved_copy(&saved), Some(vec![0xFF, 0xD8, 0xFF]), "the header alone still reads as a picture");
        let mut biggest = vec![0xFF; MAX_SCREENSHOT_BYTES];
        biggest[1] = 0xD8;
        std::fs::write(&saved, &biggest).unwrap();
        assert_eq!(saved_copy(&saved), Some(biggest), "exactly the limit is not over it");
        // A folder where the picture would be is damage, not a picture.
        let folder = dir.path().join("folder.jpg");
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(saved_copy(&folder), None);
    }

    #[test]
    fn every_saved_picture_is_served_without_network() {
        let paths = Paths::under(tempfile::tempdir().unwrap().path());
        let page = AppDetails::by_id("photocraft").unwrap();
        for (index, shot) in page.shots.iter().enumerate() {
            let mut bytes = jpeg();
            bytes.push(index as u8);
            write_atomic(&paths.screenshot(page.id, shot.key), &bytes).unwrap();
        }
        let mut seen = Vec::new();
        fetch_all(None, &paths, page, |key, result| seen.push((key, result)));
        assert_eq!(seen.len(), page.shots.len());
        for (index, (key, result)) in seen.iter().enumerate() {
            assert_eq!(*key, page.shots[index].key, "lead first, in order");
            let mut expected = jpeg();
            expected.push(index as u8);
            assert_eq!(result.as_ref().unwrap(), &expected, "each picture is its own saved copy");
        }
    }

    #[test]
    fn an_oversized_or_truncated_download_is_the_networks_failure() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("pic.jpg");
        let http = Http::new().unwrap();
        // Bigger than any published picture: refused whole, and classed with the network so the
        // pictures after it fail at once instead of each downloading the same oversized answer.
        let mut huge = vec![0xFF; MAX_SCREENSHOT_BYTES + 1];
        huge[1] = 0xD8;
        let (url, _) = serve(huge, vec![Reply::Full]);
        match download(&http, &url, &saved) {
            Err(Failure::Network(why)) => assert!(why.contains("more than"), "{why}"),
            other => panic!("expected a network failure, got {other:?}"),
        }
        assert!(!saved.exists(), "nothing oversized is kept");
        // The server hangs up mid-picture: also the network, never a kept half-picture.
        let (url, _) = serve(jpeg(), vec![Reply::DropAfter(100)]);
        assert!(matches!(download(&http, &url, &saved), Err(Failure::Network(_))));
        assert!(!saved.exists());
    }
}

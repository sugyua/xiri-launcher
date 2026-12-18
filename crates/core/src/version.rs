//! Versions: release tags (`v0.5.0`), installed versions from many sources, and ordering.

use std::cmp::Ordering;

pub use semver::Version;

/// Reads a version from a tag or an installed-version string.
///
/// Accepts `v0.5.0`, `0.5.0`, `0.2.0-rc.1`, Debian's `0.2.0~rc.1-1`, and the two-part `0.5`
/// some platforms report. Build metadata is kept but never affects ordering.
pub fn parse(text: &str) -> Option<Version> {
    let t = text.trim();
    let t = t.strip_prefix(['v', 'V']).unwrap_or(t);
    if t.is_empty() || t.len() > 64 {
        return None;
    }
    // Debian/RPM spell pre-releases with `~` and append a package revision after `-`.
    let debianish = t.contains('~');
    let t = if debianish { t.split_once('-').map_or(t, |(v, _)| v).replace('~', "-") } else { t.to_string() };
    if let Ok(v) = Version::parse(&t) {
        return Some(v);
    }
    // `0.5` → `0.5.0`
    let (core, rest) = match t.find(['-', '+']) {
        Some(i) => t.split_at(i),
        None => (t.as_str(), ""),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() == 2 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        return Version::parse(&format!("{core}.0{rest}")).ok();
    }
    None
}

/// Reads a version as a system package manager reports it, dropping what the packaging adds:
/// an epoch (`1:`), the package revision (`-1`, `-2.fc40`), Debian's `~` pre-release spelling, and
/// a VCS snapshot suffix (`0.3.0.r47.g47f9306` from an AUR `-git` package, read as `0.3.0`).
pub fn parse_package(text: &str) -> Option<Version> {
    let t = text.trim();
    // Epoch.
    let t = match t.split_once(':') {
        Some((epoch, rest)) if !epoch.is_empty() && epoch.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => t,
    };
    // Package revision: whatever follows the last '-' when the part before it is a version.
    let t = match t.rsplit_once('-') {
        Some((upstream, rev)) if !rev.is_empty() && rev.starts_with(|c: char| c.is_ascii_digit()) && upstream.contains('.') => upstream,
        _ => t,
    };
    let t = t.replace('~', "-");
    if let Some(v) = parse(&t) {
        return Some(v);
    }
    // VCS snapshots and other suffixes: the leading X.Y.Z.
    let core: String = t.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let parts: Vec<&str> = core.split('.').filter(|p| !p.is_empty()).take(3).collect();
    match parts.as_slice() {
        [a, b, c] => Version::parse(&format!("{a}.{b}.{c}")).ok(),
        [a, b] => Version::parse(&format!("{a}.{b}.0")).ok(),
        // Text around the version, as in `--version` output (`PhotoCraft 0.5.0 (abc, 2026)`):
        // the first `X.Y.Z` run anywhere.
        _ => first_xyz(&t),
    }
}

/// The first `major.minor.patch` run anywhere in `text`.
fn first_xyz(text: &str) -> Option<Version> {
    let bytes = text.as_bytes();
    for start in 0..bytes.len() {
        if !bytes.get(start).is_some_and(u8::is_ascii_digit) || (start > 0 && bytes.get(start - 1).is_some_and(u8::is_ascii_digit)) {
            continue;
        }
        let Some((major, i)) = digits(text, start) else { continue };
        if bytes.get(i) != Some(&b'.') {
            continue;
        }
        let Some((minor, j)) = digits(text, i + 1) else { continue };
        if bytes.get(j) != Some(&b'.') {
            continue;
        }
        let Some((patch, _)) = digits(text, j + 1) else { continue };
        return Some(Version::new(major, minor, patch));
    }
    None
}

/// A run of ASCII digits from `from`, as a number and the index just past it.
fn digits(text: &str, from: usize) -> Option<(u64, usize)> {
    let bytes = text.as_bytes();
    let mut end = from;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if end == from {
        return None;
    }
    text.get(from..end)?.parse().ok().map(|n| (n, end))
}

/// A version that's a plain `X.Y.Z` with no pre-release suffix.
pub fn is_stable(v: &Version) -> bool {
    v.pre.is_empty()
}

/// Orders by precedence, ignoring build metadata.
pub fn compare(a: &Version, b: &Version) -> Ordering {
    a.cmp_precedence(b)
}

/// True when `latest` is newer than `installed`.
pub fn is_newer(latest: &Version, installed: &Version) -> bool {
    compare(latest, installed) == Ordering::Greater
}

/// Platforms that only record `X.Y.Z` (the MSI ProductVersion, `CFBundleShortVersionString`)
/// drop a pre-release suffix. A numeric-only installed version therefore counts as current when it
/// matches a pre-release's numbers, rather than nagging forever.
pub fn is_update(latest: &Version, installed: &Version) -> bool {
    if installed.pre.is_empty()
        && !latest.pre.is_empty()
        && (latest.major, latest.minor, latest.patch) == (installed.major, installed.minor, installed.patch)
    {
        return false;
    }
    is_newer(latest, installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        parse(s).unwrap()
    }

    #[test]
    fn reads_tags_and_platform_spellings() {
        assert_eq!(v("v0.5.0"), Version::new(0, 5, 0));
        assert_eq!(v(" 1.2.3\n"), Version::new(1, 2, 3));
        assert_eq!(v("0.5"), Version::new(0, 5, 0));
        assert_eq!(v("0.2.0~rc.1-1").to_string(), "0.2.0-rc.1");
        assert_eq!(v("0.2.0-rc.1").to_string(), "0.2.0-rc.1");
        for bad in ["", "v", "latest", "1", "1.x.0", "0.5.", &"9".repeat(80)] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_package_manager_versions() {
        let p = |s: &str| parse_package(s).map(|v| v.to_string());
        // dpkg and pacman add a package revision; it is not a pre-release.
        assert_eq!(p("0.5.0-1").as_deref(), Some("0.5.0"));
        assert_eq!(p("0.5.0-12").as_deref(), Some("0.5.0"));
        assert_eq!(p("1:0.5.0-1").as_deref(), Some("0.5.0"));
        assert_eq!(p("0.2.0~rc.1-1").as_deref(), Some("0.2.0-rc.1"));
        assert_eq!(p("0.5.0-2.fc40").as_deref(), Some("0.5.0"));
        // AUR -git packages: the release the snapshot follows.
        assert_eq!(p("0.3.0.r47.g47f9306-1").as_deref(), Some("0.3.0"));
        // Plain versions (rpm %{VERSION}, Flatpak) pass through.
        assert_eq!(p("0.4.0").as_deref(), Some("0.4.0"));
        assert_eq!(p("0.5").as_deref(), Some("0.5.0"));
        // A version inside text, as `--version` prints it.
        assert_eq!(p("PhotoCraft 0.5.0 (abc, 2026)").as_deref(), Some("0.5.0"));
        assert_eq!(p("junk"), None);
        assert_eq!(p("garbage"), None);
        // The bug this guards: 0.5.0-1 used to read as a pre-release, so an installed .deb of the
        // latest release always looked out of date.
        assert!(!is_update(&v("0.5.0"), &parse_package("0.5.0-1").unwrap()));
    }

    #[test]
    fn orders_versions_and_spots_updates() {
        assert!(is_newer(&v("0.10.0"), &v("0.9.9")));
        assert!(is_newer(&v("0.2.0"), &v("0.2.0-rc.5")));
        assert!(!is_newer(&v("0.2.0+abc"), &v("0.2.0")));
        assert!(is_update(&v("0.5.0"), &v("0.4.1")));
        assert!(!is_update(&v("0.5.0"), &v("0.5.0")));
        assert!(!is_update(&v("0.5.0"), &v("0.6.0")));
        // An MSI that recorded 0.3.0 for 0.3.0-rc.2 is not out of date against 0.3.0-rc.2.
        assert!(!is_update(&v("0.3.0-rc.2"), &v("0.3.0")));
        assert!(is_stable(&v("1.0.0")) && !is_stable(&v("1.0.0-beta.1")));
    }

    #[test]
    fn parse_accepts_more_platform_spellings() {
        assert_eq!(v("V1.2.3"), Version::new(1, 2, 3));
        assert_eq!(v("v0.5"), Version::new(0, 5, 0));
        // The two-part fallback keeps a pre-release or build suffix.
        assert_eq!(v("0.5-rc.1").to_string(), "0.5.0-rc.1");
        assert_eq!(v("0.5+build.7").to_string(), "0.5.0+build.7");
        // Debian pre-release spelling without a package revision.
        assert_eq!(v("0.2.0~rc.1").to_string(), "0.2.0-rc.1");
        for bad in ["01.2.3", "1.02", "1.2.3.4", "v 1.2.3", "1..3", "-1.2.3"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn package_versions_keep_real_pre_releases() {
        let p = |s: &str| parse_package(s).map(|v| v.to_string());
        assert_eq!(p("2:0.5").as_deref(), Some("0.5.0"));
        // A numeric tail after a pre-release is the package revision; a word tail is not.
        assert_eq!(p("0.5.0-rc.1-2").as_deref(), Some("0.5.0-rc.1"));
        assert_eq!(p("0.5.0-beta").as_deref(), Some("0.5.0-beta"));
        // Four numeric parts read as the leading X.Y.Z.
        assert_eq!(p("1.2.3.4").as_deref(), Some("1.2.3"));
        // The first full X.Y.Z inside text wins; a lone X.Y does not count.
        assert_eq!(p("build 2026, version 1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(p("no version 1.2 here"), None);
        // A number too large for u64 is not a version, and its tail is not one either.
        assert_eq!(p("99999999999999999999999.1.2"), None);
    }

    #[test]
    fn pre_release_ordering_follows_semver_precedence() {
        // The precedence chain from the semver specification.
        let chain = ["1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0"];
        for pair in chain.windows(2) {
            assert_eq!(compare(&v(pair[0]), &v(pair[1])), Ordering::Less, "{} < {}", pair[0], pair[1]);
        }
        // Numeric identifiers compare numerically, not lexically.
        assert!(is_newer(&v("1.0.0-rc.10"), &v("1.0.0-rc.2")));
        // Build metadata never breaks a tie, in either direction.
        assert_eq!(compare(&v("1.0.0+aaa"), &v("1.0.0+bbb")), Ordering::Equal);
        assert!(!is_newer(&v("1.0.0+aaa"), &v("1.0.0")));
        assert!(!is_newer(&v("1.0.0"), &v("1.0.0+aaa")));
        // The numeric-only-installed exception only covers the same numbers.
        assert!(is_update(&v("0.3.1-rc.1"), &v("0.3.0")));
        assert!(is_update(&v("0.3.0"), &v("0.3.0-rc.2")));
        assert!(is_update(&v("0.3.0-rc.2"), &v("0.3.0-rc.1")));
    }

    #[test]
    fn parse_length_limit_and_debian_two_part_spellings() {
        // The 64-char cap counts what follows the tag prefix: exactly 64 reads, 65 does not.
        let at_cap = format!("1.2.3+{}", "a".repeat(58));
        assert_eq!(at_cap.len(), 64);
        assert_eq!(v(&at_cap).to_string(), at_cap);
        assert_eq!(v(&format!("v{at_cap}")).to_string(), at_cap);
        assert_eq!(parse(&format!("1.2.3+{}", "a".repeat(59))), None);
        // The Debian `~` spelling also works on a two-part core, with or without a revision.
        assert_eq!(v("0.5~rc.1").to_string(), "0.5.0-rc.1");
        assert_eq!(v("0.5~rc.1-3").to_string(), "0.5.0-rc.1");
        for bad in ["vv1.2.3", "+1.2.3", "1.2.3-01", "0.5-01", "1.2~", "0.5~"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn package_versions_tolerate_malformed_epoch_and_revision() {
        let p = |s: &str| parse_package(s).map(|v| v.to_string());
        // A non-numeric or empty epoch is not an epoch; the version in the text still reads.
        assert_eq!(p("a:1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(p(":1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(p("999:1.2.3").as_deref(), Some("1.2.3"));
        // Revision dropping needs a dotted upstream, and also covers a two-part upstream.
        assert_eq!(p("1.2-3").as_deref(), Some("1.2.0"));
        assert_eq!(p("1-2"), None);
        assert_eq!(p("v1.2.3-1").as_deref(), Some("1.2.3"));
        // A trailing dash or a Fedora-style revision after a `~` pre-release still reads.
        assert_eq!(p("0.5.0-").as_deref(), Some("0.5.0"));
        assert_eq!(p("0.5.0~rc.1-2.fc40").as_deref(), Some("0.5.0-rc.1"));
        // In free text, a broken or overflowing X.Y.Z run is skipped for the next whole one.
        assert_eq!(p("broken 1.2.x then 3.4.5").as_deref(), Some("3.4.5"));
        assert_eq!(p("huge 1.99999999999999999999999.3 then 4.5.6").as_deref(), Some("4.5.6"));
        assert_eq!(p("glued a1.2.3").as_deref(), Some("1.2.3"));
    }
}

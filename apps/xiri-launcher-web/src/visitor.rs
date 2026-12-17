//! What the browser says about the visitor, as pure functions of the strings it hands over.
//!
//! Kept apart from `web.rs` (which only compiles for wasm32) so the parsing is tested on every
//! target: `main.rs` includes this module for wasm32 and for tests.

use xiri_launcher_core::{Arch, Os, Platform};

/// The `?lang=xx` tags in `href`, in order, as `XIRI_LAUNCHER_LOCALE` does on the desktop.
/// A `?` inside the fragment is not a query, and the fragment is not part of a tag.
pub(crate) fn lang_tags_from_href(href: &str) -> Vec<String> {
    let href = href.split('#').next().unwrap_or(href);
    let Some((_, query)) = href.split_once('?') else { return Vec::new() };
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, value)| *key == "lang" && !value.is_empty())
        .map(|(_, value)| value.to_string())
        .collect()
}

/// The visitor's OS and CPU, as far as the user agent says. Phones and tablets name desktop
/// systems they cannot run downloads for (an iPhone claims "like Mac OS X", Android claims
/// Linux), so they get no platform rather than the wrong download.
pub(crate) fn platform_from_user_agent(user_agent: &str) -> Option<Platform> {
    let ua = user_agent.to_lowercase();
    if ["iphone", "ipad", "ipod", "android", "windows phone"].iter().any(|mobile| ua.contains(mobile)) {
        return None;
    }
    let os = if ua.contains("windows") {
        Os::Windows
    } else if ua.contains("mac os") || ua.contains("macintosh") {
        Os::MacOs
    } else if ua.contains("freebsd") {
        Os::FreeBsd
    } else if ua.contains("linux") {
        Os::Linux
    } else {
        return None;
    };
    let arch = if ua.contains("aarch64") || ua.contains("arm64") || ua.contains("armv8") {
        Arch::Arm64
    } else if ua.contains("riscv") {
        Arch::Riscv64
    } else if ua.contains("i686") || ua.contains("i386") {
        Arch::X86
    } else {
        Arch::X64
    };
    Some(Platform { os, arch })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_tags_come_from_the_query_in_order() {
        assert_eq!(lang_tags_from_href("https://example.test/?lang=ru"), ["ru"]);
        assert_eq!(lang_tags_from_href("https://example.test/?tema=escuro&lang=pt-BR&lang=en"), ["pt-BR", "en"]);
        assert_eq!(lang_tags_from_href("https://example.test/?lang="), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?language=ru"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href(""), Vec::<String>::new());
    }

    #[test]
    fn a_fragment_is_not_a_query_and_not_part_of_a_tag() {
        assert_eq!(lang_tags_from_href("https://example.test/#secao?lang=ru"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt#secao"), ["pt"]);
    }

    #[test]
    fn desktop_user_agents_name_their_platform() {
        let cases = [
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            ("Mozilla/5.0 (Macintosh; ARM64 Mac OS X 14_4) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (X11; Linux aarch64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (X11; Linux i686; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            ("Mozilla/5.0 (X11; FreeBSD amd64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::FreeBsd, arch: Arch::X64 }),
            ("Mozilla/5.0 (X11; Linux riscv64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::Riscv64 }),
            // Case does not matter, and a desktop that names no CPU reads as x64.
            ("MOZILLA/5.0 (WINDOWS NT 10.0) APPLEWEBKIT/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
        ];
        for (ua, platform) in cases {
            assert_eq!(platform_from_user_agent(ua), Some(platform), "{ua}");
        }
    }

    #[test]
    fn phones_tablets_and_unknown_systems_get_no_platform() {
        for ua in [
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (iPad; CPU OS 17_4 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Phone 10.0; Android 4.2.1; Lumia 950) AppleWebKit/537.36",
            "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36",
            "Mozilla/5.0 (X11; OpenBSD amd64; rv:128.0) Gecko/20100101 Firefox/128.0",
            "",
        ] {
            assert_eq!(platform_from_user_agent(ua), None, "{ua}");
        }
    }
}

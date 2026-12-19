//! Working out the system language: the OS's preferred UI languages on the desktop, the
//! browser's on the web.

use std::sync::OnceLock;

use super::lang::{Lang, lang_from_tag};

/// The system language, worked out once.
static SYSTEM: OnceLock<Lang> = OnceLock::new();

/// Work out the system language on a background thread, so the first frame doesn't wait for the
/// locale probe. Call it at startup; a frame that needs the language before the probe finishes
/// waits for it. A no-op on wasm.
pub fn detect_system_lang_in_background() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = std::thread::Builder::new().name("locale-probe".into()).spawn(|| {
            system_lang();
        });
    }
}

/// The system language (cached). English when it can't be determined.
pub fn system_lang() -> Lang {
    // Tests drive the UI by its English labels whatever the developer's locale is.
    if cfg!(test) {
        return Lang::EN;
    }
    *SYSTEM.get_or_init(detect_system_lang)
}

/// Fix the system language before anything asks for it (integration tests, which are compiled
/// without `cfg(test)`, use it to stay independent of the developer's locale).
pub fn set_test_lang(lang: Lang) {
    let _ = SYSTEM.set(lang);
}

/// Tell the UI the system's preferred languages, most preferred first, where it can't find them
/// itself: the web shell passes the browser's (`navigator.languages`). The first supported one is
/// the system language (English if none is); call it before the first frame. Has no effect once
/// the system language is known.
pub fn set_system_locales<S: AsRef<str>>(tags: &[S]) {
    let lang = first_supported(tags.iter().map(AsRef::as_ref)).unwrap_or(Lang::EN);
    // Already set means already detected (or reported): the first answer stands.
    let _ = SYSTEM.set(lang);
}

/// The first supported language in a preference list, most preferred first.
pub(super) fn first_supported<'a>(tags: impl IntoIterator<Item = &'a str>) -> Option<Lang> {
    tags.into_iter().find_map(lang_from_tag)
}

/// `XIRI_LAUNCHER_LOCALE` overrides everything; then the OS's preferred UI languages
/// (`sys-locale`: `LANGUAGE`/`LC_*`/`LANG` on Linux and the BSDs, the preferred-languages list on
/// macOS, which apps opened from the Finder need since they inherit no `LANG`, and the user's UI
/// languages on Windows).
#[cfg(not(target_arch = "wasm32"))]
fn detect_system_lang() -> Lang {
    if let Some(l) = std::env::var("XIRI_LAUNCHER_LOCALE").ok().and_then(|v| first_supported(v.split(':'))) {
        return l;
    }
    let locales: Vec<String> = sys_locale::get_locales().collect();
    first_supported(locales.iter().map(String::as_str)).unwrap_or(Lang::EN)
}

/// The browser's languages arrive through [`set_system_locales`]; without them, English.
#[cfg(target_arch = "wasm32")]
fn detect_system_lang() -> Lang {
    Lang::EN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_supported_takes_the_most_preferred_supported_language() {
        // Preference order wins: an earlier supported language beats a later one, whichever
        // way round the list puts them.
        assert_eq!(first_supported(["de-DE", "ru-RU", "en-US"]), Some(Lang::DE));
        assert_eq!(first_supported(["ru-RU", "de-DE", "en-US"]), Some(Lang::RU));
        assert_eq!(first_supported(["en-US", "de-DE"]), Some(Lang::EN));
        // Unsupported entries ahead of the winner are skipped, not fatal.
        assert_eq!(first_supported(["xx-XX", "yy", "fr-FR", "de-DE"]), Some(Lang::FR));
    }

    #[test]
    fn first_supported_is_none_when_nothing_is_supported() {
        assert_eq!(first_supported([]), None);
        assert_eq!(first_supported(["xx-XX", "yy-YY"]), None);
        // Empty and separator-only tags (a stray `:` in `XIRI_LAUNCHER_LOCALE`, a blank
        // browser entry) match nothing and do not stop the search.
        assert_eq!(first_supported(["", "-", "_", ".UTF-8"]), None);
        assert_eq!(first_supported(["", "ja-JP"]), Some(Lang::JA));
    }

    #[test]
    fn c_and_posix_stop_the_search_at_english() {
        // `C`/`POSIX` are supported (as English), so a later preference never overrides them.
        assert_eq!(first_supported(["C", "ru-RU"]), Some(Lang::EN));
        assert_eq!(first_supported(["POSIX", "de-DE"]), Some(Lang::EN));
        assert_eq!(first_supported(["xx-XX", "C.UTF-8", "fr-FR"]), Some(Lang::EN));
    }

    #[test]
    fn an_unsupported_script_is_skipped_not_approximated() {
        // Traditional Chinese is not offered: the next preference wins instead of Simplified.
        assert_eq!(first_supported(["zh-Hant-TW", "de-DE"]), Some(Lang::DE));
        assert_eq!(first_supported(["zh-Hant", "zh-Hans"]), Some(Lang::ZH_CN));
        // A bare Portuguese preference still lands on the one Portuguese catalog.
        assert_eq!(first_supported(["pt-PT", "es-ES"]), Some(Lang::PT_BR));
    }

    #[test]
    fn a_colon_separated_override_list_reads_in_order() {
        // The shape `detect_system_lang` feeds it from `XIRI_LAUNCHER_LOCALE`.
        assert_eq!(first_supported("xx_XX:cs_CZ.UTF-8:en_US".split(':')), Some(Lang::CS));
        assert_eq!(first_supported(":pl_PL.UTF-8".split(':')), Some(Lang::PL));
        assert_eq!(first_supported("".split(':')), None);
    }

    #[test]
    fn a_spaced_override_list_still_reads_in_order() {
        // `XIRI_LAUNCHER_LOCALE="xx_XX: de-DE"` is how a person writes the list;
        // the space after the colon must not skip the supported entry.
        assert_eq!(first_supported("xx_XX: de-DE: en_US".split(':')), Some(Lang::DE));
        assert_eq!(first_supported(" pt_BR.UTF-8 ".split(':')), Some(Lang::PT_BR));
        assert_eq!(first_supported("  :\t:ja-JP".split(':')), Some(Lang::JA));
    }

    #[test]
    fn unit_tests_always_see_english_as_the_system_language() {
        // Whatever the developer's locale (or a `set_system_locales` call) says, `cfg(test)`
        // pins the system language so UI tests can drive the English labels.
        assert_eq!(system_lang(), Lang::EN);
    }
}

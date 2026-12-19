//! The language registry and matching locale tags to it.

use std::sync::OnceLock;

use super::catalog::Catalog;
use super::detect::system_lang;

/// The writing system a language is drawn in, and so the system font it needs. Languages that
/// share one can share a face; Simplified and Traditional Chinese do not (they want different
/// faces), so each script is its own. The bundled faces have no CJK glyphs, so a language with a
/// script borrows a system font for it (`crate::theme::cjk_font`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    Chinese,
    Japanese,
}

impl Script {
    /// Every script a language can be written in.
    pub const ALL: [Script; 2] = [Script::Chinese, Script::Japanese];
}

/// One supported UI language.
pub struct LangInfo {
    /// Canonical BCP 47 code (`en`, `ru`, `zh-CN`, `de`, `fr`, `pt-BR`, `es`, `cs`, `pl`, `hu`, `ja`).
    /// Also the `interfaceLanguage` value.
    pub code: &'static str,
    /// The language's name in itself, shown in the Preferences dropdown.
    pub name: &'static str,
    /// The language's name in English, shown instead where its own script can't be drawn.
    pub english_name: &'static str,
    /// The writing system this language is drawn in, or `None` if it needs no system CJK font.
    pub script: Option<Script>,
    /// Catalog file contents (empty for the built-in English).
    pub source: &'static str,
    /// Plural form index for a count (English, German, Spanish and Hungarian: 0 = one, 1 = other;
    /// Russian: 0 = one, 1 = few, 2 = many; Czech: 0 = one, 1 = few, 2 = other; Polish: 0 = one only
    /// for 1, 1 = few, 2 = many; French: 0 = one for 0 and 1; a language whose nouns don't inflect
    /// for number: always 0).
    pub plural: fn(u64) -> usize,
    /// Number of plural forms the catalog's `@plural` rows carry (checked by tests).
    pub plural_forms: usize,
    /// Must the catalog cover every `tl!` literal? (checked by tests)
    pub complete_menus: bool,
    catalog: OnceLock<Catalog>,
}

fn plural_one_other(n: u64) -> usize {
    usize::from(n != 1)
}

/// French: 0 and 1 are singular ("0 mise à jour"), everything else plural.
fn plural_zero_one(n: u64) -> usize {
    usize::from(n > 1)
}

/// A language whose nouns don't inflect for number: one form for every count.
fn plural_none(_: u64) -> usize {
    0
}

/// Russian and Ukrainian integer counts: 1 (but not 11) is `one`, 2–4 (but not 12–14)
/// `few`, everything else `many`.
pub(super) fn plural_east_slavic(n: u64) -> usize {
    match n % 100 {
        11..=14 => 2,
        _ => match n % 10 {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
    }
}

/// Czech integer counts: 1 is `one`, 2–4 are `few`, everything else is `other`.
pub(super) fn plural_czech(n: u64) -> usize {
    match n {
        1 => 0,
        2..=4 => 1,
        _ => 2,
    }
}

/// Polish integer counts: only 1 itself is `one` (21 is "21 aplikacji"), 2–4 in the last digit
/// (but not 12–14) `few`, everything else `many`.
pub(super) fn plural_polish(n: u64) -> usize {
    if n == 1 {
        0
    } else if matches!(n % 10, 2..=4) && !matches!(n % 100, 12..=14) {
        1
    } else {
        2
    }
}

/// The registry. English first: it is the fallback and the source language.
pub static LANGUAGES: [LangInfo; 11] = [
    LangInfo {
        code: "en",
        name: "English",
        english_name: "English",
        script: None,
        source: "",
        plural: plural_one_other,
        plural_forms: 2,
        complete_menus: false,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "ru",
        name: "Русский",
        english_name: "Russian",
        script: None,
        source: include_str!("ru.tsv"),
        plural: plural_east_slavic,
        plural_forms: 3,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "zh-CN",
        name: "简体中文",
        english_name: "Simplified Chinese",
        script: Some(Script::Chinese),
        source: include_str!("zh-CN.tsv"),
        plural: plural_none,
        plural_forms: 1,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "de",
        name: "Deutsch",
        english_name: "German",
        script: None,
        source: include_str!("de.tsv"),
        plural: plural_one_other,
        plural_forms: 2,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "fr",
        name: "Français",
        english_name: "French",
        script: None,
        source: include_str!("fr.tsv"),
        plural: plural_zero_one,
        plural_forms: 2,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "pt-BR",
        name: "Português (Brasil)",
        english_name: "Portuguese (Brazil)",
        script: None,
        source: include_str!("pt-BR.tsv"),
        plural: plural_one_other,
        plural_forms: 2,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "es",
        name: "Español",
        english_name: "Spanish",
        script: None,
        source: include_str!("es.tsv"),
        plural: plural_one_other,
        plural_forms: 2,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "cs",
        name: "Čeština",
        english_name: "Czech",
        script: None,
        source: include_str!("cs.tsv"),
        plural: plural_czech,
        plural_forms: 3,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "pl",
        name: "Polski",
        english_name: "Polish",
        script: None,
        source: include_str!("pl.tsv"),
        plural: plural_polish,
        plural_forms: 3,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "hu",
        name: "Magyar",
        english_name: "Hungarian",
        script: None,
        source: include_str!("hu.tsv"),
        plural: plural_one_other,
        plural_forms: 2,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
    LangInfo {
        code: "ja",
        name: "日本語",
        english_name: "Japanese",
        script: Some(Script::Japanese),
        source: include_str!("ja.tsv"),
        plural: plural_none,
        plural_forms: 1,
        complete_menus: true,
        catalog: OnceLock::new(),
    },
];

impl LangInfo {
    pub(super) fn catalog(&self) -> &Catalog {
        self.catalog.get_or_init(|| Catalog::parse(self.source))
    }
}

/// A language the UI can be shown in (a handle into [`LANGUAGES`]).
#[derive(Clone, Copy)]
pub struct Lang(pub(super) &'static LangInfo);

impl std::fmt::Debug for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lang({})", self.0.code)
    }
}

impl PartialEq for Lang {
    fn eq(&self, other: &Self) -> bool {
        self.0.code == other.0.code
    }
}

impl Eq for Lang {}

impl Lang {
    pub const EN: Lang = Lang(&LANGUAGES[0]);
    pub const RU: Lang = Lang(&LANGUAGES[1]);
    pub const ZH_CN: Lang = Lang(&LANGUAGES[2]);
    pub const DE: Lang = Lang(&LANGUAGES[3]);
    pub const FR: Lang = Lang(&LANGUAGES[4]);
    pub const PT_BR: Lang = Lang(&LANGUAGES[5]);
    pub const ES: Lang = Lang(&LANGUAGES[6]);
    pub const CS: Lang = Lang(&LANGUAGES[7]);
    pub const PL: Lang = Lang(&LANGUAGES[8]);
    pub const HU: Lang = Lang(&LANGUAGES[9]);
    pub const JA: Lang = Lang(&LANGUAGES[10]);

    pub fn code(self) -> &'static str {
        self.0.code
    }

    /// A language by its exact code (case-insensitive).
    pub fn from_code(code: &str) -> Option<Lang> {
        LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(code)).map(Lang)
    }

    /// Resolve the `interfaceLanguage` preference: a language code, or `auto` (and anything
    /// unknown) to follow the system locale. Surrounding whitespace or a BOM (a settings file
    /// edited by hand) does not turn a known code into `auto`; [`Lang::from_code`] itself
    /// stays exact.
    pub fn from_pref(pref: &str) -> Lang {
        Lang::from_code(trimmed(pref)).unwrap_or_else(system_lang)
    }

    /// Every registered language.
    pub fn all() -> impl Iterator<Item = Lang> {
        LANGUAGES.iter().map(Lang)
    }

    pub fn name(self) -> &'static str {
        self.0.name
    }

    /// The language's name in English.
    pub fn english_name(self) -> &'static str {
        self.0.english_name
    }

    /// Does drawing this language need a CJK font from the system?
    pub fn needs_cjk_font(self) -> bool {
        self.0.script.is_some()
    }

    /// The writing system this language is drawn in, if it needs a system CJK font.
    pub fn script(self) -> Option<Script> {
        self.0.script
    }

    /// Does this language's catalog claim to cover every `tl!` literal?
    pub fn complete_menus(self) -> bool {
        self.0.complete_menus
    }

    /// Index into [`LANGUAGES`].
    pub(super) fn index(self) -> usize {
        LANGUAGES.iter().position(|l| l.code == self.0.code).unwrap_or(0)
    }

    pub(super) fn catalog(self) -> &'static Catalog {
        self.0.catalog()
    }
}

/// A tag or preference without the whitespace or BOM that can surround it in a hand-written
/// list (`XIRI_LAUNCHER_LOCALE="xx: de-DE"`) or a settings file. Whitespace *inside* the tag
/// is left alone, so `de DE` still matches nothing.
fn trimmed(tag: &str) -> &str {
    tag.trim().trim_start_matches('\u{feff}').trim()
}

/// Candidate language codes for a locale tag, most specific first: `ru_RU.UTF-8` →
/// `ru-ru`, `ru`.
pub(super) fn candidates(tag: &str) -> Vec<String> {
    let base = trimmed(tag).split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let parts: Vec<&str> = base.split('-').filter(|p| !p.is_empty()).collect();
    (1..=parts.len()).rev().filter_map(|n| parts.get(..n)).map(|p| p.join("-")).collect()
}

/// The registered language for a locale tag such as `ru_RU.UTF-8`, `ru-RU`, `zh-Hans-CN`;
/// `None` if the language isn't supported. `C`/`POSIX` mean English.
pub fn lang_from_tag(tag: &str) -> Option<Lang> {
    let cands = candidates(tag);
    match cands.last().map(String::as_str) {
        Some("c" | "posix") => Some(Lang::EN),
        Some("zh") => chinese(cands.first().map_or("zh", String::as_str)),
        Some("pt") => Some(Lang::PT_BR),
        _ => cands.iter().find_map(|c| Lang::from_code(c)),
    }
}

/// Chinese by script: Simplified for `zh-Hans`, and for a bare `zh` or the regions that write
/// Simplified (mainland China, Singapore) when no script is given. An explicit script wins over
/// the region (`zh-Hant-CN` is Traditional); Traditional Chinese isn't offered.
fn chinese(tag: &str) -> Option<Lang> {
    let parts: Vec<&str> = tag.split('-').collect();
    if parts.contains(&"hant") {
        None
    } else if parts.contains(&"hans") || parts.len() == 1 || parts.iter().any(|p| matches!(*p, "cn" | "sg")) {
        Some(Lang::ZH_CN)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_english_first_with_unique_codes_and_consistent_metadata() {
        let codes: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
        assert_eq!(codes, ["en", "ru", "zh-CN", "de", "fr", "pt-BR", "es", "cs", "pl", "hu", "ja"]);
        for (i, info) in LANGUAGES.iter().enumerate() {
            assert!(!info.name.is_empty(), "{}", info.code);
            assert!(!info.english_name.is_empty(), "{}", info.code);
            assert!((1..=3).contains(&info.plural_forms), "{}", info.code);
            // English is the built-in source language: no catalog file, and the
            // only entry that does not claim complete menus. Every other
            // language ships a catalog and claims completeness.
            assert_eq!(info.source.is_empty(), i == 0, "{}", info.code);
            assert_eq!(info.complete_menus, i != 0, "{}", info.code);
            // Only the two CJK languages need a system font.
            assert_eq!(info.script.is_some(), matches!(info.code, "zh-CN" | "ja"), "{}", info.code);
        }
        assert_eq!(Script::ALL, [Script::Chinese, Script::Japanese]);
    }

    #[test]
    fn constants_all_and_index_agree_with_the_registry() {
        let constants = [Lang::EN, Lang::RU, Lang::ZH_CN, Lang::DE, Lang::FR, Lang::PT_BR, Lang::ES, Lang::CS, Lang::PL, Lang::HU, Lang::JA];
        let all: Vec<Lang> = Lang::all().collect();
        assert_eq!(all, constants);
        for (i, lang) in constants.iter().enumerate() {
            assert_eq!(lang.index(), i);
            assert_eq!(lang.code(), LANGUAGES[i].code);
            assert_eq!(format!("{lang:?}"), format!("Lang({})", lang.code()));
        }
        assert_eq!(Lang::EN, Lang::from_code("en").unwrap());
        assert_ne!(Lang::EN, Lang::RU);
    }

    #[test]
    fn from_code_is_exact_but_case_insensitive() {
        assert_eq!(Lang::from_code("PT-br"), Some(Lang::PT_BR));
        assert_eq!(Lang::from_code("ZH-cn"), Some(Lang::ZH_CN));
        assert_eq!(Lang::from_code("JA"), Some(Lang::JA));
        // Exact codes only: a bare language prefix, surrounding whitespace,
        // an unknown code and the empty string do not resolve here (prefix
        // resolution is `lang_from_tag`'s job).
        assert_eq!(Lang::from_code("pt"), None);
        assert_eq!(Lang::from_code("zh"), None);
        assert_eq!(Lang::from_code(" en"), None);
        assert_eq!(Lang::from_code("en "), None);
        assert_eq!(Lang::from_code("xx"), None);
        assert_eq!(Lang::from_code(""), None);
        assert_eq!(Lang::from_code("auto"), None);
    }

    #[test]
    fn accessors_report_script_font_and_names() {
        assert_eq!(Lang::ZH_CN.script(), Some(Script::Chinese));
        assert_eq!(Lang::JA.script(), Some(Script::Japanese));
        assert_eq!(Lang::RU.script(), None);
        assert!(Lang::ZH_CN.needs_cjk_font());
        assert!(Lang::JA.needs_cjk_font());
        assert!(!Lang::EN.needs_cjk_font());
        assert!(!Lang::PT_BR.needs_cjk_font());
        assert!(!Lang::EN.complete_menus());
        assert!(Lang::RU.complete_menus());
        assert_eq!(Lang::PT_BR.name(), "Português (Brasil)");
        assert_eq!(Lang::PT_BR.english_name(), "Portuguese (Brazil)");
        assert_eq!(Lang::JA.english_name(), "Japanese");
    }

    #[test]
    fn candidates_go_most_specific_first_and_strip_encoding_and_modifier() {
        assert_eq!(candidates("ru_RU.UTF-8"), ["ru-ru", "ru"]);
        assert_eq!(candidates("zh-Hans-CN"), ["zh-hans-cn", "zh-hans", "zh"]);
        assert_eq!(candidates("de_DE@euro"), ["de-de", "de"]);
        assert_eq!(candidates("EN"), ["en"]);
        // Empty parts from leading, trailing or doubled separators are dropped.
        assert_eq!(candidates("-ru--RU-"), ["ru-ru", "ru"]);
        assert_eq!(candidates(""), Vec::<String>::new());
        assert_eq!(candidates("---"), Vec::<String>::new());
        assert_eq!(candidates(".UTF-8"), Vec::<String>::new());
        assert_eq!(candidates("@euro"), Vec::<String>::new());
    }

    #[test]
    fn lang_from_tag_covers_portuguese_and_chinese_edges() {
        // Any Portuguese tag resolves to the one Portuguese offered.
        assert_eq!(lang_from_tag("pt-PT"), Some(Lang::PT_BR));
        assert_eq!(lang_from_tag("pt_AO.UTF-8"), Some(Lang::PT_BR));
        // A region that does not write Simplified, with no script given,
        // does not resolve; an explicit Traditional script wins even when
        // a Simplified one is also present.
        assert_eq!(lang_from_tag("zh-MY"), None);
        assert_eq!(lang_from_tag("zh-Hant-Hans"), None);
        assert_eq!(lang_from_tag("zh-Hans-TW"), Some(Lang::ZH_CN));
        // Extra subtags after a supported language still resolve, and the
        // C/POSIX spellings survive encoding and modifier suffixes.
        assert_eq!(lang_from_tag("de-DE-u-co-phonebk"), Some(Lang::DE));
        assert_eq!(lang_from_tag("C.UTF-8@euro"), Some(Lang::EN));
        assert_eq!(lang_from_tag("posix"), Some(Lang::EN));
        assert_eq!(lang_from_tag("---"), None);
    }

    #[test]
    fn surrounding_whitespace_or_a_bom_does_not_hide_a_tag_or_preference() {
        // A hand-written list puts a space after the colon
        // (`XIRI_LAUNCHER_LOCALE="xx: de-DE"`), and a settings file edited in a
        // Windows editor can carry a BOM: neither may drop the language to English.
        assert_eq!(candidates(" de-DE "), ["de-de", "de"]);
        assert_eq!(lang_from_tag(" de-DE "), Some(Lang::DE));
        assert_eq!(lang_from_tag("\tpt_BR.UTF-8\n"), Some(Lang::PT_BR));
        assert_eq!(lang_from_tag("\u{feff}zh-Hans-CN"), Some(Lang::ZH_CN));
        assert_eq!(lang_from_tag(" C.UTF-8 "), Some(Lang::EN));
        // Unit tests pin the system language to English, so a preference that
        // resolves to anything else proves it was read, not fallen back from.
        assert_eq!(Lang::from_pref(" de "), Lang::DE);
        assert_eq!(Lang::from_pref("\u{feff}pt-BR"), Lang::PT_BR);
        assert_eq!(Lang::from_pref(" auto "), Lang::EN);
        // Whitespace inside the tag is not a separator: these match nothing.
        assert_eq!(lang_from_tag("de DE"), None);
        assert_eq!(lang_from_tag("de -DE"), None);
        assert_eq!(Lang::from_pref("pt -BR"), Lang::EN);
        assert_eq!(lang_from_tag("   "), None);
    }

    #[test]
    fn simple_plural_rules_hit_their_boundaries() {
        assert_eq!(plural_one_other(0), 1);
        assert_eq!(plural_one_other(1), 0);
        assert_eq!(plural_one_other(2), 1);
        assert_eq!(plural_one_other(u64::MAX), 1);
        // French counts 0 as singular.
        assert_eq!(plural_zero_one(0), 0);
        assert_eq!(plural_zero_one(1), 0);
        assert_eq!(plural_zero_one(2), 1);
        assert_eq!(plural_zero_one(u64::MAX), 1);
        for n in [0, 1, 2, 100, u64::MAX] {
            assert_eq!(plural_none(n), 0);
        }
    }

    #[test]
    fn every_language_plural_index_stays_within_its_forms() {
        for info in &LANGUAGES {
            for n in [0, 1, 2, 3, 4, 5, 11, 12, 14, 21, 22, 25, 100, 101, 111, 112, 121, 122, u64::MAX] {
                assert!((info.plural)(n) < info.plural_forms, "{} plural({n}) = {} with {} forms", info.code, (info.plural)(n), info.plural_forms);
            }
        }
    }

    #[test]
    fn catalog_is_parsed_once_and_cached_per_language() {
        assert!(std::ptr::eq(Lang::RU.catalog(), Lang::RU.catalog()));
        assert!(!std::ptr::eq(Lang::RU.catalog(), Lang::DE.catalog()));
        assert!(std::ptr::eq(Lang::EN.catalog(), Lang::EN.catalog()));
    }
}

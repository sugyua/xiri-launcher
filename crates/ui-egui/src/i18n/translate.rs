//! Looking strings up in the language the UI is drawn in.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::lang::{LANGUAGES, Lang};

/// Index into [`LANGUAGES`] of the language the UI is drawn in this frame.
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Set the UI language for drawing (the shell calls this once per frame from the preference), so
/// widgets can translate without every call site carrying a language around.
pub fn set_current(lang: Lang) {
    CURRENT.store(lang.index(), Ordering::Relaxed);
}

/// The language the UI is drawn in.
pub fn current() -> Lang {
    LANGUAGES.get(CURRENT.load(Ordering::Relaxed)).map_or(Lang::EN, Lang)
}

/// Does `lang` have a catalog entry for this plain string? (English never does: it is the source.)
pub fn has(lang: Lang, s: &str) -> bool {
    lang.catalog().plain(s).is_some()
}

/// Translate an English UI string into the current language ([`tr`] with [`current`]).
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// Translate an English UI string; unknown strings come back unchanged.
pub fn tr(lang: Lang, s: &str) -> &str {
    lang.catalog().plain(s).unwrap_or(s)
}

/// Like [`tr`], for an English string that needs a disambiguating `context`.
pub fn tr_ctx<'a>(lang: Lang, context: &str, s: &'a str) -> &'a str {
    lang.catalog().contextual(context, s).unwrap_or_else(|| tr(lang, s))
}

/// A string keyed by its command id, falling back to the translation of the English `label`.
pub fn tr_id<'a>(lang: Lang, id: &str, label: &'a str) -> &'a str {
    lang.catalog().id(id).unwrap_or_else(|| tr(lang, label))
}

/// [`tr_id`] in the current language.
pub fn t_id<'a>(id: &str, label: &'a str) -> &'a str {
    tr_id(current(), id, label)
}

/// Fill `{name}` placeholders. Unknown placeholders are left as written.
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in args {
        out = out.replacen(&format!("{{{k}}}"), v, 1);
    }
    out
}

/// A plural-aware string: `one`/`other` are the English forms (with `{n}` where the count goes),
/// and together (`one|other`) the key of the language's `@plural` row, which holds as many forms
/// as the language has. Without a row, English: `one` for 1, `other` for everything else.
pub fn trn(lang: Lang, n: u64, one: &str, other: &str) -> String {
    let idx = (lang.0.plural)(n);
    let english = if n == 1 { one } else { other };
    let text = lang.catalog().plural(&format!("{one}|{other}"), idx).unwrap_or(english);
    fmt(text, &[("n", &n.to_string())])
}

/// [`trn`] in the current language.
pub fn tn(n: u64, one: &str, other: &str) -> String {
    trn(current(), n, one, other)
}

/// Translate a status or error message for display (see the module docs). Unknown messages, and
/// the parts of a message a template's placeholders stand for (names, versions, reasons), stay
/// as they are.
pub fn message(lang: Lang, s: &str) -> String {
    lang.catalog().message(s).unwrap_or_else(|| s.to_string())
}

/// [`message`] in the current language, remembering the last answer: the status bar asks for the
/// same message every frame.
pub fn msg(s: &str) -> String {
    static LAST: std::sync::Mutex<Option<(&'static str, String, String)>> = std::sync::Mutex::new(None);
    let lang = current();
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((code, src, out)) = last.as_ref()
        && *code == lang.code()
        && src == s
    {
        return out.clone();
    }
    let out = message(lang, s);
    *last = Some((lang.code(), s.to_string(), out.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::{fmt, has, message, tr, tr_ctx, tr_id, trn};
    use crate::i18n::Lang;

    #[test]
    fn fmt_fills_every_occurrence_and_leaves_unknown_placeholders() {
        assert_eq!(fmt("{name} and {name}", &[("name", "Xiri")]), "Xiri and Xiri");
        assert_eq!(fmt("{a} {missing}", &[("a", "1")]), "1 {missing}");
        assert_eq!(fmt("no placeholders", &[]), "no placeholders");
        assert_eq!(fmt("", &[("a", "1")]), "");
        // A placeholder without its closing brace is plain text, not a fill.
        assert_eq!(fmt("{a", &[("a", "1")]), "{a");
    }

    #[test]
    fn fmt_applies_arguments_in_order() {
        // A value that itself spells a later placeholder is filled by that later argument...
        assert_eq!(fmt("{a}", &[("a", "{b}"), ("b", "done")]), "done");
        // ...but not by an earlier one, which has already had its pass.
        assert_eq!(fmt("{a}", &[("b", "done"), ("a", "{b}")]), "{b}");
        // A repeated name: the first pass replaces every occurrence.
        assert_eq!(fmt("{a}", &[("a", "first"), ("a", "second")]), "first");
    }

    #[test]
    fn unknown_strings_come_back_unchanged_in_every_lookup() {
        let nonsense = "Zqxjkvb never translated";
        assert_eq!(tr(Lang::EN, nonsense), nonsense);
        assert_eq!(tr(Lang::PT_BR, nonsense), nonsense);
        assert_eq!(tr_ctx(Lang::PT_BR, "no-such-context", nonsense), nonsense);
        assert_eq!(tr_id(Lang::PT_BR, "no.such.id", nonsense), nonsense);
        assert_eq!(message(Lang::PT_BR, nonsense), nonsense);
        // English is the source language: it never has a catalog entry.
        assert!(!has(Lang::EN, nonsense));
        assert!(!has(Lang::PT_BR, nonsense));
    }

    #[test]
    fn plural_without_a_catalog_row_uses_english_one_and_other() {
        let one = "{n} zqxjkvb";
        let other = "{n} zqxjkvbs";
        assert_eq!(trn(Lang::EN, 1, one, other), "1 zqxjkvb");
        assert_eq!(trn(Lang::EN, 0, one, other), "0 zqxjkvbs");
        assert_eq!(trn(Lang::EN, 2, one, other), "2 zqxjkvbs");
        // No @plural row for this key in Portuguese either: same English fallback.
        assert_eq!(trn(Lang::PT_BR, 1, one, other), "1 zqxjkvb");
        assert_eq!(trn(Lang::PT_BR, 3, one, other), "3 zqxjkvbs");
    }
}

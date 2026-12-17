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
        out = out.replace(&format!("{{{k}}}"), v);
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
    #[test]
    fn plain_lookup_hits_the_catalog_and_has_only_counts_plain_rows() {
        assert_eq!(tr(Lang::PT_BR, "Settings"), "Configurações");
        // English is the source: even a string every catalog has stays as written.
        assert_eq!(tr(Lang::EN, "Settings"), "Settings");
        assert!(has(Lang::PT_BR, "Settings"));
        assert!(!has(Lang::EN, "Settings"));
        // "Jan" exists only under the `month` context and "app.open" only as an
        // `@id` row: neither is a plain row, so `has`/`tr` do not see them.
        assert!(!has(Lang::PT_BR, "Jan"));
        assert!(!has(Lang::PT_BR, "app.open"));
        assert_eq!(tr(Lang::PT_BR, "Jan"), "Jan");
    }

    #[test]
    fn context_lookup_wins_then_falls_back_to_the_plain_row() {
        assert_eq!(tr_ctx(Lang::PT_BR, "month", "Jan"), "jan.");
        // No row under this context: the plain translation answers instead of
        // the English source.
        assert_eq!(tr_ctx(Lang::PT_BR, "no-such-context", "Settings"), "Configurações");
        // A real context that simply has no row for this string falls back the same way.
        assert_eq!(tr_ctx(Lang::PT_BR, "photocraft", "Settings"), "Configurações");
        assert_eq!(tr_ctx(Lang::EN, "month", "Jan"), "Jan");
    }

    #[test]
    fn id_lookup_wins_over_the_label_then_falls_back_to_its_translation() {
        // The id row answers, not the (different) label that was passed in.
        assert_eq!(tr_id(Lang::PT_BR, "app.open", "Install"), "Abrir");
        // Unknown id: the label's own translation is the fallback...
        assert_eq!(tr_id(Lang::PT_BR, "no.such.id", "Install"), "Instalar");
        // ...and an untranslated label comes back as written.
        assert_eq!(tr_id(Lang::PT_BR, "no.such.id", "Zqxjkvb"), "Zqxjkvb");
        assert_eq!(tr_id(Lang::EN, "app.open", "Open"), "Open");
    }

    #[test]
    fn plural_with_a_catalog_row_uses_the_language_rule_and_fills_n() {
        assert_eq!(trn(Lang::PT_BR, 1, "{n} app", "{n} apps"), "1 aplicativo");
        assert_eq!(trn(Lang::PT_BR, 0, "{n} app", "{n} apps"), "0 aplicativos");
        assert_eq!(trn(Lang::PT_BR, 2, "{n} app", "{n} apps"), "2 aplicativos");
        // French counts 0 as singular, unlike the English fallback.
        assert_eq!(trn(Lang::FR, 0, "{n} app", "{n} apps"), "0 application");
        assert_eq!(trn(Lang::FR, 1, "{n} app", "{n} apps"), "1 application");
        assert_eq!(trn(Lang::FR, 2, "{n} app", "{n} apps"), "2 applications");
        // Russian has three forms; 11 is `many` even though 21 is `one`.
        assert_eq!(trn(Lang::RU, 1, "{n} app", "{n} apps"), "1 приложение");
        assert_eq!(trn(Lang::RU, 3, "{n} app", "{n} apps"), "3 приложения");
        assert_eq!(trn(Lang::RU, 11, "{n} app", "{n} apps"), "11 приложений");
        assert_eq!(trn(Lang::RU, 21, "{n} app", "{n} apps"), "21 приложение");
        // A key whose English one/other forms are identical still resolves its row.
        assert_eq!(trn(Lang::PT_BR, 1, "{n} min ago", "{n} min ago"), "há 1 min");
        assert_eq!(trn(Lang::PT_BR, 5, "{n} min ago", "{n} min ago"), "há 5 min");
    }

    #[test]
    fn message_translates_exact_rows_and_carries_template_parts_over() {
        assert_eq!(message(Lang::PT_BR, "Download cancelled"), "Download cancelado");
        assert_eq!(message(Lang::PT_BR, "Couldn't open PhotoCraft: no such file"), "Não foi possível abrir PhotoCraft: no such file");
        assert_eq!(message(Lang::PT_BR, "PhotoCraft updated to 0.5.0"), "PhotoCraft atualizado para 0.5.0");
        // English messages stay exactly as the control channel wrote them.
        assert_eq!(message(Lang::EN, "Download cancelled"), "Download cancelled");
    }

    #[test]
    fn fmt_leaves_the_outer_braces_of_a_nested_placeholder() {
        assert_eq!(fmt("{{a}}", &[("a", "x")]), "{x}");
        assert_eq!(fmt("{a}{a}", &[("a", "ç")]), "çç");
        assert_eq!(fmt("{a} } {", &[("a", "x")]), "x } {");
    }
}

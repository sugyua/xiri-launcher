//! TSV catalog parsing for UI localisation.
//!
//! Format (one entry per line):
//!   context<TAB>source<TAB>translation
//! - Empty context = plain UI string (`tl!`, `t`).
//! - `@id` context = keyed by command id (`tr_id`).
//! - `@plural` context = plural forms: the English `one|other` key, and the language's forms
//!   separated by `|` (one form for a language whose nouns don't inflect for number, up to
//!   three: `one|few|many` for Russian, Ukrainian and Polish).
//! - `@msg` context = a status/error message, or a template whose `{placeholders}` match any text
//!   (`message`, `msg`).
//! - Any other context = disambiguation for `tr_ctx`.
//!
//! Escapes in source/translation: `\t` `\n` `\\` (parsed once at load time).
//! Placeholders `{name}` must appear in both source and translation.
//! A trailing `…` (U+2026) in source must be preserved in translation.

use std::collections::HashMap;

/// A parsed translation catalog for one language.
#[derive(Debug, Default)]
pub struct Catalog {
    /// Plain strings: English -> translation.
    plain: HashMap<String, String>,
    /// Contextual strings: context -> (English -> translation).
    contextual: HashMap<String, HashMap<String, String>>,
    /// Command-id keyed strings: id -> translation.
    by_id: HashMap<String, String>,
    /// Plural forms: English "one|other" -> the language's forms.
    plural: HashMap<String, Vec<String>>,
    /// Messages: English message or template -> translation.
    messages: HashMap<String, String>,
    /// The `@msg` rows with placeholders, matched against messages that have no exact row.
    templates: Vec<Template>,
}

/// An `@msg` template, split into its literal text and placeholders.
#[derive(Debug)]
struct Template {
    /// Literal text around the placeholders: always one more than `names`.
    literals: Vec<String>,
    names: Vec<String>,
    translation: String,
}

impl Template {
    fn new(source: &str, translation: String) -> Option<Self> {
        let mut literals = Vec::new();
        let mut names = Vec::new();
        let mut rest = source;
        while let Some(open) = rest.find('{') {
            let close = open + rest.get(open..)?.find('}')?;
            literals.push(rest.get(..open)?.to_string());
            names.push(rest.get(open + 1..close)?.to_string());
            rest = rest.get(close + 1..)?;
        }
        literals.push(rest.to_string());
        // Two placeholders in a row can't be told apart.
        if names.is_empty() || literals.iter().skip(1).rev().skip(1).any(String::is_empty) {
            return None;
        }
        Some(Self { literals, names, translation })
    }

    /// The length of the template's literal text: the more of a message a template spells out,
    /// the better it fits.
    fn specificity(&self) -> usize {
        self.literals.iter().map(String::len).sum()
    }

    /// The translation with this message's placeholder values filled in, if `s` fits the template.
    /// Each placeholder matches at least one character; between two literals it takes the
    /// shortest text that fits, the last one takes everything up to the final literal.
    fn apply(&self, s: &str) -> Option<String> {
        let (first, between) = self.literals.split_first()?;
        let mut rest = s.strip_prefix(first.as_str())?;
        let mut values = Vec::with_capacity(self.names.len());
        for (i, literal) in between.iter().enumerate() {
            let value = if i + 1 == between.len() {
                let value = rest.strip_suffix(literal.as_str())?;
                rest = "";
                value
            } else {
                // Skip one character, so the value isn't empty.
                let skip = rest.chars().next()?.len_utf8();
                let at = skip + rest.get(skip..)?.find(literal.as_str())?;
                let value = rest.get(..at)?;
                rest = rest.get(at + literal.len()..)?;
                value
            };
            if value.is_empty() {
                return None;
            }
            values.push(value);
        }
        let args: Vec<(&str, &str)> = self.names.iter().map(String::as_str).zip(values).collect();
        Some(super::translate::fmt(&self.translation, &args))
    }
}

impl Catalog {
    /// Parse a catalog from TSV content. Malformed rows are logged and skipped.
    pub fn parse(source: &str) -> Self {
        let mut cat = Catalog::default();
        for (line_no, line) in source.lines().enumerate() {
            let line_no = line_no + 1;
            // Only the end: a plain row starts with its (empty) context and a TAB.
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            let [context, source_text, translation] = parts.as_slice() else {
                log::warn!("i18n catalog: line {line_no}: expected 3 tab-separated fields, got {}", parts.len());
                continue;
            };
            let (context, source_text, translation) = (unescape(context), unescape(source_text), unescape(translation));
            let duplicate = match context.as_str() {
                "" => cat.plain.insert(source_text.clone(), translation).is_some(),
                "@id" => cat.by_id.insert(source_text.clone(), translation).is_some(),
                "@plural" => {
                    let forms: Vec<String> = translation.split('|').map(str::to_string).collect();
                    if forms.len() > 3 {
                        log::warn!("i18n catalog: line {line_no}: @plural expects 1 to 3 forms separated by '|', got {}", forms.len());
                        continue;
                    }
                    cat.plural.insert(source_text.clone(), forms).is_some()
                }
                "@msg" => {
                    if source_text.contains('{') {
                        match Template::new(&source_text, translation.clone()) {
                            Some(t) => cat.templates.push(t),
                            None => log::warn!("i18n catalog: line {line_no}: @msg template can't be matched: {source_text:?}"),
                        }
                    }
                    cat.messages.insert(source_text.clone(), translation).is_some()
                }
                _ => cat.contextual.entry(context.clone()).or_default().insert(source_text.clone(), translation).is_some(),
            };
            if duplicate {
                log::warn!("i18n catalog: line {line_no}: duplicate key {context:?} {source_text:?}");
            }
        }
        // The most specific template first.
        cat.templates.sort_by_key(|t| std::cmp::Reverse(t.specificity()));
        cat
    }

    /// Look up a plain string.
    pub fn plain(&self, s: &str) -> Option<&str> {
        self.plain.get(s).map(String::as_str)
    }

    /// Look up a contextual string.
    pub fn contextual(&self, context: &str, s: &str) -> Option<&str> {
        self.contextual.get(context)?.get(s).map(String::as_str)
    }

    /// Look up a command-id keyed string.
    pub fn id(&self, id: &str) -> Option<&str> {
        self.by_id.get(id).map(String::as_str)
    }

    /// Look up plural forms for an English "one|other" key; the form at `index` (0 = one).
    /// A row with fewer forms than the language's rule uses its last form for the rest.
    pub fn plural(&self, key: &str, index: usize) -> Option<&str> {
        let forms = self.plural.get(key)?;
        forms.get(index).or_else(|| forms.last()).map(String::as_str)
    }

    /// Translate a message: an exact `@msg` row, else the most specific template it fits.
    pub fn message(&self, s: &str) -> Option<String> {
        if let Some(t) = self.messages.get(s) {
            return Some(t.clone());
        }
        self.templates.iter().find_map(|t| t.apply(s))
    }
}

/// Unescape `\t`, `\n`, `\\` in a TSV field.
pub(super) fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_routes_each_context_to_its_own_lookup() {
        let cat = Catalog::parse(
            "\tOpen\tAbrir\n\
             menu\tOpen\tAbrir (menu)\n\
             dialog\tOpen\tAbrir (diálogo)\n\
             @id\tcmd.open\tAbrir…\n\
             @msg\tOpened\tAberto\n",
        );
        assert_eq!(cat.plain("Open"), Some("Abrir"));
        // The same English word keeps a separate translation per context, and a context
        // never leaks into the plain lookup (or the other way round).
        assert_eq!(cat.contextual("menu", "Open"), Some("Abrir (menu)"));
        assert_eq!(cat.contextual("dialog", "Open"), Some("Abrir (diálogo)"));
        assert_eq!(cat.contextual("menu", "Close"), None);
        assert_eq!(cat.contextual("unknown", "Open"), None);
        assert_eq!(cat.id("cmd.open"), Some("Abrir…"));
        assert_eq!(cat.id("cmd.close"), None);
        assert_eq!(cat.message("Opened"), Some("Aberto".to_string()));
        assert_eq!(cat.plain("Close"), None);
        assert_eq!(cat.message("Closed"), None);
    }

    #[test]
    fn parse_skips_comments_blanks_and_malformed_rows() {
        let cat = Catalog::parse(
            "# a comment\n\
             \n\
             \tOnly two fields\n\
             \tToo\tmany\tfields\n\
             no tabs at all\n\
             \tKept\tMantido   \n",
        );
        // A malformed row is skipped, not fatal: the rows around it still load, and the
        // trailing whitespace of a row is trimmed rather than kept in the translation.
        assert_eq!(cat.plain("Kept"), Some("Mantido"));
        assert_eq!(cat.plain("Only two fields"), None);
        assert_eq!(cat.plain("Too"), None);
        // An empty catalog (the built-in English) answers every lookup with `None`.
        let empty = Catalog::parse("");
        assert_eq!(empty.plain("Open"), None);
        assert_eq!(empty.plural("one|other", 0), None);
        assert_eq!(empty.message("Opened"), None);
    }

    #[test]
    fn parse_unescapes_fields_and_keeps_unknown_escapes_literal() {
        let cat = Catalog::parse("\tLine one\\nLine two\tLinha um\\nLinha dois\n\tTab\\there\tTab\\taqui\n\tBack\\\\slash\tBarra\\\\invertida\n");
        assert_eq!(cat.plain("Line one\nLine two"), Some("Linha um\nLinha dois"));
        assert_eq!(cat.plain("Tab\there"), Some("Tab\taqui"));
        assert_eq!(cat.plain("Back\\slash"), Some("Barra\\invertida"));
        // Only `\t`, `\n` and `\\` are escapes: anything else, and a trailing backslash,
        // survives as written instead of eating the next character.
        assert_eq!(unescape(r"keep \q and \"), r"keep \q and \");
        assert_eq!(unescape(""), "");
    }

    #[test]
    fn a_duplicate_key_keeps_the_last_row() {
        let cat = Catalog::parse("\tOpen\tPrimeiro\n\tOpen\tSegundo\n");
        assert_eq!(cat.plain("Open"), Some("Segundo"));
    }

    #[test]
    fn plural_rows_hold_one_to_three_forms_and_clamp_the_index() {
        let cat = Catalog::parse(
            "@plural\t{n} app|{n} apps\t{n} app|{n} apps|{n} de apps\n\
             @plural\t{n} thing|{n} things\t{n} coisa\n\
             @plural\t{n} bad|{n} bads\ta|b|c|d\n",
        );
        assert_eq!(cat.plural("{n} app|{n} apps", 0), Some("{n} app"));
        assert_eq!(cat.plural("{n} app|{n} apps", 1), Some("{n} apps"));
        assert_eq!(cat.plural("{n} app|{n} apps", 2), Some("{n} de apps"));
        // A row with fewer forms than the language's rule reuses its last form, so a
        // one-form catalog answers every count instead of falling back to English.
        assert_eq!(cat.plural("{n} thing|{n} things", 0), Some("{n} coisa"));
        assert_eq!(cat.plural("{n} thing|{n} things", 2), Some("{n} coisa"));
        // More than three forms is malformed: the row is skipped whole.
        assert_eq!(cat.plural("{n} bad|{n} bads", 0), None);
        assert_eq!(cat.plural("{n} missing|{n} missings", 1), None);
    }

    #[test]
    fn message_templates_carry_their_values_into_the_translation() {
        let cat = Catalog::parse("@msg\tCouldn't open {name}: {e}\tNão foi possível abrir {name}: {e}\n");
        assert_eq!(cat.message("Couldn't open save.dat: permission denied"), Some("Não foi possível abrir save.dat: permission denied".to_string()));
        // A message that does not fit the template's literal text is not translated.
        assert_eq!(cat.message("Couldn't close save.dat: permission denied"), None);
        // Each placeholder matches at least one character.
        assert_eq!(cat.message("Couldn't open : permission denied"), None);
        assert_eq!(cat.message("Couldn't open save.dat: "), None);
    }

    #[test]
    fn message_prefers_an_exact_row_then_the_most_specific_template() {
        let cat = Catalog::parse(
            "@msg\tCouldn't open {name}\tNão abriu {name}\n\
             @msg\tCouldn't open {name}: {e}\tNão abriu {name} ({e})\n\
             @msg\tCouldn't open save.dat: locked\tO save está travado\n",
        );
        // The exact row wins over both templates it also fits.
        assert_eq!(cat.message("Couldn't open save.dat: locked"), Some("O save está travado".to_string()));
        // Otherwise the template spelling out more of the message wins, even though the
        // shorter one is listed first and would also match (swallowing ": locked").
        assert_eq!(cat.message("Couldn't open save.dat: locked by hand"), Some("Não abriu save.dat (locked by hand)".to_string()));
        assert_eq!(cat.message("Couldn't open save.dat"), Some("Não abriu save.dat".to_string()));
    }

    #[test]
    fn a_template_placeholder_takes_the_shortest_text_that_fits() {
        let cat = Catalog::parse("@msg\t{name} and {other} end\t{other} e {name} fim\n");
        // The first placeholder stops at the first " and "; the last takes the rest up
        // to the final literal, " and " included.
        assert_eq!(cat.message("ana and bia and caio end"), Some("bia and caio e ana fim".to_string()));
    }

    #[test]
    fn unmatchable_templates_stay_exact_rows_only() {
        // Adjacent placeholders can't be told apart, and an unclosed one never closes:
        // neither becomes a template, but both rows still match their literal text.
        let cat = Catalog::parse("@msg\t{a}{b} done\t{a}{b} feito\n@msg\tOpen {name\tAbrir {name\n");
        assert_eq!(cat.message("{a}{b} done"), Some("{a}{b} feito".to_string()));
        assert_eq!(cat.message("xy done"), None);
        assert_eq!(cat.message("Open {name"), Some("Abrir {name".to_string()));
        assert_eq!(cat.message("Open save.dat"), None);
    }
}

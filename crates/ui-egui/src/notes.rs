//! Release notes: GitHub's generated Markdown, shown readably without a Markdown engine.

use egui::{RichText, Ui};

use crate::theme::Tokens;

/// One line of notes, classified.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line<'a> {
    Heading(&'a str),
    /// A bullet: its text, and the pull request link GitHub appends (`… in https://…/pull/12`).
    Bullet(&'a str, Option<&'a str>),
    Text(&'a str),
    Blank,
}

pub(crate) fn classify(line: &str) -> Line<'_> {
    let l = line.trim();
    if l.is_empty() {
        return Line::Blank;
    }
    if let Some(h) = l.strip_prefix('#') {
        return Line::Heading(h.trim_start_matches('#').trim());
    }
    if let Some(b) = l.strip_prefix("* ").or_else(|| l.strip_prefix("- ")) {
        if let Some((text, url)) = b.rsplit_once(" in https://")
            && !url.contains(' ')
        {
            let start = b.len() - url.len() - "https://".len();
            return Line::Bullet(text, b.get(start..));
        }
        return Line::Bullet(b, None);
    }
    Line::Text(l)
}

/// How many changes show before the rest folds away.
const SHOWN: usize = 6;

pub(crate) fn show(ui: &mut Ui, notes: &str) {
    show_scaled(ui, notes, 1.0);
}

/// The notes at `scale` times their usual size (the notes dialog's own zoom).
pub(crate) fn show_scaled(ui: &mut Ui, notes: &str, scale: f32) {
    ui.scope(|ui| {
        for font in ui.style_mut().text_styles.values_mut() {
            font.size *= scale;
        }
        show_lines(ui, notes, scale);
    });
}

/// The notes, short: the first few changes in full, the rest behind "Show N more changes", and the
/// link to the full changelog always in view.
fn show_lines(ui: &mut Ui, notes: &str, scale: f32) {
    let t = Tokens::get(ui.ctx());
    if notes.trim().is_empty() {
        ui.label(RichText::new(tl!("No notes were published with this release.")).color(t.muted));
        return;
    }
    let (changelog, lines): (Vec<Line<'_>>, Vec<Line<'_>>) = notes.lines().map(classify).partition(|l| full_changelog(l).is_some());
    let bullets = lines.iter().filter(|l| matches!(l, Line::Bullet(..))).count();
    let (head, rest) = lines.split_at(fold_at(&lines).unwrap_or(lines.len()));
    for line in head {
        draw(ui, line, &t, scale);
    }
    if !rest.is_empty() {
        let label = crate::i18n::fmt(tl!("Show {n} more changes"), &[("n", &bullets.saturating_sub(SHOWN).to_string())]);
        egui::CollapsingHeader::new(label).id_salt(ui.id().with(("more-notes", notes.len()))).show(ui, |ui| {
            for line in rest {
                draw(ui, line, &t, scale);
            }
        });
    }
    for line in &changelog {
        if let Some(url) = full_changelog(line) {
            ui.add_space(6.0);
            ui.hyperlink_to(tl!("Full changelog"), url);
        }
    }
}

/// Where a long list folds: just before its (SHOWN + 1)th change. A short list is shown whole.
fn fold_at(lines: &[Line<'_>]) -> Option<usize> {
    let bullets = lines.iter().filter(|l| matches!(l, Line::Bullet(..))).count();
    if bullets <= SHOWN + 1 {
        return None;
    }
    lines.iter().enumerate().filter(|(_, l)| matches!(l, Line::Bullet(..))).nth(SHOWN).map(|(i, _)| i)
}

/// The address on a "**Full Changelog**: …" line, when it is a safe web link.
fn full_changelog<'a>(line: &Line<'a>) -> Option<&'a str> {
    let Line::Text(text) = line else { return None };
    text.strip_prefix("**Full Changelog**: ").map(str::trim).filter(|url| xiri_launcher_core::release::safe_web_link(url))
}

fn draw(ui: &mut Ui, line: &Line<'_>, t: &Tokens, scale: f32) {
    match line {
        Line::Heading(h) => {
            ui.add_space(6.0);
            ui.label(crate::widgets::heading(h, 16.0 * scale, t.ink_strong));
        }
        Line::Bullet(text, link) => {
            // The author's handle is noise in a list of what changed.
            let text = text.rsplit_once(" by @").map_or(*text, |(change, _)| change);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new("•").color(t.faint));
                ui.label(RichText::new(text).color(t.ink));
                if let Some(url) = link.filter(|u| xiri_launcher_core::release::safe_web_link(u)) {
                    let short = url.rsplit('/').next().map_or_else(|| tl!("link").to_string(), |n| format!("#{n}"));
                    ui.hyperlink_to(RichText::new(short).size(12.0 * scale), url);
                }
            });
        }
        Line::Text(text) => {
            ui.label(RichText::new(*text).color(t.muted));
        }
        Line::Blank => {
            ui.add_space(2.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_githubs_generated_notes() {
        assert_eq!(classify("## What's Changed"), Line::Heading("What's Changed"));
        assert_eq!(
            classify("* Add the Patch tool (#213) by @a in https://github.com/storytold/photocraft/pull/381"),
            Line::Bullet("Add the Patch tool (#213) by @a", Some("https://github.com/storytold/photocraft/pull/381"))
        );
        assert_eq!(classify("- plain bullet"), Line::Bullet("plain bullet", None));
        assert_eq!(classify("   "), Line::Blank);
        assert_eq!(classify("hello"), Line::Text("hello"));
    }

    #[test]
    fn a_long_list_folds_after_six_changes_and_a_short_one_does_not() {
        let many: Vec<Line> = std::iter::once(Line::Heading("What's Changed")).chain((0..10).map(|_| Line::Bullet("change", None))).collect();
        // The heading, then six bullets: the seventh bullet (index 7) is the first one folded.
        assert_eq!(fold_at(&many), Some(7));
        let few: Vec<Line> = (0..7).map(|_| Line::Bullet("change", None)).collect();
        assert_eq!(fold_at(&few), None);
        assert_eq!(fold_at(&[]), None);
    }

    #[test]
    fn classify_trims_and_needs_the_bullet_marker() {
        assert_eq!(classify("  ###  Deep heading  "), Line::Heading("Deep heading"));
        // No space is needed after the hashes, and an empty heading stays a heading.
        assert_eq!(classify("#tag"), Line::Heading("tag"));
        assert_eq!(classify("##"), Line::Heading(""));
        assert_eq!(classify("  - padded bullet  "), Line::Bullet("padded bullet", None));
        // Without the space the marker is just text, and a lone dash is not a bullet either.
        assert_eq!(classify("*no space"), Line::Text("*no space"));
        assert_eq!(classify("- "), Line::Text("-"));
    }

    #[test]
    fn a_bullet_link_must_be_the_last_thing_on_the_line() {
        // Words after the address mean it is not GitHub's appended link.
        assert_eq!(
            classify("* Fix it in https://github.com/a/b/pull/1 please"),
            Line::Bullet("Fix it in https://github.com/a/b/pull/1 please", None)
        );
        // Only an https address counts as the appended link.
        assert_eq!(classify("* Fix it in http://github.com/a/b/pull/1"), Line::Bullet("Fix it in http://github.com/a/b/pull/1", None));
        // With two candidates the last one is the link, the first stays in the text.
        assert_eq!(
            classify("* a in https://x.example in https://github.com/a/b/pull/2"),
            Line::Bullet("a in https://x.example", Some("https://github.com/a/b/pull/2"))
        );
    }

    #[test]
    fn folding_counts_bullets_not_lines() {
        // Seven bullets never fold, even with a heading above them.
        let seven: Vec<Line> = std::iter::once(Line::Heading("What's Changed")).chain((0..7).map(|_| Line::Bullet("change", None))).collect();
        assert_eq!(fold_at(&seven), None);
        // Eight bullets fold before the seventh, wherever the other lines sit.
        let mut mixed: Vec<Line> = std::iter::once(Line::Heading("What's Changed")).chain((0..6).map(|_| Line::Bullet("change", None))).collect();
        mixed.push(Line::Text("a note between changes"));
        mixed.push(Line::Bullet("seventh", None));
        mixed.push(Line::Bullet("eighth", None));
        assert_eq!(fold_at(&mixed), Some(8));
        let eight: Vec<Line> = (0..8).map(|_| Line::Bullet("change", None)).collect();
        assert_eq!(fold_at(&eight), Some(6));
    }

    #[test]
    fn only_a_safe_full_changelog_link_is_kept() {
        let line = classify("**Full Changelog**: https://github.com/sugyua/xiri-launcher/compare/v1...v2");
        assert_eq!(line, Line::Text("**Full Changelog**: https://github.com/sugyua/xiri-launcher/compare/v1...v2"));
        assert_eq!(full_changelog(&line), Some("https://github.com/sugyua/xiri-launcher/compare/v1...v2"));
        assert_eq!(full_changelog(&Line::Text("**Full Changelog**:   https://github.com/a/b  ")), Some("https://github.com/a/b"));
        for bad in [
            "**Full Changelog**: http://github.com/a/b",
            "**Full Changelog**: javascript:alert(1)",
            "**Full Changelog**: https://user@evil.example/",
            "**Full Changelog**: ",
            "**Full Changelog** https://github.com/a/b",
            "Full Changelog: https://github.com/a/b",
        ] {
            assert_eq!(full_changelog(&Line::Text(bad)), None, "{bad:?}");
        }
        // Only a text line can carry it.
        assert_eq!(full_changelog(&Line::Heading("**Full Changelog**: https://github.com/a/b")), None);
        assert_eq!(full_changelog(&Line::Bullet("**Full Changelog**: https://github.com/a/b", None)), None);
        assert_eq!(full_changelog(&Line::Blank), None);
    }
}

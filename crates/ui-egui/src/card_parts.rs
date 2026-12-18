//! Small pieces of an app card's text: the version in its top strip, and the short description and
//! last-updated line in its body.
//!
//! Invariants: nothing is drawn that has no content; dates come from `views::date_text`.

use egui::{Color32, FontId, Ui};
use xiri_launcher_core::status::AppStatus;

use crate::i18n::fmt;
use crate::model::AppEntry;

/// "v0.4.0" for an app; "0.5.0 → 0.6.0" when an update is waiting. Empty when nothing is known yet.
pub(crate) fn strip_version(e: &AppEntry, status: &AppStatus) -> String {
    let installed = e.installed.as_ref().and_then(|i| i.version.as_ref().map(ToString::to_string));
    let latest = e.latest_label();
    match (status, installed.as_deref(), latest.as_deref()) {
        (AppStatus::UpdateAvailable, Some(i), Some(l)) => format!("{i} → {l}"),
        (_, Some(i), _) => format!("v{i}"),
        (_, None, Some(l)) => format!("v{l}"),
        _ => String::new(),
    }
}

/// "Last updated: Oct 7, 2026": the day of the app's latest release on this computer's calendar,
/// written like every other date in the launcher.
pub(crate) fn last_updated(e: &AppEntry) -> Option<String> {
    let at = e.release().and_then(|r| r.published_at)?;
    Some(fmt(tl!("Last updated: {date}"), &[("date", &crate::views::date_text(at))]))
}

/// `text` in at most `rows` lines, ending in "…" when it is cut.
pub(crate) fn blurb(ui: &mut Ui, text: &str, color: Color32, rows: usize) {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(13.0), color, ui.available_width());
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('…');
    // Not selectable, so a click on the text still opens the app's page.
    ui.add(egui::Label::new(job).selectable(false));
}

#[cfg(test)]
mod tests {
    use xiri_launcher_core::protocol::LatestRelease;
    use xiri_launcher_core::status::InstallSource;
    use xiri_launcher_core::xiri::AppInfo;
    use xiri_launcher_core::{Installed, Release, version};

    use super::*;

    fn entry(installed: Option<Option<&str>>, latest: Option<LatestRelease>) -> AppEntry {
        let mut e = AppEntry::new(AppInfo {
            id: "app".into(),
            name: "App".into(),
            tagline: String::new(),
            repo: "owner/app".into(),
            color: [0; 3],
            ink_light: [0; 3],
            ink_dark: [0; 3],
            default_branch: "main".into(),
            manifest: None,
            manifest_error: None,
        });
        e.installed = installed.map(|v| Installed {
            version: v.and_then(version::parse),
            source: InstallSource::Launcher,
            location: String::new(),
            package: None,
        });
        e.latest = latest;
        e
    }

    fn found(tag: &str, published_at: Option<i64>) -> Option<LatestRelease> {
        Some(LatestRelease::Found(Release { tag: tag.into(), version: version::parse(tag), published_at, ..Release::default() }))
    }

    #[test]
    fn strip_version_shows_the_jump_only_when_an_update_waits_with_both_versions() {
        let e = entry(Some(Some("0.4.0")), found("v0.5.0", None));
        assert_eq!(strip_version(&e, &AppStatus::UpdateAvailable), "0.4.0 → 0.5.0");
        // The same entry in any other status shows what is installed, not the jump.
        for status in [AppStatus::UpToDate, AppStatus::Installed, AppStatus::Available, AppStatus::Checking] {
            assert_eq!(strip_version(&e, &status), "v0.4.0", "{status:?}");
        }
    }

    #[test]
    fn strip_version_falls_back_to_whichever_version_is_known() {
        // Update waiting but the latest lookup has not answered: the installed version alone.
        let e = entry(Some(Some("0.4.0")), None);
        assert_eq!(strip_version(&e, &AppStatus::UpdateAvailable), "v0.4.0");
        // Nothing installed yet: the latest release is what the card can promise.
        let e = entry(None, found("v0.5.0", None));
        assert_eq!(strip_version(&e, &AppStatus::Available), "v0.5.0");
        assert_eq!(strip_version(&e, &AppStatus::UpdateAvailable), "v0.5.0");
        // Installed without a readable version counts as no version, so the latest shows.
        let e = entry(Some(None), found("v0.5.0", None));
        assert_eq!(strip_version(&e, &AppStatus::Installed), "v0.5.0");
        // A tag that is not a version is shown as the tag itself.
        let e = entry(None, found("beta-2", None));
        assert_eq!(strip_version(&e, &AppStatus::Available), "vbeta-2");
    }

    #[test]
    fn strip_version_is_empty_when_nothing_is_known() {
        let entries = [
            entry(None, None),
            entry(Some(None), None),
            entry(None, Some(LatestRelease::None)),
            entry(None, Some(LatestRelease::Failed("offline".into()))),
        ];
        for e in entries {
            for status in [AppStatus::Checking, AppStatus::Available, AppStatus::NoRelease, AppStatus::Unavailable] {
                assert_eq!(strip_version(&e, &status), "", "{status:?}");
            }
        }
    }

    #[test]
    fn last_updated_needs_a_found_release_with_a_date() {
        assert_eq!(last_updated(&entry(None, None)), None);
        assert_eq!(last_updated(&entry(None, Some(LatestRelease::None))), None);
        assert_eq!(last_updated(&entry(None, Some(LatestRelease::Failed("offline".into())))), None);
        assert_eq!(last_updated(&entry(None, found("v0.5.0", None))), None);
        // 2026-07-01 UTC: mid-year, so no time zone moves it into another year. The wording is
        // translated, so only the year is asserted.
        let text = last_updated(&entry(None, found("v0.5.0", Some(1_782_864_000)))).expect("a dated release");
        assert!(text.contains("2026"), "{text}");
    }

    /// Height `blurb` takes in a window `w` wide, measured by the cursor it leaves behind.
    fn blurb_height(w: f32, text: &str, rows: usize) -> f32 {
        use std::cell::RefCell;
        use std::rc::Rc;
        let ctx = egui::Context::default();
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 400.0))), ..Default::default() };
        let seen = Rc::new(RefCell::new(0.0f32));
        let slot = Rc::clone(&seen);
        let text = text.to_string();
        ctx.run_ui(raw, |ui| {
            let top = ui.cursor().top();
            blurb(ui, &text, Color32::WHITE, rows);
            *slot.borrow_mut() = ui.cursor().top() - top;
        })
        .drop_without_applying_deltas();
        *seen.borrow()
    }

    #[test]
    fn blurb_never_takes_more_rows_than_asked() {
        let long = "uma descrição bem longa que não cabe numa linha só de jeito nenhum,                     por mais que o cartão tente, e continua por várias linhas seguidas";
        let one = blurb_height(160.0, long, 1);
        let two = blurb_height(160.0, long, 2);
        let many = blurb_height(160.0, long, 10);
        assert!(one > 0.0, "one row still draws");
        assert!(two > one, "two rows are taller than one: {two} vs {one}");
        assert!(many > two, "the cap, not the text, was binding at two rows: {many} vs {two}");
        // A short text is one row however many rows it is allowed.
        assert_eq!(blurb_height(400.0, "curto", 3), blurb_height(400.0, "curto", 1));
        // Room to spare: the same long text fits in fewer rows, so it is shorter.
        assert!(blurb_height(800.0, long, 10) < many);
    }

    #[test]
    fn strip_version_normalizes_both_sides_and_never_deduplicates_the_jump() {
        // Two-part and v-prefixed spellings are shown in the one normalized form.
        let e = entry(Some(Some("v0.4")), found("0.5", None));
        assert_eq!(strip_version(&e, &AppStatus::UpdateAvailable), "0.4.0 → 0.5.0");
        // A pre-release suffix survives normalization on either side.
        let e = entry(Some(Some("0.5.0-rc.1")), found("v0.5.0", None));
        assert_eq!(strip_version(&e, &AppStatus::UpdateAvailable), "0.5.0-rc.1 → 0.5.0");
        // The strip trusts the status: equal versions still draw the jump, so a stale
        // UpdateAvailable is visible instead of silently looking up to date.
        let e = entry(Some(Some("0.5.0")), found("v0.5.0", None));
        assert_eq!(strip_version(&e, &AppStatus::UpdateAvailable), "0.5.0 → 0.5.0");
    }

    #[test]
    fn last_updated_depends_only_on_the_release_date() {
        // 2020-07-01 and 2026-07-01 UTC, both mid-year so no time zone moves the year.
        let older = last_updated(&entry(None, found("v0.5.0", Some(1_593_561_600)))).expect("dated");
        let newer = last_updated(&entry(None, found("v0.6.0", Some(1_782_864_000)))).expect("dated");
        assert!(older.contains("2020"), "{older}");
        assert!(newer.contains("2026"), "{newer}");
        assert_ne!(older, newer);
        // What is installed on this computer does not change the release's date line.
        let installed = entry(Some(Some("0.5.0")), found("v0.6.0", Some(1_782_864_000)));
        assert_eq!(last_updated(&installed), Some(newer));
    }

    #[test]
    fn blurb_never_breaks_a_single_long_word_and_empty_text_stays_flat() {
        // break_anywhere is off: one word longer than the card is clipped to its row,
        // never wrapped letter by letter into many rows.
        let word = "supercalifragilisticoexpialidoso".repeat(4);
        assert_eq!(blurb_height(160.0, &word, 10), blurb_height(160.0, "curto", 1));
        // The same characters with spaces to break at do take more rows.
        let spaced = "palavra ".repeat(30);
        assert!(blurb_height(160.0, &spaced, 10) > blurb_height(160.0, &word, 10));
        // Empty text takes no more room than a short line, whatever rows it is allowed.
        assert_eq!(blurb_height(160.0, "", 3), blurb_height(160.0, "", 1));
        assert!(blurb_height(160.0, "", 3) <= blurb_height(160.0, "curto", 1));
    }
}

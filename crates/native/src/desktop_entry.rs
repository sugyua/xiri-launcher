//! Menu entries (freedesktop `.desktop` files) for AppImages the launcher installs.
//!
//! An AppImage installs nothing by itself, so without an entry the app is missing from the
//! desktop's menu and, on Wayland, the dock can't match the window's app id to an icon. The
//! launcher writes `<data>/applications/ai.storyteller.<app>.desktop` (the id each app's window
//! reports) and marks it as its own, so it only ever replaces or removes entries it wrote.
//!
//! The text is built by pure functions, tested on every platform; only Linux writes the files.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::path::Path;

use xiri_launcher_core::CraftApp;

/// The key that marks an entry as written by the launcher.
pub const MARKER: &str = "X-ArtCraft-Launcher=true";

/// The menu categories and the window class each app's own `.desktop` file declares.
pub fn meta(app: &CraftApp) -> (&'static str, Option<&'static str>) {
    match app.id {
        "photocraft" => ("Graphics;2DGraphics;RasterGraphics;Photography;", Some("photocraft")),
        "pdfcraft" => ("Office;Viewer;", Some("pdfcraft")),
        "lightcraft" => ("Graphics;2DGraphics;RasterGraphics;Photography;", None),
        "filmcraft" => ("AudioVideo;Video;AudioVideoEditing;", None),
        "designcraft" => ("Graphics;Publishing;", None),
        "vectorcraft" => ("Graphics;2DGraphics;VectorGraphics;", None),
        "effectcraft" => ("AudioVideo;Video;Graphics;2DGraphics;", None),
        "wordcraft" => ("Office;WordProcessor;", None),
        "deckcraft" => ("Office;Presentation;", None),
        "gridcraft" => ("Office;Spreadsheet;", None),
        "cadcraft" => ("Graphics;Engineering;VectorGraphics;", None),
        "soundcraft" => ("AudioVideo;Audio;Midi;Mixer;Sequencer;Recorder;", None),
        "figcraft" => ("Graphics;2DGraphics;VectorGraphics;X-Design;", Some("figcraft")),
        _ => ("Graphics;", None),
    }
}

/// `path` as one quoted argument of an `Exec=` key, per the Desktop Entry spec: inside double
/// quotes `"`, `` ` ``, `$` and `\` take a backslash, then the string-value rule doubles every
/// backslash, and `%` (field codes) is written `%%`. `None` for paths that can't be written
/// safely (not UTF-8, or holding a control character such as a line break).
pub fn exec_quote(path: &Path) -> Option<String> {
    let s = path.to_str()?;
    if s.is_empty() || s.chars().any(char::is_control) {
        return None;
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}

/// A localestring/string value: backslashes and line breaks escaped.
fn value(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

/// The entry for `app` installed as the AppImage `appimage`; `icon` when its icon is installed
/// under the app's id. `None` when the path can't be put in an `Exec=` line.
pub fn render(app: &CraftApp, appimage: &Path, icon: bool) -> Option<String> {
    let exec = exec_quote(appimage)?;
    let (categories, wm_class) = meta(app);
    let mut text = String::from("[Desktop Entry]\nType=Application\n");
    text.push_str(&format!("Name={}\n", value(app.name)));
    text.push_str(&format!("Comment={}\n", value(app.tagline)));
    text.push_str(&format!("Exec={exec} %F\n"));
    if icon {
        text.push_str(&format!("Icon={}\n", app.bundle_id()));
    }
    text.push_str("Terminal=false\n");
    text.push_str(&format!("Categories={categories}\n"));
    text.push_str(&format!("StartupWMClass={}\n", wm_class.map_or_else(|| app.bundle_id(), str::to_string)));
    text.push_str(MARKER);
    text.push('\n');
    Some(text)
}

/// The lines of the main `[Desktop Entry]` group. An entry with no group header at all is read
/// whole (some tools write them loosely); a `[Desktop Action ...]` group's keys are its own and
/// never the entry's, so its `Exec=` is not the program the entry runs.
fn main_entry_lines(text: &str) -> Vec<&str> {
    let mut section: Option<&str> = None;
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
            section = Some(&trimmed[1..trimmed.len() - 1]);
            continue;
        }
        if section.is_none() || section == Some("Desktop Entry") {
            lines.push(line);
        }
    }
    lines
}

/// Whether the launcher wrote this entry.
pub fn is_ours(text: &str) -> bool {
    main_entry_lines(text).iter().any(|l| l.trim() == MARKER)
}

/// The program an entry's `Exec=` runs: its first argument, unquoted. Reads the launcher's own
/// quoting and the plain `Exec="<path>" %F` the apps' AppImages write for themselves.
pub fn exec_program(text: &str) -> Option<String> {
    // Spaces around the `=` are the spec's to ignore; lookalike keys (`ExecFoo=`, a localized
    // `Exec[en]=`, a comment) are not the entry's `Exec`.
    let line = main_entry_lines(text).into_iter().find_map(|l| l.trim_start().strip_prefix("Exec")?.trim_start().strip_prefix('='))?;
    // String-value escapes first, then the quoting rule. An escaped space (`\s`, `\ `) is part
    // of the program's path, not the gap before its arguments, so escaped whitespace rides
    // through the split below as a spare private-use character the line itself does not hold.
    let mut spare = ('\u{E000}'..='\u{F8FF}').filter(|c| !line.contains(*c));
    let (space, tab, newline, carriage) = (
        spare.next().unwrap_or('\u{E000}'),
        spare.next().unwrap_or('\u{E001}'),
        spare.next().unwrap_or('\u{E002}'),
        spare.next().unwrap_or('\u{E003}'),
    );
    let mut unescaped = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('s' | ' ') => unescaped.push(space),
                Some('n') => unescaped.push(newline),
                Some('t') => unescaped.push(tab),
                Some('r') => unescaped.push(carriage),
                Some(other) if other.is_whitespace() => unescaped.push(space),
                Some(other) => unescaped.push(other),
                None => unescaped.push('\\'),
            }
        } else {
            unescaped.push(c);
        }
    }
    let mut out = String::new();
    let mut chars = unescaped.trim_start().chars();
    let quoted = unescaped.trim_start().starts_with('"');
    if quoted {
        chars.next();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => out.push(chars.next()?),
                c => out.push(c),
            }
        }
    } else {
        out.extend(chars.take_while(|c| !c.is_whitespace()));
    }
    // An unquoted first token starting with % is a field code, not a program; `%%` is a literal
    // percent and may well start a path.
    if !quoted && out.starts_with('%') && !out.starts_with("%%") {
        return None;
    }
    let out = out
        .replace(space, " ")
        .replace(tab, "\t")
        .replace(newline, "\n")
        .replace(carriage, "\r")
        .replace("%%", "%");
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn app(id: &str) -> &'static CraftApp {
        CraftApp::by_id(id).unwrap()
    }

    #[test]
    fn writes_a_complete_entry() {
        let text = render(app("photocraft"), Path::new("/home/ana/Applications/photocraft-0.6.0-linux-x86_64.AppImage"), true).unwrap();
        let expected = format!(
            "[Desktop Entry]\nType=Application\nName=PhotoCraft\nComment={}\n\
             Exec=\"/home/ana/Applications/photocraft-0.6.0-linux-x86_64.AppImage\" %F\n\
             Icon=ai.storyteller.photocraft\nTerminal=false\nCategories=Graphics;2DGraphics;RasterGraphics;Photography;\n\
             StartupWMClass=photocraft\nX-ArtCraft-Launcher=true\n",
            app("photocraft").tagline
        );
        assert_eq!(text, expected);
        assert!(is_ours(&text));
        let no_icon = render(app("wordcraft"), Path::new("/x/w.AppImage"), false).unwrap();
        assert!(!no_icon.contains("Icon="));
        assert!(no_icon.contains("StartupWMClass=ai.storyteller.wordcraft\n"));
        assert!(no_icon.contains("Categories=Office;WordProcessor;\n"));
    }

    #[test]
    fn quotes_exec_paths_per_the_spec() {
        assert_eq!(exec_quote(Path::new("/home/ana/My Apps/p.AppImage")).unwrap(), "\"/home/ana/My Apps/p.AppImage\"");
        assert_eq!(exec_quote(Path::new("/a/\"q\" $HOME `x`.AppImage")).unwrap(), r#""/a/\\"q\\" \\$HOME \\`x\\`.AppImage""#);
        assert_eq!(exec_quote(Path::new(r"/a\b/100%.AppImage")).unwrap(), r#""/a\\\\b/100%%.AppImage""#);
        assert_eq!(exec_quote(Path::new("/a/line\nbreak.AppImage")), None);
        assert!(render(app("photocraft"), Path::new("/a/line\nbreak.AppImage"), true).is_none());
    }

    #[test]
    fn reads_back_the_program_it_wrote_and_the_apps_own_entries() {
        for p in ["/home/ana/My Apps/p.AppImage", "/a/\"q\" $HOME `x`.AppImage", r"/a\b/100%.AppImage", "/plain.AppImage"] {
            let text = render(app("gridcraft"), Path::new(p), false).unwrap();
            assert_eq!(exec_program(&text).map(PathBuf::from), Some(PathBuf::from(p)), "{p}");
        }
        // PhotoCraft's AppRun writes its own entry, unmarked.
        let theirs = "[Desktop Entry]\nName=PhotoCraft\nExec=\"/home/ana/Applications/photocraft-0.5.0-linux-x86_64.AppImage\" %F\n";
        assert_eq!(exec_program(theirs).as_deref(), Some("/home/ana/Applications/photocraft-0.5.0-linux-x86_64.AppImage"));
        assert!(!is_ours(theirs));
        assert_eq!(exec_program("[Desktop Entry]\nExec=photocraft %F\n").as_deref(), Some("photocraft"));
        assert_eq!(exec_program("[Desktop Entry]\nName=x\n"), None);
    }
    #[test]
    fn every_suite_app_has_its_own_categories() {
        // A new app without a meta() arm would silently fall back to plain Graphics.
        for app in xiri_launcher_core::SUITE {
            let (categories, _) = meta(&app);
            assert!(categories.ends_with(';'), "{}", app.id);
            assert_ne!(categories, "Graphics;", "{}", app.id);
        }
        assert_eq!(meta(app("figcraft")).1, Some("figcraft"));
        assert_eq!(meta(app("wordcraft")).1, None);
    }

    #[test]
    fn marker_and_empty_exec_are_not_mistaken_for_ours_or_a_program() {
        assert!(is_ours("[Desktop Entry]\n  X-ArtCraft-Launcher=true  \n"));
        assert!(!is_ours("[Desktop Entry]\nX-ArtCraft-Launcher=false\n"));
        assert!(!is_ours("[Desktop Entry]\nComment=X-ArtCraft-Launcher=true\n"));
        assert_eq!(exec_program("[Desktop Entry]\nExec=\n"), None);
        assert_eq!(exec_program("[Desktop Entry]\nExec=   %F\n"), None);
        assert_eq!(exec_program("[Desktop Entry]\nExec=\"\" %F\n"), None);
        assert_eq!(exec_program("[Desktop Entry]\nExec=\"/unterminated %F\n"), None);
        assert_eq!(exec_quote(Path::new("")), None);
        assert_eq!(exec_quote(Path::new("/a\tb.AppImage")), None);
        assert!(render(app("photocraft"), Path::new(""), true).is_none());
    }

    #[test]
    fn an_action_groups_exec_and_marker_are_not_the_entrys() {
        // A desktop action runs its own command; the entry's program is the main group's.
        let text = "[Desktop Entry]\nName=x\nExec=/main.AppImage %F\n\n[Desktop Action new]\nName=New\nExec=/action.AppImage\n";
        assert_eq!(exec_program(text).as_deref(), Some("/main.AppImage"));
        // With no main Exec at all, an action's does not stand in for it.
        let action_only = "[Desktop Entry]\nName=x\n\n[Desktop Action new]\nExec=/action.AppImage\n";
        assert_eq!(exec_program(action_only), None);
        // The marker counts only where the launcher writes it, in the main group.
        assert!(!is_ours("[Desktop Entry]\nName=x\n\n[Desktop Action new]\nX-ArtCraft-Launcher=true\n"));
        assert!(is_ours("[Desktop Entry]\nX-ArtCraft-Launcher=true\n\n[Desktop Action new]\nExec=/a\n"));
        // An entry with no group header is still read whole.
        assert_eq!(exec_program("Exec=/loose.AppImage %F\n").as_deref(), Some("/loose.AppImage"));
        assert!(is_ours("X-ArtCraft-Launcher=true\n"));
    }

    #[test]
    fn escaped_whitespace_stays_in_the_program_and_percent_is_literal_when_doubled() {
        // `\s` and `\ ` are a space inside the path, not the gap before the arguments.
        assert_eq!(exec_program("[Desktop Entry]\nExec=/home/ana/My\\sApps/p.AppImage %F\n").as_deref(), Some("/home/ana/My Apps/p.AppImage"));
        assert_eq!(exec_program("[Desktop Entry]\nExec=/a\\ b/p.AppImage %F\n").as_deref(), Some("/a b/p.AppImage"));
        // `%%` is a literal percent, even at the start of the path; a lone field code is not.
        assert_eq!(exec_program("[Desktop Entry]\nExec=%%/p.AppImage %F\n").as_deref(), Some("%/p.AppImage"));
        assert_eq!(exec_program("[Desktop Entry]\nExec=%% %F\n").as_deref(), Some("%"));
        assert_eq!(exec_program("[Desktop Entry]\nExec=%F\n"), None);
        assert_eq!(exec_program("[Desktop Entry]\nExec=%\n"), None);
    }

    #[test]
    fn spaces_around_the_equals_are_ignored_and_lookalike_keys_are_not_exec() {
        assert_eq!(exec_program("[Desktop Entry]\nExec = /spaced.AppImage %F\n").as_deref(), Some("/spaced.AppImage"));
        assert_eq!(exec_program("[Desktop Entry]\n  Exec=/indented.AppImage %F\n").as_deref(), Some("/indented.AppImage"));
        let lookalikes = "[Desktop Entry]\n#Exec=/comment.AppImage\nExecFoo=/suffix.AppImage\nExec[en]=/localized.AppImage\nExec=/real.AppImage %F\n";
        assert_eq!(exec_program(lookalikes).as_deref(), Some("/real.AppImage"));
    }

    #[test]
    fn render_escapes_the_name_and_tagline_and_an_unknown_app_falls_back() {
        // A name or tagline holding a line break must not smuggle in keys of its own.
        let odd = CraftApp {
            id: "novo",
            name: "Novo\nExec=/evil",
            tagline: "a\\b\tc\rd",
            color: [0, 0, 0],
            ink_light: [0, 0, 0],
            ink_dark: [0, 0, 0],
            repo: "sugyua/novo",
            former_ids: &[],
            former_names: &[],
        };
        let text = render(&odd, Path::new("/x/novo.AppImage"), true).unwrap();
        assert!(text.contains("Name=Novo\\nExec=/evil\n"), "{text}");
        assert!(text.contains("Comment=a\\\\b\\tc\\rd\n"), "{text}");
        assert_eq!(text.lines().filter(|l| l.starts_with("Exec=")).count(), 1, "{text}");
        assert_eq!(exec_program(&text).as_deref(), Some("/x/novo.AppImage"));
        // Not in the suite table: plain Graphics, its own bundle id as class and icon.
        assert_eq!(meta(&odd), ("Graphics;", None));
        assert!(text.contains("Categories=Graphics;\n"), "{text}");
        assert!(text.contains("Icon=ai.storyteller.novo\n"), "{text}");
        assert!(text.contains("StartupWMClass=ai.storyteller.novo\n"), "{text}");
        // Control characters beyond the line break are refused in an Exec path too.
        assert_eq!(exec_quote(Path::new("/a\u{7f}b.AppImage")), None);
        assert_eq!(exec_quote(Path::new("/a\u{85}b.AppImage")), None);
    }
}

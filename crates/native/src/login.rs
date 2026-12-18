//! "Start Xiri Launcher when I log in".
//!
//! - macOS: a LaunchAgent in `~/Library/LaunchAgents`.
//! - Windows: a value under `HKCU\…\CurrentVersion\Run`.
//! - Linux and FreeBSD: an XDG autostart entry in `~/.config/autostart`.
//!
//! The launcher starts hidden in the tray when it's started this way (`--hidden`).

use std::path::PathBuf;

#[cfg_attr(windows, allow(dead_code))]
const ID: &str = "io.github.sugyua.xiri-launcher";
/// The command-line flag a login start passes.
pub const HIDDEN_FLAG: &str = "--hidden";

/// The program to start at login: the AppImage when running from one, else this executable.
/// An empty `APPIMAGE` (some launchers export it unset-but-present) is not a program: taking it
/// at face value would register an empty command that reports enabled and starts nothing. The
/// same goes for a value of only spaces, and for a relative path: a login start runs with no
/// useful working folder, so only the absolute path the AppImage runtime exports counts.
fn program_from(appimage: Option<std::ffi::OsString>, current: impl FnOnce() -> std::io::Result<PathBuf>) -> Result<PathBuf, String> {
    if let Some(appimage) = appimage.filter(|value| {
        let path = std::path::Path::new(value);
        path.is_absolute() && !value.to_string_lossy().trim().is_empty()
    }) {
        return Ok(PathBuf::from(appimage));
    }
    current().map_err(|e| format!("couldn't find this program ({e})"))
}

fn program() -> Result<PathBuf, String> {
    program_from(std::env::var_os("APPIMAGE"), std::env::current_exe)
}

/// The XDG autostart entry for `exe`, or `None` when the path can't be written safely in an
/// `Exec=` line (not UTF-8, or holding a control character such as a line break). The quoting
/// is `desktop_entry::exec_quote`'s, the same rule the menu entries use: inside the quoted
/// argument `"` `` ` `` `$` and `\` take a backslash, the string-value rule doubles every
/// backslash, and `%` is written `%%` so it can't start a field code. Writing only one
/// backslash here (as this once did) let the string-value unescaping eat it, so a path holding
/// a quote closed the argument early and the login start ran something else, or nothing.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
fn desktop_entry(exe: &std::path::Path) -> Option<String> {
    let exec = crate::desktop_entry::exec_quote(exe)?;
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=Xiri Launcher\nComment=Install and update the Xiri App Library\nExec={exec} {HIDDEN_FLAG}\nIcon={ID}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    ))
}

/// Whether an autostart entry's text actually starts the launcher. The file existing is not
/// enough: GNOME's own tools disable an entry in place with `Hidden=true` or
/// `X-GNOME-Autostart-enabled=false`, and reporting that as enabled would show the login
/// toggle on for a start that never happens. An entry with no `Exec=` in the main group
/// starts nothing either. Keys of a `[Desktop Action ...]` group are that action's, not the
/// entry's.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
fn autostart_enabled(text: &str) -> bool {
    let mut section: Option<&str> = None;
    let mut exec = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') && line.len() > 2 {
            section = Some(&line[1..line.len() - 1]);
            continue;
        }
        if !(section.is_none() || section == Some("Desktop Entry")) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "Hidden" if value.eq_ignore_ascii_case("true") => return false,
            "X-GNOME-Autostart-enabled" if value.eq_ignore_ascii_case("false") => return false,
            "Exec" => exec = !value.is_empty(),
            _ => {}
        }
    }
    exec
}

#[cfg(target_os = "macos")]
fn agent() -> Result<PathBuf, String> {
    Ok(dirs::home_dir().ok_or("no home folder")?.join("Library/LaunchAgents").join(format!("{ID}.plist")))
}

// The plist helpers are pure text, so they compile (and are tested) on every platform; only
// macOS writes the LaunchAgent. There is no macOS CI job, so cfg-gating them would leave the
// escaping and bundle detection with no test run at all.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The `.app` bundle `exe` lives in, innermost first, when it lives in one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn bundle_of(exe: &std::path::Path) -> Option<PathBuf> {
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
}

/// The LaunchAgent's program arguments for `exe`. Inside a bundle, `open -a` starts the app
/// the way Finder does (one instance, Dock icon); a bare executable runs directly. Either way
/// the login start passes `--hidden`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn login_args(exe: &std::path::Path) -> Vec<String> {
    match bundle_of(exe) {
        Some(bundle) => vec!["/usr/bin/open".into(), "-a".into(), bundle.display().to_string(), "--args".into(), HIDDEN_FLAG.into()],
        None => vec![exe.display().to_string(), HIDDEN_FLAG.into()],
    }
}

/// The LaunchAgent plist running `args` at load.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent_plist(args: &[String]) -> String {
    let args_xml: String = args.iter().map(|a| format!("    <string>{}</string>\n", xml_escape(a))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>{ID}</string>\n  <key>ProgramArguments</key>\n  <array>\n{args_xml}  </array>\n  <key>RunAtLoad</key>\n  <true/>\n</dict>\n</plist>\n"
    )
}

/// The Windows Run value for `exe`: quoted, so a path with spaces stays one program, plus the
/// hidden flag. A Windows path can't hold a quote, so quoting needs no escaping.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_run_value(exe: &std::path::Path) -> String {
    format!("\"{}\" {HIDDEN_FLAG}", exe.display())
}

pub fn is_enabled() -> bool {
    #[cfg(target_os = "macos")]
    return agent().is_ok_and(|p| p.exists());
    #[cfg(windows)]
    return windows_run().and_then(|k| k.get_value::<String, _>("Xiri Launcher").ok()).is_some();
    #[cfg(not(any(target_os = "macos", windows)))]
    return autostart().is_ok_and(|p| match std::fs::read_to_string(&p) {
        Ok(text) => autostart_enabled(&text),
        // Unreadable (permissions, not UTF-8): existence is all that can be said, and turning
        // the toggle off still removes it.
        Err(_) => p.exists(),
    });
}

pub fn set_enabled(on: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let path = agent()?;
        if !on {
            return remove(&path);
        }
        let plist = launch_agent_plist(&login_args(&program()?));
        crate::paths::write_atomic(&path, plist.as_bytes())
    }
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
            .map_err(|e| format!("couldn't change the startup list ({e})"))?;
        if on {
            let value = windows_run_value(&program()?);
            key.set_value("Xiri Launcher", &value).map_err(|e| format!("couldn't change the startup list ({e})"))
        } else {
            match key.delete_value("Xiri Launcher") {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("couldn't change the startup list ({e})")),
            }
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let path = autostart()?;
        if !on {
            return remove(&path);
        }
        let exe = program()?;
        let entry = desktop_entry(&exe).ok_or_else(|| format!("couldn't write a login entry for {}", exe.display()))?;
        crate::paths::write_atomic(&path, entry.as_bytes())
    }
}

#[cfg(windows)]
fn windows_run() -> Option<winreg::RegKey> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run").ok()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn autostart() -> Result<PathBuf, String> {
    Ok(dirs::config_dir().ok_or("no config folder")?.join("autostart").join(format!("{ID}.desktop")))
}

#[cfg(not(windows))]
fn remove(path: &std::path::Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("couldn't remove {} ({e})", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_identity_and_hidden_flag_are_stable() {
        // Renaming either would orphan the entry a previous version registered
        // (LaunchAgent/autostart file name, and the flag the app parses).
        assert_eq!(ID, "io.github.sugyua.xiri-launcher");
        assert_eq!(HIDDEN_FLAG, "--hidden");
    }

    #[cfg(not(windows))]
    #[test]
    fn removing_a_missing_login_entry_is_fine_and_an_existing_one_goes_away() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("entry");
        assert!(remove(&path).is_ok());
        std::fs::write(&path, b"x").unwrap();
        assert!(remove(&path).is_ok());
        assert!(!path.exists());
        assert!(remove(&path).is_ok());
        // A folder where the entry should be is an error the user sees, naming the path,
        // not a silent "disabled" while something still sits there.
        let folder = dir.path().join("folder");
        std::fs::create_dir(&folder).unwrap();
        let err = remove(&folder).unwrap_err();
        assert!(err.contains("couldn't remove"), "{err}");
        assert!(err.contains("folder"), "{err}");
        assert!(folder.exists());
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    #[test]
    fn the_autostart_entry_lives_in_the_xdg_autostart_folder() {
        if let Ok(path) = autostart() {
            assert_eq!(path.file_name().unwrap(), "io.github.sugyua.xiri-launcher.desktop");
            assert_eq!(path.parent().unwrap().file_name().unwrap(), "autostart");
        }
    }

    #[test]
    fn an_empty_appimage_falls_back_to_this_executable() {
        let current = || Ok(PathBuf::from("/opt/xiri/xiri-launcher"));
        // An absolute path is spelled differently on Windows, where "/home/..." is only rooted.
        #[cfg(windows)]
        let appimage = "C:\\Users\\u\\Xiri.AppImage";
        #[cfg(not(windows))]
        let appimage = "/home/u/Xiri.AppImage";
        assert_eq!(program_from(Some(appimage.into()), current).unwrap(), PathBuf::from(appimage));
        assert_eq!(program_from(Some("".into()), current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        assert_eq!(program_from(None, current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        // Only spaces, or a relative path a login start couldn't resolve, is no program either.
        // (A relative path is relative on Windows too, so this holds on every platform.)
        assert_eq!(program_from(Some("   ".into()), current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        assert_eq!(program_from(Some("Xiri.AppImage".into()), current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        assert_eq!(program_from(Some("./Xiri.AppImage".into()), current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        // No AppImage and no executable either: the failure is reported, not registered.
        let missing = || Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        let err = program_from(Some("".into()), missing).unwrap_err();
        assert!(err.contains("couldn't find this program"), "{err}");
    }

    // The entry is only written on Linux/FreeBSD, and a Windows path prints its separators
    // differently, so the literal expectation only holds where the entry is used.
    #[cfg(not(windows))]
    #[test]
    fn the_desktop_entry_escapes_what_a_desktop_parser_would_eat() {
        let plain = desktop_entry(std::path::Path::new("/home/u/.local/bin/xiri-launcher")).unwrap();
        assert_eq!(
            plain,
            "[Desktop Entry]\nType=Application\nName=Xiri Launcher\nComment=Install and update the Xiri App Library\nExec=\"/home/u/.local/bin/xiri-launcher\" --hidden\nIcon=io.github.sugyua.xiri-launcher\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        // A folder named with field-code and escape characters keeps its literal name, with
        // the doubled backslashes the string-value rule needs (one backslash is eaten by the
        // unescaping, closing the quoted argument at an embedded quote).
        let odd_path = "/home/u/100% $HOME `tick` \\back \"quote\"/xiri-launcher";
        let odd = desktop_entry(std::path::Path::new(odd_path)).unwrap();
        assert!(odd.contains(r#"Exec="/home/u/100%% \\$HOME \\`tick\\` \\\\back \\"quote\\"/xiri-launcher" --hidden"#), "{odd}");
        // And the crate's own reader gets the program back out of what was written.
        assert_eq!(crate::desktop_entry::exec_program(&odd).unwrap(), odd_path);
        assert_eq!(crate::desktop_entry::exec_program(&plain).unwrap(), "/home/u/.local/bin/xiri-launcher");
        // A path that can't be written safely is refused, not written broken.
        assert_eq!(desktop_entry(std::path::Path::new("/home/u/line\nbreak/xiri-launcher")), None);
        assert_eq!(desktop_entry(std::path::Path::new("")), None);
    }

    #[test]
    fn an_autostart_entry_disabled_in_place_reports_disabled() {
        let ours = desktop_entry(std::path::Path::new("/home/u/.local/bin/xiri-launcher")).unwrap();
        assert!(autostart_enabled(&ours));
        // GNOME's tools disable in place; the file stays, the start doesn't happen.
        assert!(!autostart_enabled(&format!("{ours}Hidden=true\n")));
        assert!(!autostart_enabled(&ours.replace("X-GNOME-Autostart-enabled=true", "X-GNOME-Autostart-enabled=false")));
        // Spacing and case around the value are the spec's to ignore.
        assert!(!autostart_enabled(&format!("{ours}Hidden = True\n")));
        assert!(autostart_enabled(&format!("{ours}Hidden=false\n")));
        // A Hidden key in an action group disables the action, not the entry.
        assert!(autostart_enabled(&format!("{ours}[Desktop Action quit]\nHidden=true\nExec=/bin/true\n")));
        // Nothing to run is not enabled, wherever the Exec sits.
        assert!(!autostart_enabled(""));
        assert!(!autostart_enabled("[Desktop Entry]\nType=Application\nName=Xiri Launcher\n"));
        assert!(!autostart_enabled("[Desktop Entry]\nExec=\n"));
        assert!(!autostart_enabled("[Desktop Entry]\n[Desktop Action quit]\nExec=/bin/true\n"));
    }

    #[test]
    fn the_launch_agent_args_open_a_bundle_and_run_a_bare_executable() {
        assert_eq!(
            login_args(std::path::Path::new("/Applications/Xiri Launcher.app/Contents/MacOS/Xiri Launcher")),
            ["/usr/bin/open", "-a", "/Applications/Xiri Launcher.app", "--args", "--hidden"]
        );
        // The innermost bundle wins when bundles nest.
        assert_eq!(
            bundle_of(std::path::Path::new("/a/Outer.app/Contents/Inner.app/Contents/MacOS/x")).unwrap(),
            PathBuf::from("/a/Outer.app/Contents/Inner.app")
        );
        assert_eq!(login_args(std::path::Path::new("/usr/local/bin/xiri-launcher")), ["/usr/local/bin/xiri-launcher", "--hidden"]);
        assert_eq!(bundle_of(std::path::Path::new("/usr/local/bin/xiri-launcher")), None);
    }

    #[test]
    fn the_launch_agent_plist_carries_the_label_args_and_run_at_load() {
        let plist = launch_agent_plist(&login_args(std::path::Path::new("/Users/u/A & B <x>/xiri-launcher")));
        assert!(plist.contains("<string>io.github.sugyua.xiri-launcher</string>"), "{plist}");
        assert!(plist.contains("<string>/Users/u/A &amp; B &lt;x&gt;/xiri-launcher</string>"), "{plist}");
        assert!(plist.contains("<string>--hidden</string>"), "{plist}");
        assert!(plist.contains("<key>RunAtLoad</key>\n  <true/>"), "{plist}");
        // The hidden flag comes after the program, not before it.
        assert!(plist.find("xiri-launcher</string>").unwrap() < plist.find("--hidden").unwrap(), "{plist}");
    }

    #[test]
    fn the_windows_run_value_quotes_the_program_and_hides_it() {
        let value = windows_run_value(std::path::Path::new("C:\\Program Files\\Xiri Launcher\\xiri-launcher.exe"));
        assert!(value.starts_with('"'), "{value}");
        assert!(value.ends_with("\" --hidden"), "{value}");
        assert!(value.contains("Xiri Launcher"), "{value}");
    }

    #[test]
    fn xml_escape_covers_the_plist_metacharacters() {
        assert_eq!(xml_escape("a & b <c>"), "a &amp; b &lt;c&gt;");
        // Already-escaped text is escaped again, never passed through as markup.
        assert_eq!(xml_escape("&amp;"), "&amp;amp;");
        assert_eq!(xml_escape("plain"), "plain");
    }
}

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
/// at face value would register an empty command that reports enabled and starts nothing.
fn program_from(appimage: Option<std::ffi::OsString>, current: impl FnOnce() -> std::io::Result<PathBuf>) -> Result<PathBuf, String> {
    if let Some(appimage) = appimage.filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(appimage));
    }
    current().map_err(|e| format!("couldn't find this program ({e})"))
}

fn program() -> Result<PathBuf, String> {
    program_from(std::env::var_os("APPIMAGE"), std::env::current_exe)
}

/// The XDG autostart entry for `exe`. Inside the quoted `Exec` argument a desktop parser treats
/// `"` `` ` `` `$` and `\` as escapes, and `%` starts a field code (`%f`, `%U`, …) wherever it
/// appears, so a path holding any of them must be escaped or the login start runs something else
/// (or nothing) instead of this program.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
fn desktop_entry(exe: &std::path::Path) -> String {
    let mut escaped = String::new();
    for ch in exe.display().to_string().chars() {
        match ch {
            '"' | '`' | '$' | '\\' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            '%' => escaped.push_str("%%"),
            _ => escaped.push(ch),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Xiri Launcher\nComment=Install and update the Xiri App Library\nExec=\"{escaped}\" {HIDDEN_FLAG}\nIcon={ID}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

#[cfg(target_os = "macos")]
fn agent() -> Result<PathBuf, String> {
    Ok(dirs::home_dir().ok_or("no home folder")?.join("Library/LaunchAgents").join(format!("{ID}.plist")))
}

#[cfg(target_os = "macos")]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn is_enabled() -> bool {
    #[cfg(target_os = "macos")]
    return agent().is_ok_and(|p| p.exists());
    #[cfg(windows)]
    return windows_run().and_then(|k| k.get_value::<String, _>("Xiri Launcher").ok()).is_some();
    #[cfg(not(any(target_os = "macos", windows)))]
    return autostart().is_ok_and(|p| p.exists());
}

pub fn set_enabled(on: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let path = agent()?;
        if !on {
            return remove(&path);
        }
        // Inside a bundle, `open -a` starts the app the way Finder does (one instance, Dock icon).
        let exe = program()?;
        let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from);
        let args: Vec<String> = match bundle {
            Some(b) => vec!["/usr/bin/open".into(), "-a".into(), b.display().to_string(), "--args".into(), HIDDEN_FLAG.into()],
            None => vec![exe.display().to_string(), HIDDEN_FLAG.into()],
        };
        let args_xml: String = args.iter().map(|a| format!("    <string>{}</string>\n", xml_escape(a))).collect();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>{ID}</string>\n  <key>ProgramArguments</key>\n  <array>\n{args_xml}  </array>\n  <key>RunAtLoad</key>\n  <true/>\n</dict>\n</plist>\n"
        );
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
            let value = format!("\"{}\" {HIDDEN_FLAG}", program()?.display());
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
        let entry = desktop_entry(&program()?);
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
        assert_eq!(program_from(Some("/home/u/Xiri.AppImage".into()), current).unwrap(), PathBuf::from("/home/u/Xiri.AppImage"));
        assert_eq!(program_from(Some("".into()), current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        assert_eq!(program_from(None, current).unwrap(), PathBuf::from("/opt/xiri/xiri-launcher"));
        // No AppImage and no executable either: the failure is reported, not registered.
        let missing = || Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(program_from(Some("".into()), missing).is_err());
    }

    // The entry is only written on Linux/FreeBSD, and a Windows path prints its separators
    // differently, so the literal expectation only holds where the entry is used.
    #[cfg(not(windows))]
    #[test]
    fn the_desktop_entry_escapes_what_a_desktop_parser_would_eat() {
        let plain = desktop_entry(std::path::Path::new("/home/u/.local/bin/xiri-launcher"));
        assert!(plain.contains("Exec=\"/home/u/.local/bin/xiri-launcher\" --hidden\n"), "{plain}");
        assert!(plain.contains("Icon=io.github.sugyua.xiri-launcher\n"), "{plain}");
        // A folder named with field-code and escape characters keeps its literal name.
        let odd = desktop_entry(std::path::Path::new("/home/u/100% $HOME `tick` \\back \"quote\"/xiri-launcher"));
        assert!(odd.contains(r#"Exec="/home/u/100%% \$HOME \`tick\` \\back \"quote\"/xiri-launcher" --hidden"#), "{odd}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn xml_escape_covers_the_plist_metacharacters() {
        assert_eq!(xml_escape("a & b <c>"), "a &amp; b &lt;c&gt;");
        assert_eq!(xml_escape("plain"), "plain");
    }
}

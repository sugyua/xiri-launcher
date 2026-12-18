//! Linux distributions: reading `os-release` and choosing the package formats that suit them.
//!
//! The distro decides the system package format, not which tools happen to be on `PATH`: Fedora
//! can have `apt-get` and `dpkg` installed (for building Debian images), and an `.rpm` system
//! must never be handed to apt.

use crate::platform::PackageKind;

/// The parts of `/etc/os-release` that say which distro family this is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OsRelease {
    /// `ID`, lower-cased (`fedora`, `ubuntu`, `opensuse-tumbleweed`, …). Empty when missing.
    pub id: String,
    /// `ID_LIKE`, lower-cased and split on spaces (`["rhel", "centos", "fedora"]`).
    pub id_like: Vec<String>,
}

/// Reads `os-release` text (`KEY=value` lines, values optionally quoted).
pub fn parse_os_release(text: &str) -> OsRelease {
    let mut out = OsRelease::default();
    // A UTF-8 BOM (some editors/tools write one) must not hide the first key.
    for line in text.strip_prefix('\u{feff}').unwrap_or(text).lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        // Trim inside the quotes too, so `ID=" fedora "` reads like the
        // `ID_LIKE=" fedora "` that `split_whitespace` already tolerates.
        let value = unquote(value.trim()).trim().to_ascii_lowercase();
        match key.trim() {
            "ID" => out.id = value,
            "ID_LIKE" => out.id_like = value.split_whitespace().map(str::to_string).collect(),
            _ => {}
        }
    }
    out
}

fn unquote(v: &str) -> &str {
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|v| v.strip_suffix(q)) {
            return inner;
        }
    }
    v
}

/// The distro's own package format: `.deb` for the Debian family, `.rpm` for the Fedora, Red Hat
/// and SUSE families, `.pkg.tar.zst` for the Arch Linux family, `None` for anything else
/// (unknown distros), which gets AppImages.
pub fn native_package(os: &OsRelease) -> Option<PackageKind> {
    std::iter::once(&os.id).chain(&os.id_like).find_map(|id| family(id))
}

fn family(id: &str) -> Option<PackageKind> {
    match id {
        "debian" | "ubuntu" => Some(PackageKind::Deb),
        "fedora" | "rhel" | "centos" | "suse" | "sles" => Some(PackageKind::Rpm),
        // `opensuse`, `opensuse-leap`, `opensuse-tumbleweed`, … — but not a
        // different distro that merely starts with the same letters.
        _ if id == "opensuse" || id.starts_with("opensuse-") => Some(PackageKind::Rpm),
        "arch" | "manjaro" | "endeavouros" | "garuda" | "cachyos" | "artix" => Some(PackageKind::ArchPkg),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEDORA: &str = r#"NAME="Fedora Linux"
VERSION="40 (Workstation Edition)"
ID=fedora
VERSION_ID=40
PRETTY_NAME="Fedora Linux 40 (Workstation Edition)"
"#;
    const UBUNTU: &str = r#"PRETTY_NAME="Ubuntu 24.04.1 LTS"
NAME="Ubuntu"
VERSION_ID="24.04"
ID=ubuntu
ID_LIKE=debian
"#;
    const MINT: &str = "NAME=\"Linux Mint\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\n";
    const ARCH: &str = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\nBUILD_ID=rolling\n";
    const TUMBLEWEED: &str = "NAME=\"openSUSE Tumbleweed\"\n# a comment\nID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n";
    const ROCKY: &str = "NAME=\"Rocky Linux\"\nID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n";
    const UNKNOWN: &str = "NAME=\"Some OS\"\nID=someos\n";

    fn native(text: &str) -> Option<PackageKind> {
        native_package(&parse_os_release(text))
    }

    #[test]
    fn os_release_is_parsed() {
        assert_eq!(parse_os_release(FEDORA), OsRelease { id: "fedora".into(), id_like: vec![] });
        assert_eq!(parse_os_release(MINT), OsRelease { id: "linuxmint".into(), id_like: vec!["ubuntu".into(), "debian".into()] });
        assert_eq!(parse_os_release("ID='opensuse-leap'\n").id, "opensuse-leap");
        assert_eq!(parse_os_release(""), OsRelease::default());
    }

    #[test]
    fn the_distro_family_picks_the_package_format() {
        assert_eq!(native(FEDORA), Some(PackageKind::Rpm));
        assert_eq!(native(ROCKY), Some(PackageKind::Rpm));
        assert_eq!(native(TUMBLEWEED), Some(PackageKind::Rpm));
        assert_eq!(native(UBUNTU), Some(PackageKind::Deb));
        assert_eq!(native(MINT), Some(PackageKind::Deb));
        assert_eq!(native(ARCH), Some(PackageKind::ArchPkg));
        assert_eq!(native(UNKNOWN), None);
        assert_eq!(native(""), None);
    }

    #[test]
    fn parse_os_release_tolerates_the_shapes_real_files_take() {
        // Spaces around the `=`, single quotes, a comment carrying an `=`, a line
        // with no `=` at all and an unknown key: only ID and ID_LIKE survive,
        // lower-cased.
        let text = "  # a comment with = inside\nID = \"Fedora\" \nID_LIKE=  'RHEL   CentOS fedora' \nVERSION_ID=40\nBROKEN LINE\n";
        assert_eq!(parse_os_release(text), OsRelease { id: "fedora".into(), id_like: vec!["rhel".into(), "centos".into(), "fedora".into()] });
        // Tabs separate ID_LIKE entries just like spaces, and CRLF files parse.
        assert_eq!(parse_os_release("ID=linuxmint\r\nID_LIKE=\"ubuntu\tdebian\"\r\n").id_like, vec!["ubuntu", "debian"]);
        // A repeated key keeps the last value, and an empty ID_LIKE clears it.
        assert_eq!(parse_os_release("ID=debian\nID=arch\nID_LIKE=debian\nID_LIKE=\n"), OsRelease { id: "arch".into(), id_like: vec![] });
        // `=` inside a quoted value of another key doesn't confuse the parse.
        assert_eq!(parse_os_release("PRETTY_NAME=\"a=b\"\nID=ubuntu\n").id, "ubuntu");
    }

    #[test]
    fn every_known_family_maps_to_its_package_format() {
        let by_id = |id: &str| native_package(&OsRelease { id: id.into(), id_like: vec![] });
        for id in ["debian", "ubuntu"] {
            assert_eq!(by_id(id), Some(PackageKind::Deb), "{id}");
        }
        for id in ["fedora", "rhel", "centos", "suse", "sles", "opensuse", "opensuse-leap", "opensuse-tumbleweed", "opensuse-microos"] {
            assert_eq!(by_id(id), Some(PackageKind::Rpm), "{id}");
        }
        for id in ["arch", "manjaro", "endeavouros", "garuda", "cachyos", "artix"] {
            assert_eq!(by_id(id), Some(PackageKind::ArchPkg), "{id}");
        }
        // Near misses are not families: they get AppImages, not a guessed format.
        for id in ["", "nixos", "gentoo", "alpine", "void", "archlinux", "ubuntu22", "suse-leap"] {
            assert_eq!(by_id(id), None, "{id}");
        }
    }

    #[test]
    fn the_id_wins_over_id_like_and_the_first_known_like_wins() {
        let os = |id: &str, like: &[&str]| OsRelease { id: id.into(), id_like: like.iter().map(|s| s.to_string()).collect() };
        // The distro's own family decides, even if ID_LIKE names another one:
        // an .rpm system must never be handed to apt.
        assert_eq!(native_package(&os("fedora", &["debian"])), Some(PackageKind::Rpm));
        assert_eq!(native_package(&os("arch", &["ubuntu", "debian"])), Some(PackageKind::ArchPkg));
        // An unknown ID falls through to ID_LIKE, in order, skipping unknowns.
        assert_eq!(native_package(&os("someos", &["unknown", "debian", "fedora"])), Some(PackageKind::Deb));
        assert_eq!(native_package(&os("", &["arch"])), Some(PackageKind::ArchPkg));
        assert_eq!(native_package(&os("someos", &[])), None);
    }

    #[test]
    fn a_bom_does_not_hide_the_first_key() {
        assert_eq!(parse_os_release("\u{feff}ID=fedora\nID_LIKE=rhel\n"), OsRelease { id: "fedora".into(), id_like: vec!["rhel".into()] });
        assert_eq!(native("\u{feff}ID=ubuntu\n"), Some(PackageKind::Deb));
        // A BOM anywhere else is just junk in that line, not a key.
        assert_eq!(parse_os_release("ID=arch\n\u{feff}ID_LIKE=debian\n").id_like, Vec::<String>::new());
    }

    #[test]
    fn malformed_lines_never_guess_a_family() {
        // Lower-case keys are not os-release keys, mismatched quotes keep the
        // value unrecognised, and `=` glued into the value is not a family:
        // all fall back to AppImages instead of a guessed package format.
        for text in [
            "id=fedora\n",
            "Id=fedora\n",
            "ID=\"fedora'\n",
            "ID='fedora\"\n",
            "ID=fedora=extra\n",
            "ID==fedora\n",
            "ID\n",
            "=fedora\n",
            "ID=fedora # comment\n",
        ] {
            assert_eq!(native(text), None, "{text:?}");
        }
        // The openSUSE prefix needs its boundary.
        for id in ["opensuseevil", "opensuse2", "opensuse_"] {
            assert_eq!(native_package(&OsRelease { id: id.into(), id_like: vec![] }), None, "{id}");
        }
        // Spaces inside the quotes are editor noise, not part of the id.
        assert_eq!(native("ID=\" fedora \"\n"), Some(PackageKind::Rpm));
        assert_eq!(native("ID=' ubuntu '\n"), Some(PackageKind::Deb));
        assert_eq!(parse_os_release("ID=\" \"\nID_LIKE=\" arch \"\n"), OsRelease { id: String::new(), id_like: vec!["arch".into()] });
        // But a space inside the name itself is still not a family.
        assert_eq!(native("ID=\"fedora linux\"\n"), None);
        // An empty ID still lets ID_LIKE decide.
        assert_eq!(native("ID=\nID_LIKE=debian\n"), Some(PackageKind::Deb));
        assert_eq!(native("ID=\"\"\nID_LIKE=\"arch\"\n"), Some(PackageKind::ArchPkg));
    }
}

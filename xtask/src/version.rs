//! `cargo xtask version [set X.Y.Z[-pre]]`: the workspace version, the single source of truth.
//!
//! The version lives in `[workspace.package] version` in the root `Cargo.toml`; every crate
//! inherits it with `version.workspace = true`, and the packaging scripts read it from here.

use std::path::Path;

/// The `version = "…"` value inside `[workspace.package]`.
pub fn read(manifest: &str) -> Result<String, String> {
    let (_, line) = find_line(manifest)?;
    Ok(parse_value(line)?.0)
}

/// The quoted value on a `version = …` line, plus its trailing `# comment` if any.
/// TOML spells the value as a basic (`"…"`) or literal (`'…'`) string, and a comment
/// may follow it; anything else on the line is a manifest this tool should not guess at.
fn parse_value(line: &str) -> Result<(String, Option<&str>), String> {
    let bad = || "malformed [workspace.package] version line".to_string();
    let rest = line.split_once('=').map(|(_, v)| v.trim()).ok_or_else(bad)?;
    let quote = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => q,
        _ => return Err(bad()),
    };
    let end = rest[1..].find(quote).ok_or_else(bad)?;
    let value = &rest[1..1 + end];
    if value.is_empty() {
        return Err("empty [workspace.package] version".into());
    }
    if quote == '"' && value.contains('\\') {
        return Err(bad());
    }
    let tail = rest[1 + end + 1..].trim();
    if tail.is_empty() {
        Ok((value.to_string(), None))
    } else if tail.starts_with('#') {
        Ok((value.to_string(), Some(tail)))
    } else {
        Err(bad())
    }
}

/// `manifest` with the workspace version replaced; everything else is byte-for-byte unchanged.
pub fn replace(manifest: &str, new: &str) -> Result<String, String> {
    validate(new)?;
    let (idx, old_line) = find_line(manifest)?;
    // Keep the line's indentation and trailing comment; only the value changes.
    let indent = &old_line[..old_line.len() - old_line.trim_start().len()];
    let comment = parse_value(old_line).ok().and_then(|(_, c)| c).map(|c| format!(" {c}")).unwrap_or_default();
    let mut out = String::with_capacity(manifest.len() + 8);
    for (i, line) in manifest.split_inclusive('\n').enumerate() {
        if i == idx {
            let eol = if line.ends_with("\r\n") {
                "\r\n"
            } else if line.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            out.push_str(&format!("{indent}version = \"{new}\"{comment}{eol}"));
        } else {
            out.push_str(line);
        }
    }
    Ok(out)
}

/// Semver without build metadata: `MAJOR.MINOR.PATCH` plus an optional `-pre.release` tag.
pub fn validate(v: &str) -> Result<(), String> {
    let bad = || Err(format!("`{v}` is not a version like 1.2.3 or 1.2.3-rc.1"));
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let nums: Vec<&str> = core.split('.').collect();
    if nums.len() != 3 || nums.iter().any(|n| n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) || (n.len() > 1 && n.starts_with('0'))) {
        return bad();
    }
    if let Some(p) = pre
        && (p.is_empty()
            || p.split('.').any(|id| {
                id.is_empty()
                    || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    // Semver: numeric prerelease identifiers must not have leading zeroes.
                    || (id.len() > 1 && id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit()))
            }))
    {
        return bad();
    }
    Ok(())
}

/// Index and text of the `version` line in `[workspace.package]`.
fn find_line(manifest: &str) -> Result<(usize, &str), String> {
    let mut in_section = false;
    for (i, line) in manifest.lines().enumerate() {
        let t = line.trim();
        if t.starts_with('[') {
            in_section = is_workspace_package_header(t);
            continue;
        }
        if in_section && is_version_key(t) {
            return Ok((i, line));
        }
    }
    Err("no `version = \"…\"` in [workspace.package] of the root Cargo.toml".into())
}

/// `[workspace.package]`, with TOML's spelling freedom: spaces around the dots,
/// quoted key parts, and a trailing comment. An array-of-tables header
/// (`[[workspace.package]]`) is a different thing and does not match.
fn is_workspace_package_header(t: &str) -> bool {
    let Some(close) = t.find(']') else { return false };
    let tail = t[close + 1..].trim();
    if !tail.is_empty() && !tail.starts_with('#') {
        return false;
    }
    let parts: Vec<&str> = t[1..close].split('.').map(|p| p.trim().trim_matches(['"', '\''])).collect();
    parts == ["workspace", "package"]
}

/// A `version = …` line (bare or quoted key), not a dotted `version.workspace = …`.
fn is_version_key(t: &str) -> bool {
    ["version", "\"version\"", "'version'"].iter().any(|key| t.strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('=')))
}

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    let path = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    match args {
        [] => {
            println!("{}", read(&text)?);
            Ok(())
        }
        ["set", new] => {
            let old = read(&text)?;
            let updated = replace(&text, new)?;
            // Write atomically: a half-written root manifest breaks every build in the workspace.
            let tmp = root.join("target").join("Cargo.toml.xtask-version");
            std::fs::create_dir_all(root.join("target")).map_err(|e| format!("create target/: {e}"))?;
            std::fs::write(&tmp, updated).map_err(|e| format!("write {}: {e}", tmp.display()))?;
            std::fs::rename(&tmp, &path).map_err(|e| format!("replace {}: {e}", path.display()))?;
            // Refresh the workspace members' entries in Cargo.lock (no dependency upgrades).
            let mut c = crate::cargo();
            c.args(["update", "--workspace", "--offline"]);
            if crate::run(c, "cargo update --workspace --offline").is_err() {
                let mut c = crate::cargo();
                c.args(["update", "--workspace"]);
                crate::run(c, "cargo update --workspace")?;
            }
            println!("version: {old} -> {new}");
            Ok(())
        }
        _ => Err("usage: cargo xtask version [set X.Y.Z[-pre]]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[workspace]\nmembers = [\"a\"]\n\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace.dependencies]\nfoo = { version = \"1\" }\n";

    #[test]
    fn reads_the_workspace_version() {
        assert_eq!(read(MANIFEST).unwrap(), "0.1.0");
        assert!(read("[package]\nversion = \"1.0.0\"\n").is_err());
    }

    #[test]
    fn replaces_only_the_workspace_version() {
        let out = replace(MANIFEST, "1.2.3-rc.1").unwrap();
        assert_eq!(read(&out).unwrap(), "1.2.3-rc.1");
        assert_eq!(out, MANIFEST.replace("version = \"0.1.0\"", "version = \"1.2.3-rc.1\""));
        assert!(out.contains("foo = { version = \"1\" }"));
    }

    #[test]
    fn keeps_crlf_line_endings() {
        let crlf = MANIFEST.replace('\n', "\r\n");
        let out = replace(&crlf, "2.0.0").unwrap();
        assert_eq!(out, crlf.replace("\"0.1.0\"", "\"2.0.0\""));
    }

    #[test]
    fn validates_versions() {
        for ok in ["0.1.0", "1.20.300", "1.0.0-rc.1", "1.0.0-alpha", "1.0.0-x-y.2"] {
            assert!(validate(ok).is_ok(), "{ok}");
        }
        for bad in ["1.0", "1.0.0.0", "v1.0.0", "01.0.0", "1.0.0-", "1.0.0-a..b", "1.0.0+meta", "1.a.0", ""] {
            assert!(validate(bad).is_err(), "{bad}");
        }
        assert!(replace(MANIFEST, "nope").is_err());
    }

    #[test]
    fn reads_toml_spelling_variants() {
        // Spaces around the dots, a comment on the header, a literal string,
        // and a comment after the value are all plain TOML.
        let m = "[ workspace . package ] # the version lives here\nversion = '1.2.3' # bumped by hand\n";
        assert_eq!(read(m).unwrap(), "1.2.3");
        // Quoted key parts and a quoted key.
        assert_eq!(read("[workspace.\"package\"]\n\"version\" = \"4.5.6\"\n").unwrap(), "4.5.6");
        // A dotted `version.workspace` line is not the version itself.
        let m = "[workspace.package]\nversion.workspace = true\nversion = \"7.8.9\"\n";
        assert_eq!(read(m).unwrap(), "7.8.9");
        // A version in a later section does not fill in for a missing one.
        assert!(read("[workspace.package]\nedition = \"2024\"\n[package]\nversion = \"1.0.0\"\n").is_err());
        // An array of tables is not the workspace package table.
        assert!(read("[[workspace.package]]\nversion = \"1.0.0\"\n").is_err());
        // Unquoted, unterminated, empty, and trailing garbage are refused, not guessed.
        for bad in ["version = 1.0.0", "version = \"1.0.0", "version = ''", "version = \"1.0.0\" junk"] {
            assert!(read(&format!("[workspace.package]\n{bad}\n")).is_err(), "{bad}");
        }
    }

    #[test]
    fn replace_keeps_indentation_and_comment() {
        let m = "[workspace.package]\n    version = '0.1.0' # keep me\nedition = \"2024\"";
        let out = replace(m, "2.0.0").unwrap();
        assert_eq!(out, "[workspace.package]\n    version = \"2.0.0\" # keep me\nedition = \"2024\"");
    }

    #[test]
    fn prerelease_numeric_identifiers_have_no_leading_zeroes() {
        for ok in ["1.0.0-0", "1.0.0-00a", "1.0.0-rc.0", "1.0.0-0.3.7"] {
            assert!(validate(ok).is_ok(), "{ok}");
        }
        for bad in ["1.0.0-01", "1.0.0-rc.01", "1.0.0-00"] {
            assert!(validate(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_real_manifest_has_a_valid_version() {
        let text = std::fs::read_to_string(crate::root().join("Cargo.toml")).unwrap();
        validate(&read(&text).unwrap()).unwrap();
    }
}

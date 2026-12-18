//! Public GitHub Releases self-update for unsigned Xiri portable Beta builds.
//! The signed-only updater in self_update.rs serves signed installer variants;
//! this path pins the unsigned portable ZIP to SHA256SUMS.txt from our own repo.
//! A detached copy of this launcher waits until the original process exits.
use crate::http::{Fetched, Http};
#[cfg(windows)]
use crate::http::{Stop, Transfer};
#[cfg(windows)]
use sha2::{Digest, Sha256};
use std::ffi::OsString;
#[cfg(windows)]
use std::io::Read;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use xiri_launcher_core::protocol::JobPhase;
use xiri_launcher_core::release::{self, Release};
use xiri_launcher_core::version;

const REPO: &str = "sugyua/xiri-launcher";
#[cfg(any(windows, test))]
const FINISH: &str = "--xiri-apply-verified-update";
const MAX_ZIP: u64 = 256 * 1024 * 1024;

fn asset_name(tag: &str) -> Option<String> {
    let label = tag.strip_prefix('v')?;
    if label.len() > 65
        || label.len() < 5
        || !label.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        || !label.as_bytes()[0].is_ascii_digit()
        // Empty dot/hyphen segments ("1.2.", "1.2.3-beta..2") are not a version label.
        || label.ends_with(['.', '-'])
        || label.contains("..")
        || label.contains("-.")
        || label.contains(".-")
    {
        return None;
    }
    Some(format!("xiri-launcher-{label}-windows-x64-portable.zip"))
}

/// Only return a newer, complete Windows portable Release published by our repo.
pub fn latest() -> Result<Option<Release>, String> {
    let response = Http::new()?.get_api("https://api.github.com/repos/sugyua/xiri-launcher/releases?per_page=30", None)?;
    let Fetched::Body { text, .. } = response else {
        return Err("Não foi possível consultar versões do Xiri (GitHub indisponível ou limite atingido)".into());
    };
    let Some(release) = release::parse_github_release_list(&text, REPO, true)? else { return Ok(None) };
    if !suitable(&release) {
        return Ok(None);
    }
    let Some(new) = release.version.as_ref() else { return Ok(None) };
    let Some(old) = version::parse(env!("CARGO_PKG_VERSION")) else { return Ok(None) };
    Ok(version::is_newer(new, &old).then_some(release))
}

fn suitable(release: &Release) -> bool {
    asset_name(&release.tag).is_some_and(|name| {
        release.assets.iter().any(|a| a.name == name && a.size > 0 && a.size <= MAX_ZIP)
            && release.assets.iter().any(|a| a.name == "SHA256SUMS.txt" && a.size > 0)
    })
}

#[cfg(windows)]
fn sha_file(path: &Path) -> Result<String, String> {
    let mut source = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let read = source.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(any(windows, test))]
fn checksum_for(body: &str, asset: &str) -> Result<String, String> {
    // A SHA256SUMS.txt saved by a Windows editor may carry a BOM; it must not hide
    // the first line (which may be the ZIP's).
    let body = body.strip_prefix('\u{feff}').unwrap_or(body);
    let mut found: Option<String> = None;
    for (sum, name) in release::parse_sha256sums(body) {
        if name != asset {
            continue;
        }
        // The same name listed twice with different digests is ambiguous: refuse rather than
        // pin whichever line happened to come first.
        if found.as_ref().is_some_and(|first| *first != sum) {
            return Err("SHA256SUMS.txt lista o ZIP Windows com checksums conflitantes".into());
        }
        found = Some(sum);
    }
    found.ok_or("SHA256SUMS.txt não contém o ZIP Windows desta versão".into())
}

#[cfg(windows)]
fn archive_version(path: &Path, tag: &str) -> Result<(), String> {
    let expected = tag.strip_prefix('v').ok_or("Tag inválida")?;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).map_err(|e| e.to_string())?).map_err(|_| "ZIP do Xiri inválido")?;
    if archive.is_empty() || archive.len() > 1500 {
        return Err("Quantidade inválida de arquivos no ZIP do Xiri".into());
    }
    for mandatory in ["VERSION", "xiri-launcher.exe"] {
        let mut entry = archive.by_name(mandatory).map_err(|_| format!("ZIP do Xiri não contém {mandatory}"))?;
        if mandatory == "VERSION" {
            if entry.size() > 80 {
                return Err("VERSION do ZIP inválido".into());
            }
            let mut content = String::new();
            entry.read_to_string(&mut content).map_err(|_| "VERSION do ZIP ilegível")?;
            if content.trim().trim_start_matches('\u{feff}') != expected {
                return Err("O VERSION do ZIP não corresponde à Release".into());
            }
        } else {
            if entry.size() < 4096 {
                return Err("xiri-launcher.exe do ZIP inválido".into());
            }
            let mut magic = [0u8; 2];
            entry.read_exact(&mut magic).map_err(|e| e.to_string())?;
            if magic != *b"MZ" {
                return Err("O ZIP não contém um executável Windows válido".into());
            }
        }
    }
    Ok(())
}

/// Preconditions for changing this portable installation. Never write into another app's folder.
#[cfg(windows)]
fn current_install() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.canonicalize().map_err(|e| e.to_string())?;
    if exe.file_name().is_none_or(|n| !n.to_string_lossy().eq_ignore_ascii_case("xiri-launcher.exe")) {
        return Err("Atualização integrada disponível para o Xiri Launcher Windows portátil".into());
    }
    let folder = exe.parent().ok_or("Pasta do Xiri ausente")?;
    let previous = std::fs::read_to_string(folder.join("VERSION")).map_err(|_| "VERSION do Xiri não encontrado ao lado do executável")?;
    if previous.trim().trim_start_matches('\u{feff}') != env!("CARGO_PKG_VERSION") {
        return Err("Os arquivos do Xiri não correspondem à versão em execução; reinstale o ZIP completo".into());
    }
    Ok(exe)
}

#[cfg(windows)]
pub fn available() -> bool {
    current_install().is_ok()
}
#[cfg(not(windows))]
pub fn available() -> bool {
    false
}

/// Download everything before scheduling a helper. A SHA256 is verified again in the helper.
#[cfg(windows)]
pub fn schedule(release: &Release, data_root: &Path, mut progress: impl FnMut(JobPhase)) -> Result<(), String> {
    let target = current_install()?;
    if !suitable(release) {
        return Err("Release do Xiri sem ZIP Windows e checksums válidos".into());
    }
    let version = release.version.as_ref().ok_or("Release sem versão")?;
    let installed = version::parse(env!("CARGO_PKG_VERSION")).ok_or("Versão instalada inválida")?;
    if !version::is_newer(version, &installed) {
        return Err("O Xiri já está atualizado".into());
    }
    let name = asset_name(&release.tag).ok_or("Nome da Release inválido")?;
    let asset = release.assets.iter().find(|a| a.name == name).ok_or("ZIP Windows não encontrado")?;
    let sums_url = format!("https://github.com/{REPO}/releases/download/{}/SHA256SUMS.txt", release.tag);
    let http = Http::xiri()?;
    let expected = checksum_for(&http.get_text(&sums_url)?.ok_or("Checksums da Release indisponíveis")?, &name)?;
    if expected.len() != 64 || !expected.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("SHA-256 inválido".into());
    }
    let working = data_root.join("xiri-self-updates").join(&release.tag);
    std::fs::create_dir_all(&working).map_err(|e| e.to_string())?;
    let archive = working.join(&name);
    let pinned = http.pinned_release_url(REPO, &asset.url)?;
    http.download(&pinned, &archive, asset.size, &expected, &Stop::default(), &mut |status| {
        if let Transfer::Bytes { done, total } = status {
            progress(JobPhase::Downloading { done, total });
        }
    })?;
    progress(JobPhase::Verifying);
    archive_version(&archive, &release.tag)?;
    // Freeze what was verified in the exact command given to our detached helper.
    let old_hash = sha_file(&target)?;
    let helper = working.join("xiri-launcher-updater.exe");
    std::fs::copy(&target, &helper).map_err(|e| e.to_string())?;
    if sha_file(&helper)? != old_hash {
        return Err("O auxiliar de atualização não corresponde ao Xiri atual".into());
    }
    let helper_args = [
        FINISH.into(),
        std::process::id().to_string().into(),
        target.into_os_string(),
        archive.into_os_string(),
        expected.into(),
        old_hash.into(),
        release.tag.clone().into(),
    ];
    let mut cmd = std::process::Command::new(&helper);
    cmd.args(helper_args);
    crate::process::spawn_detached(cmd).map_err(|e| format!("Não foi possível preparar a atualização: {e}"))?;
    progress(JobPhase::Installing);
    Ok(())
}
#[cfg(not(windows))]
pub fn schedule(_: &Release, _: &Path, _: impl FnMut(JobPhase)) -> Result<(), String> {
    Err("Atualização automática do Xiri disponível somente no Windows".into())
}

/// Child process: trust only the exact ZIP whose checksum was validated before exit.
#[cfg(windows)]
pub fn finish(args: &[OsString]) -> Option<Result<(), String>> {
    if args.first().is_none_or(|a| a != FINISH) {
        return None;
    }
    Some((|| {
        let [_, pid, target, archive, checksum, previous, tag] = args else {
            return Err("Argumentos de atualização inválidos".into());
        };
        let pid = pid.to_string_lossy().parse::<u32>().map_err(|_| "PID de atualização inválido")?;
        let target = PathBuf::from(target);
        let archive = PathBuf::from(archive).canonicalize().map_err(|e| e.to_string())?;
        let tag = tag.to_str().ok_or("Tag inválida")?;
        if asset_name(tag).is_none_or(|n| archive.file_name().is_none_or(|f| f.to_string_lossy() != n)) {
            return Err("Pacote não corresponde à Release Xiri".into());
        }
        let base = dirs::data_local_dir().ok_or("AppData Local indisponível")?.join("Xiri Launcher").join("xiri-self-updates");
        let folder = base.join(tag).canonicalize().map_err(|e| e.to_string())?;
        if !folder.starts_with(base.canonicalize().map_err(|e| e.to_string())?) || archive.parent() != Some(folder.as_path()) {
            return Err("Pacote de atualização fora do cache Xiri".into());
        }
        let helper = std::env::current_exe().map_err(|e| e.to_string())?.canonicalize().map_err(|e| e.to_string())?;
        if helper != folder.join("xiri-launcher-updater.exe") {
            return Err("Auxiliar de atualização em local inválido".into());
        }
        let target = target.canonicalize().map_err(|e| e.to_string())?;
        if target.file_name().is_none_or(|n| !n.to_string_lossy().eq_ignore_ascii_case("xiri-launcher.exe")) {
            return Err("Este executável não é o Xiri Launcher".into());
        }
        let expected = checksum.to_str().ok_or("Checksum inválido")?;
        let previous = previous.to_str().ok_or("Identidade inválida")?;
        if expected.len() != 64
            || previous.len() != 64
            || !expected.bytes().all(|b| b.is_ascii_hexdigit())
            || !previous.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Digest inválido".into());
        }
        if sha_file(&helper)? != previous || sha_file(&target)? != previous {
            return Err("Instalação do Xiri foi modificada durante a atualização".into());
        }
        if sha_file(&archive)? != expected {
            return Err("ZIP não corresponde ao checksum validado".into());
        }
        archive_version(&archive, tag)?;
        let folder = target.parent().ok_or("Pasta do Xiri inválida")?;
        let version = std::fs::read_to_string(folder.join("VERSION")).map_err(|e| e.to_string())?;
        if version.trim().trim_start_matches('\u{feff}') != env!("CARGO_PKG_VERSION") {
            return Err("Versão instalada mudou antes da atualização".into());
        }
        if !crate::process::wait_for_exit(pid, std::time::Duration::from_secs(60)) {
            return Err("Xiri não fechou; atualização cancelada sem modificar arquivos".into());
        }
        crate::portable::unpack_over(&archive, &folder.join("XiriUpdateStaging"), folder, std::ffi::OsStr::new("xiri-launcher.exe"), &|file| {
            if file.file_name().is_some_and(|n| n == "xiri-launcher.exe") {
                let mut b = [0u8; 2];
                std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut b)).map_err(|e| e.to_string())?;
                if b != *b"MZ" {
                    return Err("O novo Xiri não é executável válido".into());
                }
            }
            Ok(())
        })?;
        let restart = std::process::Command::new(&target);
        crate::process::spawn_detached(restart).map_err(|e| format!("Xiri atualizado, mas não foi possível reabri-lo: {e}"))?;
        Ok(())
    })())
}
#[cfg(not(windows))]
pub fn finish(_: &[OsString]) -> Option<Result<(), String>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use xiri_launcher_core::release::Asset;

    fn release_with(tag: &str, assets: Vec<(&str, u64)>) -> Release {
        Release {
            tag: tag.into(),
            assets: assets.into_iter().map(|(name, size)| Asset { name: name.into(), size, ..Asset::default() }).collect(),
            ..Release::default()
        }
    }

    const ZIP: &str = "xiri-launcher-0.1.0-beta.2-windows-x64-portable.zip";

    #[test]
    fn refuses_release_without_zip_and_checksum() {
        let json = r#"[{"tag_name":"v0.1.0-beta.2","assets":[{"name":"xiri-launcher-0.1.0-beta.2-windows-x64-portable.zip","size":100}]}]"#;
        let release = release::parse_github_release_list(json, REPO, true).unwrap().unwrap();
        assert!(!suitable(&release));
        assert!(checksum_for("bad contents", "a.zip").is_err());
        assert!(asset_name("v../../a").is_none());
    }

    #[test]
    fn asset_name_only_accepts_plain_version_labels() {
        assert_eq!(asset_name("v0.1.0-beta.2").as_deref(), Some(ZIP));
        assert_eq!(asset_name("v1.2.3").as_deref(), Some("xiri-launcher-1.2.3-windows-x64-portable.zip"));
        // No leading v, too short/long, a letter first, or characters that could turn the
        // label into a path or a different file name.
        for tag in [
            "0.1.0",
            "V1.2.3",
            "v1.0",
            "v",
            "",
            "vbeta.2",
            "v1.2.3/x",
            "v1.2.3\\x",
            "v1.2.3+x",
            "v1.2.3 ",
            "v1.2.3\u{0}",
            // Empty segments are not a plain version label either.
            "v1.2.",
            "v1.2.3-",
            "v1.2.3-beta..2",
            "v1.2.3-.2",
            "v1.2.3.-2",
        ] {
            assert!(asset_name(tag).is_none(), "{tag:?}");
        }
        let longest = format!("v{}", "1".repeat(65));
        assert!(asset_name(&longest).is_some());
        assert!(asset_name(&format!("{longest}1")).is_none());
    }

    #[test]
    fn suitable_needs_the_exact_zip_within_size_and_a_nonempty_sums_file() {
        let ok = release_with("v0.1.0-beta.2", vec![(ZIP, MAX_ZIP), ("SHA256SUMS.txt", 100)]);
        assert!(suitable(&ok));
        for assets in [
            vec![(ZIP, 0), ("SHA256SUMS.txt", 100)],
            vec![(ZIP, MAX_ZIP + 1), ("SHA256SUMS.txt", 100)],
            // An empty SHA256SUMS.txt can't pin anything: not a complete release.
            vec![(ZIP, 100), ("SHA256SUMS.txt", 0)],
            vec![(ZIP, 100)],
            vec![("SHA256SUMS.txt", 100)],
            // Another version's ZIP, or the same name in another case, is not this release's.
            vec![("xiri-launcher-0.1.0-beta.1-windows-x64-portable.zip", 100), ("SHA256SUMS.txt", 100)],
            vec![("XIRI-LAUNCHER-0.1.0-beta.2-windows-x64-portable.zip", 100), ("SHA256SUMS.txt", 100)],
            vec![(ZIP, 100), ("sha256sums.txt", 100)],
        ] {
            assert!(!suitable(&release_with("v0.1.0-beta.2", assets.clone())), "{assets:?}");
        }
        // A tag that can't name an asset is never suitable, whatever it carries.
        assert!(!suitable(&release_with("beta.2", vec![(ZIP, 100), ("SHA256SUMS.txt", 100)])));
    }

    #[test]
    fn checksum_for_picks_the_named_line_and_refuses_conflicts() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let body = format!("{b}  other.zip\n{a} *{ZIP}\n");
        assert_eq!(checksum_for(&body, ZIP).as_deref(), Ok(a.as_str()));
        // Listed twice with the same digest: still unambiguous.
        let body = format!("{a}  {ZIP}\n{a}  {ZIP}\n");
        assert_eq!(checksum_for(&body, ZIP).as_deref(), Ok(a.as_str()));
        // Listed twice with different digests: refuse instead of pinning the first line.
        let body = format!("{a}  {ZIP}\n{b}  {ZIP}\n");
        assert!(checksum_for(&body, ZIP).is_err());
        // Only other files, or a malformed digest for this one.
        assert!(checksum_for(&format!("{a}  other.zip\n"), ZIP).is_err());
        assert!(checksum_for(&format!("xyz  {ZIP}\n"), ZIP).is_err());
        assert!(checksum_for("", ZIP).is_err());
        // A BOM from a Windows editor, CRLF endings and an uppercase digest still pin
        // the ZIP when it is the first line.
        let body = format!("\u{feff}{}  {ZIP}\r\n", a.to_uppercase());
        assert_eq!(checksum_for(&body, ZIP).as_deref(), Ok(a.as_str()));
    }

    #[test]
    fn self_update_is_unavailable_outside_the_portable_install() {
        // The test binary is not the portable xiri-launcher.exe (and off Windows the
        // path does not exist at all): never offer or schedule an update from here.
        assert!(!available());
        let release = release_with("v0.1.0-beta.2", vec![(ZIP, 100), ("SHA256SUMS.txt", 100)]);
        assert!(schedule(&release, Path::new("."), |_| {}).is_err());
    }

    #[test]
    fn rejects_unsupported_updater_arguments() {
        assert!(finish(&[]).is_none());
        assert!(finish(&["--something-else".into()]).is_none());
        // The helper verb alone (or with the wrong number of arguments) is an error where the
        // helper exists, and not our verb at all elsewhere.
        #[cfg(windows)]
        {
            assert!(finish(&[FINISH.into()]).is_some_and(|r| r.is_err()));
            assert!(finish(&[FINISH.into(), "1".into()]).is_some_and(|r| r.is_err()));
        }
        #[cfg(not(windows))]
        assert!(finish(&[FINISH.into()]).is_none());
    }
}

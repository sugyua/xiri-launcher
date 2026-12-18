//! Portable packages: preflight every path and size before writing, never execute during install.
use std::collections::HashSet;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use xiri_launcher_core::xiri::{XiriManifest, parse_manifest, valid_entry_path};

pub fn extract_verified<R: Read + Seek>(reader: R, destination: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(reader).map_err(|e| e.to_string())?;
    if zip.len() > 20_000 {
        return Err("Pacote com arquivos demais".into());
    }
    let mut names = HashSet::new();
    // Files seen, and folders seen or implied by a nested entry: a name in both is a
    // file/directory conflict, whichever entry came first. Sets, not a scan of every name
    // per entry — at the 20,000-entry ceiling that scan is ~200 million formatted strings
    // before anything is written, and a package that size is exactly what preflight is for.
    let mut files = HashSet::new();
    let mut dirs = HashSet::new();
    let mut total = 0u64;
    for index in 0..zip.len() {
        let file = zip.by_index(index).map_err(|e| e.to_string())?;
        let raw_name = file.name().map_err(|e| e.to_string())?;
        let name = raw_name.trim_end_matches('/');
        let lower = name.to_lowercase();
        if !valid_entry_path(name) || !names.insert(lower.clone()) || file.is_symlink() {
            return Err("ZIP contém caminho inválido, link ou nomes conflitantes".into());
        }
        total = total.checked_add(file.size()).ok_or("Tamanho inválido")?;
        if total > 4 * 1024 * 1024 * 1024 || file.size() > file.compressed_size().max(1).saturating_mul(200) {
            return Err("ZIP excede os limites de extração".into());
        }
        let mut prefix = String::new();
        for component in name.split('/').take(name.split('/').count().saturating_sub(1)) {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(component);
            let prefix = prefix.to_lowercase();
            if files.contains(&prefix) {
                return Err("Arquivo usado como diretório".into());
            }
            dirs.insert(prefix);
        }
        if file.is_dir() {
            dirs.insert(lower);
        } else {
            if dirs.contains(&lower) {
                return Err("Conflito entre arquivo e diretório".into());
            }
            files.insert(lower);
        }
    }
    for index in 0..zip.len() {
        let file = zip.by_index(index).map_err(|e| e.to_string())?;
        let raw_name = file.name().map_err(|e| e.to_string())?;
        let target = destination.join(&*raw_name);
        if file.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e| e.to_string())?;
        let expected_size = file.size();
        let actual = std::io::copy(&mut file.take(expected_size.saturating_add(1)), &mut output).map_err(|e| e.to_string())?;
        if actual != expected_size {
            return Err("Arquivo ZIP incompleto".into());
        }
    }
    Ok(())
}

pub fn validate_package(root: &Path, expected: &XiriManifest) -> Result<PathBuf, String> {
    let file = std::fs::File::open(root.join("xiri.json")).map_err(|_| "O pacote precisa conter xiri.json na raiz")?;
    let mut bytes = Vec::new();
    file.take(65537).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let bundled = parse_manifest(&bytes)?;
    if bundled.windows != expected.windows {
        return Err("O contrato do pacote difere do manifesto remoto; atualize o catálogo".into());
    }
    let entry = bundled.windows.as_ref().ok_or("Sem ponto de entrada Windows")?;
    let root = dunce::canonicalize(root).map_err(|e| e.to_string())?;
    let target = dunce::canonicalize(root.join(&entry.entry.path)).map_err(|_| "O ponto de entrada não existe no pacote")?;
    if !target.starts_with(&root) || !target.is_file() {
        return Err("Ponto de entrada fora do pacote".into());
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::write::SimpleFileOptions;

    use super::*;

    fn zip_of(build: impl FnOnce(&mut zip::ZipWriter<Cursor<Vec<u8>>>)) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        build(&mut writer);
        writer.finish().unwrap().into_inner()
    }

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        zip_of(|writer| {
            for (name, data) in files {
                writer.start_file(*name, SimpleFileOptions::default()).unwrap();
                writer.write_all(data).unwrap();
            }
        })
    }

    fn rejected(bytes: Vec<u8>) -> String {
        let dir = tempfile::tempdir().unwrap();
        let why = extract_verified(Cursor::new(bytes), dir.path()).unwrap_err();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "rejected before writing anything");
        why
    }

    #[test]
    fn a_file_cannot_also_be_a_directory_whichever_comes_first() {
        // The file first: the later entry wants to live inside it.
        assert_eq!(rejected(archive(&[("a", b"x"), ("a/b.exe", b"x")])), "Arquivo usado como diretório");
        // The nested file first: the later entry wants to be its parent folder.
        assert_eq!(rejected(archive(&[("a/b.exe", b"x"), ("a", b"x")])), "Conflito entre arquivo e diretório");
        // Two spellings of one folder collide too, but a folder and its contents are fine.
        let duplicate = zip_of(|writer| {
            writer.add_directory("bin/", SimpleFileOptions::default()).unwrap();
            writer.add_directory("BIN/", SimpleFileOptions::default()).unwrap();
        });
        assert_eq!(rejected(duplicate), "ZIP contém caminho inválido, link ou nomes conflitantes");
        let dir = tempfile::tempdir().unwrap();
        let fine = zip_of(|writer| {
            writer.add_directory("bin/", SimpleFileOptions::default()).unwrap();
            writer.start_file("bin/app.exe", SimpleFileOptions::default()).unwrap();
            writer.write_all(b"app").unwrap();
        });
        extract_verified(Cursor::new(fine), dir.path()).unwrap();
        assert_eq!(std::fs::read(dir.path().join("bin/app.exe")).unwrap(), b"app");
    }

    #[test]
    fn an_explicit_folder_and_a_file_with_its_name_conflict_in_either_order() {
        // The folder first, spelled out as its own entry: a later file cannot take its name,
        // in any case — that is a duplicated name before it is a file/folder conflict.
        let folder_first = zip_of(|writer| {
            writer.add_directory("bin/", SimpleFileOptions::default()).unwrap();
            writer.start_file("BIN", SimpleFileOptions::default()).unwrap();
            writer.write_all(b"x").unwrap();
        });
        assert_eq!(rejected(folder_first), "ZIP contém caminho inválido, link ou nomes conflitantes");
        // A nested folder first: its parent is a folder too, so a file cannot take that name.
        let nested_first = zip_of(|writer| {
            writer.add_directory("bin/sub/", SimpleFileOptions::default()).unwrap();
            writer.start_file("bin", SimpleFileOptions::default()).unwrap();
            writer.write_all(b"x").unwrap();
        });
        assert_eq!(rejected(nested_first), "Conflito entre arquivo e diretório");
        // The file first: a later folder cannot be built inside it.
        let file_first = zip_of(|writer| {
            writer.start_file("bin", SimpleFileOptions::default()).unwrap();
            writer.write_all(b"x").unwrap();
            writer.add_directory("bin/sub/", SimpleFileOptions::default()).unwrap();
        });
        assert_eq!(rejected(file_first), "Arquivo usado como diretório");
        // Many siblings in nested folders are not a conflict: all of them extract.
        let many = zip_of(|writer| {
            for n in 0..300 {
                writer.start_file(format!("pasta{}/arquivo{n}.txt", n % 10), SimpleFileOptions::default()).unwrap();
                writer.write_all(b"x").unwrap();
            }
        });
        let dir = tempfile::tempdir().unwrap();
        extract_verified(Cursor::new(many), dir.path()).unwrap();
        assert_eq!(std::fs::read(dir.path().join("pasta9/arquivo299.txt")).unwrap(), b"x");
    }

    #[test]
    fn a_symlink_entry_is_rejected_before_writing() {
        // add_symlink, not unix_permissions: the writer masks a regular file's mode to 0o777,
        // so only a real symlink entry carries the link file type the guard checks.
        let link = zip_of(|writer| writer.add_symlink("app.exe", "../outside.exe", SimpleFileOptions::default()).unwrap());
        assert_eq!(rejected(link), "ZIP contém caminho inválido, link ou nomes conflitantes");
    }

    #[test]
    fn a_zip_bomb_entry_hits_the_compression_ratio_limit() {
        // A megabyte of zeros deflates to about a kilobyte: far past the 200x ceiling.
        let bomb = zip_of(|writer| {
            let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            writer.start_file("big.bin", options).unwrap();
            writer.write_all(&vec![0u8; 1_000_000]).unwrap();
        });
        assert_eq!(rejected(bomb), "ZIP excede os limites de extração");
    }

    #[test]
    fn extraction_never_overwrites_a_file_already_there() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app.exe"), b"original").unwrap();
        let bytes = archive(&[("notes.txt", b"notes"), ("app.exe", b"replacement")]);
        assert!(extract_verified(Cursor::new(bytes), dir.path()).is_err());
        assert_eq!(std::fs::read(dir.path().join("app.exe")).unwrap(), b"original", "the existing file is untouched");
        // Preflight cannot know about the clash, so what came before it was already written.
        assert_eq!(std::fs::read(dir.path().join("notes.txt")).unwrap(), b"notes");
    }

    #[test]
    fn an_empty_archive_extracts_nothing_and_garbage_is_not_an_archive() {
        let dir = tempfile::tempdir().unwrap();
        extract_verified(Cursor::new(archive(&[])), dir.path()).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        rejected(b"this is not a zip file".to_vec());
    }

    fn manifest(windows: &str) -> XiriManifest {
        parse_manifest(format!(r#"{{"schema_version":1{windows}}}"#).as_bytes()).unwrap()
    }

    fn package(xiri_json: Option<&[u8]>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        if let Some(bytes) = xiri_json {
            std::fs::write(dir.path().join("xiri.json"), bytes).unwrap();
        }
        dir
    }

    const WINDOWS: &str = r#","windows":{"asset":"app.zip","entry":{"kind":"exe","path":"bin/app.exe"}}"#;

    #[test]
    fn validate_package_needs_the_bundled_manifest_to_match_the_remote_one() {
        let expected = manifest(WINDOWS);
        let bare = package(None);
        assert_eq!(validate_package(bare.path(), &expected).unwrap_err(), "O pacote precisa conter xiri.json na raiz");
        let other = package(Some(br#"{"schema_version":1,"windows":{"asset":"other.zip","entry":{"kind":"exe","path":"bin/app.exe"}}}"#));
        assert_eq!(validate_package(other.path(), &expected).unwrap_err(), "O contrato do pacote difere do manifesto remoto; atualize o catálogo");
        // Matching, but neither side names a Windows entry at all.
        let plain = package(Some(br#"{"schema_version":1}"#));
        assert_eq!(validate_package(plain.path(), &manifest("")).unwrap_err(), "Sem ponto de entrada Windows");
        // A manifest padded past 64 KiB is refused, not truncated into acceptance.
        let mut padded = format!(r#"{{"schema_version":1{WINDOWS}}}"#).into_bytes();
        padded.resize(70_000, b' ');
        let fat = package(Some(&padded));
        assert_eq!(validate_package(fat.path(), &expected).unwrap_err(), "O manifesto excede 64 KiB");
    }

    #[test]
    fn validate_package_needs_a_real_entry_file_inside_the_package() {
        let expected = manifest(WINDOWS);
        let bundled = format!(r#"{{"schema_version":1{WINDOWS}}}"#);
        let missing = package(Some(bundled.as_bytes()));
        assert_eq!(validate_package(missing.path(), &expected).unwrap_err(), "O ponto de entrada não existe no pacote");
        // A folder wearing the entry's name is not an entry.
        let folder = package(Some(bundled.as_bytes()));
        std::fs::create_dir_all(folder.path().join("bin/app.exe")).unwrap();
        assert_eq!(validate_package(folder.path(), &expected).unwrap_err(), "Ponto de entrada fora do pacote");
        let whole = package(Some(bundled.as_bytes()));
        std::fs::create_dir_all(whole.path().join("bin")).unwrap();
        std::fs::write(whole.path().join("bin/app.exe"), b"app").unwrap();
        let target = validate_package(whole.path(), &expected).unwrap();
        assert_eq!(target.file_name().unwrap(), "app.exe");
        assert!(target.starts_with(dunce::canonicalize(whole.path()).unwrap()));
    }
}

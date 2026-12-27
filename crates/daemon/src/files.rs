use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, Utc};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use kestrel_shared::files::FileEntry;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

const MAX_READ_BYTES: u64 = 5 * 1024 * 1024; // 5 MiB text editor
const MAX_BINARY_BYTES: usize = 100 * 1024 * 1024; // 100 MiB binary upload/download

/// Resolves a user-supplied relative path safely inside `<data_dir>/<server_id>`.
/// Strictly rejects `..` traversal, root prefixes, and symlink escapes.
pub fn resolve_safe_path(data_dir: &Path, server_id: Uuid, rel: &str) -> Result<PathBuf> {
    let root = data_dir.join(server_id.to_string());
    fs::create_dir_all(&root)?;
    let canonical_root = fs::canonicalize(&root)?;

    let trimmed = rel.trim().trim_start_matches(['/', '\\']);
    let mut safe_rel = PathBuf::new();

    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(part) => safe_rel.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!("invalid path: path traversal is forbidden");
            }
        }
    }

    let candidate = canonical_root.join(&safe_rel);

    // If the path already exists, verify canonical target stays inside canonical_root (anti-symlink escape)
    if candidate.exists() {
        let canonical_target = fs::canonicalize(&candidate)?;
        if !canonical_target.starts_with(&canonical_root) {
            bail!("access denied: target escapes server directory");
        }
        return Ok(canonical_target);
    }

    // If creating a new file/folder, ensure its closest existing ancestor is inside canonical_root
    if let Some(parent) = candidate.parent() {
        if parent.exists() {
            let canonical_parent = fs::canonicalize(parent)?;
            if !canonical_parent.starts_with(&canonical_root) {
                bail!("access denied: parent escapes server directory");
            }
        }
    }

    Ok(candidate)
}

pub fn list_directory(data_dir: &Path, server_id: Uuid, rel: &str) -> Result<Vec<FileEntry>> {
    let target = resolve_safe_path(data_dir, server_id, rel)?;
    let root = fs::canonicalize(data_dir.join(server_id.to_string()))?;

    if !target.is_dir() {
        bail!("path is not a directory");
    }

    let mut entries = Vec::new();
    for item in fs::read_dir(&target)? {
        let item = item?;
        let meta = item.metadata()?;
        let name = item.file_name().to_string_lossy().to_string();
        let abs = item.path();
        let rel_path = abs
            .strip_prefix(&root)
            .unwrap_or(&abs)
            .to_string_lossy()
            .replace('\\', "/");

        let modified_at = meta.modified().ok().map(DateTime::<Utc>::from);

        entries.push(FileEntry {
            name,
            path: rel_path,
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified_at,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

pub fn read_text_file(data_dir: &Path, server_id: Uuid, rel: &str) -> Result<String> {
    let target = resolve_safe_path(data_dir, server_id, rel)?;
    let meta = fs::metadata(&target).context("file not found")?;
    if meta.is_dir() {
        bail!("cannot read a directory as text");
    }
    if meta.len() > MAX_READ_BYTES {
        bail!("file exceeds 5 MiB editor limit");
    }
    Ok(fs::read_to_string(&target)?)
}

pub fn write_text_file(data_dir: &Path, server_id: Uuid, rel: &str, content: &str) -> Result<()> {
    let target = resolve_safe_path(data_dir, server_id, rel)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, content)?;
    Ok(())
}

pub fn read_binary_file(data_dir: &Path, server_id: Uuid, rel: &str) -> Result<(String, Vec<u8>)> {
    let target = resolve_safe_path(data_dir, server_id, rel)?;
    let meta = fs::metadata(&target).context("file not found")?;
    if meta.is_dir() {
        bail!("cannot download a directory directly");
    }
    if meta.len() as usize > MAX_BINARY_BYTES {
        bail!("file exceeds 100 MiB download limit");
    }
    let name = target
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "download.bin".into());
    Ok((name, fs::read(&target)?))
}

pub fn write_binary_file(data_dir: &Path, server_id: Uuid, rel: &str, bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_BINARY_BYTES {
        bail!("upload exceeds 100 MiB limit");
    }
    let target = resolve_safe_path(data_dir, server_id, rel)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, bytes)?;
    Ok(())
}

pub fn create_directory(data_dir: &Path, server_id: Uuid, rel: &str) -> Result<()> {
    let target = resolve_safe_path(data_dir, server_id, rel)?;
    fs::create_dir_all(&target)?;
    Ok(())
}

pub fn rename_path(data_dir: &Path, server_id: Uuid, from: &str, to: &str) -> Result<()> {
    let src = resolve_safe_path(data_dir, server_id, from)?;
    let dst = resolve_safe_path(data_dir, server_id, to)?;
    if !src.exists() {
        bail!("source path does not exist");
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(src, dst)?;
    Ok(())
}

pub fn delete_path(data_dir: &Path, server_id: Uuid, rel: &str) -> Result<()> {
    let trimmed = rel.trim().trim_start_matches(['/', '\\']);
    if trimmed.is_empty() {
        bail!("cannot delete server root directory");
    }
    let target = resolve_safe_path(data_dir, server_id, trimmed)?;
    if !target.exists() {
        bail!("path not found");
    }
    if target.is_dir() {
        fs::remove_dir_all(&target)?;
    } else {
        fs::remove_file(&target)?;
    }
    Ok(())
}

pub fn compress_tar_gz(
    data_dir: &Path,
    server_id: Uuid,
    root_rel: &str,
    files: &[String],
    archive_name: Option<&str>,
) -> Result<String> {
    if files.is_empty() {
        bail!("no files selected for archive");
    }

    let base_dir = resolve_safe_path(data_dir, server_id, root_rel)?;
    let name = archive_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("archive-{}.tar.gz", Utc::now().format("%Y%m%d-%H%M%S")));

    let archive_rel = if root_rel.trim().is_empty() {
        name.clone()
    } else {
        format!("{}/{}", root_rel.trim().trim_matches('/'), name)
    };
    let archive_path = resolve_safe_path(data_dir, server_id, &archive_rel)?;

    let tar_gz = File::create(&archive_path)?;
    let enc = GzEncoder::new(tar_gz, Compression::fast());
    let mut tar = tar::Builder::new(enc);

    for rel in files {
        let abs = resolve_safe_path(data_dir, server_id, rel)?;
        if !abs.exists() {
            continue;
        }
        let in_archive = abs
            .strip_prefix(&base_dir)
            .unwrap_or_else(|_| abs.file_name().map(Path::new).unwrap_or(&abs));

        if abs.is_dir() {
            tar.append_dir_all(in_archive, &abs)?;
        } else {
            tar.append_path_with_name(&abs, in_archive)?;
        }
    }

    tar.finish()?;
    Ok(archive_rel)
}

pub fn decompress_archive(
    data_dir: &Path,
    server_id: Uuid,
    file_rel: &str,
    destination_rel: Option<&str>,
) -> Result<()> {
    let archive_path = resolve_safe_path(data_dir, server_id, file_rel)?;
    if !archive_path.is_file() {
        bail!("archive file not found");
    }

    let dest_rel = destination_rel
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            Path::new(file_rel)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default()
        });
    let dest_dir = resolve_safe_path(data_dir, server_id, &dest_rel)?;
    fs::create_dir_all(&dest_dir)?;
    let canonical_dest = fs::canonicalize(&dest_dir)?;

    let lower = file_rel.to_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let f = File::open(&archive_path)?;
        let dec = GzDecoder::new(f);
        let mut archive = tar::Archive::new(dec);
        for entry in archive.entries()? {
            let mut entry = entry?;
            let entry_path = entry.path()?.into_owned();
            let safe_out = join_safe_archive_entry(&canonical_dest, &entry_path)?;
            if let Some(parent) = safe_out.parent() {
                fs::create_dir_all(parent)?;
            }
            entry.unpack(&safe_out)?;
        }
        Ok(())
    } else if lower.ends_with(".zip") {
        let f = File::open(&archive_path)?;
        let mut zip = zip::ZipArchive::new(f)?;
        for i in 0..zip.len() {
            let mut item = zip.by_index(i)?;
            let enclosed = item
                .enclosed_name()
                .ok_or_else(|| anyhow!("unsafe path detected inside zip archive"))?
                .to_owned();
            let safe_out = join_safe_archive_entry(&canonical_dest, &enclosed)?;
            if item.is_dir() {
                fs::create_dir_all(&safe_out)?;
            } else {
                if let Some(parent) = safe_out.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut out_file = File::create(&safe_out)?;
                io::copy(&mut item, &mut out_file)?;
            }
        }
        Ok(())
    } else {
        bail!("unsupported archive format (supported: .tar.gz, .tgz, .zip)");
    }
}

/// Anti Zip-Slip / Tar-Slip guard: guarantees extracted paths stay inside `dest_root`.
fn join_safe_archive_entry(dest_root: &Path, entry_path: &Path) -> Result<PathBuf> {
    let mut clean = PathBuf::new();
    for comp in entry_path.components() {
        match comp {
            Component::Normal(p) => clean.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!("archive entry contains forbidden path traversal");
            }
        }
    }
    Ok(dest_root.join(clean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_path_traversal() {
        let tmp = std::env::temp_dir().join("kestrel-files-test-traversal");
        let server_id = Uuid::new_v4();
        assert!(resolve_safe_path(&tmp, server_id, "../../etc/passwd").is_err());
        assert!(resolve_safe_path(&tmp, server_id, "foo/../../bar").is_err());
        assert!(resolve_safe_path(&tmp, server_id, "configs/server.properties").is_ok());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn tar_gz_compress_and_extract_roundtrip() {
        let tmp = std::env::temp_dir().join("kestrel-files-test-archive");
        let server_id = Uuid::new_v4();
        write_text_file(&tmp, server_id, "hello.txt", "kestrel-core").unwrap();
        let archive = compress_tar_gz(
            &tmp,
            server_id,
            "",
            &["hello.txt".to_string()],
            Some("backup.tar.gz"),
        )
        .unwrap();
        assert_eq!(archive, "backup.tar.gz");

        decompress_archive(&tmp, server_id, "backup.tar.gz", Some("restored")).unwrap();
        let content = read_text_file(&tmp, server_id, "restored/hello.txt").unwrap();
        assert_eq!(content, "kestrel-core");
        let _ = fs::remove_dir_all(&tmp);
    }
}

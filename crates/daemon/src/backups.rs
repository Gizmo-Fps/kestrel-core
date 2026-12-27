use anyhow::{bail, Result};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

fn backups_dir(data_dir: &Path, server_id: Uuid) -> Result<PathBuf> {
    let dir = data_dir.join("_backups").join(server_id.to_string());
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn backup_file_path(data_dir: &Path, server_id: Uuid, backup_id: Uuid) -> Result<PathBuf> {
    Ok(backups_dir(data_dir, server_id)?.join(format!("{}.tar.gz", backup_id)))
}

/// Creates a `.tar.gz` snapshot of `<data_dir>/<server_id>` and returns `(size_bytes, sha256_hex)`.
pub fn create_backup(data_dir: &Path, server_id: Uuid, backup_id: Uuid) -> Result<(u64, String)> {
    let server_root = data_dir.join(server_id.to_string());
    fs::create_dir_all(&server_root)?;

    let out_path = backup_file_path(data_dir, server_id, backup_id)?;
    let out_file = File::create(&out_path)?;
    let enc = GzEncoder::new(out_file, Compression::fast());
    let mut tar = tar::Builder::new(enc);
    tar.append_dir_all(".", &server_root)?;
    tar.finish()?;
    drop(tar);

    let meta = fs::metadata(&out_path)?;
    let sha256 = compute_sha256(&out_path)?;
    Ok((meta.len(), sha256))
}

/// Restores a `.tar.gz` backup cleanly into `<data_dir>/<server_id>` with anti Tar-Slip protection.
pub fn restore_backup(data_dir: &Path, server_id: Uuid, backup_id: Uuid) -> Result<()> {
    let archive_path = backup_file_path(data_dir, server_id, backup_id)?;
    if !archive_path.is_file() {
        bail!("backup archive not found on node");
    }

    let server_root = data_dir.join(server_id.to_string());
    fs::create_dir_all(&server_root)?;
    let canonical_root = fs::canonicalize(&server_root)?;

    let file = File::open(&archive_path)?;
    let dec = GzDecoder::new(file);
    let mut archive = tar::Archive::new(dec);

    for entry in archive.entries()? {
        let mut entry = entry?;
        let rel = entry.path()?.into_owned();
        let mut clean = PathBuf::new();
        for comp in rel.components() {
            match comp {
                Component::Normal(p) => clean.push(p),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    bail!("backup archive contains unsafe path traversal");
                }
            }
        }
        if clean.as_os_str().is_empty() {
            continue;
        }
        let target = canonical_root.join(clean);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        entry.unpack(&target)?;
    }

    Ok(())
}

pub fn delete_backup(data_dir: &Path, server_id: Uuid, backup_id: Uuid) -> Result<()> {
    let archive_path = backup_file_path(data_dir, server_id, backup_id)?;
    if archive_path.exists() {
        fs::remove_file(archive_path)?;
    }
    Ok(())
}

fn compute_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_and_restore_roundtrip() {
        let tmp = std::env::temp_dir().join("kestrel-backup-test");
        let server_id = Uuid::new_v4();
        let backup_id = Uuid::new_v4();
        let srv_dir = tmp.join(server_id.to_string());
        fs::create_dir_all(&srv_dir).unwrap();
        fs::write(srv_dir.join("world.dat"), b"kestrel-world-data").unwrap();

        let (size, sha) = create_backup(&tmp, server_id, backup_id).unwrap();
        assert!(size > 0);
        assert_eq!(sha.len(), 64);

        // Wipe file and restore
        fs::remove_file(srv_dir.join("world.dat")).unwrap();
        assert!(!srv_dir.join("world.dat").exists());

        restore_backup(&tmp, server_id, backup_id).unwrap();
        let restored = fs::read_to_string(srv_dir.join("world.dat")).unwrap();
        assert_eq!(restored, "kestrel-world-data");

        delete_backup(&tmp, server_id, backup_id).unwrap();
        let _ = fs::remove_dir_all(&tmp);
    }
}

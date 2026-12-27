use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteFileRequest {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MkdirRequest {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameFileRequest {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressRequest {
    /// Directory where the archive will be created (relative to server root).
    pub root: String,
    /// Relative paths to include in the `.tar.gz` archive.
    pub files: Vec<String>,
    /// Optional output archive filename (defaults to `archive-<timestamp>.tar.gz`).
    #[serde(default)]
    pub archive_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompressRequest {
    /// Relative path of the `.tar.gz` or `.zip` file to extract.
    pub file: String,
    /// Relative destination directory (defaults to parent of `file`).
    #[serde(default)]
    pub destination: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpDetailsResponse {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub sftp_url: String,
}

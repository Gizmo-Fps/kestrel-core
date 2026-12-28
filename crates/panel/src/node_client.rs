use anyhow::{anyhow, Result};
use chrono::Utc;
use kestrel_shared::{
    admin::{DaemonBackupRequest, DaemonBackupResponse},
    auth::{sign_request, HEADER_NODE_ID, HEADER_SIGNATURE, HEADER_TIMESTAMP},
    files::{
        CompressRequest, DecompressRequest, FileEntry, MkdirRequest, RenameFileRequest,
        WriteFileRequest,
    },
    node::Node,
    protocol::{
        DaemonPowerRequest, DaemonServerCreateRequest, DaemonServerStatusResponse,
        DaemonSystemResponse,
    },
    server::{PowerAction, ServerSpec},
};
use reqwest::{Client, Method};
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone)]
pub struct NodeClient {
    http: Client,
}

impl NodeClient {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self { http })
    }

    async fn send_signed(
        &self,
        node: &Node,
        secret: &str,
        method: Method,
        path: &str,
        body: Vec<u8>,
    ) -> Result<reqwest::Response> {
        let ts = Utc::now().timestamp();
        let sig = sign_request(secret, ts, method.as_str(), path, &body);
        let url = format!("{}{}", node.base_url(), path);

        let mut req = self
            .http
            .request(method, &url)
            .header(HEADER_NODE_ID, node.id.to_string())
            .header(HEADER_TIMESTAMP, ts.to_string())
            .header(HEADER_SIGNATURE, sig);

        if !body.is_empty() {
            req = req
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body);
        }

        let resp = req.send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("daemon returned {}: {}", status, text));
        }

        Ok(resp)
    }

    pub async fn get_system_info(&self, node: &Node, secret: &str) -> Result<DaemonSystemResponse> {
        let resp = self
            .send_signed(node, secret, Method::GET, "/api/system", Vec::new())
            .await?;
        Ok(resp.json().await?)
    }

    pub async fn create_server(
        &self,
        node: &Node,
        secret: &str,
        spec: ServerSpec,
    ) -> Result<DaemonServerStatusResponse> {
        let body = serde_json::to_vec(&DaemonServerCreateRequest { spec })?;
        let resp = self
            .send_signed(node, secret, Method::POST, "/api/servers", body)
            .await?;
        Ok(resp.json().await?)
    }

    pub async fn power_action(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        action: PowerAction,
    ) -> Result<DaemonServerStatusResponse> {
        let path = format!("/api/servers/{}/power", server_id);
        let body = serde_json::to_vec(&DaemonPowerRequest { action })?;
        let resp = self
            .send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(resp.json().await?)
    }

    pub async fn send_command(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        command: &str,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/command", server_id);
        let body = serde_json::to_vec(&serde_json::json!({ "command": command }))?;
        self.send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(())
    }

    pub async fn delete_server(&self, node: &Node, secret: &str, server_id: Uuid) -> Result<()> {
        let path = format!("/api/servers/{}", server_id);
        self.send_signed(node, secret, Method::DELETE, &path, Vec::new())
            .await?;
        Ok(())
    }

    pub async fn list_files(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        rel_path: &str,
    ) -> Result<Vec<FileEntry>> {
        let path = format!(
            "/api/servers/{}/files?path={}",
            server_id,
            url_encode(rel_path)
        );
        let resp = self
            .send_signed(node, secret, Method::GET, &path, Vec::new())
            .await?;
        Ok(resp.json().await?)
    }

    pub async fn read_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        rel_path: &str,
    ) -> Result<String> {
        let path = format!(
            "/api/servers/{}/files/content?path={}",
            server_id,
            url_encode(rel_path)
        );
        let resp = self
            .send_signed(node, secret, Method::GET, &path, Vec::new())
            .await?;
        let val: serde_json::Value = resp.json().await?;
        Ok(val
            .get("content")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string())
    }

    pub async fn write_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        payload: &WriteFileRequest,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/files/content", server_id);
        let body = serde_json::to_vec(payload)?;
        self.send_signed(node, secret, Method::PUT, &path, body)
            .await?;
        Ok(())
    }

    pub async fn mkdir_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        payload: &MkdirRequest,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/files/mkdir", server_id);
        let body = serde_json::to_vec(payload)?;
        self.send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(())
    }

    pub async fn rename_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        payload: &RenameFileRequest,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/files/rename", server_id);
        let body = serde_json::to_vec(payload)?;
        self.send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(())
    }

    pub async fn delete_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        rel_path: &str,
    ) -> Result<()> {
        let path = format!(
            "/api/servers/{}/files?path={}",
            server_id,
            url_encode(rel_path)
        );
        self.send_signed(node, secret, Method::DELETE, &path, Vec::new())
            .await?;
        Ok(())
    }

    pub async fn compress_files(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        payload: &CompressRequest,
    ) -> Result<String> {
        let path = format!("/api/servers/{}/files/compress", server_id);
        let body = serde_json::to_vec(payload)?;
        let resp = self
            .send_signed(node, secret, Method::POST, &path, body)
            .await?;
        let val: serde_json::Value = resp.json().await?;
        Ok(val
            .get("archive")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string())
    }

    pub async fn decompress_files(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        payload: &DecompressRequest,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/files/decompress", server_id);
        let body = serde_json::to_vec(payload)?;
        self.send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(())
    }

    pub async fn create_backup(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        backup_id: Uuid,
    ) -> Result<DaemonBackupResponse> {
        let path = format!("/api/servers/{}/backups", server_id);
        let body = serde_json::to_vec(&DaemonBackupRequest { backup_id })?;
        let resp = self
            .send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(resp.json().await?)
    }

    pub async fn restore_backup(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        backup_id: Uuid,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/backups/{}/restore", server_id, backup_id);
        self.send_signed(node, secret, Method::POST, &path, Vec::new())
            .await?;
        Ok(())
    }

    pub async fn delete_backup(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        backup_id: Uuid,
    ) -> Result<()> {
        let path = format!("/api/servers/{}/backups/{}", server_id, backup_id);
        self.send_signed(node, secret, Method::DELETE, &path, Vec::new())
            .await?;
        Ok(())
    }

    pub async fn download_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        rel_path: &str,
    ) -> Result<Vec<u8>> {
        let path = format!(
            "/api/servers/{}/files/download?path={}",
            server_id,
            url_encode(rel_path)
        );
        let resp = self
            .send_signed(node, secret, Method::GET, &path, Vec::new())
            .await?;
        Ok(resp.bytes().await?.to_vec())
    }

    pub async fn upload_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        rel_path: &str,
        bytes: Vec<u8>,
    ) -> Result<()> {
        let path = format!(
            "/api/servers/{}/files/upload?path={}",
            server_id,
            url_encode(rel_path)
        );
        self.send_signed(node, secret, Method::POST, &path, bytes)
            .await?;
        Ok(())
    }

    pub async fn fetch_url_to_file(
        &self,
        node: &Node,
        secret: &str,
        server_id: Uuid,
        url: &str,
        rel_path: &str,
    ) -> Result<serde_json::Value> {
        let path = format!("/api/servers/{}/files/fetch-url", server_id);
        let body = serde_json::to_vec(&serde_json::json!({
            "url": url,
            "path": rel_path
        }))?;
        let resp = self
            .send_signed(node, secret, Method::POST, &path, body)
            .await?;
        Ok(resp.json().await?)
    }
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

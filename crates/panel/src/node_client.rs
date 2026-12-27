use anyhow::{anyhow, Result};
use chrono::Utc;
use kestrel_shared::{
    auth::{sign_request, HEADER_NODE_ID, HEADER_SIGNATURE, HEADER_TIMESTAMP},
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

    pub async fn delete_server(&self, node: &Node, secret: &str, server_id: Uuid) -> Result<()> {
        let path = format!("/api/servers/{}", server_id);
        self.send_signed(node, secret, Method::DELETE, &path, Vec::new())
            .await?;
        Ok(())
    }
}

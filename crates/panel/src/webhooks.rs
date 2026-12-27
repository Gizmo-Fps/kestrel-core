use anyhow::Result;
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::warn;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub id: Uuid,
    pub name: String,
    /// `discord`, `telegram`, or `generic`
    pub kind: String,
    pub url: String,
    pub events: Vec<String>,
    pub enabled: bool,
}

pub async fn send_webhook_notification(
    client: &Client,
    hook: &WebhookConfig,
    title: &str,
    description: &str,
    event: &str,
) -> Result<()> {
    let payload = match hook.kind.as_str() {
        "discord" => serde_json::json!({
            "username": "Kestrel Core",
            "embeds": [{
                "title": title,
                "description": description,
                "color": 16347926, // #F97316 Rust Orange
                "footer": { "text": format!("Kestrel Core · {}", event) },
                "timestamp": Utc::now().to_rfc3339()
            }]
        }),
        "telegram" => serde_json::json!({
            "text": format!("🦅 *Kestrel Core — {}*\n{}\n`{}`", title, description, event),
            "parse_mode": "Markdown"
        }),
        _ => serde_json::json!({
            "source": "kestrel-core",
            "event": event,
            "title": title,
            "description": description,
            "timestamp": Utc::now().to_rfc3339()
        }),
    };

    let resp = client.post(&hook.url).json(&payload).send().await?;
    if !resp.status().is_success() {
        warn!(webhook = %hook.name, status = %resp.status(), "Webhook delivery returned non-2xx");
    }
    Ok(())
}

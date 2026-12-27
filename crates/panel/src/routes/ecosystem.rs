use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use kestrel_shared::{
    auth::generate_secret_hex,
    egg::{EggTemplate, EggVariable},
    server::ServerSpec,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    auth::{require_admin, require_server_permission, AuthenticatedUser},
    routes::api_error,
    state::PanelState,
    webhooks::{send_webhook_notification, WebhookConfig},
};

pub fn router() -> Router<Arc<PanelState>> {
    Router::new()
        // Phase 6: Modrinth 1-click & Community Egg Catalog
        .route("/api/mods/search", get(search_modrinth))
        .route("/api/servers/{id}/mods/install", post(install_modrinth_mod))
        .route("/api/eggs/catalog", get(list_egg_catalog))
        .route("/api/eggs/catalog/install", post(install_catalog_egg))
        // Phase 7: Webhooks, S3 Cloud Backups & Server Migration
        .route(
            "/api/admin/webhooks",
            get(list_webhooks).post(create_webhook),
        )
        .route("/api/admin/webhooks/{id}", delete(delete_webhook))
        .route("/api/admin/webhooks/{id}/test", post(test_webhook))
        .route("/api/admin/s3", get(get_s3_config).put(save_s3_config))
        .route("/api/admin/servers/{id}/migrate", post(migrate_server))
        // Phase 8: Personal API Keys, Audit Logs & OAuth2 Config
        .route("/api/auth/api-keys", get(list_api_keys).post(create_api_key))
        .route("/api/auth/api-keys/{id}", delete(delete_api_key))
        .route("/api/admin/audit-logs", get(list_audit_logs))
        .route(
            "/api/admin/oauth",
            get(get_oauth_config).put(save_oauth_config),
        )
}

// =========================================================================
// Phase 6: Modrinth 1-Click Search & Install + Community Egg Catalog
// =========================================================================

#[derive(Debug, Deserialize)]
struct ModSearchQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    project_type: Option<String>,
}

async fn search_modrinth(Query(q): Query<ModSearchQuery>) -> impl IntoResponse {
    let client = reqwest::Client::builder()
        .user_agent("KestrelCore/1.0 (https://github.com/Gizmo-Fps/kestrel-core)")
        .build()
        .unwrap_or_default();

    let mut url = format!(
        "https://api.modrinth.com/v2/search?limit=12&query={}",
        q.q.replace(' ', "%20")
    );
    if let Some(pt) = q.project_type.as_deref().filter(|s| !s.is_empty()) {
        url.push_str(&format!("&facets=[[\"project_type:{}\"]]", pt));
    }

    match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json::<serde_json::Value>().await {
            Ok(data) => (StatusCode::OK, Json(data)).into_response(),
            Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
        },
        Ok(resp) => api_error(
            StatusCode::BAD_GATEWAY,
            format!("Modrinth returned {}", resp.status()),
        ),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct InstallModRequest {
    project_id: String,
    /// Target directory inside server (e.g. `plugins` or `mods`).
    #[serde(default = "default_plugins_dir")]
    target_dir: String,
}

fn default_plugins_dir() -> String {
    "plugins".to_string()
}

async fn install_modrinth_mod(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<InstallModRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_server_permission(&state, &user, server_id, "files.write").await {
        return resp;
    }
    let safe_project_id = match kestrel_shared::security::validate_safe_slug(&payload.project_id) {
        Ok(s) => s,
        Err(msg) => return api_error(StatusCode::BAD_REQUEST, msg),
    };
    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };
    let node_rec = match state.db.get_node_with_secret(server.node_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let client = reqwest::Client::builder()
        .user_agent("KestrelCore/1.0 (https://github.com/Gizmo-Fps/kestrel-core)")
        .build()
        .unwrap_or_default();

    let versions_url = format!(
        "https://api.modrinth.com/v2/project/{}/version",
        safe_project_id
    );
    let versions: Vec<serde_json::Value> = match client.get(&versions_url).send().await {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
        _ => return api_error(StatusCode::BAD_GATEWAY, "failed to fetch Modrinth versions"),
    };

    let Some(first_file) = versions
        .first()
        .and_then(|v| v.get("files"))
        .and_then(|f| f.as_array())
        .and_then(|arr| arr.first())
    else {
        return api_error(StatusCode::NOT_FOUND, "no downloadable file found on Modrinth");
    };

    let Some(file_url) = first_file.get("url").and_then(|v| v.as_str()) else {
        return api_error(StatusCode::BAD_GATEWAY, "missing Modrinth file URL");
    };
    let raw_filename = first_file
        .get("filename")
        .and_then(|v| v.as_str())
        .unwrap_or("plugin.jar");
    let filename = match kestrel_shared::security::sanitize_filename(raw_filename) {
        Ok(f) => f,
        Err(msg) => return api_error(StatusCode::BAD_GATEWAY, msg),
    };

    let rel_path = format!("{}/{}", payload.target_dir.trim_matches('/'), filename);
    match state
        .node_client
        .fetch_url_to_file(&node_rec.node, &node_rec.secret, server_id, file_url, &rel_path)
        .await
    {
        Ok(res) => {
            let _ = state
                .db
                .insert_audit_log(
                    &user.username,
                    "mod.install",
                    &server.name,
                    &format!("Installed {} into {}", filename, rel_path),
                )
                .await;
            (StatusCode::CREATED, Json(res)).into_response()
        }
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CatalogEggItem {
    slug: String,
    name: String,
    category: String,
    description: String,
    docker_image: String,
    startup_command: String,
    stop_command: String,
    variables: Vec<EggVariable>,
}

fn builtin_catalog() -> Vec<CatalogEggItem> {
    vec![
        CatalogEggItem {
            slug: "minecraft-purpur".into(),
            name: "Minecraft Purpur".into(),
            category: "Minecraft".into(),
            description: "Fork ultra-optimisé de PaperMC avec options avancées de performance.".into(),
            docker_image: "itzg/minecraft-server:java21".into(),
            startup_command: "java -Xms256M -Xmx{{SERVER_MEMORY}}M -jar server.jar --nogui".into(),
            stop_command: "stop".into(),
            variables: vec![EggVariable {
                name: "Type".into(),
                description: "Edition du serveur".into(),
                env_variable: "TYPE".into(),
                default_value: "PURPUR".into(),
                user_viewable: true,
                user_editable: true,
                rules: "required|string".into(),
            }],
        },
        CatalogEggItem {
            slug: "minecraft-fabric".into(),
            name: "Minecraft Fabric".into(),
            category: "Minecraft".into(),
            description: "Serveur moddé léger et moderne sous Fabric Loader.".into(),
            docker_image: "itzg/minecraft-server:java21".into(),
            startup_command: "java -Xms256M -Xmx{{SERVER_MEMORY}}M -jar fabric-server.jar nogui".into(),
            stop_command: "stop".into(),
            variables: vec![EggVariable {
                name: "Type".into(),
                description: "Loader".into(),
                env_variable: "TYPE".into(),
                default_value: "FABRIC".into(),
                user_viewable: true,
                user_editable: true,
                rules: "required|string".into(),
            }],
        },
        CatalogEggItem {
            slug: "minecraft-velocity".into(),
            name: "Velocity Proxy".into(),
            category: "Minecraft".into(),
            description: "Proxy Minecraft nouvelle génération ultra-rapide pour relier vos serveurs.".into(),
            docker_image: "itzg/mc-proxy:java21".into(),
            startup_command: "java -Xms128M -Xmx{{SERVER_MEMORY}}M -jar velocity.jar".into(),
            stop_command: "end".into(),
            variables: vec![],
        },
        CatalogEggItem {
            slug: "terraria-tshock".into(),
            name: "Terraria (TShock)".into(),
            category: "Jeux".into(),
            description: "Serveur Terraria dédié avec support des plugins TShock.".into(),
            docker_image: "ryshe/terraria:latest".into(),
            startup_command: "mono TerrariaServer.exe -port 7777".into(),
            stop_command: "exit".into(),
            variables: vec![],
        },
        CatalogEggItem {
            slug: "valheim".into(),
            name: "Valheim Dedicated".into(),
            category: "Jeux".into(),
            description: "Serveur dédié Valheim prêt pour votre communauté.".into(),
            docker_image: "lloesche/valheim-server:latest".into(),
            startup_command: "./start_server.sh".into(),
            stop_command: "^C".into(),
            variables: vec![],
        },
        CatalogEggItem {
            slug: "rust-game".into(),
            name: "Rust Game Server".into(),
            category: "Jeux".into(),
            description: "Serveur dédié Rust (Facepunch) avec support Oxide/uMod.".into(),
            docker_image: "didstopia/rust-server:latest".into(),
            startup_command: "./RustDedicated -batchmode".into(),
            stop_command: "quit".into(),
            variables: vec![],
        },
        CatalogEggItem {
            slug: "redis-cache".into(),
            name: "Valkey / Redis".into(),
            category: "Services".into(),
            description: "Base clé-valeur ultra-rapide en mémoire pour vos bots et plugins.".into(),
            docker_image: "valkey/valkey:8-alpine".into(),
            startup_command: "valkey-server --appendonly yes".into(),
            stop_command: "^C".into(),
            variables: vec![],
        },
    ]
}

async fn list_egg_catalog() -> impl IntoResponse {
    (StatusCode::OK, Json(builtin_catalog()))
}

#[derive(Debug, Deserialize)]
struct InstallCatalogRequest {
    slug: String,
}

async fn install_catalog_egg(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<InstallCatalogRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let Some(item) = builtin_catalog()
        .into_iter()
        .find(|e| e.slug == payload.slug)
    else {
        return api_error(StatusCode::NOT_FOUND, "catalog egg not found");
    };

    let egg = EggTemplate {
        id: Uuid::new_v4(),
        name: item.name.clone(),
        author: "Kestrel Catalog".into(),
        description: item.description,
        docker_image: item.docker_image,
        startup_command: item.startup_command,
        stop_command: item.stop_command,
        variables: item.variables,
        created_at: Utc::now(),
    };

    if let Err(err) = state.db.insert_egg(&egg).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    let _ = state
        .db
        .insert_audit_log(&user.username, "egg.catalog_install", &egg.name, &payload.slug)
        .await;

    (StatusCode::CREATED, Json(egg)).into_response()
}

// =========================================================================
// Phase 7: Webhooks (Discord/Telegram), S3 Cloud Backups & Server Migration
// =========================================================================

async fn list_webhooks(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    match state.db.list_webhooks().await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct CreateWebhookRequest {
    name: String,
    kind: String,
    url: String,
    #[serde(default)]
    events: Vec<String>,
}

async fn create_webhook(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateWebhookRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if let Err(msg) = kestrel_shared::security::validate_external_https_url(&payload.url) {
        return api_error(StatusCode::BAD_REQUEST, msg);
    }

    let hook = WebhookConfig {
        id: Uuid::new_v4(),
        name: payload.name,
        kind: payload.kind,
        url: payload.url,
        events: if payload.events.is_empty() {
            vec!["server.power".into(), "backup.created".into(), "node.offline".into()]
        } else {
            payload.events
        },
        enabled: true,
    };

    if let Err(err) = state.db.insert_webhook(&hook).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }
    let _ = state
        .db
        .insert_audit_log(&user.username, "webhook.create", &hook.name, &hook.kind)
        .await;
    (StatusCode::CREATED, Json(hook)).into_response()
}

async fn delete_webhook(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    match state.db.delete_webhook(id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "webhook not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn test_webhook(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let hooks = state.db.list_webhooks().await.unwrap_or_default();
    let Some(hook) = hooks.into_iter().find(|h| h.id == id) else {
        return api_error(StatusCode::NOT_FOUND, "webhook not found");
    };

    let client = reqwest::Client::new();
    match send_webhook_notification(
        &client,
        &hook,
        "Test de connexion Kestrel Core",
        "Votre webhook est correctement relié au cluster Kestrel Core.",
        "webhook.test",
    )
    .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

async fn get_s3_config(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let val = state
        .db
        .get_setting("s3_backups")
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            serde_json::json!({
                "enabled": false,
                "endpoint": "",
                "region": "auto",
                "bucket": "",
                "access_key": "",
                "retention_days": 14
            })
        });
    (StatusCode::OK, Json(val)).into_response()
}

async fn save_s3_config(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if let Err(err) = state.db.set_setting("s3_backups", &payload).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }
    let _ = state
        .db
        .insert_audit_log(&user.username, "s3.config_update", "s3_backups", "Updated S3 settings")
        .await;
    (StatusCode::OK, Json(payload)).into_response()
}

#[derive(Debug, Deserialize)]
struct MigrateServerRequest {
    target_node_id: Uuid,
}

async fn migrate_server(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(server_id): Path<Uuid>,
    Json(payload): Json<MigrateServerRequest>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let server = match state.db.get_server(server_id).await {
        Ok(Some(s)) => s,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "server not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };
    let target_node = match state.db.get_node_with_secret(payload.target_node_id).await {
        Ok(Some(n)) => n,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "target node not found"),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    let spec = ServerSpec {
        id: server.id,
        name: server.name.clone(),
        image: server.image.clone(),
        startup_command: server.startup_command.clone(),
        env: server.env.clone(),
        limits: server.limits.clone(),
        ports: server.ports.clone(),
    };

    // Provision on destination node
    if let Err(err) = state
        .node_client
        .create_server(&target_node.node, &target_node.secret, spec)
        .await
    {
        return api_error(
            StatusCode::BAD_GATEWAY,
            format!("destination node provisioning failed: {}", err),
        );
    }

    // Update node assignment in DB
    if let Err(err) = state
        .db
        .update_server_node(server_id, payload.target_node_id)
        .await
    {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    let _ = state
        .db
        .insert_audit_log(
            &user.username,
            "server.migrate",
            &server.name,
            &format!("Migrated to node {}", target_node.node.name),
        )
        .await;

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "migrated": true,
            "server_id": server_id,
            "target_node_id": payload.target_node_id
        })),
    )
        .into_response()
}

// =========================================================================
// Phase 8: Personal API Keys, Audit Logs & OAuth2 Config
// =========================================================================

async fn list_api_keys(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    match state.db.list_api_keys(user.user_id).await {
        Ok(keys) => (StatusCode::OK, Json(keys)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct CreateApiKeyRequest {
    name: String,
}

async fn create_api_key(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateApiKeyRequest>,
) -> impl IntoResponse {
    if payload.name.trim().is_empty() {
        return api_error(StatusCode::BAD_REQUEST, "key name is required");
    }
    let raw_key = format!("kc_{}", generate_secret_hex());
    let prefix = raw_key[..11].to_string();
    let key_hash = hex::encode(Sha256::digest(raw_key.as_bytes()));
    let id = Uuid::new_v4();

    if let Err(err) = state
        .db
        .insert_api_key(id, user.user_id, payload.name.trim(), &prefix, &key_hash)
        .await
    {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }

    let _ = state
        .db
        .insert_audit_log(&user.username, "apikey.create", payload.name.trim(), &prefix)
        .await;

    (
        StatusCode::CREATED,
        Json(serde_json::json!({
            "id": id,
            "name": payload.name.trim(),
            "prefix": prefix,
            "secret_key": raw_key
        })),
    )
        .into_response()
}

async fn delete_api_key(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    match state.db.delete_api_key(user.user_id, id).await {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "API key not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn list_audit_logs(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    match state.db.list_audit_logs(100).await {
        Ok(logs) => (StatusCode::OK, Json(logs)).into_response(),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn get_oauth_config(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    let val = state
        .db
        .get_setting("oauth2")
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            serde_json::json!({
                "discord_enabled": false,
                "discord_client_id": "",
                "github_enabled": false,
                "github_client_id": ""
            })
        });
    (StatusCode::OK, Json(val)).into_response()
}

async fn save_oauth_config(
    State(state): State<Arc<PanelState>>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    if let Err(resp) = require_admin(&user) {
        return resp;
    }
    if let Err(err) = state.db.set_setting("oauth2", &payload).await {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string());
    }
    let _ = state
        .db
        .insert_audit_log(&user.username, "oauth.config_update", "oauth2", "Updated OAuth2 providers")
        .await;
    (StatusCode::OK, Json(payload)).into_response()
}

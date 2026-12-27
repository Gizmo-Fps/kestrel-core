use anyhow::Result;
use chrono::{DateTime, Utc};
use kestrel_shared::{
    node::{Node, NodeStatus},
    server::{PortMapping, ResourceLimits, Server, ServerState},
};
use sqlx::{sqlite::SqlitePoolOptions, Row, SqlitePool};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

#[derive(Debug, Clone)]
pub struct NodeRecord {
    pub node: Node,
    pub secret: String,
}

impl Database {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await?;

        // Enable WAL mode for high concurrency and enforce foreign keys
        sqlx::query("PRAGMA journal_mode = WAL;")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA foreign_keys = ON;")
            .execute(&pool)
            .await?;

        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    async fn migrate(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS nodes (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                fqdn TEXT NOT NULL,
                scheme TEXT NOT NULL DEFAULT 'https',
                daemon_port INTEGER NOT NULL DEFAULT 8443,
                memory_mb INTEGER NOT NULL,
                disk_mb INTEGER NOT NULL,
                secret TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'offline',
                last_seen_at TEXT,
                created_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS servers (
                id TEXT PRIMARY KEY NOT NULL,
                node_id TEXT NOT NULL,
                name TEXT NOT NULL,
                image TEXT NOT NULL,
                startup_command_json TEXT NOT NULL,
                env_json TEXT NOT NULL,
                limits_json TEXT NOT NULL,
                ports_json TEXT NOT NULL,
                state TEXT NOT NULL DEFAULT 'offline',
                created_at TEXT NOT NULL,
                FOREIGN KEY (node_id) REFERENCES nodes(id) ON DELETE RESTRICT
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn insert_node(&self, node: &Node, secret: &str) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO nodes (id, name, fqdn, scheme, daemon_port, memory_mb, disk_mb, secret, status, last_seen_at, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            "#,
        )
        .bind(node.id.to_string())
        .bind(&node.name)
        .bind(&node.fqdn)
        .bind(&node.scheme)
        .bind(node.daemon_port as i64)
        .bind(node.memory_mb as i64)
        .bind(node.disk_mb as i64)
        .bind(secret)
        .bind(status_to_str(node.status))
        .bind(node.last_seen_at.map(|t| t.to_rfc3339()))
        .bind(node.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_nodes(&self) -> Result<Vec<Node>> {
        let rows = sqlx::query(
            "SELECT id, name, fqdn, scheme, daemon_port, memory_mb, disk_mb, status, last_seen_at, created_at FROM nodes ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_node).collect()
    }

    pub async fn get_node_with_secret(&self, id: Uuid) -> Result<Option<NodeRecord>> {
        let row = sqlx::query(
            "SELECT id, name, fqdn, scheme, daemon_port, memory_mb, disk_mb, secret, status, last_seen_at, created_at FROM nodes WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let secret: String = r.try_get("secret")?;
                let node = row_to_node(r)?;
                Ok(Some(NodeRecord { node, secret }))
            }
            None => Ok(None),
        }
    }

    pub async fn update_node_status(&self, id: Uuid, status: NodeStatus) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query("UPDATE nodes SET status = ?1, last_seen_at = ?2 WHERE id = ?3")
            .bind(status_to_str(status))
            .bind(now)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_node(&self, id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM nodes WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn insert_server(&self, server: &Server) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO servers (id, node_id, name, image, startup_command_json, env_json, limits_json, ports_json, state, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
        )
        .bind(server.id.to_string())
        .bind(server.node_id.to_string())
        .bind(&server.name)
        .bind(&server.image)
        .bind(serde_json::to_string(&server.startup_command)?)
        .bind(serde_json::to_string(&server.env)?)
        .bind(serde_json::to_string(&server.limits)?)
        .bind(serde_json::to_string(&server.ports)?)
        .bind(server_state_to_str(server.state))
        .bind(server.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_servers(&self) -> Result<Vec<Server>> {
        let rows = sqlx::query(
            "SELECT id, node_id, name, image, startup_command_json, env_json, limits_json, ports_json, state, created_at FROM servers ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_server).collect()
    }

    pub async fn get_server(&self, id: Uuid) -> Result<Option<Server>> {
        let row = sqlx::query(
            "SELECT id, node_id, name, image, startup_command_json, env_json, limits_json, ports_json, state, created_at FROM servers WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_server).transpose()
    }

    pub async fn update_server_state(&self, id: Uuid, state: ServerState) -> Result<()> {
        sqlx::query("UPDATE servers SET state = ?1 WHERE id = ?2")
            .bind(server_state_to_str(state))
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_server(&self, id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM servers WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }
}

fn row_to_node(r: sqlx::sqlite::SqliteRow) -> Result<Node> {
    let id: String = r.try_get("id")?;
    let status_str: String = r.try_get("status")?;
    let last_seen_str: Option<String> = r.try_get("last_seen_at")?;
    let created_str: String = r.try_get("created_at")?;

    Ok(Node {
        id: Uuid::parse_str(&id)?,
        name: r.try_get("name")?,
        fqdn: r.try_get("fqdn")?,
        scheme: r.try_get("scheme")?,
        daemon_port: r.try_get::<i64, _>("daemon_port")? as u16,
        memory_mb: r.try_get::<i64, _>("memory_mb")? as u64,
        disk_mb: r.try_get::<i64, _>("disk_mb")? as u64,
        status: str_to_status(&status_str),
        last_seen_at: last_seen_str
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc)),
        created_at: DateTime::parse_from_rfc3339(&created_str)?.with_timezone(&Utc),
    })
}

fn row_to_server(r: sqlx::sqlite::SqliteRow) -> Result<Server> {
    let id: String = r.try_get("id")?;
    let node_id: String = r.try_get("node_id")?;
    let startup_json: String = r.try_get("startup_command_json")?;
    let env_json: String = r.try_get("env_json")?;
    let limits_json: String = r.try_get("limits_json")?;
    let ports_json: String = r.try_get("ports_json")?;
    let state_str: String = r.try_get("state")?;
    let created_str: String = r.try_get("created_at")?;

    Ok(Server {
        id: Uuid::parse_str(&id)?,
        node_id: Uuid::parse_str(&node_id)?,
        name: r.try_get("name")?,
        image: r.try_get("image")?,
        startup_command: serde_json::from_str::<Vec<String>>(&startup_json)?,
        env: serde_json::from_str::<BTreeMap<String, String>>(&env_json)?,
        limits: serde_json::from_str::<ResourceLimits>(&limits_json)?,
        ports: serde_json::from_str::<Vec<PortMapping>>(&ports_json)?,
        state: str_to_server_state(&state_str),
        created_at: DateTime::parse_from_rfc3339(&created_str)?.with_timezone(&Utc),
    })
}

fn status_to_str(status: NodeStatus) -> &'static str {
    match status {
        NodeStatus::Online => "online",
        NodeStatus::Offline => "offline",
        NodeStatus::Degraded => "degraded",
    }
}

fn str_to_status(s: &str) -> NodeStatus {
    match s {
        "online" => NodeStatus::Online,
        "degraded" => NodeStatus::Degraded,
        _ => NodeStatus::Offline,
    }
}

fn server_state_to_str(state: ServerState) -> &'static str {
    match state {
        ServerState::Installing => "installing",
        ServerState::Offline => "offline",
        ServerState::Starting => "starting",
        ServerState::Running => "running",
        ServerState::Stopping => "stopping",
        ServerState::Crashed => "crashed",
    }
}

fn str_to_server_state(s: &str) -> ServerState {
    match s {
        "installing" => ServerState::Installing,
        "starting" => ServerState::Starting,
        "running" => ServerState::Running,
        "stopping" => ServerState::Stopping,
        "crashed" => ServerState::Crashed,
        _ => ServerState::Offline,
    }
}

use crate::webhooks::WebhookConfig;
use anyhow::Result;
use chrono::{DateTime, Utc};
use kestrel_shared::{
    admin::{NodeAllocation, ScheduleAction, ServerBackup, ServerSchedule, ServerSubuser},
    egg::{EggTemplate, EggVariable},
    node::{Node, NodeStatus},
    protocol::UserPublic,
    server::{PortMapping, ResourceLimits, Server, ServerState},
};
use sqlx::{sqlite::SqlitePoolOptions, Row, SqlitePool};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GuestLinkRecord {
    pub id: Uuid,
    pub server_id: Uuid,
    pub token: String,
    pub label: String,
    pub created_by: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuditLogEntry {
    pub id: Uuid,
    pub actor_username: String,
    pub action: String,
    pub target: String,
    pub details: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ApiKeyPublic {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub prefix: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct NodeRecord {
    pub node: Node,
    pub secret: String,
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub role: String,
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    pub avatar_url: Option<String>,
}

impl UserRecord {
    pub fn to_public(&self) -> UserPublic {
        UserPublic {
            id: self.id,
            username: self.username.clone(),
            email: self.email.clone(),
            role: self.role.clone(),
            totp_enabled: self.totp_enabled,
            avatar_url: self.avatar_url.clone(),
        }
    }
}

impl Database {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await?;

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
            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY NOT NULL,
                username TEXT UNIQUE NOT NULL,
                email TEXT UNIQUE NOT NULL,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'user',
                totp_secret TEXT,
                totp_enabled INTEGER NOT NULL DEFAULT 0,
                avatar_url TEXT,
                created_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        // Safe migration for existing databases created before avatar_url existed
        let _ = sqlx::query("ALTER TABLE users ADD COLUMN avatar_url TEXT;")
            .execute(&self.pool)
            .await;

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

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS eggs (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                author TEXT NOT NULL,
                description TEXT NOT NULL,
                docker_image TEXT NOT NULL,
                startup_command TEXT NOT NULL,
                stop_command TEXT NOT NULL,
                variables_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS server_subusers (
                id TEXT PRIMARY KEY NOT NULL,
                server_id TEXT NOT NULL,
                user_id TEXT NOT NULL,
                permissions_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                UNIQUE(server_id, user_id),
                FOREIGN KEY (server_id) REFERENCES servers(id) ON DELETE CASCADE,
                FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS server_backups (
                id TEXT PRIMARY KEY NOT NULL,
                server_id TEXT NOT NULL,
                name TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (server_id) REFERENCES servers(id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS server_schedules (
                id TEXT PRIMARY KEY NOT NULL,
                server_id TEXT NOT NULL,
                name TEXT NOT NULL,
                interval_minutes INTEGER NOT NULL,
                action_json TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                last_run_at TEXT,
                created_at TEXT NOT NULL,
                FOREIGN KEY (server_id) REFERENCES servers(id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS node_allocations (
                id TEXT PRIMARY KEY NOT NULL,
                node_id TEXT NOT NULL,
                server_id TEXT,
                ip TEXT NOT NULL,
                port INTEGER NOT NULL,
                is_primary INTEGER NOT NULL DEFAULT 0,
                notes TEXT NOT NULL DEFAULT '',
                UNIQUE(node_id, ip, port),
                FOREIGN KEY (node_id) REFERENCES nodes(id) ON DELETE CASCADE,
                FOREIGN KEY (server_id) REFERENCES servers(id) ON DELETE SET NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS audit_logs (
                id TEXT PRIMARY KEY NOT NULL,
                actor_username TEXT NOT NULL,
                action TEXT NOT NULL,
                target TEXT NOT NULL,
                details TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS webhooks (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                url TEXT NOT NULL,
                events_json TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS api_keys (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT NOT NULL,
                name TEXT NOT NULL,
                prefix TEXT NOT NULL,
                key_hash TEXT UNIQUE NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS panel_settings (
                key TEXT PRIMARY KEY NOT NULL,
                value_json TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS guest_links (
                id TEXT PRIMARY KEY NOT NULL,
                server_id TEXT NOT NULL,
                token TEXT UNIQUE NOT NULL,
                label TEXT NOT NULL,
                created_by TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (server_id) REFERENCES servers(id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS server_subdomains (
                id TEXT PRIMARY KEY NOT NULL,
                server_id TEXT UNIQUE NOT NULL,
                subdomain TEXT NOT NULL,
                domain TEXT NOT NULL,
                fqdn TEXT UNIQUE NOT NULL,
                target_ip TEXT NOT NULL,
                target_port INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (server_id) REFERENCES servers(id) ON DELETE CASCADE
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        self.seed_default_eggs().await?;
        Ok(())
    }

    async fn seed_default_eggs(&self) -> Result<()> {
        let row = sqlx::query("SELECT COUNT(*) as cnt FROM eggs")
            .fetch_one(&self.pool)
            .await?;
        let count: i64 = row.try_get("cnt")?;
        if count > 0 {
            return Ok(());
        }

        let defaults = vec![
            EggTemplate {
                id: Uuid::new_v4(),
                name: "Minecraft Paper".into(),
                author: "Kestrel Core".into(),
                description: "Serveur Minecraft haute performance basé sur PaperMC.".into(),
                docker_image: "itzg/minecraft-server:java21".into(),
                startup_command: "java -Xms256M -Xmx{{SERVER_MEMORY}}M -jar server.jar --nogui".into(),
                stop_command: "stop".into(),
                variables: vec![
                    EggVariable {
                        name: "EULA".into(),
                        description: "Accepter l'EULA Minecraft".into(),
                        env_variable: "EULA".into(),
                        default_value: "TRUE".into(),
                        user_viewable: true,
                        user_editable: true,
                        rules: "required|string".into(),
                    },
                    EggVariable {
                        name: "Type".into(),
                        description: "Type de serveur (PAPER, PURPUR, VANILLA)".into(),
                        env_variable: "TYPE".into(),
                        default_value: "PAPER".into(),
                        user_viewable: true,
                        user_editable: true,
                        rules: "required|string".into(),
                    },
                ],
                created_at: Utc::now(),
            },
            EggTemplate {
                id: Uuid::new_v4(),
                name: "Node.js / Bot Discord".into(),
                author: "Kestrel Core".into(),
                description: "Runtime Node.js 22 léger pour bots Discord et APIs.".into(),
                docker_image: "node:22-alpine".into(),
                startup_command: "node {{MAIN_FILE}}".into(),
                stop_command: "^C".into(),
                variables: vec![EggVariable {
                    name: "Fichier principal".into(),
                    description: "Point d'entrée JS/TS".into(),
                    env_variable: "MAIN_FILE".into(),
                    default_value: "index.js".into(),
                    user_viewable: true,
                    user_editable: true,
                    rules: "required|string".into(),
                }],
                created_at: Utc::now(),
            },
            EggTemplate {
                id: Uuid::new_v4(),
                name: "Python Application".into(),
                author: "Kestrel Core".into(),
                description: "Environnement Python 3.12 isolé pour bots et services.".into(),
                docker_image: "python:3.12-slim".into(),
                startup_command: "python {{MAIN_FILE}}".into(),
                stop_command: "^C".into(),
                variables: vec![EggVariable {
                    name: "Script Python".into(),
                    description: "Script à exécuter au démarrage".into(),
                    env_variable: "MAIN_FILE".into(),
                    default_value: "main.py".into(),
                    user_viewable: true,
                    user_editable: true,
                    rules: "required|string".into(),
                }],
                created_at: Utc::now(),
            },
        ];

        for egg in defaults {
            self.insert_egg(&egg).await?;
        }
        Ok(())
    }

    // ---- Eggs / Templates ----

    pub async fn insert_egg(&self, egg: &EggTemplate) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO eggs (id, name, author, description, docker_image, startup_command, stop_command, variables_json, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
        )
        .bind(egg.id.to_string())
        .bind(&egg.name)
        .bind(&egg.author)
        .bind(&egg.description)
        .bind(&egg.docker_image)
        .bind(&egg.startup_command)
        .bind(&egg.stop_command)
        .bind(serde_json::to_string(&egg.variables)?)
        .bind(egg.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_eggs(&self) -> Result<Vec<EggTemplate>> {
        let rows = sqlx::query(
            "SELECT id, name, author, description, docker_image, startup_command, stop_command, variables_json, created_at FROM eggs ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_egg).collect()
    }

    pub async fn delete_egg(&self, id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM eggs WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Users ----

    pub async fn count_users(&self) -> Result<i64> {
        let row = sqlx::query("SELECT COUNT(*) as cnt FROM users")
            .fetch_one(&self.pool)
            .await?;
        Ok(row.try_get("cnt")?)
    }

    pub async fn insert_user(
        &self,
        id: Uuid,
        username: &str,
        email: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO users (id, username, email, password_hash, role, totp_enabled, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)
            "#,
        )
        .bind(id.to_string())
        .bind(username)
        .bind(email)
        .bind(password_hash)
        .bind(role)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_user_by_username(&self, username: &str) -> Result<Option<UserRecord>> {
        let row = sqlx::query(
            "SELECT id, username, email, password_hash, role, totp_secret, totp_enabled, avatar_url FROM users WHERE username = ?1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_user).transpose()
    }

    pub async fn get_user_by_id(&self, id: Uuid) -> Result<Option<UserRecord>> {
        let row = sqlx::query(
            "SELECT id, username, email, password_hash, role, totp_secret, totp_enabled, avatar_url FROM users WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_user).transpose()
    }

    pub async fn update_user_profile(
        &self,
        user_id: Uuid,
        username: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<()> {
        if let Some(name) = username {
            sqlx::query("UPDATE users SET username = ?1 WHERE id = ?2")
                .bind(name)
                .bind(user_id.to_string())
                .execute(&self.pool)
                .await?;
        }
        if let Some(avatar) = avatar_url {
            let val: Option<&str> = if avatar.trim().is_empty() {
                None
            } else {
                Some(avatar)
            };
            sqlx::query("UPDATE users SET avatar_url = ?1 WHERE id = ?2")
                .bind(val)
                .bind(user_id.to_string())
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    pub async fn update_user_password(&self, user_id: Uuid, password_hash: &str) -> Result<()> {
        sqlx::query("UPDATE users SET password_hash = ?1 WHERE id = ?2")
            .bind(password_hash)
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn update_user_email(&self, user_id: Uuid, email: &str) -> Result<u64> {
        let res = sqlx::query("UPDATE users SET email = ?1 WHERE id = ?2")
            .bind(email)
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn set_totp_secret(&self, user_id: Uuid, secret: &str) -> Result<()> {
        sqlx::query("UPDATE users SET totp_secret = ?1 WHERE id = ?2")
            .bind(secret)
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_totp_enabled(&self, user_id: Uuid, enabled: bool) -> Result<()> {
        sqlx::query("UPDATE users SET totp_enabled = ?1 WHERE id = ?2")
            .bind(if enabled { 1_i64 } else { 0_i64 })
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn list_users(&self) -> Result<Vec<UserPublic>> {
        let rows = sqlx::query(
            "SELECT id, username, email, password_hash, role, totp_secret, totp_enabled, avatar_url FROM users ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .filter_map(|r| row_to_user(r).ok())
            .map(|u| u.to_public())
            .collect())
    }

    pub async fn update_user_role(&self, user_id: Uuid, role: &str) -> Result<u64> {
        let res = sqlx::query("UPDATE users SET role = ?1 WHERE id = ?2")
            .bind(role)
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn delete_user(&self, user_id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM users WHERE id = ?1")
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Nodes ----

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

    // ---- Servers ----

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

    // ---- Subusers (RBAC) ----

    pub async fn list_subusers(&self, server_id: Uuid) -> Result<Vec<ServerSubuser>> {
        let rows = sqlx::query(
            r#"
            SELECT s.id, s.server_id, s.user_id, u.username, u.email, s.permissions_json, s.created_at
            FROM server_subusers s
            INNER JOIN users u ON u.id = s.user_id
            WHERE s.server_id = ?1
            ORDER BY s.created_at DESC
            "#,
        )
        .bind(server_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_subuser).collect()
    }

    pub async fn insert_subuser(
        &self,
        id: Uuid,
        server_id: Uuid,
        user_id: Uuid,
        permissions: &[String],
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO server_subusers (id, server_id, user_id, permissions_json, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
        )
        .bind(id.to_string())
        .bind(server_id.to_string())
        .bind(user_id.to_string())
        .bind(serde_json::to_string(permissions)?)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_subuser(&self, server_id: Uuid, subuser_id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM server_subusers WHERE id = ?1 AND server_id = ?2")
            .bind(subuser_id.to_string())
            .bind(server_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn user_has_server_permission(
        &self,
        user_id: Uuid,
        server_id: Uuid,
        permission: &str,
    ) -> Result<bool> {
        let row = sqlx::query(
            "SELECT permissions_json FROM server_subusers WHERE user_id = ?1 AND server_id = ?2",
        )
        .bind(user_id.to_string())
        .bind(server_id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        let Some(r) = row else {
            return Ok(false);
        };
        let perms_json: String = r.try_get("permissions_json")?;
        let perms: Vec<String> = serde_json::from_str(&perms_json).unwrap_or_default();
        Ok(perms.iter().any(|p| p == permission))
    }

    pub async fn list_servers_for_user(&self, user_id: Uuid) -> Result<Vec<Server>> {
        let rows = sqlx::query(
            r#"
            SELECT s.id, s.node_id, s.name, s.image, s.startup_command_json, s.env_json, s.limits_json, s.ports_json, s.state, s.created_at
            FROM servers s
            INNER JOIN server_subusers su ON su.server_id = s.id
            WHERE su.user_id = ?1
            ORDER BY s.created_at DESC
            "#,
        )
        .bind(user_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_server).collect()
    }

    // ---- Backups ----

    pub async fn insert_backup(&self, backup: &ServerBackup) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO server_backups (id, server_id, name, size_bytes, sha256, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
        )
        .bind(backup.id.to_string())
        .bind(backup.server_id.to_string())
        .bind(&backup.name)
        .bind(backup.size_bytes as i64)
        .bind(&backup.sha256)
        .bind(backup.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_backups(&self, server_id: Uuid) -> Result<Vec<ServerBackup>> {
        let rows = sqlx::query(
            "SELECT id, server_id, name, size_bytes, sha256, created_at FROM server_backups WHERE server_id = ?1 ORDER BY created_at DESC",
        )
        .bind(server_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_backup).collect()
    }

    pub async fn delete_backup(&self, server_id: Uuid, backup_id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM server_backups WHERE id = ?1 AND server_id = ?2")
            .bind(backup_id.to_string())
            .bind(server_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Schedules ----

    pub async fn insert_schedule(&self, sched: &ServerSchedule) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO server_schedules (id, server_id, name, interval_minutes, action_json, enabled, last_run_at, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
        )
        .bind(sched.id.to_string())
        .bind(sched.server_id.to_string())
        .bind(&sched.name)
        .bind(sched.interval_minutes as i64)
        .bind(serde_json::to_string(&sched.action)?)
        .bind(if sched.enabled { 1_i64 } else { 0_i64 })
        .bind(sched.last_run_at.map(|t| t.to_rfc3339()))
        .bind(sched.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_schedules(&self, server_id: Uuid) -> Result<Vec<ServerSchedule>> {
        let rows = sqlx::query(
            "SELECT id, server_id, name, interval_minutes, action_json, enabled, last_run_at, created_at FROM server_schedules WHERE server_id = ?1 ORDER BY created_at DESC",
        )
        .bind(server_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_schedule).collect()
    }

    pub async fn list_all_enabled_schedules(&self) -> Result<Vec<ServerSchedule>> {
        let rows = sqlx::query(
            "SELECT id, server_id, name, interval_minutes, action_json, enabled, last_run_at, created_at FROM server_schedules WHERE enabled = 1",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_schedule).collect()
    }

    pub async fn get_schedule(&self, id: Uuid) -> Result<Option<ServerSchedule>> {
        let row = sqlx::query(
            "SELECT id, server_id, name, interval_minutes, action_json, enabled, last_run_at, created_at FROM server_schedules WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_schedule).transpose()
    }

    pub async fn touch_schedule_last_run(&self, id: Uuid) -> Result<()> {
        sqlx::query("UPDATE server_schedules SET last_run_at = ?1 WHERE id = ?2")
            .bind(Utc::now().to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_schedule(&self, server_id: Uuid, schedule_id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM server_schedules WHERE id = ?1 AND server_id = ?2")
            .bind(schedule_id.to_string())
            .bind(server_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Allocations (IP / Ports) ----

    pub async fn insert_allocation(&self, alloc: &NodeAllocation) -> Result<()> {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO node_allocations (id, node_id, server_id, ip, port, is_primary, notes)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(alloc.id.to_string())
        .bind(alloc.node_id.to_string())
        .bind(alloc.server_id.map(|u| u.to_string()))
        .bind(&alloc.ip)
        .bind(alloc.port as i64)
        .bind(if alloc.is_primary { 1_i64 } else { 0_i64 })
        .bind(&alloc.notes)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_node_allocations(&self, node_id: Uuid) -> Result<Vec<NodeAllocation>> {
        let rows = sqlx::query(
            "SELECT id, node_id, server_id, ip, port, is_primary, notes FROM node_allocations WHERE node_id = ?1 ORDER BY ip, port",
        )
        .bind(node_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_allocation).collect()
    }

    pub async fn list_server_allocations(&self, server_id: Uuid) -> Result<Vec<NodeAllocation>> {
        let rows = sqlx::query(
            "SELECT id, node_id, server_id, ip, port, is_primary, notes FROM node_allocations WHERE server_id = ?1 ORDER BY is_primary DESC, port",
        )
        .bind(server_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_allocation).collect()
    }

    pub async fn assign_allocation(&self, alloc_id: Uuid, server_id: Uuid) -> Result<u64> {
        let existing = self.list_server_allocations(server_id).await?;
        let is_primary = if existing.is_empty() { 1_i64 } else { 0_i64 };
        let res = sqlx::query(
            "UPDATE node_allocations SET server_id = ?1, is_primary = ?2 WHERE id = ?3 AND server_id IS NULL",
        )
        .bind(server_id.to_string())
        .bind(is_primary)
        .bind(alloc_id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn unassign_allocation(&self, alloc_id: Uuid, server_id: Uuid) -> Result<u64> {
        let res = sqlx::query(
            "UPDATE node_allocations SET server_id = NULL, is_primary = 0 WHERE id = ?1 AND server_id = ?2",
        )
        .bind(alloc_id.to_string())
        .bind(server_id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn delete_allocation(&self, node_id: Uuid, alloc_id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM node_allocations WHERE id = ?1 AND node_id = ?2")
            .bind(alloc_id.to_string())
            .bind(node_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn update_server_node(&self, server_id: Uuid, new_node_id: Uuid) -> Result<u64> {
        let res = sqlx::query("UPDATE servers SET node_id = ?1 WHERE id = ?2")
            .bind(new_node_id.to_string())
            .bind(server_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Audit Logs ----

    pub async fn insert_audit_log(
        &self,
        actor_username: &str,
        action: &str,
        target: &str,
        details: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO audit_logs (id, actor_username, action, target, details, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(actor_username)
        .bind(action)
        .bind(target)
        .bind(details)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_audit_logs(&self, limit: i64) -> Result<Vec<AuditLogEntry>> {
        let rows = sqlx::query(
            "SELECT id, actor_username, action, target, details, created_at FROM audit_logs ORDER BY created_at DESC LIMIT ?1",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                let id: String = r.try_get("id")?;
                let created: String = r.try_get("created_at")?;
                Ok(AuditLogEntry {
                    id: Uuid::parse_str(&id)?,
                    actor_username: r.try_get("actor_username")?,
                    action: r.try_get("action")?,
                    target: r.try_get("target")?,
                    details: r.try_get("details")?,
                    created_at: DateTime::parse_from_rfc3339(&created)?.with_timezone(&Utc),
                })
            })
            .collect()
    }

    // ---- Webhooks ----

    pub async fn insert_webhook(&self, hook: &WebhookConfig) -> Result<()> {
        sqlx::query(
            "INSERT INTO webhooks (id, name, kind, url, events_json, enabled) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(hook.id.to_string())
        .bind(&hook.name)
        .bind(&hook.kind)
        .bind(&hook.url)
        .bind(serde_json::to_string(&hook.events)?)
        .bind(if hook.enabled { 1_i64 } else { 0_i64 })
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_webhooks(&self) -> Result<Vec<WebhookConfig>> {
        let rows = sqlx::query("SELECT id, name, kind, url, events_json, enabled FROM webhooks")
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter()
            .map(|r| {
                let id: String = r.try_get("id")?;
                let events_json: String = r.try_get("events_json")?;
                let enabled: i64 = r.try_get("enabled")?;
                Ok(WebhookConfig {
                    id: Uuid::parse_str(&id)?,
                    name: r.try_get("name")?,
                    kind: r.try_get("kind")?,
                    url: r.try_get("url")?,
                    events: serde_json::from_str(&events_json)?,
                    enabled: enabled != 0,
                })
            })
            .collect()
    }

    pub async fn delete_webhook(&self, id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM webhooks WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Personal API Keys ----

    pub async fn insert_api_key(
        &self,
        id: Uuid,
        user_id: Uuid,
        name: &str,
        prefix: &str,
        key_hash: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO api_keys (id, user_id, name, prefix, key_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(id.to_string())
        .bind(user_id.to_string())
        .bind(name)
        .bind(prefix)
        .bind(key_hash)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_api_keys(&self, user_id: Uuid) -> Result<Vec<ApiKeyPublic>> {
        let rows = sqlx::query(
            "SELECT id, user_id, name, prefix, created_at FROM api_keys WHERE user_id = ?1 ORDER BY created_at DESC",
        )
        .bind(user_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|r| {
                let id: String = r.try_get("id")?;
                let uid: String = r.try_get("user_id")?;
                let created: String = r.try_get("created_at")?;
                Ok(ApiKeyPublic {
                    id: Uuid::parse_str(&id)?,
                    user_id: Uuid::parse_str(&uid)?,
                    name: r.try_get("name")?,
                    prefix: r.try_get("prefix")?,
                    created_at: DateTime::parse_from_rfc3339(&created)?.with_timezone(&Utc),
                })
            })
            .collect()
    }

    pub async fn find_user_by_api_key_hash(&self, key_hash: &str) -> Result<Option<UserRecord>> {
        let row = sqlx::query(
            r#"
            SELECT u.id, u.username, u.email, u.password_hash, u.role, u.totp_secret, u.totp_enabled, u.avatar_url
            FROM api_keys k
            INNER JOIN users u ON u.id = k.user_id
            WHERE k.key_hash = ?1
            "#,
        )
        .bind(key_hash)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_user).transpose()
    }

    pub async fn delete_api_key(&self, user_id: Uuid, key_id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM api_keys WHERE id = ?1 AND user_id = ?2")
            .bind(key_id.to_string())
            .bind(user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Panel Settings (S3, OAuth2) ----

    pub async fn get_setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let row = sqlx::query("SELECT value_json FROM panel_settings WHERE key = ?1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => {
                let raw: String = r.try_get("value_json")?;
                Ok(Some(serde_json::from_str(&raw)?))
            }
            None => Ok(None),
        }
    }

    pub async fn set_setting(&self, key: &str, val: &serde_json::Value) -> Result<()> {
        sqlx::query(
            "INSERT INTO panel_settings (key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        )
        .bind(key)
        .bind(serde_json::to_string(val)?)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ---- Guest Links (Phase 9) ----

    pub async fn insert_guest_link(&self, link: &GuestLinkRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO guest_links (id, server_id, token, label, created_by, expires_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(link.id.to_string())
        .bind(link.server_id.to_string())
        .bind(&link.token)
        .bind(&link.label)
        .bind(&link.created_by)
        .bind(link.expires_at.to_rfc3339())
        .bind(link.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_guest_links(&self, server_id: Uuid) -> Result<Vec<GuestLinkRecord>> {
        let rows = sqlx::query(
            "SELECT id, server_id, token, label, created_by, expires_at, created_at FROM guest_links WHERE server_id = ?1 ORDER BY created_at DESC",
        )
        .bind(server_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_guest_link).collect()
    }

    pub async fn get_guest_link_by_token(&self, token: &str) -> Result<Option<GuestLinkRecord>> {
        let row = sqlx::query(
            "SELECT id, server_id, token, label, created_by, expires_at, created_at FROM guest_links WHERE token = ?1",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_guest_link).transpose()
    }

    pub async fn delete_guest_link(&self, server_id: Uuid, id: Uuid) -> Result<u64> {
        let res = sqlx::query("DELETE FROM guest_links WHERE id = ?1 AND server_id = ?2")
            .bind(id.to_string())
            .bind(server_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    // ---- Server Subdomains (Cloudflare SRV / Phase 10) ----

    pub async fn upsert_server_subdomain(
        &self,
        server_id: Uuid,
        subdomain: &str,
        domain: &str,
        target_ip: &str,
        target_port: u16,
    ) -> Result<serde_json::Value> {
        let id = Uuid::new_v4();
        let fqdn = format!("{}.{}", subdomain, domain);
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO server_subdomains (id, server_id, subdomain, domain, fqdn, target_ip, target_port, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(server_id) DO UPDATE SET
                subdomain = excluded.subdomain,
                domain = excluded.domain,
                fqdn = excluded.fqdn,
                target_ip = excluded.target_ip,
                target_port = excluded.target_port
            "#,
        )
        .bind(id.to_string())
        .bind(server_id.to_string())
        .bind(subdomain)
        .bind(domain)
        .bind(&fqdn)
        .bind(target_ip)
        .bind(target_port as i64)
        .bind(&now)
        .execute(&self.pool)
        .await?;

        Ok(serde_json::json!({
            "server_id": server_id,
            "subdomain": subdomain,
            "domain": domain,
            "fqdn": fqdn,
            "target_ip": target_ip,
            "target_port": target_port,
        }))
    }

    pub async fn get_server_subdomain(&self, server_id: Uuid) -> Result<Option<serde_json::Value>> {
        let row = sqlx::query(
            "SELECT server_id, subdomain, domain, fqdn, target_ip, target_port FROM server_subdomains WHERE server_id = ?1",
        )
        .bind(server_id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(serde_json::json!({
                "server_id": r.try_get::<String, _>("server_id")?,
                "subdomain": r.try_get::<String, _>("subdomain")?,
                "domain": r.try_get::<String, _>("domain")?,
                "fqdn": r.try_get::<String, _>("fqdn")?,
                "target_ip": r.try_get::<String, _>("target_ip")?,
                "target_port": r.try_get::<i64, _>("target_port")?,
            }))),
            None => Ok(None),
        }
    }
}

fn row_to_guest_link(r: sqlx::sqlite::SqliteRow) -> Result<GuestLinkRecord> {
    let id: String = r.try_get("id")?;
    let server_id: String = r.try_get("server_id")?;
    let expires: String = r.try_get("expires_at")?;
    let created: String = r.try_get("created_at")?;
    Ok(GuestLinkRecord {
        id: Uuid::parse_str(&id)?,
        server_id: Uuid::parse_str(&server_id)?,
        token: r.try_get("token")?,
        label: r.try_get("label")?,
        created_by: r.try_get("created_by")?,
        expires_at: DateTime::parse_from_rfc3339(&expires)?.with_timezone(&Utc),
        created_at: DateTime::parse_from_rfc3339(&created)?.with_timezone(&Utc),
    })
}

fn row_to_subuser(r: sqlx::sqlite::SqliteRow) -> Result<ServerSubuser> {
    let id: String = r.try_get("id")?;
    let server_id: String = r.try_get("server_id")?;
    let user_id: String = r.try_get("user_id")?;
    let perms_json: String = r.try_get("permissions_json")?;
    let created_str: String = r.try_get("created_at")?;
    Ok(ServerSubuser {
        id: Uuid::parse_str(&id)?,
        server_id: Uuid::parse_str(&server_id)?,
        user_id: Uuid::parse_str(&user_id)?,
        username: r.try_get("username")?,
        email: r.try_get("email")?,
        permissions: serde_json::from_str::<Vec<String>>(&perms_json)?,
        created_at: DateTime::parse_from_rfc3339(&created_str)?.with_timezone(&Utc),
    })
}

fn row_to_backup(r: sqlx::sqlite::SqliteRow) -> Result<ServerBackup> {
    let id: String = r.try_get("id")?;
    let server_id: String = r.try_get("server_id")?;
    let created_str: String = r.try_get("created_at")?;
    Ok(ServerBackup {
        id: Uuid::parse_str(&id)?,
        server_id: Uuid::parse_str(&server_id)?,
        name: r.try_get("name")?,
        size_bytes: r.try_get::<i64, _>("size_bytes")? as u64,
        sha256: r.try_get("sha256")?,
        created_at: DateTime::parse_from_rfc3339(&created_str)?.with_timezone(&Utc),
    })
}

fn row_to_schedule(r: sqlx::sqlite::SqliteRow) -> Result<ServerSchedule> {
    let id: String = r.try_get("id")?;
    let server_id: String = r.try_get("server_id")?;
    let action_json: String = r.try_get("action_json")?;
    let enabled: i64 = r.try_get("enabled")?;
    let last_run: Option<String> = r.try_get("last_run_at")?;
    let created_str: String = r.try_get("created_at")?;
    Ok(ServerSchedule {
        id: Uuid::parse_str(&id)?,
        server_id: Uuid::parse_str(&server_id)?,
        name: r.try_get("name")?,
        interval_minutes: r.try_get::<i64, _>("interval_minutes")? as u32,
        action: serde_json::from_str::<ScheduleAction>(&action_json)?,
        enabled: enabled != 0,
        last_run_at: last_run
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc)),
        created_at: DateTime::parse_from_rfc3339(&created_str)?.with_timezone(&Utc),
    })
}

fn row_to_allocation(r: sqlx::sqlite::SqliteRow) -> Result<NodeAllocation> {
    let id: String = r.try_get("id")?;
    let node_id: String = r.try_get("node_id")?;
    let server_id: Option<String> = r.try_get("server_id")?;
    let is_primary: i64 = r.try_get("is_primary")?;
    Ok(NodeAllocation {
        id: Uuid::parse_str(&id)?,
        node_id: Uuid::parse_str(&node_id)?,
        server_id: server_id.as_deref().and_then(|s| Uuid::parse_str(s).ok()),
        ip: r.try_get("ip")?,
        port: r.try_get::<i64, _>("port")? as u16,
        is_primary: is_primary != 0,
        notes: r.try_get("notes")?,
    })
}

fn row_to_egg(r: sqlx::sqlite::SqliteRow) -> Result<EggTemplate> {
    let id: String = r.try_get("id")?;
    let vars_json: String = r.try_get("variables_json")?;
    let created_str: String = r.try_get("created_at")?;
    Ok(EggTemplate {
        id: Uuid::parse_str(&id)?,
        name: r.try_get("name")?,
        author: r.try_get("author")?,
        description: r.try_get("description")?,
        docker_image: r.try_get("docker_image")?,
        startup_command: r.try_get("startup_command")?,
        stop_command: r.try_get("stop_command")?,
        variables: serde_json::from_str::<Vec<EggVariable>>(&vars_json)?,
        created_at: DateTime::parse_from_rfc3339(&created_str)?.with_timezone(&Utc),
    })
}

fn row_to_user(r: sqlx::sqlite::SqliteRow) -> Result<UserRecord> {
    let id: String = r.try_get("id")?;
    let enabled: i64 = r.try_get("totp_enabled")?;
    Ok(UserRecord {
        id: Uuid::parse_str(&id)?,
        username: r.try_get("username")?,
        email: r.try_get("email")?,
        password_hash: r.try_get("password_hash")?,
        role: r.try_get("role")?,
        totp_secret: r.try_get("totp_secret")?,
        totp_enabled: enabled != 0,
        avatar_url: r.try_get("avatar_url").ok().flatten(),
    })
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

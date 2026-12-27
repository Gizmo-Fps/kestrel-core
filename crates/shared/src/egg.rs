use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EggVariable {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub env_variable: String,
    #[serde(default)]
    pub default_value: String,
    #[serde(default = "default_true")]
    pub user_viewable: bool,
    #[serde(default = "default_true")]
    pub user_editable: bool,
    #[serde(default)]
    pub rules: String,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EggTemplate {
    pub id: Uuid,
    pub name: String,
    pub author: String,
    pub description: String,
    pub docker_image: String,
    pub startup_command: String,
    pub stop_command: String,
    pub variables: Vec<EggVariable>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEggRequest {
    pub name: String,
    #[serde(default = "default_author")]
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub docker_image: String,
    #[serde(default)]
    pub startup_command: String,
    #[serde(default = "default_stop")]
    pub stop_command: String,
    #[serde(default)]
    pub variables: Vec<EggVariable>,
}

fn default_author() -> String {
    "Kestrel Core".to_string()
}

fn default_stop() -> String {
    "stop".to_string()
}

/// Compatible with official Pterodactyl `PTDL_v1` & `PTDL_v2` exported Egg JSON files.
#[derive(Debug, Clone, Deserialize)]
pub struct PterodactylEggJson {
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub docker_images: BTreeMap<String, String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub startup: String,
    #[serde(default)]
    pub config: Option<PterodactylEggConfig>,
    #[serde(default)]
    pub variables: Vec<EggVariable>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PterodactylEggConfig {
    #[serde(default)]
    pub stop: Option<String>,
}

impl PterodactylEggJson {
    /// Converts a Pterodactyl Egg JSON payload into a native Kestrel Core `EggTemplate`.
    pub fn into_template(self) -> Result<EggTemplate, String> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err("egg name cannot be empty".into());
        }

        let docker_image = self
            .docker_images
            .values()
            .next()
            .cloned()
            .or(self.image)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "egg must specify at least one docker image".to_string())?;

        let stop_command = self
            .config
            .and_then(|c| c.stop)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(default_stop);

        Ok(EggTemplate {
            id: Uuid::new_v4(),
            name,
            author: if self.author.trim().is_empty() {
                default_author()
            } else {
                self.author
            },
            description: self.description.unwrap_or_default(),
            docker_image,
            startup_command: self.startup,
            stop_command,
            variables: self.variables,
            created_at: Utc::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_pterodactyl_v2_egg_json() {
        let raw = r#"{
            "meta": { "version": "PTDL_v2" },
            "name": "Paper Minecraft",
            "author": "parker@parkervcp.com",
            "description": "High performance Minecraft server",
            "docker_images": {
                "Java 21": "ghcr.io/pterodactyl/yolks:java_21"
            },
            "startup": "java -Xms128M -Xmx{{SERVER_MEMORY}}M -jar {{SERVER_JARFILE}}",
            "config": { "stop": "stop" },
            "variables": [
                {
                    "name": "Server Jar File",
                    "description": "The name of the server jarfile",
                    "env_variable": "SERVER_JARFILE",
                    "default_value": "server.jar",
                    "user_viewable": true,
                    "user_editable": true,
                    "rules": "required|string"
                }
            ]
        }"#;

        let parsed: PterodactylEggJson = serde_json::from_str(raw).unwrap();
        let egg = parsed.into_template().unwrap();
        assert_eq!(egg.name, "Paper Minecraft");
        assert_eq!(egg.docker_image, "ghcr.io/pterodactyl/yolks:java_21");
        assert_eq!(egg.stop_command, "stop");
        assert_eq!(egg.variables.len(), 1);
        assert_eq!(egg.variables[0].env_variable, "SERVER_JARFILE");
    }
}

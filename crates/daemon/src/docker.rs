use anyhow::{anyhow, Context, Result};
use bollard::{
    container::{
        Config, CreateContainerOptions, InspectContainerOptions, KillContainerOptions,
        RemoveContainerOptions, RestartContainerOptions, StartContainerOptions,
        StopContainerOptions,
    },
    image::CreateImageOptions,
    models::{HostConfig, PortBinding},
    network::CreateNetworkOptions,
    Docker,
};
use futures_util::TryStreamExt;
use kestrel_shared::server::{PowerAction, ServerSpec, ServerState};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Clone)]
pub struct DockerRuntime {
    client: Option<Docker>,
    data_dir: PathBuf,
    network_name: String,
}

impl DockerRuntime {
    pub async fn connect(data_dir: PathBuf, network_name: String) -> Self {
        match Docker::connect_with_local_defaults() {
            Ok(docker) => match docker.ping().await {
                Ok(_) => {
                    info!("Connected to local Docker daemon");
                    let runtime = Self {
                        client: Some(docker),
                        data_dir,
                        network_name,
                    };
                    if let Err(err) = runtime.ensure_network().await {
                        warn!(error = %err, "Could not ensure isolated Docker network");
                    }
                    runtime
                }
                Err(err) => {
                    warn!(error = %err, "Docker daemon unreachable; running in degraded mode");
                    Self {
                        client: None,
                        data_dir,
                        network_name,
                    }
                }
            },
            Err(err) => {
                warn!(error = %err, "Docker client unavailable; running in degraded mode");
                Self {
                    client: None,
                    data_dir,
                    network_name,
                }
            }
        }
    }

    pub async fn is_connected(&self) -> (bool, Option<String>) {
        let Some(docker) = &self.client else {
            return (false, None);
        };
        match docker.version().await {
            Ok(v) => (true, v.version),
            Err(_) => (false, None),
        }
    }

    fn require_client(&self) -> Result<&Docker> {
        self.client
            .as_ref()
            .ok_or_else(|| anyhow!("Docker daemon is not connected on this node"))
    }

    fn container_name(server_id: Uuid) -> String {
        format!("kestrel-{}", server_id)
    }

    fn server_volume_dir(&self, server_id: Uuid) -> Result<PathBuf> {
        let dir = self.data_dir.join(server_id.to_string());
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("failed to create server volume dir {:?}", dir))?;
        let canonical = std::fs::canonicalize(&dir).unwrap_or(dir);
        Ok(canonical)
    }

    async fn ensure_network(&self) -> Result<()> {
        let docker = self.require_client()?;
        if docker
            .inspect_network::<String>(&self.network_name, None)
            .await
            .is_ok()
        {
            return Ok(());
        }

        let opts = CreateNetworkOptions {
            name: self.network_name.clone(),
            driver: "bridge".to_string(),
            check_duplicate: true,
            ..Default::default()
        };
        docker.create_network(opts).await?;
        info!(network = %self.network_name, "Created isolated Kestrel Docker network");
        Ok(())
    }

    async fn pull_image_if_missing(&self, image: &str) -> Result<()> {
        let docker = self.require_client()?;
        if docker.inspect_image(image).await.is_ok() {
            return Ok(());
        }

        info!(image = %image, "Pulling container image");
        let opts = CreateImageOptions {
            from_image: image,
            ..Default::default()
        };
        let mut stream = docker.create_image(Some(opts), None, None);
        while let Some(_chunk) = stream.try_next().await? {}
        Ok(())
    }

    /// Creates a strictly isolated container with cgroups resource limits enforced.
    pub async fn create_server(&self, spec: &ServerSpec) -> Result<String> {
        spec.limits
            .validate()
            .map_err(|e| anyhow!("invalid resource limits: {}", e))?;

        let docker = self.require_client()?;
        self.pull_image_if_missing(&spec.image).await?;

        let volume_dir = self.server_volume_dir(spec.id)?;
        let container_name = Self::container_name(spec.id);

        // Build strict environment list
        let env: Vec<String> = spec
            .env
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect();

        // Build exposed ports & host bindings
        let mut exposed_ports: HashMap<String, HashMap<(), ()>> = HashMap::new();
        let mut port_bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
        for p in &spec.ports {
            let key = format!("{}/{}", p.container_port, p.protocol.to_lowercase());
            exposed_ports.insert(key.clone(), HashMap::new());
            port_bindings.insert(
                key,
                Some(vec![PortBinding {
                    host_ip: Some(p.host_ip.clone()),
                    host_port: Some(p.host_port.to_string()),
                }]),
            );
        }

        // Convert MiB limits to bytes
        let memory_bytes = (spec.limits.memory_mb as i64) * 1024 * 1024;
        let memory_swap_bytes =
            ((spec.limits.memory_mb + spec.limits.swap_mb) as i64) * 1024 * 1024;

        // CPU quota: 100% = 100_000us per 100_000us period
        let (cpu_period, cpu_quota) = if spec.limits.cpu_percent > 0 {
            (
                Some(100_000_i64),
                Some((spec.limits.cpu_percent as i64) * 1_000),
            )
        } else {
            (None, None)
        };

        let host_config = HostConfig {
            binds: Some(vec![format!(
                "{}:/home/container:rw",
                path_to_docker_bind(&volume_dir)
            )]),
            port_bindings: if port_bindings.is_empty() {
                None
            } else {
                Some(port_bindings)
            },
            network_mode: Some(self.network_name.clone()),
            // Strict resource limits (cgroups)
            memory: Some(memory_bytes),
            memory_swap: Some(memory_swap_bytes),
            cpu_period,
            cpu_quota,
            cpuset_cpus: spec.limits.cpu_pinning.clone(),
            pids_limit: Some(spec.limits.pids_limit),
            blkio_weight: Some(spec.limits.io_weight),
            readonly_rootfs: Some(spec.limits.readonly_rootfs),
            // Hardened container security defaults
            cap_drop: Some(vec!["ALL".to_string()]),
            security_opt: Some(vec!["no-new-privileges:true".to_string()]),
            privileged: Some(false),
            ..Default::default()
        };

        let mut labels = HashMap::new();
        labels.insert("kestrel.managed".to_string(), "true".to_string());
        labels.insert("kestrel.server_id".to_string(), spec.id.to_string());
        labels.insert("kestrel.server_name".to_string(), spec.name.clone());

        let cmd = if spec.startup_command.is_empty() {
            None
        } else {
            Some(spec.startup_command.clone())
        };

        let config = Config {
            image: Some(spec.image.clone()),
            cmd,
            env: Some(env),
            working_dir: Some("/home/container".to_string()),
            user: Some("1000:1000".to_string()),
            tty: Some(true),
            open_stdin: Some(true),
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            exposed_ports: if exposed_ports.is_empty() {
                None
            } else {
                Some(exposed_ports)
            },
            labels: Some(labels),
            host_config: Some(host_config),
            ..Default::default()
        };

        let opts = CreateContainerOptions {
            name: container_name,
            platform: None,
        };

        let created = docker.create_container(Some(opts), config).await?;
        info!(server_id = %spec.id, container_id = %created.id, "Provisioned isolated server container");
        Ok(created.id)
    }

    pub async fn power_action(&self, server_id: Uuid, action: PowerAction) -> Result<ServerState> {
        let docker = self.require_client()?;
        let name = Self::container_name(server_id);

        match action {
            PowerAction::Start => {
                docker
                    .start_container(&name, None::<StartContainerOptions<String>>)
                    .await?;
                Ok(ServerState::Running)
            }
            PowerAction::Stop => {
                docker
                    .stop_container(&name, Some(StopContainerOptions { t: 15 }))
                    .await?;
                Ok(ServerState::Offline)
            }
            PowerAction::Restart => {
                docker
                    .restart_container(&name, Some(RestartContainerOptions { t: 15 }))
                    .await?;
                Ok(ServerState::Running)
            }
            PowerAction::Kill => {
                docker
                    .kill_container(&name, Some(KillContainerOptions { signal: "SIGKILL" }))
                    .await?;
                Ok(ServerState::Offline)
            }
        }
    }

    pub async fn inspect_state(&self, server_id: Uuid) -> Result<(ServerState, Option<String>)> {
        let docker = self.require_client()?;
        let name = Self::container_name(server_id);

        let info = docker
            .inspect_container(&name, None::<InspectContainerOptions>)
            .await?;

        let state = match info.state.and_then(|s| s.running) {
            Some(true) => ServerState::Running,
            _ => ServerState::Offline,
        };

        Ok((state, info.id))
    }

    pub async fn delete_server(&self, server_id: Uuid) -> Result<()> {
        let docker = self.require_client()?;
        let name = Self::container_name(server_id);

        let _ = docker
            .remove_container(
                &name,
                Some(RemoveContainerOptions {
                    force: true,
                    v: true,
                    ..Default::default()
                }),
            )
            .await;

        let dir = self.data_dir.join(server_id.to_string());
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }

        info!(server_id = %server_id, "Removed server container and data directory");
        Ok(())
    }
}

fn path_to_docker_bind(path: &Path) -> String {
    let raw = path.to_string_lossy().to_string();
    // Strip Windows extended path prefix `\\?\` if present
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

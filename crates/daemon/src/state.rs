use crate::{config::DaemonConfig, docker::DockerRuntime};

pub struct DaemonState {
    pub config: DaemonConfig,
    pub docker: DockerRuntime,
}

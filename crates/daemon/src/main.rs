mod auth;
mod backups;
mod config;
mod docker;
mod files;
mod routes;
mod state;
mod ws;

use anyhow::Result;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::{config::DaemonConfig, docker::DockerRuntime, state::DaemonState};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = DaemonConfig::load()?;
    let bind_addr = cfg.bind.clone();

    info!(
        node_id = %cfg.node_id,
        bind = %bind_addr,
        version = env!("CARGO_PKG_VERSION"),
        "Starting Kestrel Daemon (kestreld)"
    );

    let docker = DockerRuntime::connect(cfg.data_dir.clone(), cfg.docker_network.clone()).await;
    let state = Arc::new(DaemonState {
        config: cfg,
        docker,
    });

    let app = routes::build_router(state).layer(TraceLayer::new_for_http());
    let listener = TcpListener::bind(&bind_addr).await?;
    info!("kestreld listening on {}", bind_addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutdown signal received, stopping kestreld");
}

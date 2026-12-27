mod auth;
mod config;
mod db;
mod node_client;
mod ratelimit;
mod routes;
mod scheduler;
mod state;
mod webhooks;

use anyhow::Result;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::{config::PanelConfig, db::Database, node_client::NodeClient, state::PanelState};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = PanelConfig::load()?;
    let bind_addr = cfg.bind.clone();

    info!(
        bind = %bind_addr,
        version = env!("CARGO_PKG_VERSION"),
        "Starting Kestrel Core Panel"
    );

    let db = Database::connect(&cfg.database_url).await?;
    let node_client = NodeClient::new()?;
    let state = Arc::new(PanelState {
        db,
        node_client,
        jwt_secret: cfg.jwt_secret,
    });

    scheduler::spawn_scheduler(state.clone());

    let app = routes::build_router(state)
        .layer(axum::middleware::from_fn(ratelimit::security_headers))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    let listener = TcpListener::bind(&bind_addr).await?;
    info!("kestrel-panel listening on {}", bind_addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutdown signal received, stopping kestrel-panel");
}

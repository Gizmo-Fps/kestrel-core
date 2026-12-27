use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use futures_util::{SinkExt, StreamExt};
use kestrel_shared::{
    auth::verify_daemon_jwt,
    protocol::{ApiErrorResponse, ServerStats, WsClientMessage, WsServerMessage},
    server::ServerState,
};
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::state::DaemonState;

#[derive(Debug, Deserialize)]
pub struct WsAuthQuery {
    pub token: String,
}

pub async fn server_ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<DaemonState>>,
    Path(server_id): Path<Uuid>,
    Query(query): Query<WsAuthQuery>,
) -> impl IntoResponse {
    let claims = match verify_daemon_jwt(&state.config.secret, &query.token) {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiErrorResponse {
                    error: format!("invalid console token: {}", err),
                }),
            )
                .into_response();
        }
    };

    if claims.server_id != server_id || claims.node_id != state.config.node_id {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiErrorResponse {
                error: "token scope mismatch".to_string(),
            }),
        )
            .into_response();
    }

    ws.on_upgrade(move |socket| handle_socket(socket, state, server_id))
}

async fn handle_socket(socket: WebSocket, state: Arc<DaemonState>, server_id: Uuid) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<WsServerMessage>(128);

    // Task 1: Forward outgoing WsServerMessage -> WebSocket
    let writer_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if let Ok(text) = serde_json::to_string(&msg) {
                if ws_tx.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Task 2: Batched console log streaming (flushes every 40ms to prevent UI lag)
    let (log_tx, mut log_rx) = mpsc::channel::<String>(512);
    let log_producer = state.docker.spawn_log_stream(server_id, log_tx);
    let log_out_tx = out_tx.clone();
    let log_batcher = tokio::spawn(async move {
        let mut buffer: Vec<String> = Vec::with_capacity(64);
        let mut flush_interval = tokio::time::interval(Duration::from_millis(40));

        loop {
            tokio::select! {
                maybe_line = log_rx.recv() => {
                    match maybe_line {
                        Some(line) => {
                            buffer.push(line);
                            if buffer.len() >= 100 {
                                let lines = std::mem::take(&mut buffer);
                                if log_out_tx.send(WsServerMessage::ConsoleOutput { lines }).await.is_err() {
                                    break;
                                }
                            }
                        }
                        None => break,
                    }
                }
                _ = flush_interval.tick() => {
                    if !buffer.is_empty() {
                        let lines = std::mem::take(&mut buffer);
                        if log_out_tx.send(WsServerMessage::ConsoleOutput { lines }).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    });

    // Task 3: Live 1s stats ticker
    let stats_state = state.clone();
    let stats_out_tx = out_tx.clone();
    let stats_task = tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tick.tick().await;
            let stats = stats_state
                .docker
                .fetch_stats(server_id)
                .await
                .unwrap_or(ServerStats {
                    cpu_percent: 0.0,
                    memory_bytes: 0,
                    memory_limit_bytes: 0,
                    network_rx_bytes: 0,
                    network_tx_bytes: 0,
                    disk_bytes: 0,
                    uptime_secs: 0,
                    state: ServerState::Offline,
                });

            if stats_out_tx
                .send(WsServerMessage::Stats(stats))
                .await
                .is_err()
            {
                break;
            }
        }
    });

    // Main loop: Incoming client commands & power actions
    while let Some(Ok(frame)) = ws_rx.next().await {
        match frame {
            Message::Text(txt) => {
                if let Ok(cmd) = serde_json::from_str::<WsClientMessage>(&txt) {
                    match cmd {
                        WsClientMessage::Ping => {
                            let _ = out_tx.send(WsServerMessage::Pong).await;
                        }
                        WsClientMessage::SendCommand { command } => {
                            if let Err(err) = state.docker.send_command(server_id, &command).await {
                                let _ = out_tx
                                    .send(WsServerMessage::Error {
                                        message: format!("command failed: {}", err),
                                    })
                                    .await;
                            }
                        }
                        WsClientMessage::Power { action } => {
                            match state.docker.power_action(server_id, action).await {
                                Ok(new_state) => {
                                    let _ = out_tx
                                        .send(WsServerMessage::StateChange { state: new_state })
                                        .await;
                                }
                                Err(err) => {
                                    let _ = out_tx
                                        .send(WsServerMessage::Error {
                                            message: format!("power action failed: {}", err),
                                        })
                                        .await;
                                }
                            }
                        }
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    stats_task.abort();
    log_batcher.abort();
    if let Some(h) = log_producer {
        h.abort();
    }
    writer_task.abort();
}

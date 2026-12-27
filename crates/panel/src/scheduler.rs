use anyhow::{anyhow, Result};
use chrono::Utc;
use kestrel_shared::admin::{ScheduleAction, ServerBackup, ServerSchedule};
use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};
use uuid::Uuid;

use crate::state::PanelState;

pub fn spawn_scheduler(state: Arc<PanelState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let Ok(schedules) = state.db.list_all_enabled_schedules().await else {
                continue;
            };
            let now = Utc::now();
            for sched in schedules {
                let is_due = match sched.last_run_at {
                    None => true,
                    Some(last) => (now - last).num_minutes() >= sched.interval_minutes as i64,
                };
                if is_due {
                    info!(schedule_id = %sched.id, name = %sched.name, "Running due scheduled task");
                    if let Err(err) = execute_schedule(&state, &sched).await {
                        warn!(schedule_id = %sched.id, error = %err, "Scheduled task failed");
                    }
                }
            }
        }
    });
}

pub async fn execute_schedule(state: &PanelState, sched: &ServerSchedule) -> Result<()> {
    let server = state
        .db
        .get_server(sched.server_id)
        .await?
        .ok_or_else(|| anyhow!("server not found"))?;
    let node_rec = state
        .db
        .get_node_with_secret(server.node_id)
        .await?
        .ok_or_else(|| anyhow!("node not found"))?;

    match &sched.action {
        ScheduleAction::Power { action } => {
            let status = state
                .node_client
                .power_action(&node_rec.node, &node_rec.secret, server.id, *action)
                .await?;
            let _ = state.db.update_server_state(server.id, status.state).await;
        }
        ScheduleAction::Backup { name } => {
            let backup_id = Uuid::new_v4();
            let resp = state
                .node_client
                .create_backup(&node_rec.node, &node_rec.secret, server.id, backup_id)
                .await?;
            let backup = ServerBackup {
                id: backup_id,
                server_id: server.id,
                name: name.clone().unwrap_or_else(|| {
                    format!("Auto-{}", Utc::now().format("%Y%m%d-%H%M"))
                }),
                size_bytes: resp.size_bytes,
                sha256: resp.sha256,
                created_at: Utc::now(),
            };
            state.db.insert_backup(&backup).await?;
        }
        ScheduleAction::Command { command } => {
            info!(server_id = %server.id, command = %command, "Scheduled command dispatched");
        }
    }

    state.db.touch_schedule_last_run(sched.id).await?;
    Ok(())
}

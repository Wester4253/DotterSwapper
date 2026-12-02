//! Event emission module for agent coordination

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::mpsc;
use tracing::{debug, info};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEvent {
    pub event_type: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub payload: Value,
    pub source: String,
}

pub struct EventEmitter {
    config: EventConfig,
    tx: Option<mpsc::UnboundedSender<SkillEvent>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventConfig {
    pub enabled: bool,
    pub broadcast: bool,
    pub log_events: bool,
    pub unix_socket: Option<String>,
    pub http_webhook: Option<String>,
}

impl Default for EventConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            broadcast: true,
            log_events: true,
            unix_socket: None,
            http_webhook: None,
        }
    }
}

impl EventEmitter {
    pub fn new(config: &crate::config::SkillConfig) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel();
        
        // Spawn event processor
        let event_config = config.events.clone();
        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                Self::process_event(event, &event_config).await;
            }
        });

        Self {
            config: config.events.clone(),
            tx: Some(tx),
        }
    }

    pub async fn emit(&self, event_type: &str, payload: Value) -> Result<()> {
        if !self.config.enabled {
            return Ok(());
        }

        let event = SkillEvent {
            event_type: event_type.to_string(),
            timestamp: chrono::Utc::now(),
            payload,
            source: "dotterswapper-skill".to_string(),
        };

        if let Some(tx) = &self.tx {
            tx.send(event)?;
        }

        if self.config.log_events {
            info!("Event emitted: {}", event_type);
        }

        Ok(())
    }

    async fn process_event(event: SkillEvent, config: &EventConfig) {
        // Log event
        if config.log_events {
            debug!("Processing event: {} - {:?}", event.event_type, event.payload);
        }

        // Broadcast via Unix socket if configured
        if let Some(socket_path) = &config.unix_socket {
            if let Err(e) = Self::send_unix_socket(socket_path, &event).await {
                warn!("Failed to send event via Unix socket: {}", e);
            }
        }

        // Send to HTTP webhook if configured
        if let Some(webhook_url) = &config.http_webhook {
            if let Err(e) = Self::send_webhook(webhook_url, &event).await {
                warn!("Failed to send event via webhook: {}", e);
            }
        }
    }

    async fn send_unix_socket(socket_path: &str, event: &SkillEvent) -> Result<()> {
        use tokio::net::UnixStream;
        use tokio::io::AsyncWriteExt;

        let mut stream = UnixStream::connect(socket_path).await?;
        let json = serde_json::to_vec(event)?;
        stream.write_all(&json).await?;
        stream.write_all(b"\n").await?;
        stream.flush().await?;
        Ok(())
    }

    async fn send_webhook(url: &str, event: &SkillEvent) -> Result<()> {
        let client = reqwest::Client::new();
        client.post(url)
            .json(event)
            .send()
            .await?;
        Ok(())
    }
}

// Event types for documentation
#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoveredEvent {
    pub configs: Vec<DiscoveredConfigSummary>,
    pub count: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoveredConfigSummary {
    pub id: uuid::Uuid,
    pub path: String,
    pub config_type: String,
    pub name: String,
    pub confidence: f32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProfileCreatedEvent {
    pub profile_id: uuid::Uuid,
    pub name: String,
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProfileAppliedEvent {
    pub profile_id: uuid::Uuid,
    pub success: bool,
    pub duration_ms: u64,
    pub applied_files: usize,
    pub failed_files: usize,
    pub packages_installed: usize,
    pub packages_failed: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupCreatedEvent {
    pub backup_id: uuid::Uuid,
    pub profile_id: uuid::Uuid,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncCompletedEvent {
    pub pushed: usize,
    pub pulled: usize,
    pub conflicts: usize,
}

impl EventEmitter {
    pub fn emit_discovered(&self, configs: Vec<DiscoveredConfigSummary>) -> Result<()> {
        self.emit("dotterswapper.discovered", serde_json::json!({
            "configs": configs,
            "count": configs.len(),
        }))
    }

    pub fn emit_profile_created(&self, profile_id: uuid::Uuid, name: String, source: String) -> Result<()> {
        self.emit("dotterswapper.profile.created", serde_json::json!({
            "profile_id": profile_id,
            "name": name,
            "source": source,
        }))
    }

    pub fn emit_profile_applied(&self, profile_id: uuid::Uuid, success: bool, duration_ms: u64, stats: ApplyStats) -> Result<()> {
        self.emit("dotterswapper.profile.applied", serde_json::json!({
            "profile_id": profile_id,
            "success": success,
            "duration_ms": duration_ms,
            "applied_files": stats.applied_files,
            "failed_files": stats.failed_files,
            "packages_installed": stats.packages_installed,
            "packages_failed": stats.packages_failed,
        }))
    }

    pub fn emit_backup_created(&self, backup_id: uuid::Uuid, profile_id: uuid::Uuid, size_bytes: u64) -> Result<()> {
        self.emit("dotterswapper.backup.created", serde_json::json!({
            "backup_id": backup_id,
            "profile_id": profile_id,
            "size_bytes": size_bytes,
        }))
    }

    pub fn emit_sync_completed(&self, pushed: usize, pulled: usize, conflicts: usize) -> Result<()> {
        self.emit("dotterswapper.sync.completed", serde_json::json!({
            "pushed": pushed,
            "pulled": pulled,
            "conflicts": conflicts,
        }))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ApplyStats {
    pub applied_files: usize,
    pub failed_files: usize,
    pub packages_installed: usize,
    pub packages_failed: usize,
}

impl From<dotterswapper_core::ApplyResult> for ApplyStats {
    fn from(result: dotterswapper_core::ApplyResult) -> Self {
        Self {
            applied_files: result.applied_files.len(),
            failed_files: result.failed_files.len(),
            packages_installed: result.packages_installed.len(),
            packages_failed: result.packages_failed.len(),
        }
    }
}
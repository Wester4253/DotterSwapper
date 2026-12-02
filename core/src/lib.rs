//! DotterSwapper Core Library
//! 
//! A polished, modern dotfiles manager for Arch Linux systems.

pub mod error;
pub mod models;
pub mod profile_manager;
pub mod applier;
pub mod config;

pub use error::{CoreError, Result};
pub use models::*;
pub use profile_manager::ProfileManager;
pub use applier::{ProfileApplier, ApplyProgress};
pub use config::{ConfigManager, available_themes};

use std::sync::Arc;
use tokio::sync::RwLock;

/// Main application state shared between TUI and GUI
#[derive(Clone)]
pub struct AppState {
    pub config_manager: Arc<ConfigManager>,
    pub profile_manager: Arc<ProfileManager>,
}

impl AppState {
    pub async fn new() -> Result<Self> {
        let config_manager = Arc::new(ConfigManager::new().await?);
        let config = config_manager.get().await;
        let profile_manager = Arc::new(ProfileManager::new(config).await?);
        
        Ok(Self {
            config_manager,
            profile_manager,
        })
    }
}
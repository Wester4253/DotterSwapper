//! Skill configuration module

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::fs;
use tracing::{debug, info};

use crate::discover::DiscoveryConfig;
use crate::analyze::AnalysisConfig;
use crate::profile::ProfileCreationConfig;
use crate::events::EventConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillConfig {
    pub discovery: DiscoveryConfig,
    pub analysis: AnalysisConfig,
    pub profile_creation: ProfileCreationConfig,
    pub events: EventConfig,
    pub sync: SyncConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConfig {
    pub git_remote: String,
    pub auto_push: bool,
    pub auto_pull: bool,
    pub branch: String,
}

impl Default for SkillConfig {
    fn default() -> Self {
        Self {
            discovery: DiscoveryConfig::default(),
            analysis: AnalysisConfig::default(),
            profile_creation: ProfileCreationConfig::default(),
            events: EventConfig::default(),
            sync: SyncConfig::default(),
        }
    }
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            git_remote: "origin".to_string(),
            auto_push: false,
            auto_pull: false,
            branch: "main".to_string(),
        }
    }
}

impl SkillConfig {
    pub async fn load(config_path: Option<&PathBuf>) -> Result<Self> {
        let path = if let Some(p) = config_path {
            p.to_path_buf()
        } else {
            Self::default_config_path()
        };

        if path.exists() {
            let content = fs::read_to_string(&path).await?;
            let config: SkillConfig = toml::from_str(&content)?;
            info!("Loaded skill config from: {}", path.display());
            Ok(config)
        } else {
            info!("No config found, using defaults");
            Ok(Self::default())
        }
    }

    pub async fn save(&self, config_path: Option<&PathBuf>) -> Result<()> {
        let path = config_path.unwrap_or_else(|| Self::default_config_path());
        
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }

        let content = toml::to_string_pretty(self)?;
        fs::write(&path, content).await?;
        info!("Saved skill config to: {}", path.display());
        Ok(())
    }

    fn default_config_path() -> PathBuf {
        dirs::config_dir()
            .map(|d| d.join("dotterswapper/skill.toml"))
            .unwrap_or_else(|| PathBuf::from("/tmp/dotterswapper/skill.toml"))
    }

    pub fn example_config() -> String {
        toml::to_string_pretty(&Self::default()).unwrap()
    }
}

// Example config file content for reference
pub const EXAMPLE_CONFIG: &str = r#"
[discovery]
# Paths to scan for dotfiles configurations
scan_paths = [
    "~/.dotfiles",
    "~/.cfg", 
    "~/dotfiles",
    "~/.local/share/chezmoi",
    "~/.config/yadm",
    "~/.local/share/stow",
    "~/.config"
]

# Deep scan subdirectories
deep_scan = false

# Follow symlinks during scan
follow_symlinks = true

# Maximum directory depth to scan
max_depth = 3

# Patterns to ignore
ignore_patterns = [
    ".git",
    "node_modules",
    "target",
    ".cargo",
    "__pycache__",
    "*.swp",
    "*.swo",
    ".DS_Store"
]

[analysis]
# Extract package lists from configuration
extract_packages = true

# Extract hooks from scripts
extract_hooks = true

# Detect window manager
detect_wm = true

# Detect shell
detect_shell = true

# Detect editor
detect_editor = true

# Detect terminal
detect_terminal = true

[profile_creation]
# Automatically generate profile name
auto_name = true

# Automatically generate description
auto_description = true

# Include package lists in profile
include_packages = true

# Include hooks in profile
include_hooks = true

# Default shell for hooks
default_shell = "fish"

# Backup before applying
backup_before_apply = true

[events]
# Enable event emission
enabled = true

# Broadcast events to other agents
broadcast = true

# Log events to stdout
log_events = true

# Unix socket for event broadcasting (optional)
# unix_socket = "/tmp/dotterswapper-events.sock"

# HTTP webhook for events (optional)
# http_webhook = "http://localhost:8080/webhook"

[sync]
# Git remote name
git_remote = "origin"

# Automatically push changes
auto_push = false

# Automatically pull changes
auto_pull = false

# Git branch
branch = "main"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = SkillConfig::default();
        assert!(!config.discovery.scan_paths.is_empty());
        assert_eq!(config.profile_creation.default_shell, "fish");
    }

    #[test]
    fn test_example_config_parses() {
        let config: SkillConfig = toml::from_str(EXAMPLE_CONFIG).unwrap();
        assert_eq!(config.discovery.max_depth, 3);
        assert_eq!(config.sync.branch, "main");
    }
}
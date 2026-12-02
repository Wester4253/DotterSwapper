use crate::error::{CoreError, Result};
use crate::models::AppConfig;
use std::path::PathBuf;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{debug, info};

pub struct ConfigManager {
    config: Arc<RwLock<AppConfig>>,
    config_path: PathBuf,
}

impl ConfigManager {
    pub async fn new() -> Result<Self> {
        let config_dir = directories::ProjectDirs::from("com", "dotterswapper", "DotterSwapper")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| dirs::home_dir().unwrap().join(".config/dotterswapper"));

        tokio::fs::create_dir_all(&config_dir).await?;
        let config_path = config_dir.join("config.toml");

        let config = if config_path.exists() {
            let content = tokio::fs::read_to_string(&config_path).await?;
            toml::from_str(&content).unwrap_or_default()
        } else {
            AppConfig::default()
        };

        // Ensure default directories exist
        tokio::fs::create_dir_all(&config.profiles_dir).await?;
        tokio::fs::create_dir_all(&config.backups_dir).await?;
        tokio::fs::create_dir_all(&config.temp_dir).await?;

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            config_path,
        })
    }

    pub async fn get(&self) -> AppConfig {
        self.config.read().await.clone()
    }

    pub async fn update<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut AppConfig),
    {
        let mut config = self.config.write().await;
        f(&mut config);
        self.save(&config).await
    }

    pub async fn set_theme(&self, theme_name: &str) -> Result<()> {
        self.update(|c| {
            c.theme.name = theme_name.to_string();
            c.theme.colors = match theme_name {
                "tokyo-night" => crate::models::ColorScheme::tokyo_night(),
                "catppuccin-mocha" => crate::models::ColorScheme::catppuccin_mocha(),
                "dracula" => crate::models::ColorScheme::dracula(),
                "nord" => crate::models::ColorScheme::nord(),
                "everforest" => crate::models::ColorScheme::everforest(),
                _ => crate::models::ColorScheme::tokyo_night(),
            };
        }).await
    }

    pub async fn set_keybinding(&self, action: &str, key: &str) -> Result<()> {
        self.update(|c| {
            match action {
                "quit" => c.keybindings.quit = key.to_string(),
                "apply" => c.keybindings.apply = key.to_string(),
                "back" => c.keybindings.back = key.to_string(),
                "help" => c.keybindings.help = key.to_string(),
                "search" => c.keybindings.search = key.to_string(),
                "new_profile" => c.keybindings.new_profile = key.to_string(),
                "edit_profile" => c.keybindings.edit_profile = key.to_string(),
                "delete_profile" => c.keybindings.delete_profile = key.to_string(),
                "import" => c.keybindings.import = key.to_string(),
                "export" => c.keybindings.export = key.to_string(),
                "refresh" => c.keybindings.refresh = key.to_string(),
                "toggle_active" => c.keybindings.toggle_active = key.to_string(),
                "view_logs" => c.keybindings.view_logs = key.to_string(),
                "settings" => c.keybindings.settings = key.to_string(),
                _ => {}
            }
        }).await
    }

    async fn save(&self, config: &AppConfig) -> Result<()> {
        let content = toml::to_string_pretty(config)?;
        tokio::fs::write(&self.config_path, content).await?;
        info!("Config saved to {:?}", self.config_path);
        Ok(())
    }

    pub fn config_path(&self) -> &PathBuf {
        &self.config_path
    }
}

// Default themes
pub fn available_themes() -> Vec<(&'static str, &'static str)> {
    vec![
        ("tokyo-night", "Tokyo Night"),
        ("catppuccin-mocha", "Catppuccin Mocha"),
        ("dracula", "Dracula"),
        ("nord", "Nord"),
        ("everforest", "Everforest"),
    ]
}
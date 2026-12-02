//! Profile creation module

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::fs;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use tracing::{debug, info, warn};

use crate::discover::{DiscoveredConfig, ConfigType};
use crate::analyze::{AnalyzedConfig, DetailedStructure};
use dotterswapper_core::{Profile, ProfileSource, ProfileConfig, ProfileMetadata, PackageList, Hook, AppConfig};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileCreationConfig {
    pub auto_name: bool,
    pub auto_description: bool,
    pub include_packages: bool,
    pub include_hooks: bool,
    pub default_shell: String,
    pub backup_before_apply: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateOptions {
    pub from_path: Option<PathBuf>,
    pub from_git: Option<String>,
    pub from_script: Option<String>,
    pub from_archive: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub auto: Option<String>,
}

pub struct ProfileCreator {
    config: ProfileCreationConfig,
}

impl ProfileCreator {
    pub fn new(config: ProfileCreationConfig) -> Self {
        Self { config }
    }

    pub fn with_include_packages(mut self, include: bool) -> Self {
        self.config.include_packages = include;
        self
    }

    pub fn with_include_hooks(mut self, include: bool) -> Self {
        self.config.include_hooks = include;
        self
    }

    pub async fn create(&self, options: CreateOptions) -> Result<Profile> {
        let source = if let Some(path) = options.from_path {
            self.create_from_local(path).await?
        } else if let Some(git_url) = options.from_git {
            self.create_from_git(git_url, options.name.clone()).await?
        } else if let Some(script_url) = options.from_script {
            self.create_from_script(script_url).await?
        } else if let Some(archive_url) = options.from_archive {
            self.create_from_archive(archive_url).await?
        } else if let Some(auto_name) = options.auto {
            self.create_auto(auto_name).await?
        } else {
            anyhow::bail!("No source specified. Use --from-path, --from-git, --from-script, --from-archive, or --auto");
        };

        let mut profile = Profile::new(
            options.name.unwrap_or_else(|| self.generate_name(&source)),
            source,
        );

        // Set description
        if let Some(desc) = options.description {
            profile = profile.with_description(desc);
        } else if self.config.auto_description {
            profile = profile.with_description(self.generate_description(&profile).await?);
        }

        // Add tags
        profile.metadata.tags = options.tags;

        // Fetch and set config from source
        if let ProfileSource::Local { path } = &profile.source {
            let config = self.extract_config_from_source(path).await?;
            profile = profile.with_config(config);
        }

        // Save profile using core library
        let app_state = dotterswapper_core::AppState::new().await?;
        let created = app_state.profile_manager.create(profile).await?;

        info!("Created profile: {} ({})", created.name, created.id);
        Ok(created)
    }

    async fn create_from_local(&self, path: PathBuf) -> Result<ProfileSource> {
        let expanded = shellexpand::tilde(&path.to_string_lossy()).to_string();
        let path = PathBuf::from(expanded);

        if !path.exists() {
            anyhow::bail!("Path does not exist: {}", path.display());
        }

        // Copy to profiles directory
        let app_state = dotterswapper_core::AppState::new().await?;
        let config = app_state.config_manager.get().await;
        let profile_dir = config.profiles_dir.join(Uuid::new_v4().to_string());
        
        fs::create_dir_all(&profile_dir).await?;
        self.copy_dir_recursive(&path, &profile_dir).await?;

        Ok(ProfileSource::Local { path: profile_dir })
    }

    async fn create_from_git(&self, url: String, branch: Option<String>) -> Result<ProfileSource> {
        Ok(ProfileSource::Git {
            url,
            branch,
            subdir: None,
        })
    }

    async fn create_from_script(&self, url: String) -> Result<ProfileSource> {
        Ok(ProfileSource::Script {
            url,
            args: None,
        })
    }

    async fn create_from_archive(&self, url: String) -> Result<ProfileSource> {
        Ok(ProfileSource::Archive {
            url,
            strip_components: Some(1),
        })
    }

    async fn create_auto(&self, name: String) -> Result<ProfileSource> {
        // This would scan and pick the best match
        // For now, return an error guiding the user
        anyhow::bail!("Auto-detection not yet implemented. Please specify --from-path or use 'dotterswapper-skill agent scan-and-import'");
    }

    fn generate_name(&self, source: &ProfileSource) -> String {
        match source {
            ProfileSource::Local { path } => {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("local-profile")
                    .to_string()
            }
            ProfileSource::Git { url, .. } => {
                url.split('/').last()
                    .unwrap_or("git-profile")
                    .replace(".git", "")
            }
            ProfileSource::Script { url, .. } => {
                url.split('/').last()
                    .unwrap_or("script-profile")
            }
            ProfileSource::Archive { url, .. } => {
                url.split('/').last()
                    .unwrap_or("archive-profile")
                    .replace(".tar.gz", "")
                    .replace(".zip", "")
            }
        }
    }

    async fn generate_description(&self, profile: &Profile) -> Result<String> {
        let mut parts = Vec::new();

        match &profile.source {
            ProfileSource::Local { path } => {
                parts.push(format!("Local dotfiles from {}", path.display()));
            }
            ProfileSource::Git { url, branch, .. } => {
                parts.push(format!("Git repository: {}", url));
                if let Some(b) = branch {
                    parts.push(format!("Branch: {}", b));
                }
            }
            ProfileSource::Script { url, .. } => {
                parts.push(format!("Install script: {}", url));
            }
            ProfileSource::Archive { url, .. } => {
                parts.push(format!("Archive: {}", url));
            }
        }

        if let Some(wm) = &profile.metadata.window_manager {
            parts.push(format!("WM: {}", wm));
        }

        Ok(parts.join(" | "))
    }

    async fn extract_config_from_source(&self, path: &Path) -> Result<ProfileConfig> {
        // Check for dotterswapper.toml
        let ds_config = path.join("dotterswapper.toml");
        if ds_config.exists() {
            let content = fs::read_to_string(&ds_config).await?;
            if let Ok(config) = toml::from_str::<ProfileConfig>(&content) {
                return Ok(config);
            }
        }

        // Auto-detect
        let mut config = ProfileConfig::default();

        // Detect links from common patterns
        let patterns = [
            (".config", ".config"),
            (".local", ".local"),
            (".themes", ".themes"),
            (".icons", ".icons"),
            (".fonts", ".fonts"),
            ("bin", ".local/bin"),
            ("scripts", ".local/scripts"),
            (".zshrc", ".zshrc"),
            (".bashrc", ".bashrc"),
            (".config/fish/config.fish", ".config/fish/config.fish"),
            (".gitconfig", ".gitconfig"),
            (".tmux.conf", ".tmux.conf"),
            (".vimrc", ".vimrc"),
            (".xinitrc", ".xinitrc"),
            (".xprofile", ".xprofile"),
            (".profile", ".profile"),
        ];

        for (src, dst) in &patterns {
            let src_path = path.join(src);
            if src_path.exists() {
                config.links.insert(src.to_string(), dst.to_string());
            }
        }

        // Detect scripts as hooks
        let script_dirs = ["scripts", "bin", "hooks"];
        for dir in &script_dirs {
            let dir_path = path.join(dir);
            if dir_path.exists() && dir_path.is_dir() {
                let mut entries = fs::read_dir(&dir_path).await?;
                while let Some(entry) = entries.next_entry().await? {
                    let entry_path = entry.path();
                    if entry_path.is_file() {
                        let rel_path = entry_path.strip_prefix(path).unwrap_or(&entry_path);
                        let rel_str = rel_path.to_string_lossy().to_string();
                        
                        if self.is_hook_script(&rel_str) {
                            let name = entry_path.file_stem()
                                .and_then(|n| n.to_str())
                                .unwrap_or("hook")
                                .to_string();
                            
                            config.pre_hooks.push(Hook {
                                name: format!("pre-{}", name),
                                command: format!("./{}", rel_str),
                                shell: Some(self.config.default_shell.clone()),
                                run_once: false,
                                continue_on_error: true,
                            });
                        }
                    }
                }
            }
        }

        // Detect packages
        config.packages = self.detect_packages(path).await?;

        // Detect environment variables
        config.env_vars = self.detect_env_vars(path).await?;

        Ok(config)
    }

    fn is_hook_script(&self, path: &str) -> bool {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.ends_with(".sh") || name.ends_with(".fish") || name.ends_with(".py") ||
        name.contains("pre-") || name.contains("post-") || name.contains("hook") ||
        name == "install" || name == "setup" || name == "bootstrap"
    }

    async fn detect_packages(&self, path: &Path) -> Result<PackageList> {
        let mut packages = PackageList::default();

        let package_files = [
            ("pacman", "packages.pacman"),
            ("pacman", "packages.txt"),
            ("pacman", "pkglist.txt"),
            ("aur", "packages.aur"),
            ("aur", "aur-packages.txt"),
            ("cargo", "packages.cargo"),
            ("cargo", "cargo-packages.txt"),
            ("npm", "package.json"),
            ("npm", "packages.npm"),
            ("pip", "requirements.txt"),
            ("pip", "packages.pip"),
            ("flatpak", "packages.flatpak"),
            ("flatpak", "flatpak-packages.txt"),
        ];

        for (pkg_type, filename) in &package_files {
            let file_path = path.join(filename);
            if file_path.exists() {
                let content = fs::read_to_string(file_path).await?;
                let pkgs: Vec<String> = content.lines()
                    .map(|l| l.trim())
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .map(|l| l.to_string())
                    .collect();

                match *pkg_type {
                    "pacman" => packages.pacman = pkgs,
                    "aur" => packages.aur = pkgs,
                    "cargo" => packages.cargo = pkgs,
                    "npm" => packages.npm = pkgs,
                    "pip" => packages.pip = pkgs,
                    "flatpak" => packages.flatpak = pkgs,
                    _ => {}
                }
            }
        }

        Ok(packages)
    }

    async fn detect_env_vars(&self, path: &Path) -> Result<HashMap<String, String>> {
        let mut env_vars = HashMap::new();

        // Check for .env files
        let env_files = [".env", ".env.local", ".environment", "environment"];
        for env_file in &env_files {
            let file_path = path.join(env_file);
            if file_path.exists() {
                let content = fs::read_to_string(file_path).await?;
                for line in content.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    if let Some((key, value)) = line.split_once('=') {
                        env_vars.insert(key.trim().to_string(), value.trim().trim_matches('"').to_string());
                    }
                }
            }
        }

        // Check for env in dotterswapper.toml
        let ds_config = path.join("dotterswapper.toml");
        if ds_config.exists() {
            let content = fs::read_to_string(ds_config).await?;
            if let Ok(config) = toml::from_str::<ProfileConfig>(&content) {
                for (k, v) in config.env_vars {
                    env_vars.insert(k, v);
                }
            }
        }

        Ok(env_vars)
    }

    async fn copy_dir_recursive(&self, src: &Path, dst: &Path) -> Result<()> {
        if !dst.exists() {
            fs::create_dir_all(dst).await?;
        }

        let mut entries = fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());

            if src_path.is_dir() {
                self.copy_dir_recursive(&src_path, &dst_path).await?;
            } else {
                fs::copy(&src_path, &dst_path).await?;
            }
        }
        Ok(())
    }
}
//! Dotfiles discovery module

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::fs;
use walkdir::WalkDir;
use ignore::gitignore::GitignoreMatcher;
use ignore::Match;
use chrono::{DateTime, Utc};
use uuid::Uuid;
use tracing::{debug, info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryConfig {
    pub scan_paths: Vec<String>,
    pub deep_scan: bool,
    pub follow_symlinks: bool,
    pub max_depth: usize,
    pub ignore_patterns: Vec<String>,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            scan_paths: vec![
                "~/.dotfiles".to_string(),
                "~/.cfg".to_string(),
                "~/dotfiles".to_string(),
                "~/.local/share/chezmoi".to_string(),
                "~/.config/yadm".to_string(),
                "~/.local/share/stow".to_string(),
                "~/.config".to_string(),
            ],
            deep_scan: false,
            follow_symlinks: true,
            max_depth: 3,
            ignore_patterns: vec![
                ".git".to_string(),
                "node_modules".to_string(),
                "target".to_string(),
                ".cargo".to_string(),
                "__pycache__".to_string(),
                "*.swp".to_string(),
                "*.swo".to_string(),
                ".DS_Store".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConfigType {
    BareGit,
    Stow,
    Chezmoi,
    Dotbot,
    Yadm,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredConfig {
    pub id: Uuid,
    pub path: PathBuf,
    pub config_type: ConfigType,
    pub name: String,
    pub description: Option<String>,
    pub structure: ConfigStructure,
    pub metadata: ConfigMetadata,
    pub confidence: f32,
    pub discovered_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConfigStructure {
    pub links: usize,
    pub copies: usize,
    pub dirs: usize,
    pub hooks: usize,
    pub packages: PackageCounts,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PackageCounts {
    pub pacman: usize,
    pub aur: usize,
    pub cargo: usize,
    pub npm: usize,
    pub pip: usize,
    pub flatpak: usize,
    pub snap: usize,
    pub custom: HashMap<String, usize>,
}

impl PackageCounts {
    pub fn total(&self) -> usize {
        self.pacman + self.aur + self.cargo + self.npm + self.pip + self.flatpak + self.snap + 
        self.custom.values().sum::<usize>()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConfigMetadata {
    pub window_manager: Option<String>,
    pub shell: Option<String>,
    pub editor: Option<String>,
    pub terminal: Option<String>,
    pub bar: Option<String>,
    pub compositor: Option<String>,
    pub notification_daemon: Option<String>,
    pub launcher: Option<String>,
    pub lock_screen: Option<String>,
    pub gtk_theme: Option<String>,
    pub icon_theme: Option<String>,
    pub cursor_theme: Option<String>,
    pub font: Option<String>,
    pub last_commit: Option<DateTime<Utc>>,
    pub branch: Option<String>,
    pub remote: Option<String>,
    pub size_mb: f64,
    pub tags: Vec<String>,
}

pub struct DotfilesDiscovery {
    config: DiscoveryConfig,
    deep: bool,
    max_depth: usize,
    follow_symlinks: bool,
    type_filter: Option<ConfigType>,
    custom_paths: Vec<PathBuf>,
}

impl DotfilesDiscovery {
    pub fn new(config: DiscoveryConfig) -> Self {
        Self {
            config,
            deep: false,
            max_depth: 3,
            follow_symlinks: true,
            type_filter: None,
            custom_paths: Vec::new(),
        }
    }

    pub fn with_deep(mut self, deep: bool) -> Self {
        self.deep = deep;
        self
    }

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn with_follow_symlinks(mut self, follow: bool) -> Self {
        self.follow_symlinks = follow;
        self
    }

    pub fn with_type_filter(mut self, filter: Option<ConfigType>) -> Self {
        self.type_filter = filter;
        self
    }

    pub fn add_scan_path(&mut self, path: PathBuf) {
        self.custom_paths.push(path);
    }

    pub async fn scan(&self) -> Result<Vec<DiscoveredConfig>> {
        let mut all_results = Vec::new();

        // Scan configured paths
        for path_str in &self.config.scan_paths {
            let path = shellexpand::tilde(path_str).to_string();
            let path = PathBuf::from(path);
            if path.exists() {
                let results = self.scan_path(&path).await?;
                all_results.extend(results);
            }
        }

        // Scan custom paths
        for path in &self.custom_paths {
            if path.exists() {
                let results = self.scan_path(path).await?;
                all_results.extend(results);
            }
        }

        // Deduplicate by path
        all_results.sort_by(|a, b| a.path.cmp(&b.path));
        all_results.dedup_by(|a, b| a.path == b.path);

        // Filter by type if specified
        if let Some(filter) = self.type_filter {
            all_results.retain(|c| c.config_type == filter);
        }

        Ok(all_results)
    }

    pub async fn scan_path(&self, path: &Path) -> Result<Vec<DiscoveredConfig>> {
        let mut results = Vec::new();

        // Check for known config types
        if let Some(config) = self.detect_bare_git(path).await? {
            results.push(config);
        }
        if let Some(config) = self.detect_stow(path).await? {
            results.push(config);
        }
        if let Some(config) = self.detect_chezmoi(path).await? {
            results.push(config);
        }
        if let Some(config) = self.detect_dotbot(path).await? {
            results.push(config);
        }
        if let Some(config) = self.detect_yadm(path).await? {
            results.push(config);
        }
        if let Some(config) = self.detect_custom(path).await? {
            results.push(config);
        }

        // Deep scan subdirectories
        if self.deep {
            let mut depth = 0;
            for entry in WalkDir::new(path).max_depth(self.max_depth).follow_links(self.follow_symlinks) {
                let entry = entry?;
                if entry.depth() > 0 && entry.depth() <= self.max_depth as usize {
                    if entry.file_type().is_dir() {
                        let sub_path = entry.path();
                        if let Some(config) = self.detect_bare_git(sub_path).await? {
                            results.push(config);
                        }
                        if let Some(config) = self.detect_stow(sub_path).await? {
                            results.push(config);
                        }
                        if let Some(config) = self.detect_custom(sub_path).await? {
                            results.push(config);
                        }
                    }
                }
            }
        }

        Ok(results)
    }

    async fn detect_bare_git(&self, path: &Path) -> Result<Option<DiscoveredConfig>> {
        let git_dir = path.join(".git");
        let is_bare = git_dir.exists() && git_dir.join("config").exists();
        
        // Also check if the directory itself is a bare repo
        let config_file = path.join("config");
        let is_bare_alt = config_file.exists() && fs::read_to_string(&config_file).await
            .map(|c| c.contains("bare = true")).unwrap_or(false);

        if !is_bare && !is_bare_alt {
            return Ok(None);
        }

        // Get git info
        let (branch, remote, last_commit) = self.get_git_info(path).await;

        // Analyze structure
        let structure = self.analyze_git_structure(path).await?;
        let metadata = self.extract_metadata(path, &structure).await?;
        
        let name = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("bare-git")
            .to_string();

        let confidence = if is_bare { 0.95 } else { 0.85 };

        Ok(Some(DiscoveredConfig {
            id: Uuid::new_v4(),
            path: path.to_path_buf(),
            config_type: ConfigType::BareGit,
            name,
            description: Some(format!("Bare Git repository ({})", branch.as_deref().unwrap_or("unknown"))),
            structure,
            metadata,
            confidence,
            discovered_at: Utc::now(),
        }))
    }

    async fn detect_stow(&self, path: &Path) -> Result<Option<DiscoveredConfig>> {
        // Check for stow structure: directories that would be stowed
        let mut stow_dirs = 0;
        let mut total_files = 0;

        if let Ok(mut entries) = fs::read_dir(path).await {
            while let Some(entry) = entries.next_entry().await? {
                let entry_path = entry.path();
                if entry_path.is_dir() {
                    let name = entry_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    // Skip hidden directories and common non-stow dirs
                    if !name.starts_with('.') && name != "scripts" && name != "bin" {
                        stow_dirs += 1;
                        total_files += self.count_files_recursive(&entry_path).await?;
                    }
                }
            }
        }

        if stow_dirs == 0 {
            return Ok(None);
        }

        let structure = self.analyze_git_structure(path).await?;
        let metadata = self.extract_metadata(path, &structure).await?;
        
        let name = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("stow")
            .to_string();

        Ok(Some(DiscoveredConfig {
            id: Uuid::new_v4(),
            path: path.to_path_buf(),
            config_type: ConfigType::Stow,
            name,
            description: Some(format!("Stow-managed dotfiles ({} packages)", stow_dirs)),
            structure,
            metadata,
            confidence: 0.8,
            discovered_at: Utc::now(),
        }))
    }

    async fn detect_chezmoi(&self, path: &Path) -> Result<Option<DiscoveredConfig>> {
        let chezmoi_indicators = [
            path.join(".chezmoiignore"),
            path.join(".chezmoitemplates"),
            path.join("chezmoi.toml"),
            path.join("chezmoi.yaml"),
        ];

        let is_chezmoi = chezmoi_indicators.iter().any(|p| p.exists());

        if !is_chezmoi {
            // Check if it's the chezmoi source directory
            let source_dir = path.join("dot_config");
            let source_home = path.join("dot_home");
            if source_dir.exists() || source_home.exists() {
                return Ok(Some(self.create_chezmoi_config(path, true).await?));
            }
            return Ok(None);
        }

        Ok(Some(self.create_chezmoi_config(path, false).await?))
    }

    async fn create_chezmoi_config(&self, path: &Path, is_source: bool) -> Result<DiscoveredConfig> {
        let structure = self.analyze_git_structure(path).await?;
        let metadata = self.extract_metadata(path, &structure).await?;
        
        let name = if is_source {
            "chezmoi-source".to_string()
        } else {
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("chezmoi")
                .to_string()
        };

        Ok(DiscoveredConfig {
            id: Uuid::new_v4(),
            path: path.to_path_buf(),
            config_type: ConfigType::Chezmoi,
            name,
            description: Some("Chezmoi dotfiles configuration".to_string()),
            structure,
            metadata,
            confidence: 0.9,
            discovered_at: Utc::now(),
        })
    }

    async fn detect_dotbot(&self, path: &Path) -> Result<Option<DiscoveredConfig>> {
        let dotbot_files = [
            "install.conf.yaml",
            "install.conf.yml",
            "dotbot.yaml",
            "dotbot.yml",
        ];

        let has_dotbot = dotbot_files.iter().any(|f| path.join(f).exists());

        if !has_dotbot {
            // Check for dotbot subdirectory
            let dotbot_dir = path.join("dotbot");
            if dotbot_dir.exists() && dotbot_dir.join("install.conf.yaml").exists() {
                return Ok(Some(self.create_dotbot_config(path).await?));
            }
            return Ok(None);
        }

        Ok(Some(self.create_dotbot_config(path).await?))
    }

    async fn create_dotbot_config(&self, path: &Path) -> Result<DiscoveredConfig> {
        let structure = self.analyze_git_structure(path).await?;
        let metadata = self.extract_metadata(path, &structure).await?;
        
        let name = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("dotbot")
            .to_string();

        Ok(DiscoveredConfig {
            id: Uuid::new_v4(),
            path: path.to_path_buf(),
            config_type: ConfigType::Dotbot,
            name,
            description: Some("Dotbot dotfiles configuration".to_string()),
            structure,
            metadata,
            confidence: 0.85,
            discovered_at: Utc::now(),
        })
    }

    async fn detect_yadm(&self, path: &Path) -> Result<Option<DiscoveredConfig>> {
        let yadm_dir = path.join(".git");
        let yadm_config = path.join("config");
        let yadm_encrypt = path.join("encrypt");

        let is_yadm = yadm_dir.exists() && (yadm_config.exists() || yadm_encrypt.exists());

        if !is_yadm {
            return Ok(None);
        }

        let structure = self.analyze_git_structure(path).await?;
        let metadata = self.extract_metadata(path, &structure).await?;
        
        Ok(Some(DiscoveredConfig {
            id: Uuid::new_v4(),
            path: path.to_path_buf(),
            config_type: ConfigType::Yadm,
            name: "yadm".to_string(),
            description: Some("YADM (Yet Another Dotfiles Manager) configuration".to_string()),
            structure,
            metadata,
            confidence: 0.85,
            discovered_at: Utc::now(),
        }))
    }

    async fn detect_custom(&self, path: &Path) -> Result<Option<DiscoveredConfig>> {
        // Skip if already detected as known type
        if self.detect_bare_git(path).await?.is_some() {
            return Ok(None);
        }
        if self.detect_stow(path).await?.is_some() {
            return Ok(None);
        }
        if self.detect_chezmoi(path).await?.is_some() {
            return Ok(None);
        }
        if self.detect_dotbot(path).await?.is_some() {
            return Ok(None);
        }
        if self.detect_yadm(path).await?.is_some() {
            return Ok(None);
        }

        // Check for common dotfiles patterns
        let mut score = 0;
        let mut reasons = Vec::new();

        // Check for config directories
        let config_dir = path.join(".config");
        if config_dir.exists() && config_dir.is_dir() {
            let entries = fs::read_dir(&config_dir).await?;
            let count = entries.count().await;
            if count > 0 {
                score += 20;
                reasons.push(format!("{} config dirs", count));
            }
        }

        // Check for common dotfiles
        let dotfiles = [".zshrc", ".bashrc", ".config/fish/config.fish", ".gitconfig", ".tmux.conf", ".vimrc"];
        for dotfile in &dotfiles {
            if path.join(dotfile).exists() {
                score += 10;
                reasons.push(dotfile.to_string());
            }
        }

        // Check for scripts/bin
        if path.join("scripts").exists() || path.join("bin").exists() {
            score += 15;
            reasons.push("scripts/bin".to_string());
        }

        // Check for dotterswapper.toml
        if path.join("dotterswapper.toml").exists() {
            score += 50;
            reasons.push("dotterswapper.toml".to_string());
        }

        if score < 30 {
            return Ok(None);
        }

        let structure = self.analyze_git_structure(path).await?;
        let metadata = self.extract_metadata(path, &structure).await?;
        
        let name = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("custom")
            .to_string();

        Ok(Some(DiscoveredConfig {
            id: Uuid::new_v4(),
            path: path.to_path_buf(),
            config_type: ConfigType::Custom,
            name,
            description: Some(format!("Custom dotfiles configuration ({})", reasons.join(", "))),
            structure,
            metadata,
            confidence: (score as f32 / 100.0).min(0.95),
            discovered_at: Utc::now(),
        }))
    }

    async fn analyze_git_structure(&self, path: &Path) -> Result<ConfigStructure> {
        let mut structure = ConfigStructure::default();
        let mut matcher = self.create_matcher()?;

        let walker = WalkDir::new(path)
            .max_depth(self.max_depth)
            .follow_links(self.follow_symlinks);

        for entry in walker {
            let entry = entry?;
            let entry_path = entry.path();

            // Check ignore patterns
            if let Some(ref matcher) = matcher {
                if matches!(matcher.matched(entry_path, entry.file_type().is_dir()), Match::Ignore(_)) {
                    continue;
                }
            }

            if entry.file_type().is_file() {
                let rel_path = entry_path.strip_prefix(path).unwrap_or(entry_path);
                let rel_str = rel_path.to_string_lossy().to_string();
                structure.files.push(rel_str.clone());

                // Categorize files
                if self.is_dotfile(&rel_str) {
                    structure.links += 1;
                } else if self.is_script(&rel_str) {
                    structure.hooks += 1;
                }
            } else if entry.file_type().is_dir() {
                let rel_path = entry_path.strip_prefix(path).unwrap_or(entry_path);
                let rel_str = rel_path.to_string_lossy().to_string();
                
                // Check if it's a config directory
                if rel_str.starts_with(".config/") || rel_str == ".config" {
                    structure.dirs += 1;
                }
            }
        }

        // Look for package files
        structure.packages = self.find_packages(path).await?;

        Ok(structure)
    }

    fn create_matcher(&self) -> Result<Option<GitignoreMatcher>> {
        if self.config.ignore_patterns.is_empty() {
            return Ok(None);
        }

        let mut builder = ignore::gitignore::GitignoreBuilder::new(".");
        for pattern in &self.config.ignore_patterns {
            builder.add_line(None, pattern)?;
        }
        Ok(builder.build().ok())
    }

    fn is_dotfile(&self, path: &str) -> bool {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with('.') && !name.ends_with(".swp") && !name.ends_with(".swo")
    }

    fn is_script(&self, path: &str) -> bool {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.ends_with(".sh") || name.ends_with(".fish") || name.ends_with(".py") || 
        name.ends_with(".rb") || name.ends_with(".js") || name.ends_with(".ts") ||
        name == "install" || name == "setup" || name == "bootstrap"
    }

    async fn count_files_recursive(&self, path: &Path) -> Result<usize> {
        let mut count = 0;
        let walker = WalkDir::new(path).max_depth(5).follow_links(self.follow_symlinks);
        for entry in walker {
            if entry?.file_type().is_file() {
                count += 1;
            }
        }
        Ok(count)
    }

    async fn find_packages(&self, path: &Path) -> Result<PackageCounts> {
        let mut packages = PackageCounts::default();

        // Check for package files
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
                let count = content.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#')).count();
                match *pkg_type {
                    "pacman" => packages.pacman = count,
                    "aur" => packages.aur = count,
                    "cargo" => packages.cargo = count,
                    "npm" => packages.npm = count,
                    "pip" => packages.pip = count,
                    "flatpak" => packages.flatpak = count,
                    _ => {}
                }
            }
        }

        // Also check for dotterswapper.toml
        let ds_config = path.join("dotterswapper.toml");
        if ds_config.exists() {
            let content = fs::read_to_string(ds_config).await?;
            if let Ok(config) = toml::from_str::<dotterswapper_core::ProfileConfig>(&content) {
                packages.pacman = config.packages.pacman.len();
                packages.aur = config.packages.aur.len();
                packages.cargo = config.packages.cargo.len();
                packages.npm = config.packages.npm.len();
                packages.pip = config.packages.pip.len();
                packages.flatpak = config.packages.flatpak.len();
                for (k, v) in config.packages.custom {
                    packages.custom.insert(k, v.len());
                }
            }
        }

        Ok(packages)
    }

    async fn extract_metadata(&self, path: &Path, structure: &ConfigStructure) -> Result<ConfigMetadata> {
        let mut metadata = ConfigMetadata::default();

        // Detect window manager
        metadata.window_manager = self.detect_window_manager(path, structure).await;

        // Detect shell
        metadata.shell = self.detect_shell(path, structure).await;

        // Detect editor
        metadata.editor = self.detect_editor(path, structure).await;

        // Detect terminal
        metadata.terminal = self.detect_terminal(path, structure).await;

        // Detect bar
        metadata.bar = self.detect_bar(path, structure).await;

        // Get git info
        let (branch, remote, last_commit) = self.get_git_info(path).await;
        metadata.branch = branch;
        metadata.remote = remote;
        metadata.last_commit = last_commit;

        // Calculate size
        metadata.size_mb = self.calculate_size(path).await?;

        // Add tags
        metadata.tags = self.generate_tags(&metadata, structure);

        Ok(metadata)
    }

    async fn detect_window_manager(&self, path: &Path, structure: &ConfigStructure) -> Option<String> {
        let wm_configs = [
            ("hyprland", ".config/hypr"),
            ("i3", ".config/i3"),
            ("sway", ".config/sway"),
            ("wayfire", ".config/wayfire"),
            ("river", ".config/river"),
            ("niri", ".config/niri"),
            ("dwm", ".config/dwm"),
            ("awesome", ".config/awesome"),
            ("bspwm", ".config/bspwm"),
            ("qtile", ".config/qtile"),
            ("xmonad", ".config/xmonad"),
        ];

        for (wm, config_path) in &wm_configs {
            if path.join(config_path).exists() {
                return Some(wm.to_string());
            }
        }

        // Check files for WM references
        for file in &structure.files {
            let content = fs::read_to_string(path.join(file)).await.ok()?;
            if content.contains("hyprland") || content.contains("Hyprland") {
                return Some("hyprland".to_string());
            }
            if content.contains("i3") && content.contains("config") {
                return Some("i3".to_string());
            }
        }

        None
    }

    async fn detect_shell(&self, path: &Path, structure: &ConfigStructure) -> Option<String> {
        let shell_configs = [
            ("fish", ".config/fish/config.fish"),
            ("zsh", ".zshrc"),
            ("bash", ".bashrc"),
            ("nu", ".config/nushell/config.nu"),
            ("elvish", ".config/elvish/config.elv"),
        ];

        for (shell, config_path) in &shell_configs {
            if path.join(config_path).exists() {
                return Some(shell.to_string());
            }
        }

        None
    }

    async fn detect_editor(&self, path: &Path, structure: &ConfigStructure) -> Option<String> {
        let editor_configs = [
            ("neovim", ".config/nvim"),
            ("vim", ".vimrc"),
            ("helix", ".config/helix"),
            ("kakoune", ".config/kak"),
            ("vis", ".config/vis"),
            ("micro", ".config/micro"),
            ("vscode", ".config/Code"),
            ("vscodium", ".config/VSCodium"),
        ];

        for (editor, config_path) in &editor_configs {
            if path.join(config_path).exists() {
                return Some(editor.to_string());
            }
        }

        None
    }

    async fn detect_terminal(&self, path: &Path, structure: &ConfigStructure) -> Option<String> {
        let terminal_configs = [
            ("kitty", ".config/kitty"),
            ("ghostty", ".config/ghostty"),
            ("alacritty", ".config/alacritty"),
            ("wezterm", ".config/wezterm"),
            ("foot", ".config/foot"),
            ("konsole", ".config/konsole"),
            ("gnome-terminal", ".config/gnome-terminal"),
            ("tilix", ".config/tilix"),
        ];

        for (terminal, config_path) in &terminal_configs {
            if path.join(config_path).exists() {
                return Some(terminal.to_string());
            }
        }

        None
    }

    async fn detect_bar(&self, path: &Path, structure: &ConfigStructure) -> Option<String> {
        let bar_configs = [
            ("waybar", ".config/waybar"),
            ("polybar", ".config/polybar"),
            ("eww", ".config/eww"),
            ("i3status", ".config/i3status"),
            ("i3blocks", ".config/i3blocks"),
            ("polybar", ".config/polybar"),
        ];

        for (bar, config_path) in &bar_configs {
            if path.join(config_path).exists() {
                return Some(bar.to_string());
            }
        }

        None
    }

    async fn get_git_info(&self, path: &Path) -> (Option<String>, Option<String>, Option<DateTime<Utc>>) {
        let mut branch = None;
        let mut remote = None;
        let mut last_commit = None;

        // Get branch
        if let Ok(output) = Command::new("git")
            .args(["branch", "--show-current"])
            .current_dir(path)
            .output()
        {
            if output.status.success() {
                branch = Some(String::from_utf8_lossy(&output.stdout).trim().to_string());
            }
        }

        // Get remote
        if let Ok(output) = Command::new("git")
            .args(["remote", "get-url", "origin"])
            .current_dir(path)
            .output()
        {
            if output.status.success() {
                remote = Some(String::from_utf8_lossy(&output.stdout).trim().to_string());
            }
        }

        // Get last commit
        if let Ok(output) = Command::new("git")
            .args(["log", "-1", "--format=%ci"])
            .current_dir(path)
            .output()
        {
            if output.status.success() {
                let date_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if let Ok(dt) = DateTime::parse_from_str(&date_str, "%Y-%m-%d %H:%M:%S %z") {
                    last_commit = Some(dt.with_timezone(&Utc));
                }
            }
        }

        (branch, remote, last_commit)
    }

    async fn calculate_size(&self, path: &Path) -> Result<f64> {
        let mut total_size = 0u64;
        let walker = WalkDir::new(path).follow_links(self.follow_symlinks);
        for entry in walker {
            let entry = entry?;
            if entry.file_type().is_file() {
                if let Ok(meta) = entry.metadata() {
                    total_size += meta.len();
                }
            }
        }
        Ok(total_size as f64 / 1_048_576.0) // MB
    }

    fn generate_tags(&self, metadata: &ConfigMetadata, structure: &ConfigStructure) -> Vec<String> {
        let mut tags = Vec::new();

        if let Some(wm) = &metadata.window_manager {
            tags.push(format!("wm:{}", wm));
        }
        if let Some(shell) = &metadata.shell {
            tags.push(format!("shell:{}", shell));
        }
        if let Some(editor) = &metadata.editor {
            tags.push(format!("editor:{}", editor));
        }
        if let Some(terminal) = &metadata.terminal {
            tags.push(format!("terminal:{}", terminal));
        }
        if let Some(bar) = &metadata.bar {
            tags.push(format!("bar:{}", bar));
        }

        if structure.packages.total() > 50 {
            tags.push("heavy".to_string());
        } else if structure.packages.total() < 10 {
            tags.push("minimal".to_string());
        }

        tags
    }
}
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub source: ProfileSource,
    pub config: ProfileConfig,
    pub metadata: ProfileMetadata,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_applied: Option<DateTime<Utc>>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProfileSource {
    /// Local directory with dotfiles
    Local { path: PathBuf },
    /// Git repository
    Git { url: String, branch: Option<String>, subdir: Option<String> },
    /// Curl | bash script URL
    Script { url: String, args: Option<String> },
    /// Archive URL (tar.gz, zip)
    Archive { url: String, strip_components: Option<usize> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ProfileConfig {
    /// Files/directories to symlink (source -> target relative to $HOME)
    pub links: HashMap<String, String>,
    /// Files to copy instead of symlink
    pub copies: HashMap<String, String>,
    /// Directories to create
    pub dirs: Vec<String>,
    /// Pre-apply hooks (commands to run before applying)
    pub pre_hooks: Vec<Hook>,
    /// Post-apply hooks (commands to run after applying)
    pub post_hooks: Vec<Hook>,
    /// Packages to install (pacman, yay, paru, cargo, npm, pip, etc.)
    pub packages: PackageList,
    /// Environment variables to set
    pub env_vars: HashMap<String, String>,
    /// Files to backup before applying
    pub backup_patterns: Vec<String>,
    /// Ignore patterns (glob)
    pub ignore: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct PackageList {
    pub pacman: Vec<String>,
    pub aur: Vec<String>, // yay, paru
    pub cargo: Vec<String>,
    pub npm: Vec<String>,
    pub pip: Vec<String>,
    pub flatpak: Vec<String>,
    pub snap: Vec<String>,
    pub custom: HashMap<String, Vec<String>>, // custom package managers
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hook {
    pub name: String,
    pub command: String,
    pub shell: Option<String>, // default: fish
    pub run_once: bool, // only run on first apply
    pub continue_on_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ProfileMetadata {
    pub author: Option<String>,
    pub version: Option<String>,
    pub tags: Vec<String>,
    pub screenshot: Option<String>, // path or URL
    pub readme: Option<String>,
    pub dependencies: Vec<String>, // other profile IDs this depends on
    pub min_dotterswapper_version: Option<String>,
}

impl Profile {
    pub fn new(name: String, source: ProfileSource) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            description: None,
            source,
            config: ProfileConfig::default(),
            metadata: ProfileMetadata::default(),
            created_at: now,
            updated_at: now,
            last_applied: None,
            is_active: false,
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = Some(desc);
        self
    }

    pub fn with_config(mut self, config: ProfileConfig) -> Self {
        self.config = config;
        self
    }

    pub fn with_metadata(mut self, metadata: ProfileMetadata) -> Self {
        self.metadata = metadata;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub profiles_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub default_shell: String,
    pub auto_backup: bool,
    pub backup_retention_days: u32,
    pub parallel_hooks: bool,
    pub confirm_before_apply: bool,
    pub show_diff: bool,
    pub theme: ThemeConfig,
    pub keybindings: KeybindingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeConfig {
    pub name: String,
    pub colors: ColorScheme,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ColorScheme {
    pub bg: String,
    pub fg: String,
    pub primary: String,
    pub secondary: String,
    pub accent: String,
    pub success: String,
    pub warning: String,
    pub error: String,
    pub border: String,
    pub selection: String,
    pub muted: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeybindingConfig {
    pub quit: String,
    pub apply: String,
    pub back: String,
    pub help: String,
    pub search: String,
    pub new_profile: String,
    pub edit_profile: String,
    pub delete_profile: String,
    pub import: String,
    pub export: String,
    pub refresh: String,
    pub toggle_active: String,
    pub view_logs: String,
    pub settings: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        let base_dir = directories::ProjectDirs::from("com", "dotterswapper", "DotterSwapper")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| dirs::home_dir().unwrap().join(".local/share/dotterswapper"));

        Self {
            profiles_dir: base_dir.join("profiles"),
            backups_dir: base_dir.join("backups"),
            temp_dir: base_dir.join("temp"),
            default_shell: "fish".to_string(),
            auto_backup: true,
            backup_retention_days: 30,
            parallel_hooks: false,
            confirm_before_apply: true,
            show_diff: true,
            theme: ThemeConfig::default(),
            keybindings: KeybindingConfig::default(),
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            name: "tokyo-night".to_string(),
            colors: ColorScheme::tokyo_night(),
        }
    }
}

impl ColorScheme {
    pub fn tokyo_night() -> Self {
        Self {
            bg: "#1a1b26".to_string(),
            fg: "#c0caf5".to_string(),
            primary: "#7aa2f7".to_string(),
            secondary: "#bb9af7".to_string(),
            accent: "#e0af68".to_string(),
            success: "#9ece6a".to_string(),
            warning: "#f7768e".to_string(),
            error: "#ff9e64".to_string(),
            border: "#292e42".to_string(),
            selection: "#3b4261".to_string(),
            muted: "#565f89".to_string(),
        }
    }

    pub fn catppuccin_mocha() -> Self {
        Self {
            bg: "#1e1e2e".to_string(),
            fg: "#cdd6f4".to_string(),
            primary: "#89b4fa".to_string(),
            secondary: "#f5c2e7".to_string(),
            accent: "#fab387".to_string(),
            success: "#a6e3a1".to_string(),
            warning: "#f9e2af".to_string(),
            error: "#f38ba8".to_string(),
            border: "#313244".to_string(),
            selection: "#45475a".to_string(),
            muted: "#6c7086".to_string(),
        }
    }

    pub fn dracula() -> Self {
        Self {
            bg: "#282a36".to_string(),
            fg: "#f8f8f2".to_string(),
            primary: "#bd93f9".to_string(),
            secondary: "#ff79c6".to_string(),
            accent: "#f1fa8c".to_string(),
            success: "#50fa7b".to_string(),
            warning: "#ffb86c".to_string(),
            error: "#ff5555".to_string(),
            border: "#44475a".to_string(),
            selection: "#44475a".to_string(),
            muted: "#6272a4".to_string(),
        }
    }

    pub fn nord() -> Self {
        Self {
            bg: "#2e3440".to_string(),
            fg: "#d8dee9".to_string(),
            primary: "#88c0d0".to_string(),
            secondary: "#b48ead".to_string(),
            accent: "#ebcb8b".to_string(),
            success: "#a3be8c".to_string(),
            warning: "#e5e9f0".to_string(),
            error: "#bf616a".to_string(),
            border: "#3b4252".to_string(),
            selection: "#434c5e".to_string(),
            muted: "#4c566a".to_string(),
        }
    }

    pub fn everforest() -> Self {
        Self {
            bg: "#2d353b".to_string(),
            fg: "#d3c6aa".to_string(),
            primary: "#7fbbb3".to_string(),
            secondary: "#d699b6".to_string(),
            accent: "#e69875".to_string(),
            success: "#a7c080".to_string(),
            warning: "#dbbc7f".to_string(),
            error: "#e67e80".to_string(),
            border: "#3a434b".to_string(),
            selection: "#3a434b".to_string(),
            muted: "#7a8478".to_string(),
        }
    }
}

impl Default for KeybindingConfig {
    fn default() -> Self {
        Self {
            quit: "q".to_string(),
            apply: "Enter".to_string(),
            back: "Esc".to_string(),
            help: "?".to_string(),
            search: "/".to_string(),
            new_profile: "n".to_string(),
            edit_profile: "e".to_string(),
            delete_profile: "d".to_string(),
            import: "i".to_string(),
            export: "x".to_string(),
            refresh: "r".to_string(),
            toggle_active: "Space".to_string(),
            view_logs: "l".to_string(),
            settings: "s".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupInfo {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub profile_name: String,
    pub files: Vec<BackedUpFile>,
    pub created_at: DateTime<Utc>,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackedUpFile {
    pub original_path: PathBuf,
    pub backup_path: PathBuf,
    pub is_symlink: bool,
    pub target: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApplyResult {
    pub success: bool,
    pub profile_id: Uuid,
    pub applied_files: Vec<AppliedFile>,
    pub failed_files: Vec<FailedFile>,
    pub hooks_run: Vec<HookResult>,
    pub packages_installed: Vec<String>,
    pub packages_failed: Vec<String>,
    pub backup_id: Option<Uuid>,
    pub duration_ms: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppliedFile {
    pub source: PathBuf,
    pub target: PathBuf,
    pub action: FileAction,
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum FileAction {
    Symlinked,
    Copied,
    DirectoryCreated,
    Skipped,
    BackedUp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FailedFile {
    pub source: PathBuf,
    pub target: PathBuf,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HookResult {
    pub hook_name: String,
    pub success: bool,
    pub output: String,
    pub error: Option<String>,
    pub duration_ms: u64,
}
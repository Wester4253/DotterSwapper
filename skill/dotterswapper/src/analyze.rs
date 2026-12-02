//! Configuration analysis module

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::fs;
use walkdir::WalkDir;
use tracing::{debug, info};

use crate::discover::{DiscoveredConfig, ConfigMetadata, ConfigStructure, PackageCounts};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnalysisConfig {
    pub extract_packages: bool,
    pub extract_hooks: bool,
    pub detect_wm: bool,
    pub detect_shell: bool,
    pub detect_editor: bool,
    pub detect_terminal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedConfig {
    pub source: DiscoveredConfig,
    pub structure: DetailedStructure,
    pub metadata: EnhancedMetadata,
    pub recommendations: Vec<Recommendation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DetailedStructure {
    pub links: HashMap<String, String>,      // source -> target
    pub copies: HashMap<String, String>,     // source -> target
    pub dirs: Vec<String>,
    pub hooks: Vec<HookInfo>,
    pub packages: PackageDetails,
    pub env_vars: HashMap<String, String>,
    pub ignore_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookInfo {
    pub name: String,
    pub command: String,
    pub shell: Option<String>,
    pub trigger: HookTrigger,
    pub run_once: bool,
    pub continue_on_error: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookTrigger {
    PreApply,
    PostApply,
    PreRemove,
    PostRemove,
    PreUpdate,
    PostUpdate,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PackageDetails {
    pub pacman: Vec<String>,
    pub aur: Vec<String>,
    pub cargo: Vec<String>,
    pub npm: Vec<String>,
    pub pip: Vec<String>,
    pub flatpak: Vec<String>,
    pub snap: Vec<String>,
    pub custom: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EnhancedMetadata {
    pub base: ConfigMetadata,
    pub detected_wm: Option<String>,
    pub detected_shell: Option<String>,
    pub detected_editor: Option<String>,
    pub detected_terminal: Option<String>,
    pub detected_bar: Option<String>,
    pub detected_compositor: Option<String>,
    pub detected_notification: Option<String>,
    pub detected_launcher: Option<String>,
    pub detected_lock: Option<String>,
    pub theme_info: ThemeInfo,
    pub dotterswapper_config: Option<dotterswapper_core::ProfileConfig>,
    pub complexity_score: f32,
    pub estimated_apply_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThemeInfo {
    pub gtk_theme: Option<String>,
    pub icon_theme: Option<String>,
    pub cursor_theme: Option<String>,
    pub font: Option<String>,
    pub color_scheme: Option<String>, // dark, light, auto
    pub wallpaper: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub category: RecommendationCategory,
    pub title: String,
    pub description: String,
    pub priority: RecommendationPriority,
    pub action: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationCategory {
    Package,
    Hook,
    Config,
    Security,
    Performance,
    Compatibility,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationPriority {
    Low,
    Medium,
    High,
    Critical,
}

pub struct ConfigAnalyzer {
    config: AnalysisConfig,
}

impl ConfigAnalyzer {
    pub fn new(config: AnalysisConfig) -> Self {
        Self { config }
    }

    pub async fn analyze(&self, discovered: &DiscoveredConfig) -> Result<AnalyzedConfig> {
        let detailed_structure = self.analyze_structure(&discovered.path).await?;
        let enhanced_metadata = self.enhance_metadata(&discovered.path, &discovered.metadata, &detailed_structure).await?;
        let recommendations = self.generate_recommendations(&discovered.path, &detailed_structure, &enhanced_metadata).await?;

        Ok(AnalyzedConfig {
            source: discovered.clone(),
            structure: detailed_structure,
            metadata: enhanced_metadata,
            recommendations,
        })
    }

    async fn analyze_structure(&self, path: &Path) -> Result<DetailedStructure> {
        let mut structure = DetailedStructure::default();

        // Check for dotterswapper.toml first
        let ds_config = path.join("dotterswapper.toml");
        if ds_config.exists() {
            let content = fs::read_to_string(&ds_config).await?;
            if let Ok(config) = toml::from_str::<dotterswapper_core::ProfileConfig>(&content) {
                structure.links = config.links;
                structure.copies = config.copies;
                structure.dirs = config.dirs;
                structure.hooks = config.pre_hooks.iter().chain(config.post_hooks.iter())
                    .map(|h| HookInfo {
                        name: h.name.clone(),
                        command: h.command.clone(),
                        shell: h.shell.clone(),
                        trigger: if config.pre_hooks.iter().any(|ph| ph.name == h.name) { HookTrigger::PreApply } else { HookTrigger::PostApply },
                        run_once: h.run_once,
                        continue_on_error: h.continue_on_error,
                    })
                    .collect();
                structure.packages = self.convert_packages(&config.packages);
                structure.env_vars = config.env_vars;
                structure.ignore_patterns = config.ignore;
                structure.dotterswapper_config = Some(config);
            }
        }

        // If no dotterswapper.toml, auto-detect
        if structure.links.is_empty() && structure.copies.is_empty() {
            self.auto_detect_structure(path, &mut structure).await?;
        }

        // Extract hooks from scripts
        if self.config.extract_hooks {
            self.extract_hooks_from_scripts(path, &mut structure).await?;
        }

        // Extract packages from package files
        if self.config.extract_packages {
            self.extract_packages_from_files(path, &mut structure).await?;
        }

        Ok(structure)
    }

    async fn auto_detect_structure(&self, path: &Path, structure: &mut DetailedStructure) -> Result<()> {
        let walker = WalkDir::new(path).max_depth(3);

        for entry in walker {
            let entry = entry?;
            let entry_path = entry.path();

            if entry.file_type().is_file() {
                let rel_path = entry_path.strip_prefix(path).unwrap_or(entry_path);
                let rel_str = rel_path.to_string_lossy().to_string();

                // Detect dotfiles (files starting with . or in .config)
                if self.is_candidate_dotfile(&rel_str) {
                    let target = self.guess_target_path(&rel_str);
                    structure.links.insert(rel_str, target);
                }
            } else if entry.file_type().is_dir() {
                let rel_path = entry_path.strip_prefix(path).unwrap_or(entry_path);
                let rel_str = rel_path.to_string_lossy().to_string();

                if rel_str.starts_with(".config/") || rel_str == ".config" {
                    structure.dirs.push(rel_str);
                }
            }
        }

        Ok(())
    }

    fn is_candidate_dotfile(&self, path: &str) -> bool {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        
        // Skip ignored files
        if name.ends_with(".swp") || name.ends_with(".swo") || name.ends_with(".bak") || name.ends_with(".backup") {
            return false;
        }

        // Skip documentation
        if name.ends_with(".md") || name.ends_with(".txt") || name.ends_with(".rst") {
            return false;
        }

        // Skip license
        if name.to_lowercase().contains("license") || name.to_lowercase().contains("readme") {
            return false;
        }

        // Dotfiles in root
        if name.starts_with('.') && path == name {
            return true;
        }

        // Config files
        if path.starts_with(".config/") {
            return true;
        }

        // Local files
        if path.starts_with(".local/") {
            return true;
        }

        // Scripts
        if path.starts_with("scripts/") || path.starts_with("bin/") {
            return true;
        }

        false
    }

    fn guess_target_path(&self, source: &str) -> String {
        if source.starts_with(".config/") {
            source.to_string()
        } else if source.starts_with(".local/") {
            source.to_string()
        } else if source.starts_with("scripts/") || source.starts_with("bin/") {
            format!(".local/{}", source)
        } else {
            source.to_string()
        }
    }

    async fn extract_hooks_from_scripts(&self, path: &Path, structure: &mut DetailedStructure) -> Result<()> {
        let script_dirs = ["scripts", "bin", "hooks", ".hooks"];
        
        for dir in &script_dirs {
            let dir_path = path.join(dir);
            if dir_path.exists() && dir_path.is_dir() {
                let walker = WalkDir::new(&dir_path).max_depth(2);
                for entry in walker {
                    let entry = entry?;
                    if entry.file_type().is_file() {
                        let rel_path = entry.path().strip_prefix(path).unwrap_or(entry.path());
                        let rel_str = rel_path.to_string_lossy().to_string();
                        
                        // Check if it's a hook script
                        if self.is_hook_script(&rel_str) {
                            let content = fs::read_to_string(entry.path()).await?;
                            let (trigger, name) = self.analyze_hook_script(&content, &rel_str);
                            
                            structure.hooks.push(HookInfo {
                                name,
                                command: format!("./{}", rel_str),
                                shell: self.detect_shell_from_shebang(&content),
                                trigger,
                                run_once: false,
                                continue_on_error: false,
                            });
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn is_hook_script(&self, path: &str) -> bool {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.ends_with(".sh") || name.ends_with(".fish") || name.ends_with(".py") ||
        name.contains("pre-") || name.contains("post-") || name.contains("hook") ||
        name == "install" || name == "setup" || name == "bootstrap"
    }

    fn analyze_hook_script(&self, content: &str, path: &str) -> (HookTrigger, String) {
        let name = Path::new(path).file_stem().and_then(|n| n.to_str()).unwrap_or("hook").to_string();
        
        let trigger = if path.contains("pre-") || content.contains("pre_apply") || content.contains("before apply") {
            HookTrigger::PreApply
        } else if path.contains("post-") || content.contains("post_apply") || content.contains("after apply") {
            HookTrigger::PostApply
        } else if path.contains("pre-remove") || content.contains("pre_remove") {
            HookTrigger::PreRemove
        } else if path.contains("post-remove") || content.contains("post_remove") {
            HookTrigger::PostRemove
        } else {
            HookTrigger::PostApply // Default
        };

        (trigger, name)
    }

    fn detect_shell_from_shebang(&self, content: &str) -> Option<String> {
        let first_line = content.lines().next().unwrap_or("");
        if first_line.starts_with("#!") {
            if first_line.contains("fish") { return Some("fish".to_string()); }
            if first_line.contains("bash") { return Some("bash".to_string()); }
            if first_line.contains("zsh") { return Some("zsh".to_string()); }
            if first_line.contains("python") { return Some("python".to_string()); }
            if first_line.contains("sh") { return Some("sh".to_string()); }
        }
        None
    }

    async fn extract_packages_from_files(&self, path: &Path, structure: &mut DetailedStructure) -> Result<()> {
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
                let packages: Vec<String> = content.lines()
                    .map(|l| l.trim())
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .map(|l| l.to_string())
                    .collect();

                match *pkg_type {
                    "pacman" => structure.packages.pacman.extend(packages),
                    "aur" => structure.packages.aur.extend(packages),
                    "cargo" => structure.packages.cargo.extend(packages),
                    "npm" => structure.packages.npm.extend(packages),
                    "pip" => structure.packages.pip.extend(packages),
                    "flatpak" => structure.packages.flatpak.extend(packages),
                    _ => {}
                }
            }
        }

        Ok(())
    }

    fn convert_packages(&self, pkgs: &dotterswapper_core::PackageList) -> PackageDetails {
        PackageDetails {
            pacman: pkgs.pacman.clone(),
            aur: pkgs.aur.clone(),
            cargo: pkgs.cargo.clone(),
            npm: pkgs.npm.clone(),
            pip: pkgs.pip.clone(),
            flatpak: pkgs.flatpak.clone(),
            snap: pkgs.snap.clone(),
            custom: pkgs.custom.clone(),
        }
    }

    async fn enhance_metadata(
        &self,
        path: &Path,
        base: &ConfigMetadata,
        structure: &DetailedStructure,
    ) -> Result<EnhancedMetadata> {
        let mut enhanced = EnhancedMetadata {
            base: base.clone(),
            ..Default::default()
        };

        // Detect WM
        if self.config.detect_wm {
            enhanced.detected_wm = self.detect_wm_detailed(path, structure).await;
        }

        // Detect shell
        if self.config.detect_shell {
            enhanced.detected_shell = self.detect_shell_detailed(path, structure).await;
        }

        // Detect editor
        if self.config.detect_editor {
            enhanced.detected_editor = self.detect_editor_detailed(path, structure).await;
        }

        // Detect terminal
        if self.config.detect_terminal {
            enhanced.detected_terminal = self.detect_terminal_detailed(path, structure).await;
        }

        // Detect bar, compositor, notification, launcher, lock
        enhanced.detected_bar = self.detect_bar_detailed(path, structure).await;
        enhanced.detected_compositor = self.detect_compositor_detailed(path, structure).await;
        enhanced.detected_notification = self.detect_notification_detailed(path, structure).await;
        enhanced.detected_launcher = self.detect_launcher_detailed(path, structure).await;
        enhanced.detected_lock = self.detect_lock_detailed(path, structure).await;

        // Extract theme info
        enhanced.theme_info = self.extract_theme_info(path, structure).await?;

        // Calculate complexity score
        enhanced.complexity_score = self.calculate_complexity(structure);
        enhanced.estimated_apply_time_ms = self.estimate_apply_time(structure);

        Ok(enhanced)
    }

    async fn detect_wm_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let wm_indicators = [
            ("hyprland", vec![".config/hypr/hyprland.conf", ".config/hypr/"]),
            ("sway", vec![".config/sway/config", ".config/sway/"]),
            ("i3", vec![".config/i3/config", ".config/i3/"]),
            ("wayfire", vec![".config/wayfire.ini", ".config/wayfire/"]),
            ("river", vec![".config/river/init", ".config/river/"]),
            ("niri", vec![".config/niri/config.kdl", ".config/niri/"]),
            ("dwm", vec![".config/dwm/config.h", ".config/dwm/"]),
            ("awesome", vec![".config/awesome/rc.lua", ".config/awesome/"]),
            ("bspwm", vec![".config/bspwm/bspwmrc", ".config/bspwm/"]),
            ("qtile", vec![".config/qtile/config.py", ".config/qtile/"]),
            ("xmonad", vec![".config/xmonad/xmonad.hs", ".config/xmonad/"]),
            ("kwin", vec![".config/kwinrc"]),
            ("mutter", vec![".config/mutter/"]),
        ];

        for (wm, files) in &wm_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(wm.to_string());
                }
            }
        }

        // Check file contents
        for (source, _) in &structure.links {
            if source.starts_with(".config/") {
                let content = fs::read_to_string(path.join(source)).await.ok()?;
                if content.contains("hyprland") || content.contains("Hyprland") {
                    return Some("hyprland".to_string());
                }
                if content.contains("sway") && content.contains("output") {
                    return Some("sway".to_string());
                }
                if content.contains("i3") && content.contains("workspace") {
                    return Some("i3".to_string());
                }
            }
        }

        None
    }

    async fn detect_shell_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let shell_indicators = [
            ("fish", vec![".config/fish/config.fish", ".config/fish/"]),
            ("zsh", vec![".zshrc", ".zshenv", ".zprofile"]),
            ("bash", vec![".bashrc", ".bash_profile", ".profile"]),
            ("nu", vec![".config/nushell/config.nu"]),
            ("elvish", vec![".config/elvish/config.elv"]),
            ("xonsh", vec![".config/xonsh/config.xsh"]),
        ];

        for (shell, files) in &shell_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(shell.to_string());
                }
            }
        }

        // Check for shell references in scripts
        for hook in &structure.hooks {
            if let Some(shell) = &hook.shell {
                return Some(shell.clone());
            }
            if hook.command.contains("fish") { return Some("fish".to_string()); }
            if hook.command.contains("zsh") { return Some("zsh".to_string()); }
            if hook.command.contains("bash") { return Some("bash".to_string()); }
        }

        None
    }

    async fn detect_editor_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let editor_indicators = [
            ("neovim", vec![".config/nvim/init.lua", ".config/nvim/init.vim", ".config/nvim/"]),
            ("vim", vec![".vimrc", ".vim/"]),
            ("helix", vec![".config/helix/config.toml", ".config/helix/"]),
            ("kakoune", vec![".config/kak/kakrc", ".config/kak/"]),
            ("vis", vec![".config/vis/visrc.lua", ".config/vis/"]),
            ("micro", vec![".config/micro/settings.json", ".config/micro/"]),
            ("vscode", vec![".config/Code/User/settings.json", ".vscode/"]),
            ("vscodium", vec![".config/VSCodium/User/settings.json"]),
            ("emacs", vec![".emacs.d/init.el", ".config/emacs/init.el", ".doom.d/"]),
            ("spacemacs", vec![".spacemacs"]),
        ];

        for (editor, files) in &editor_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(editor.to_string());
                }
            }
        }

        None
    }

    async fn detect_terminal_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let terminal_indicators = [
            ("kitty", vec![".config/kitty/kitty.conf", ".config/kitty/"]),
            ("ghostty", vec![".config/ghostty/config", ".config/ghostty/"]),
            ("alacritty", vec![".config/alacritty/alacritty.yml", ".config/alacritty.toml", ".config/alacritty/"]),
            ("wezterm", vec![".config/wezterm/wezterm.lua", ".wezterm.lua", ".config/wezterm/"]),
            ("foot", vec![".config/foot/foot.ini", ".config/foot/"]),
            ("konsole", vec![".config/konsolerc", ".config/konsole/"]),
            ("gnome-terminal", vec![".config/gnome-terminal/"]),
            ("tilix", vec![".config/tilix/"]),
            ("terminator", vec![".config/terminator/config", ".config/terminator/"]),
        ];

        for (terminal, files) in &terminal_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(terminal.to_string());
                }
            }
        }

        None
    }

    async fn detect_bar_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let bar_indicators = [
            ("waybar", vec![".config/waybar/config", ".config/waybar/style.css", ".config/waybar/"]),
            ("polybar", vec![".config/polybar/config.ini", ".config/polybar/"]),
            ("eww", vec![".config/eww/eww.yuck", ".config/eww/"]),
            ("i3status", vec![".config/i3status/config", ".config/i3status/"]),
            ("i3blocks", vec![".config/i3blocks/config", ".config/i3blocks/"]),
            ("polybar", vec![".config/polybar/"]),
            ("waybar", vec![".config/waybar/"]),
            ("waybar-rs", vec![".config/waybar-rs/"]),
        ];

        for (bar, files) in &bar_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(bar.to_string());
                }
            }
        }

        None
    }

    async fn detect_compositor_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let compositor_indicators = [
            ("picom", vec![".config/picom.conf", ".config/picom/"]),
            ("compfy", vec![".config/compfy/config.toml", ".config/compfy/"]),
            ("hyprland", vec![".config/hypr/hyprland.conf"]), // Hyprland has built-in compositor
            ("wayfire", vec![".config/wayfire.ini"]), // Wayfire has built-in
            ("sway", vec![".config/sway/config"]), // sway has built-in
            ("kwin", vec![".config/kwinrc"]),
            ("mutter", vec![]), // GNOME
            ("weston", vec![".config/weston.ini"]),
        ];

        for (compositor, files) in &compositor_indicators {
            for file in files {
                if !file.is_empty() && path.join(file).exists() {
                    return Some(compositor.to_string());
                }
            }
        }

        None
    }

    async fn detect_notification_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let notif_indicators = [
            ("swaync", vec![".config/swaync/config.json", ".config/swaync/"]),
            ("mako", vec![".config/mako/config", ".config/mako/"]),
            ("dunst", vec![".config/dunst/dunstrc", ".config/dunst/"]),
            ("swayosd", vec![".config/swayosd/"]),
            ("noti", vec![".config/noti/"]),
        ];

        for (notif, files) in &notif_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(notif.to_string());
                }
            }
        }

        None
    }

    async fn detect_launcher_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let launcher_indicators = [
            ("rofi", vec![".config/rofi/config.rasi", ".config/rofi/"]),
            ("wofi", vec![".config/wofi/config", ".config/wofi/"]),
            ("fuzzel", vec![".config/fuzzel/fuzzel.ini", ".config/fuzzel/"]),
            ("bemenu", vec![".config/bemenu/"]),
            ("dmenu", vec![]),
            ("ulauncher", vec![".config/ulauncher/"]),
            ("albert", vec![".config/albert/"]),
        ];

        for (launcher, files) in &launcher_indicators {
            for file in files {
                if !file.is_empty() && path.join(file).exists() {
                    return Some(launcher.to_string());
                }
            }
        }

        None
    }

    async fn detect_lock_detailed(&self, path: &Path, structure: &DetailedStructure) -> Option<String> {
        let lock_indicators = [
            ("hyprlock", vec![".config/hypr/hyprlock.conf", ".config/hyprlock.conf"]),
            ("swaylock", vec![".config/swaylock/config", ".config/swaylock/"]),
            ("i3lock", vec![".config/i3lock/"]),
            ("waylock", vec![".config/waylock/"]),
            ("gtklock", vec![".config/gtklock/"]),
        ];

        for (lock, files) in &lock_indicators {
            for file in files {
                if path.join(file).exists() {
                    return Some(lock.to_string());
                }
            }
        }

        None
    }

    async fn extract_theme_info(&self, path: &Path, structure: &DetailedStructure) -> Result<ThemeInfo> {
        let mut theme = ThemeInfo::default();

        // Check GTK settings
        let gtk_settings = [
            ".config/gtk-3.0/settings.ini",
            ".config/gtk-4.0/settings.ini",
            ".gtkrc-2.0",
        ];

        for settings_file in &gtk_settings {
            if path.join(settings_file).exists() {
                let content = fs::read_to_string(path.join(settings_file)).await?;
                for line in content.lines() {
                    if line.contains("gtk-theme-name") {
                        theme.gtk_theme = line.split('=').nth(1).map(|s| s.trim().trim_matches('"').to_string());
                    }
                    if line.contains("gtk-icon-theme-name") {
                        theme.icon_theme = line.split('=').nth(1).map(|s| s.trim().trim_matches('"').to_string());
                    }
                    if line.contains("gtk-cursor-theme-name") {
                        theme.cursor_theme = line.split('=').nth(1).map(|s| s.trim().trim_matches('"').to_string());
                    }
                    if line.contains("gtk-font-name") {
                        theme.font = line.split('=').nth(1).map(|s| s.trim().trim_matches('"').to_string());
                    }
                    if line.contains("gtk-application-prefer-dark-theme") {
                        theme.color_scheme = Some(if line.contains("true") { "dark" } else { "light" }.to_string());
                    }
                }
            }
        }

        // Check for wallpaper references
        for (source, _) in &structure.links {
            if source.contains("wallpaper") || source.contains("background") {
                theme.wallpaper = Some(source.clone());
                break;
            }
        }

        // Check Hyprland config for wallpaper
        if path.join(".config/hypr/hyprland.conf").exists() {
            let content = fs::read_to_string(path.join(".config/hypr/hyprland.conf")).await?;
            for line in content.lines() {
                if line.contains("wallpaper") || line.contains("hyprpaper") {
                    theme.wallpaper = Some(line.trim().to_string());
                    break;
                }
            }
        }

        Ok(theme)
    }

    fn calculate_complexity(&self, structure: &DetailedStructure) -> f32 {
        let mut score = 0.0;

        // Base complexity from number of files
        score += structure.links.len() as f32 * 0.5;
        score += structure.copies.len() as f32 * 0.3;
        score += structure.dirs.len() as f32 * 0.2;
        score += structure.hooks.len() as f32 * 2.0;

        // Package complexity
        score += structure.packages.pacman.len() as f32 * 0.1;
        score += structure.packages.aur.len() as f32 * 0.15;
        score += structure.packages.cargo.len() as f32 * 0.2;
        score += structure.packages.flatpak.len() as f32 * 0.3;

        // Normalize to 0-100
        (score / 100.0).min(100.0)
    }

    fn estimate_apply_time_ms(&self, structure: &DetailedStructure) -> u64 {
        let mut time = 0u64;

        // Symlinks are fast
        time += structure.links.len() as u64 * 5;

        // Copies take longer
        time += structure.copies.len() as u64 * 50;

        // Directory creation
        time += structure.dirs.len() as u64 * 10;

        // Hooks vary widely - estimate 1-30 seconds each
        for hook in &structure.hooks {
            match hook.trigger {
                HookTrigger::PreApply | HookTrigger::PostApply => time += 5000,
                _ => time += 2000,
            }
        }

        // Package installation - very rough estimates
        time += structure.packages.pacman.len() as u64 * 2000;
        time += structure.packages.aur.len() as u64 * 10000;
        time += structure.packages.cargo.len() as u64 * 15000;
        time += structure.packages.flatpak.len() as u64 * 8000;

        time
    }

    async fn generate_recommendations(
        &self,
        path: &Path,
        structure: &DetailedStructure,
        metadata: &EnhancedMetadata,
    ) -> Result<Vec<Recommendation>> {
        let mut recommendations = Vec::new();

        // Package recommendations
        if structure.packages.aur.is_empty() && !structure.packages.pacman.is_empty() {
            recommendations.push(Recommendation {
                category: RecommendationCategory::Package,
                title: "Consider adding AUR packages".to_string(),
                description: "Many useful packages are only available in AUR".to_string(),
                priority: RecommendationPriority::Low,
                action: Some("Add AUR packages to packages.aur".to_string()),
            });
        }

        if structure.packages.pacman.iter().any(|p| p.contains("hyprland")) && 
           !structure.packages.pacman.iter().any(|p| p.contains("hyprpaper")) {
            recommendations.push(Recommendation {
                category: RecommendationCategory::Package,
                title: "Missing hyprpaper for Hyprland".to_string(),
                description: "Hyprland requires hyprpaper for wallpaper management".to_string(),
                priority: RecommendationPriority::High,
                action: Some("Add hyprpaper to packages.pacman".to_string()),
            });
        }

        // Hook recommendations
        if structure.hooks.is_empty() {
            recommendations.push(Recommendation {
                category: RecommendationCategory::Hook,
                title: "No hooks detected".to_string(),
                description: "Consider adding pre/post apply hooks for services like waybar, hyprpaper".to_string(),
                priority: RecommendationPriority::Medium,
                action: Some("Add hooks for service management".to_string()),
            });
        }

        // Config recommendations
        if structure.links.is_empty() && structure.copies.is_empty() {
            recommendations.push(Recommendation {
                category: RecommendationCategory::Config,
                title: "No dotfiles links detected".to_string(),
                description: "Configuration appears to have no symlinks or copies defined".to_string(),
                priority: RecommendationPriority::High,
                action: Some("Run auto-detection or manually define links".to_string()),
            });
        }

        // Security recommendations
        if structure.env_vars.iter().any(|(k, v)| k.to_lowercase().contains("password") || k.to_lowercase().contains("secret") || k.to_lowercase().contains("token")) {
            recommendations.push(Recommendation {
                category: RecommendationCategory::Security,
                title: "Sensitive environment variables detected".to_string(),
                description: "Environment variables may contain secrets".to_string(),
                priority: RecommendationPriority::Critical,
                action: Some("Move secrets to a separate .env file or secret manager".to_string()),
            });
        }

        // Performance recommendations
        if metadata.complexity_score > 50.0 {
            recommendations.push(Recommendation {
                category: RecommendationCategory::Performance,
                title: "High complexity configuration".to_string(),
                description: format!("Complexity score: {:.1}/100. Consider splitting into multiple profiles.", metadata.complexity_score),
                priority: RecommendationPriority::Medium,
                action: Some("Create separate profiles for different components".to_string()),
            });
        }

        // Compatibility recommendations
        if let Some(wm) = &metadata.detected_wm {
            if wm == "hyprland" && metadata.detected_bar.is_none() {
                recommendations.push(Recommendation {
                    category: RecommendationCategory::Compatibility,
                    title: "Hyprland detected but no status bar".to_string(),
                    description: "Consider adding waybar or eww for status bar".to_string(),
                    priority: RecommendationPriority::Medium,
                    action: Some("Add waybar to packages.pacman".to_string()),
                });
            }
        }

        if let Some(shell) = &metadata.detected_shell {
            if shell == "fish" && !structure.packages.pacman.iter().any(|p| p == "fish") {
                recommendations.push(Recommendation {
                    category: RecommendationCategory::Compatibility,
                    title: "Fish shell detected but not in package list".to_string(),
                    description: "Fish shell should be explicitly listed in packages".to_string(),
                    priority: RecommendationPriority::High,
                    action: Some("Add fish to packages.pacman".to_string()),
                });
            }
        }

        Ok(recommendations)
    }
}
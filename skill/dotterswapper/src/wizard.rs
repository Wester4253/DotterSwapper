//! Interactive Setup Wizard - One round of questions, then fully autonomous

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::fs;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use tracing::{debug, info, warn};
use dialoguer::{Input, Select, Confirm, MultiSelect, theme::ColorfulTheme};
use indicatif::{ProgressBar, ProgressStyle};
use colored::*;
use shellexpand;

use crate::discover::{DotfilesDiscovery, DiscoveredConfig, ConfigType, DiscoveryConfig};
use crate::analyze::{ConfigAnalyzer, AnalyzedConfig, AnalysisConfig, DetailedStructure, HookInfo, HookTrigger};
use crate::profile::{ProfileCreator, CreateOptions, ProfileCreationConfig};
use dotterswapper_core::{Profile, ProfileSource, ProfileConfig, ProfileMetadata, PackageList, Hook, AppConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WizardConfig {
    pub source: SourceConfig,
    pub profile: ProfileWizardConfig,
    pub packages: PackageWizardConfig,
    pub hooks: HookWizardConfig,
    pub apply: ApplyWizardConfig,
    pub advanced: AdvancedWizardConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    pub source_type: SourceType,
    pub git_url: Option<String>,
    pub git_branch: Option<String>,
    pub git_subdir: Option<String>,
    pub script_url: Option<String>,
    pub script_args: Option<String>,
    pub archive_url: Option<String>,
    pub local_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceType {
    GitHub,
    GitLab,
    Bitbucket,
    GenericGit,
    Script,
    Archive,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileWizardConfig {
    pub name: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageWizardConfig {
    pub install_packages: bool,
    pub package_managers: Vec<PackageManager>,
    pub custom_packages: HashMap<String, Vec<String>>,
    pub skip_failed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageManager {
    Pacman,
    Aur,
    Cargo,
    Npm,
    Pip,
    Flatpak,
    Snap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookWizardConfig {
    pub run_hooks: bool,
    pub selected_hooks: Vec<String>,
    pub hook_timeout_seconds: u64,
    pub continue_on_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyWizardConfig {
    pub apply_immediately: bool,
    pub create_backup: bool,
    pub dry_run_first: bool,
    pub show_diff: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedWizardConfig {
    pub shell: String,
    pub env_vars: HashMap<String, String>,
    pub ignore_patterns: Vec<String>,
    pub parallel_hooks: bool,
}

pub struct SetupWizard {
    config: WizardConfig,
    analyzed: Option<AnalyzedConfig>,
    progress: Option<ProgressBar>,
}

impl SetupWizard {
    pub fn new() -> Self {
        Self {
            config: WizardConfig::default(),
            analyzed: None,
            progress: None,
        }
    }

    pub async fn run_interactive(&mut self) -> Result<WizardResult> {
        println!("\n{}", "═".repeat(60));
        println!("{}", "  DotterSwapper Setup Wizard".bold().cyan());
        println!("{}", "  One round of questions, then fully autonomous".dimmed());
        println!("{}", "═".repeat(60));

        // Step 1: Source Selection
        self.select_source().await?;

        // Step 2: Analyze Source
        self.analyze_source().await?;

        // Step 3: Profile Configuration
        self.configure_profile().await?;

        // Step 4: Package Selection
        self.configure_packages().await?;

        // Step 5: Hook Selection
        self.configure_hooks().await?;

        // Step 6: Apply Options
        self.configure_apply().await?;

        // Step 7: Advanced Options (optional)
        if Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Configure advanced options?")
            .default(false)
            .interact()?
        {
            self.configure_advanced().await?;
        }

        // Step 8: Confirmation
        self.show_summary().await?;

        if !Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Proceed with setup?")
            .default(true)
            .interact()?
        {
            return Ok(WizardResult::Cancelled);
        }

        // Step 9: Execute Autonomously
        self.execute_autonomous().await
    }

    async fn select_source(&mut self) -> Result<()> {
        println!("\n{}", "📦 Step 1: Select Source".bold().underline());

        let source_types = vec![
            "GitHub Repository",
            "GitLab Repository", 
            "Bitbucket Repository",
            "Generic Git Repository",
            "Install Script (curl | bash)",
            "Archive (tar.gz / zip)",
            "Local Directory",
        ];

        let selection = Select::with_theme(&ColorfulTheme::default())
            .with_prompt("Where are your dotfiles?")
            .items(&source_types)
            .default(0)
            .interact()?;

        self.config.source.source_type = match selection {
            0 => SourceType::GitHub,
            1 => SourceType::GitLab,
            2 => SourceType::Bitbucket,
            3 => SourceType::GenericGit,
            4 => SourceType::Script,
            5 => SourceType::Archive,
            6 => SourceType::Local,
            _ => SourceType::GitHub,
        };

        match self.config.source.source_type {
            SourceType::GitHub | SourceType::GitLab | SourceType::Bitbucket | SourceType::GenericGit => {
                let url: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Repository URL")
                    .validate_with(|input: &String| {
                        if input.starts_with("http") || input.starts_with("git@") {
                            Ok(())
                        } else {
                            Err("Please enter a valid Git URL (https:// or git@)")
                        }
                    })
                    .interact_text()?;

                self.config.source.git_url = Some(url);

                // Extract repo name for default branch
                let default_branch = if self.config.source.git_url.as_ref().unwrap().contains("github.com") {
                    "main"
                } else {
                    "master"
                };

                let branch: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Branch")
                    .default(default_branch.to_string())
                    .allow_empty(true)
                    .interact_text()?;

                if !branch.is_empty() {
                    self.config.source.git_branch = Some(branch);
                }

                let subdir: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Subdirectory (optional, e.g. 'config' or 'dotfiles')")
                    .allow_empty(true)
                    .interact_text()?;

                if !subdir.is_empty() {
                    self.config.source.git_subdir = Some(subdir);
                }
            }
            SourceType::Script => {
                let url: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Script URL")
                    .validate_with(|input: &String| {
                        if input.starts_with("http") {
                            Ok(())
                        } else {
                            Err("Please enter a valid HTTP/HTTPS URL")
                        }
                    })
                    .interact_text()?;

                self.config.source.script_url = Some(url);

                let args: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Arguments (optional)")
                    .allow_empty(true)
                    .interact_text()?;

                if !args.is_empty() {
                    self.config.source.script_args = Some(args);
                }
            }
            SourceType::Archive => {
                let url: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Archive URL")
                    .validate_with(|input: &String| {
                        if input.starts_with("http") {
                            Ok(())
                        } else {
                            Err("Please enter a valid HTTP/HTTPS URL")
                        }
                    })
                    .interact_text()?;

                self.config.source.archive_url = Some(url);
            }
            SourceType::Local => {
                let path: String = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Local path")
                    .validate_with(|input: &String| {
                        let expanded = shellexpand::tilde(input).to_string();
                        if Path::new(&expanded).exists() {
                            Ok(())
                        } else {
                            Err("Path does not exist")
                        }
                    })
                    .interact_text()?;

                self.config.source.local_path = Some(PathBuf::from(shellexpand::tilde(&path).to_string()));
            }
        }

        Ok(())
    }

    async fn analyze_source(&mut self) -> Result<()> {
        println!("\n{}", "🔍 Step 2: Analyzing Source".bold().underline());

        self.progress = Some(ProgressBar::new_spinner());
        self.progress.as_ref().unwrap().set_style(
            ProgressStyle::default_spinner()
                .template("{spinner:.green} {msg}")
                .unwrap()
        );
        self.progress.as_ref().unwrap().set_message("Fetching and analyzing source...");

        // Create temporary discovery config
        let discovery_config = DiscoveryConfig::default();
        let discovery = DotfilesDiscovery::new(discovery_config);

        // Create a temporary discovered config based on source
        let temp_config = self.create_temp_discovered_config().await?;
        
        // Analyze it
        let analyzer = ConfigAnalyzer::new(AnalysisConfig::default());
        self.analyzed = Some(analyzer.analyze(&temp_config).await?);

        self.progress.as_ref().unwrap().finish_with_message("Analysis complete!");

        // Show what was detected
        let analyzed = self.analyzed.as_ref().unwrap();
        println!("\n  Detected Configuration:");
        println!("    Type: {:?}", temp_config.config_type);
        if let Some(wm) = &analyzed.metadata.detected_wm {
            println!("    Window Manager: {}", wm.cyan());
        }
        if let Some(shell) = &analyzed.metadata.detected_shell {
            println!("    Shell: {}", shell.cyan());
        }
        if let Some(editor) = &analyzed.metadata.detected_editor {
            println!("    Editor: {}", editor.cyan());
        }
        if let Some(terminal) = &analyzed.metadata.detected_terminal {
            println!("    Terminal: {}", terminal.cyan());
        }
        println!("    Dotfiles to link: {}", analyzed.structure.links.len().to_string().cyan());
        println!("    Hooks found: {}", analyzed.structure.hooks.len().to_string().cyan());
        println!("    Packages: pacman({}) aur({}) cargo({}) npm({}) pip({}) flatpak({})",
            analyzed.structure.packages.pacman.len(),
            analyzed.structure.packages.aur.len(),
            analyzed.structure.packages.cargo.len(),
            analyzed.structure.packages.npm.len(),
            analyzed.structure.packages.pip.len(),
            analyzed.structure.packages.flatpak.len()
        );

        Ok(())
    }

    async fn create_temp_discovered_config(&self) -> Result<DiscoveredConfig> {
        use crate::discover::{ConfigStructure, ConfigMetadata, PackageCounts};

        let (config_type, path) = match &self.config.source.source_type {
            SourceType::GitHub | SourceType::GitLab | SourceType::Bitbucket | SourceType::GenericGit => {
                let url = self.config.source.git_url.as_ref().unwrap();
                let name = url.split('/').last().unwrap_or("repo").replace(".git", "");
                (ConfigType::BareGit, PathBuf::from(format!("/tmp/{}", name)))
            }
            SourceType::Script => {
                (ConfigType::Custom, PathBuf::from("/tmp/script"))
            }
            SourceType::Archive => {
                (ConfigType::Custom, PathBuf::from("/tmp/archive"))
            }
            SourceType::Local => {
                (ConfigType::Custom, self.config.source.local_path.as_ref().unwrap().clone())
            }
        };

        Ok(DiscoveredConfig {
            id: Uuid::new_v4(),
            path,
            config_type,
            name: "temp".to_string(),
            description: None,
            structure: ConfigStructure::default(),
            metadata: ConfigMetadata::default(),
            confidence: 0.9,
            discovered_at: Utc::now(),
        })
    }

    async fn configure_profile(&mut self) -> Result<()> {
        println!("\n{}", "📝 Step 3: Profile Configuration".bold().underline());

        // Name
        let default_name = match &self.config.source.source_type {
            SourceType::GitHub | SourceType::GitLab | SourceType::Bitbucket | SourceType::GenericGit => {
                self.config.source.git_url.as_ref().unwrap()
                    .split('/').last().unwrap_or("dotfiles")
                    .replace(".git", "")
            }
            SourceType::Script => "script-profile".to_string(),
            SourceType::Archive => "archive-profile".to_string(),
            SourceType::Local => {
                self.config.source.local_path.as_ref().unwrap()
                    .file_name().and_then(|n| n.to_str()).unwrap_or("local-profile").to_string()
            }
        };

        let name: String = Input::with_theme(&ColorfulTheme::default())
            .with_prompt("Profile name")
            .default(default_name)
            .interact_text()?;

        self.config.profile.name = name;

        // Description
        let desc: String = Input::with_theme(&ColorfulTheme::default())
            .with_prompt("Description (optional)")
            .allow_empty(true)
            .interact_text()?;

        if !desc.is_empty() {
            self.config.profile.description = Some(desc);
        }

        // Tags
        let suggested_tags = self.suggest_tags();
        if !suggested_tags.is_empty() {
            println!("  Suggested tags: {}", suggested_tags.join(", ").dimmed());
        }

        let tags_input: String = Input::with_theme(&ColorfulTheme::default())
            .with_prompt("Tags (comma-separated)")
            .default(suggested_tags.join(","))
            .allow_empty(true)
            .interact_text()?;

        self.config.profile.tags = tags_input.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Ok(())
    }

    fn suggest_tags(&self) -> Vec<String> {
        let mut tags = vec!["auto-setup".to_string()];

        if let Some(analyzed) = &self.analyzed {
            if let Some(wm) = &analyzed.metadata.detected_wm {
                tags.push(format!("wm:{}", wm));
            }
            if let Some(shell) = &analyzed.metadata.detected_shell {
                tags.push(format!("shell:{}", shell));
            }
            if let Some(editor) = &analyzed.metadata.detected_editor {
                tags.push(format!("editor:{}", editor));
            }
        }

        tags
    }

    async fn configure_packages(&mut self) -> Result<()> {
        println!("\n{}", "📦 Step 4: Package Installation".bold().underline());

        if let Some(analyzed) = &self.analyzed {
            let total_packages = analyzed.structure.packages.pacman.len()
                + analyzed.structure.packages.aur.len()
                + analyzed.structure.packages.cargo.len()
                + analyzed.structure.packages.npm.len()
                + analyzed.structure.packages.pip.len()
                + analyzed.structure.packages.flatpak.len();

            if total_packages == 0 {
                println!("  No packages detected in configuration.");
                self.config.packages.install_packages = false;
                return Ok(());
            }

            println!("  Found {} packages across managers:", total_packages);
            if !analyzed.structure.packages.pacman.is_empty() {
                println!("    pacman: {}", analyzed.structure.packages.pacman.join(", ").dimmed());
            }
            if !analyzed.structure.packages.aur.is_empty() {
                println!("    aur: {}", analyzed.structure.packages.aur.join(", ").dimmed());
            }
            if !analyzed.structure.packages.cargo.is_empty() {
                println!("    cargo: {}", analyzed.structure.packages.cargo.join(", ").dimmed());
            }
            if !analyzed.structure.packages.npm.is_empty() {
                println!("    npm: {}", analyzed.structure.packages.npm.join(", ").dimmed());
            }
            if !analyzed.structure.packages.pip.is_empty() {
                println!("    pip: {}", analyzed.structure.packages.pip.join(", ").dimmed());
            }
            if !analyzed.structure.packages.flatpak.is_empty() {
                println!("    flatpak: {}", analyzed.structure.packages.flatpak.join(", ").dimmed());
            }

            self.config.packages.install_packages = Confirm::with_theme(&ColorfulTheme::default())
                .with_prompt("Install these packages?")
                .default(true)
                .interact()?;

            if self.config.packages.install_packages {
                let managers = vec![
                    "pacman (official repos)",
                    "aur (AUR - requires yay/paru)",
                    "cargo (Rust packages)",
                    "npm (Node.js packages)",
                    "pip (Python packages)",
                    "flatpak (Flatpak apps)",
                ];

                let selected = MultiSelect::with_theme(&ColorfulTheme::default())
                    .with_prompt("Select package managers to use")
                    .items(&managers)
                    .defaults(&[true, true, true, true, true, true])
                    .interact()?;

                self.config.packages.package_managers = selected.into_iter()
                    .filter_map(|i| match i {
                        0 => Some(PackageManager::Pacman),
                        1 => Some(PackageManager::Aur),
                        2 => Some(PackageManager::Cargo),
                        3 => Some(PackageManager::Npm),
                        4 => Some(PackageManager::Pip),
                        5 => Some(PackageManager::Flatpak),
                        _ => None,
                    })
                    .collect();

                self.config.packages.skip_failed = Confirm::with_theme(&ColorfulTheme::default())
                    .with_prompt("Continue if some packages fail to install?")
                    .default(true)
                    .interact()?;
            }
        }

        Ok(())
    }

    async fn configure_hooks(&mut self) -> Result<()> {
        println!("\n{}", "🔧 Step 5: Hooks (Pre/Post Apply Scripts)".bold().underline());

        if let Some(analyzed) = &self.analyzed {
            if analyzed.structure.hooks.is_empty() {
                println!("  No hooks detected in configuration.");
                self.config.hooks.run_hooks = false;
                return Ok(());
            }

            println!("  Found {} hooks:", analyzed.structure.hooks.len());
            for hook in &analyzed.structure.hooks {
                println!("    • {} ({:?})", hook.name, hook.trigger);
            }

            self.config.hooks.run_hooks = Confirm::with_theme(&ColorfulTheme::default())
                .with_prompt("Run these hooks during apply?")
                .default(true)
                .interact()?;

            if self.config.hooks.run_hooks {
                let hook_names: Vec<String> = analyzed.structure.hooks.iter()
                    .map(|h| h.name.clone())
                    .collect();

                let selected = MultiSelect::with_theme(&ColorfulTheme::default())
                    .with_prompt("Select hooks to run")
                    .items(&hook_names)
                    .defaults(&vec![true; hook_names.len()])
                    .interact()?;

                self.config.hooks.selected_hooks = selected.into_iter()
                    .map(|i| hook_names[i].clone())
                    .collect();

                self.config.hooks.hook_timeout_seconds = Input::with_theme(&ColorfulTheme::default())
                    .with_prompt("Hook timeout (seconds)")
                    .default(300)
                    .interact_text()?;

                self.config.hooks.continue_on_error = Confirm::with_theme(&ColorfulTheme::default())
                    .with_prompt("Continue if a hook fails?")
                    .default(true)
                    .interact()?;
            }
        }

        Ok(())
    }

    async fn configure_apply(&mut self) -> Result<()> {
        println!("\n{}", "🚀 Step 6: Apply Options".bold().underline());

        self.config.apply.apply_immediately = Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Apply profile immediately after creation?")
            .default(true)
            .interact()?;

        self.config.apply.create_backup = Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Create backup before applying?")
            .default(true)
            .interact()?;

        self.config.apply.dry_run_first = Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Run dry-run first to preview changes?")
            .default(false)
            .interact()?;

        self.config.apply.show_diff = Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Show diff of changes?")
            .default(true)
            .interact()?;

        Ok(())
    }

    async fn configure_advanced(&mut self) -> Result<()> {
        println!("\n{}", "⚙️ Step 7: Advanced Options".bold().underline());

        let shells = vec!["fish", "bash", "zsh", "nu", "elvish"];
        let shell_selection = Select::with_theme(&ColorfulTheme::default())
            .with_prompt("Default shell for hooks")
            .items(&shells)
            .default(0)
            .interact()?;

        self.config.advanced.shell = shells[shell_selection].to_string();

        // Environment variables
        println!("\n  Environment variables (optional, press Enter to skip):");
        loop {
            let key: String = Input::with_theme(&ColorfulTheme::default())
                .with_prompt("  VAR_NAME (empty to finish)")
                .allow_empty(true)
                .interact_text()?;

            if key.is_empty() {
                break;
            }

            let value: String = Input::with_theme(&ColorfulTheme::default())
                .with_prompt(format!("  {} = ", key))
                .allow_empty(true)
                .interact_text()?;

            self.config.advanced.env_vars.insert(key, value);
        }

        // Ignore patterns
        let ignore_input: String = Input::with_theme(&ColorfulTheme::default())
            .with_prompt("Ignore patterns (comma-separated, e.g. '.git,*.md,node_modules')")
            .default(".git,*.md,LICENSE,README*,node_modules,target,.cargo")
            .allow_empty(true)
            .interact_text()?;

        self.config.advanced.ignore_patterns = ignore_input.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        self.config.advanced.parallel_hooks = Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Run hooks in parallel?")
            .default(false)
            .interact()?;

        Ok(())
    }

    async fn show_summary(&self) -> Result<()> {
        println!("\n{}", "═".repeat(60));
        println!("{}", "  SETUP SUMMARY".bold().underline().cyan());
        println!("{}", "═".repeat(60));

        println!("\n{}", "Source:".bold());
        match &self.config.source.source_type {
            SourceType::GitHub | SourceType::GitLab | SourceType::Bitbucket | SourceType::GenericGit => {
                println!("  Type: Git Repository");
                println!("  URL: {}", self.config.source.git_url.as_ref().unwrap().cyan());
                if let Some(branch) = &self.config.source.git_branch {
                    println!("  Branch: {}", branch.cyan());
                }
                if let Some(subdir) = &self.config.source.git_subdir {
                    println!("  Subdir: {}", subdir.cyan());
                }
            }
            SourceType::Script => {
                println!("  Type: Install Script");
                println!("  URL: {}", self.config.source.script_url.as_ref().unwrap().cyan());
            }
            SourceType::Archive => {
                println!("  Type: Archive");
                println!("  URL: {}", self.config.source.archive_url.as_ref().unwrap().cyan());
            }
            SourceType::Local => {
                println!("  Type: Local Directory");
                println!("  Path: {}", self.config.source.local_path.as_ref().unwrap().display().to_string().cyan());
            }
        }

        println!("\n{}", "Profile:".bold());
        println!("  Name: {}", self.config.profile.name.cyan());
        if let Some(desc) = &self.config.profile.description {
            println!("  Description: {}", desc);
        }
        if !self.config.profile.tags.is_empty() {
            println!("  Tags: {}", self.config.profile.tags.join(", ").cyan());
        }

        println!("\n{}", "Packages:".bold());
        println!("  Install: {}", if self.config.packages.install_packages { "Yes" } else { "No" }.cyan());
        if self.config.packages.install_packages {
            println!("  Managers: {}", self.config.packages.package_managers.iter().map(|m| format!("{:?}", m)).collect::<Vec<_>>().join(", "));
            println!("  Skip failed: {}", if self.config.packages.skip_failed { "Yes" } else { "No" }.cyan());
        }

        println!("\n{}", "Hooks:".bold());
        println!("  Run: {}", if self.config.hooks.run_hooks { "Yes" } else { "No" }.cyan());
        if self.config.hooks.run_hooks {
            println!("  Selected: {}", self.config.hooks.selected_hooks.join(", "));
            println!("  Timeout: {}s", self.config.hooks.hook_timeout_seconds);
            println!("  Continue on error: {}", if self.config.hooks.continue_on_error { "Yes" } else { "No" }.cyan());
        }

        println!("\n{}", "Apply:".bold());
        println!("  Apply immediately: {}", if self.config.apply.apply_immediately { "Yes" } else { "No" }.cyan());
        println!("  Create backup: {}", if self.config.apply.create_backup { "Yes" } else { "No" }.cyan());
        println!("  Dry run first: {}", if self.config.apply.dry_run_first { "Yes" } else { "No" }.cyan());
        println!("  Show diff: {}", if self.config.apply.show_diff { "Yes" } else { "No" }.cyan());

        println!("\n{}", "Advanced:".bold());
        println!("  Shell: {}", self.config.advanced.shell.cyan());
        if !self.config.advanced.env_vars.is_empty() {
            println!("  Env vars: {} variables", self.config.advanced.env_vars.len());
        }
        println!("  Ignore patterns: {}", self.config.advanced.ignore_patterns.join(", "));
        println!("  Parallel hooks: {}", if self.config.advanced.parallel_hooks { "Yes" } else { "No" }.cyan());

        Ok(())
    }

    async fn execute_autonomous(&mut self) -> Result<WizardResult> {
        println!("\n{}", "═".repeat(60));
        println!("{}", "  EXECUTING AUTONOMOUSLY".bold().green());
        println!("{}", "═".repeat(60));

        self.progress = Some(ProgressBar::new(7));
        self.progress.as_ref().unwrap().set_style(
            ProgressStyle::default_bar()
                .template("{bar:40.cyan/blue} {pos}/{len} {msg}")
                .progress_chars("█▉▊▋▌▍▎▏ ")
                .unwrap()
        );

        // Step 1: Fetch source
        self.progress.as_ref().unwrap().set_message("Fetching source...");
        let source = self.fetch_source().await?;
        self.progress.as_ref().unwrap().inc(1);

        // Step 2: Create profile
        self.progress.as_ref().unwrap().set_message("Creating profile...");
        let profile = self.create_profile(source).await?;
        self.progress.as_ref().unwrap().inc(1);

        // Step 3: Install packages
        if self.config.packages.install_packages {
            self.progress.as_ref().unwrap().set_message("Installing packages...");
            self.install_packages(&profile).await?;
        } else {
            self.progress.as_ref().unwrap().set_message("Skipping package installation...");
        }
        self.progress.as_ref().unwrap().inc(1);

        // Step 4: Create backup
        if self.config.apply.create_backup && self.config.apply.apply_immediately {
            self.progress.as_ref().unwrap().set_message("Creating backup...");
            // Backup happens during apply
        }
        self.progress.as_ref().unwrap().inc(1);

        // Step 5: Run pre-hooks
        if self.config.hooks.run_hooks && self.config.apply.apply_immediately {
            self.progress.as_ref().unwrap().set_message("Running pre-apply hooks...");
            // Handled by applier
        }
        self.progress.as_ref().unwrap().inc(1);

        // Step 6: Apply profile
        if self.config.apply.apply_immediately {
            self.progress.as_ref().unwrap().set_message("Applying profile...");
            let result = self.apply_profile(&profile).await?;
            
            self.progress.as_ref().unwrap().finish_with_message("Setup complete!");
            
            return Ok(WizardResult::Success {
                profile_id: profile.id,
                profile_name: profile.name,
                applied: result.success,
                stats: result.into(),
            });
        } else {
            self.progress.as_ref().unwrap().finish_with_message("Profile created (not applied)");
            
            return Ok(WizardResult::Success {
                profile_id: profile.id,
                profile_name: profile.name,
                applied: false,
                stats: ApplyStats::default(),
            });
        }
    }

    async fn fetch_source(&self) -> Result<ProfileSource> {
        match &self.config.source.source_type {
            SourceType::GitHub | SourceType::GitLab | SourceType::Bitbucket | SourceType::GenericGit => {
                Ok(ProfileSource::Git {
                    url: self.config.source.git_url.clone().unwrap(),
                    branch: self.config.source.git_branch.clone(),
                    subdir: self.config.source.git_subdir.clone(),
                })
            }
            SourceType::Script => {
                Ok(ProfileSource::Script {
                    url: self.config.source.script_url.clone().unwrap(),
                    args: self.config.source.script_args.clone(),
                })
            }
            SourceType::Archive => {
                Ok(ProfileSource::Archive {
                    url: self.config.source.archive_url.clone().unwrap(),
                    strip_components: Some(1),
                })
            }
            SourceType::Local => {
                let path = self.config.source.local_path.clone().unwrap();
                // Copy to profiles directory
                let app_state = dotterswapper_core::AppState::new().await?;
                let config = app_state.config_manager.get().await;
                let profile_dir = config.profiles_dir.join(Uuid::new_v4().to_string());
                
                fs::create_dir_all(&profile_dir).await?;
                Self::copy_dir_recursive(&path, &profile_dir).await?;
                
                Ok(ProfileSource::Local { path: profile_dir })
            }
        }
    }

    async fn create_profile(&self, source: ProfileSource) -> Result<Profile> {
        let mut profile = Profile::new(self.config.profile.name.clone(), source);
        
        if let Some(desc) = &self.config.profile.description {
            profile = profile.with_description(desc.clone());
        }
        
        profile.metadata.tags = self.config.profile.tags.clone();

        // Build config from analyzed data
        let mut config = ProfileConfig::default();
        
        if let Some(analyzed) = &self.analyzed {
            // Links
            config.links = analyzed.structure.links.clone();
            
            // Copies
            config.copies = analyzed.structure.copies.clone();
            
            // Dirs
            config.dirs = analyzed.structure.dirs.clone();
            
            // Hooks
            if self.config.hooks.run_hooks {
                config.pre_hooks = analyzed.structure.hooks.iter()
                    .filter(|h| self.config.hooks.selected_hooks.contains(&h.name) && h.trigger == HookTrigger::PreApply)
                    .map(|h| Hook {
                        name: h.name.clone(),
                        command: h.command.clone(),
                        shell: h.shell.clone().or_else(|| Some(self.config.advanced.shell.clone())),
                        run_once: false,
                        continue_on_error: self.config.hooks.continue_on_error,
                    })
                    .collect();
                
                config.post_hooks = analyzed.structure.hooks.iter()
                    .filter(|h| self.config.hooks.selected_hooks.contains(&h.name) && h.trigger == HookTrigger::PostApply)
                    .map(|h| Hook {
                        name: h.name.clone(),
                        command: h.command.clone(),
                        shell: h.shell.clone().or_else(|| Some(self.config.advanced.shell.clone())),
                        run_once: false,
                        continue_on_error: self.config.hooks.continue_on_error,
                    })
                    .collect();
            }
            
            // Packages
            if self.config.packages.install_packages {
                config.packages = self.filter_packages(&analyzed.structure.packages);
            }
            
            // Env vars
            config.env_vars = self.config.advanced.env_vars.clone();
            
            // Ignore patterns
            config.ignore = self.config.advanced.ignore_patterns.clone();
        }

        profile = profile.with_config(config);

        // Save profile
        let app_state = dotterswapper_core::AppState::new().await?;
        let created = app_state.profile_manager.create(profile).await?;

        info!("Created profile: {} ({})", created.name, created.id);
        Ok(created)
    }

    fn filter_packages(&self, packages: &crate::analyze::PackageDetails) -> PackageList {
        let mut filtered = PackageList::default();
        
        if self.config.packages.package_managers.contains(&PackageManager::Pacman) {
            filtered.pacman = packages.pacman.clone();
        }
        if self.config.packages.package_managers.contains(&PackageManager::Aur) {
            filtered.aur = packages.aur.clone();
        }
        if self.config.packages.package_managers.contains(&PackageManager::Cargo) {
            filtered.cargo = packages.cargo.clone();
        }
        if self.config.packages.package_managers.contains(&PackageManager::Npm) {
            filtered.npm = packages.npm.clone();
        }
        if self.config.packages.package_managers.contains(&PackageManager::Pip) {
            filtered.pip = packages.pip.clone();
        }
        if self.config.packages.package_managers.contains(&PackageManager::Flatpak) {
            filtered.flatpak = packages.flatpak.clone();
        }
        
        filtered
    }

    async fn install_packages(&self, profile: &Profile) -> Result<()> {
        // This is handled by the applier during apply
        // But we can pre-install if needed
        Ok(())
    }

    async fn apply_profile(&self, profile: &Profile) -> Result<dotterswapper_core::ApplyResult> {
        let app_state = dotterswapper_core::AppState::new().await?;
        let config = app_state.config_manager.get().await;
        
        let mut applier = dotterswapper_core::ProfileApplier::new(config, profile.clone());
        
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        applier = applier.with_progress(tx);

        let handle = tokio::spawn(async move {
            applier.apply().await
        });

        // Show progress
        while let Some(progress) = rx.recv().await {
            match progress {
                dotterswapper_core::ApplyProgress::Step { current, total, message } => {
                    self.progress.as_ref().unwrap().set_message(message);
                    self.progress.as_ref().unwrap().set_position(current as u64);
                    self.progress.as_ref().unwrap().set_length(total as u64);
                }
                dotterswapper_core::ApplyProgress::FileProcessed { source, target, action } => {
                    if self.config.apply.show_diff {
                        println!("  {:?}: {} -> {}", action, source.display(), target.display());
                    }
                }
                dotterswapper_core::ApplyProgress::HookStarted { name } => {
                    println!("  Hook: {} (starting)", name);
                }
                dotterswapper_core::ApplyProgress::HookCompleted { name, success } => {
                    println!("  Hook: {} ({})", name, if success { "OK" } else { "FAILED" });
                }
                dotterswapper_core::ApplyProgress::PackageInstall { name, success } => {
                    println!("  Package: {} ({})", name, if success { "OK" } else { "FAILED" });
                }
                dotterswapper_core::ApplyProgress::Completed { result } => {
                    return Ok(result);
                }
                dotterswapper_core::ApplyProgress::Error { message } => {
                    eprintln!("  ERROR: {}", message);
                }
                _ => {}
            }
        }

        let result = handle.await??;
        Ok(result)
    }

    async fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
        if !dst.exists() {
            fs::create_dir_all(dst).await?;
        }

        let mut entries = fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());

            if src_path.is_dir() {
                Self::copy_dir_recursive(&src_path, &dst_path).await?;
            } else {
                fs::copy(&src_path, &dst_path).await?;
            }
        }
        Ok(())
    }
}

impl Default for WizardConfig {
    fn default() -> Self {
        Self {
            source: SourceConfig {
                source_type: SourceType::GitHub,
                git_url: None,
                git_branch: None,
                git_subdir: None,
                script_url: None,
                script_args: None,
                archive_url: None,
                local_path: None,
            },
            profile: ProfileWizardConfig {
                name: String::new(),
                description: None,
                tags: vec!["auto-setup".to_string()],
            },
            packages: PackageWizardConfig {
                install_packages: true,
                package_managers: vec![
                    PackageManager::Pacman,
                    PackageManager::Aur,
                    PackageManager::Cargo,
                    PackageManager::Npm,
                    PackageManager::Pip,
                    PackageManager::Flatpak,
                ],
                custom_packages: HashMap::new(),
                skip_failed: true,
            },
            hooks: HookWizardConfig {
                run_hooks: true,
                selected_hooks: Vec::new(),
                hook_timeout_seconds: 300,
                continue_on_error: true,
            },
            apply: ApplyWizardConfig {
                apply_immediately: true,
                create_backup: true,
                dry_run_first: false,
                show_diff: true,
            },
            advanced: AdvancedWizardConfig {
                shell: "fish".to_string(),
                env_vars: HashMap::new(),
                ignore_patterns: vec![
                    ".git".to_string(),
                    "*.md".to_string(),
                    "LICENSE".to_string(),
                    "README*".to_string(),
                    "node_modules".to_string(),
                    "target".to_string(),
                    ".cargo".to_string(),
                ],
                parallel_hooks: false,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WizardResult {
    Success {
        profile_id: Uuid,
        profile_name: String,
        applied: bool,
        stats: ApplyStats,
    },
    Cancelled,
    Error(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyStats {
    pub applied_files: usize,
    pub failed_files: usize,
    pub packages_installed: usize,
    pub packages_failed: usize,
    pub hooks_run: usize,
    pub hooks_failed: usize,
    pub duration_ms: u64,
}

impl From<dotterswapper_core::ApplyResult> for ApplyStats {
    fn from(result: dotterswapper_core::ApplyResult) -> Self {
        Self {
            applied_files: result.applied_files.len(),
            failed_files: result.failed_files.len(),
            packages_installed: result.packages_installed.len(),
            packages_failed: result.packages_failed.len(),
            hooks_run: result.hooks_run.len(),
            hooks_failed: result.hooks_run.iter().filter(|h| !h.success).count(),
            duration_ms: result.duration_ms,
        }
    }
}
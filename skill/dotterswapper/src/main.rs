//! DotterSwapper Skill - Agent-native CLI for discovering and managing dotfiles profiles

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use clap::{Parser, Subcommand, ValueEnum};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::fs;
use walkdir::WalkDir;
use ignore::gitignore::GitignoreMatcher;
use ignore::Match;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use tracing::{debug, info, warn, instrument};

mod discover;
mod analyze;
mod profile;
mod events;
mod config;
mod wizard;

use discover::{DotfilesDiscovery, DiscoveredConfig, ConfigType};
use analyze::{ConfigAnalyzer, AnalyzedConfig};
use profile::{ProfileCreator, CreateOptions};
use events::EventEmitter;
use config::SkillConfig;
use wizard::{SetupWizard, WizardConfig, WizardResult};

#[derive(Parser, Debug)]
#[command(name = "dotterswapper-skill", version, about = "Agent skill for DotterSwapper")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Output format
    #[arg(short, long, value_enum, default_value = "table")]
    format: OutputFormat,

    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,

    /// Config file path
    #[arg(long)]
    config: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Discover dotfiles configurations on the system
    Discover {
        /// Deep scan including hidden directories
        #[arg(long)]
        deep: bool,

        /// Filter by configuration type
        #[arg(long, value_enum)]
        r#type: Option<ConfigType>,

        /// Maximum scan depth
        #[arg(long, default_value = "3")]
        max_depth: usize,

        /// Specific paths to scan (comma-separated)
        #[arg(long)]
        paths: Option<String>,

        /// Follow symlinks
        #[arg(long, default_value = "true")]
        follow_symlinks: bool,
    },

    /// Create a profile from a discovered configuration
    ProfileCreate {
        /// Path to the dotfiles configuration
        #[arg(long)]
        from_path: Option<PathBuf>,

        /// Git repository URL
        #[arg(long)]
        from_git: Option<String>,

        /// Install script URL
        #[arg(long)]
        from_script: Option<String>,

        /// Archive URL
        #[arg(long)]
        from_archive: Option<String>,

        /// Profile name (auto-generated if not provided)
        #[arg(short, long)]
        name: Option<String>,

        /// Profile description
        #[arg(long)]
        description: Option<String>,

        /// Tags for the profile
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,

        /// Auto-detect and create from best match
        #[arg(long)]
        auto: Option<String>,

        /// Include package lists
        #[arg(long, default_value = "true")]
        include_packages: bool,

        /// Include hooks
        #[arg(long, default_value = "true")]
        include_hooks: bool,
    },

    /// List all profiles
    ProfileList {
        /// Filter by tag
        #[arg(long)]
        tag: Option<String>,

        /// Show only active profile
        #[arg(long)]
        active: bool,
    },

    /// Apply a profile
    ProfileApply {
        /// Profile name or ID
        profile: String,

        /// Skip confirmation
        #[arg(long)]
        force: bool,

        /// Dry run (show what would be done)
        #[arg(long)]
        dry_run: bool,
    },

    /// Create a backup of current configuration
    ProfileBackup {
        /// Profile name or ID
        profile: String,
    },

    /// Restore from backup
    ProfileRestore {
        /// Backup ID
        backup_id: String,
    },

    /// Export a profile
    ProfileExport {
        /// Profile name or ID
        profile: String,

        /// Destination directory
        destination: PathBuf,
    },

    /// Delete a profile
    ProfileDelete {
        /// Profile name or ID
        profile: String,

        /// Skip confirmation
        #[arg(long)]
        force: bool,
    },

    /// Full agent workflow: scan, analyze, create profiles
    AgentScanAndImport {
        /// Tag to apply to created profiles
        #[arg(long, default_value = "auto-imported")]
        tag: String,

        /// Filter by window manager (hyprland, i3, sway, etc.)
        #[arg(long)]
        filter_wm: Option<String>,

        /// Filter by shell (fish, zsh, bash)
        #[arg(long)]
        filter_shell: Option<String>,

        /// Minimum confidence threshold (0.0-1.0)
        #[arg(long, default_value = "0.7")]
        min_confidence: f32,

        /// Dry run
        #[arg(long)]
        dry_run: bool,
    },

    /// Sync profiles with Git remote
    AgentSyncProfiles {
        /// Git remote name
        #[arg(long, default_value = "origin")]
        remote: String,

        /// Push local changes
        #[arg(long)]
        push: bool,

        /// Pull remote changes
        #[arg(long)]
        pull: bool,
    },

    /// Recommend profiles for a context
    AgentRecommend {
        /// Context: laptop, server, workstation, minimal, gaming
        #[arg(value_enum)]
        context: RecommendContext,

        /// Number of recommendations
        #[arg(long, default_value = "5")]
        limit: usize,
    },

    /// Validate a configuration source
    Validate {
        /// Path to validate
        #[arg(long)]
        path: Option<PathBuf>,

        /// Git URL to validate
        #[arg(long)]
        git: Option<String>,

        /// Script URL to validate
        #[arg(long)]
        script: Option<String>,
    },

    /// Install the skill for agents
    InstallSkill {
        /// Target agent platform
        #[arg(value_enum, default_value = "auto")]
        target: InstallTarget,

        /// Force reinstall
        #[arg(long)]
        force: bool,
    },

    /// Show skill information
    Info,

    /// Interactive setup wizard - one round of questions, then fully autonomous
    Wizard {
        /// GitHub/GitLab/Bitbucket repository URL
        #[arg(long)]
        repo: Option<String>,

        /// Install script URL (curl | bash)
        #[arg(long)]
        script: Option<String>,

        /// Archive URL (tar.gz/zip)
        #[arg(long)]
        archive: Option<String>,

        /// Local directory path
        #[arg(long)]
        path: Option<PathBuf>,

        /// Profile name
        #[arg(long)]
        name: Option<String>,

        /// Skip interactive prompts (use defaults or provided args)
        #[arg(long)]
        non_interactive: bool,

        /// Apply immediately after creation
        #[arg(long)]
        apply: bool,

        /// Dry run only
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum, Serialize, Deserialize)]
enum OutputFormat {
    Table,
    Json,
    Yaml,
    Csv,
}

#[derive(Debug, Clone, Copy, ValueEnum, Serialize, Deserialize)]
enum RecommendContext {
    Laptop,
    Server,
    Workstation,
    Minimal,
    Gaming,
    Development,
}

#[derive(Debug, Clone, Copy, ValueEnum, Serialize, Deserialize)]
enum InstallTarget {
    Auto,
    Otto,
    Pi,
    Codex,
    Claude,
    Generic,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let level = if cli.debug { tracing::Level::DEBUG } else { tracing::Level::INFO };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_target(false)
        .compact()
        .init();

    // Load skill config
    let skill_config = SkillConfig::load(cli.config.as_deref()).await?;

    // Initialize event emitter
    let events = EventEmitter::new(&skill_config);

    // Execute command
    let result = match cli.command {
        Commands::Discover { deep, r#type, max_depth, paths, follow_symlinks } => {
            discover_command(deep, r#type, max_depth, paths, follow_symlinks, &skill_config, &events, cli.format).await
        }
        Commands::ProfileCreate { from_path, from_git, from_script, from_archive, name, description, tags, auto, include_packages, include_hooks } => {
            profile_create_command(from_path, from_git, from_script, from_archive, name, description, tags, auto, include_packages, include_hooks, &skill_config, &events, cli.format).await
        }
        Commands::ProfileList { tag, active } => {
            profile_list_command(tag, active, &skill_config, &events, cli.format).await
        }
        Commands::ProfileApply { profile, force, dry_run } => {
            profile_apply_command(profile, force, dry_run, &skill_config, &events, cli.format).await
        }
        Commands::ProfileBackup { profile } => {
            profile_backup_command(profile, &skill_config, &events, cli.format).await
        }
        Commands::ProfileRestore { backup_id } => {
            profile_restore_command(backup_id, &skill_config, &events, cli.format).await
        }
        Commands::ProfileExport { profile, destination } => {
            profile_export_command(profile, destination, &skill_config, &events, cli.format).await
        }
        Commands::ProfileDelete { profile, force } => {
            profile_delete_command(profile, force, &skill_config, &events, cli.format).await
        }
        Commands::AgentScanAndImport { tag, filter_wm, filter_shell, min_confidence, dry_run } => {
            agent_scan_and_import_command(tag, filter_wm, filter_shell, min_confidence, dry_run, &skill_config, &events, cli.format).await
        }
        Commands::AgentSyncProfiles { remote, push, pull } => {
            agent_sync_profiles_command(remote, push, pull, &skill_config, &events, cli.format).await
        }
        Commands::AgentRecommend { context, limit } => {
            agent_recommend_command(context, limit, &skill_config, &events, cli.format).await
        }
        Commands::Validate { path, git, script } => {
            validate_command(path, git, script, &skill_config, &events, cli.format).await
        }
        Commands::InstallSkill { target, force } => {
            install_skill_command(target, force, cli.format).await
        }
        Commands::Info => {
            info_command(cli.format).await
        }
        Commands::Wizard { repo, script, archive, path, name, non_interactive, apply, dry_run } => {
            wizard_command(repo, script, archive, path, name, non_interactive, apply, dry_run, &skill_config, &events, cli.format).await
        }
    };

    result
}

async fn wizard_command(
    repo: Option<String>,
    script: Option<String>,
    archive: Option<String>,
    path: Option<PathBuf>,
    name: Option<String>,
    non_interactive: bool,
    apply: bool,
    dry_run: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let mut wizard = SetupWizard::new();

    if non_interactive {
        // Build config from CLI args
        let mut wizard_config = WizardConfig::default();
        
        if let Some(repo_url) = repo {
            wizard_config.source.source_type = wizard::SourceType::GitHub;
            wizard_config.source.git_url = Some(repo_url);
        } else if let Some(script_url) = script {
            wizard_config.source.source_type = wizard::SourceType::Script;
            wizard_config.source.script_url = Some(script_url);
        } else if let Some(archive_url) = archive {
            wizard_config.source.source_type = wizard::SourceType::Archive;
            wizard_config.source.archive_url = Some(archive_url);
        } else if let Some(local_path) = path {
            wizard_config.source.source_type = wizard::SourceType::Local;
            wizard_config.source.local_path = Some(local_path);
        } else {
            anyhow::bail!("Must specify --repo, --script, --archive, or --path in non-interactive mode");
        }

        if let Some(profile_name) = name {
            wizard_config.profile.name = profile_name;
        }

        wizard_config.apply.apply_immediately = apply || !dry_run;
        wizard_config.apply.dry_run_first = dry_run;

        wizard.config = wizard_config;
        
        // Analyze and execute
        wizard.analyze_source().await?;
        let result = wizard.execute_autonomous().await?;
        
        output_result(&result, format)?;
    } else {
        // Interactive mode
        let result = wizard.run_interactive().await?;
        output_result(&result, format)?;
    }

    Ok(())
}

// Command implementations

async fn discover_command(
    deep: bool,
    config_type: Option<ConfigType>,
    max_depth: usize,
    paths: Option<String>,
    follow_symlinks: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let discovery = DotfilesDiscovery::new(skill_config.discovery.clone())
        .with_deep(deep)
        .with_max_depth(max_depth)
        .with_follow_symlinks(follow_symlinks)
        .with_type_filter(config_type);

    if let Some(paths_str) = paths {
        for path in paths_str.split(',') {
            discovery.add_scan_path(PathBuf::from(shellexpand::tilde(path).to_string()));
        }
    }

    let results = discovery.scan().await?;
    events.emit("dotterswapper.discovered", serde_json::json!({
        "configs": results,
        "count": results.len(),
    })).await?;

    output_results(&results, format)?;
    Ok(())
}

async fn profile_create_command(
    from_path: Option<PathBuf>,
    from_git: Option<String>,
    from_script: Option<String>,
    from_archive: Option<String>,
    name: Option<String>,
    description: Option<String>,
    tags: Vec<String>,
    auto: Option<String>,
    include_packages: bool,
    include_hooks: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let creator = ProfileCreator::new(skill_config.profile_creation.clone())
        .with_include_packages(include_packages)
        .with_include_hooks(include_hooks);

    let options = CreateOptions {
        from_path,
        from_git,
        from_script,
        from_archive,
        name,
        description,
        tags,
        auto,
    };

    let profile = creator.create(options).await?;
    events.emit("dotterswapper.profile.created", serde_json::json!({
        "profile_id": profile.id,
        "name": profile.name,
        "source": profile.source,
    })).await?;

    output_result(&profile, format)?;
    Ok(())
}

async fn profile_list_command(
    tag: Option<String>,
    active: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    // Use core library to list profiles
    let app_state = dotterswapper_core::AppState::new().await?;
    let mut profiles = app_state.profile_manager.get_all().await;

    if let Some(tag) = tag {
        profiles.retain(|p| p.metadata.tags.contains(&tag));
    }

    if active {
        profiles.retain(|p| p.is_active);
    }

    events.emit("dotterswapper.profile.listed", serde_json::json!({
        "count": profiles.len(),
    })).await?;

    output_results(&profiles, format)?;
    Ok(())
}

async fn profile_apply_command(
    profile: String,
    force: bool,
    dry_run: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    
    // Find profile by name or ID
    let profiles = app_state.profile_manager.get_all().await;
    let target = profiles.iter().find(|p| 
        p.name == profile || p.id.to_string() == profile
    ).context("Profile not found")?;

    if dry_run {
        println!("DRY RUN: Would apply profile '{}' ({})", target.name, target.id);
        return Ok(());
    }

    if !force {
        let config = app_state.config_manager.get().await;
        if config.confirm_before_apply {
            print!("Apply profile '{}'? [y/N] ", target.name);
            use std::io::{self, Write};
            io::stdout().flush()?;
            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            if !input.trim().eq_ignore_ascii_case("y") {
                println!("Cancelled");
                return Ok(());
            }
        }
    }

    let config = app_state.config_manager.get().await;
    let mut applier = dotterswapper_core::ProfileApplier::new(config, target.clone());
    
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    applier = applier.with_progress(tx);

    let handle = tokio::spawn(async move {
        applier.apply().await
    });

    // Show progress
    while let Some(progress) = rx.recv().await {
        match progress {
            dotterswapper_core::ApplyProgress::Step { current, total, message } => {
                println!("[{}/{}] {}", current, total, message);
            }
            dotterswapper_core::ApplyProgress::FileProcessed { source, target, action } => {
                println!("  {:?}: {} -> {}", action, source.display(), target.display());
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
                events.emit("dotterswapper.profile.applied", serde_json::json!({
                    "profile_id": target.id,
                    "success": result.success,
                    "duration_ms": result.duration_ms,
                })).await?;
                
                output_result(&result, format)?;
                return Ok(());
            }
            dotterswapper_core::ApplyProgress::Error { message } => {
                eprintln!("ERROR: {}", message);
            }
            _ => {}
        }
    }

    let result = handle.await??;
    Ok(())
}

async fn profile_backup_command(
    profile: String,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    let profiles = app_state.profile_manager.get_all().await;
    let target = profiles.iter().find(|p| 
        p.name == profile || p.id.to_string() == profile
    ).context("Profile not found")?;

    let config = app_state.config_manager.get().await;
    let mut applier = dotterswapper_core::ProfileApplier::new(config, target.clone());
    let backup_id = applier.create_backup().await?;

    events.emit("dotterswapper.backup.created", serde_json::json!({
        "backup_id": backup_id,
        "profile_id": target.id,
    })).await?;

    println!("Backup created: {}", backup_id);
    Ok(())
}

async fn profile_restore_command(
    backup_id: String,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    let backup_uuid = Uuid::parse_str(&backup_id)?;
    
    // Get any profile to create applier
    let profiles = app_state.profile_manager.get_all().await;
    let some_profile = profiles.first().context("No profiles available")?;
    
    let config = app_state.config_manager.get().await;
    let applier = dotterswapper_core::ProfileApplier::new(config, some_profile.clone());
    applier.restore_backup(backup_uuid).await?;

    println!("Backup restored: {}", backup_id);
    Ok(())
}

async fn profile_export_command(
    profile: String,
    destination: PathBuf,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    let profiles = app_state.profile_manager.get_all().await;
    let target = profiles.iter().find(|p| 
        p.name == profile || p.id.to_string() == profile
    ).context("Profile not found")?;

    app_state.profile_manager.export_profile(target.id, &destination).await?;
    println!("Profile exported to: {}", destination.display());
    Ok(())
}

async fn profile_delete_command(
    profile: String,
    force: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    let profiles = app_state.profile_manager.get_all().await;
    let target = profiles.iter().find(|p| 
        p.name == profile || p.id.to_string() == profile
    ).context("Profile not found")?;

    if !force {
        print!("Delete profile '{}'? [y/N] ", target.name);
        use std::io::{self, Write};
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Cancelled");
            return Ok(());
        }
    }

    app_state.profile_manager.delete(target.id).await?;
    println!("Profile deleted: {}", target.name);
    Ok(())
}

async fn agent_scan_and_import_command(
    tag: String,
    filter_wm: Option<String>,
    filter_shell: Option<String>,
    min_confidence: f32,
    dry_run: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    println!("🔍 Scanning system for dotfiles configurations...");

    // Discover
    let discovery = DotfilesDiscovery::new(skill_config.discovery.clone())
        .with_deep(true);
    let discovered = discovery.scan().await?;

    // Filter
    let mut filtered: Vec<_> = discovered.into_iter()
        .filter(|c| c.confidence >= min_confidence)
        .collect();

    if let Some(wm) = filter_wm {
        filtered.retain(|c| c.metadata.window_manager.as_ref().map(|m| m.to_lowercase()).unwrap_or_default() == wm.to_lowercase());
    }

    if let Some(shell) = filter_shell {
        filtered.retain(|c| c.metadata.shell.as_ref().map(|s| s.to_lowercase()).unwrap_or_default() == shell.to_lowercase());
    }

    println!("📦 Found {} configurations matching criteria", filtered.len());

    // Analyze each
    let analyzer = ConfigAnalyzer::new(skill_config.analysis.clone());
    let mut created_profiles = Vec::new();

    for config in filtered {
        println!("\n📋 Analyzing: {} ({})", config.name, config.path.display());
        let analyzed = analyzer.analyze(&config).await?;
        
        println!("   Type: {:?}", config.config_type);
        println!("   Confidence: {:.0}%", config.confidence * 100.0);
        if let Some(wm) = &analyzed.metadata.window_manager {
            println!("   WM: {}", wm);
        }
        if let Some(shell) = &analyzed.metadata.shell {
            println!("   Shell: {}", shell);
        }
        println!("   Links: {}, Hooks: {}, Packages: {}", 
            analyzed.structure.links.len(),
            analyzed.structure.hooks.len(),
            analyzed.structure.total_packages()
        );

        if dry_run {
            println!("   [DRY RUN] Would create profile");
            continue;
        }

        // Create profile
        let creator = ProfileCreator::new(skill_config.profile_creation.clone());
        let options = CreateOptions {
            from_path: Some(config.path.clone()),
            name: Some(config.name.clone()),
            description: analyzed.metadata.description,
            tags: vec![tag.clone()],
            auto: None,
            from_git: None,
            from_script: None,
            from_archive: None,
        };

        let profile = creator.create(options).await?;
        created_profiles.push(profile);
        println!("   ✅ Created profile: {}", profile.name);
    }

    println!("\n✨ Created {} profiles", created_profiles.len());
    output_results(&created_profiles, format)?;
    Ok(())
}

async fn agent_sync_profiles_command(
    remote: String,
    push: bool,
    pull: bool,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    let config = app_state.config_manager.get().await;
    
    let profiles_dir = &config.profiles_dir;
    let git_dir = profiles_dir.join(".git");

    if !git_dir.exists() {
        println!("Initializing Git repository in profiles directory...");
        Command::new("git")
            .args(["init"])
            .current_dir(profiles_dir)
            .status()?;
    }

    if pull {
        println!("Pulling from {}...", remote);
        Command::new("git")
            .args(["pull", &remote, "main"])
            .current_dir(profiles_dir)
            .status()?;
    }

    if push {
        println!("Pushing to {}...", remote);
        Command::new("git")
            .args(["add", "."])
            .current_dir(profiles_dir)
            .status()?;
        Command::new("git")
            .args(["commit", "-m", "Sync profiles from skill"])
            .current_dir(profiles_dir)
            .status()?;
        Command::new("git")
            .args(["push", &remote, "main"])
            .current_dir(profiles_dir)
            .status()?;
    }

    println!("Sync complete");
    Ok(())
}

async fn agent_recommend_command(
    context: RecommendContext,
    limit: usize,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    let app_state = dotterswapper_core::AppState::new().await?;
    let profiles = app_state.profile_manager.get_all().await;

    // Simple recommendation logic based on context
    let scored: Vec<_> = profiles.into_iter().map(|p| {
        let mut score = 0.0;
        
        match context {
            RecommendContext::Laptop => {
                if p.metadata.tags.iter().any(|t| t.contains("laptop")) { score += 10.0; }
                if p.config.packages.pacman.iter().any(|p| p.contains("tlp") || p.contains("powertop")) { score += 5.0; }
            }
            RecommendContext::Server => {
                if p.metadata.tags.iter().any(|t| t.contains("server") || t.contains("headless")) { score += 10.0; }
                if p.config.packages.pacman.iter().any(|p| p.contains("docker") || p.contains("kubernetes")) { score += 5.0; }
            }
            RecommendContext::Workstation => {
                if p.metadata.tags.iter().any(|t| t.contains("workstation") || t.contains("desktop")) { score += 10.0; }
            }
            RecommendContext::Minimal => {
                if p.config.packages.total_count() < 20 { score += 10.0; }
                if p.config.links.len() < 10 { score += 5.0; }
            }
            RecommendContext::Gaming => {
                if p.metadata.tags.iter().any(|t| t.contains("gaming")) { score += 10.0; }
                if p.config.packages.pacman.iter().any(|p| p.contains("steam") || p.contains("lutris")) { score += 5.0; }
            }
            RecommendContext::Development => {
                if p.metadata.tags.iter().any(|t| t.contains("dev") || t.contains("development")) { score += 10.0; }
                if p.config.packages.pacman.iter().any(|p| p.contains("neovim") || p.contains("vscode")) { score += 5.0; }
            }
        }

        (p, score)
    }).collect();

    let mut scored = scored;
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let recommendations: Vec<_> = scored.into_iter().take(limit).collect();

    println!("🎯 Recommendations for {:?} context:", context);
    for (profile, score) in &recommendations {
        println!("  {} (score: {:.1}) - {}", profile.name, score, profile.metadata.description.as_deref().unwrap_or(""));
    }

    output_results(&recommendations.into_iter().map(|(p, _)| p).collect::<Vec<_>>(), format)?;
    Ok(())
}

async fn validate_command(
    path: Option<PathBuf>,
    git: Option<String>,
    script: Option<String>,
    skill_config: &SkillConfig,
    events: &EventEmitter,
    format: OutputFormat,
) -> Result<()> {
    if let Some(path) = path {
        let discovery = DotfilesDiscovery::new(skill_config.discovery.clone());
        let configs = discovery.scan_path(&path).await?;
        
        for config in configs {
            println!("✅ Valid configuration found:");
            println!("   Path: {}", config.path.display());
            println!("   Type: {:?}", config.config_type);
            println!("   Confidence: {:.0}%", config.confidence * 100.0);
        }
    } else if let Some(git_url) = git {
        println!("Validating Git URL: {}", git_url);
        // Quick git ls-remote check
        let output = Command::new("git")
            .args(["ls-remote", &git_url, "HEAD"])
            .output()?;
        if output.status.success() {
            println!("✅ Git repository accessible");
        } else {
            println!("❌ Git repository not accessible");
            println!("   {}", String::from_utf8_lossy(&output.stderr));
        }
    } else if let Some(script_url) = script {
        println!("Validating script URL: {}", script_url);
        let client = reqwest::Client::new();
        let response = client.head(&script_url).send().await?;
        if response.status().is_success() {
            println!("✅ Script URL accessible");
        } else {
            println!("❌ Script URL not accessible: {}", response.status());
        }
    }

    Ok(())
}

async fn install_skill_command(
    target: InstallTarget,
    force: bool,
    format: OutputFormat,
) -> Result<()> {
    println!("🔧 Installing DotterSwapper skill for agents...");

    let skill_dir = match target {
        InstallTarget::Auto | InstallTarget::Otto => {
            dirs::home_dir()
                .map(|h| h.join(".local/share/otto/skills/dotterswapper"))
                .unwrap_or_else(|| PathBuf::from("/tmp/dotterswapper-skill"))
        }
        InstallTarget::Pi => {
            dirs::home_dir()
                .map(|h| h.join(".config/pi/skills/dotterswapper"))
                .unwrap_or_else(|| PathBuf::from("/tmp/dotterswapper-skill"))
        }
        InstallTarget::Codex => {
            dirs::home_dir()
                .map(|h| h.join(".codex/skills/dotterswapper"))
                .unwrap_or_else(|| PathBuf::from("/tmp/dotterswapper-skill"))
        }
        InstallTarget::Claude => {
            dirs::home_dir()
                .map(|h| h.join(".claude/skills/dotterswapper"))
                .unwrap_or_else(|| PathBuf::from("/tmp/dotterswapper-skill"))
        }
        InstallTarget::Generic => {
            dirs::home_dir()
                .map(|h| h.join(".local/share/dotterswapper/skill"))
                .unwrap_or_else(|| PathBuf::from("/tmp/dotterswapper-skill"))
        }
    };

    if skill_dir.exists() && !force {
        println!("Skill already installed at: {}", skill_dir.display());
        println!("Use --force to reinstall");
        return Ok(());
    }

    fs::create_dir_all(&skill_dir).await?;

    // Copy skill files
    let source_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    
    // Copy SKILL.md
    fs::copy(source_dir.join("SKILL.md"), skill_dir.join("SKILL.md")).await?;
    
    // Copy binary (if built)
    let binary_path = std::env::current_exe()?;
    if binary_path.exists() {
        fs::copy(&binary_path, skill_dir.join("dotterswapper-skill")).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(skill_dir.join("dotterswapper-skill")).await?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(skill_dir.join("dotterswapper-skill"), perms).await?;
        }
    }

    // Create skill config
    let skill_config = SkillConfig::default();
    let config_toml = toml::to_string_pretty(&skill_config)?;
    fs::write(skill_dir.join("skill.toml"), config_toml).await?;

    println!("✅ Skill installed to: {}", skill_dir.display());
    println!("\nTo use with agents:");
    match target {
        InstallTarget::Otto => println!("  otto skill enable dotterswapper"),
        InstallTarget::Pi => println!("  pi skill add dotterswapper"),
        InstallTarget::Codex => println!("  Add {} to your Codex skills", skill_dir.display()),
        InstallTarget::Claude => println!("  Add {} to your Claude skills", skill_dir.display()),
        _ => println!("  Add {} to your agent's skill path", skill_dir.display()),
    }

    Ok(())
}

async fn info_command(format: OutputFormat) -> Result<()> {
    let info = serde_json::json!({
        "name": "dotterswapper-skill",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Agent skill for DotterSwapper - discover and manage dotfiles profiles",
        "commands": [
            "discover",
            "profile create",
            "profile list",
            "profile apply",
            "profile backup",
            "profile restore",
            "profile export",
            "profile delete",
            "agent scan-and-import",
            "agent sync-profiles",
            "agent recommend",
            "validate",
            "install-skill",
            "info",
            "wizard"
        ],
        "supported_types": [
            "bare-git",
            "stow",
            "chezmoi",
            "dotbot",
            "yadm",
            "custom"
        ],
        "integrations": [
            "otto",
            "pi",
            "codex",
            "claude",
            "generic"
        ]
    });

    output_result(&info, format)?;
    Ok(())
}

// Output helpers

fn output_results<T: Serialize>(results: &[T], format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(results)?);
        }
        OutputFormat::Yaml => {
            println!("{}", serde_yaml::to_string(results)?);
        }
        OutputFormat::Csv => {
            if results.is_empty() {
                return Ok(());
            }
            let mut wtr = csv::Writer::from_writer(std::io::stdout());
            for result in results {
                wtr.serialize(result)?;
            }
            wtr.flush()?;
        }
        OutputFormat::Table => {
            // Simple table output for common types
            if let Some(first) = results.first() {
                let json = serde_json::to_value(first)?;
                if json.is_object() {
                    print_table(results)?;
                } else {
                    println!("{}", serde_json::to_string_pretty(results)?);
                }
            }
        }
    }
    Ok(())
}

fn output_result<T: Serialize>(result: &T, format: OutputFormat) -> Result<()> {
    output_results(&[result.clone()], format)
}

fn print_table<T: Serialize>(results: &[T]) -> Result<()> {
    // This is a simplified table printer
    // In a real implementation, you'd use a proper table library
    for result in results {
        let json = serde_json::to_value(result)?;
        if let Some(obj) = json.as_object() {
            for (key, value) in obj {
                println!("  {}: {}", key, format_value(value));
            }
            println!();
        }
    }
    Ok(())
}

fn format_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Array(arr) => format!("[{}]", arr.len()),
        serde_json::Value::Object(obj) => format!("{{{}}}", obj.len()),
        serde_json::Value::Null => "null".to_string(),
    }
}
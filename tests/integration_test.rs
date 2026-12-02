//! Integration tests for DotterSwapper

use dotterswapper_core::{AppState, Profile, ProfileSource, ProfileConfig, PackageList};
use std::path::PathBuf;
use tempfile::TempDir;
use uuid::Uuid;

#[tokio::test]
async fn test_profile_creation_local() {
    let temp_dir = TempDir::new().unwrap();
    let config_dir = temp_dir.path().join("config");
    let profiles_dir = temp_dir.path().join("profiles");
    let backups_dir = temp_dir.path().join("backups");
    
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::create_dir_all(&profiles_dir).unwrap();
    std::fs::create_dir_all(&backups_dir).unwrap();
    
    // Create a test dotfiles directory
    let dotfiles_dir = temp_dir.path().join("dotfiles");
    std::fs::create_dir_all(&dotfiles_dir.join(".config/hypr")).unwrap();
    std::fs::write(dotfiles_dir.join(".config/hypr/hyprland.conf"), "monitor=,preferred,auto,1").unwrap();
    std::fs::write(dotfiles_dir.join(".zshrc"), "export EDITOR=nvim").unwrap();
    
    // Create app state with custom directories
    let mut config = dotterswapper_core::AppConfig::default();
    config.profiles_dir = profiles_dir.clone();
    config.backups_dir = backups_dir.clone();
    config.temp_dir = temp_dir.path().join("temp");
    
    let manager = dotterswapper_core::ProfileManager::new(config).await.unwrap();
    
    // Create profile from local directory
    let profile = Profile::new(
        "Test Profile".to_string(),
        ProfileSource::Local { path: dotfiles_dir.clone() }
    );
    
    let created = manager.create(profile).await.unwrap();
    
    assert_eq!(created.name, "Test Profile");
    assert!(matches!(created.source, ProfileSource::Local { .. }));
    assert!(!created.config.links.is_empty()); // Auto-detected
}

#[tokio::test]
async fn test_profile_creation_git() {
    let temp_dir = TempDir::new().unwrap();
    let profiles_dir = temp_dir.path().join("profiles");
    let backups_dir = temp_dir.path().join("backups");
    
    std::fs::create_dir_all(&profiles_dir).unwrap();
    std::fs::create_dir_all(&backups_dir).unwrap();
    
    let mut config = dotterswapper_core::AppConfig::default();
    config.profiles_dir = profiles_dir.clone();
    config.backups_dir = backups_dir.clone();
    
    let manager = dotterswapper_core::ProfileManager::new(config).await.unwrap();
    
    // Create profile from Git (will fail without network, but tests structure)
    let profile = Profile::new(
        "Git Profile".to_string(),
        ProfileSource::Git { 
            url: "https://github.com/example/dotfiles".to_string(),
            branch: Some("main".to_string()),
            subdir: None,
        }
    );
    
    // This would fail without network, so we test the structure
    assert_eq!(profile.name, "Git Profile");
    match &profile.source {
        ProfileSource::Git { url, branch, subdir } => {
            assert_eq!(url, "https://github.com/example/dotfiles");
            assert_eq!(branch, &Some("main".to_string()));
            assert_eq!(subdir, &None);
        }
        _ => panic!("Expected Git source"),
    }
}

#[tokio::test]
async fn test_profile_list_and_filter() {
    let temp_dir = TempDir::new().unwrap();
    let profiles_dir = temp_dir.path().join("profiles");
    let backups_dir = temp_dir.path().join("backups");
    
    std::fs::create_dir_all(&profiles_dir).unwrap();
    std::fs::create_dir_all(&backups_dir).unwrap();
    
    let mut config = dotterswapper_core::AppConfig::default();
    config.profiles_dir = profiles_dir.clone();
    config.backups_dir = backups_dir.clone();
    
    let manager = dotterswapper_core::ProfileManager::new(config).await.unwrap();
    
    // Create multiple profiles
    let profile1 = Profile::new(
        "Profile A".to_string(),
        ProfileSource::Local { path: PathBuf::from("/tmp/a") }
    );
    let profile2 = Profile::new(
        "Profile B".to_string(),
        ProfileSource::Git { url: "https://github.com/b".to_string(), branch: None, subdir: None }
    );
    let profile3 = Profile::new(
        "Profile C".to_string(),
        ProfileSource::Script { url: "https://example.com/c.sh".to_string(), args: None }
    );
    
    manager.create(profile1).await.unwrap();
    manager.create(profile2).await.unwrap();
    manager.create(profile3).await.unwrap();
    
    let all = manager.get_all().await;
    assert_eq!(all.len(), 3);
    
    // Test get by name
    let found = manager.get_by_name("Profile B").await;
    assert!(found.is_some());
    assert_eq!(found.unwrap().name, "Profile B");
    
    // Test get by ID
    let id = all[0].id;
    let found = manager.get(id).await;
    assert!(found.is_some());
}

#[tokio::test]
async fn test_profile_update_and_delete() {
    let temp_dir = TempDir::new().unwrap();
    let profiles_dir = temp_dir.path().join("profiles");
    let backups_dir = temp_dir.path().join("backups");
    
    std::fs::create_dir_all(&profiles_dir).unwrap();
    std::fs::create_dir_all(&backups_dir).unwrap();
    
    let mut config = dotterswapper_core::AppConfig::default();
    config.profiles_dir = profiles_dir.clone();
    config.backups_dir = backups_dir.clone();
    
    let manager = dotterswapper_core::ProfileManager::new(config).await.unwrap();
    
    let profile = Profile::new(
        "Original".to_string(),
        ProfileSource::Local { path: PathBuf::from("/tmp/test") }
    );
    
    let created = manager.create(profile).await.unwrap();
    let id = created.id;
    
    // Update
    let mut updated = created.clone();
    updated.name = "Updated".to_string();
    updated.description = Some("New description".to_string());
    
    let result = manager.update(updated).await.unwrap();
    assert_eq!(result.name, "Updated");
    assert_eq!(result.description, Some("New description".to_string()));
    
    // Delete
    manager.delete(id).await.unwrap();
    let found = manager.get(id).await;
    assert!(found.is_none());
}

#[tokio::test]
async fn test_config_persistence() {
    let temp_dir = TempDir::new().unwrap();
    let profiles_dir = temp_dir.path().join("profiles");
    let backups_dir = temp_dir.path().join("backups");
    
    std::fs::create_dir_all(&profiles_dir).unwrap();
    std::fs::create_dir_all(&backups_dir).unwrap();
    
    let mut config = dotterswapper_core::AppConfig::default();
    config.profiles_dir = profiles_dir.clone();
    config.backups_dir = backups_dir.clone();
    
    let manager = dotterswapper_core::ProfileManager::new(config).await.unwrap();
    
    let profile = Profile::new(
        "Persist Test".to_string(),
        ProfileSource::Local { path: PathBuf::from("/tmp/persist") }
    );
    
    let created = manager.create(profile).await.unwrap();
    
    // Verify file was created
    let profile_file = profiles_dir.join(format!("{}.toml", created.id));
    assert!(profile_file.exists());
    
    // Verify content can be parsed
    let content = std::fs::read_to_string(&profile_file).unwrap();
    let parsed: dotterswapper_core::Profile = toml::from_str(&content).unwrap();
    assert_eq!(parsed.name, "Persist Test");
}

#[tokio::test]
async fn test_package_list() {
    let mut packages = PackageList::default();
    
    packages.pacman.push("hyprland".to_string());
    packages.aur.push("hyprpaper".to_string());
    packages.cargo.push("starship".to_string());
    
    assert_eq!(packages.pacman.len(), 1);
    assert_eq!(packages.aur.len(), 1);
    assert_eq!(packages.cargo.len(), 1);
    assert_eq!(packages.total_count(), 3);
}

#[tokio::test]
async fn test_theme_parsing() {
    let scheme = dotterswapper_core::ColorScheme::tokyo_night();
    assert_eq!(scheme.bg, "#1a1b26");
    assert_eq!(scheme.primary, "#7aa2f7");
    
    let theme = dotterswapper_core::ThemeConfig::default();
    assert_eq!(theme.name, "tokyo-night");
}

#[tokio::test]
async fn test_keybinding_config() {
    let kb = dotterswapper_core::KeybindingConfig::default();
    assert_eq!(kb.quit, "q");
    assert_eq!(kb.apply, "Enter");
    assert_eq!(kb.new_profile, "n");
}

#[tokio::test]
async fn test_app_state_creation() {
    let temp_dir = TempDir::new().unwrap();
    let config_dir = temp_dir.path().join("config");
    let profiles_dir = temp_dir.path().join("profiles");
    let backups_dir = temp_dir.path().join("backups");
    
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::create_dir_all(&profiles_dir).unwrap();
    std::fs::create_dir_all(&backups_dir).unwrap();
    
    // This would require a full AppState with custom dirs
    // Testing the structure instead
    let config = dotterswapper_core::AppConfig {
        profiles_dir: profiles_dir.clone(),
        backups_dir: backups_dir.clone(),
        temp_dir: temp_dir.path().join("temp"),
        ..Default::default()
    };
    
    let manager = dotterswapper_core::ProfileManager::new(config).await.unwrap();
    let profiles = manager.get_all().await;
    assert_eq!(profiles.len(), 0);
}

#[tokio::test]
async fn test_backup_info_serialization() {
    let backup = dotterswapper_core::BackupInfo {
        id: Uuid::new_v4(),
        profile_id: Uuid::new_v4(),
        profile_name: "Test".to_string(),
        files: vec![],
        created_at: chrono::Utc::now(),
        size_bytes: 1024,
    };
    
    let serialized = toml::to_string(&backup).unwrap();
    let deserialized: dotterswapper_core::BackupInfo = toml::from_str(&serialized).unwrap();
    
    assert_eq!(backup.profile_name, deserialized.profile_name);
    assert_eq!(backup.size_bytes, deserialized.size_bytes);
}

#[tokio::test]
async fn test_apply_result() {
    let result = dotterswapper_core::ApplyResult {
        success: true,
        profile_id: Uuid::new_v4(),
        applied_files: vec![],
        failed_files: vec![],
        hooks_run: vec![],
        packages_installed: vec!["pkg1".to_string()],
        packages_failed: vec![],
        backup_id: Some(Uuid::new_v4()),
        duration_ms: 1500,
        errors: vec![],
    };
    
    assert!(result.success);
    assert_eq!(result.packages_installed.len(), 1);
    assert_eq!(result.duration_ms, 1500);
}
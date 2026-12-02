use crate::error::{CoreError, Result};
use crate::models::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use walkdir::WalkDir;
use ignore::gitignore::GitignoreMatcher;
use ignore::Match;

pub struct ProfileManager {
    config: Arc<RwLock<AppConfig>>,
    profiles: Arc<RwLock<HashMap<Uuid, Profile>>>,
    active_profile_id: Arc<RwLock<Option<Uuid>>>,
}

impl ProfileManager {
    pub async fn new(config: AppConfig) -> Result<Self> {
        // Ensure directories exist
        tokio::fs::create_dir_all(&config.profiles_dir).await?;
        tokio::fs::create_dir_all(&config.backups_dir).await?;
        tokio::fs::create_dir_all(&config.temp_dir).await?;

        let manager = Self {
            config: Arc::new(RwLock::new(config)),
            profiles: Arc::new(RwLock::new(HashMap::new())),
            active_profile_id: Arc::new(RwLock::new(None)),
        };

        manager.load_profiles().await?;
        Ok(manager)
    }

    pub async fn load_profiles(&self) -> Result<()> {
        let config = self.config.read().await;
        let mut profiles = self.profiles.write().await;
        profiles.clear();

        let mut entries = tokio::fs::read_dir(&config.profiles_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                match Self::load_profile_from_file(&path).await {
                    Ok(profile) => {
                        if profile.is_active {
                            *self.active_profile_id.write().await = Some(profile.id);
                        }
                        profiles.insert(profile.id, profile);
                    }
                    Err(e) => {
                        warn!("Failed to load profile from {:?}: {}", path, e);
                    }
                }
            }
        }

        info!("Loaded {} profiles", profiles.len());
        Ok(())
    }

    async fn load_profile_from_file(path: &Path) -> Result<Profile> {
        let content = tokio::fs::read_to_string(path).await?;
        let profile: Profile = toml::from_str(&content)?;
        Ok(profile)
    }

    async fn save_profile_to_file(&self, profile: &Profile) -> Result<()> {
        let config = self.config.read().await;
        let file_path = config.profiles_dir.join(format!("{}.toml", profile.id));
        let content = toml::to_string_pretty(profile)?;
        tokio::fs::write(file_path, content).await?;
        Ok(())
    }

    pub async fn get_all(&self) -> Vec<Profile> {
        self.profiles.read().await.values().cloned().collect()
    }

    pub async fn get(&self, id: Uuid) -> Option<Profile> {
        self.profiles.read().await.get(&id).cloned()
    }

    pub async fn get_by_name(&self, name: &str) -> Option<Profile> {
        self.profiles
            .read()
            .await
            .values()
            .find(|p| p.name == name)
            .cloned()
    }

    pub async fn get_active(&self) -> Option<Profile> {
        let active_id = *self.active_profile_id.read().await;
        if let Some(id) = active_id {
            self.get(id).await
        } else {
            None
        }
    }

    pub async fn create(&self, mut profile: Profile) -> Result<Profile> {
        let mut profiles = self.profiles.write().await;
        
        // Check for duplicate name
        if profiles.values().any(|p| p.name == profile.name) {
            return Err(CoreError::ProfileExists(profile.name));
        }

        // Ensure profile directory exists
        let config = self.config.read().await;
        let profile_dir = config.profiles_dir.join(profile.id.to_string());
        tokio::fs::create_dir_all(&profile_dir).await?;

        // Fetch profile source if needed
        profile = self.fetch_profile_source(profile).await?;

        profiles.insert(profile.id, profile.clone());
        self.save_profile_to_file(&profile).await?;

        info!("Created profile: {} ({})", profile.name, profile.id);
        Ok(profile)
    }

    pub async fn update(&self, profile: Profile) -> Result<Profile> {
        let mut profiles = self.profiles.write().await;
        
        if !profiles.contains_key(&profile.id) {
            return Err(CoreError::ProfileNotFound(profile.id.to_string()));
        }

        // Check for duplicate name (excluding self)
        if profiles.values().any(|p| p.name == profile.name && p.id != profile.id) {
            return Err(CoreError::ProfileExists(profile.name));
        }

        let mut updated = profile;
        updated.updated_at = Utc::now();
        
        profiles.insert(updated.id, updated.clone());
        self.save_profile_to_file(&updated).await?;

        info!("Updated profile: {} ({})", updated.name, updated.id);
        Ok(updated)
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        let mut profiles = self.profiles.write().await;
        
        if profiles.remove(&id).is_none() {
            return Err(CoreError::ProfileNotFound(id.to_string()));
        }

        // Remove profile file
        let config = self.config.read().await;
        let file_path = config.profiles_dir.join(format!("{}.toml", id));
        if file_path.exists() {
            tokio::fs::remove_file(file_path).await?;
        }

        // Remove profile directory
        let profile_dir = config.profiles_dir.join(id.to_string());
        if profile_dir.exists() {
            tokio::fs::remove_dir_all(profile_dir).await?;
        }

        // Clear active if it was this profile
        let mut active = self.active_profile_id.write().await;
        if *active == Some(id) {
            *active = None;
        }

        info!("Deleted profile: {}", id);
        Ok(())
    }

    pub async fn set_active(&self, id: Uuid) -> Result<()> {
        let mut profiles = self.profiles.write().await;
        
        let profile = profiles.get_mut(&id)
            .ok_or(CoreError::ProfileNotFound(id.to_string()))?;

        // Deactivate current active
        if let Some(active_id) = *self.active_profile_id.read().await {
            if let Some(active) = profiles.get_mut(&active_id) {
                active.is_active = false;
                self.save_profile_to_file(active).await?;
            }
        }

        profile.is_active = true;
        profile.last_applied = Some(Utc::now());
        self.save_profile_to_file(profile).await?;
        
        *self.active_profile_id.write().await = Some(id);
        
        info!("Set active profile: {} ({})", profile.name, id);
        Ok(())
    }

    async fn fetch_profile_source(&self, mut profile: Profile) -> Result<Profile> {
        let config = self.config.read().await;
        let profile_dir = config.profiles_dir.join(profile.id.to_string());

        match &profile.source {
            ProfileSource::Local { path } => {
                // Copy local directory to profile dir
                Self::copy_dir(path, &profile_dir).await?;
                profile.source = ProfileSource::Local { path: profile_dir };
            }
            ProfileSource::Git { url, branch, subdir } => {
                Self::clone_git_repo(url, branch.as_deref(), &profile_dir).await?;
                if let Some(subdir) = subdir {
                    let subdir_path = profile_dir.join(subdir);
                    if subdir_path.exists() {
                        // Move subdir contents to profile root
                        Self::move_dir_contents(&subdir_path, &profile_dir).await?;
                        tokio::fs::remove_dir_all(subdir_path).await?;
                    }
                }
                profile.source = ProfileSource::Local { path: profile_dir };
            }
            ProfileSource::Script { url, args } => {
                Self::run_script_install(url, args.as_deref(), &profile_dir, &config.default_shell).await?;
                profile.source = ProfileSource::Local { path: profile_dir };
            }
            ProfileSource::Archive { url, strip_components } => {
                Self::download_and_extract_archive(url, strip_components.unwrap_or(1), &profile_dir).await?;
                profile.source = ProfileSource::Local { path: profile_dir };
            }
        }

        // Auto-detect config if dotterswapper.toml exists
        let config_path = profile_dir.join("dotterswapper.toml");
        if config_path.exists() {
            let content = tokio::fs::read_to_string(&config_path).await?;
            let detected_config: ProfileConfig = toml::from_str(&content)?;
            profile.config = detected_config;
        } else {
            // Auto-detect common dotfiles structure
            profile.config = Self::auto_detect_config(&profile_dir).await?;
        }

        Ok(profile)
    }

    async fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
        if !dst.exists() {
            tokio::fs::create_dir_all(dst).await?;
        }
        
        let mut entries = tokio::fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());
            
            if src_path.is_dir() {
                Self::copy_dir(&src_path, &dst_path).await?;
            } else {
                tokio::fs::copy(&src_path, &dst_path).await?;
            }
        }
        Ok(())
    }

    async fn move_dir_contents(src: &Path, dst: &Path) -> Result<()> {
        let mut entries = tokio::fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());
            
            if dst_path.exists() {
                if dst_path.is_dir() {
                    tokio::fs::remove_dir_all(&dst_path).await?;
                } else {
                    tokio::fs::remove_file(&dst_path).await?;
                }
            }
            tokio::fs::rename(&src_path, &dst_path).await?;
        }
        Ok(())
    }

    async fn clone_git_repo(url: &str, branch: Option<&str>, dest: &Path) -> Result<()> {
        let mut cmd = tokio::process::Command::new("git");
        cmd.arg("clone").arg("--depth").arg("1");
        
        if let Some(branch) = branch {
            cmd.arg("--branch").arg(branch);
        }
        
        cmd.arg(url).arg(dest);
        
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(CoreError::Git(String::from_utf8_lossy(&output.stderr).to_string()));
        }
        Ok(())
    }

    async fn run_script_install(url: &str, args: Option<&str>, dest: &Path, shell: &str) -> Result<()> {
        // Download script
        let client = reqwest::Client::new();
        let response = client.get(url).send().await?;
        let script = response.text().await?;
        
        // Save script
        let script_path = dest.join("install.sh");
        tokio::fs::write(&script_path, &script).await?;
        
        // Make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = tokio::fs::metadata(&script_path).await?.permissions();
            perms.set_mode(0o755);
            tokio::fs::set_permissions(&script_path, perms).await?;
        }
        
        // Run script
        let mut cmd = tokio::process::Command::new(shell);
        cmd.arg("-c").arg(format!("cd {} && ./install.sh {}", dest.display(), args.unwrap_or("")));
        cmd.current_dir(dest);
        
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(CoreError::ScriptExecution(
                String::from_utf8_lossy(&output.stderr).to_string()
            ));
        }
        
        // Clean up script
        tokio::fs::remove_file(script_path).await?;
        
        Ok(())
    }

    async fn download_and_extract_archive(url: &str, strip_components: usize, dest: &Path) -> Result<()> {
        let client = reqwest::Client::new();
        let response = client.get(url).send().await?;
        let bytes = response.bytes().await?;
        
        // Save to temp file
        let temp_file = dest.join("archive.tmp");
        tokio::fs::write(&temp_file, &bytes).await?;
        
        // Extract based on extension
        let url_lower = url.to_lowercase();
        if url_lower.ends_with(".tar.gz") || url_lower.ends_with(".tgz") {
            Self::extract_tar_gz(&temp_file, dest, strip_components).await?;
        } else if url_lower.ends_with(".zip") {
            Self::extract_zip(&temp_file, dest, strip_components).await?;
        } else {
            return Err(CoreError::Download("Unsupported archive format".to_string()));
        }
        
        // Clean up
        tokio::fs::remove_file(temp_file).await?;
        
        Ok(())
    }

    async fn extract_tar_gz(file: &Path, dest: &Path, strip_components: usize) -> Result<()> {
        let file = std::fs::File::open(file)?;
        let decompressor = flate2::read::GzDecoder::new(file);
        let mut archive = tar::Archive::new(decompressor);
        
        let entries = archive.entries()?;
        for entry in entries {
            let mut entry = entry?;
            let path = entry.path()?;
            
            // Strip components
            let components: Vec<_> = path.components().collect();
            if components.len() > strip_components {
                let new_path: PathBuf = components[strip_components..].iter().collect();
                let dest_path = dest.join(new_path);
                
                if let Some(parent) = dest_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                
                entry.unpack(dest_path)?;
            }
        }
        Ok(())
    }

    async fn extract_zip(file: &Path, dest: &Path, strip_components: usize) -> Result<()> {
        let file = std::fs::File::open(file)?;
        let mut archive = zip::ZipArchive::new(file)?;
        
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let path = entry.enclosed_name()
                .ok_or_else(|| CoreError::Download("Invalid zip entry path".to_string()))?;
            
            // Strip components
            let components: Vec<_> = path.components().collect();
            if components.len() > strip_components {
                let new_path: PathBuf = components[strip_components..].iter().collect();
                let dest_path = dest.join(new_path);
                
                if entry.is_dir() {
                    tokio::fs::create_dir_all(&dest_path).await?;
                } else {
                    if let Some(parent) = dest_path.parent() {
                        tokio::fs::create_dir_all(parent).await?;
                    }
                    let mut outfile = std::fs::File::create(&dest_path)?;
                    std::io::copy(&mut entry, &mut outfile)?;
                }
            }
        }
        Ok(())
    }

    async fn auto_detect_config(profile_dir: &Path) -> Result<ProfileConfig> {
        let mut config = ProfileConfig::default();
        
        // Common dotfiles patterns
        let patterns = [
            (".config", ".config"),
            (".local", ".local"),
            (".themes", ".themes"),
            (".icons", ".icons"),
            (".fonts", ".fonts"),
            ("bin", ".local/bin"),
            ("scripts", ".local/scripts"),
        ];
        
        for (src, dst) in patterns {
            let src_path = profile_dir.join(src);
            if src_path.exists() {
                config.links.insert(src.to_string(), dst.to_string());
            }
        }
        
        // Check for common config files in root
        let root_files = [
            ".bashrc", ".zshrc", ".config/fish/config.fish",
            ".gitconfig", ".tmux.conf", ".vimrc", ".ideavimrc",
            ".xinitrc", ".xprofile", ".profile",
        ];
        
        for file in root_files {
            let src_path = profile_dir.join(file);
            if src_path.exists() {
                config.links.insert(file.to_string(), file.to_string());
            }
        }
        
        Ok(config)
    }

    pub async fn export_profile(&self, id: Uuid, dest: &Path) -> Result<()> {
        let profiles = self.profiles.read().await;
        let profile = profiles.get(&id)
            .ok_or(CoreError::ProfileNotFound(id.to_string()))?;
        
        // Create export directory
        let export_dir = dest.join(&profile.name);
        tokio::fs::create_dir_all(&export_dir).await?;
        
        // Copy profile source
        if let ProfileSource::Local { path } = &profile.source {
            Self::copy_dir(path, &export_dir).await?;
        }
        
        // Write profile config
        let config_content = toml::to_string_pretty(&profile.config)?;
        tokio::fs::write(export_dir.join("dotterswapper.toml"), config_content).await?;
        
        // Write profile metadata
        let meta_content = toml::to_string_pretty(profile)?;
        tokio::fs::write(export_dir.join("profile.toml"), meta_content).await?;
        
        info!("Exported profile {} to {:?}", profile.name, export_dir);
        Ok(())
    }

    pub async fn import_profile(&self, source: &Path) -> Result<Profile> {
        // Check for profile.toml first
        let profile_toml = source.join("profile.toml");
        let config_toml = source.join("dotterswapper.toml");
        
        let profile = if profile_toml.exists() {
            let content = tokio::fs::read_to_string(&profile_toml).await?;
            let mut profile: Profile = toml::from_str(&content)?;
            profile.source = ProfileSource::Local { path: source.to_path_buf() };
            profile
        } else {
            // Create new profile from directory
            let name = source.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Imported Profile")
                .to_string();
            let mut profile = Profile::new(name, ProfileSource::Local { path: source.to_path_buf() });
            if config_toml.exists() {
                let content = tokio::fs::read_to_string(&config_toml).await?;
                profile.config = toml::from_str(&content)?;
            } else {
                profile.config = Self::auto_detect_config(source).await?;
            }
            profile
        };
        
        self.create(profile).await
    }

    // Gitignore matcher for filtering files
    fn create_gitignore_matcher(patterns: &[String]) -> Option<GitignoreMatcher> {
        if patterns.is_empty() {
            return None;
        }
        let mut builder = ignore::gitignore::GitignoreBuilder::new(".");
        for pattern in patterns {
            builder.add_line(None, pattern).ok()?;
        }
        builder.build().ok()
    }

    pub fn matches_ignore(&self, path: &Path, patterns: &[String]) -> bool {
        if let Some(matcher) = Self::create_gitignore_matcher(patterns) {
            matches!(matcher.matched(path, false), Match::Ignore(_))
        } else {
            false
        }
    }
}
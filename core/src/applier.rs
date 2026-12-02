use crate::error::{CoreError, Result};
use crate::models::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;
use tokio::process::Command;
use tokio::sync::mpsc;
use tracing::{debug, info, warn, error};
use walkdir::WalkDir;

pub struct ProfileApplier {
    config: AppConfig,
    profile: Profile,
    home_dir: PathBuf,
    progress_tx: Option<mpsc::UnboundedSender<ApplyProgress>>,
}

#[derive(Debug, Clone)]
pub enum ApplyProgress {
    Started { total_steps: usize },
    Step { current: usize, total: usize, message: String },
    FileProcessed { source: PathBuf, target: PathBuf, action: FileAction },
    HookStarted { name: String },
    HookCompleted { name: String, success: bool },
    PackageInstall { name: String, success: bool },
    Completed { result: ApplyResult },
    Error { message: String },
}

impl ProfileApplier {
    pub fn new(config: AppConfig, profile: Profile) -> Self {
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        Self {
            config,
            profile,
            home_dir,
            progress_tx: None,
        }
    }

    pub fn with_progress(mut self, tx: mpsc::UnboundedSender<ApplyProgress>) -> Self {
        self.progress_tx = Some(tx);
        self
    }

    fn send_progress(&self, progress: ApplyProgress) {
        if let Some(tx) = &self.progress_tx {
            let _ = tx.send(progress);
        }
    }

    pub async fn apply(&mut self) -> Result<ApplyResult> {
        let start_time = Instant::now();
        let mut result = ApplyResult {
            success: false,
            profile_id: self.profile.id,
            applied_files: Vec::new(),
            failed_files: Vec::new(),
            hooks_run: Vec::new(),
            packages_installed: Vec::new(),
            packages_failed: Vec::new(),
            backup_id: None,
            duration_ms: 0,
            errors: Vec::new(),
        };

        self.send_progress(ApplyProgress::Started { total_steps: 5 });
        
        // Step 1: Create backup if enabled
        self.send_progress(ApplyProgress::Step {
            current: 1,
            total: 5,
            message: "Creating backup...".to_string(),
        });
        
        let backup_id = if self.config.auto_backup {
            match self.create_backup().await {
                Ok(id) => {
                    result.backup_id = Some(id);
                    Some(id)
                }
                Err(e) => {
                    warn!("Backup failed: {}", e);
                    result.errors.push(format!("Backup failed: {}", e));
                    None
                }
            }
        } else {
            None
        };

        // Step 2: Run pre-hooks
        self.send_progress(ApplyProgress::Step {
            current: 2,
            total: 5,
            message: "Running pre-hooks...".to_string(),
        });
        
        let pre_hook_results = self.run_hooks(&self.profile.config.pre_hooks, backup_id).await;
        result.hooks_run.extend(pre_hook_results);

        // Step 3: Install packages
        self.send_progress(ApplyProgress::Step {
            current: 3,
            total: 5,
            message: "Installing packages...".to_string(),
        });
        
        let (installed, failed) = self.install_packages().await;
        result.packages_installed = installed;
        result.packages_failed = failed;

        // Step 4: Apply files (symlinks, copies, dirs)
        self.send_progress(ApplyProgress::Step {
            current: 4,
            total: 5,
            message: "Applying dotfiles...".to_string(),
        });
        
        let (applied, failed) = self.apply_files().await;
        result.applied_files = applied;
        result.failed_files = failed;

        // Step 5: Run post-hooks
        self.send_progress(ApplyProgress::Step {
            current: 5,
            total: 5,
            message: "Running post-hooks...".to_string(),
        });
        
        let post_hook_results = self.run_hooks(&self.profile.config.post_hooks, backup_id).await;
        result.hooks_run.extend(post_hook_results);

        result.duration_ms = start_time.elapsed().as_millis() as u64;
        result.success = result.failed_files.is_empty() && result.packages_failed.is_empty() 
            && result.hooks_run.iter().all(|h| h.success || h.error.is_none());

        self.send_progress(ApplyProgress::Completed { result: result.clone() });
        
        Ok(result)
    }

    async fn create_backup(&self) -> Result<Uuid> {
        let backup_id = Uuid::new_v4();
        let config = self.config.clone();
        let backup_dir = config.backups_dir.join(backup_id.to_string());
        tokio::fs::create_dir_all(&backup_dir).await?;

        let mut backed_up_files = Vec::new();
        let mut total_size = 0u64;

        // Backup files that will be overwritten
        for (src_rel, dst_rel) in &self.profile.config.links {
            let target = self.home_dir.join(dst_rel);
            if target.exists() {
                let backup_path = backup_dir.join(dst_rel);
                if let Some(parent) = backup_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }

                let is_symlink = target.is_symlink();
                let target_link = if is_symlink {
                    Some(std::fs::read_link(&target)?)
                } else {
                    None
                };

                // Copy file/dir to backup
                if target.is_dir() && !is_symlink {
                    Self::copy_dir_recursive(&target, &backup_path).await?;
                } else {
                    tokio::fs::copy(&target, &backup_path).await?;
                }

                let metadata = tokio::fs::metadata(&target).await?;
                total_size += metadata.len();

                backed_up_files.push(BackedUpFile {
                    original_path: target.clone(),
                    backup_path,
                    is_symlink,
                    target: target_link,
                });
            }
        }

        for (src_rel, dst_rel) in &self.profile.config.copies {
            let target = self.home_dir.join(dst_rel);
            if target.exists() {
                let backup_path = backup_dir.join(dst_rel);
                if let Some(parent) = backup_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }

                let is_symlink = target.is_symlink();
                let target_link = if is_symlink {
                    Some(std::fs::read_link(&target)?)
                } else {
                    None
                };

                if target.is_dir() && !is_symlink {
                    Self::copy_dir_recursive(&target, &backup_path).await?;
                } else {
                    tokio::fs::copy(&target, &backup_path).await?;
                }

                let metadata = tokio::fs::metadata(&target).await?;
                total_size += metadata.len();

                backed_up_files.push(BackedUpFile {
                    original_path: target.clone(),
                    backup_path,
                    is_symlink,
                    target: target_link,
                });
            }
        }

        // Save backup info
        let backup_info = BackupInfo {
            id: backup_id,
            profile_id: self.profile.id,
            profile_name: self.profile.name.clone(),
            files: backed_up_files,
            created_at: Utc::now(),
            size_bytes: total_size,
        };

        let backup_info_path = backup_dir.join("backup_info.toml");
        let content = toml::to_string_pretty(&backup_info)?;
        tokio::fs::write(backup_info_path, content).await?;

        info!("Created backup {} ({} bytes)", backup_id, total_size);
        Ok(backup_id)
    }

    async fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
        if !dst.exists() {
            tokio::fs::create_dir_all(dst).await?;
        }

        let mut entries = tokio::fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());

            if src_path.is_dir() {
                Self::copy_dir_recursive(&src_path, &dst_path).await?;
            } else {
                tokio::fs::copy(&src_path, &dst_path).await?;
            }
        }
        Ok(())
    }

    async fn run_hooks(&mut self, hooks: &[Hook], backup_id: Option<Uuid>) -> Vec<HookResult> {
        let mut results = Vec::new();

        for hook in hooks {
            self.send_progress(ApplyProgress::HookStarted { name: hook.name.clone() });

            let start = Instant::now();
            let mut cmd = Command::new(&self.config.default_shell);
            cmd.arg("-c").arg(&hook.command);
            cmd.current_dir(&self.home_dir);
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());

            // Set environment variables
            for (key, value) in &self.profile.config.env_vars {
                cmd.env(key, value);
            }
            if let Some(id) = backup_id {
                cmd.env("DOTTERSWAPPER_BACKUP_ID", id.to_string());
            }
            cmd.env("DOTTERSWAPPER_PROFILE", &self.profile.name);
            cmd.env("DOTTERSWAPPER_PROFILE_ID", self.profile.id.to_string());

            let output = cmd.output().await;
            let duration = start.elapsed().as_millis() as u64;

            let (success, output_str, error_str) = match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                    (out.status.success(), stdout, if stderr.is_empty() { None } else { Some(stderr) })
                }
                Err(e) => (false, String::new(), Some(e.to_string())),
            };

            let result = HookResult {
                hook_name: hook.name.clone(),
                success,
                output: output_str,
                error: error_str.clone(),
                duration_ms: duration,
            };

            if !success && !hook.continue_on_error {
                error!("Hook '{}' failed: {:?}", hook.name, error_str);
            }

            self.send_progress(ApplyProgress::HookCompleted {
                name: hook.name.clone(),
                success,
            });

            results.push(result);

            if !success && !hook.continue_on_error {
                break;
            }
        }

        results
    }

    async fn install_packages(&self) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        // Pacman packages
        if !self.profile.config.packages.pacman.is_empty() {
            let (ok, fail) = self.install_pacman(&self.profile.config.packages.pacman).await;
            installed.extend(ok);
            failed.extend(fail);
        }

        // AUR packages (yay/paru)
        if !self.profile.config.packages.aur.is_empty() {
            let (ok, fail) = self.install_aur(&self.profile.config.packages.aur).await;
            installed.extend(ok);
            failed.extend(fail);
        }

        // Cargo packages
        if !self.profile.config.packages.cargo.is_empty() {
            let (ok, fail) = self.install_cargo(&self.profile.config.packages.cargo).await;
            installed.extend(ok);
            failed.extend(fail);
        }

        // npm packages
        if !self.profile.config.packages.npm.is_empty() {
            let (ok, fail) = self.install_npm(&self.profile.config.packages.npm).await;
            installed.extend(ok);
            failed.extend(fail);
        }

        // pip packages
        if !self.profile.config.packages.pip.is_empty() {
            let (ok, fail) = self.install_pip(&self.profile.config.packages.pip).await;
            installed.extend(ok);
            failed.extend(fail);
        }

        // Flatpak packages
        if !self.profile.config.packages.flatpak.is_empty() {
            let (ok, fail) = self.install_flatpak(&self.profile.config.packages.flatpak).await;
            installed.extend(ok);
            failed.extend(fail);
        }

        (installed, failed)
    }

    async fn install_pacman(&self, packages: &[String]) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        let mut cmd = Command::new("sudo");
        cmd.arg("pacman").arg("-S").arg("--needed").arg("--noconfirm");
        cmd.args(packages);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let output = cmd.output().await;
        match output {
            Ok(out) if out.status.success() => {
                installed.extend(packages.iter().cloned());
            }
            Ok(out) => {
                error!("Pacman failed: {}", String::from_utf8_lossy(&out.stderr));
                failed.extend(packages.iter().cloned());
            }
            Err(e) => {
                error!("Pacman error: {}", e);
                failed.extend(packages.iter().cloned());
            }
        }

        (installed, failed)
    }

    async fn install_aur(&self, packages: &[String]) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        // Try yay first, then paru
        let aur_helper = if which::which("yay").is_ok() {
            "yay"
        } else if which::which("paru").is_ok() {
            "paru"
        } else {
            warn!("No AUR helper found (yay/paru)");
            return (installed, packages.to_vec());
        };

        let mut cmd = Command::new(aur_helper);
        cmd.arg("-S").arg("--needed").arg("--noconfirm");
        cmd.args(packages);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let output = cmd.output().await;
        match output {
            Ok(out) if out.status.success() => {
                installed.extend(packages.iter().cloned());
            }
            Ok(out) => {
                error!("{} failed: {}", aur_helper, String::from_utf8_lossy(&out.stderr));
                failed.extend(packages.iter().cloned());
            }
            Err(e) => {
                error!("{} error: {}", aur_helper, e);
                failed.extend(packages.iter().cloned());
            }
        }

        (installed, failed)
    }

    async fn install_cargo(&self, packages: &[String]) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        for pkg in packages {
            let mut cmd = Command::new("cargo");
            cmd.arg("install").arg(pkg);
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());

            let output = cmd.output().await;
            match output {
                Ok(out) if out.status.success() => {
                    installed.push(pkg.clone());
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: true,
                    });
                }
                Ok(out) => {
                    error!("Cargo install {} failed: {}", pkg, String::from_utf8_lossy(&out.stderr));
                    failed.push(pkg.clone());
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
                Err(e) => {
                    error!("Cargo install {} error: {}", pkg, e);
                    failed.push(pkg.clone());
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
            }
        }

        (installed, failed)
    }

    async fn install_npm(&self, packages: &[String]) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        let mut cmd = Command::new("npm");
        cmd.arg("install").arg("-g");
        cmd.args(packages);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let output = cmd.output().await;
        match output {
            Ok(out) if out.status.success() => {
                installed.extend(packages.iter().cloned());
                for pkg in packages {
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: true,
                    });
                }
            }
            Ok(out) => {
                error!("npm install failed: {}", String::from_utf8_lossy(&out.stderr));
                failed.extend(packages.iter().cloned());
                for pkg in packages {
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
            }
            Err(e) => {
                error!("npm error: {}", e);
                failed.extend(packages.iter().cloned());
                for pkg in packages {
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
            }
        }

        (installed, failed)
    }

    async fn install_pip(&self, packages: &[String]) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        for pkg in packages {
            let mut cmd = Command::new("pip");
            cmd.arg("install").arg("--user").arg(pkg);
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());

            let output = cmd.output().await;
            match output {
                Ok(out) if out.status.success() => {
                    installed.push(pkg.clone());
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: true,
                    });
                }
                Ok(out) => {
                    error!("pip install {} failed: {}", pkg, String::from_utf8_lossy(&out.stderr));
                    failed.push(pkg.clone());
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
                Err(e) => {
                    error!("pip install {} error: {}", pkg, e);
                    failed.push(pkg.clone());
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
            }
        }

        (installed, failed)
    }

    async fn install_flatpak(&self, packages: &[String]) -> (Vec<String>, Vec<String>) {
        let mut installed = Vec::new();
        let mut failed = Vec::new();

        let mut cmd = Command::new("flatpak");
        cmd.arg("install").arg("-y").arg("flathub");
        cmd.args(packages);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let output = cmd.output().await;
        match output {
            Ok(out) if out.status.success() => {
                installed.extend(packages.iter().cloned());
                for pkg in packages {
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: true,
                    });
                }
            }
            Ok(out) => {
                error!("flatpak install failed: {}", String::from_utf8_lossy(&out.stderr));
                failed.extend(packages.iter().cloned());
                for pkg in packages {
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
            }
            Err(e) => {
                error!("flatpak error: {}", e);
                failed.extend(packages.iter().cloned());
                for pkg in packages {
                    self.send_progress(ApplyProgress::PackageInstall {
                        name: pkg.clone(),
                        success: false,
                    });
                }
            }
        }

        (installed, failed)
    }

    async fn apply_files(&mut self) -> (Vec<AppliedFile>, Vec<FailedFile>) {
        let mut applied = Vec::new();
        let mut failed = Vec::new();
        let mut processed_targets = HashSet::new();

        // Create directories first
        for dir in &self.profile.config.dirs {
            let target = self.home_dir.join(dir);
            if !target.exists() {
                match tokio::fs::create_dir_all(&target).await {
                    Ok(_) => {
                        applied.push(AppliedFile {
                            source: PathBuf::new(),
                            target: target.clone(),
                            action: FileAction::DirectoryCreated,
                            is_new: true,
                        });
                        self.send_progress(ApplyProgress::FileProcessed {
                            source: PathBuf::new(),
                            target: target.clone(),
                            action: FileAction::DirectoryCreated,
                        });
                    }
                    Err(e) => {
                        failed.push(FailedFile {
                            source: PathBuf::new(),
                            target: target.clone(),
                            error: e.to_string(),
                        });
                    }
                }
            }
            processed_targets.insert(target);
        }

        // Apply symlinks
        for (src_rel, dst_rel) in &self.profile.config.links {
            let source = self.get_source_path(src_rel);
            let target = self.home_dir.join(dst_rel);

            if processed_targets.contains(&target) {
                continue;
            }
            processed_targets.insert(target.clone());

            match self.apply_symlink(&source, &target).await {
                Ok((action, is_new)) => {
                    applied.push(AppliedFile {
                        source: source.clone(),
                        target: target.clone(),
                        action,
                        is_new,
                    });
                    self.send_progress(ApplyProgress::FileProcessed {
                        source: source.clone(),
                        target: target.clone(),
                        action,
                    });
                }
                Err(e) => {
                    failed.push(FailedFile {
                        source: source.clone(),
                        target: target.clone(),
                        error: e.to_string(),
                    });
                }
            }
        }

        // Apply copies
        for (src_rel, dst_rel) in &self.profile.config.copies {
            let source = self.get_source_path(src_rel);
            let target = self.home_dir.join(dst_rel);

            if processed_targets.contains(&target) {
                continue;
            }
            processed_targets.insert(target.clone());

            match self.apply_copy(&source, &target).await {
                Ok((action, is_new)) => {
                    applied.push(AppliedFile {
                        source: source.clone(),
                        target: target.clone(),
                        action,
                        is_new,
                    });
                    self.send_progress(ApplyProgress::FileProcessed {
                        source: source.clone(),
                        target: target.clone(),
                        action,
                    });
                }
                Err(e) => {
                    failed.push(FailedFile {
                        source: source.clone(),
                        target: target.clone(),
                        error: e.to_string(),
                    });
                }
            }
        }

        (applied, failed)
    }

    fn get_source_path(&self, rel: &str) -> PathBuf {
        if let ProfileSource::Local { path } = &self.profile.source {
            path.join(rel)
        } else {
            PathBuf::from(rel)
        }
    }

    async fn apply_symlink(&self, source: &Path, target: &Path) -> Result<(FileAction, bool)> {
        // Ensure parent directory exists
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        // Check if already correctly linked
        if target.is_symlink() {
            let current_target = std::fs::read_link(target)?;
            if current_target == source {
                return Ok((FileAction::Skipped, false));
            }
        } else if target.exists() {
            // Target exists but is not a symlink - will be backed up by backup step
            // Remove it to create symlink
            if target.is_dir() {
                tokio::fs::remove_dir_all(target).await?;
            } else {
                tokio::fs::remove_file(target).await?;
            }
        }

        // Create symlink
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(source, target)?;
        }
        #[cfg(windows)]
        {
            if source.is_dir() {
                std::os::windows::fs::symlink_dir(source, target)?;
            } else {
                std::os::windows::fs::symlink_file(source, target)?;
            }
        }

        Ok((FileAction::Symlinked, true))
    }

    async fn apply_copy(&self, source: &Path, target: &Path) -> Result<(FileAction, bool)> {
        // Ensure parent directory exists
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        // Check if already identical
        if target.exists() {
            let source_meta = tokio::fs::metadata(source).await?;
            let target_meta = tokio::fs::metadata(target).await?;
            
            if source_meta.len() == target_meta.len() {
                // Quick check - could do hash comparison for thoroughness
                return Ok((FileAction::Skipped, false));
            }
            
            // Remove existing
            if target.is_dir() {
                tokio::fs::remove_dir_all(target).await?;
            } else {
                tokio::fs::remove_file(target).await?;
            }
        }

        // Copy file or directory
        if source.is_dir() {
            Self::copy_dir_recursive(source, target).await?;
        } else {
            tokio::fs::copy(source, target).await?;
        }

        Ok((FileAction::Copied, true))
    }

    pub async fn restore_backup(&self, backup_id: Uuid) -> Result<()> {
        let backup_dir = self.config.backups_dir.join(backup_id.to_string());
        let backup_info_path = backup_dir.join("backup_info.toml");
        
        let content = tokio::fs::read_to_string(backup_info_path).await?;
        let backup_info: BackupInfo = toml::from_str(&content)?;

        for file in backup_info.files {
            // Remove current file/link
            if file.original_path.is_symlink() || file.original_path.exists() {
                if file.original_path.is_dir() && !file.original_path.is_symlink() {
                    tokio::fs::remove_dir_all(&file.original_path).await?;
                } else {
                    tokio::fs::remove_file(&file.original_path).await?;
                }
            }

            // Restore from backup
            if file.is_symlink {
                if let Some(target) = file.target {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::symlink;
                        if let Some(parent) = file.original_path.parent() {
                            tokio::fs::create_dir_all(parent).await?;
                        }
                        symlink(target, &file.original_path)?;
                    }
                }
            } else if file.backup_path.is_dir() {
                Self::copy_dir_recursive(&file.backup_path, &file.original_path).await?;
            } else {
                if let Some(parent) = file.original_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                tokio::fs::copy(&file.backup_path, &file.original_path).await?;
            }
        }

        info!("Restored backup {}", backup_id);
        Ok(())
    }

    pub async fn list_backups(&self) -> Result<Vec<BackupInfo>> {
        let mut backups = Vec::new();
        let mut entries = tokio::fs::read_dir(&self.config.backups_dir).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_dir() {
                let info_path = path.join("backup_info.toml");
                if info_path.exists() {
                    let content = tokio::fs::read_to_string(&info_path).await?;
                    if let Ok(backup) = toml::from_str::<BackupInfo>(&content) {
                        backups.push(backup);
                    }
                }
            }
        }

        backups.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(backups)
    }
}
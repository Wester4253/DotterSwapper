//! Action handlers for the TUI - business logic

use std::sync::Arc;
use tokio::sync::mpsc;
use uuid::Uuid;
use ratatui::layout::Rect;
use crossterm::event::{KeyCode, KeyEvent};

use dotterswapper_core::{AppState, Profile, ProfileSource, ProfileConfig, ApplyProgress, Hook, PackageList};
use crate::theme::Theme;
use crate::screens::{Screen, ProfileListItem};
use crate::components::{StyledList, FormInput, FormSelect, Modal, ProgressBar, KeyHintBar};

pub struct ActionHandler {
    // State for various screens
    profile_list: StyledList<'static>,
    profile_search: String,
    profile_filter: ProfileFilter,
    
    // Profile creation
    create_name: FormInput,
    create_source_type: FormSelect<ProfileSourceType>,
    create_git_url: FormInput,
    create_git_branch: FormInput,
    create_git_subdir: FormInput,
    create_script_url: FormInput,
    create_script_args: FormInput,
    create_archive_url: FormInput,
    create_local_path: FormInput,
    create_step: CreateStep,
    
    // Import/Export
    import_path: FormInput,
    export_path: FormInput,
    
    // Apply progress
    apply_progress: ProgressBar,
    apply_logs: Vec<String>,
    apply_receiver: Option<mpsc::UnboundedReceiver<ApplyProgress>>,
    
    // Modal
    modal: Option<Modal>,
    
    // Settings
    settings_theme: FormSelect<String>,
    settings_shell: FormInput,
    settings_auto_backup: bool,
    settings_confirm_apply: bool,
    settings_show_diff: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProfileSourceType {
    Local,
    Git,
    Script,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CreateStep {
    Name,
    SourceType,
    SourceDetails,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFilter {
    All,
    Active,
    Inactive,
    Local,
    Git,
    Script,
    Archive,
}

impl Default for ProfileFilter {
    fn default() -> Self {
        Self::All
    }
}

struct Modal {
    title: String,
    message: String,
    buttons: Vec<String>,
    selected: usize,
    on_confirm: Option<Box<dyn FnOnce() + Send>>,
}

impl ActionHandler {
    pub fn new() -> Self {
        let create_name = FormInput::new("Name".to_string(), "Enter profile name".to_string());
        let create_source_type = FormSelect::new(
            "Source Type".to_string(),
            vec![
                ("Local Directory".to_string(), ProfileSourceType::Local),
                ("Git Repository".to_string(), ProfileSourceType::Git),
                ("Curl | Bash Script".to_string(), ProfileSourceType::Script),
                ("Archive (tar.gz/zip)".to_string(), ProfileSourceType::Archive),
            ],
        );
        let create_git_url = FormInput::new("Git URL".to_string(), "https://github.com/user/dotfiles".to_string());
        let create_git_branch = FormInput::new("Branch".to_string(), "main".to_string());
        let create_git_subdir = FormInput::new("Subdirectory (optional)".to_string(), "config".to_string());
        let create_script_url = FormInput::new("Script URL".to_string(), "https://example.com/install.sh".to_string());
        let create_script_args = FormInput::new("Arguments (optional)".to_string(), "".to_string());
        let create_archive_url = FormInput::new("Archive URL".to_string(), "https://example.com/dotfiles.tar.gz".to_string());
        let create_local_path = FormInput::new("Local Path".to_string(), "~/dotfiles".to_string());
        
        let settings_theme = FormSelect::new(
            "Theme".to_string(),
            vec![
                ("Tokyo Night".to_string(), "tokyo-night".to_string()),
                ("Catppuccin Mocha".to_string(), "catppuccin-mocha".to_string()),
                ("Dracula".to_string(), "dracula".to_string()),
                ("Nord".to_string(), "nord".to_string()),
                ("Everforest".to_string(), "everforest".to_string()),
            ],
        );
        
        let settings_shell = FormInput::new("Default Shell".to_string(), "fish".to_string());
        
        Self {
            profile_list: StyledList::new(Vec::new()),
            profile_search: String::new(),
            profile_filter: ProfileFilter::default(),
            create_name,
            create_source_type,
            create_git_url,
            create_git_branch,
            create_git_subdir,
            create_script_url,
            create_script_args,
            create_archive_url,
            create_local_path,
            create_step: CreateStep::Name,
            import_path: FormInput::new("Import Path".to_string(), "~/path/to/dotfiles".to_string()),
            export_path: FormInput::new("Export Path".to_string(), "~/exports".to_string()),
            apply_progress: ProgressBar::new("Applying...".to_string()),
            apply_logs: Vec::new(),
            apply_receiver: None,
            modal: None,
            settings_theme,
            settings_shell,
            settings_auto_backup: true,
            settings_confirm_apply: true,
            settings_show_diff: true,
        }
    }

    pub async fn handle_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        ui: &mut crate::ui::Ui,
        key: KeyEvent,
        keybindings: &dotterswapper_core::KeybindingConfig,
    ) -> anyhow::Result<()> {
        // Handle modal first
        if self.modal.is_some() {
            return self.handle_modal_key(screen, state, key).await;
        }

        // Handle apply progress screen
        if matches!(screen, Screen::ApplyProgress) {
            return self.handle_apply_progress_key(screen, state, key).await;
        }

        match screen {
            Screen::ProfileList => self.handle_profile_list_key(screen, state, key, keybindings).await,
            Screen::ProfileDetail(id) => self.handle_profile_detail_key(screen, state, *id, key, keybindings).await,
            Screen::ProfileCreate => self.handle_profile_create_key(screen, state, key).await,
            Screen::ProfileEdit(id) => self.handle_profile_edit_key(screen, state, *id, key).await,
            Screen::ImportProfile => self.handle_import_key(screen, state, key).await,
            Screen::ExportProfile(id) => self.handle_export_key(screen, state, *id, key).await,
            Screen::Settings => self.handle_settings_key(screen, state, key).await,
            Screen::Help => self.handle_help_key(screen, key).await,
            Screen::ApplyConfirm(id) => self.handle_apply_confirm_key(screen, state, *id, key).await,
            Screen::Logs(id) => self.handle_logs_key(screen, state, *id, key).await,
            Screen::BackupList => self.handle_backup_list_key(screen, state, key).await,
            Screen::BackupDetail(id) => self.handle_backup_detail_key(screen, state, *id, key).await,
        }
    }

    async fn handle_profile_list_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
        keybindings: &dotterswapper_core::KeybindingConfig,
    ) -> anyhow::Result<()> {
        self.refresh_profile_list(state).await?;

        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.profile_list.select_prev();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.profile_list.select_next();
            }
            KeyCode::Enter => {
                if let Some(idx) = self.profile_list.selected() {
                    let profiles = self.get_filtered_profiles(state).await;
                    if let Some(item) = profiles.get(idx) {
                        *screen = Screen::ProfileDetail(item.profile.id);
                    }
                }
            }
            KeyCode::Char('n') => {
                self.reset_create_form();
                *screen = Screen::ProfileCreate;
            }
            KeyCode::Char('i') => {
                *screen = Screen::ImportProfile;
            }
            KeyCode::Char('x') => {
                if let Some(idx) = self.profile_list.selected() {
                    let profiles = self.get_filtered_profiles(state).await;
                    if let Some(item) = profiles.get(idx) {
                        *screen = Screen::ExportProfile(item.profile.id);
                    }
                }
            }
            KeyCode::Char('d') => {
                if let Some(idx) = self.profile_list.selected() {
                    let profiles = self.get_filtered_profiles(state).await;
                    if let Some(item) = profiles.get(idx) {
                        self.show_confirm_modal(
                            "Delete Profile",
                            format!("Delete profile '{}'?", item.profile.name),
                            move || {
                                // This would need async handling - simplified for now
                            },
                        );
                    }
                }
            }
            KeyCode::Char(' ') => {
                if let Some(idx) = self.profile_list.selected() {
                    let profiles = self.get_filtered_profiles(state).await;
                    if let Some(item) = profiles.get(idx) {
                        if !item.profile.is_active {
                            *screen = Screen::ApplyConfirm(item.profile.id);
                        }
                    }
                }
            }
            KeyCode::Char('r') => {
                state.profile_manager.load_profiles().await?;
                self.refresh_profile_list(state).await?;
            }
            KeyCode::Char('/') => {
                // Search mode - simplified
            }
            KeyCode::Char('f') => {
                // Cycle filter
                self.profile_filter = match self.profile_filter {
                    ProfileFilter::All => ProfileFilter::Active,
                    ProfileFilter::Active => ProfileFilter::Inactive,
                    ProfileFilter::Inactive => ProfileFilter::Local,
                    ProfileFilter::Local => ProfileFilter::Git,
                    ProfileFilter::Git => ProfileFilter::Script,
                    ProfileFilter::Script => ProfileFilter::Archive,
                    ProfileFilter::Archive => ProfileFilter::All,
                };
            }
            KeyCode::Char('b') => {
                *screen = Screen::BackupList;
            }
            KeyCode::Char('s') => {
                *screen = Screen::Settings;
            }
            KeyCode::Char('?') => {
                *screen = Screen::Help;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_profile_detail_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        id: Uuid,
        key: KeyEvent,
        keybindings: &dotterswapper_core::KeybindingConfig,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                *screen = Screen::ProfileList;
            }
            KeyCode::Char('e') => {
                *screen = Screen::ProfileEdit(id);
            }
            KeyCode::Char(' ') => {
                let profile = state.profile_manager.get(id).await;
                if let Some(p) = profile {
                    if !p.is_active {
                        *screen = Screen::ApplyConfirm(id);
                    }
                }
            }
            KeyCode::Char('l') => {
                *screen = Screen::Logs(id);
            }
            KeyCode::Char('x') => {
                *screen = Screen::ExportProfile(id);
            }
            KeyCode::Char('d') => {
                let profile = state.profile_manager.get(id).await;
                if let Some(p) = profile {
                    self.show_confirm_modal(
                        "Delete Profile",
                        format!("Delete profile '{}'?", p.name),
                        move || {},
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_profile_create_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match self.create_step {
            CreateStep::Name => {
                self.handle_form_input(&mut self.create_name, key);
                match key.code {
                    KeyCode::Enter if !self.create_name.value.is_empty() => {
                        self.create_step = CreateStep::SourceType;
                    }
                    KeyCode::Esc => {
                        *screen = Screen::ProfileList;
                    }
                    _ => {}
                }
            }
            CreateStep::SourceType => {
                self.create_source_type.set_focused(true);
                match key.code {
                    KeyCode::Up => self.create_source_type.select_prev(),
                    KeyCode::Down => self.create_source_type.select_next(),
                    KeyCode::Enter => {
                        self.create_step = CreateStep::SourceDetails;
                    }
                    KeyCode::Esc => {
                        self.create_step = CreateStep::Name;
                    }
                    _ => {}
                }
            }
            CreateStep::SourceDetails => {
                let source_type = self.create_source_type.selected_value().copied().unwrap_or(ProfileSourceType::Local);
                match source_type {
                    ProfileSourceType::Local => {
                        self.handle_form_input(&mut self.create_local_path, key);
                        if matches!(key.code, KeyCode::Enter) && !self.create_local_path.value.is_empty() {
                            self.create_step = CreateStep::Confirm;
                        }
                    }
                    ProfileSourceType::Git => {
                        self.handle_form_input(&mut self.create_git_url, key);
                        self.handle_form_input(&mut self.create_git_branch, key);
                        self.handle_form_input(&mut self.create_git_subdir, key);
                        if matches!(key.code, KeyCode::Enter) && !self.create_git_url.value.is_empty() {
                            self.create_step = CreateStep::Confirm;
                        }
                    }
                    ProfileSourceType::Script => {
                        self.handle_form_input(&mut self.create_script_url, key);
                        self.handle_form_input(&mut self.create_script_args, key);
                        if matches!(key.code, KeyCode::Enter) && !self.create_script_url.value.is_empty() {
                            self.create_step = CreateStep::Confirm;
                        }
                    }
                    ProfileSourceType::Archive => {
                        self.handle_form_input(&mut self.create_archive_url, key);
                        if matches!(key.code, KeyCode::Enter) && !self.create_archive_url.value.is_empty() {
                            self.create_step = CreateStep::Confirm;
                        }
                    }
                }
                if matches!(key.code, KeyCode::Esc) {
                    self.create_step = CreateStep::SourceType;
                }
            }
            CreateStep::Confirm => {
                match key.code {
                    KeyCode::Enter | KeyCode::Char('y') => {
                        let profile = self.build_profile_from_form().await?;
                        state.profile_manager.create(profile).await?;
                        *screen = Screen::ProfileList;
                    }
                    KeyCode::Esc | KeyCode::Char('n') => {
                        self.create_step = CreateStep::SourceDetails;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    async fn handle_profile_edit_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        id: Uuid,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc => {
                *screen = Screen::ProfileDetail(id);
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_import_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        self.handle_form_input(&mut self.import_path, key);
        match key.code {
            KeyCode::Enter if !self.import_path.value.is_empty() => {
                let path = shellexpand::tilde(&self.import_path.value).to_string();
                let profile = state.profile_manager.import_profile(&std::path::PathBuf::from(path)).await?;
                *screen = Screen::ProfileDetail(profile.id);
            }
            KeyCode::Esc => {
                *screen = Screen::ProfileList;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_export_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        id: Uuid,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        self.handle_form_input(&mut self.export_path, key);
        match key.code {
            KeyCode::Enter if !self.export_path.value.is_empty() => {
                let path = shellexpand::tilde(&self.export_path.value).to_string();
                state.profile_manager.export_profile(id, &std::path::PathBuf::from(path)).await?;
                *screen = Screen::ProfileDetail(id);
            }
            KeyCode::Esc => {
                *screen = Screen::ProfileDetail(id);
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_settings_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc => {
                *screen = Screen::ProfileList;
            }
            KeyCode::Up => self.settings_theme.select_prev(),
            KeyCode::Down => self.settings_theme.select_next(),
            KeyCode::Enter => {
                if let Some(theme) = self.settings_theme.selected_value() {
                    state.config_manager.set_theme(theme).await?;
                    ui.set_theme(Theme::from_config(&state.config_manager.get().await.theme.colors));
                }
            }
            KeyCode::Tab => {
                // Cycle through settings fields
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_help_key(
        &mut self,
        screen: &mut Screen,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {
                *screen = Screen::ProfileList;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_apply_confirm_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        id: Uuid,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Enter | KeyCode::Char('y') => {
                let profile = state.profile_manager.get(id).await;
                if let Some(profile) = profile {
                    let config = state.config_manager.get().await;
                    let mut applier = dotterswapper_core::ProfileApplier::new(config, profile);
                    let (tx, rx) = mpsc::unbounded_channel();
                    applier = applier.with_progress(tx);
                    self.apply_receiver = Some(rx);
                    self.apply_progress.set_progress(0.0);
                    self.apply_logs.clear();
                    
                    tokio::spawn(async move {
                        let _ = applier.apply().await;
                    });
                    
                    *screen = Screen::ApplyProgress;
                }
            }
            KeyCode::Esc | KeyCode::Char('n') => {
                *screen = Screen::ProfileDetail(id);
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_apply_progress_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        // Process progress updates
        if let Some(rx) = &mut self.apply_receiver {
            while let Ok(progress) = rx.try_recv() {
                self.handle_apply_progress(progress);
            }
        }

        match key.code {
            KeyCode::Esc => {
                // Can't cancel easily, but can go back to list
                *screen = Screen::ProfileList;
            }
            KeyCode::Char('l') => {
                // View logs
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_apply_progress(&mut self, progress: ApplyProgress) {
        match progress {
            ApplyProgress::Started { total_steps } => {
                self.apply_logs.push(format!("Starting apply ({} steps)", total_steps));
            }
            ApplyProgress::Step { current, total, message } => {
                self.apply_progress.set_progress(current as f32 / total as f32);
                self.apply_logs.push(format!("[{}/{}] {}", current, total, message));
            }
            ApplyProgress::FileProcessed { source, target, action } => {
                self.apply_logs.push(format!("{:?}: {} -> {}", action, source.display(), target.display()));
            }
            ApplyProgress::HookStarted { name } => {
                self.apply_logs.push(format!("Hook: {} (started)", name));
            }
            ApplyProgress::HookCompleted { name, success } => {
                self.apply_logs.push(format!("Hook: {} ({})", name, if success { "OK" } else { "FAILED" }));
            }
            ApplyProgress::PackageInstall { name, success } => {
                self.apply_logs.push(format!("Package: {} ({})", name, if success { "OK" } else { "FAILED" }));
            }
            ApplyProgress::Completed { result } => {
                self.apply_progress.set_progress(1.0);
                self.apply_logs.push(format!("Completed: {}", if result.success { "SUCCESS" } else { "FAILED" }));
                self.apply_logs.push(format!("Duration: {}ms", result.duration_ms));
            }
            ApplyProgress::Error { message } => {
                self.apply_logs.push(format!("ERROR: {}", message));
            }
        }
    }

    async fn handle_logs_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        id: Uuid,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc => {
                *screen = Screen::ProfileDetail(id);
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_backup_list_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc => {
                *screen = Screen::ProfileList;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_backup_detail_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        id: Uuid,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Esc => {
                *screen = Screen::BackupList;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_modal_key(
        &mut self,
        screen: &mut Screen,
        state: &mut AppState,
        key: KeyEvent,
    ) -> anyhow::Result<()> {
        if let Some(modal) = &mut self.modal {
            match key.code {
                KeyCode::Left => modal.select_prev(),
                KeyCode::Right => modal.select_next(),
                KeyCode::Enter => {
                    if modal.selected == 0 {
                        // Confirm - execute callback
                        // In real implementation, would call the callback
                    }
                    self.modal = None;
                }
                KeyCode::Esc => {
                    self.modal = None;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn handle_form_input(&mut self, input: &mut FormInput, key: KeyEvent) {
        match key.code {
            KeyCode::Char(c) => input.handle_char(c),
            KeyCode::Backspace => input.handle_backspace(),
            KeyCode::Esc => input.set_focused(false),
            _ => {}
        }
    }

    fn show_confirm_modal(&mut self, title: &str, message: &str, on_confirm: impl FnOnce() + Send + 'static) {
        self.modal = Some(Modal {
            title: title.to_string(),
            message: message.to_string(),
            buttons: vec!["Yes".to_string(), "No".to_string()],
            selected: 1,
            on_confirm: Some(Box::new(on_confirm)),
        });
    }

    async fn refresh_profile_list(&mut self, state: &AppState) -> anyhow::Result<()> {
        let profiles = self.get_filtered_profiles(state).await;
        let items: Vec<ratatui::widgets::ListItem> = profiles
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let status_icon = match item.status {
                    crate::screens::ProfileItemStatus::Active => "● ",
                    crate::screens::ProfileItemStatus::Inactive => "○ ",
                    crate::screens::ProfileItemStatus::Outdated => "◐ ",
                };
                let source_short = item.short_source_display();
                let line = ratatui::text::Line::from(vec![
                    ratatui::text::Span::styled(format!("{}", status_icon), 
                        if item.status == crate::screens::ProfileItemStatus::Active { 
                            crate::theme::Theme::tokyo_night().success 
                        } else { 
                            crate::theme::Theme::tokyo_night().muted 
                        }),
                    ratatui::text::Span::styled(&item.profile.name, crate::theme::Theme::tokyo_night().base),
                    ratatui::text::Span::styled(format!(" ({})", source_short), crate::theme::Theme::tokyo_night().muted),
                ]);
                ratatui::widgets::ListItem::new(line)
            })
            .collect();
        
        self.profile_list = StyledList::new(items);
        Ok(())
    }

    async fn get_filtered_profiles(&self, state: &AppState) -> Vec<ProfileListItem> {
        let profiles = state.profile_manager.get_all().await;
        let active_id = state.profile_manager.get_active().await.map(|p| p.id);
        
        let mut items: Vec<ProfileListItem> = profiles
            .into_iter()
            .map(|p| ProfileListItem::from_profile(p, active_id))
            .collect();
        
        // Apply filter
        items.retain(|item| match self.profile_filter {
            ProfileFilter::All => true,
            ProfileFilter::Active => item.status == crate::screens::ProfileItemStatus::Active,
            ProfileFilter::Inactive => item.status == crate::screens::ProfileItemStatus::Inactive,
            ProfileFilter::Local => matches!(item.profile.source, dotterswapper_core::ProfileSource::Local { .. }),
            ProfileFilter::Git => matches!(item.profile.source, dotterswapper_core::ProfileSource::Git { .. }),
            ProfileFilter::Script => matches!(item.profile.source, dotterswapper_core::ProfileSource::Script { .. }),
            ProfileFilter::Archive => matches!(item.profile.source, dotterswapper_core::ProfileSource::Archive { .. }),
        });
        
        // Apply search
        if !self.profile_search.is_empty() {
            let search = self.profile_search.to_lowercase();
            items.retain(|item| {
                item.profile.name.to_lowercase().contains(&search) ||
                item.source_display().to_lowercase().contains(&search)
            });
        }
        
        items
    }

    fn reset_create_form(&mut self) {
        self.create_name = FormInput::new("Name".to_string(), "Enter profile name".to_string());
        self.create_step = CreateStep::Name;
    }

    async fn build_profile_from_form(&self) -> anyhow::Result<Profile> {
        let name = self.create_name.value.clone();
        let source_type = self.create_source_type.selected_value().copied().unwrap_or(ProfileSourceType::Local);
        
        let source = match source_type {
            ProfileSourceType::Local => {
                let path = shellexpand::tilde(&self.create_local_path.value).to_string();
                ProfileSource::Local { path: std::path::PathBuf::from(path) }
            }
            ProfileSourceType::Git => {
                ProfileSource::Git {
                    url: self.create_git_url.value.clone(),
                    branch: if self.create_git_branch.value.is_empty() { None } else { Some(self.create_git_branch.value.clone()) },
                    subdir: if self.create_git_subdir.value.is_empty() { None } else { Some(self.create_git_subdir.value.clone()) },
                }
            }
            ProfileSourceType::Script => {
                ProfileSource::Script {
                    url: self.create_script_url.value.clone(),
                    args: if self.create_script_args.value.is_empty() { None } else { Some(self.create_script_args.value.clone()) },
                }
            }
            ProfileSourceType::Archive => {
                ProfileSource::Archive {
                    url: self.create_archive_url.value.clone(),
                    strip_components: Some(1),
                }
            }
        };
        
        let profile = Profile::new(name, source);
        Ok(profile)
    }
}

// Re-export Modal for UI
pub use self::Modal;
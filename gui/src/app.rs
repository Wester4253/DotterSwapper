//! Main GUI application logic

use std::sync::Arc;
use std::collections::HashMap;
use eframe::egui;
use egui::{Color32, RichText, Ui, Vec2, ScrollArea, Frame, Stroke, Rounding};
use poll_promise::Promise;
use uuid::Uuid;
use tokio::sync::mpsc;

use dotterswapper_core::{AppState, ApplyProgress, Profile, ProfileSource, ProfileConfig, PackageList, Hook, BackupInfo};

use crate::theme::Theme;
use crate::widgets::{profile_card, sidebar_button, icon_button, tagged_text, progress_bar};
use crate::screens::{Screen, ProfileDetailScreen, CreateProfileScreen, ImportScreen, SettingsScreen, ApplyProgressScreen, BackupScreen};
use crate::dialogs::{show_confirm_dialog, show_error_dialog, show_info_dialog};

pub struct DotterSwapperApp {
    state: Arc<AppState>,
    theme: Theme,
    current_screen: Screen,
    selected_profile: Option<Uuid>,
    search_query: String,
    filter: ProfileFilter,
    sort_by: SortBy,
    sort_ascending: bool,
    
    // Profile detail
    profile_detail: Option<ProfileDetailScreen>,
    
    // Create profile
    create_screen: Option<CreateProfileScreen>,
    
    // Import
    import_screen: Option<ImportScreen>,
    
    // Settings
    settings_screen: Option<SettingsScreen>,
    
    // Apply progress
    apply_progress: Option<ApplyProgressScreen>,
    apply_receiver: Option<mpsc::UnboundedReceiver<ApplyProgress>>,
    apply_task: Option<Promise<anyhow::Result<dotterswapper_core::ApplyResult>>>,
    
    // Backups
    backup_screen: Option<BackupScreen>,
    
    // Dialogs
    confirm_dialog: Option<ConfirmDialog>,
    error_dialog: Option<String>,
    info_dialog: Option<String>,
    
    // Notifications
    notifications: Vec<Notification>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProfileFilter {
    All,
    Active,
    Inactive,
    Local,
    Git,
    Script,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Name,
    Created,
    Updated,
    LastApplied,
    Source,
}

struct ConfirmDialog {
    title: String,
    message: String,
    on_confirm: Box<dyn FnOnce(&mut DotterSwapperApp) + Send>,
}

struct Notification {
    message: String,
    kind: NotificationKind,
    timestamp: std::time::Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotificationKind {
    Info,
    Success,
    Warning,
    Error,
}

impl DotterSwapperApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: Arc<AppState>) -> Self {
        let config = futures::executor::block_on(state.config_manager.get());
        let theme = Theme::from_config(&config.theme.colors);
        
        Self {
            state,
            theme,
            current_screen: Screen::ProfileList,
            selected_profile: None,
            search_query: String::new(),
            filter: ProfileFilter::All,
            sort_by: SortBy::Name,
            sort_ascending: true,
            profile_detail: None,
            create_screen: None,
            import_screen: None,
            settings_screen: None,
            apply_progress: None,
            apply_receiver: None,
            apply_task: None,
            backup_screen: None,
            confirm_dialog: None,
            error_dialog: None,
            info_dialog: None,
            notifications: Vec::new(),
        }
    }

    fn add_notification(&mut self, message: String, kind: NotificationKind) {
        self.notifications.push(Notification {
            message,
            kind,
            timestamp: std::time::Instant::now(),
        });
        
        // Keep only last 10 notifications
        if self.notifications.len() > 10 {
            self.notifications.drain(0..self.notifications.len() - 10);
        }
    }

    fn get_filtered_sorted_profiles(&self) -> Vec<Profile> {
        let mut profiles = futures::executor::block_on(self.state.profile_manager.get_all());
        let active_id = futures::executor::block_on(self.state.profile_manager.get_active()).map(|p| p.id);
        
        // Filter
        profiles.retain(|p| {
            let matches_search = self.search_query.is_empty() || 
                p.name.to_lowercase().contains(&self.search_query.to_lowercase()) ||
                p.source_display().to_lowercase().contains(&self.search_query.to_lowercase());
            
            let matches_filter = match self.filter {
                ProfileFilter::All => true,
                ProfileFilter::Active => p.is_active,
                ProfileFilter::Inactive => !p.is_active,
                ProfileFilter::Local => matches!(p.source, ProfileSource::Local { .. }),
                ProfileFilter::Git => matches!(p.source, ProfileSource::Git { .. }),
                ProfileFilter::Script => matches!(p.source, ProfileSource::Script { .. }),
                ProfileFilter::Archive => matches!(p.source, ProfileSource::Archive { .. }),
            };
            
            matches_search && matches_filter
        });
        
        // Sort
        profiles.sort_by(|a, b| {
            let ord = match self.sort_by {
                SortBy::Name => a.name.cmp(&b.name),
                SortBy::Created => a.created_at.cmp(&b.created_at),
                SortBy::Updated => a.updated_at.cmp(&b.updated_at),
                SortBy::LastApplied => a.last_applied.unwrap_or_default().cmp(&b.last_applied.unwrap_or_default()),
                SortBy::Source => a.source_display().cmp(&b.source_display()),
            };
            if self.sort_ascending { ord } else { ord.reverse() }
        });
        
        profiles
    }
}

impl eframe::App for DotterSwapperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Process apply progress
        self.process_apply_progress();
        
        // Handle dialogs
        self.handle_dialogs(ctx);
        
        // Top panel
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            self.render_top_bar(ui);
        });
        
        // Side panel
        egui::SidePanel::left("side_panel")
            .min_width(200.0)
            .max_width(300.0)
            .show(ctx, |ui| {
                self.render_sidebar(ui);
            });
        
        // Central panel
        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_main_content(ui);
        });
        
        // Bottom panel for notifications
        if !self.notifications.is_empty() {
            egui::TopBottomPanel::bottom("notifications").show(ctx, |ui| {
                self.render_notifications(ui);
            });
        }
        
        // Request repaint for animations
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

impl DotterSwapperApp {
    fn render_top_bar(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            // Title
            ui.label(RichText::new("DotterSwapper").size(20.0).strong().color(self.theme.primary));
            ui.add_space(16.0);
            
            // Search
            ui.add(egui::TextEdit::singleline(&mut self.search_query)
                .hint_text("Search profiles...")
                .desired_width(250.0)
                .font(egui::FontId::proportional(14.0)));
            
            ui.add_space(16.0);
            
            // Filter
            egui::ComboBox::from_label("")
                .selected_text(match self.filter {
                    ProfileFilter::All => "All",
                    ProfileFilter::Active => "Active",
                    ProfileFilter::Inactive => "Inactive",
                    ProfileFilter::Local => "Local",
                    ProfileFilter::Git => "Git",
                    ProfileFilter::Script => "Script",
                    ProfileFilter::Archive => "Archive",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filter, ProfileFilter::All, "All");
                    ui.selectable_value(&mut self.filter, ProfileFilter::Active, "Active");
                    ui.selectable_value(&mut self.filter, ProfileFilter::Inactive, "Inactive");
                    ui.separator();
                    ui.selectable_value(&mut self.filter, ProfileFilter::Local, "Local");
                    ui.selectable_value(&mut self.filter, ProfileFilter::Git, "Git");
                    ui.selectable_value(&mut self.filter, ProfileFilter::Script, "Script");
                    ui.selectable_value(&mut self.filter, ProfileFilter::Archive, "Archive");
                });
            
            ui.add_space(8.0);
            
            // Sort
            egui::ComboBox::from_label("")
                .selected_text(match self.sort_by {
                    SortBy::Name => "Name",
                    SortBy::Created => "Created",
                    SortBy::Updated => "Updated",
                    SortBy::LastApplied => "Last Applied",
                    SortBy::Source => "Source",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.sort_by, SortBy::Name, "Name");
                    ui.selectable_value(&mut self.sort_by, SortBy::Created, "Created");
                    ui.selectable_value(&mut self.sort_by, SortBy::Updated, "Updated");
                    ui.selectable_value(&mut self.sort_by, SortBy::LastApplied, "Last Applied");
                    ui.selectable_value(&mut self.sort_by, SortBy::Source, "Source");
                });
            
            ui.add_space(8.0);
            
            // Sort direction
            if ui.button(if self.sort_ascending { "↑" } else { "↓" }).clicked() {
                self.sort_ascending = !self.sort_ascending;
            }
            
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Theme selector
                egui::ComboBox::from_label("")
                    .selected_text(self.theme.name())
                    .show_ui(ui, |ui| {
                        for (id, name) in Theme::available() {
                            ui.selectable_value(&mut self.theme, Theme::from_id(id), name);
                        }
                    });
                
                ui.add_space(8.0);
                
                // Settings button
                if icon_button(ui, "⚙", "Settings").clicked() {
                    self.current_screen = Screen::Settings;
                    self.settings_screen = Some(SettingsScreen::new());
                }
            });
        });
        ui.add_space(8.0);
    }

    fn render_sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(8.0);
        
        // New profile button
        if sidebar_button(ui, "➕  New Profile", matches!(self.current_screen, Screen::CreateProfile)).clicked() {
            self.current_screen = Screen::CreateProfile;
            self.create_screen = Some(CreateProfileScreen::new());
        }
        
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        
        // Import button
        if sidebar_button(ui, "📥  Import", matches!(self.current_screen, Screen::Import)).clicked() {
            self.current_screen = Screen::Import;
            self.import_screen = Some(ImportScreen::new());
        }
        
        // Backups button
        if sidebar_button(ui, "💾  Backups", matches!(self.current_screen, Screen::Backups)).clicked() {
            self.current_screen = Screen::Backups;
            self.backup_screen = Some(BackupScreen::new());
        }
        
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);
        
        // Profile list
        ui.label(RichText::new("Profiles").strong().size(14.0));
        ui.add_space(4.0);
        
        ScrollArea::vertical().show(ui, |ui| {
            let profiles = self.get_filtered_sorted_profiles();
            
            for profile in profiles {
                let is_selected = self.selected_profile == Some(profile.id);
                let is_active = profile.is_active;
                
                if profile_card(ui, &profile, is_selected, is_active, &self.theme).clicked() {
                    self.selected_profile = Some(profile.id);
                    self.current_screen = Screen::ProfileDetail(profile.id);
                    self.profile_detail = Some(ProfileDetailScreen::new(profile.clone()));
                }
            }
            
            if profiles.is_empty() {
                ui.add_space(16.0);
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new("No profiles found").color(self.theme.muted));
                    ui.add_space(8.0);
                    ui.label(RichText::new("Click 'New Profile' to get started").color(self.theme.muted).size(12.0));
                });
            }
        });
    }

    fn render_main_content(&mut self, ui: &mut Ui) {
        match &self.current_screen {
            Screen::ProfileList => self.render_welcome(ui),
            Screen::ProfileDetail(id) => {
                if let Some(detail) = &mut self.profile_detail {
                    detail.render(ui, &self.theme, &self.state, *id, self);
                }
            }
            Screen::CreateProfile => {
                if let Some(create) = &mut self.create_screen {
                    create.render(ui, &self.theme, self);
                }
            }
            Screen::Import => {
                if let Some(import) = &mut self.import_screen {
                    import.render(ui, &self.theme, self);
                }
            }
            Screen::Settings => {
                if let Some(settings) = &mut self.settings_screen {
                    settings.render(ui, &self.theme, self);
                }
            }
            Screen::ApplyProgress => {
                if let Some(progress) = &mut self.apply_progress {
                    progress.render(ui, &self.theme);
                }
            }
            Screen::Backups => {
                if let Some(backup) = &mut self.backup_screen {
                    backup.render(ui, &self.theme, &self.state);
                }
            }
            Screen::ExportProfile(id) => {
                self.render_export_dialog(ui, *id);
            }
            Screen::ApplyConfirm(id) => {
                self.render_apply_confirm(ui, *id);
            }
            Screen::ProfileEdit(id) => {
                self.render_edit_profile(ui, *id);
            }
            Screen::Logs(id) => {
                self.render_logs(ui, *id);
            }
            Screen::BackupDetail(id) => {
                self.render_backup_detail(ui, *id);
            }
            Screen::Help => {
                self.render_help(ui);
            }
        }
    }

    fn render_welcome(&self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(RichText::new("DotterSwapper").size(36.0).strong().color(self.theme.primary));
            ui.add_space(8.0);
            ui.label(RichText::new("Manage your dotfiles with ease").size(18.0).color(self.theme.muted));
            ui.add_space(32.0);
            
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("➕  Create Profile").size(16.0)).min_size(Vec2::new(180.0, 44.0))).clicked() {
                    // This would need mutable access - handled in sidebar
                }
                ui.add_space(16.0);
                if ui.add(egui::Button::new(RichText::new("📥  Import Profile").size(16.0)).min_size(Vec2::new(180.0, 44.0))).clicked() {
                    // Handled in sidebar
                }
            });
            
            ui.add_space(32.0);
            ui.separator();
            ui.add_space(16.0);
            
            // Quick stats
            let profiles = futures::executor::block_on(self.state.profile_manager.get_all());
            let active = futures::executor::block_on(self.state.profile_manager.get_active());
            
            ui.horizontal(|ui| {
                ui.add_space(80.0);
                self.render_stat_card(ui, "Total Profiles", profiles.len().to_string(), "📦");
                ui.add_space(16.0);
                self.render_stat_card(ui, "Active Profile", active.map(|p| p.name).unwrap_or_else(|| "None".to_string()), "✨");
                ui.add_space(16.0);
                let backups = futures::executor::block_on(async {
                    // Would need to load backups
                    0
                });
                self.render_stat_card(ui, "Backups", backups.to_string(), "💾");
                ui.add_space(80.0);
            });
        });
    }

    fn render_stat_card(&self, ui: &mut Ui, label: &str, value: &str, icon: &str) {
        Frame::none()
            .fill(self.theme.surface)
            .stroke(Stroke::new(1.0, self.theme.border))
            .rounding(Rounding::same(12.0))
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(icon).size(24.0));
                    ui.add_space(4.0);
                    ui.label(RichText::new(value).size(20.0).strong().color(self.theme.primary));
                    ui.add_space(2.0);
                    ui.label(RichText::new(label).size(12.0).color(self.theme.muted));
                });
            });
    }

    fn process_apply_progress(&mut self) {
        if let Some(rx) = &mut self.apply_receiver {
            while let Ok(progress) = rx.try_recv() {
                if let Some(apply_progress) = &mut self.apply_progress {
                    apply_progress.handle_progress(progress);
                }
            }
        }
        
        if let Some(task) = &mut self.apply_task {
            if let Some(result) = task.ready() {
                match result {
                    Ok(apply_result) => {
                        if let Some(progress) = &mut self.apply_progress {
                            progress.complete(apply_result);
                        }
                        self.add_notification(
                            format!("Profile applied: {}", if apply_result.success { "Success" } else { "Failed" }),
                            if apply_result.success { NotificationKind::Success } else { NotificationKind::Error }
                        );
                    }
                    Err(e) => {
                        self.add_notification(format!("Apply failed: {}", e), NotificationKind::Error);
                    }
                }
                self.apply_task = None;
                self.apply_receiver = None;
            }
        }
    }

    fn handle_dialogs(&mut self, ctx: &egui::Context) {
        // Confirm dialog
        if let Some(dialog) = self.confirm_dialog.take() {
            show_confirm_dialog(ctx, &dialog.title, &dialog.message, |confirmed| {
                if confirmed {
                    (dialog.on_confirm)(self);
                }
            });
        }
        
        // Error dialog
        if let Some(error) = self.error_dialog.take() {
            show_error_dialog(ctx, &error);
        }
        
        // Info dialog
        if let Some(info) = self.info_dialog.take() {
            show_info_dialog(ctx, &info);
        }
    }

    fn render_notifications(&mut self, ui: &mut Ui) {
        let now = std::time::Instant::now();
        self.notifications.retain(|n| now.duration_since(n.timestamp) < Duration::from_secs(5));
        
        for notification in &self.notifications {
            let color = match notification.kind {
                NotificationKind::Info => self.theme.primary,
                NotificationKind::Success => self.theme.success,
                NotificationKind::Warning => self.theme.warning,
                NotificationKind::Error => self.theme.error,
            };
            
            Frame::none()
                .fill(color.gamma_multiply(0.15))
                .stroke(Stroke::new(1.0, color))
                .rounding(Rounding::same(8.0))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(match notification.kind {
                            NotificationKind::Info => "ℹ",
                            NotificationKind::Success => "✓",
                            NotificationKind::Warning => "⚠",
                            NotificationKind::Error => "✕",
                        }).color(color).size(16.0));
                        ui.add_space(8.0);
                        ui.label(RichText::new(&notification.message).color(self.theme.fg));
                    });
                });
            ui.add_space(4.0);
        }
    }

    fn render_export_dialog(&mut self, ui: &mut Ui, id: Uuid) {
        // Modal-like export dialog
    }

    fn render_apply_confirm(&mut self, ui: &mut Ui, id: Uuid) {
        // Modal-like apply confirm dialog
    }

    fn render_edit_profile(&mut self, ui: &mut Ui, id: Uuid) {
        // Edit profile screen
    }

    fn render_logs(&mut self, ui: &mut Ui, id: Uuid) {
        // Logs screen
    }

    fn render_backup_detail(&mut self, ui: &mut Ui, id: Uuid) {
        // Backup detail screen
    }

    fn render_help(&self, ui: &mut Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(16.0);
            ui.label(RichText::new("DotterSwapper Help").size(24.0).strong().color(self.theme.primary));
            ui.add_space(16.0);
            
            self.render_help_section(ui, "Keyboard Shortcuts", vec![
                ("Ctrl+N", "New Profile"),
                ("Ctrl+I", "Import Profile"),
                ("Ctrl+E", "Export Profile"),
                ("Ctrl+S", "Settings"),
                ("Ctrl+Q", "Quit"),
                ("/", "Search"),
                ("Escape", "Go Back"),
                ("Enter", "Select/Apply"),
            ]);
            
            self.render_help_section(ui, "Profile Sources", vec![
                ("Local", "Import from a local directory on your system"),
                ("Git", "Clone from a Git repository (GitHub, GitLab, etc.)"),
                ("Script", "Run a curl | bash install script"),
                ("Archive", "Download and extract a tar.gz or zip archive"),
            ]);
            
            self.render_help_section(ui, "Features", vec![
                ("Symlinks & Copies", "Flexible file deployment with symlinks or copies"),
                ("Hooks", "Pre and post-apply scripts for custom setup"),
                ("Packages", "Auto-install pacman, AUR, cargo, npm, pip, flatpak packages"),
                ("Backups", "Automatic backups with one-click restore"),
                ("Themes", "Tokyo Night, Catppuccin, Dracula, Nord, Everforest"),
            ]);
        });
    }

    fn render_help_section(&self, ui: &mut Ui, title: &str, items: Vec<(&str, &str)>) {
        ui.label(RichText::new(title).size(16.0).strong().color(self.theme.secondary));
        ui.add_space(8.0);
        for (key, desc) in items {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new(key).size(13.0).color(self.theme.accent).monospace());
                ui.add_space(12.0);
                ui.label(RichText::new(desc).size(13.0).color(self.theme.fg));
            });
            ui.add_space(4.0);
        }
        ui.add_space(16.0);
    }
}
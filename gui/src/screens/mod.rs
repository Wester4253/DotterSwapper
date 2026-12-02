//! GUI Screens

use egui::{Ui, Color32, RichText, Vec2, ScrollArea, Frame, Stroke, Rounding, Layout, Align};
use egui::widgets::{Button, TextEdit, ComboBox, Checkbox, ProgressBar as EguiProgressBar};
use uuid::Uuid;
use std::path::PathBuf;

use crate::theme::Theme;
use crate::widgets::{card, section_header, form_field, action_buttons, source_display, config_summary, tagged_text};
use dotterswapper_core::{Profile, ProfileSource, ProfileConfig, PackageList, Hook, ApplyProgress, ApplyResult, BackupInfo};
use crate::app::DotterSwapperApp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    ProfileList,
    ProfileDetail(Uuid),
    CreateProfile,
    EditProfile(Uuid),
    Import,
    ExportProfile(Uuid),
    Settings,
    ApplyProgress,
    ApplyConfirm(Uuid),
    Backups,
    BackupDetail(Uuid),
    Logs(Uuid),
    Help,
}

/// Profile detail screen
pub struct ProfileDetailScreen {
    profile: Profile,
    show_logs: bool,
}

impl ProfileDetailScreen {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            show_logs: false,
        }
    }
    
    pub fn render(&mut self, ui: &mut Ui, theme: &Theme, app_state: &crate::app::AppState, id: Uuid, app: &mut DotterSwapperApp) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(16.0);
            
            // Header
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&self.profile.name).size(28.0).strong().color(theme.fg));
                        ui.add_space(12.0);
                        if self.profile.is_active {
                            tagged_text(ui, "ACTIVE", theme.success, theme);
                        } else {
                            tagged_text(ui, "INACTIVE", theme.muted, theme);
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(self.profile.source_display()).size(13.0).color(theme.muted));
                });
                
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Action buttons
                    if !self.profile.is_active {
                        if ui.add(Button::new(RichText::new("▶ Apply").size(14.0))
                            .fill(theme.primary)
                            .min_size(Vec2::new(100.0, 36.0))).clicked() {
                            app.current_screen = Screen::ApplyConfirm(id);
                        }
                    } else {
                        ui.add(Button::new(RichText::new("✓ Active").size(14.0))
                            .fill(theme.success)
                            .min_size(Vec2::new(100.0, 36.0)));
                    }
                    ui.add_space(8.0);
                    
                    if ui.add(Button::new(RichText::new("✏ Edit").size(14.0))
                        .stroke(Stroke::new(1.0, theme.primary))
                        .min_size(Vec2::new(100.0, 36.0))).clicked() {
                        app.current_screen = Screen::EditProfile(id);
                    }
                    ui.add_space(8.0);
                    
                    if ui.add(Button::new(RichText::new("📤 Export").size(14.0))
                        .stroke(Stroke::new(1.0, theme.secondary))
                        .min_size(Vec2::new(100.0, 36.0))).clicked() {
                        app.current_screen = Screen::ExportProfile(id);
                    }
                    ui.add_space(8.0);
                    
                    if ui.add(Button::new(RichText::new("🗑 Delete").size(14.0))
                        .stroke(Stroke::new(1.0, theme.error))
                        .min_size(Vec2::new(100.0, 36.0))).clicked() {
                        app.confirm_dialog = Some(crate::app::ConfirmDialog {
                            title: "Delete Profile".to_string(),
                            message: format!("Are you sure you want to delete '{}'?", self.profile.name),
                            on_confirm: Box::new(move |app| {
                                let _ = futures::executor::block_on(app.state.profile_manager.delete(id));
                                app.current_screen = Screen::ProfileList;
                                app.add_notification("Profile deleted".to_string(), crate::app::NotificationKind::Success);
                            }),
                        });
                    }
                });
            });
            
            ui.add_space(16.0);
            
            // Source info
            source_display(ui, &self.profile.source, theme);
            
            ui.add_space(16.0);
            
            // Description
            if let Some(desc) = &self.profile.description {
                card(ui, theme, |ui| {
                    section_header(ui, "Description", theme);
                    ui.label(RichText::new(desc).size(13.0).color(theme.fg));
                });
                ui.add_space(16.0);
            }
            
            // Config summary
            config_summary(ui, &self.profile.config, theme);
            
            ui.add_space(16.0);
            
            // Metadata
            if !self.profile.metadata.tags.is_empty() || self.profile.metadata.author.is_some() || self.profile.metadata.version.is_some() {
                card(ui, theme, |ui| {
                    section_header(ui, "Metadata", theme);
                    egui::Grid::new("metadata_grid")
                        .num_columns(2)
                        .spacing([16.0, 8.0])
                        .show(ui, |ui| {
                            if let Some(author) = &self.profile.metadata.author {
                                ui.label(RichText::new("Author").color(theme.muted));
                                ui.label(RichText::new(author).color(theme.fg));
                                ui.end_row();
                            }
                            if let Some(version) = &self.profile.metadata.version {
                                ui.label(RichText::new("Version").color(theme.muted));
                                ui.label(RichText::new(version).color(theme.fg));
                                ui.end_row();
                            }
                            if !self.profile.metadata.tags.is_empty() {
                                ui.label(RichText::new("Tags").color(theme.muted));
                                ui.horizontal(|ui| {
                                    for tag in &self.profile.metadata.tags {
                                        tagged_text(ui, tag, theme.accent, theme);
                                        ui.add_space(4.0);
                                    }
                                });
                                ui.end_row();
                            }
                            ui.label(RichText::new("Created").color(theme.muted));
                            ui.label(RichText::new(self.profile.created_at.format("%Y-%m-%d %H:%M").to_string()).color(theme.fg));
                            ui.end_row();
                            ui.label(RichText::new("Updated").color(theme.muted));
                            ui.label(RichText::new(self.profile.updated_at.format("%Y-%m-%d %H:%M").to_string()).color(theme.fg));
                            ui.end_row();
                            if let Some(applied) = self.profile.last_applied {
                                ui.label(RichText::new("Last Applied").color(theme.muted));
                                ui.label(RichText::new(applied.format("%Y-%m-%d %H:%M").to_string()).color(theme.fg));
                                ui.end_row();
                            }
                        });
                });
            }
        });
    }
}

/// Create profile screen
pub struct CreateProfileScreen {
    step: CreateStep,
    name: String,
    source_type: SourceType,
    git_url: String,
    git_branch: String,
    git_subdir: String,
    script_url: String,
    script_args: String,
    archive_url: String,
    local_path: String,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CreateStep {
    Name,
    SourceType,
    SourceDetails,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceType {
    Local,
    Git,
    Script,
    Archive,
}

impl CreateProfileScreen {
    pub fn new() -> Self {
        Self {
            step: CreateStep::Name,
            name: String::new(),
            source_type: SourceType::Local,
            git_url: String::new(),
            git_branch: "main".to_string(),
            git_subdir: String::new(),
            script_url: String::new(),
            script_args: String::new(),
            archive_url: String::new(),
            local_path: String::new(),
            error: None,
        }
    }
    
    pub fn render(&mut self, ui: &mut Ui, theme: &Theme, app: &mut DotterSwapperApp) {
        ui.vertical_centered(|ui| {
            ui.add_space(32.0);
            
            // Progress indicator
            ui.horizontal(|ui| {
                let steps = ["Name", "Source", "Details", "Confirm"];
                for (i, step) in steps.iter().enumerate() {
                    let is_current = match (self.step, i) {
                        (CreateStep::Name, 0) => true,
                        (CreateStep::SourceType, 1) => true,
                        (CreateStep::SourceDetails, 2) => true,
                        (CreateStep::Confirm, 3) => true,
                        _ => false,
                    };
                    let is_completed = match (self.step, i) {
                        (CreateStep::SourceType | CreateStep::SourceDetails | CreateStep::Confirm, 0) => true,
                        (CreateStep::SourceDetails | CreateStep::Confirm, 1) => true,
                        (CreateStep::Confirm, 2) => true,
                        _ => false,
                    };
                    
                    let color = if is_current { theme.primary } else if is_completed { theme.success } else { theme.muted };
                    ui.label(RichText::new(*step).size(13.0).color(color).strong());
                    if i < steps.len() - 1 {
                        ui.add_space(8.0);
                        ui.label(RichText::new("→").color(theme.muted));
                        ui.add_space(8.0);
                    }
                }
            });
            
            ui.add_space(24.0);
            
            // Form card
            Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0, theme.border))
                .rounding(Rounding::same(12.0))
                .inner_margin(24.0)
                .show(ui, |ui| {
                    ui.set_max_width(500.0);
                    
                    match self.step {
                        CreateStep::Name => self.render_name_step(ui, theme),
                        CreateStep::SourceType => self.render_source_type_step(ui, theme),
                        CreateStep::SourceDetails => self.render_source_details_step(ui, theme),
                        CreateStep::Confirm => self.render_confirm_step(ui, theme, app),
                    }
                });
        });
    }
    
    fn render_name_step(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.label(RichText::new("Profile Name").size(18.0).strong().color(theme.fg));
        ui.add_space(8.0);
        ui.label(RichText::new("Give your profile a descriptive name").size(13.0).color(theme.muted));
        ui.add_space(16.0);
        
        form_field(ui, "Name", theme, |ui| {
            let response = ui.add(TextEdit::singleline(&mut self.name)
                .hint_text("e.g., My Dotfiles")
                .desired_width(f32::INFINITY)
                .font(egui::FontId::proportional(14.0)));
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if !self.name.trim().is_empty() {
                    self.step = CreateStep::SourceType;
                }
            }
        });
        
        if let Some(err) = &self.error {
            ui.add_space(8.0);
            ui.label(RichText::new(err).color(theme.error).size(12.0));
        }
        
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(RichText::new("Next").size(14.0))
                    .fill(theme.primary)
                    .min_size(Vec2::new(100.0, 36.0))).clicked() {
                    if self.name.trim().is_empty() {
                        self.error = Some("Please enter a name".to_string());
                    } else {
                        self.error = None;
                        self.step = CreateStep::SourceType;
                    }
                }
            });
        });
    }
    
    fn render_source_type_step(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.label(RichText::new("Source Type").size(18.0).strong().color(theme.fg));
        ui.add_space(8.0);
        ui.label(RichText::new("Where are your dotfiles located?").size(13.0).color(theme.muted));
        ui.add_space(16.0);
        
        let sources = [
            (SourceType::Local, "📁 Local Directory", "Import from a folder on your computer"),
            (SourceType::Git, "🌿 Git Repository", "Clone from GitHub, GitLab, etc."),
            (SourceType::Script, "📜 Install Script", "Run a curl | bash script"),
            (SourceType::Archive, "📦 Archive", "Download and extract tar.gz/zip"),
        ];
        
        for (stype, title, desc) in sources {
            let selected = self.source_type == stype;
            let response = Frame::none()
                .fill(if selected { theme.primary.gamma_multiply(0.15) } else { theme.surface_variant })
                .stroke(Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { theme.primary } else { theme.border }))
                .rounding(Rounding::same(8.0))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(title).size(14.0).strong().color(if selected { theme.primary } else { theme.fg }));
                            ui.label(RichText::new(desc).size(12.0).color(theme.muted));
                        });
                    });
                }).response;
            
            if response.clicked() {
                self.source_type = stype;
            }
            ui.add_space(8.0);
        }
        
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.add(Button::new(RichText::new("Back").size(14.0))
                .stroke(Stroke::new(1.0, theme.border))
                .min_size(Vec2::new(100.0, 36.0))).clicked() {
                self.step = CreateStep::Name;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(RichText::new("Next").size(14.0))
                    .fill(theme.primary)
                    .min_size(Vec2::new(100.0, 36.0))).clicked() {
                    self.step = CreateStep::SourceDetails;
                }
            });
        });
    }
    
    fn render_source_details_step(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.label(RichText::new(match self.source_type {
            SourceType::Local => "Local Directory",
            SourceType::Git => "Git Repository",
            SourceType::Script => "Install Script",
            SourceType::Archive => "Archive",
        }).size(18.0).strong().color(theme.fg));
        ui.add_space(16.0);
        
        match self.source_type {
            SourceType::Local => {
                form_field(ui, "Path", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.local_path)
                        .hint_text("~/dotfiles")
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(14.0)));
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Use ~ for home directory").size(11.0).color(theme.muted));
            }
            SourceType::Git => {
                form_field(ui, "Repository URL", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.git_url)
                        .hint_text("https://github.com/user/dotfiles")
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(14.0)));
                });
                form_field(ui, "Branch", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.git_branch)
                        .hint_text("main")
                        .desired_width(200.0)
                        .font(egui::FontId::proportional(14.0)));
                });
                form_field(ui, "Subdirectory (optional)", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.git_subdir)
                        .hint_text("config")
                        .desired_width(200.0)
                        .font(egui::FontId::proportional(14.0)));
                });
            }
            SourceType::Script => {
                form_field(ui, "Script URL", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.script_url)
                        .hint_text("https://example.com/install.sh")
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(14.0)));
                });
                form_field(ui, "Arguments (optional)", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.script_args)
                        .hint_text("--option value")
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(14.0)));
                });
            }
            SourceType::Archive => {
                form_field(ui, "Archive URL", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.archive_url)
                        .hint_text("https://example.com/dotfiles.tar.gz")
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(14.0)));
                });
            }
        }
        
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.add(Button::new(RichText::new("Back").size(14.0))
                .stroke(Stroke::new(1.0, theme.border))
                .min_size(Vec2::new(100.0, 36.0))).clicked() {
                self.step = CreateStep::SourceType;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(RichText::new("Next").size(14.0))
                    .fill(theme.primary)
                    .min_size(Vec2::new(100.0, 36.0))).clicked() {
                    self.step = CreateStep::Confirm;
                }
            });
        });
    }
    
    fn render_confirm_step(&mut self, ui: &mut Ui, theme: &Theme, app: &mut DotterSwapperApp) {
        ui.label(RichText::new("Confirm").size(18.0).strong().color(theme.fg));
        ui.add_space(8.0);
        ui.label(RichText::new("Review your profile configuration").size(13.0).color(theme.muted));
        ui.add_space(16.0);
        
        card(ui, theme, |ui| {
            egui::Grid::new("confirm_grid")
                .num_columns(2)
                .spacing([16.0, 12.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Name").color(theme.muted));
                    ui.label(RichText::new(&self.name).color(theme.fg).strong());
                    ui.end_row();
                    
                    ui.label(RichText::new("Source").color(theme.muted));
                    let source_desc = match self.source_type {
                        SourceType::Local => format!("Local: {}", self.local_path),
                        SourceType::Git => format!("Git: {} @ {}", self.git_url, self.git_branch),
                        SourceType::Script => format!("Script: {}", self.script_url),
                        SourceType::Archive => format!("Archive: {}", self.archive_url),
                    };
                    ui.label(RichText::new(source_desc).color(theme.fg));
                    ui.end_row();
                });
        });
        
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if ui.add(Button::new(RichText::new("Back").size(14.0))
                .stroke(Stroke::new(1.0, theme.border))
                .min_size(Vec2::new(100.0, 36.0))).clicked() {
                self.step = CreateStep::SourceDetails;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(RichText::new("Create Profile").size(14.0))
                    .fill(theme.success)
                    .min_size(Vec2::new(140.0, 36.0))).clicked() {
                    self.create_profile(app);
                }
            });
        });
    }
    
    fn create_profile(&mut self, app: &mut DotterSwapperApp) {
        let source = match self.source_type {
            SourceType::Local => ProfileSource::Local { path: PathBuf::from(shellexpand::tilde(&self.local_path).to_string()) },
            SourceType::Git => ProfileSource::Git {
                url: self.git_url.clone(),
                branch: if self.git_branch.is_empty() { None } else { Some(self.git_branch.clone()) },
                subdir: if self.git_subdir.is_empty() { None } else { Some(self.git_subdir.clone()) },
            },
            SourceType::Script => ProfileSource::Script {
                url: self.script_url.clone(),
                args: if self.script_args.is_empty() { None } else { Some(self.script_args.clone()) },
            },
            SourceType::Archive => ProfileSource::Archive {
                url: self.archive_url.clone(),
                strip_components: Some(1),
            },
        };
        
        let profile = Profile::new(self.name.trim().to_string(), source);
        
        match futures::executor::block_on(app.state.profile_manager.create(profile)) {
            Ok(created) => {
                app.add_notification(format!("Created profile '{}'", created.name), crate::app::NotificationKind::Success);
                app.current_screen = Screen::ProfileDetail(created.id);
                app.profile_detail = Some(ProfileDetailScreen::new(created));
            }
            Err(e) => {
                self.error = Some(e.to_string());
                self.step = CreateStep::Confirm;
            }
        }
    }
}

/// Import screen
pub struct ImportScreen {
    path: String,
    error: Option<String>,
}

impl ImportScreen {
    pub fn new() -> Self {
        Self {
            path: String::new(),
            error: None,
        }
    }
    
    pub fn render(&mut self, ui: &mut Ui, theme: &Theme, app: &mut DotterSwapperApp) {
        ui.vertical_centered(|ui| {
            ui.add_space(32.0);
            
            Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0, theme.border))
                .rounding(Rounding::same(12.0))
                .inner_margin(24.0)
                .show(ui, |ui| {
                    ui.set_max_width(500.0);
                    
                    ui.label(RichText::new("Import Profile").size(20.0).strong().color(theme.fg));
                    ui.add_space(8.0);
                    ui.label(RichText::new("Select a dotfiles directory or profile.toml file").size(13.0).color(theme.muted));
                    ui.add_space(16.0);
                    
                    form_field(ui, "Path", theme, |ui| {
                        ui.horizontal(|ui| {
                            let response = ui.add(TextEdit::singleline(&mut self.path)
                                .hint_text("~/dotfiles or ~/dotfiles/profile.toml")
                                .desired_width(f32::INFINITY)
                                .font(egui::FontId::proportional(14.0)));
                            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                self.import(app);
                            }
                        });
                    });
                    
                    ui.add_space(8.0);
                    
                    if ui.add(Button::new(RichText::new("📂 Browse").size(13.0))
                        .stroke(Stroke::new(1.0, theme.border))
                        .min_size(Vec2::new(100.0, 32.0))).clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.path = path.display().to_string();
                        }
                    }
                    
                    if let Some(err) = &self.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(err).color(theme.error).size(12.0));
                    }
                    
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(Button::new(RichText::new("Import").size(14.0))
                                .fill(theme.primary)
                                .min_size(Vec2::new(100.0, 36.0))).clicked() {
                                self.import(app);
                            }
                        });
                    });
                });
        });
    }
    
    fn import(&mut self, app: &mut DotterSwapperApp) {
        let path = PathBuf::from(shellexpand::tilde(&self.path).to_string());
        
        match futures::executor::block_on(app.state.profile_manager.import_profile(&path)) {
            Ok(profile) => {
                app.add_notification(format!("Imported '{}'", profile.name), crate::app::NotificationKind::Success);
                app.current_screen = Screen::ProfileDetail(profile.id);
                app.profile_detail = Some(ProfileDetailScreen::new(profile));
            }
            Err(e) => {
                self.error = Some(e.to_string());
            }
        }
    }
}

/// Settings screen
pub struct SettingsScreen {
    theme: String,
    shell: String,
    auto_backup: bool,
    confirm_apply: bool,
    show_diff: bool,
}

impl SettingsScreen {
    pub fn new() -> Self {
        Self {
            theme: "tokyo-night".to_string(),
            shell: "fish".to_string(),
            auto_backup: true,
            confirm_apply: true,
            show_diff: true,
        }
    }
    
    pub fn render(&mut self, ui: &mut Ui, theme: &Theme, app: &mut DotterSwapperApp) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(16.0);
            
            // Appearance
            card(ui, theme, |ui| {
                section_header(ui, "Appearance", theme);
                ui.add_space(8.0);
                
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Theme").size(13.0).color(theme.muted));
                    ui.add_space(16.0);
                    ComboBox::from_label("")
                        .selected_text(self.theme.clone())
                        .show_ui(ui, |ui| {
                            for (id, name) in Theme::available() {
                                ui.selectable_value(&mut self.theme, id.to_string(), name);
                            }
                        });
                });
                
                ui.add_space(16.0);
                if ui.add(Button::new(RichText::new("Apply Theme").size(13.0))
                    .fill(theme.primary)
                    .min_size(Vec2::new(120.0, 32.0))).clicked() {
                    if let Ok(theme_id) = self.theme.parse::<crate::theme::ThemeId>() {
                        app.theme = Theme::from_id(theme_id);
                        app.theme.apply_to_ctx(ui.ctx());
                        let _ = futures::executor::block_on(app.state.config_manager.set_theme(&self.theme));
                        app.add_notification("Theme applied".to_string(), crate::app::NotificationKind::Success);
                    }
                }
            });
            
            ui.add_space(16.0);
            
            // General
            card(ui, theme, |ui| {
                section_header(ui, "General", theme);
                ui.add_space(8.0);
                
                form_field(ui, "Default Shell", theme, |ui| {
                    ui.add(TextEdit::singleline(&mut self.shell)
                        .hint_text("fish")
                        .desired_width(200.0)
                        .font(egui::FontId::proportional(14.0)));
                });
                
                ui.add_space(8.0);
                ui.checkbox(&mut self.auto_backup, RichText::new("Auto backup before apply").size(13.0).color(theme.fg));
                ui.add_space(4.0);
                ui.checkbox(&mut self.confirm_apply, RichText::new("Confirm before apply").size(13.0).color(theme.fg));
                ui.add_space(4.0);
                ui.checkbox(&mut self.show_diff, RichText::new("Show diff before apply").size(13.0).color(theme.fg));
                
                ui.add_space(8.0);
                if ui.add(Button::new(RichText::new("Save Settings").size(13.0))
                    .fill(theme.primary)
                    .min_size(Vec2::new(120.0, 32.0))).clicked() {
                    let _ = futures::executor::block_on(app.state.config_manager.update(|c| {
                        c.default_shell = self.shell.clone();
                        c.auto_backup = self.auto_backup;
                        c.confirm_before_apply = self.confirm_apply;
                        c.show_diff = self.show_diff;
                    }));
                    app.add_notification("Settings saved".to_string(), crate::app::NotificationKind::Success);
                }
            });
            
            ui.add_space(16.0);
            
            // About
            card(ui, theme, |ui| {
                section_header(ui, "About", theme);
                ui.add_space(8.0);
                
                ui.label(RichText::new("DotterSwapper").size(16.0).strong().color(theme.primary));
                ui.add_space(4.0);
                ui.label(RichText::new("A polished dotfiles manager for Arch Linux").size(13.0).color(theme.fg));
                ui.add_space(4.0);
                ui.label(RichText::new("Version 0.1.0").size(12.0).color(theme.muted));
                ui.add_space(8.0);
                ui.label(RichText::new("Built with Rust, egui, and ❤️").size(12.0).color(theme.muted));
            });
        });
    }
}

/// Apply progress screen
pub struct ApplyProgressScreen {
    progress: f32,
    current_step: String,
    logs: Vec<String>,
    completed: bool,
    result: Option<ApplyResult>,
}

impl ApplyProgressScreen {
    pub fn new() -> Self {
        Self {
            progress: 0.0,
            current_step: "Starting...".to_string(),
            logs: Vec::new(),
            completed: false,
            result: None,
        }
    }
    
    pub fn handle_progress(&mut self, progress: ApplyProgress) {
        match progress {
            ApplyProgress::Started { total_steps } => {
                self.logs.push(format!("Starting apply ({} steps)", total_steps));
            }
            ApplyProgress::Step { current, total, message } => {
                self.progress = current as f32 / total as f32;
                self.current_step = message;
                self.logs.push(format!("[{}/{}] {}", current, total, message));
            }
            ApplyProgress::FileProcessed { source, target, action } => {
                self.logs.push(format!("{:?}: {} -> {}", action, source.display(), target.display()));
            }
            ApplyProgress::HookStarted { name } => {
                self.logs.push(format!("Hook: {} (started)", name));
            }
            ApplyProgress::HookCompleted { name, success } => {
                self.logs.push(format!("Hook: {} ({})", name, if success { "OK" } else { "FAILED" }));
            }
            ApplyProgress::PackageInstall { name, success } => {
                self.logs.push(format!("Package: {} ({})", name, if success { "OK" } else { "FAILED" }));
            }
            ApplyProgress::Completed { result } => {
                self.progress = 1.0;
                self.current_step = "Completed".to_string();
                self.completed = true;
                self.result = Some(result);
            }
            ApplyProgress::Error { message } => {
                self.logs.push(format!("ERROR: {}", message));
            }
        }
    }
    
    pub fn complete(&mut self, result: ApplyResult) {
        self.completed = true;
        self.result = Some(result);
        self.progress = 1.0;
    }
    
    pub fn render(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.vertical_centered(|ui| {
            ui.add_space(32.0);
            
            Frame::none()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0, theme.border))
                .rounding(Rounding::same(12.0))
                .inner_margin(24.0)
                .show(ui, |ui| {
                    ui.set_max_width(600.0);
                    
                    ui.label(RichText::new("Applying Profile").size(20.0).strong().color(theme.fg));
                    ui.add_space(16.0);
                    
                    // Progress bar
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&self.current_step).size(13.0).color(theme.fg));
                    });
                    ui.add_space(8.0);
                    let bar = EguiProgressBar::new(self.progress)
                        .desired_width(ui.available_width())
                        .show_percentage()
                        .animate(true);
                    ui.add(bar);
                    
                    ui.add_space(16.0);
                    
                    // Logs
                    ui.label(RichText::new("Progress Log").size(14.0).strong().color(theme.fg));
                    ui.add_space(8.0);
                    
                    Frame::none()
                        .fill(theme.bg)
                        .stroke(Stroke::new(1.0, theme.border))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.set_min_height(200.0);
                            ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                                for log in &self.logs {
                                    ui.label(RichText::new(log).size(11.0).color(theme.fg).monospace());
                                }
                            });
                        });
                    
                    ui.add_space(16.0);
                    
                    if self.completed {
                        if let Some(result) = &self.result {
                            let success = result.success;
                            let color = if success { theme.success } else { theme.error };
                            ui.label(RichText::new(if success { "✓ Applied Successfully" } else { "✕ Apply Failed" })
                                .size(16.0).strong().color(color));
                            
                            ui.add_space(8.0);
                            ui.label(RichText::new(format!("Duration: {}ms", result.duration_ms)).color(theme.muted));
                            ui.label(RichText::new(format!("Files: {} applied, {} failed", result.applied_files.len(), result.failed_files.len())).color(theme.muted));
                            ui.label(RichText::new(format!("Packages: {} installed, {} failed", result.packages_installed.len(), result.packages_failed.len())).color(theme.muted));
                            
                            ui.add_space(16.0);
                            if ui.add(Button::new(RichText::new("Done").size(14.0))
                                .fill(if success { theme.success } else { theme.error })
                                .min_size(Vec2::new(100.0, 36.0))).clicked() {
                                // Go back to profile list
                            }
                        }
                    }
                });
        });
    }
}

/// Backup screen
pub struct BackupScreen {
    backups: Vec<BackupInfo>,
}

impl BackupScreen {
    pub fn new() -> Self {
        Self { backups: Vec::new() }
    }
    
    pub fn render(&mut self, ui: &mut Ui, theme: &Theme, app_state: &crate::app::AppState) {
        ui.label(RichText::new("Backups").size(24.0).strong().color(theme.fg));
        ui.add_space(16.0);
        
        if self.backups.is_empty() {
            card(ui, theme, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(32.0);
                    ui.label(RichText::new("💾").size(48.0));
                    ui.add_space(16.0);
                    ui.label(RichText::new("No backups yet").size(18.0).color(theme.muted));
                    ui.add_space(8.0);
                    ui.label(RichText::new("Apply a profile to create automatic backups").size(13.0).color(theme.muted));
                    ui.add_space(32.0);
                });
            });
        } else {
            egui::Grid::new("backup_grid")
                .num_columns(4)
                .spacing([16.0, 12.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.label(RichText::new("Profile").strong().color(theme.fg));
                    ui.label(RichText::new("Date").strong().color(theme.fg));
                    ui.label(RichText::new("Size").strong().color(theme.fg));
                    ui.label(RichText::new("Actions").strong().color(theme.fg));
                    ui.end_row();
                    
                    for backup in &self.backups {
                        ui.label(RichText::new(&backup.profile_name).color(theme.fg));
                        ui.label(RichText::new(backup.created_at.format("%Y-%m-%d %H:%M").to_string()).color(theme.muted));
                        ui.label(RichText::new(format_bytes(backup.size_bytes)).color(theme.muted));
                        ui.horizontal(|ui| {
                            if ui.small_button("Restore").clicked() {
                                // Restore action
                            }
                            if ui.small_button("View").clicked() {
                                // View action
                            }
                        });
                        ui.end_row();
                    }
                });
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    format!("{:.1} {}", size, UNITS[unit_idx])
}
//! Reusable GUI widgets

use egui::{Ui, Color32, RichText, Vec2, Sense, Response, Frame, Stroke, Rounding, Layout, Align};
use egui::widgets::{Button, Label, TextEdit, ProgressBar as EguiProgressBar};

use crate::theme::Theme;
use dotterswapper_core::{Profile, ProfileSource, ProfileConfig};

/// Profile card widget for the sidebar
pub fn profile_card(ui: &mut Ui, profile: &Profile, selected: bool, active: bool, theme: &Theme) -> Response {
    let bg_color = if selected {
        theme.primary.gamma_multiply(0.2)
    } else if active {
        theme.success.gamma_multiply(0.15)
    } else {
        theme.surface
    };
    
    let border_color = if selected {
        theme.primary
    } else if active {
        theme.success
    } else {
        theme.border
    };
    
    let response = Frame::none()
        .fill(bg_color)
        .stroke(Stroke::new(if selected { 2.0 } else { 1.0 }, border_color))
        .rounding(Rounding::same(8.0))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical(|ui| {
                // Status indicator and name
                ui.horizontal(|ui| {
                    let status_color = if active { theme.success } else { theme.muted };
                    let status_char = if active { "●" } else { "○" };
                    ui.label(RichText::new(status_char).size(12.0).color(status_color));
                    ui.add_space(6.0);
                    ui.label(RichText::new(&profile.name).size(14.0).strong().color(theme.fg));
                });
                
                ui.add_space(4.0);
                
                // Source info
                let source_text = match &profile.source {
                    ProfileSource::Local { path } => format!("📁 {}", path.file_name().and_then(|n| n.to_str()).unwrap_or("local")),
                    ProfileSource::Git { url, branch, .. } => {
                        let b = branch.as_deref().unwrap_or("main");
                        format!("🌿 {}@{}", url.split('/').last().unwrap_or("git").replace(".git", ""), b)
                    }
                    ProfileSource::Script { url, .. } => format!("📜 {}", url.split('/').last().unwrap_or("script")),
                    ProfileSource::Archive { url, .. } => format!("📦 {}", url.split('/').last().unwrap_or("archive")),
                };
                ui.label(RichText::new(source_text).size(11.0).color(theme.muted));
                
                ui.add_space(4.0);
                
                // Config summary
                let config = &profile.config;
                let summary = format!(
                    "{} links · {} hooks · {} pkgs",
                    config.links.len(),
                    config.pre_hooks.len() + config.post_hooks.len(),
                    config.packages.total_count()
                );
                ui.label(RichText::new(summary).size(10.0).color(theme.muted));
            });
        }).response;
    
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Sidebar navigation button
pub fn sidebar_button(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let theme = ui.ctx().style().visuals.clone();
    // We'll use a simple button for now
    ui.add(Button::new(RichText::new(text).size(14.0))
        .fill(if selected { theme.selection } else { Color32::TRANSPARENT })
        .rounding(6.0)
        .min_size(Vec2::new(ui.available_width(), 36.0)))
}

/// Icon button
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str) -> Response {
    let theme = ui.ctx().style().visuals.clone();
    let response = ui.add(Button::new(RichText::new(icon).size(18.0))
        .rounding(6.0)
        .min_size(Vec2::new(36.0, 36.0))
        .frame(false));
    response.on_hover_text(tooltip)
}

/// Tagged text widget
pub fn tagged_text(ui: &mut Ui, text: &str, color: Color32, theme: &Theme) {
    ui.label(RichText::new(text).size(11.0).color(color).background_color(color.gamma_multiply(0.2)));
}

/// Progress bar
pub fn progress_bar(ui: &mut Ui, progress: f32, label: &str, theme: &Theme) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(theme.fg));
        ui.add_space(12.0);
        let bar = EguiProgressBar::new(progress)
            .desired_width(ui.available_width())
            .show_percentage()
            .animate(true);
        ui.add(bar);
    });
}

/// Config summary widget
pub fn config_summary(ui: &mut Ui, config: &ProfileConfig, theme: &Theme) {
    Frame::none()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0, theme.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.label(RichText::new("Configuration").size(14.0).strong().color(theme.fg));
            ui.add_space(8.0);
            
            egui::Grid::new("config_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Links").color(theme.muted));
                    ui.label(RichText::new(config.links.len().to_string()).color(theme.fg));
                    ui.end_row();
                    
                    ui.label(RichText::new("Copies").color(theme.muted));
                    ui.label(RichText::new(config.copies.len().to_string()).color(theme.fg));
                    ui.end_row();
                    
                    ui.label(RichText::new("Directories").color(theme.muted));
                    ui.label(RichText::new(config.dirs.len().to_string()).color(theme.fg));
                    ui.end_row();
                    
                    ui.label(RichText::new("Pre-hooks").color(theme.muted));
                    ui.label(RichText::new(config.pre_hooks.len().to_string()).color(theme.fg));
                    ui.end_row();
                    
                    ui.label(RichText::new("Post-hooks").color(theme.muted));
                    ui.label(RichText::new(config.post_hooks.len().to_string()).color(theme.fg));
                    ui.end_row();
                    
                    ui.label(RichText::new("Packages").color(theme.muted));
                    ui.label(RichText::new(format!(
                        "pacman:{} aur:{} cargo:{} npm:{} pip:{} flatpak:{}",
                        config.packages.pacman.len(),
                        config.packages.aur.len(),
                        config.packages.cargo.len(),
                        config.packages.npm.len(),
                        config.packages.pip.len(),
                        config.packages.flatpak.len(),
                    )).color(theme.fg));
                    ui.end_row();
                });
        });
}

/// Source display widget
pub fn source_display(ui: &mut Ui, source: &ProfileSource, theme: &Theme) {
    Frame::none()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0, theme.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.label(RichText::new("Source").size(14.0).strong().color(theme.fg));
            ui.add_space(8.0);
            
            match source {
                ProfileSource::Local { path } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("📁").size(16.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Local Directory").color(theme.fg));
                            ui.label(RichText::new(path.display().to_string()).color(theme.muted).size(12.0).monospace());
                        });
                    });
                }
                ProfileSource::Git { url, branch, subdir } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("🌿").size(16.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Git Repository").color(theme.fg));
                            ui.label(RichText::new(url.clone()).color(theme.muted).size(12.0).monospace());
                            if let Some(b) = branch {
                                ui.label(RichText::new(format!("Branch: {}", b)).color(theme.muted).size(11.0));
                            }
                            if let Some(s) = subdir {
                                ui.label(RichText::new(format!("Subdir: {}", s)).color(theme.muted).size(11.0));
                            }
                        });
                    });
                }
                ProfileSource::Script { url, args } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("📜").size(16.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Install Script").color(theme.fg));
                            ui.label(RichText::new(url.clone()).color(theme.muted).size(12.0).monospace());
                            if let Some(a) = args {
                                ui.label(RichText::new(format!("Args: {}", a)).color(theme.muted).size(11.0));
                            }
                        });
                    });
                }
                ProfileSource::Archive { url, strip_components } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("📦").size(16.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Archive").color(theme.fg));
                            ui.label(RichText::new(url.clone()).color(theme.muted).size(12.0).monospace());
                            ui.label(RichText::new(format!("Strip components: {}", strip_components.unwrap_or(1))).color(theme.muted).size(11.0));
                        });
                    });
                }
            }
        });
}

/// Action buttons row
pub fn action_buttons(ui: &mut Ui, buttons: Vec<(&str, Color32, bool)>) -> Vec<Response> {
    ui.horizontal(|ui| {
        buttons.into_iter().map(|(text, color, primary)| {
            let btn = Button::new(RichText::new(text).size(13.0))
                .fill(if primary { color } else { Color32::TRANSPARENT })
                .stroke(Stroke::new(1.0, color))
                .rounding(6.0)
                .min_size(Vec2::new(100.0, 32.0));
            ui.add(btn)
        }).collect()
    }).inner
}

/// Form field wrapper
pub fn form_field(ui: &mut Ui, label: &str, theme: &Theme, add_contents: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(12.0).color(theme.muted));
        ui.add_space(4.0);
        add_contents(ui);
    });
}

/// Card container
pub fn card(ui: &mut Ui, theme: &Theme, add_contents: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0, theme.border))
        .rounding(Rounding::same(10.0))
        .inner_margin(16.0)
        .show(ui, add_contents);
}

/// Section header
pub fn section_header(ui: &mut Ui, title: &str, theme: &Theme) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(16.0).strong().color(theme.fg));
        ui.add_space(8.0);
        ui.add(egui::Separator::default().horizontal());
    });
    ui.add_space(8.0);
}

impl ProfileConfig {
    pub fn total_packages(&self) -> usize {
        self.packages.pacman.len() + self.packages.aur.len() + self.packages.cargo.len() 
            + self.packages.npm.len() + self.packages.pip.len() + self.packages.flatpak.len()
    }
}

impl ProfileSource {
    pub fn display_name(&self) -> String {
        match self {
            ProfileSource::Local { path } => format!("Local: {}", path.display()),
            ProfileSource::Git { url, branch, .. } => format!("Git: {} @ {}", url, branch.as_deref().unwrap_or("main")),
            ProfileSource::Script { url, .. } => format!("Script: {}", url),
            ProfileSource::Archive { url, .. } => format!("Archive: {}", url),
        }
    }
}
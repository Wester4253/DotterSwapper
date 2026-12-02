//! Dialog components for the GUI

use egui::{Ui, Color32, RichText, Vec2, Frame, Stroke, Rounding, Layout, Align, Context};
use egui::widgets::Button;
use crate::theme::Theme;

/// Show a confirmation dialog
pub fn show_confirm_dialog(ctx: &Context, title: &str, message: &str, callback: impl FnOnce(bool)) {
    let mut confirmed = false;
    let mut cancelled = false;
    
    egui::Window::new(title)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.add_space(16.0);
            ui.label(RichText::new(message).size(14.0));
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new("Cancel").size(13.0))
                        .min_size(Vec2::new(80.0, 32.0))).clicked() {
                        cancelled = true;
                    }
                    ui.add_space(8.0);
                    if ui.add(Button::new(RichText::new("Confirm").size(13.0))
                        .fill(Color32::from_rgb(0x7a, 0xa2, 0xf7))
                        .min_size(Vec2::new(80.0, 32.0))).clicked() {
                        confirmed = true;
                    }
                });
            });
            ui.add_space(8.0);
        });
    
    if confirmed {
        callback(true);
    } else if cancelled {
        callback(false);
    }
}

/// Show an error dialog
pub fn show_error_dialog(ctx: &Context, message: &str) {
    egui::Window::new("Error")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("✕").size(24.0).color(Color32::from_rgb(0xff, 0x55, 0x55)));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Error").size(16.0).strong().color(Color32::from_rgb(0xff, 0x55, 0x55)));
                    ui.label(RichText::new(message).size(13.0));
                });
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new("OK").size(13.0))
                        .fill(Color32::from_rgb(0xff, 0x55, 0x55))
                        .min_size(Vec2::new(80.0, 32.0))).clicked() {
                        // Dialog closes automatically
                    }
                });
            });
            ui.add_space(8.0);
        });
}

/// Show an info dialog
pub fn show_info_dialog(ctx: &Context, message: &str) {
    egui::Window::new("Information")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("ℹ").size(24.0).color(Color32::from_rgb(0x7a, 0xa2, 0xf7)));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Information").size(16.0).strong().color(Color32::from_rgb(0x7a, 0xa2, 0xf7)));
                    ui.label(RichText::new(message).size(13.0));
                });
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new("OK").size(13.0))
                        .fill(Color32::from_rgb(0x7a, 0xa2, 0xf7))
                        .min_size(Vec2::new(80.0, 32.0))).clicked() {
                        // Dialog closes automatically
                    }
                });
            });
            ui.add_space(8.0);
        });
}

/// Modal dialog builder
pub struct ModalDialog {
    title: String,
    message: String,
    buttons: Vec<ModalButton>,
}

struct ModalButton {
    text: String,
    color: Color32,
    action: Box<dyn FnOnce()>,
}

impl ModalDialog {
    pub fn new(title: String, message: String) -> Self {
        Self {
            title,
            message,
            buttons: Vec::new(),
        }
    }
    
    pub fn add_button(mut self, text: String, color: Color32, action: impl FnOnce() + 'static) -> Self {
        self.buttons.push(ModalButton {
            text,
            color,
            action: Box::new(action),
        });
        self
    }
    
    pub fn show(self, ctx: &Context) {
        egui::Window::new(self.title)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(16.0);
                ui.label(RichText::new(self.message).size(14.0));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for button in self.buttons {
                            if ui.add(Button::new(RichText::new(button.text).size(13.0))
                                .fill(button.color)
                                .min_size(Vec2::new(80.0, 32.0))).clicked() {
                                (button.action)();
                            }
                            ui.add_space(8.0);
                        }
                    });
                });
                ui.add_space(8.0);
            });
    }
}

/// Toast notification
pub struct Toast {
    message: String,
    kind: ToastKind,
    duration: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

impl Toast {
    pub fn new(message: String, kind: ToastKind) -> Self {
        Self {
            message,
            kind,
            duration: 3.0,
        }
    }
    
    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        let (icon, color) = match self.kind {
            ToastKind::Info => ("ℹ", theme.primary),
            ToastKind::Success => ("✓", theme.success),
            ToastKind::Warning => ("⚠", theme.warning),
            ToastKind::Error => ("✕", theme.error),
        };
        
        Frame::none()
            .fill(color.gamma_multiply(0.15))
            .stroke(Stroke::new(1.0, color))
            .rounding(Rounding::same(8.0))
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(16.0).color(color));
                    ui.add_space(8.0);
                    ui.label(RichText::new(&self.message).color(theme.fg));
                });
            });
    }
}
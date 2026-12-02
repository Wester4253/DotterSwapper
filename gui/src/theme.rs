//! GUI Theme system

use egui::{Color32, Stroke, Rounding, Visuals, FontId, FontFamily, Style, TextStyle};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeId {
    TokyoNight,
    CatppuccinMocha,
    Dracula,
    Nord,
    Everforest,
}

impl ThemeId {
    pub fn name(&self) -> &'static str {
        match self {
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::CatppuccinMocha => "Catppuccin Mocha",
            ThemeId::Dracula => "Dracula",
            ThemeId::Nord => "Nord",
            ThemeId::Everforest => "Everforest",
        }
    }
    
    pub fn id(&self) -> &'static str {
        match self {
            ThemeId::TokyoNight => "tokyo-night",
            ThemeId::CatppuccinMocha => "catppuccin-mocha",
            ThemeId::Dracula => "dracula",
            ThemeId::Nord => "nord",
            ThemeId::Everforest => "everforest",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub id: ThemeId,
    pub name: String,
    pub bg: Color32,
    pub fg: Color32,
    pub primary: Color32,
    pub secondary: Color32,
    pub accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub border: Color32,
    pub selection: Color32,
    pub muted: Color32,
    pub surface: Color32,
    pub surface_variant: Color32,
}

impl Theme {
    pub fn from_config(scheme: &dotterswapper_core::ColorScheme) -> Self {
        Self {
            id: ThemeId::TokyoNight,
            name: scheme.name.clone(),
            bg: parse_color(&scheme.bg),
            fg: parse_color(&scheme.fg),
            primary: parse_color(&scheme.primary),
            secondary: parse_color(&scheme.secondary),
            accent: parse_color(&scheme.accent),
            success: parse_color(&scheme.success),
            warning: parse_color(&scheme.warning),
            error: parse_color(&scheme.error),
            border: parse_color(&scheme.border),
            selection: parse_color(&scheme.selection),
            muted: parse_color(&scheme.muted),
            surface: parse_color(&scheme.bg).gamma_multiply(1.05),
            surface_variant: parse_color(&scheme.border),
        }
    }
    
    pub fn from_id(id: ThemeId) -> Self {
        match id {
            ThemeId::TokyoNight => Self::tokyo_night(),
            ThemeId::CatppuccinMocha => Self::catppuccin_mocha(),
            ThemeId::Dracula => Self::dracula(),
            ThemeId::Nord => Self::nord(),
            ThemeId::Everforest => Self::everforest(),
        }
    }
    
    pub fn available() -> Vec<(&'static str, &'static str)> {
        vec![
            ("tokyo-night", "Tokyo Night"),
            ("catppuccin-mocha", "Catppuccin Mocha"),
            ("dracula", "Dracula"),
            ("nord", "Nord"),
            ("everforest", "Everforest"),
        ]
    }
    
    pub fn name(&self) -> &str {
        &self.name
    }
    
    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let visuals = Visuals {
            window_fill: self.bg,
            panel_fill: self.bg,
            faint_bg_color: self.border,
            extreme_bg_color: self.selection,
            code_bg_color: self.selection,
            warn_fg_color: self.warning,
            error_fg_color: self.error,
            hyperlink_color: self.primary,
            widgets: egui::style::Widgets {
                noninteractive: egui::style::WidgetVisuals {
                    bg_fill: self.bg,
                    weak_bg_fill: self.border,
                    bg_stroke: Stroke::new(1.0, self.border),
                    fg_stroke: Stroke::new(1.0, self.fg),
                    rounding: Rounding::same(6.0),
                    expansion: 0.0,
                },
                inactive: egui::style::WidgetVisuals {
                    bg_fill: self.surface,
                    weak_bg_fill: self.selection,
                    bg_stroke: Stroke::new(1.0, self.border),
                    fg_stroke: Stroke::new(1.0, self.fg),
                    rounding: Rounding::same(6.0),
                    expansion: 1.0,
                },
                hovered: egui::style::WidgetVisuals {
                    bg_fill: self.selection,
                    weak_bg_fill: self.primary,
                    bg_stroke: Stroke::new(1.0, self.primary),
                    fg_stroke: Stroke::new(1.0, self.bg),
                    rounding: Rounding::same(6.0),
                    expansion: 2.0,
                },
                active: egui::style::WidgetVisuals {
                    bg_fill: self.primary,
                    weak_bg_fill: self.primary,
                    bg_stroke: Stroke::new(1.0, self.primary),
                    fg_stroke: Stroke::new(1.0, self.bg),
                    rounding: Rounding::same(6.0),
                    expansion: 1.0,
                },
                open: egui::style::WidgetVisuals {
                    bg_fill: self.selection,
                    weak_bg_fill: self.selection,
                    bg_stroke: Stroke::new(1.0, self.border),
                    fg_stroke: Stroke::new(1.0, self.fg),
                    rounding: Rounding::same(6.0),
                    expansion: 0.0,
                },
            },
            selection: egui::style::Selection {
                bg_fill: self.primary.gamma_multiply(0.3),
                stroke: Stroke::new(1.0, self.primary),
            },
            ..Default::default()
        };
        
        ctx.set_visuals(visuals);
        
        let mut style = (*ctx.style()).clone();
        style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
        style.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
        ctx.set_style(style);
    }
    
    // Theme presets
    pub fn tokyo_night() -> Self {
        Self {
            id: ThemeId::TokyoNight,
            name: "Tokyo Night".to_string(),
            bg: Color32::from_rgb(0x1a, 0x1b, 0x26),
            fg: Color32::from_rgb(0xc0, 0xca, 0xf5),
            primary: Color32::from_rgb(0x7a, 0xa2, 0xf7),
            secondary: Color32::from_rgb(0xbb, 0x9a, 0xf7),
            accent: Color32::from_rgb(0xe0, 0xaf, 0x68),
            success: Color32::from_rgb(0x9e, 0xce, 0x6a),
            warning: Color32::from_rgb(0xf7, 0x76, 0x8e),
            error: Color32::from_rgb(0xff, 0x9e, 0x64),
            border: Color32::from_rgb(0x29, 0x2e, 0x42),
            selection: Color32::from_rgb(0x3b, 0x42, 0x61),
            muted: Color32::from_rgb(0x56, 0x5f, 0x89),
            surface: Color32::from_rgb(0x24, 0x28, 0x3b),
            surface_variant: Color32::from_rgb(0x41, 0x48, 0x68),
        }
    }
    
    pub fn catppuccin_mocha() -> Self {
        Self {
            id: ThemeId::CatppuccinMocha,
            name: "Catppuccin Mocha".to_string(),
            bg: Color32::from_rgb(0x1e, 0x1e, 0x2e),
            fg: Color32::from_rgb(0xcd, 0xd6, 0xf4),
            primary: Color32::from_rgb(0x89, 0xb4, 0xfa),
            secondary: Color32::from_rgb(0xf5, 0xc2, 0xe7),
            accent: Color32::from_rgb(0xfa, 0xb3, 0x87),
            success: Color32::from_rgb(0xa6, 0xe3, 0xa1),
            warning: Color32::from_rgb(0xf9, 0xe2, 0xaf),
            error: Color32::from_rgb(0xf3, 0x8b, 0xa8),
            border: Color32::from_rgb(0x31, 0x32, 0x44),
            selection: Color32::from_rgb(0x45, 0x47, 0x5a),
            muted: Color32::from_rgb(0x6c, 0x70, 0x86),
            surface: Color32::from_rgb(0x28, 0x2a, 0x3e),
            surface_variant: Color32::from_rgb(0x45, 0x47, 0x5a),
        }
    }
    
    pub fn dracula() -> Self {
        Self {
            id: ThemeId::Dracula,
            name: "Dracula".to_string(),
            bg: Color32::from_rgb(0x28, 0x2a, 0x36),
            fg: Color32::from_rgb(0xf8, 0xf8, 0xf2),
            primary: Color32::from_rgb(0xbd, 0x93, 0xf9),
            secondary: Color32::from_rgb(0xff, 0x79, 0xc6),
            accent: Color32::from_rgb(0xf1, 0xfa, 0x8c),
            success: Color32::from_rgb(0x50, 0xfa, 0x7b),
            warning: Color32::from_rgb(0xff, 0xb8, 0x6c),
            error: Color32::from_rgb(0xff, 0x55, 0x55),
            border: Color32::from_rgb(0x44, 0x47, 0x5a),
            selection: Color32::from_rgb(0x44, 0x47, 0x5a),
            muted: Color32::from_rgb(0x62, 0x72, 0xa4),
            surface: Color32::from_rgb(0x34, 0x37, 0x46),
            surface_variant: Color32::from_rgb(0x44, 0x47, 0x5a),
        }
    }
    
    pub fn nord() -> Self {
        Self {
            id: ThemeId::Nord,
            name: "Nord".to_string(),
            bg: Color32::from_rgb(0x2e, 0x34, 0x40),
            fg: Color32::from_rgb(0xd8, 0xde, 0xe9),
            primary: Color32::from_rgb(0x88, 0xc0, 0xd0),
            secondary: Color32::from_rgb(0xb4, 0x8e, 0xad),
            accent: Color32::from_rgb(0xeb, 0xcb, 0x8b),
            success: Color32::from_rgb(0xa3, 0xbe, 0x8c),
            warning: Color32::from_rgb(0xe5, 0xe9, 0xf0),
            error: Color32::from_rgb(0xbf, 0x61, 0x6a),
            border: Color32::from_rgb(0x3b, 0x42, 0x52),
            selection: Color32::from_rgb(0x43, 0x4c, 0x5e),
            muted: Color32::from_rgb(0x4c, 0x56, 0x6a),
            surface: Color32::from_rgb(0x3b, 0x42, 0x52),
            surface_variant: Color32::from_rgb(0x43, 0x4c, 0x5e),
        }
    }
    
    pub fn everforest() -> Self {
        Self {
            id: ThemeId::Everforest,
            name: "Everforest".to_string(),
            bg: Color32::from_rgb(0x2d, 0x35, 0x3b),
            fg: Color32::from_rgb(0xd3, 0xc6, 0xaa),
            primary: Color32::from_rgb(0x7f, 0xbb, 0xb3),
            secondary: Color32::from_rgb(0xd6, 0x99, 0xb6),
            accent: Color32::from_rgb(0xe6, 0x98, 0x75),
            success: Color32::from_rgb(0xa7, 0xc0, 0x80),
            warning: Color32::from_rgb(0xdb, 0xbc, 0x7f),
            error: Color32::from_rgb(0xe6, 0x7e, 0x80),
            border: Color32::from_rgb(0x3a, 0x43, 0x4b),
            selection: Color32::from_rgb(0x3a, 0x43, 0x4b),
            muted: Color32::from_rgb(0x7a, 0x84, 0x78),
            surface: Color32::from_rgb(0x34, 0x3d, 0x43),
            surface_variant: Color32::from_rgb(0x3a, 0x43, 0x4b),
        }
    }
}

fn parse_color(hex: &str) -> Color32 {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        Color32::from_rgb(r, g, b)
    } else {
        Color32::GRAY
    }
}

impl dotterswapper_core::ColorScheme {
    fn name(&self) -> String {
        // This would need to be stored in the scheme
        "custom".to_string()
    }
}
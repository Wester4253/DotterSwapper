//! Theme system for TUI - optimized for kitty/ghostty true color support

use ratatui::style::{Color, Style, Modifier};
use ratatui::prelude::Palette;
use dotterswapper_core::ColorScheme;

#[derive(Debug, Clone)]
pub struct Theme {
    pub colors: ColorScheme,
    pub palette: Palette,
    
    // Styles
    pub base: Style,
    pub header: Style,
    pub selected: Style,
    pub border: Style,
    pub title: Style,
    pub subtitle: Style,
    pub muted: Style,
    pub success: Style,
    pub warning: Style,
    pub error: Style,
    pub accent: Style,
    pub primary: Style,
    pub secondary: Style,
    pub highlight: Style,
    pub dim: Style,
    pub bold: Style,
    pub italic: Style,
    pub underline: Style,
}

impl Theme {
    pub fn from_config(scheme: &ColorScheme) -> Self {
        let colors = scheme.clone();
        let palette = Self::create_palette(&colors);
        
        Self {
            colors: colors.clone(),
            palette,
            base: Style::default().fg(Self::hex_to_color(&colors.fg)).bg(Self::hex_to_color(&colors.bg)),
            header: Style::default()
                .fg(Self::hex_to_color(&colors.bg))
                .bg(Self::hex_to_color(&colors.primary))
                .add_modifier(Modifier::BOLD),
            selected: Style::default()
                .fg(Self::hex_to_color(&colors.fg))
                .bg(Self::hex_to_color(&colors.selection))
                .add_modifier(Modifier::BOLD),
            border: Style::default().fg(Self::hex_to_color(&colors.border)),
            title: Style::default()
                .fg(Self::hex_to_color(&colors.primary))
                .add_modifier(Modifier::BOLD),
            subtitle: Style::default()
                .fg(Self::hex_to_color(&colors.secondary))
                .add_modifier(Modifier::ITALIC),
            muted: Style::default().fg(Self::hex_to_color(&colors.muted)),
            success: Style::default()
                .fg(Self::hex_to_color(&colors.success))
                .add_modifier(Modifier::BOLD),
            warning: Style::default()
                .fg(Self::hex_to_color(&colors.warning))
                .add_modifier(Modifier::BOLD),
            error: Style::default()
                .fg(Self::hex_to_color(&colors.error))
                .add_modifier(Modifier::BOLD),
            accent: Style::default().fg(Self::hex_to_color(&colors.accent)),
            primary: Style::default().fg(Self::hex_to_color(&colors.primary)),
            secondary: Style::default().fg(Self::hex_to_color(&colors.secondary)),
            highlight: Style::default()
                .fg(Self::hex_to_color(&colors.bg))
                .bg(Self::hex_to_color(&colors.accent))
                .add_modifier(Modifier::BOLD),
            dim: Style::default().fg(Self::hex_to_color(&colors.muted)).add_modifier(Modifier::DIM),
            bold: Style::default().add_modifier(Modifier::BOLD),
            italic: Style::default().add_modifier(Modifier::ITALIC),
            underline: Style::default().add_modifier(Modifier::UNDERLINED),
        }
    }

    fn create_palette(colors: &ColorScheme) -> Palette {
        // Create a 16-color palette for compatibility
        Palette::from([
            Self::hex_to_color(&colors.bg),       // 0: black
            Self::hex_to_color(&colors.error),    // 1: red
            Self::hex_to_color(&colors.success),  // 2: green
            Self::hex_to_color(&colors.warning),  // 3: yellow
            Self::hex_to_color(&colors.primary),  // 4: blue
            Self::hex_to_color(&colors.secondary), // 5: magenta
            Self::hex_to_color(&colors.accent),   // 6: cyan
            Self::hex_to_color(&colors.fg),       // 7: white
            Self::hex_to_color(&colors.muted),    // 8: bright black
            Self::hex_to_color(&colors.error),    // 9: bright red
            Self::hex_to_color(&colors.success),  // 10: bright green
            Self::hex_to_color(&colors.accent),   // 11: bright yellow
            Self::hex_to_color(&colors.primary),  // 12: bright blue
            Self::hex_to_color(&colors.secondary), // 13: bright magenta
            Self::hex_to_color(&colors.accent),   // 14: bright cyan
            Self::hex_to_color(&colors.fg),       // 15: bright white
        ])
    }

    fn hex_to_color(hex: &str) -> Color {
        let hex = hex.trim_start_matches('#');
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            Color::Rgb(r, g, b)
        } else {
            Color::Reset
        }
    }

    // Convenience methods for common UI patterns
    pub fn list_item(&self, selected: bool) -> Style {
        if selected {
            self.selected
        } else {
            self.base
        }
    }

    pub fn list_item_focused(&self, selected: bool) -> Style {
        if selected {
            self.highlight
        } else {
            self.selected
        }
    }

    pub fn status_style(&self, status: ProfileStatus) -> Style {
        match status {
            ProfileStatus::Active => self.success,
            ProfileStatus::Inactive => self.muted,
            ProfileStatus::Applying => self.warning,
            ProfileStatus::Error => self.error,
        }
    }

    pub fn source_style(&self, source: &dotterswapper_core::ProfileSource) -> Style {
        match source {
            dotterswapper_core::ProfileSource::Local { .. } => self.primary,
            dotterswapper_core::ProfileSource::Git { .. } => self.secondary,
            dotterswapper_core::ProfileSource::Script { .. } => self.accent,
            dotterswapper_core::ProfileSource::Archive { .. } => self.warning,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileStatus {
    Active,
    Inactive,
    Applying,
    Error,
}

// Theme presets for easy switching
impl Theme {
    pub fn tokyo_night() -> Self {
        Self::from_config(&ColorScheme::tokyo_night())
    }

    pub fn catppuccin_mocha() -> Self {
        Self::from_config(&ColorScheme::catppuccin_mocha())
    }

    pub fn dracula() -> Self {
        Self::from_config(&ColorScheme::dracula())
    }

    pub fn nord() -> Self {
        Self::from_config(&ColorScheme::nord())
    }

    pub fn everforest() -> Self {
        Self::from_config(&ColorScheme::everforest())
    }
}
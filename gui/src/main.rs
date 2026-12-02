//! DotterSwapper GUI - Fast, modern GUI for dotfiles management
//! Built with egui for native performance

use std::sync::Arc;
use std::time::Duration;
use anyhow::Result;
use clap::Parser;
use eframe::egui;
use egui::{Color32, FontDefinitions, FontFamily, FontId, RichText, Stroke, Visuals};
use tokio::sync::mpsc;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use dotterswapper_core::{AppState, ApplyProgress, Profile, ProfileSource, ProfileConfig};

mod app;
mod theme;
mod widgets;
mod screens;
mod dialogs;

use app::DotterSwapperApp;
use theme::Theme;

#[derive(Parser, Debug)]
#[command(name = "dotterswapper-gui", version, about = "Dotfiles manager for Arch Linux - GUI")]
struct Args {
    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,
    
    /// Start minimized to tray
    #[arg(long)]
    minimized: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    
    // Initialize logging
    let level = if args.debug { Level::DEBUG } else { Level::INFO };
    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .with_target(false)
        .compact()
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    // Initialize app state
    let runtime = tokio::runtime::Runtime::new()?;
    let app_state = runtime.block_on(AppState::new())?;

    // Configure egui
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("DotterSwapper")
            .with_window_icon(load_icon()),
        renderer: eframe::Renderer::Wgpu,
        centered: true,
        follow_system_theme: false,
        default_theme: eframe::Theme::Dark,
        ..Default::default()
    };

    eframe::run_native(
        "DotterSwapper",
        options,
        Box::new(move |cc| {
            setup_fonts(&cc.egui_ctx);
            setup_theme(&cc.egui_ctx, &app_state);
            Box::new(DotterSwapperApp::new(cc, app_state))
        }),
    )?;

    Ok(())
}

fn load_icon() -> Option<egui::IconData> {
    // Create a simple icon programmatically
    let size = 32;
    let mut pixels = vec![0u8; size * size * 4];
    
    // Draw a simple "D" icon
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - size as f32 / 2.0;
            let dy = y as f32 - size as f32 / 2.0;
            let dist = (dx * dx + dy * dy).sqrt();
            
            let idx = (y * size + x) * 4;
            if dist < size as f32 / 2.0 - 2.0 && dist > size as f32 / 2.0 - 6.0 {
                // Ring color - Tokyo Night blue
                pixels[idx] = 0x7a;
                pixels[idx + 1] = 0xa2;
                pixels[idx + 2] = 0xf7;
                pixels[idx + 3] = 0xff;
            } else if dist < size as f32 / 2.0 - 6.0 {
                // Inner dot
                pixels[idx] = 0xc0;
                pixels[idx + 1] = 0xca;
                pixels[idx + 2] = 0xf5;
                pixels[idx + 3] = 0xff;
            } else {
                pixels[idx + 3] = 0x00;
            }
        }
    }
    
    Some(egui::IconData {
        rgba: pixels,
        width: size as u32,
        height: size as u32,
    })
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    
    // Add a nice programming font
    fonts.font_data.insert(
        "jetbrains".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/JetBrainsMono-Regular.ttf"))
    );
    fonts.font_data.insert(
        "jetbrains-bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/JetBrainsMono-Bold.ttf"))
    );
    
    fonts.families.insert(FontFamily::Proportional, vec!["jetbrains".to_owned()]);
    fonts.families.insert(FontFamily::Monospace, vec!["jetbrains".to_owned()]);
    
    ctx.set_fonts(fonts);
}

fn setup_theme(ctx: &egui::Context, app_state: &AppState) {
    let config = app_state.config_manager.get().await;
    let colors = &config.theme.colors;
    
    let visuals = Visuals {
        window_fill: parse_color(&colors.bg),
        panel_fill: parse_color(&colors.bg),
        faint_bg_color: parse_color(&colors.border),
        extreme_bg_color: parse_color(&colors.selection),
        code_bg_color: parse_color(&colors.selection),
        warn_fg_color: parse_color(&colors.warning),
        error_fg_color: parse_color(&colors.error),
        hyperlink_color: parse_color(&colors.primary),
        widgets: egui::style::Widgets {
            noninteractive: egui::style::WidgetVisuals {
                bg_fill: parse_color(&colors.bg),
                weak_bg_fill: parse_color(&colors.border),
                bg_stroke: Stroke::new(1.0, parse_color(&colors.border)),
                fg_stroke: Stroke::new(1.0, parse_color(&colors.fg)),
                rounding: egui::Rounding::same(6.0),
                expansion: 0.0,
            },
            inactive: egui::style::WidgetVisuals {
                bg_fill: parse_color(&colors.border),
                weak_bg_fill: parse_color(&colors.selection),
                bg_stroke: Stroke::new(1.0, parse_color(&colors.border)),
                fg_stroke: Stroke::new(1.0, parse_color(&colors.fg)),
                rounding: egui::Rounding::same(6.0),
                expansion: 1.0,
            },
            hovered: egui::style::WidgetVisuals {
                bg_fill: parse_color(&colors.selection),
                weak_bg_fill: parse_color(&colors.primary),
                bg_stroke: Stroke::new(1.0, parse_color(&colors.primary)),
                fg_stroke: Stroke::new(1.0, parse_color(&colors.bg)),
                rounding: egui::Rounding::same(6.0),
                expansion: 2.0,
            },
            active: egui::style::WidgetVisuals {
                bg_fill: parse_color(&colors.primary),
                weak_bg_fill: parse_color(&colors.primary),
                bg_stroke: Stroke::new(1.0, parse_color(&colors.primary)),
                fg_stroke: Stroke::new(1.0, parse_color(&colors.bg)),
                rounding: egui::Rounding::same(6.0),
                expansion: 1.0,
            },
            open: egui::style::WidgetVisuals {
                bg_fill: parse_color(&colors.selection),
                weak_bg_fill: parse_color(&colors.selection),
                bg_stroke: Stroke::new(1.0, parse_color(&colors.border)),
                fg_stroke: Stroke::new(1.0, parse_color(&colors.fg)),
                rounding: egui::Rounding::same(6.0),
                expansion: 0.0,
            },
        },
        selection: egui::style::Selection {
            bg_fill: parse_color(&colors.primary).linear_multiply(0.3),
            stroke: Stroke::new(1.0, parse_color(&colors.primary)),
        },
        ..Default::default()
    };
    
    ctx.set_visuals(visuals);
    
    // Set font sizes
    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(24.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(11.0, FontFamily::Proportional),
    );
    ctx.set_style(style);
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
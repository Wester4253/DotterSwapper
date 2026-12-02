//! DotterSwapper TUI - Terminal User Interface for dotfiles management
//! Optimized for kitty/ghostty with true color support

use std::io;
use std::time::Duration;
use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use tokio::sync::mpsc;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use dotterswapper_core::{AppState, ApplyProgress, Profile, ProfileSource, ProfileConfig};

mod ui;
mod components;
mod screens;
mod theme;
mod events;
mod actions;

use ui::Ui;
use screens::Screen;
use theme::Theme;
use events::EventHandler;
use actions::ActionHandler;

#[derive(Parser, Debug)]
#[command(name = "dotterswapper-tui", version, about = "Dotfiles manager for Arch Linux")]
struct Args {
    /// Run in headless mode (apply profile and exit)
    #[arg(short, long)]
    apply: Option<String>,
    
    /// Profile name or ID to apply (for headless mode)
    #[arg(short, long)]
    profile: Option<String>,
    
    /// Config file path
    #[arg(short, long)]
    config: Option<String>,
    
    /// Enable debug logging
    #[arg(short, long)]
    debug: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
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
    let app_state = AppState::new().await?;
    
    // Headless mode
    if let Some(profile_name) = args.apply {
        return run_headless(app_state, profile_name, args.profile).await;
    }

    // Run TUI
    run_tui(app_state).await
}

async fn run_headless(app_state: AppState, profile_name: String, profile_id: Option<String>) -> Result<()> {
    let profiles = app_state.profile_manager.get_all().await;
    
    let profile = if let Some(id_str) = profile_id {
        profiles.into_iter().find(|p| p.id.to_string() == id_str)
    } else {
        profiles.into_iter().find(|p| p.name == profile_name)
    };
    
    let Some(profile) = profile else {
        anyhow::bail!("Profile not found: {}", profile_name);
    };
    
    info!("Applying profile: {} ({})", profile.name, profile.id);
    
    let config = app_state.config_manager.get().await;
    let mut applier = dotterswapper_core::ProfileApplier::new(config, profile);
    
    let (tx, mut rx) = mpsc::unbounded_channel();
    applier = applier.with_progress(tx);
    
    let result = applier.apply().await?;
    
    println!("Apply completed: {}", if result.success { "SUCCESS" } else { "FAILED" });
    println!("Duration: {}ms", result.duration_ms);
    println!("Files applied: {}", result.applied_files.len());
    println!("Files failed: {}", result.failed_files.len());
    println!("Packages installed: {}", result.packages_installed.len());
    println!("Packages failed: {}", result.packages_failed.len());
    
    for hook in &result.hooks_run {
        println!("Hook '{}': {} ({}ms)", hook.hook_name, if hook.success { "OK" } else { "FAILED" }, hook.duration_ms);
    }
    
    if !result.errors.is_empty() {
        println!("Errors:");
        for err in &result.errors {
            println!("  - {}", err);
        }
    }
    
    Ok(())
}

async fn run_tui(app_state: AppState) -> Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    
    // Create app
    let mut app = App::new(app_state).await?;
    
    // Run event loop
    let result = app.run(&mut terminal).await;
    
    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    
    result
}

struct App {
    state: AppState,
    ui: Ui,
    event_handler: EventHandler,
    action_handler: ActionHandler,
    current_screen: Screen,
    should_quit: bool,
    last_tick: std::time::Instant,
}

impl App {
    async fn new(state: AppState) -> Result<Self> {
        let config = state.config_manager.get().await;
        let theme = Theme::from_config(&config.theme);
        
        Ok(Self {
            state,
            ui: Ui::new(theme),
            event_handler: EventHandler::new(),
            action_handler: ActionHandler::new(),
            current_screen: Screen::ProfileList,
            should_quit: false,
            last_tick: std::time::Instant::now(),
        })
    }

    async fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        let tick_rate = Duration::from_millis(100);
        
        loop {
            // Draw
            terminal.draw(|f| self.ui.draw(f, &mut self.current_screen, &self.state).await)?;
            
            // Handle events
            let timeout = tick_rate.saturating_sub(self.last_tick.elapsed());
            if event::poll(timeout)? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key).await?;
                    }
                }
            }
            
            // Tick
            if self.last_tick.elapsed() >= tick_rate {
                self.tick().await?;
                self.last_tick = std::time::Instant::now();
            }
            
            if self.should_quit {
                break;
            }
        }
        
        Ok(())
    }

    async fn handle_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        let config = self.state.config_manager.get().await;
        
        // Global quit
        if self.matches_key(&key, &config.keybindings.quit) {
            self.should_quit = true;
            return Ok(());
        }
        
        // Delegate to screen-specific handler
        self.action_handler
            .handle_key(&mut self.current_screen, &mut self.state, &self.ui, key, &config.keybindings)
            .await?;
        
        Ok(())
    }

    fn matches_key(&self, key: &crossterm::event::KeyEvent, binding: &str) -> bool {
        match binding.to_lowercase().as_str() {
            "q" | "esc" => matches!(key.code, KeyCode::Char('q') | KeyCode::Esc),
            "enter" => matches!(key.code, KeyCode::Enter),
            "space" => matches!(key.code, KeyCode::Char(' ')),
            "/" => matches!(key.code, KeyCode::Char('/')),
            "?" => matches!(key.code, KeyCode::Char('?')),
            c if c.len() == 1 => matches!(key.code, KeyCode::Char(ch) if ch.to_lowercase().next() == c.chars().next()),
            _ => false,
        }
    }

    async fn tick(&mut self) -> Result<()> {
        // Update any async state
        Ok(())
    }
}
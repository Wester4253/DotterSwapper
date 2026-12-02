//! Main UI rendering for the TUI

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};
use uuid::Uuid;

use crate::theme::Theme;
use crate::screens::Screen;
use crate::components::{StyledList, FormInput, FormSelect, ProgressBar, KeyHintBar, ProfileDetailView, Modal, LogViewer};
use crate::actions::{ActionHandler, CreateStep, ProfileSourceType};
use dotterswapper_core::{AppState, Profile, ProfileSource, ProfileConfig, PackageList, Hook};

pub struct Ui {
    theme: Theme,
    action_handler: ActionHandler,
    log_viewer: LogViewer,
    show_help: bool,
}

impl Ui {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            action_handler: ActionHandler::new(),
            log_viewer: LogViewer::new(),
            show_help: false,
        }
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub async fn draw(&mut self, f: &mut Frame, screen: &mut Screen, state: &AppState) {
        let area = f.area();
        
        match screen {
            Screen::ProfileList => self.draw_profile_list(f, area, state).await,
            Screen::ProfileDetail(id) => self.draw_profile_detail(f, area, state, *id).await,
            Screen::ProfileCreate => self.draw_profile_create(f, area).await,
            Screen::ProfileEdit(id) => self.draw_profile_edit(f, area, state, *id).await,
            Screen::ImportProfile => self.draw_import(f, area).await,
            Screen::ExportProfile(id) => self.draw_export(f, area, state, *id).await,
            Screen::Settings => self.draw_settings(f, area, state).await,
            Screen::Help => self.draw_help(f, area).await,
            Screen::ApplyConfirm(id) => self.draw_apply_confirm(f, area, state, *id).await,
            Screen::ApplyProgress => self.draw_apply_progress(f, area).await,
            Screen::Logs(id) => self.draw_logs(f, area, state, *id).await,
            Screen::BackupList => self.draw_backup_list(f, area, state).await,
            Screen::BackupDetail(id) => self.draw_backup_detail(f, area, state, *id).await,
        }

        // Draw modal on top if present
        if self.action_handler.modal.is_some() {
            self.draw_modal(f, area);
        }
    }

    async fn draw_profile_list(&mut self, f: &mut Frame, area: Rect, state: &AppState) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),   // Header
                Constraint::Min(0),      // List
                Constraint::Length(1),   // Status bar
                Constraint::Length(1),   // Key hints
            ])
            .split(area);

        // Header
        let header = Paragraph::new(Line::from(vec![
            Span::styled("DotterSwapper", self.theme.title),
            Span::styled("  ", self.theme.base),
            Span::styled("Profile Manager", self.theme.subtitle),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        // Profile list
        let profiles = self.action_handler.get_filtered_profiles(state).await;
        let items: Vec<ratatui::widgets::ListItem> = profiles
            .iter()
            .map(|item| {
                let status_icon = match item.status {
                    crate::screens::ProfileItemStatus::Active => "● ",
                    crate::screens::ProfileItemStatus::Inactive => "○ ",
                    crate::screens::ProfileItemStatus::Outdated => "◐ ",
                };
                let status_style = match item.status {
                    crate::screens::ProfileItemStatus::Active => self.theme.success,
                    crate::screens::ProfileItemStatus::Inactive => self.theme.muted,
                    crate::screens::ProfileItemStatus::Outdated => self.theme.warning,
                };
                let source_short = item.short_source_display();
                let line = ratatui::text::Line::from(vec![
                    ratatui::text::Span::styled(status_icon, status_style),
                    ratatui::text::Span::styled(&item.profile.name, self.theme.base),
                    ratatui::text::Span::styled(format!("  [{}]", source_short), self.theme.muted),
                ]);
                ratatui::widgets::ListItem::new(line)
            })
            .collect();

        let list = ratatui::widgets::List::new(items)
            .highlight_style(self.theme.selected)
            .highlight_symbol("▶ ")
            .block(
                Block::default()
                    .title(format!(" Profiles ({}) ", profiles.len()))
                    .borders(Borders::ALL)
                    .border_style(self.theme.border),
            );

        let mut list_state = ratatui::widgets::ListState::default();
        list_state.select(self.action_handler.profile_list.state.selected());
        f.render_stateful_widget(list, chunks[1], &mut list_state);

        // Status bar
        let active = state.profile_manager.get_active().await;
        let status_text = if let Some(a) = active {
            format!("Active: {} | Total: {}", a.name, profiles.len())
        } else {
            format!("No active profile | Total: {}", profiles.len())
        };
        let status = Paragraph::new(status_text)
            .style(self.theme.muted)
            .alignment(Alignment::Center);
        f.render_widget(status, chunks[2]);

        // Key hints
        self.draw_key_hints(f, chunks[3], &[
            ("↑/↓/j/k", "Navigate"),
            ("Enter", "View"),
            ("Space", "Apply"),
            ("n", "New"),
            ("i", "Import"),
            ("x", "Export"),
            ("d", "Delete"),
            ("e", "Edit"),
            ("r", "Refresh"),
            ("f", "Filter"),
            ("b", "Backups"),
            ("s", "Settings"),
            ("?", "Help"),
            ("q", "Quit"),
        ]);
    }

    async fn draw_profile_detail(&mut self, f: &mut Frame, area: Rect, state: &AppState, id: Uuid) {
        if let Some(profile) = state.profile_manager.get(id).await {
            ProfileDetailView::render(f, area, &profile, &self.theme);
        } else {
            self.draw_not_found(f, area, "Profile not found");
        }
    }

    async fn draw_profile_create(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),   // Header
                Constraint::Min(0),      // Form
                Constraint::Length(1),   // Key hints
            ])
            .split(area);

        // Header
        let step_name = match self.action_handler.create_step {
            CreateStep::Name => "Step 1/3: Name",
            CreateStep::SourceType => "Step 2/3: Source Type",
            CreateStep::SourceDetails => "Step 3/3: Source Details",
            CreateStep::Confirm => "Step 4/4: Confirm",
        };
        let header = Paragraph::new(Line::from(vec![
            Span::styled("Create Profile", self.theme.title),
            Span::styled("  ", self.theme.base),
            Span::styled(step_name, self.theme.subtitle),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        // Form
        let form_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
            ])
            .margin(2)
            .split(chunks[1]);

        match self.action_handler.create_step {
            CreateStep::Name => {
                self.action_handler.create_name.set_focused(true);
                self.action_handler.create_name.render(f, form_chunks[0], &self.theme);
                
                let hint = Paragraph::new("Enter a name for your profile")
                    .style(self.theme.muted)
                    .alignment(Alignment::Center);
                f.render_widget(hint, form_chunks[2]);
            }
            CreateStep::SourceType => {
                self.action_handler.create_source_type.set_focused(true);
                self.action_handler.create_source_type.render(f, form_chunks[0], &self.theme);
            }
            CreateStep::SourceDetails => {
                let source_type = self.action_handler.create_source_type.selected_value().copied().unwrap_or(ProfileSourceType::Local);
                match source_type {
                    ProfileSourceType::Local => {
                        self.action_handler.create_local_path.set_focused(true);
                        self.action_handler.create_local_path.render(f, form_chunks[0], &self.theme);
                    }
                    ProfileSourceType::Git => {
                        self.action_handler.create_git_url.set_focused(true);
                        self.action_handler.create_git_url.render(f, form_chunks[0], &self.theme);
                        self.action_handler.create_git_branch.render(f, form_chunks[1], &self.theme);
                        self.action_handler.create_git_subdir.render(f, form_chunks[2], &self.theme);
                    }
                    ProfileSourceType::Script => {
                        self.action_handler.create_script_url.set_focused(true);
                        self.action_handler.create_script_url.render(f, form_chunks[0], &self.theme);
                        self.action_handler.create_script_args.render(f, form_chunks[1], &self.theme);
                    }
                    ProfileSourceType::Archive => {
                        self.action_handler.create_archive_url.set_focused(true);
                        self.action_handler.create_archive_url.render(f, form_chunks[0], &self.theme);
                    }
                }
            }
            CreateStep::Confirm => {
                self.draw_confirm_dialog(f, form_chunks[0]);
            }
        }

        // Key hints
        self.draw_key_hints(f, chunks[2], &[
            ("Enter", "Next/Confirm"),
            ("Esc", "Back"),
            ("↑/↓", "Select"),
        ]);
    }

    fn draw_confirm_dialog(&self, f: &mut Frame, area: Rect) {
        let source_type = self.action_handler.create_source_type.selected_value().copied().unwrap_or(ProfileSourceType::Local);
        let source_desc = match source_type {
            ProfileSourceType::Local => format!("Local: {}", self.action_handler.create_local_path.value),
            ProfileSourceType::Git => format!("Git: {} @ {}", self.action_handler.create_git_url.value, self.action_handler.create_git_branch.value),
            ProfileSourceType::Script => format!("Script: {}", self.action_handler.create_script_url.value),
            ProfileSourceType::Archive => format!("Archive: {}", self.action_handler.create_archive_url.value),
        };

        let text = Text::from(vec![
            Line::from(vec![Span::styled("Name: ", self.theme.subtitle), Span::styled(&self.action_handler.create_name.value, self.theme.base)]),
            Line::from(vec![Span::styled("Source: ", self.theme.subtitle), Span::styled(source_desc, self.theme.base)]),
            Line::from(""),
            Line::from(Span::styled("Create this profile? (y/n)", self.theme.accent)),
        ]);

        let paragraph = Paragraph::new(text)
            .block(Block::default().title("Confirm").borders(Borders::ALL).border_style(self.theme.primary))
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, area);
    }

    async fn draw_profile_edit(&mut self, f: &mut Frame, area: Rect, state: &AppState, id: Uuid) {
        if let Some(profile) = state.profile_manager.get(id).await {
            self.draw_profile_detail(f, area, state, id).await;
            // Overlay edit form - simplified for now
        }
    }

    async fn draw_import(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);

        let header = Paragraph::new(Line::from(vec![
            Span::styled("Import Profile", self.theme.title),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        self.action_handler.import_path.set_focused(true);
        self.action_handler.import_path.render(f, chunks[1], &self.theme);

        let hint = Paragraph::new("Enter path to dotfiles directory or profile.toml")
            .style(self.theme.muted)
            .alignment(Alignment::Center);
        f.render_widget(hint, chunks[2]);

        self.draw_key_hints(f, chunks[3], &[
            ("Enter", "Import"),
            ("Esc", "Cancel"),
        ]);
    }

    async fn draw_export(&mut self, f: &mut Frame, area: Rect, state: &AppState, id: Uuid) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);

        let header = Paragraph::new(Line::from(vec![
            Span::styled("Export Profile", self.theme.title),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        self.action_handler.export_path.set_focused(true);
        self.action_handler.export_path.render(f, chunks[1], &self.theme);

        let hint = Paragraph::new("Enter export destination directory")
            .style(self.theme.muted)
            .alignment(Alignment::Center);
        f.render_widget(hint, chunks[2]);

        self.draw_key_hints(f, chunks[3], &[
            ("Enter", "Export"),
            ("Esc", "Cancel"),
        ]);
    }

    async fn draw_settings(&mut self, f: &mut Frame, area: Rect, state: &AppState) {
        let config = state.config_manager.get().await;
        
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);

        let header = Paragraph::new(Line::from(vec![
            Span::styled("Settings", self.theme.title),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        let settings_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
            ])
            .margin(2)
            .split(chunks[1]);

        // Theme
        self.settings_theme.set_focused(true);
        self.settings_theme.render(f, settings_chunks[0], &self.theme);

        // Shell
        self.action_handler.settings_shell = FormInput::new("Default Shell".to_string(), "fish".to_string())
            .with_value(config.default_shell.clone());
        self.action_handler.settings_shell.render(f, settings_chunks[1], &self.theme);

        // Auto backup
        let auto_backup_text = format!("Auto Backup: {}", if config.auto_backup { "Enabled" } else { "Disabled" });
        let auto_backup = Paragraph::new(auto_backup_text)
            .block(Block::default().title("Auto Backup").borders(Borders::ALL).border_style(self.theme.border))
            .style(self.theme.base);
        f.render_widget(auto_backup, settings_chunks[2]);

        // Confirm apply
        let confirm_text = format!("Confirm Before Apply: {}", if config.confirm_before_apply { "Enabled" } else { "Disabled" });
        let confirm = Paragraph::new(confirm_text)
            .block(Block::default().title("Confirm Apply").borders(Borders::ALL).border_style(self.theme.border))
            .style(self.theme.base);
        f.render_widget(confirm, settings_chunks[3]);

        self.draw_key_hints(f, chunks[2], &[
            ("↑/↓", "Change Theme"),
            ("Tab", "Next Field"),
            ("Enter", "Apply Theme"),
            ("Esc", "Back"),
        ]);
    }

    fn draw_help(&self, f: &mut Frame, area: Rect) {
        let help_text = Text::from(vec![
            Line::from(vec![Span::styled("DotterSwapper Help", self.theme.title)]),
            Line::from(""),
            Line::from(vec![Span::styled("Global Keys", self.theme.subtitle)]),
            Line::from("  q, Ctrl+C    Quit"),
            Line::from("  ?            Toggle Help"),
            Line::from("  Esc          Go Back"),
            Line::from(""),
            Line::from(vec![Span::styled("Profile List", self.theme.subtitle)]),
            Line::from("  ↑/↓, j/k     Navigate"),
            Line::from("  Enter        View Details"),
            Line::from("  Space        Apply Profile"),
            Line::from("  n            New Profile"),
            Line::from("  i            Import Profile"),
            Line::from("  x            Export Profile"),
            Line::from("  e            Edit Profile"),
            Line::from("  d            Delete Profile"),
            Line::from("  r            Refresh"),
            Line::from("  f            Cycle Filter"),
            Line::from("  b            View Backups"),
            Line::from("  s            Settings"),
            Line::from(""),
            Line::from(vec![Span::styled("Profile Detail", self.theme.subtitle)]),
            Line::from("  Space        Apply Profile"),
            Line::from("  e            Edit Profile"),
            Line::from("  x            Export Profile"),
            Line::from("  d            Delete Profile"),
            Line::from("  l            View Logs"),
            Line::from(""),
            Line::from(vec![Span::styled("Create Profile", self.theme.subtitle)]),
            Line::from("  Enter        Next Step"),
            Line::from("  Esc          Previous Step"),
            Line::from("  ↑/↓          Select Option"),
            Line::from(""),
            Line::from(vec![Span::styled("Profile Sources", self.theme.subtitle)]),
            Line::from("  Local        Import from local directory"),
            Line::from("  Git          Clone from Git repository"),
            Line::from("  Script       Run curl | bash install script"),
            Line::from("  Archive      Download and extract tar.gz/zip"),
            Line::from(""),
            Line::from(vec![Span::styled("Features", self.theme.subtitle)]),
            Line::from("  • Symlink/copy dotfiles to $HOME"),
            Line::from("  • Pre/post apply hooks"),
            Line::from("  • Package installation (pacman, AUR, cargo, npm, pip, flatpak)"),
            Line::from("  • Automatic backups with restore"),
            Line::from("  • Multiple themes (Tokyo Night, Catppuccin, Dracula, Nord, Everforest)"),
            Line::from("  • Fish shell optimized"),
            Line::from("  • Kitty/Ghostty true color support"),
        ]);

        let paragraph = Paragraph::new(help_text)
            .block(Block::default().title("Help").borders(Borders::ALL).border_style(self.theme.border))
            .wrap(Wrap { trim: true })
            .scroll((0, 0));
        f.render_widget(paragraph, area);
    }

    async fn draw_apply_confirm(&mut self, f: &mut Frame, area: Rect, state: &AppState, id: Uuid) {
        if let Some(profile) = state.profile_manager.get(id).await {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(0),
                    Constraint::Length(3),
                ])
                .split(area);

            let header = Paragraph::new(Line::from(vec![
                Span::styled("Confirm Apply", self.theme.title),
            ]))
            .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
            .alignment(Alignment::Center);
            f.render_widget(header, chunks[0]);

            let text = Text::from(vec![
                Line::from(vec![Span::styled("Apply profile: ", self.theme.base), Span::styled(&profile.name, self.theme.title)]),
                Line::from(""),
                Line::from(vec![Span::styled("This will:", self.theme.subtitle)]),
                Line::from("  • Backup existing dotfiles"),
                Line::from("  • Install required packages"),
                Line::from("  • Run pre-apply hooks"),
                Line::from("  • Symlink/copy dotfiles"),
                Line::from("  • Run post-apply hooks"),
                Line::from(""),
                Line::from(Span::styled("Continue? (y/n)", self.theme.accent)),
            ]);

            let paragraph = Paragraph::new(text)
                .block(Block::default().title("Details").borders(Borders::ALL).border_style(self.theme.primary))
                .wrap(Wrap { trim: true })
                .alignment(Alignment::Left);
            f.render_widget(paragraph, chunks[1]);

            self.draw_key_hints(f, chunks[2], &[
                ("y/Enter", "Confirm"),
                ("n/Esc", "Cancel"),
            ]);
        }
    }

    async fn draw_apply_progress(&mut self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);

        let header = Paragraph::new(Line::from(vec![
            Span::styled("Applying Profile", self.theme.title),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        self.action_handler.apply_progress.render(f, chunks[1], &self.theme);

        // Logs
        let log_text = Text::from(
            self.action_handler.apply_logs
                .iter()
                .rev()
                .take(20)
                .rev()
                .map(|l| Line::from(Span::styled(l.clone(), self.theme.base)))
                .collect::<Vec<_>>()
        );

        let log_paragraph = Paragraph::new(log_text)
            .block(Block::default().title("Progress").borders(Borders::ALL).border_style(self.theme.border))
            .wrap(Wrap { trim: false });
        f.render_widget(log_paragraph, chunks[2]);

        self.draw_key_hints(f, chunks[3], &[
            ("Esc", "Back to List"),
            ("l", "View Full Logs"),
        ]);
    }

    async fn draw_logs(&mut self, f: &mut Frame, area: Rect, state: &AppState, id: Uuid) {
        if let Some(profile) = state.profile_manager.get(id).await {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(0),
                    Constraint::Length(1),
                ])
                .split(area);

            let header = Paragraph::new(Line::from(vec![
                Span::styled("Apply Logs: ", self.theme.title),
                Span::styled(&profile.name, self.theme.accent),
            ]))
            .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
            .alignment(Alignment::Center);
            f.render_widget(header, chunks[0]);

            // In a real implementation, we'd load logs from the profile's apply history
            let placeholder = Paragraph::new("No logs available yet. Apply the profile to generate logs.")
                .style(self.theme.muted)
                .alignment(Alignment::Center)
                .block(Block::default().borders(Borders::ALL).border_style(self.theme.border));
            f.render_widget(placeholder, chunks[1]);

            self.draw_key_hints(f, chunks[2], &[
                ("Esc", "Back"),
            ]);
        }
    }

    async fn draw_backup_list(&mut self, f: &mut Frame, area: Rect, state: &AppState) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);

        let header = Paragraph::new(Line::from(vec![
            Span::styled("Backups", self.theme.title),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        // Load backups - simplified
        let placeholder = Paragraph::new("No backups yet. Apply a profile to create backups.")
            .style(self.theme.muted)
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).border_style(self.theme.border));
        f.render_widget(placeholder, chunks[1]);

        self.draw_key_hints(f, chunks[2], &[
            ("Esc", "Back"),
        ]);
    }

    async fn draw_backup_detail(&mut self, f: &mut Frame, area: Rect, state: &AppState, id: Uuid) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);

        let header = Paragraph::new(Line::from(vec![
            Span::styled("Backup Details", self.theme.title),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(self.theme.border))
        .alignment(Alignment::Center);
        f.render_widget(header, chunks[0]);

        let placeholder = Paragraph::new("Backup detail view not yet implemented")
            .style(self.theme.muted)
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).border_style(self.theme.border));
        f.render_widget(placeholder, chunks[1]);

        self.draw_key_hints(f, chunks[2], &[
            ("Esc", "Back"),
        ]);
    }

    fn draw_modal(&self, f: &mut Frame, area: Rect) {
        if let Some(modal) = &self.action_handler.modal {
            // Center modal
            let modal_area = Rect {
                x: area.width / 4,
                y: area.height / 3,
                width: area.width / 2,
                height: area.height / 3,
            };

            let text = Text::from(vec![
                Line::from(""),
                Line::from(Span::styled(&modal.message, self.theme.base)),
                Line::from(""),
            ]);

            let block = Block::default()
                .title(Span::styled(&modal.title, self.theme.title))
                .borders(Borders::ALL)
                .border_style(self.theme.primary)
                .style(self.theme.base);

            let paragraph = Paragraph::new(text)
                .block(block)
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true });

            f.render_widget(Clear, modal_area);
            f.render_widget(paragraph, modal_area);

            // Buttons
            let button_area = Rect {
                x: modal_area.x + 2,
                y: modal_area.y + modal_area.height - 3,
                width: modal_area.width - 4,
                height: 1,
            };

            let button_spans: Vec<Span> = modal
                .buttons
                .iter()
                .enumerate()
                .flat_map(|(i, btn)| {
                    let style = if i == modal.selected {
                        self.theme.highlight
                    } else {
                        self.theme.base
                    };
                    vec![
                        Span::styled("  ", self.theme.base),
                        Span::styled(format!("[{}]", btn), style),
                    ]
                })
                .collect();

            let buttons = Paragraph::new(Line::from(button_spans))
                .alignment(Alignment::Center);
            f.render_widget(buttons, button_area);
        }
    }

    fn draw_not_found(&self, f: &mut Frame, area: Rect, message: &str) {
        let paragraph = Paragraph::new(message)
            .style(self.theme.error)
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).border_style(self.theme.border));
        f.render_widget(paragraph, area);
    }

    fn draw_key_hints(&self, f: &mut Frame, area: Rect, hints: &[(&str, &str)]) {
        let spans: Vec<Span> = hints
            .iter()
            .flat_map(|(key, desc)| {
                vec![
                    Span::styled(format!(" {} ", key), self.theme.highlight),
                    Span::styled(format!(" {}  ", desc), self.theme.muted),
                ]
            })
            .collect();

        let paragraph = Paragraph::new(Line::from(spans))
            .alignment(Alignment::Center)
            .style(self.theme.base);
        f.render_widget(paragraph, area);
    }
}
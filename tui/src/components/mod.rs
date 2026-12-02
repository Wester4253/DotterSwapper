//! Reusable UI components for the TUI

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::theme::Theme;
use dotterswapper_core::{Profile, ProfileSource, ProfileConfig, PackageList, Hook};

/// A styled list component with selection support
pub struct StyledList<'a> {
    pub items: Vec<ListItem<'a>>,
    pub state: ListState,
    pub title: Option<String>,
    pub show_border: bool,
    pub highlight_symbol: &'a str,
}

impl<'a> StyledList<'a> {
    pub fn new(items: Vec<ListItem<'a>>) -> Self {
        let mut state = ListState::default();
        if !items.is_empty() {
            state.select(Some(0));
        }
        Self {
            items,
            state,
            title: None,
            show_border: true,
            highlight_symbol: "▶ ",
        }
    }

    pub fn with_title(mut self, title: String) -> Self {
        self.title = Some(title);
        self
    }

    pub fn with_border(mut self, show: bool) -> Self {
        self.show_border = show;
        self
    }

    pub fn with_highlight_symbol(mut self, symbol: &'a str) -> Self {
        self.highlight_symbol = symbol;
        self
    }

    pub fn select_next(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i + 1 >= self.items.len() {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn select_prev(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i == 0 {
                    self.items.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn selected(&self) -> Option<usize> {
        self.state.selected()
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let block = if self.show_border {
            let mut block = Block::default().borders(Borders::ALL).border_style(theme.border);
            if let Some(title) = &self.title {
                block = block.title(Span::styled(title.clone(), theme.title));
            }
            Some(block)
        } else {
            None
        };

        let list = List::new(self.items.clone())
            .highlight_style(theme.selected)
            .highlight_symbol(self.highlight_symbol)
            .block(block.unwrap_or_default());

        f.render_stateful_widget(list, area, &mut self.state);
    }
}

/// A form input field
pub struct FormInput {
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub focused: bool,
    pub secret: bool,
}

impl FormInput {
    pub fn new(label: String, placeholder: String) -> Self {
        Self {
            label,
            value: String::new(),
            placeholder,
            focused: false,
            secret: false,
        }
    }

    pub fn with_value(mut self, value: String) -> Self {
        self.value = value;
        self
    }

    pub fn with_secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn handle_char(&mut self, c: char) {
        self.value.push(c);
    }

    pub fn handle_backspace(&mut self) {
        self.value.pop();
    }

    pub fn display_value(&self) -> String {
        if self.secret {
            "•".repeat(self.value.len())
        } else if self.value.is_empty() {
            self.placeholder.clone()
        } else {
            self.value.clone()
        }
    }

    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let display = self.display_value();
        let style = if self.value.is_empty() && !self.focused {
            theme.muted
        } else if self.focused {
            theme.base
        } else {
            theme.muted
        };

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(if self.focused { theme.primary } else { theme.border })
            .title(Span::styled(&self.label, theme.subtitle));

        let paragraph = Paragraph::new(display).style(style).block(block);
        f.render_widget(paragraph, area);
    }
}

/// A form select dropdown
pub struct FormSelect<T> {
    pub label: String,
    pub options: Vec<(String, T)>,
    pub selected: usize,
    pub focused: bool,
}

impl<T: Clone> FormSelect<T> {
    pub fn new(label: String, options: Vec<(String, T)>) -> Self {
        Self {
            label,
            options,
            selected: 0,
            focused: false,
        }
    }

    pub fn with_selected(mut self, index: usize) -> Self {
        self.selected = index.min(self.options.len().saturating_sub(1));
        self
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn select_next(&mut self) {
        if !self.options.is_empty() {
            self.selected = (self.selected + 1) % self.options.len();
        }
    }

    pub fn select_prev(&mut self) {
        if !self.options.is_empty() {
            self.selected = if self.selected == 0 {
                self.options.len() - 1
            } else {
                self.selected - 1
            };
        }
    }

    pub fn selected_value(&self) -> Option<&T> {
        self.options.get(self.selected).map(|(_, v)| v)
    }

    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(if self.focused { theme.primary } else { theme.border })
            .title(Span::styled(&self.label, theme.subtitle));

        let items: Vec<ListItem> = self
            .options
            .iter()
            .enumerate()
            .map(|(i, (label, _))| {
                let style = if i == self.selected && self.focused {
                    theme.selected
                } else if i == self.selected {
                    theme.base
                } else {
                    theme.muted
                };
                ListItem::new(Line::from(Span::styled(label.clone(), style)))
            })
            .collect();

        let list = List::new(items)
            .highlight_style(theme.selected)
            .highlight_symbol("▶ ")
            .block(block);

        let mut state = ListState::default();
        state.select(Some(self.selected));
        f.render_stateful_widget(list, area, &mut state);
    }
}

/// A progress bar component
pub struct ProgressBar {
    pub label: String,
    pub progress: f32, // 0.0 to 1.0
    pub show_percentage: bool,
}

impl ProgressBar {
    pub fn new(label: String) -> Self {
        Self {
            label,
            progress: 0.0,
            show_percentage: true,
        }
    }

    pub fn set_progress(&mut self, progress: f32) {
        self.progress = progress.clamp(0.0, 1.0);
    }

    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let bar_width = area.width.saturating_sub(4) as f32;
        let filled_width = (bar_width * self.progress) as u16;
        let empty_width = bar_width as u16 - filled_width;

        let filled = "█".repeat(filled_width as usize);
        let empty = "░".repeat(empty_width as usize);

        let percentage = if self.show_percentage {
            format!(" {:.0}%", self.progress * 100.0)
        } else {
            String::new()
        };

        let line = Line::from(vec![
            Span::styled(&self.label, theme.base),
            Span::styled(" ", theme.base),
            Span::styled(filled, theme.success),
            Span::styled(empty, theme.muted),
            Span::styled(percentage, theme.accent),
        ]);

        let paragraph = Paragraph::new(line).alignment(Alignment::Left);
        f.render_widget(paragraph, area);
    }
}

/// A keybinding hint bar
pub struct KeyHintBar {
    pub hints: Vec<(String, String)>, // (key, description)
}

impl KeyHintBar {
    pub fn new(hints: Vec<(String, String)>) -> Self {
        Self { hints }
    }

    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let spans: Vec<Span> = self
            .hints
            .iter()
            .flat_map(|(key, desc)| {
                vec![
                    Span::styled(format!(" {} ", key), theme.highlight),
                    Span::styled(format!(" {}  ", desc), theme.muted),
                ]
            })
            .collect();

        let paragraph = Paragraph::new(Line::from(spans))
            .alignment(Alignment::Center)
            .style(theme.base);
        f.render_widget(paragraph, area);
    }
}

/// A detail view for profiles
pub struct ProfileDetailView;

impl ProfileDetailView {
    pub fn render(f: &mut Frame, area: Rect, profile: &Profile, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),  // Header
                Constraint::Min(0),     // Details
            ])
            .split(area);

        // Header
        let status_style = if profile.is_active {
            theme.success
        } else {
            theme.muted
        };
        let status_text = if profile.is_active { "● ACTIVE" } else { "○ INACTIVE" };

        let header = Paragraph::new(Line::from(vec![
            Span::styled(&profile.name, theme.title),
            Span::styled("  ", theme.base),
            Span::styled(status_text, status_style),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(theme.border));
        f.render_widget(header, chunks[0]);

        // Details
        let details_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),  // Source
                Constraint::Length(3),  // Description
                Constraint::Min(0),     // Config summary
            ])
            .margin(1)
            .split(chunks[1]);

        // Source
        let source_text = match &profile.source {
            ProfileSource::Local { path } => format!("📁 Local: {}", path.display()),
            ProfileSource::Git { url, branch, subdir } => {
                let b = branch.as_deref().unwrap_or("main");
                let s = subdir.as_deref().unwrap_or("");
                format!("🌿 Git: {} @ {} {}", url, b, s)
            }
            ProfileSource::Script { url, args } => {
                let a = args.as_deref().unwrap_or("");
                format!("📜 Script: {} {}", url, a)
            }
            ProfileSource::Archive { url, strip_components } => {
                format!("📦 Archive: {} (strip: {})", url, strip_components.unwrap_or(1))
            }
        };

        let source = Paragraph::new(source_text)
            .style(theme.base)
            .block(Block::default().title("Source").borders(Borders::ALL).border_style(theme.border));
        f.render_widget(source, details_chunks[0]);

        // Description
        let desc = Paragraph::new(profile.description.as_deref().unwrap_or("No description"))
            .style(theme.muted)
            .block(Block::default().title("Description").borders(Borders::ALL).border_style(theme.border))
            .wrap(Wrap { trim: true });
        f.render_widget(desc, details_chunks[1]);

        // Config summary
        let config = &profile.config;
        let config_text = format!(
            "Links: {} | Copies: {} | Dirs: {} | Pre-hooks: {} | Post-hooks: {} | Packages: pacman({}) aur({}) cargo({}) npm({}) pip({}) flatpak({})",
            config.links.len(),
            config.copies.len(),
            config.dirs.len(),
            config.pre_hooks.len(),
            config.post_hooks.len(),
            config.packages.pacman.len(),
            config.packages.aur.len(),
            config.packages.cargo.len(),
            config.packages.npm.len(),
            config.packages.pip.len(),
            config.packages.flatpak.len(),
        );

        let config_widget = Paragraph::new(config_text)
            .style(theme.base)
            .block(Block::default().title("Configuration").borders(Borders::ALL).border_style(theme.border))
            .wrap(Wrap { trim: true });
        f.render_widget(config_widget, details_chunks[2]);
    }
}

/// A modal dialog component
pub struct Modal {
    pub title: String,
    pub content: Text<'static>,
    pub buttons: Vec<String>,
    pub selected_button: usize,
}

impl Modal {
    pub fn new(title: String, content: Text<'static>) -> Self {
        Self {
            title,
            content,
            buttons: vec!["OK".to_string(), "Cancel".to_string()],
            selected_button: 0,
        }
    }

    pub fn with_buttons(mut self, buttons: Vec<String>) -> Self {
        self.buttons = buttons;
        self
    }

    pub fn select_next(&mut self) {
        if !self.buttons.is_empty() {
            self.selected_button = (self.selected_button + 1) % self.buttons.len();
        }
    }

    pub fn select_prev(&mut self) {
        if !self.buttons.is_empty() {
            self.selected_button = if self.selected_button == 0 {
                self.buttons.len() - 1
            } else {
                self.selected_button - 1
            };
        }
    }

    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        // Clear background
        f.render_widget(Clear, area);

        let block = Block::default()
            .title(Span::styled(&self.title, theme.title))
            .borders(Borders::ALL)
            .border_style(theme.primary)
            .style(theme.base);

        let inner = block.inner(area);
        f.render_widget(block, area);

        // Content
        let content_area = Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: inner.height.saturating_sub(3),
        };
        let paragraph = Paragraph::new(self.content.clone())
            .style(theme.base)
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Left);
        f.render_widget(paragraph, content_area);

        // Buttons
        let button_area = Rect {
            x: inner.x,
            y: inner.y + inner.height.saturating_sub(2),
            width: inner.width,
            height: 2,
        };

        let button_spans: Vec<Span> = self
            .buttons
            .iter()
            .enumerate()
            .flat_map(|(i, btn)| {
                let style = if i == self.selected_button {
                    theme.highlight
                } else {
                    theme.base
                };
                vec![
                    Span::styled("  ", theme.base),
                    Span::styled(format!("[{}]", btn), style),
                ]
            })
            .collect();

        let buttons = Paragraph::new(Line::from(button_spans))
            .alignment(Alignment::Center);
        f.render_widget(buttons, button_area);
    }
}

/// A log viewer component
pub struct LogViewer {
    pub lines: Vec<String>,
    pub scroll: usize,
    pub follow: bool,
}

impl LogViewer {
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            scroll: 0,
            follow: true,
        }
    }

    pub fn add_line(&mut self, line: String) {
        self.lines.push(line);
        if self.follow && self.lines.len() > 1000 {
            self.lines.drain(0..500);
        }
    }

    pub fn set_follow(&mut self, follow: bool) {
        self.follow = follow;
    }

    pub fn scroll_up(&mut self, amount: usize) {
        self.scroll = self.scroll.saturating_sub(amount);
        self.follow = false;
    }

    pub fn scroll_down(&mut self, amount: usize, visible_height: usize) {
        let max_scroll = self.lines.len().saturating_sub(visible_height);
        self.scroll = (self.scroll + amount).min(max_scroll);
        if self.scroll >= max_scroll {
            self.follow = true;
        }
    }

    pub fn render(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let visible_lines: Vec<Line> = self
            .lines
            .iter()
            .skip(self.scroll)
            .take(area.height as usize)
            .map(|l| Line::from(Span::styled(l.clone(), theme.base)))
            .collect();

        let paragraph = Paragraph::new(visible_lines)
            .style(theme.base)
            .block(
                Block::default()
                    .title("Logs")
                    .borders(Borders::ALL)
                    .border_style(theme.border),
            )
            .wrap(Wrap { trim: false });
        f.render_widget(paragraph, area);
    }
}
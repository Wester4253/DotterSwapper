//! Event handling for the TUI

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

pub struct EventHandler {
    pub mouse_enabled: bool,
}

impl EventHandler {
    pub fn new() -> Self {
        Self {
            mouse_enabled: true,
        }
    }

    pub fn parse_key(&self, key: KeyEvent) -> KeyAction {
        match (key.code, key.modifiers) {
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => KeyAction::Quit,
            (KeyCode::Char('q'), _) => KeyAction::Quit,
            (KeyCode::Esc, _) => KeyAction::Back,
            (KeyCode::Enter, _) => KeyAction::Select,
            (KeyCode::Tab, _) => KeyAction::NextField,
            (KeyCode::BackTab, _) => KeyAction::PrevField,
            (KeyCode::Up, _) => KeyAction::Up,
            (KeyCode::Down, _) => KeyAction::Down,
            (KeyCode::Left, _) => KeyAction::Left,
            (KeyCode::Right, _) => KeyAction::Right,
            (KeyCode::PageUp, _) => KeyAction::PageUp,
            (KeyCode::PageDown, _) => KeyAction::PageDown,
            (KeyCode::Home, _) => KeyAction::Home,
            (KeyCode::End, _) => KeyAction::End,
            (KeyCode::Char('/'), _) => KeyAction::Search,
            (KeyCode::Char('?'), _) => KeyAction::Help,
            (KeyCode::Char('n'), _) => KeyAction::New,
            (KeyCode::Char('e'), _) => KeyAction::Edit,
            (KeyCode::Char('d'), _) => KeyAction::Delete,
            (KeyCode::Char('i'), _) => KeyAction::Import,
            (KeyCode::Char('x'), _) => KeyAction::Export,
            (KeyCode::Char('r'), _) => KeyAction::Refresh,
            (KeyCode::Char(' '), _) => KeyAction::Toggle,
            (KeyCode::Char('l'), _) => KeyAction::Logs,
            (KeyCode::Char('s'), _) => KeyAction::Settings,
            (KeyCode::Char('a'), _) => KeyAction::Apply,
            (KeyCode::Char('b'), _) => KeyAction::Backups,
            (KeyCode::Char('h'), _) => KeyAction::Left,
            (KeyCode::Char('j'), _) => KeyAction::Down,
            (KeyCode::Char('k'), _) => KeyAction::Up,
            (KeyCode::Char('l'), _) => KeyAction::Right,
            (KeyCode::F(1), _) => KeyAction::Help,
            (KeyCode::F(2), _) => KeyAction::ProfileList,
            (KeyCode::F(3), _) => KeyAction::Settings,
            (KeyCode::F(4), _) => KeyAction::Backups,
            (KeyCode::Delete, _) => KeyAction::Delete,
            (KeyCode::Backspace, _) => KeyAction::Backspace,
            (KeyCode::Char(c), _) => KeyAction::Char(c),
            _ => KeyAction::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    None,
    Quit,
    Back,
    Select,
    NextField,
    PrevField,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Search,
    Help,
    New,
    Edit,
    Delete,
    Import,
    Export,
    Refresh,
    Toggle,
    Logs,
    Settings,
    Apply,
    Backups,
    ProfileList,
    Char(char),
    Backspace,
}

impl KeyAction {
    pub fn is_movement(&self) -> bool {
        matches!(
            self,
            KeyAction::Up
                | KeyAction::Down
                | KeyAction::Left
                | KeyAction::Right
                | KeyAction::PageUp
                | KeyAction::PageDown
                | KeyAction::Home
                | KeyAction::End
        )
    }

    pub fn is_action(&self) -> bool {
        matches!(
            self,
            KeyAction::Select
                | KeyAction::New
                | KeyAction::Edit
                | KeyAction::Delete
                | KeyAction::Import
                | KeyAction::Export
                | KeyAction::Refresh
                | KeyAction::Toggle
                | KeyAction::Logs
                | KeyAction::Settings
                | KeyAction::Apply
                | KeyAction::Backups
                | KeyAction::ProfileList
        )
    }
}
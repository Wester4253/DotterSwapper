# DotterSwapper

A polished, modern, adaptable dotfiles manager for Arch Linux systems. Swap between different dotfiles configurations with ease.

## Features

- **Multiple Profile Sources**: Import from local directories, Git repositories, curl|bash scripts, or archives
- **Automatic Backups**: Creates backups before applying profiles with one-click restore
- **Package Management**: Auto-installs packages (pacman, AUR, cargo, npm, pip, flatpak)
- **Hooks System**: Pre and post-apply hooks for custom setup
- **Two Interfaces**: 
  - **TUI** - Optimized for kitty/ghostty with true color support
  - **GUI** - Fast, native egui-based interface
- **Themes**: Tokyo Night, Catppuccin Mocha, Dracula, Nord, Everforest
- **Fish Shell Optimized**: Native fish shell support
- **Zero Config**: Works out of the box with sensible defaults

## Screenshots

### TUI
```
┌─────────────────────────────────────────────────────────────┐
│ DotterSwapper                    Profiles (3)               │
├─────────────────────────────────────────────────────────────┤
│ ▶ ● end4-pC              [Local]                            │
│   ○ hyprland-dots        [Git]                              │
│   ○ nixos-config         [Script]                           │
├─────────────────────────────────────────────────────────────┤
│ Active: end4-pC | Total: 3                                  │
├─────────────────────────────────────────────────────────────┤
│ ↑/↓ Navigate  Enter View  Space Apply  n New  i Import  q Quit│
└─────────────────────────────────────────────────────────────┘
```

### GUI
Modern, responsive interface with sidebar navigation, profile cards, and detailed views.

## Installation

### Prerequisites

- Arch Linux (or Arch-based distro)
- Rust 1.75+ (install via `rustup`)
- For TUI: kitty or ghostty terminal (recommended)
- For GUI: Any Wayland/X11 compositor

### Build from Source

```bash
# Clone the repository
git clone https://github.com/yourusername/dotterswapper
cd dotterswapper

# Build both TUI and GUI
cargo build --release --workspace

# Or build individually
cargo build --release -p dotterswapper-tui
cargo build --release -p dotterswapper-gui
```

### Install Binaries

```bash
# Install to ~/.cargo/bin
cargo install --path ./tui
cargo install --path ./gui

# Or copy manually
cp target/release/dotterswapper-tui ~/.local/bin/
cp target/release/dotterswapper-gui ~/.local/bin/
```

## Usage

### TUI

```bash
# Launch interactive TUI
dotterswapper-tui

# Headless mode - apply a profile and exit
dotterswapper-tui --apply my-profile

# Apply specific profile by ID
dotterswapper-tui --apply --profile 550e8400-e29b-41d4-a716-446655440000

# Debug mode
dotterswapper-tui --debug
```

#### TUI Keybindings

| Key | Action |
|-----|--------|
| `↑/↓` or `j/k` | Navigate profiles |
| `Enter` | View profile details |
| `Space` | Apply selected profile |
| `n` | Create new profile |
| `i` | Import profile |
| `x` | Export profile |
| `e` | Edit profile |
| `d` | Delete profile |
| `r` | Refresh |
| `f` | Cycle filter |
| `b` | View backups |
| `s` | Settings |
| `?` | Help |
| `q` / `Ctrl+C` | Quit |

### GUI

```bash
# Launch GUI
dotterswapper-gui

# Start minimized (if implemented)
dotterswapper-gui --minimized

# Debug mode
dotterswapper-gui --debug
```

## Profile Sources

### Local Directory
```bash
# Import from local path
dotterswapper-tui  # Press 'i' and enter path
# Or via GUI: Import button -> Browse
```

### Git Repository
```bash
# Creates profile from Git repo
# Supports: GitHub, GitLab, Bitbucket, self-hosted
# Example: https://github.com/user/dotfiles
# Optional: branch, subdirectory
```

### Install Script (curl | bash)
```bash
# Runs a remote install script
# Example: https://example.com/install.sh
# Optional: arguments to pass to script
```

### Archive
```bash
# Downloads and extracts tar.gz or zip
# Example: https://example.com/dotfiles.tar.gz
# Strips leading directory component by default
```

## Configuration

### Profile Configuration (dotterswapper.toml)

Place a `dotterswapper.toml` in your dotfiles root:

```toml
# Files/directories to symlink (source -> target relative to $HOME)
links = {
    ".config/hypr" = ".config/hypr",
    ".config/waybar" = ".config/waybar",
    ".zshrc" = ".zshrc",
    "scripts" = ".local/bin",
}

# Files to copy instead of symlink
copies = {
    ".gitconfig.local" = ".gitconfig",
}

# Directories to create
dirs = [
    ".local/share/fonts",
    ".config/fish",
]

# Pre-apply hooks
pre_hooks = [
    { name = "Backup configs", command = "cp -r ~/.config ~/.config.backup", shell = "fish" },
]

# Post-apply hooks
post_hooks = [
    { name = "Reload waybar", command = "pkill waybar && waybar &", shell = "fish" },
    { name = "Update font cache", command = "fc-cache -f", shell = "fish", continue_on_error = true },
]

# Packages to install
packages = {
    pacman = ["hyprland", "waybar", "kitty", "fish"],
    aur = ["hyprpaper", "waybar-module-pacman-updates"],
    cargo = ["starship", "zoxide"],
    npm = ["@antfu/ni"],
    pip = ["pywal"],
    flatpak = ["org.gnome.TextEditor"],
}

# Environment variables
env_vars = {
    "EDITOR" = "nvim",
    "TERMINAL" = "kitty",
}

# Files to backup before applying
backup_patterns = [
    "*.bak",
    "*.backup",
]

# Ignore patterns (glob)
ignore = [
    ".git",
    "*.md",
    "LICENSE",
]
```

### App Configuration

Config file: `~/.config/dotterswapper/config.toml`

```toml
profiles_dir = "~/.local/share/dotterswapper/profiles"
backups_dir = "~/.local/share/dotterswapper/backups"
temp_dir = "~/.local/share/dotterswapper/temp"
default_shell = "fish"
auto_backup = true
backup_retention_days = 30
parallel_hooks = false
confirm_before_apply = true
show_diff = true

[theme]
name = "tokyo-night"

[keybindings]
quit = "q"
apply = "Enter"
back = "Esc"
help = "?"
search = "/"
new_profile = "n"
edit_profile = "e"
delete_profile = "d"
import = "i"
export = "x"
refresh = "r"
toggle_active = "Space"
view_logs = "l"
settings = "s"
```

## Themes

| Theme | Preview |
|-------|---------|
| Tokyo Night | ![Tokyo Night](https://raw.githubusercontent.com/folke/tokyonight.nvim/main/extras/screenshot.png) |
| Catppuccin Mocha | ![Catppuccin](https://github.com/catppuccin/catppuccin/raw/main/assets/palette/mocha.png) |
| Dracula | ![Dracula](https://draculatheme.com/assets/img/dracula.png) |
| Nord | ![Nord](https://www.nordtheme.com/img/nord.png) |
| Everforest | ![Everforest](https://github.com/sainnhe/everforest/raw/master/screenshots/everforest.png) |

Switch themes in Settings or via TUI keybinding `s`.

## Backup & Restore

### Automatic Backups
- Created before every profile apply
- Stored in `~/.local/share/dotterswapper/backups/`
- Retained for 30 days (configurable)

### Manual Restore
```bash
# TUI: Press 'b' to view backups, select and restore
# GUI: Click Backups in sidebar, select and restore
```

### Backup Structure
```
backups/
└── <backup-id>/
    ├── backup_info.toml
    ├── .config/
    │   └── hypr/
    ├── .zshrc
    └── ...
```

## Architecture

```
dotterswapper/
├── core/           # Shared library (profile management, apply logic)
├── tui/            # Terminal UI (ratatui + crossterm)
└── gui/            # Graphical UI (egui + eframe)
```

### Core Components

- **ProfileManager**: CRUD operations, import/export, source fetching
- **ProfileApplier**: Applies profiles with backups, hooks, packages
- **ConfigManager**: Application configuration persistence

## Development

### Project Structure
```
├── Cargo.toml              # Workspace root
├── core/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs          # Public API
│       ├── error.rs        # Error types
│       ├── models.rs       # Data models
│       ├── profile_manager.rs
│       ├── applier.rs
│       └── config.rs
├── tui/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs         # Entry point
│       ├── ui/             # Rendering
│       ├── components/     # Reusable components
│       ├── screens/        # Screen definitions
│       ├── theme/          # Theme system
│       ├── events/         # Input handling
│       └── actions/        # Business logic
└── gui/
    ├── Cargo.toml
    └── src/
        ├── main.rs         # Entry point
        ├── app.rs          # Main app logic
        ├── theme.rs        # Theme system
        ├── widgets/        # Reusable widgets
        ├── screens/        # Screen implementations
        └── dialogs/        # Dialog components
```

### Running Tests

```bash
# Unit tests
cargo test --workspace

# Integration tests
cargo test --workspace -- --test-threads=1
```

### Code Style

```bash
# Format
cargo fmt --workspace

# Lint
cargo clippy --workspace -- -D warnings
```

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a pull request

## License

MIT License - see LICENSE file for details.

## Acknowledgments

- [ratatui](https://github.com/ratatui/ratatui) - TUI framework
- [egui](https://github.com/emilk/egui) - GUI framework
- [Tokyo Night](https://github.com/folke/tokyonight.nvim) - Theme inspiration
- [Catppuccin](https://github.com/catppuccin/catppuccin) - Theme inspiration

## Roadmap

- [ ] Profile templates for popular setups (Hyprland, NixOS, etc.)
- [ ] Sync profiles across machines via Git
- [ ] Web UI for remote management
- [ ] Plugin system for custom hooks
- [ ] Profile diffing and merging
- [ ] Automatic profile detection from running system
- [ ] Nix flake integration
- [ ] Flatpak/Snap package support improvements
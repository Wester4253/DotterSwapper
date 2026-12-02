# DotterSwapper Skill

**Agent-native skill for discovering, importing, and managing dotfiles configurations with DotterSwapper.**

## Overview

This skill enables AI agents to:
- **Discover** existing dotfiles configurations on the system (bare repos, stow, chezmoi, dotbot, custom)
- **Analyze** configuration structure and extract metadata
- **Create** DotterSwapper profiles automatically
- **Manage** profiles (apply, backup, restore, export)
- **Sync** profiles across machines via Git

## Installation

### Via DotterSwapper Installer (Recommended)
```bash
# The skill is automatically installed with DotterSwapper
./build.sh && ./target/release/dotterswapper-tui --install-skill
```

### Manual Installation
```bash
# For Otto/Pi agents
otto skill install dotterswapper

# For Pi Coding Agent
pi skill add dotterswapper

# For Codex/Claude
# Copy skill directory to your agent's skill path
cp -r skill/dotterswapper ~/.local/share/agents/skills/
```

## Commands

### Discovery Commands

| Command | Description |
|---------|-------------|
| `dotterswapper discover` | Scan system for dotfiles configurations |
| `dotterswapper discover --deep` | Deep scan including hidden directories |
| `dotterswapper discover --format=json` | Output as JSON for agent consumption |
| `dotterswapper discover --type=stow` | Filter by dotfiles manager type |

### Profile Creation

| Command | Description |
|---------|-------------|
| `dotterswapper profile create --from-path <path>` | Create profile from discovered path |
| `dotterswapper profile create --from-git <url>` | Create profile from Git repository |
| `dotterswapper profile create --from-script <url>` | Create profile from install script |
| `dotterswapper profile create --auto <name>` | Auto-detect and create from best match |

### Profile Management

| Command | Description |
|---------|-------------|
| `dotterswapper profile list` | List all profiles |
| `dotterswapper profile apply <name>` | Apply a profile |
| `dotterswapper profile backup <name>` | Create backup |
| `dotterswapper profile restore <backup-id>` | Restore from backup |
| `dotterswapper profile export <name> <dest>` | Export profile |
| `dotterswapper profile delete <name>` | Delete profile |

### Agent Workflows

| Command | Description |
|---------|-------------|
| `dotterswapper agent scan-and-import` | Full scan → analyze → create profiles |
| `dotterswapper agent sync-profiles` | Sync profiles to/from Git remote |
| `dotterswapper agent recommend <context>` | Recommend profiles for context (laptop, server, etc.) |

## Discovered Configuration Types

The skill automatically detects:

### 1. Bare Git Repositories
```bash
# ~/.dotfiles (bare repo)
# ~/.cfg (bare repo)
# ~/dotfiles (bare repo)
```

### 2. Stow-Managed
```bash
# ~/.local/share/stow/*
# ~/dotfiles/* (directories with stow structure)
```

### 3. Chezmoi
```bash
# ~/.local/share/chezmoi/
# ~/.config/chezmoi/
```

### 4. Dotbot
```bash
# ~/dotfiles/install.conf.yaml
# ~/dotfiles/dotbot/
```

### 5. YADM
```bash
# ~/.config/yadm/
```

### 6. Custom/Ad-hoc
```bash
# ~/.config/* (symlinked)
# ~/scripts/
# ~/bin/
```

## Output Format

### JSON Output (for agent consumption)
```json
{
  "discovered": [
    {
      "path": "/home/user/.dotfiles",
      "type": "bare-git",
      "name": "dotfiles",
      "description": "Personal dotfiles - Hyprland, Fish, Kitty",
      "structure": {
        "links": 47,
        "copies": 3,
        "dirs": 12,
        "hooks": 8,
        "packages": {
          "pacman": 34,
          "aur": 12,
          "cargo": 8
        }
      },
      "metadata": {
        "last_commit": "2024-01-15T10:30:00Z",
        "branch": "main",
        "remote": "github.com/user/dotfiles",
        "size_mb": 15.2
      },
      "confidence": 0.95
    }
  ],
  "scan_time_ms": 1240,
  "total_found": 3
}
```

## Agent Integration Examples

### Otto Agent
```python
# In your agent workflow
result = await agent.run_skill("dotterswapper", "discover", {"deep": true})
for config in result.discovered:
    if config.confidence > 0.8:
        await agent.run_skill("dotterswapper", "profile create", {
            "from_path": config.path,
            "name": config.name
        })
```

### Pi Coding Agent
```bash
# In Pi chat
"Use dotterswapper to scan my system for dotfiles and create profiles for each one"
```

### Codex/Claude
```bash
# Direct CLI usage
dotterswapper discover --format=json | jq '.discovered[] | select(.confidence > 0.8) | .path' | xargs -I {} dotterswapper profile create --from-path {}
```

## Configuration

### Skill Config (`~/.config/dotterswapper/skill.toml`)
```toml
[discovery]
scan_paths = [
    "~/.dotfiles",
    "~/.cfg",
    "~/dotfiles",
    "~/.local/share/chezmoi",
    "~/.config/yadm",
    "~/.local/share/stow"
]
deep_scan = false
follow_symlinks = true
max_depth = 3

[analysis]
extract_packages = true
extract_hooks = true
detect_wm = true  # Hyprland, i3, sway, etc.
detect_shell = true  # fish, zsh, bash
detect_editor = true  # nvim, vim, helix

[profile_creation]
auto_name = true
auto_description = true
include_packages = true
include_hooks = true
default_shell = "fish"

[sync]
git_remote = "origin"
auto_push = false
auto_pull = false
```

## Events

The skill emits events for agent coordination:

| Event | Payload |
|-------|---------|
| `dotterswapper.discovered` | `{ configs: [...], count: N }` |
| `dotterswapper.profile.created` | `{ profile_id, name, source }` |
| `dotterswapper.profile.applied` | `{ profile_id, success, duration_ms }` |
| `dotterswapper.backup.created` | `{ backup_id, profile_id, size_bytes }` |
| `dotterswapper.sync.completed` | `{ pushed, pulled, conflicts }` |

## Permissions Required

- Read access to home directory (`~/`)
- Read access to `.config`, `.local`, `.dotfiles`, etc.
- Write access to DotterSwapper data directory (`~/.local/share/dotterswapper/`)
- Execute access to `dotterswapper-tui` binary
- Optional: Git credentials for sync operations

## Troubleshooting

### Skill Not Found
```bash
# Verify installation
dotterswapper --version
dotterswapper skill info

# Reinstall skill
dotterswapper --install-skill
```

### Discovery Fails
```bash
# Debug discovery
dotterswapper discover --debug --format=json

# Check permissions
ls -la ~/.dotfiles ~/.cfg ~/dotfiles
```

### Profile Creation Fails
```bash
# Validate source
dotterswapper profile validate --from-path ~/.dotfiles

# Check DotterSwapper logs
dotterswapper-tui --debug 2>&1 | grep -i profile
```

## Examples

### Example 1: Full System Scan & Import
```bash
# Discover all configurations
dotterswapper discover --deep --format=json > discovered.json

# Import high-confidence configs
jq -r '.discovered[] | select(.confidence > 0.8) | .path' discovered.json | while read path; do
    name=$(basename "$path")
    dotterswapper profile create --from-path "$path" --name "$name"
done
```

### Example 2: Agent Workflow for New Machine
```bash
# 1. Scan current machine
dotterswapper discover --deep --format=json > current.json

# 2. Export all profiles
dotterswapper profile list --format=json | jq -r '.[].name' | while read name; do
    dotterswapper profile export "$name" ~/dotterswapper-export/
done

# 3. On new machine, import and apply
dotterswapper profile import ~/dotterswapper-export/*
dotterswapper profile apply "main-workstation"
```

### Example 3: Rice Collection Management
```bash
# Find all Hyprland rices
dotterswapper discover --type=custom --filter="wm:hyprland" --format=json

# Create profiles for each rice
dotterswapper agent scan-and-import --tag "rice" --filter="wm:hyprland"

# List rice profiles
dotterswapper profile list --tag rice
```

## Version History

| Version | Changes |
|---------|---------|
| 0.1.0 | Initial release - discovery, profile creation, management |

## License

MIT License - same as DotterSwapper
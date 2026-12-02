# Agent Workflow Guide for DotterSwapper

This document explains how AI agents (Otto, Pi, Codex, Claude, etc.) can use the DotterSwapper skill to automatically discover, import, and manage dotfiles configurations ("rices") on a system.

## Overview

The DotterSwapper skill provides a complete CLI interface that agents can use to:
1. **Discover** existing dotfiles configurations on the system
2. **Analyze** their structure and extract metadata
3. **Create** DotterSwapper profiles automatically
4. **Apply** profiles and manage backups

## Installation for Agents

The skill is automatically installed when running `./install_skill.sh` after building DotterSwapper. It installs to:
- **Otto**: `~/.local/share/otto/skills/dotterswapper/`
- **Pi**: `~/.config/pi/skills/dotterswapper/`
- **Codex**: `~/.codex/skills/dotterswapper/`
- **Claude**: `~/.claude/skills/dotterswapper/`
- **Generic**: `~/.local/share/dotterswapper/skill/`

## Agent Commands

### 1. Discover All Configurations
```bash
# JSON output for agent processing
dotterswapper-skill discover --deep --format=json

# Filter by type
dotterswapper-skill discover --type=bare-git --format=json
dotterswapper-skill discover --type=stow --format=json

# Custom paths
dotterswapper-skill discover --paths="~/my-dotfiles,~/other-configs"
```

**JSON Output:**
```json
{
  "discovered": [
    {
      "id": "550e8400-e29b-41d4-a716-446655440000",
      "path": "/home/user/.dotfiles",
      "config_type": "bare-git",
      "name": "dotfiles",
      "description": "Personal dotfiles - Hyprland, Fish, Kitty",
      "structure": {
        "links": 47,
        "copies": 3,
        "dirs": 12,
        "hooks": 8,
        "packages": { "pacman": 34, "aur": 12, "cargo": 8 }
      },
      "metadata": {
        "window_manager": "hyprland",
        "shell": "fish",
        "editor": "neovim",
        "terminal": "kitty",
        "bar": "waybar"
      },
      "confidence": 0.95
    }
  ],
  "count": 1
}
```

### 2. Create Profile from Discovered Config
```bash
# From local path
dotterswapper-skill profile create --from-path ~/.dotfiles --name "My Hyprland"

# From Git repo
dotterswapper-skill profile create --from-git https://github.com/user/dotfiles --branch main

# From install script
dotterswapper-skill profile create --from-script https://example.com/install.sh

# Auto-detect (scans and picks best match)
dotterswapper-skill profile create --auto "workstation"
```

### 3. Full Automated Workflow (Recommended for Agents)
```bash
# Scan system, analyze, and create profiles for all rices
dotterswapper-skill agent scan-and-import \
    --tag "rice" \
    --filter-wm hyprland \
    --filter-shell fish \
    --min-confidence 0.7

# Dry run to see what would be created
dotterswapper-skill agent scan-and-import --dry-run
```

### 4. Apply a Profile
```bash
# Interactive (with confirmation)
dotterswapper-skill profile apply "My Hyprland"

# Force (for automation)
dotterswapper-skill profile apply "My Hyprland" --force

# Dry run
dotterswapper-skill profile apply "My Hyprland" --dry-run
```

### 5. Manage Profiles
```bash
# List all
dotterswapper-skill profile list --format=json

# List with tag filter
dotterswapper-skill profile list --tag rice --format=json

# Export
dotterswapper-skill profile export "My Hyprland" ~/backups/

# Backup current state
dotterswapper-skill profile backup "My Hyprland"

# Restore from backup
dotterswapper-skill profile restore <backup-id>

# Delete
dotterswapper-skill profile delete "Old Rice" --force
```

### 6. Sync Profiles Across Machines
```bash
# Pull from remote
dotterswapper-skill agent sync-profiles --pull

# Push to remote
dotterswapper-skill agent sync-profiles --push

# Both
dotterswapper-skill agent sync-profiles --pull --push
```

### 7. Get Recommendations
```bash
# For different contexts
dotterswapper-skill agent recommend laptop --limit 3
dotterswapper-skill agent recommend server
dotterswapper-skill agent recommend gaming
dotterswapper-skill agent recommend development
```

## Agent Integration Examples

### Otto Agent Workflow
```python
# In an Otto agent task
async def setup_new_machine():
    # 1. Discover existing configurations
    result = await otto.run_skill("dotterswapper", "discover", {"deep": true})
    
    # 2. Auto-import high-confidence configs
    for config in result.discovered:
        if config.confidence > 0.8:
            await otto.run_skill("dotterswapper", "profile create", {
                "from_path": config.path,
                "name": config.name,
                "tags": ["auto-imported"]
            })
    
    # 3. Apply recommended profile for laptop
    await otto.run_skill("dotterswapper", "agent recommend", {"context": "laptop"})
    await otto.run_skill("dotterswapper", "profile apply", {"profile": "recommended"})
```

### Pi Coding Agent
```bash
# In Pi chat:
"Use dotterswapper to scan my system for all dotfiles configurations and create profiles for each one. Then apply the one that looks like a Hyprland rice with Fish shell."
```

### Codex/Claude Direct Usage
```bash
# One-liner to import all rices
dotterswapper-skill discover --deep --format=json | \
  jq -r '.discovered[] | select(.confidence > 0.8) | .path' | \
  xargs -I {} bash -c 'dotterswapper-skill profile create --from-path {} --tags rice'

# Apply specific rice
dotterswapper-skill profile apply "end4-pC"
```

## Event System for Coordination

The skill emits events that other agents can listen to:

```json
// Profile created
{
  "event_type": "dotterswapper.profile.created",
  "payload": {
    "profile_id": "uuid",
    "name": "My Hyprland",
    "source": "local"
  }
}

// Profile applied
{
  "event_type": "dotterswapper.profile.applied",
  "payload": {
    "profile_id": "uuid",
    "success": true,
    "duration_ms": 15000,
    "applied_files": 47,
    "packages_installed": 12
  }
}

// Backup created
{
  "event_type": "dotterswapper.backup.created",
  "payload": {
    "backup_id": "uuid",
    "profile_id": "uuid",
    "size_bytes": 15728640
  }
}
```

## Configuration for Agents

Agents can customize the skill behavior via `skill.toml`:

```toml
[discovery]
# Add custom scan paths
scan_paths = [
    "~/.dotfiles",
    "~/my-rice-collection",
    "/etc/skel"  # System-wide configs
]

[analysis]
# Enable/disable detection
extract_packages = true
detect_wm = true

[profile_creation]
# Customize profile creation
default_shell = "fish"
include_packages = true
```

## Rice Collection Management

For users with multiple rices (e.g., from r/unixporn):

```bash
# 1. Organize rices in a directory
mkdir -p ~/rices
# Each rice in its own subdirectory:
# ~/rices/catppuccin-hyprland/
# ~/rices/dracula-sway/
# ~/rices/nord-i3/

# 2. Scan and import all
dotterswapper-skill discover --paths="~/rices" --deep --format=json > rices.json

# 3. Import each as a profile
dotterswapper-skill agent scan-and-import \
    --paths="~/rices" \
    --tag "rice-collection" \
    --min-confidence 0.6

# 4. Switch between rices easily
dotterswapper-skill profile apply "catppuccin-hyprland"
dotterswapper-skill profile apply "dracula-sway"
```

## Troubleshooting for Agents

### Skill Not Found
```bash
# Verify installation
dotterswapper-skill info

# Reinstall
./install_skill.sh
```

### Discovery Returns Empty
```bash
# Debug with verbose output
dotterswapper-skill discover --debug --format=json

# Check common locations manually
ls -la ~/.dotfiles ~/.cfg ~/dotfiles ~/.local/share/chezmoi
```

### Profile Creation Fails
```bash
# Validate source first
dotterswapper-skill validate --path ~/.dotfiles

# Check DotterSwapper core logs
dotterswapper-tui --debug 2>&1 | grep -i profile
```

## Best Practices for Agents

1. **Always use `--format=json`** for machine-readable output
2. **Check confidence scores** - only auto-import configs with confidence > 0.8
3. **Use tags** to organize profiles (`--tag rice`, `--tag workstation`, etc.)
4. **Dry run first** - use `--dry-run` before applying
5. **Handle events** - listen for `dotterswapper.profile.applied` to confirm success
6. **Backup before apply** - the skill does this automatically when configured
7. **Sync profiles** - use `agent sync-profiles` to keep profiles in Git

## Complete Automation Example

```bash
#!/bin/bash
# auto-setup.sh - Run on new machine to restore all rices

# 1. Install DotterSwapper and skill
curl -fsSL https://github.com/user/dotterswapper/install.sh | bash
./install_skill.sh

# 2. Sync profiles from Git (if using remote storage)
dotterswapper-skill agent sync-profiles --pull

# 3. Discover any local rices
dotterswapper-skill agent scan-and-import --tag "local-rice"

# 4. Apply preferred rice based on hostname/context
HOSTNAME=$(hostname)
case $HOSTNAME in
    laptop*) dotterswapper-skill profile apply "laptop-rice" ;;
    desktop*) dotterswapper-skill profile apply "workstation-rice" ;;
    server*) dotterswapper-skill profile apply "server-rice" ;;
    *) dotterswapper-skill agent recommend laptop | head -1 | xargs dotterswapper-skill profile apply ;;
esac

echo "✅ Dotfiles setup complete!"
```
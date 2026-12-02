#!/bin/bash
# DotterSwapper Skill Installer
# Installs the agent skill for Otto, Pi, Codex, Claude, and generic agents

set -e

echo "🔧 Installing DotterSwapper Skill for AI Agents"
echo ""

# Colors
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Get the project root
PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SKILL_SOURCE="$PROJECT_ROOT/skill/dotterswapper"
BINARY_NAME="dotterswapper-skill"

print_info() { echo -e "${BLUE}[INFO]${NC} $1"; }
print_success() { echo -e "${GREEN}[SUCCESS]${NC} $1"; }
print_warning() { echo -e "${YELLOW}[WARNING]${NC} $1"; }

# Build the skill binary if needed
if [ ! -f "$PROJECT_ROOT/target/release/$BINARY_NAME" ]; then
    print_info "Building skill binary..."
    cd "$PROJECT_ROOT"
    cargo build --release -p dotterswapper-skill
fi

BINARY_PATH="$PROJECT_ROOT/target/release/$BINARY_NAME"

if [ ! -f "$BINARY_PATH" ]; then
    print_warning "Binary not found at $BINARY_PATH"
    print_info "Attempting to build..."
    cd "$PROJECT_ROOT" && cargo build --release -p dotterswapper-skill
fi

# Install for each agent platform
print_info "Installing skill for supported agents..."

# 1. Otto
OTTO_SKILL_DIR="$HOME/.local/share/otto/skills/dotterswapper"
print_info "Installing for Otto: $OTTO_SKILL_DIR"
mkdir -p "$OTTO_SKILL_DIR"
cp "$SKILL_SOURCE/SKILL.md" "$OTTO_SKILL_DIR/"
cp "$BINARY_PATH" "$OTTO_SKILL_DIR/$BINARY_NAME"
chmod +x "$OTTO_SKILL_DIR/$BINARY_NAME"
print_success "Otto skill installed"

# 2. Pi Coding Agent
PI_SKILL_DIR="$HOME/.config/pi/skills/dotterswapper"
print_info "Installing for Pi: $PI_SKILL_DIR"
mkdir -p "$PI_SKILL_DIR"
cp "$SKILL_SOURCE/SKILL.md" "$PI_SKILL_DIR/"
cp "$BINARY_PATH" "$PI_SKILL_DIR/$BINARY_NAME"
chmod +x "$PI_SKILL_DIR/$BINARY_NAME"
print_success "Pi skill installed"

# 3. Codex
CODEX_SKILL_DIR="$HOME/.codex/skills/dotterswapper"
print_info "Installing for Codex: $CODEX_SKILL_DIR"
mkdir -p "$CODEX_SKILL_DIR"
cp "$SKILL_SOURCE/SKILL.md" "$CODEX_SKILL_DIR/"
cp "$BINARY_PATH" "$CODEX_SKILL_DIR/$BINARY_NAME"
chmod +x "$CODEX_SKILL_DIR/$BINARY_NAME"
print_success "Codex skill installed"

# 4. Claude
CLAUDE_SKILL_DIR="$HOME/.claude/skills/dotterswapper"
print_info "Installing for Claude: $CLAUDE_SKILL_DIR"
mkdir -p "$CLAUDE_SKILL_DIR"
cp "$SKILL_SOURCE/SKILL.md" "$CLAUDE_SKILL_DIR/"
cp "$BINARY_PATH" "$CLAUDE_SKILL_DIR/$BINARY_NAME"
chmod +x "$CLAUDE_SKILL_DIR/$BINARY_NAME"
print_success "Claude skill installed"

# 5. Generic (DotterSwapper local)
GENERIC_SKILL_DIR="$HOME/.local/share/dotterswapper/skill"
print_info "Installing generic skill: $GENERIC_SKILL_DIR"
mkdir -p "$GENERIC_SKILL_DIR"
cp "$SKILL_SOURCE/SKILL.md" "$GENERIC_SKILL_DIR/"
cp "$BINARY_PATH" "$GENERIC_SKILL_DIR/$BINARY_NAME"
chmod +x "$GENERIC_SKILL_DIR/$BINARY_NAME"

# Create default skill config
cat > "$GENERIC_SKILL_DIR/skill.toml" << 'EOF'
[discovery]
scan_paths = [
    "~/.dotfiles",
    "~/.cfg", 
    "~/dotfiles",
    "~/.local/share/chezmoi",
    "~/.config/yadm",
    "~/.local/share/stow",
    "~/.config"
]
deep_scan = false
follow_symlinks = true
max_depth = 3
ignore_patterns = [
    ".git",
    "node_modules",
    "target",
    ".cargo",
    "__pycache__",
    "*.swp",
    "*.swo",
    ".DS_Store"
]

[analysis]
extract_packages = true
extract_hooks = true
detect_wm = true
detect_shell = true
detect_editor = true
detect_terminal = true

[profile_creation]
auto_name = true
auto_description = true
include_packages = true
include_hooks = true
default_shell = "fish"
backup_before_apply = true

[events]
enabled = true
broadcast = true
log_events = true

[sync]
git_remote = "origin"
auto_push = false
auto_pull = false
branch = "main"
EOF

print_success "Generic skill installed with default config"

echo ""
echo "✅ Skill installation complete!"
echo ""
echo "📋 To use with agents:"
echo "  Otto:     otto skill enable dotterswapper"
echo "  Pi:       pi skill add dotterswapper"
echo "  Codex:    Add $CODEX_SKILL_DIR to your Codex skills"
echo "  Claude:   Add $CLAUDE_SKILL_DIR to your Claude skills"
echo "  Generic:  Add $GENERIC_SKILL_DIR to your PATH"
echo ""
echo "🚀 Quick test:"
echo "  $GENERIC_SKILL_DIR/$BINARY_NAME discover --format=json"
echo "  $GENERIC_SKILL_DIR/$BINARY_NAME agent scan-and-import --dry-run"
echo ""
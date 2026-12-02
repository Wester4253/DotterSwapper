#!/bin/bash
# Build script for DotterSwapper

set -e

echo "🔨 Building DotterSwapper..."

# Check for Rust
if ! command -v cargo &> /dev/null; then
    echo "❌ Rust not found. Installing via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
fi

echo "✅ Rust found: $(rustc --version)"

# Install system dependencies (Arch Linux)
if command -v pacman &> /dev/null; then
    echo "📦 Installing system dependencies..."
    sudo pacman -S --needed --noconfirm \
        git \
        openssl \
        pkg-config \
        libssl-dev \
        wayland-devel \
        libxkbcommon \
        mesa \
        freetype2 \
        fontconfig \
        libxcb \
        libxrandr \
        libxi \
        libgl \
        alsa-lib \
        pulseaudio \
        pipewire \
        jack2 \
        2>/dev/null || true
fi

# Build workspace (includes skill)
echo "🔨 Building workspace..."
cargo build --release --workspace

echo ""
echo "✅ Build complete!"
echo ""
echo "📁 Binaries:"
echo "   TUI:     target/release/dotterswapper-tui"
echo "   GUI:     target/release/dotterswapper-gui"
echo "   Skill:   target/release/dotterswapper-skill"
echo ""
echo "🚀 To run:"
echo "   ./target/release/dotterswapper-tui"
echo "   ./target/release/dotterswapper-gui"
echo "   ./target/release/dotterswapper-skill --help"
echo ""
echo "📦 To install binaries:"
echo "   cargo install --path ./tui"
echo "   cargo install --path ./gui"
echo "   cargo install --path ./skill/dotterswapper"
echo ""
echo "🤖 To install agent skill:"
echo "   ./install_skill.sh"
echo ""
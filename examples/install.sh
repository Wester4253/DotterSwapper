#!/usr/bin/env bash
# DotterSwapper Example Install Script
# This script demonstrates the curl | bash profile source functionality
# Usage: curl -fsSL https://example.com/install.sh | bash

set -euo pipefail

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Configuration
DOTFILES_REPO="https://github.com/yourusername/dotfiles"
DOTFILES_DIR="$HOME/.local/share/dotterswapper/profiles/dotfiles"
BRANCH="main"

print_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

print_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

print_warning() {
    echo -e "${YELLOW}[WARNING]${NC} $1"
}

print_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

# Check if running on Arch Linux
check_arch() {
    if ! grep -q "Arch Linux" /etc/os-release 2>/dev/null; then
        print_warning "This script is designed for Arch Linux. Continuing anyway..."
    fi
}

# Install dependencies
install_dependencies() {
    print_info "Installing dependencies..."
    
    # Update system
    sudo pacman -Syu --noconfirm
    
    # Install base packages
    sudo pacman -S --needed --noconfirm \
        git \
        base-devel \
        curl \
        wget \
        unzip \
        tar \
        gzip
    
    # Install yay if not present
    if ! command -v yay &> /dev/null; then
        print_info "Installing yay AUR helper..."
        cd /tmp
        git clone https://aur.archlinux.org/yay.git
        cd yay
        makepkg -si --noconfirm
        cd -
    fi
}

# Clone dotfiles
clone_dotfiles() {
    print_info "Cloning dotfiles from $DOTFILES_REPO..."
    
    if [ -d "$DOTFILES_DIR" ]; then
        print_warning "Dotfiles directory already exists. Updating..."
        cd "$DOTFILES_DIR"
        git pull origin "$BRANCH"
    else
        git clone --branch "$BRANCH" --depth 1 "$DOTFILES_REPO" "$DOTFILES_DIR"
    fi
}

# Apply dotfiles with DotterSwapper
apply_dotfiles() {
    print_info "Applying dotfiles with DotterSwapper..."
    
    # Check if DotterSwapper is installed
    if ! command -v dotterswapper-tui &> /dev/null && ! command -v dotterswapper-gui &> /dev/null; then
        print_info "Installing DotterSwapper..."
        cargo install --git https://github.com/yourusername/dotterswapper --locked
    fi
    
    # Import and apply profile
    dotterswapper-tui --apply "Imported Dotfiles"
}

# Post-install setup
post_install() {
    print_info "Running post-install setup..."
    
    # Enable services
    sudo systemctl enable --now NetworkManager
    sudo systemctl enable --now bluetooth
    sudo systemctl enable --now docker
    sudo systemctl enable --now libvirtd
    
    # Add user to groups
    sudo usermod -aG docker,libvirt,kvm,video,audio,input "$USER"
    
    # Set fish as default shell
    if ! grep -q "$(which fish)" /etc/shells; then
        echo "$(which fish)" | sudo tee -a /etc/shells
    fi
    chsh -s "$(which fish)"
    
    # Install fonts
    mkdir -p "$HOME/.local/share/fonts"
    fc-cache -fv
    
    print_success "Post-install setup complete!"
}

# Main
main() {
    echo "╔══════════════════════════════════════════════════════════╗"
    echo "║         DotterSwapper Example Install Script            ║"
    echo "╚══════════════════════════════════════════════════════════╝"
    echo ""
    
    check_arch
    
    print_info "Starting installation..."
    
    install_dependencies
    clone_dotfiles
    apply_dotfiles
    post_install
    
    echo ""
    print_success "Installation complete! Please reboot your system."
    print_info "After reboot, log in and run 'dotterswapper-tui' to manage profiles."
}

# Run main
main "$@"
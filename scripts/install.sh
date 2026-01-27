#!/bin/bash
#
# Cortex CLI Installation Script
#
# Usage:
#   curl -fsSL https://software.cortex.foundation/install.sh | bash
#   CORTEX_VERSION=0.1.0 curl -fsSL https://software.cortex.foundation/install.sh | bash
#
# Environment variables:
#   CORTEX_VERSION  - Specific version to install (default: latest)
#   CORTEX_HOME     - Installation directory (default: ~/.cortex)
#

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Configuration
BASE_URL="https://software.cortex.foundation"
DEFAULT_INSTALL_DIR="${CORTEX_HOME:-$HOME/.cortex}"

# Print colored message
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

# Detect platform
detect_platform() {
    local os=""
    local arch=""
    
    case "$(uname -s)" in
        Linux*)     os="linux";;
        Darwin*)    os="darwin";;
        MINGW*|MSYS*|CYGWIN*)
            print_error "This script is for Unix-like systems. For Windows, use install.ps1"
            exit 1
            ;;
        *)
            print_error "Unsupported operating system: $(uname -s)"
            exit 1
            ;;
    esac
    
    case "$(uname -m)" in
        x86_64|amd64)   arch="x86_64";;
        aarch64|arm64)  arch="aarch64";;
        *)
            print_error "Unsupported architecture: $(uname -m)"
            exit 1
            ;;
    esac
    
    echo "${os}-${arch}"
}

# Validate version format to prevent path traversal (#3058)
validate_version() {
    local version="$1"
    
    # Check for empty version
    if [ -z "$version" ]; then
        return 0  # Empty is ok, will use latest
    fi
    
    # Check for path traversal attempts
    if [[ "$version" == *".."* ]] || [[ "$version" == *"/"* ]] || [[ "$version" == *"\\"* ]]; then
        print_error "Invalid version format: contains path traversal characters"
        exit 1
    fi
    
    # Validate version format: must be semver-like (e.g., 0.1.0, 1.2.3-beta, 0.0.4-alpha)
    if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9]+)?$ ]]; then
        print_error "Invalid version format: $version"
        print_error "Expected format: X.Y.Z or X.Y.Z-suffix (e.g., 0.1.0, 1.2.3-beta)"
        exit 1
    fi
    
    return 0
}

# Verify SHA256 checksum
verify_checksum() {
    local file="$1"
    local expected="$2"
    
    print_info "Verifying checksum..."
    
    local actual=""
    if command -v sha256sum &> /dev/null; then
        actual=$(sha256sum "$file" | awk '{print $1}')
    elif command -v shasum &> /dev/null; then
        actual=$(shasum -a 256 "$file" | awk '{print $1}')
    else
        print_warning "No sha256sum or shasum found, skipping checksum verification"
        return 0
    fi
    
    # Normalize both to lowercase
    expected=$(echo "$expected" | tr '[:upper:]' '[:lower:]')
    actual=$(echo "$actual" | tr '[:upper:]' '[:lower:]')
    
    if [ "$actual" != "$expected" ]; then
        print_error "Checksum verification failed!"
        print_error "Expected: $expected"
        print_error "Actual:   $actual"
        return 1
    fi
    
    print_success "Checksum verified"
    return 0
}

# Get latest version from manifest
get_latest_version() {
    local manifest_url="${BASE_URL}/releases/manifest.json"
    
    if command -v curl &> /dev/null; then
        curl -fsSL "$manifest_url" | grep -o '"version"[[:space:]]*:[[:space:]]*"[^"]*"' | head -1 | grep -o '"[^"]*"$' | tr -d '"'
    elif command -v wget &> /dev/null; then
        wget -qO- "$manifest_url" | grep -o '"version"[[:space:]]*:[[:space:]]*"[^"]*"' | head -1 | grep -o '"[^"]*"$' | tr -d '"'
    else
        print_error "Neither curl nor wget found. Please install one of them."
        exit 1
    fi
}

# Download a file
download_file() {
    local url="$1"
    local output="$2"
    
    if command -v curl &> /dev/null; then
        curl -fsSL "$url" -o "$output"
    elif command -v wget &> /dev/null; then
        wget -q "$url" -O "$output"
    else
        print_error "Neither curl nor wget found. Please install one of them."
        exit 1
    fi
}

# Main installation function
main() {
    echo ""
    echo "  ____           _            "
    echo " / ___|___  _ __| |_ _____  __"
    echo "| |   / _ \| '__| __/ _ \ \/ /"
    echo "| |__| (_) | |  | ||  __/>  < "
    echo " \____\___/|_|   \__\___/_/\_\\"
    echo ""
    echo "Cortex CLI Installer"
    echo "===================="
    echo ""
    
    # Detect platform
    local platform
    platform=$(detect_platform)
    print_info "Detected platform: $platform"
    
    # Determine version
    local version="${CORTEX_VERSION:-}"
    
    # Validate version format (prevent path traversal #3058)
    validate_version "$version"
    
    if [ -z "$version" ]; then
        print_info "Fetching latest version..."
        version=$(get_latest_version)
        if [ -z "$version" ]; then
            print_error "Failed to determine latest version"
            exit 1
        fi
    fi
    
    print_info "Installing version: $version"
    
    # Set up paths
    local install_dir="$DEFAULT_INSTALL_DIR"
    local bin_dir="${install_dir}/bin"
    local download_url="${BASE_URL}/v1/assets/${platform}/${version}/cortex.tar.gz"
    local checksum_url="${BASE_URL}/v1/assets/${platform}/${version}/cortex.tar.gz.sha256"
    
    # Create temp directory
    local tmp_dir
    tmp_dir=$(mktemp -d)
    trap 'rm -rf "$tmp_dir"' EXIT
    
    local archive_path="${tmp_dir}/cortex.tar.gz"
    
    # Download the archive
    print_info "Downloading from: $download_url"
    if ! download_file "$download_url" "$archive_path"; then
        print_error "Failed to download Cortex"
        exit 1
    fi
    
    # Download and verify checksum
    local checksum_path="${tmp_dir}/cortex.tar.gz.sha256"
    if download_file "$checksum_url" "$checksum_path" 2>/dev/null; then
        local expected_checksum
        expected_checksum=$(cat "$checksum_path" | awk '{print $1}')
        if ! verify_checksum "$archive_path" "$expected_checksum"; then
            print_error "Checksum verification failed. The download may be corrupted."
            exit 1
        fi
    else
        print_warning "Could not download checksum file, skipping verification"
    fi
    
    # Create installation directory
    print_info "Installing to: $bin_dir"
    mkdir -p "$bin_dir"
    
    # Extract archive
    print_info "Extracting..."
    tar -xzf "$archive_path" -C "$tmp_dir"
    
    # Find and install the binary
    local binary_path
    binary_path=$(find "$tmp_dir" -name "cortex" -type f -executable 2>/dev/null | head -1)
    if [ -z "$binary_path" ]; then
        binary_path=$(find "$tmp_dir" -name "cortex" -type f 2>/dev/null | head -1)
    fi
    
    if [ -z "$binary_path" ]; then
        print_error "Could not find cortex binary in archive"
        exit 1
    fi
    
    cp "$binary_path" "$bin_dir/cortex"
    chmod +x "$bin_dir/cortex"
    
    print_success "Cortex $version installed successfully!"
    echo ""
    
    # Add to PATH instructions
    local shell_name
    shell_name=$(basename "$SHELL")
    local profile_file=""
    
    case "$shell_name" in
        bash)
            if [ -f "$HOME/.bashrc" ]; then
                profile_file="$HOME/.bashrc"
            elif [ -f "$HOME/.bash_profile" ]; then
                profile_file="$HOME/.bash_profile"
            fi
            ;;
        zsh)
            profile_file="$HOME/.zshrc"
            ;;
        fish)
            profile_file="$HOME/.config/fish/config.fish"
            ;;
    esac
    
    # Check if already in PATH
    if [[ ":$PATH:" != *":$bin_dir:"* ]]; then
        print_warning "Add Cortex to your PATH:"
        echo ""
        if [ "$shell_name" = "fish" ]; then
            echo "  set -gx PATH $bin_dir \$PATH"
        else
            echo "  export PATH=\"$bin_dir:\$PATH\""
        fi
        echo ""
        if [ -n "$profile_file" ]; then
            print_info "Or add it permanently to $profile_file:"
            if [ "$shell_name" = "fish" ]; then
                echo "  echo 'set -gx PATH $bin_dir \$PATH' >> $profile_file"
            else
                echo "  echo 'export PATH=\"$bin_dir:\$PATH\"' >> $profile_file"
            fi
            echo ""
        fi
    fi
    
    print_info "Run 'cortex --help' to get started"
}

# Run main function
main "$@"

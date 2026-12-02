#!/bin/bash

# MKV Processor Installation Script
set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# App info
APP_NAME="mkv-processor"
APP_ID="io.github.m110s.MkvProcessor"
BINARY_NAME="mkv-processor"

echo -e "${BLUE}🚀 Installing MKV Processor...${NC}"

# Get the original user info when running with sudo
if [[ -n "$SUDO_USER" ]]; then
    ORIGINAL_USER="$SUDO_USER"
    ORIGINAL_HOME=$(getent passwd "$SUDO_USER" | cut -d: -f6)
else
    ORIGINAL_USER="$USER"
    ORIGINAL_HOME="$HOME"
fi

# Check if running as root for system installation
if [[ $EUID -eq 0 ]]; then
    echo -e "${YELLOW}⚠️  Running as root - installing system-wide${NC}"
    echo -e "${BLUE}👤 Original user: $ORIGINAL_USER${NC}"
    USER_INSTALL=false
    INSTALL_DIR="/usr/local/bin"
    DESKTOP_DIR="/usr/share/applications"
    ICON_DIR="/usr/share/icons/hicolor"
else
    echo -e "${BLUE}📁 Installing for current user${NC}"
    USER_INSTALL=true
    INSTALL_DIR="$HOME/.local/bin"
    DESKTOP_DIR="$HOME/.local/share/applications"
    ICON_DIR="$HOME/.local/share/icons/hicolor"
fi

# Create directories
echo -e "${BLUE}📂 Creating directories...${NC}"
mkdir -p "$INSTALL_DIR"
mkdir -p "$DESKTOP_DIR"
mkdir -p "$ICON_DIR/48x48/apps"
mkdir -p "$ICON_DIR/64x64/apps"
mkdir -p "$ICON_DIR/128x128/apps"
mkdir -p "$ICON_DIR/256x256/apps"
mkdir -p "$ICON_DIR/scalable/apps"

# Build the application
echo -e "${BLUE}🔨 Building MKV Processor...${NC}"
if [[ $EUID -eq 0 ]] && [[ -n "$SUDO_USER" ]]; then
    echo -e "${BLUE}👤 Building as user: $ORIGINAL_USER${NC}"
    sudo -u "$ORIGINAL_USER" cargo build --release
else
    cargo build --release
fi

if [ ! -f "target/release/$BINARY_NAME" ]; then
    echo -e "${RED}❌ Build failed - binary not found!${NC}"
    exit 1
fi

# Install binary
echo -e "${BLUE}📦 Installing binary...${NC}"
cp "target/release/$BINARY_NAME" "$INSTALL_DIR/$APP_NAME"
chmod +x "$INSTALL_DIR/$APP_NAME"

# Install icons
echo -e "${BLUE}🎨 Installing icons...${NC}"

# Traži ikonicu u project direktorijumu
ICON_FILE=""
if [ -f "io.github.m110s.MkvProcessor.svg" ]; then
    ICON_FILE="io.github.m110s.MkvProcessor.svg"
elif [ -f "mkv-processor.svg" ]; then
    ICON_FILE="mkv-processor.svg"
elif [ -f "icons/mkv-processor.svg" ]; then
    ICON_FILE="icons/mkv-processor.svg"
elif [ -f "icon.svg" ]; then
    ICON_FILE="icon.svg"
fi

if [ -n "$ICON_FILE" ]; then
    echo -e "${GREEN}📁 Found icon file: $ICON_FILE${NC}"

    # Instaliraj SVG (scalable)
    cp "$ICON_FILE" "$ICON_DIR/scalable/apps/$APP_ID.svg"

    # Generiši PNG ikonice u svim rezolucijama
    if command -v rsvg-convert &> /dev/null; then
        echo -e "${BLUE}📐 Generating PNG icons...${NC}"
        rsvg-convert -w 48  -h 48  "$ICON_FILE" > "$ICON_DIR/48x48/apps/$APP_ID.png"
        rsvg-convert -w 64  -h 64  "$ICON_FILE" > "$ICON_DIR/64x64/apps/$APP_ID.png"
        rsvg-convert -w 128 -h 128 "$ICON_FILE" > "$ICON_DIR/128x128/apps/$APP_ID.png"
        rsvg-convert -w 256 -h 256 "$ICON_FILE" > "$ICON_DIR/256x256/apps/$APP_ID.png"
        echo -e "${GREEN}✅ PNG icons generated${NC}"
    else
        echo -e "${YELLOW}⚠️  rsvg-convert not found, only SVG icon installed${NC}"
        echo -e "${YELLOW}   Install with: sudo apt install librsvg2-bin${NC}"
    fi
else
    echo -e "${YELLOW}⚠️  No icon file found, skipping icon installation${NC}"
fi

# Create .desktop file
echo -e "${BLUE}🖥️  Creating desktop entry...${NC}"
cat > "$DESKTOP_DIR/$APP_ID.desktop" << EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=MKV Processor
Comment=Video Processing Tool for MKV and MP4 files
Icon=/usr/share/icons/hicolor/256x256/apps/$APP_ID.png
Exec=$INSTALL_DIR/$APP_NAME %U
Terminal=false
Categories=AudioVideo;Video;GTK;
MimeType=video/x-matroska;video/mp4;
Keywords=video;mkv;mp4;processor;subtitle;
StartupNotify=true
EOF

chmod 644 "$DESKTOP_DIR/$APP_ID.desktop"

# Validiraj desktop fajl
if command -v desktop-file-validate &> /dev/null; then
    if desktop-file-validate "$DESKTOP_DIR/$APP_ID.desktop"; then
        echo -e "${GREEN}✅ Desktop file validated${NC}"
    else
        echo -e "${RED}❌ Desktop file validation failed${NC}"
    fi
fi

# Update desktop database i icon cache
echo -e "${BLUE}🔄 Updating desktop database and icon cache...${NC}"
if [ "$USER_INSTALL" = true ]; then
    if command -v update-desktop-database &> /dev/null; then
        update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache &> /dev/null; then
        gtk-update-icon-cache -f "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
    fi
else
    if command -v update-desktop-database &> /dev/null; then
        update-desktop-database "/usr/share/applications" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache &> /dev/null; then
        gtk-update-icon-cache -f "/usr/share/icons/hicolor" 2>/dev/null || true
    fi
fi

# Add to PATH if user install and not already there
if [ "$USER_INSTALL" = true ]; then
    if [[ ":$PATH:" != *":$HOME/.local/bin:"* ]]; then
        echo -e "${YELLOW}📝 Adding ~/.local/bin to PATH in ~/.bashrc${NC}"
        echo 'export PATH="$HOME/.local/bin:$PATH"' >> "$HOME/.bashrc"
        echo -e "${YELLOW}🔄 Please run: source ~/.bashrc or restart your terminal${NC}"
    fi
fi

# Success message
echo ""
echo -e "${GREEN}✅ MKV Processor installed successfully!${NC}"
echo ""
echo -e "${BLUE}📍 Installation details:${NC}"
echo -e "   Binary:  ${YELLOW}$INSTALL_DIR/$APP_NAME${NC}"
echo -e "   Desktop: ${YELLOW}$DESKTOP_DIR/$APP_ID.desktop${NC}"
echo -e "   Icons:   ${YELLOW}$ICON_DIR/*/apps/$APP_ID.*${NC}"
echo ""
echo -e "${GREEN}🚀 You can now launch MKV Processor from:${NC}"
echo -e "   • Application menu"
echo -e "   • Command line: ${YELLOW}$APP_NAME${NC}"
echo -e "   • Activities overview"
echo ""
echo -e "${BLUE}💡 To uninstall, run: ./uninstall.sh with same privileges${NC}"

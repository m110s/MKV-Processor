#!/bin/bash

# Uninstall MKV Processor from system
set -e

echo "🗑️ Uninstalling MKV Processor..."

# Remove files
sudo rm -f /usr/local/bin/mkv-processor
sudo rm -f /usr/local/share/applications/com.example.MkvProcessor.desktop
sudo rm -f /usr/local/share/icons/hicolor/scalable/apps/com.example.MkvProcessor.svg
sudo rm -f /usr/local/share/metainfo/com.example.MkvProcessor.metainfo.xml

# Update databases
sudo update-desktop-database /usr/local/share/applications/
sudo gtk-update-icon-cache /usr/local/share/icons/hicolor/ || true

echo "✅ MKV Processor uninstalled successfully!"

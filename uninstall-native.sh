#!/bin/bash

# Uninstall MKV Processor from system
set -e

echo "🗑️ Uninstalling MKV Processor..."

# Remove files
sudo rm -f /usr/local/bin/mkv-processor
sudo rm -f /usr/local/share/applications/io.github.m110s.MkvProcessor.desktop
sudo rm -f /usr/local/share/icons/hicolor/scalable/apps/io.github.m110s.MkvProcessor.svg
sudo rm -f /usr/local/share/metainfo/io.github.m110s.MkvProcessor.metainfo.xml

# Update databases
sudo update-desktop-database /usr/local/share/applications/
sudo gtk-update-icon-cache /usr/local/share/icons/hicolor/ || true

echo "✅ MKV Processor uninstalled successfully!"

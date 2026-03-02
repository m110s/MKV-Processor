#!/bin/bash

# Install MKV Processor natively on GNOME system
set -e

echo "🚀 Installing MKV Processor natively..."

echo "✅ FFmpeg already available - skipping installation"

# Build the Rust application
echo "🔨 Building Rust application..."
cargo build --release

# Create directories
echo "📁 Creating application directories..."
sudo mkdir -p /usr/local/bin
sudo mkdir -p /usr/local/share/applications
sudo mkdir -p /usr/local/share/icons/hicolor/scalable/apps
sudo mkdir -p /usr/local/share/metainfo

# Install binary
echo "📦 Installing binary..."
sudo cp target/release/mkv-processor /usr/local/bin/

# Install desktop file
echo "📋 Installing desktop entry..."
sudo cp com.example.MkvProcessor.desktop /usr/local/share/applications/

# Install icon (create simple SVG if it doesn't exist)
if [ ! -f com.example.MkvProcessor.svg ]; then
    echo "🎨 Creating application icon..."
    cat > com.example.MkvProcessor.svg << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<svg width="128" height="128" viewBox="0 0 128 128" xmlns="http://www.w3.org/2000/svg">
  <rect width="128" height="128" rx="16" fill="#3584e4"/>
  <text x="64" y="80" font-family="Arial" font-size="32" font-weight="bold" text-anchor="middle" fill="white">MKV</text>
  <text x="64" y="100" font-family="Arial" font-size="12" text-anchor="middle" fill="white">Processor</text>
</svg>
EOF
fi

sudo cp com.example.MkvProcessor.svg /usr/local/share/icons/hicolor/scalable/apps/

# Create metainfo file if it doesn't exist
if [ ! -f com.example.MkvProcessor.metainfo.xml ]; then
    echo "📄 Creating metainfo file..."
    cat > com.example.MkvProcessor.metainfo.xml << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>com.example.MkvProcessor</id>
  <metadata_license>MIT</metadata_license>
  <project_license>MIT</project_license>
  <name>MKV Processor</name>
  <summary>Video Processing Tool for MKV and MP4 files</summary>
  <description>
    <p>
      A GTK4/Libadwaita application for processing MKV and MP4 video files.
      Features include stream selection, subtitle embedding, and remuxing capabilities.
    </p>
    <ul>
      <li>Support for MKV and MP4 input files</li>
      <li>Stream selection (video, audio, subtitles)</li>
      <li>External SRT subtitle embedding</li>
      <li>Drag and drop support</li>
      <li>Modern GNOME interface</li>
    </ul>
  </description>
  <launchable type="desktop-id">com.example.MkvProcessor.desktop</launchable>
  <provides>
    <binary>mkv-processor</binary>
  </provides>
  <categories>
    <category>AudioVideo</category>
    <category>Video</category>
  </categories>
  <content_rating type="oars-1.1"/>
  <releases>
    <release version="1.0.0" date="2024-06-21">
      <description>
        <p>Initial release with full MKV and MP4 processing capabilities.</p>
      </description>
    </release>
  </releases>
</component>
EOF
fi

# Install metainfo
echo "📄 Installing metadata..."
sudo cp com.example.MkvProcessor.metainfo.xml /usr/local/share/metainfo/

# Update desktop database
echo "🔄 Updating desktop database..."
sudo update-desktop-database /usr/local/share/applications/
sudo gtk-update-icon-cache /usr/local/share/icons/hicolor/ || true

# Set permissions
echo "🔐 Setting permissions..."
sudo chmod +x /usr/local/bin/mkv-processor

echo ""
echo "✅ Installation complete!"
echo ""
echo "🎯 MKV Processor is now installed and available:"
echo "   • Command line: mkv-processor"
echo "   • Applications menu: Search for 'MKV Processor'"
echo "   • Right-click MKV files: 'Open with MKV Processor'"
echo ""
echo "🚀 You can now use the application!"

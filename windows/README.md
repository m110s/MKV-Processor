# MKV Processor for Windows

The same app as the GTK/libadwaita version, with a [GPUI Kit](https://gpui-kit.com) UI.
All processing logic comes from `../crates/mkv-core`, which the Linux version also uses.

Processing uses FFmpeg, or MKVToolNix when it is installed and chosen in
Preferences › Processing (or by clicking the engine label in the header).

## Requirements

- Rust (MSVC toolchain)
- FFmpeg: `winget install Gyan.FFmpeg`, or put `ffmpeg.exe` and `ffprobe.exe`
  next to `mkv-processor.exe` (or in a `bin\` folder beside it)
- Optional: [MKVToolNix](https://mkvtoolnix.download/) (found in `Program Files\MKVToolNix`)

## Build and run

```powershell
cd windows
cargo run                 # debug, with a console for the log
cargo build --release     # target\release\mkv-processor.exe, no console
```

This folder is its own Cargo workspace with its own `Cargo.lock`, so the GPUI
stack stays out of the Linux and Flatpak build.

Pass files on the command line (`mkv-processor.exe movie.mkv movie.srt`) or drop
them on the window. When a video and subtitles come together, the subtitles are
added after the video has been analyzed.

For testing: `MKVP_TAB=0|1|2` picks the sidebar tab, `MKVP_THEME=dark|light`
overrides the theme and `MKVP_PREFS=0|1|2|3|add` opens Preferences on that page
(`add` = the Add Language page).

## Status

- [x] Open or drop a video, analyze it with ffprobe, show the Info tab
- [x] Edit the MKV title, select tracks, set default and forced flags
- [x] Add external SRT files (encoding is detected)
- [x] Process with FFmpeg: progress, Cancel, result notification
- [x] Layout and sizes match the Linux version (sidebar 30 %, 47 px headers, tabs, columns)
- [x] Files tab: browser with bookmarks, drag to the main panel, rename, new folder,
      cut/copy/paste, Recycle Bin, Shift+Delete, drives, folder watcher
- [x] Track panel: language, title, Fix Encoding (embedded) and language, title,
      encoding, overlaps (added SRT)
- [x] External audio (language, title, delay, conversion), Recent ▾ for videos and
      subtitles, Ctrl+T / Ctrl+M
- [x] Queue: add, preview, Process / Cancel Queue, Summary, Queue Quality Check
- [x] Check Before Processing (no video / no audio track checked)
- [x] Batch… (Apply to Folder, Ctrl+Shift+A): the setup on the other videos of the folder → Queue
- [x] Rename Processed Files (Ctrl+Shift+R)
- [x] Preferences (Ctrl+,): General, Processing (FFmpeg / MKVMerge), Streams,
      Languages — the same settings as the Linux version
- [ ] Keyboard Shortcuts and About
- [ ] Installer and app icon

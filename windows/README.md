# MKV Processor for Windows

The same app as the GTK/libadwaita version, with a [GPUI Kit](https://gpui-kit.com) UI.
All processing logic comes from `../crates/mkv-core`, which the Linux version also uses.

Processing uses FFmpeg, or MKVToolNix when it is installed and chosen in
Preferences › Processing (or by clicking the engine label in the header).

## Install

GitHub Actions builds the app on every push to `windows-gui` (Actions › Windows build ›
Artifacts):

- `MKV-Processor-<version>-<commit>-setup` — installer. It installs for the current user
  without administrator rights (or for all users), adds a Start menu entry and an
  uninstaller.
- `MKV-Processor-<version>-<commit>-portable` — the same files as a folder; run
  `mkv-processor.exe` from it.

Both include FFmpeg (ffmpeg, ffprobe) and MKVToolNix (mkvmerge, mkvpropedit, mkvextract)
in `bin\`, with their licenses in `licenses\`. Nothing else needs to be installed.
Settings are kept in `%APPDATA%\mkv-processor` and stay after uninstalling.

## Build

Requirements: Rust (MSVC toolchain) and Visual Studio Build Tools with the C++ workload
and the Windows SDK. The app looks for its tools in `bin\` next to `mkv-processor.exe`,
then next to it, then in `Program Files\MKVToolNix` / `Program Files\ffmpeg\bin`, the
`winget install Gyan.FFmpeg` folder and `PATH`.

```powershell
cd windows
cargo run                 # debug, with a console for the log
cargo build --release     # target\release\mkv-processor.exe, no console
```

The installer: put `mkv-processor.exe`, `bin\` and `licenses\` in one folder and run
[Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`iscc /DAppVersion=0.1.0 /DStageDir=<folder> windows\installer\mkv-processor.iss`),
or see `.github/workflows/windows.yml`. The exe is linked with the static C runtime
(`.cargo/config.toml`) and carries the icon and version info (`build.rs`).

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
- [x] Edit the MKV title, select tracks, set default and forced flags; right-click menu and
      keys in the track list (Space include / exclude, Delete remove, Alt+↑/↓ move, ↑/↓ select)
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
- [x] Keyboard Shortcuts (Ctrl+?) and About
- [x] Installer and app icon (GitHub Actions)

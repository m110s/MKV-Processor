<p align="center">
  <img src="io.github.m110s.MkvProcessor.svg" width="128" alt="MKV Processor icon">
</p>

<h1 align="center">MKV Processor</h1>

<p align="center">Remux MKV and MP4 files on the GNOME desktop — Rust, GTK4 and libadwaita.</p>

MKV Processor remuxes video files without re-encoding: pick the tracks to keep, add external subtitles
and audio, set languages, titles and the default and forced flags — with FFmpeg or MKVToolNix.

## Features

- **Track table** — every video, audio and subtitle track with its codec, language and title;
  keep or drop it, change the language (full ISO 639 / BCP 47 catalog) and the title, set the default
  and forced flags, change the order.
- **External tracks** — add SRT / ASS subtitles and audio files; the subtitle character encoding is
  detected and can be fixed (e.g. Windows-1250 → UTF-8).
- **Two engines** — FFmpeg and MKVToolNix (`mkvmerge`); attachments (fonts) and chapters are kept.
- **Extract** tracks to separate files.
- **Queue** — add files with their settings and process them in one go; an optional quality check
  warns about missing subtitles, subtitle names that don't match the video and missing episodes.
- **Automatic selection** — tracks are kept by your preferred audio and subtitle languages.
- **Files sidebar** with bookmarks and recent files.

## Install (Flatpak)

The easiest way: a Flatpak bundle from the [Releases](https://github.com/m110s/MKV-Processor/releases) page.
It includes FFmpeg and MKVToolNix; the GNOME 51 runtime comes from [Flathub](https://flathub.org).

1. Flatpak with the Flathub repository — already there on most distributions; if not, see
   [flathub.org/setup](https://flathub.org/setup) or add Flathub with:
   `flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo`
2. Download `mkv-processor.flatpak` from the [latest release](https://github.com/m110s/MKV-Processor/releases/latest).
3. Install it (the GNOME runtime is downloaded from Flathub the first time, a few hundred MB):
   `flatpak install --user mkv-processor.flatpak`
4. Start *MKV Processor* from the app menu, or with `flatpak run io.github.m110s.MkvProcessor`.

A newer version is installed the same way, over the old one. Remove: `flatpak uninstall --user io.github.m110s.MkvProcessor`

## Building from source

Requirements: GTK 4.22+, libadwaita 1.9+, Rust, `ffmpeg` and `mkvtoolnix`.

On Arch Linux:

```
sudo pacman -S --needed rust gtk4 libadwaita ffmpeg mkvtoolnix-cli
```

Run without installing: `cargo run --release` · tests: `cargo test`

Install: `./install.sh` — for the current user into `~/.local`, or system-wide with `sudo ./install.sh` (remove: `./uninstall.sh`)

## Status

A personal project, **vibe-coded with [Claude](https://claude.ai)**.

Developed and tested on Arch Linux. It works for the author's everyday use; expect rough edges elsewhere.

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).

// tools.rs — gde su spoljni alati (ffmpeg, ffprobe, mkvmerge…) i kako se pokreću.
//
// Svako pokretanje alata ide kroz `command()`:
//   - Linux: samo ime alata, traži se u PATH-u (kao ranije)
//   - Windows: prvo pored .exe aplikacije (ffmpeg upakovan uz app), pa uobičajene
//     instalacije (MKVToolNix u Program Files), pa PATH; proces se pokreće bez
//     konzolnog prozora (CREATE_NO_WINDOW), inače bi svaki posao otvorio crni prozor

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};

/// Komanda za spoljni alat, spremna za `.args(...)`
pub fn command(bin: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(resolve(bin));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Putanja do alata; ako ga nema na poznatim mestima — samo ime (PATH)
pub fn resolve(bin: &str) -> PathBuf {
    #[cfg(windows)]
    if let Some(found) = windows_candidates(bin).into_iter().find(|p| p.is_file()) {
        return found;
    }
    PathBuf::from(bin)
}

#[cfg(windows)]
fn windows_candidates(bin: &str) -> Vec<PathBuf> {
    let exe = format!("{}.exe", bin);
    let mut dirs: Vec<PathBuf> = Vec::new();

    // Upakovano uz aplikaciju: <app>\ffmpeg.exe ili <app>\bin\ffmpeg.exe
    if let Some(app_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        dirs.push(app_dir.join("bin"));
        dirs.push(app_dir);
    }

    let program_files: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    let is_mkvtoolnix = matches!(bin, "mkvmerge" | "mkvpropedit" | "mkvextract" | "mkvinfo");
    for pf in &program_files {
        if is_mkvtoolnix {
            dirs.push(pf.join("MKVToolNix"));
        } else {
            dirs.push(pf.join("ffmpeg").join("bin"));
        }
    }

    // `winget install Gyan.FFmpeg`: menja PATH, ali procesi pokrenuti pre
    // instalacije (stari terminal, Explorer pre odjave) ga ne vide
    if !is_mkvtoolnix {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            let winget = local.join("Microsoft").join("WinGet");
            dirs.push(winget.join("Links"));
            let packages = std::fs::read_dir(winget.join("Packages")).into_iter().flatten().flatten();
            for pkg in packages.filter(|e| e.file_name().to_string_lossy().starts_with("Gyan.FFmpeg")) {
                // Packages\Gyan.FFmpeg_…\ffmpeg-<verzija>-full_build\bin
                for build in std::fs::read_dir(pkg.path()).into_iter().flatten().flatten() {
                    dirs.push(build.path().join("bin"));
                }
            }
        }
    }

    dirs.into_iter().map(|d| d.join(&exe)).collect()
}

/// Da li alat može da se pokrene — proverava se jednom po alatu (keširano).
/// Prva provera pokreće alat (`-version`), što na Windows-u traje 1–3 s;
/// poziv dok provera već traje (npr. iz `prefetch`) čeka nju umesto nove.
pub fn is_available(bin: &str) -> bool {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<OnceLock<bool>>>>> = OnceLock::new();
    let cell = {
        let mut cache = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
        cache.entry(bin.to_string()).or_default().clone()
    };
    *cell.get_or_init(|| {
        let version_arg = if bin.starts_with("ff") { "-version" } else { "--version" };
        command(bin).arg(version_arg).output().is_ok()
    })
}

/// Proveri alate u pozadini (pri startu aplikacije), da Preferences i prvi
/// posao ne čekaju na pokretanje alata u UI niti
pub fn prefetch(bins: &'static [&'static str]) {
    std::thread::spawn(move || {
        for bin in bins {
            is_available(bin);
        }
    });
}

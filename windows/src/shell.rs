//! Windows shell: Recycle Bin, spisak diskova, "Show in Explorer".

use std::path::{Path, PathBuf};

/// Premesti u Recycle Bin (kao Explorer). Sve stavke u jednoj operaciji.
#[cfg(windows)]
pub fn move_to_recycle_bin(paths: &[PathBuf]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::shellapi::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
        SHFILEOPSTRUCTW, SHFileOperationW,
    };
    if paths.is_empty() {
        return Ok(());
    }
    // pFrom: putanje odvojene NUL-om, na kraju još jedan NUL
    let mut from: Vec<u16> = Vec::new();
    for p in paths {
        from.extend(p.as_os_str().encode_wide());
        from.push(0);
    }
    from.push(0);
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.wFunc = FO_DELETE as _;
    op.pFrom = from.as_ptr();
    // Bez potvrde (kao Explorer), ali upozori ako stavka ne može u Recycle Bin
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING) as _;
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 {
        Err(format!("Could not move to the Recycle Bin (error {rc:#x})"))
    } else if op.fAnyOperationsAborted != 0 {
        Err("Cancelled".into())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn move_to_recycle_bin(_: &[PathBuf]) -> Result<(), String> {
    Err("The Recycle Bin is only available on Windows".into())
}

/// Trajno brisanje (Shift+Delete)
pub fn delete_permanently(paths: &[PathBuf]) -> Result<(), String> {
    for p in paths {
        let r = if std::fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false) {
            std::fs::remove_dir_all(p)
        } else {
            std::fs::remove_file(p)
        };
        r.map_err(|e| format!("{}: {}", mkv_core::browse::display_name(p), e))?;
    }
    Ok(())
}

/// Diskovi (C:\, D:\, …)
#[cfg(windows)]
pub fn drives() -> Vec<PathBuf> {
    let mask = unsafe { winapi::um::fileapi::GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char)))
        .collect()
}

#[cfg(not(windows))]
pub fn drives() -> Vec<PathBuf> {
    vec![PathBuf::from("/")]
}

/// Otvori Explorer sa izabranom stavkom
pub fn show_in_explorer(path: &Path) {
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
}

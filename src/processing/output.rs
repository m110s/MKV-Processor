use crate::models::AppState;

/// Izlazno ime: `<ime>_(N).mkv` u izlaznom folderu, prvi N ≥ 1 koji je slobodan.
/// Slobodno ime se proverava u STVARNOM izlaznom folderu (custom ili folder izvora) —
/// ranije se kod custom foldera proveravao folder izvora, pa je postojeći fajl u
/// custom folderu mogao biti tiho prepisan (FFmpeg radi sa -y).
pub fn generate_output_filename(state: &AppState) -> String {
    let Some(input_file) = &state.input_file else {
        return "output.mkv".to_string();
    };
    let input = std::path::Path::new(input_file);

    let stem = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    // Skini postojeći _(N) sufiks da bi se dobilo čisto osnovno ime
    let re = regex::Regex::new(r"^(.+)_\(\d+\)$").unwrap();
    let clean_base = re
        .captures(&stem)
        .map(|caps| caps[1].to_string())
        .unwrap_or(stem);

    let source_dir = input.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let output_dir = match (&state.output_location_mode[..], &state.custom_output_path) {
        ("custom", Some(custom)) => std::path::PathBuf::from(custom),
        _ => source_dir,
    };

    let mut n: u32 = 1;
    loop {
        let candidate = output_dir.join(format!("{}_({}).mkv", clean_base, n));
        if !candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_name_is_checked_in_custom_output_dir() {
        let base = std::env::temp_dir().join(format!("mkvp_out_test_{}", std::process::id()));
        let (src_dir, out_dir) = (base.join("src"), base.join("out"));
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("Movie_(1).mkv"), b"x").unwrap();

        let mut state = AppState::default();
        state.input_file = Some(src_dir.join("Movie_(3).mp4").to_string_lossy().to_string());
        state.output_location_mode = "custom".to_string();
        state.custom_output_path = Some(out_dir.to_string_lossy().to_string());
        assert_eq!(generate_output_filename(&state), out_dir.join("Movie_(2).mkv").to_string_lossy());

        state.output_location_mode = "same_as_source".to_string();
        assert_eq!(generate_output_filename(&state), src_dir.join("Movie_(1).mkv").to_string_lossy());

        let _ = std::fs::remove_dir_all(&base);
    }
}

use crate::models::AppState;

/// Izlazno ime po šablonu iz Preferences (`state.options.output_name_pattern`):
/// `{name}` = ime izvora (bez postojećeg `_(N)` sufiksa), `{n}` = redni broj.
/// Uzima se prvi slobodan N ≥ 1. Šablon bez `{n}` → prvo `ime.mkv`, pa `ime_(2).mkv`…
/// Slobodno ime se proverava u STVARNOM izlaznom folderu (custom ili folder izvora).
/// Izvorni fajl nikad nije kandidat (postoji na disku), pa ne može biti prepisan.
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

    let pattern = &state.options.output_name_pattern;
    for n in 1..10_000u32 {
        let candidate = output_dir.join(format!("{}.mkv", render_name(pattern, &clean_base, n)));
        if !candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
    }
    output_dir.join(format!("{}_({}).mkv", clean_base, std::process::id())).to_string_lossy().to_string()
}

/// Ime (bez ekstenzije) za redni broj `n`
pub fn render_name(pattern: &str, name: &str, n: u32) -> String {
    let base = pattern.replace("{name}", name);
    if base.contains("{n}") {
        base.replace("{n}", &n.to_string())
    } else if n == 1 {
        base
    } else {
        format!("{}_({})", base, n)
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
        state.options = Default::default();
        state.input_file = Some(src_dir.join("Movie_(3).mp4").to_string_lossy().to_string());
        state.output_location_mode = "custom".to_string();
        state.custom_output_path = Some(out_dir.to_string_lossy().to_string());
        assert_eq!(generate_output_filename(&state), out_dir.join("Movie_(2).mkv").to_string_lossy());

        state.output_location_mode = "same_as_source".to_string();
        assert_eq!(generate_output_filename(&state), src_dir.join("Movie_(1).mkv").to_string_lossy());

        // Šablon bez {n}: izvor "Movie_(3).mp4" ≠ "Movie.mkv"; drugi put → "Movie_(2).mkv"
        state.options.output_name_pattern = "{name}".to_string();
        assert_eq!(generate_output_filename(&state), src_dir.join("Movie.mkv").to_string_lossy());
        std::fs::write(src_dir.join("Movie.mkv"), b"x").unwrap();
        assert_eq!(generate_output_filename(&state), src_dir.join("Movie_(2).mkv").to_string_lossy());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn name_rendering() {
        assert_eq!(render_name("{name}_({n})", "Movie", 3), "Movie_(3)");
        assert_eq!(render_name("{name} [{n}] remux", "Movie", 1), "Movie [1] remux");
        assert_eq!(render_name("{name}.remux", "Movie", 1), "Movie.remux");
        assert_eq!(render_name("{name}.remux", "Movie", 2), "Movie.remux_(2)");
    }
}

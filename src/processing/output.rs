use crate::models::AppState;

pub fn generate_output_filename(state: &AppState) -> String {
    if let Some(input_file) = &state.input_file {
        let base_name = if input_file.ends_with(".mkv") {
            input_file.strip_suffix(".mkv").unwrap_or(input_file)
        } else if input_file.ends_with(".mp4") {
            input_file.strip_suffix(".mp4").unwrap_or(input_file)
        } else {
            input_file
        };

        let base_filename = std::path::Path::new(base_name)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let parent_dir = std::path::Path::new(input_file)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        // Strip any existing _(N) suffix to get the clean base name
        let re = regex::Regex::new(r"^(.+)_\(\d+\)$").unwrap();
        let clean_base = if let Some(caps) = re.captures(&base_filename) {
            caps[1].to_string()
        } else {
            base_filename.clone()
        };

        // Find first N >= 1 where clean_base_(N).mkv does not exist on disk
        let filename = {
            let mut n: u32 = 1;
            loop {
                let candidate = format!("{}_({}).mkv", clean_base, n);
                let full_path = if parent_dir.is_empty() {
                    candidate.clone()
                } else {
                    format!("{}/{}", parent_dir, candidate)
                };
                if !std::path::Path::new(&full_path).exists() {
                    break candidate;
                }
                n += 1;
            }
        };
        
        // Use custom output path if set
        if state.output_location_mode == "custom" {
            if let Some(custom_path) = &state.custom_output_path {
                return format!("{}/{}", custom_path.trim_end_matches('/'), filename);
            }
        }

        // Default: same folder as source
        if parent_dir.is_empty() {
            filename
        } else {
            format!("{}/{}", parent_dir, filename)
        }
    } else {
        "output.mkv".to_string()
    }
}

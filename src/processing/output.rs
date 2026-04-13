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

        // If base already ends with _(N), increment N instead of appending _(1)_(N)
        let filename = {
            let re = regex::Regex::new(r"^(.+)_\((\d+)\)$").unwrap();
            if let Some(caps) = re.captures(&base_filename) {
                let n: u32 = caps[2].parse().unwrap_or(1);
                format!("{}_({}).mkv", &caps[1], n + 1)
            } else {
                format!("{}_(1).mkv", base_filename)
            }
        };
        
        // Use custom output path if set
        if state.output_location_mode == "custom" {
            if let Some(custom_path) = &state.custom_output_path {
                return format!("{}/{}", custom_path.trim_end_matches('/'), filename);
            }
        }
        
        // Default: same as source - use folder from input file
        if let Some(parent_dir) = std::path::Path::new(input_file).parent() {
            format!("{}/{}", parent_dir.to_string_lossy(), filename)
        } else {
            filename
        }
    } else {
        "output.mkv".to_string()
    }
}

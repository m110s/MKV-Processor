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
        
        // Always use _(1) suffix — keep original name intact, just add suffix before .mkv
        let base_filename = std::path::Path::new(base_name)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let filename = format!("{}_(1).mkv", base_filename);
        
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

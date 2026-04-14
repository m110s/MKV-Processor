use gtk4::prelude::*;
use gtk4::gio;
use regex::Regex;

/// Open a file picker dialog using gtk::FileDialog (GTK 4.10+)
/// filters: &[("Description", &["*.ext1", "*.ext2"])]
pub fn open_file_dialog<F: Fn(Option<String>) + 'static>(
    window: &impl IsA<gtk4::Window>,
    title: &str,
    filters: &[(&str, &[&str])],
    initial_folder: Option<&str>,
    callback: F,
) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(title);

    let filter_store = gio::ListStore::new::<gtk4::FileFilter>();
    for (name, patterns) in filters {
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some(name));
        for pattern in *patterns {
            filter.add_pattern(pattern);
        }
        filter_store.append(&filter);
    }
    if filter_store.n_items() > 0 {
        dialog.set_filters(Some(&filter_store));
    }

    if let Some(folder) = initial_folder {
        let gfile = gio::File::for_path(folder);
        dialog.set_initial_folder(Some(&gfile));
    }

    dialog.open(Some(window), None::<&gio::Cancellable>, move |result| {
        let path = result.ok()
            .and_then(|f| f.path())
            .map(|p| p.to_string_lossy().to_string());
        callback(path);
    });
}

/// Open a folder picker dialog using gtk::FileDialog (GTK 4.10+)
pub fn open_folder_dialog<F: Fn(Option<String>) + 'static>(
    window: &impl IsA<gtk4::Window>,
    title: &str,
    callback: F,
) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(title);

    dialog.select_folder(Some(window), None::<&gio::Cancellable>, move |result| {
        let path = result.ok()
            .and_then(|f| f.path())
            .map(|p| p.to_string_lossy().to_string());
        callback(path);
    });
}

pub fn get_filename_from_path(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

pub fn parse_mkv_title_from_filename(filename: &str) -> String {
    // Ukloni .mkv/.mp4 ekstenziju
    let name_without_ext = if filename.to_lowercase().ends_with(".mkv") {
        &filename[..filename.len() - 4]
    } else if filename.to_lowercase().ends_with(".mp4") {
        &filename[..filename.len() - 4]
    } else {
        filename
    };
    
    println!("🔍 Parsing filename: {}", name_without_ext);
    
    // NOVO: Regex za serije - izdvoj S01E04 deo
    if let Ok(series_regex) = Regex::new(r"^(.+?)[.\s]+S(\d+)E(\d+)") {
        if let Some(captures) = series_regex.captures(name_without_ext) {
            if let (Some(series_name), Some(season), Some(episode)) = 
                (captures.get(1), captures.get(2), captures.get(3)) {
                let clean_name = series_name.as_str()
                    .replace(".", " ")  // Zameni tačke sa spacevima
                    .trim()
                    .to_string();
                let result = format!("{} S{}E{}", clean_name, season.as_str(), episode.as_str());
                println!("🎬 Series detected: {}", result);
                return result;
            }
        }
    }
    
    // NOVO: Regex za naziv + godina u zagradama (postojeći format)
    if let Ok(title_regex) = Regex::new(r"^(.+?\(\d{4}\))") {
        if let Some(captures) = title_regex.captures(name_without_ext) {
            if let Some(title_match) = captures.get(1) {
                let result = title_match.as_str().trim().to_string();
                println!("🎬 Title with year in brackets: {}", result);
                return result;
            }
        }
    }
    
    // NOVO: Regex za naziv.godina.ostalo format (npr. Road.House.2024.2160p...)
    if let Ok(dot_year_regex) = Regex::new(r"^(.+?)\.(\d{4})\.") {
        if let Some(captures) = dot_year_regex.captures(name_without_ext) {
            if let (Some(title_part), Some(year_part)) = (captures.get(1), captures.get(2)) {
                let clean_title = title_part.as_str()
                    .replace(".", " ")  // Zameni tačke sa spacevima
                    .trim()
                    .to_string();  // NOVO: Dodaj .to_string() da vlasništvo pređe na clean_title
                let result = format!("{} ({})", clean_title, year_part.as_str());
                println!("🎬 Dot-separated with year: {}", result);
                return result;
            }
        }
    }
    
    // NOVO: Regex za naziv.YYYY.ostalo format gde YYYY može biti bilo koji 4-cifreni broj
    if let Ok(general_year_regex) = Regex::new(r"^(.+?)[.\s]+(\d{4})[.\s]") {
        if let Some(captures) = general_year_regex.captures(name_without_ext) {
            if let (Some(title_part), Some(year_part)) = (captures.get(1), captures.get(2)) {
                let year_num: i32 = year_part.as_str().parse().unwrap_or(0);
                // Proverava da li je godina u razumnom opsegu (1900-2030)
                if year_num >= 1900 && year_num <= 2030 {
                    let clean_title = title_part.as_str()
                        .replace(".", " ")  // Zameni tačke sa spacevima
                        .replace("_", " ")  // Zameni underscore sa spacevima
                        .trim()
                        .to_string();  // NOVO: Dodaj .to_string() da vlasništvo pređe na clean_title
                    let result = format!("{} ({})", clean_title, year_part.as_str());
                    println!("🎬 General year format: {}", result);
                    return result;
                }
            }
        }
    }
    
    // Fallback: ako nema godine, uzmi sve do prvog specijalnog znaka ili quality oznake
    if let Ok(fallback_regex) = Regex::new(r"^([^\[\(]+?)(?:[.\s]+(?:480p|720p|1080p|1440p|2160p|4K|BluRay|WEB|HDTV).*)?$") {
        if let Some(captures) = fallback_regex.captures(name_without_ext) {
            if let Some(title_match) = captures.get(1) {
                let result = title_match.as_str()
                    .replace(".", " ")
                    .replace("_", " ")
                    .trim()
                    .to_string();
                println!("🎬 Fallback title: {}", result);
                return result;
            }
        }
    }
    
    // Ultimate fallback: ceo naziv bez ekstenzije, očišćen
    let result = name_without_ext
        .replace(".", " ")
        .replace("_", " ")
        .trim()
        .to_string();
    println!("🎬 Ultimate fallback: {}", result);
    result
}

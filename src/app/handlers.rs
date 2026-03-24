use gtk4::prelude::*;
use gtk4::{Button, CheckButton, Entry};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::{MkvProcessorApp, config::ConfigManager};
use crate::utils::open_file_dialog;

// Helper function za mapiranje encoding indeksa na vrednost
fn get_encoding_by_index(index: u32) -> &'static str {
    let saved_order = ConfigManager::load_encoding_order();

    match saved_order.get(index as usize) {
        Some(encoding) => {
            match encoding.as_str() {
                "CP1250 (Windows-1250)" => "cp1250",
                "UTF-8 (recommended)" => "utf-8",
                "ISO-8859-2 (Latin-2)" => "iso8859-2",
                "ISO-8859-1 (Latin-1)" => "iso8859-1",
                "ISO-8859-5 (Cyrillic)" => "iso8859-5",
                "CP1251 (Windows Cyrillic)" => "cp1251",
                "CP1252 (Windows Latin)" => "cp1252",
                "KOI8-R (Russian)" => "koi8-r",
                "KOI8-U (Ukrainian)" => "koi8-u",
                "ASCII" => "ascii",
                "UTF-16" => "utf-16",
                "UTF-32" => "utf-32",
                _ => "cp1250", // fallback
            }
        }
        None => "cp1250", // fallback
    }
}

// Helper function za mapiranje language indeksa na vrednost
fn get_language_by_index(index: u32) -> (&'static str, &'static str) {
    let saved_order = ConfigManager::load_language_order();

    match saved_order.get(index as usize) {
        Some(language) => {
            match language.as_str() {
                // Osnovni jezici (default)
                "Serbian (srp)" => ("srp", "Serbian"),
                "English (eng)" => ("eng", "English"),
                "French (fre)" => ("fre", "French"),
                "German (ger)" => ("ger", "German"),

                // Balkanski jezici
                "Croatian (hrv)" => ("hrv", "Croatian"),
                "Bosnian (bos)" => ("bos", "Bosnian"),
                "Montenegrin (cnr)" => ("cnr", "Montenegrin"),
                "Slovenian (slv)" => ("slv", "Slovenian"),
                "Bulgarian (bul)" => ("bul", "Bulgarian"),
                "Macedonian (mkd)" => ("mkd", "Macedonian"),
                "Albanian (alb)" => ("alb", "Albanian"),
                "Greek (gre)" => ("gre", "Greek"),
                "Romanian (rum)" => ("rum", "Romanian"),

                // Zapadnoevropski jezici
                "Spanish (spa)" => ("spa", "Spanish"),
                "Italian (ita)" => ("ita", "Italian"),
                "Portuguese (por)" => ("por", "Portuguese"),
                "Dutch (dut)" => ("dut", "Dutch"),
                "Swedish (swe)" => ("swe", "Swedish"),
                "Norwegian (nor)" => ("nor", "Norwegian"),
                "Danish (dan)" => ("dan", "Danish"),
                "Finnish (fin)" => ("fin", "Finnish"),
                "Icelandic (ice)" => ("ice", "Icelandic"),

                // Centralnoevropski jezici
                "Polish (pol)" => ("pol", "Polish"),
                "Czech (cze)" => ("cze", "Czech"),
                "Slovak (slo)" => ("slo", "Slovak"),
                "Hungarian (hun)" => ("hun", "Hungarian"),

                // Istočnoevropski jezici
                "Russian (rus)" => ("rus", "Russian"),
                "Ukrainian (ukr)" => ("ukr", "Ukrainian"),
                "Belarusian (bel)" => ("bel", "Belarusian"),

                // Ostali svetski jezici
                "Japanese (jpn)" => ("jpn", "Japanese"),
                "Korean (kor)" => ("kor", "Korean"),
                "Chinese (chi)" => ("chi", "Chinese"),
                "Arabic (ara)" => ("ara", "Arabic"),
                "Hebrew (heb)" => ("heb", "Hebrew"),
                "Hindi (hin)" => ("hin", "Hindi"),
                "Thai (tha)" => ("tha", "Thai"),
                "Vietnamese (vie)" => ("vie", "Vietnamese"),

                _ => ("srp", "Serbian"), // fallback
            }
        }
        None => ("srp", "Serbian"), // fallback
    }
}

pub fn setup_clear_button_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, clear_button_bottom: Button) {
    let app_clone = app_instance.clone();
    clear_button_bottom.connect_clicked(move |_| {
        app_clone.borrow_mut().clear_file_and_reset(None);
    });
}

pub fn setup_radio_button_handlers(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let app_clone_remux = app_instance.clone();
    app_instance.borrow().remux_radio.connect_toggled(move |button| {
        if button.is_active() {
            let app_ref = app_clone_remux.borrow();

            // NOVO: Direktan pristup streams_frame
            app_ref.streams_frame.set_vexpand(true);
            println!("🔧 REMUX: Stream lista set to vexpand(true)");

            app_ref.embed_radio.set_active(false);
            app_ref.advanced_radio.set_active(false);
            app_ref.srt_section.set_visible(false);
            app_ref.advanced_section.set_visible(false);
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.operation = "remux".to_string();
            }
            drop(app_ref);
            if let Ok(app_ref) = app_clone_remux.try_borrow() {
                app_ref.update_process_button();
            }
        }
    });

    let app_clone_embed = app_instance.clone();
    app_instance.borrow().embed_radio.connect_toggled(move |button| {
        if button.is_active() {
            let app_ref = app_clone_embed.borrow();

            // NOVO: Direktan pristup streams_frame
            app_ref.streams_frame.set_vexpand(false);
            app_ref.streams_frame.set_size_request(-1, 340);
            println!("🔧 SRT: Stream lista set to vexpand(false) + fixed height 340px");

            app_ref.remux_radio.set_active(false);
            app_ref.advanced_radio.set_active(false);
            app_ref.srt_section.set_visible(true);
            app_ref.advanced_section.set_visible(false);
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.operation = "embed_srt".to_string();
            }
            drop(app_ref);
            if let Ok(app_ref) = app_clone_embed.try_borrow() {
                app_ref.update_process_button();
            }
        }
    });

    // Advanced radio handler
    let app_clone_advanced = app_instance.clone();
    app_instance.borrow().advanced_radio.connect_toggled(move |button| {
        if button.is_active() {
            let app_ref = app_clone_advanced.borrow();

            // NOVO: Direktan pristup streams_frame
            app_ref.streams_frame.set_vexpand(false);
            app_ref.streams_frame.set_size_request(-1, 340);
            println!("🔧 ADVANCED: Stream lista set to vexpand(false) + fixed height 340px");

            app_ref.remux_radio.set_active(false);
            app_ref.embed_radio.set_active(false);
            app_ref.srt_section.set_visible(false);
            app_ref.advanced_section.set_visible(true);
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.operation = "advanced".to_string();
            }
            drop(app_ref);
            if let Ok(app_ref) = app_clone_advanced.try_borrow() {
                app_ref.update_process_button();
            }
            println!("🔧 Advanced mode activated");
        }
    });
}

pub fn setup_srt_file_button_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, srt_file_button: Button) {
    let app_clone = app_instance.clone();
    srt_file_button.connect_clicked(move |_| {
        let window = app_clone.borrow().window.clone();
        let app_for_callback = app_clone.clone();

        open_file_dialog(
            &window,
            "Choose SRT file",
            &[("SRT files", &["*.srt"]), ("All files", &["*"])],
            move |path| {
                if let Some(p) = path {
                    app_for_callback.borrow_mut().set_srt_file(p);
                }
            },
        );
    });
}

// External audio file button handler
pub fn setup_external_audio_file_button_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, audio_file_button: Button) {
    let app_clone = app_instance.clone();
    audio_file_button.connect_clicked(move |_| {
        let window = app_clone.borrow().window.clone();
        let app_for_callback = app_clone.clone();

        open_file_dialog(
            &window,
            "Choose Audio file",
            &[
                ("Audio files", &["*.mp3", "*.aac", "*.ac3", "*.flac", "*.wav", "*.ogg", "*.m4a"]),
                ("All files", &["*"]),
            ],
            move |path| {
                if let Some(p) = path {
                    app_for_callback.borrow_mut().set_external_audio_file(p);
                }
            },
        );
    });
}

// External audio combo handlers
pub fn setup_external_audio_combo_handlers(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    // Language combo
    let app_clone_lang = app_instance.clone();
    app_instance.borrow().external_audio_language_combo.connect_selected_notify(move |combo| {
        let selected = combo.selected();
        let (language_code, language_title) = get_language_by_index(selected);

        if let Ok(app_ref) = app_clone_lang.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.external_audio_language = language_code.to_string();
                state_ref.external_audio_language_title = language_title.to_string();
                println!("🌍 Selected external audio language: {} ({})", language_title, language_code);
            }
        }

        // Update stream in list if external audio is loaded
        if let Ok(mut app_ref) = app_clone_lang.try_borrow_mut() {
            app_ref.update_external_audio_stream_in_list();
        }
    });

    // Volume combo
    let app_clone_vol = app_instance.clone();
    app_instance.borrow().external_audio_volume_combo.connect_selected_notify(move |combo| {
        let selected = combo.selected();
        let volume = match selected {
            0 => 1.0,   // No change (100%)
            1 => 0.5,   // Quiet (50%)
            2 => 0.75,  // Lower (75%)
            3 => 1.25,  // Louder (125%)
            4 => 1.5,   // Much louder (150%)
            _ => 1.0,
        };

        if let Ok(app_ref) = app_clone_vol.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.external_audio_volume = volume;
                println!("🔊 Selected audio volume: {}%", (volume * 100.0) as i32);
            }
        }
    });

    // Quality combo
    let app_clone_quality = app_instance.clone();
    app_instance.borrow().external_audio_quality_combo.connect_selected_notify(move |combo| {
        let selected = combo.selected();
        let quality = match selected {
            0 => "copy",
            1 => "320k",
            2 => "256k",
            3 => "192k",
            _ => "copy",
        };

        if let Ok(app_ref) = app_clone_quality.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.external_audio_quality = quality.to_string();
                println!("🎵 Selected audio quality: {}", quality);
            }
        }
    });

    // Format combo
    let app_clone_format = app_instance.clone();
    app_instance.borrow().external_audio_format_combo.connect_selected_notify(move |combo| {
        let selected = combo.selected();
        let format = match selected {
            0 => "copy",
            1 => "aac",
            2 => "ac3",
            3 => "mp3",
            _ => "copy",
        };

        if let Ok(app_ref) = app_clone_format.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.external_audio_format = format.to_string();
                println!("📀 Selected audio format: {}", format);
            }
        }
    });
}

// External audio delay input handler
pub fn setup_external_audio_delay_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, delay_input: Entry) {
    let app_clone = app_instance.clone();
    delay_input.connect_changed(move |entry| {
        let text = entry.text();
        if let Ok(delay) = text.parse::<i32>() {
            if let Ok(app_ref) = app_clone.try_borrow() {
                if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                    state_ref.external_audio_delay = delay;
                    println!("⏱️ Audio delay set to: {}ms", delay);
                }
            }
        }
    });
}

// External audio disposition handlers
pub fn setup_external_audio_disposition_handlers(
    app_instance: Rc<RefCell<MkvProcessorApp>>,
    default_check: CheckButton,
    forced_check: CheckButton
) {
    let app_clone_default = app_instance.clone();
    default_check.connect_toggled(move |check| {
        let is_active = check.is_active();
        if let Ok(app_ref) = app_clone_default.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.external_audio_default = is_active;
                println!("🏷️ External Audio Default: {}", is_active);
            }
        }

        // Update stream in list if external audio is loaded
        if let Ok(mut app_ref) = app_clone_default.try_borrow_mut() {
            app_ref.update_external_audio_stream_in_list();
        }
    });

    let app_clone_forced = app_instance.clone();
    forced_check.connect_toggled(move |check| {
        let is_active = check.is_active();
        if let Ok(app_ref) = app_clone_forced.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.external_audio_forced = is_active;
                println!("🏷️ External Audio Forced: {}", is_active);
            }
        }

        // Update stream in list if external audio is loaded
        if let Ok(mut app_ref) = app_clone_forced.try_borrow_mut() {
            app_ref.update_external_audio_stream_in_list();
        }
    });
}

// Extract button handler
pub fn setup_extract_button_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, extract_button: Button) {
    let app_clone = app_instance.clone();
    extract_button.connect_clicked(move |button| {
        println!("📤 Extract button clicked");

        button.set_sensitive(false);

        if let Ok(mut app_ref) = app_clone.try_borrow_mut() {
            app_ref.start_extraction_process();
        }

        let button_clone = button.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
            button_clone.set_sensitive(true);
            glib::ControlFlow::Break
        });
    });
}

// FIX: Async encoding combo handler to avoid double borrow
pub fn setup_encoding_combo_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, encoding_combo: adw::ComboRow) {
    let app_clone = app_instance.clone();
    encoding_combo.connect_selected_notify(move |combo| {
        let selected = combo.selected();
        let encoding = get_encoding_by_index(selected);

        // First update state without borrowing app
        if let Ok(app_ref) = app_clone.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.srt_encoding = encoding.to_string();
                println!("🔤 Selected encoding: {}", encoding);
            }
        }

        // Schedule async SRT stream update to avoid double borrow
        let app_clone_for_update = app_clone.clone();
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
            if let Ok(mut app_ref) = app_clone_for_update.try_borrow_mut() {
                app_ref.update_srt_stream_in_list();
            }
            gtk4::glib::ControlFlow::Break
        });
    });
}

// FIX: Async language combo handler to avoid double borrow
pub fn setup_language_combo_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, language_combo: adw::ComboRow) {
    let app_clone = app_instance.clone();
    language_combo.connect_selected_notify(move |combo| {
        let selected = combo.selected();
        let (language_code, language_title) = get_language_by_index(selected);

        // First update state without borrowing app
        if let Ok(app_ref) = app_clone.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.srt_language = language_code.to_string();
                state_ref.srt_language_title = language_title.to_string();
                println!("🌍 Selected subtitle language: {} ({})", language_title, language_code);
            }
        }

        // Schedule async SRT stream update to avoid double borrow
        let app_clone_for_update = app_clone.clone();
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
            if let Ok(mut app_ref) = app_clone_for_update.try_borrow_mut() {
                app_ref.update_srt_stream_in_list();
            }
            gtk4::glib::ControlFlow::Break
        });
    });
}

// FIX: Async disposition handlers to avoid double borrow
pub fn setup_disposition_handlers(
    app_instance: Rc<RefCell<MkvProcessorApp>>,
    srt_default_check: CheckButton,
    srt_forced_check: CheckButton
) {
    let app_clone_default = app_instance.clone();
    srt_default_check.connect_toggled(move |check| {
        let is_active = check.is_active();

        // First update state
        if let Ok(app_ref) = app_clone_default.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.srt_default = is_active;
                println!("🏷️ SRT Default: {}", is_active);
            }
        }

        // Schedule async SRT stream update to avoid double borrow
        let app_clone_for_update = app_clone_default.clone();
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
            if let Ok(mut app_ref) = app_clone_for_update.try_borrow_mut() {
                app_ref.update_srt_stream_in_list();
            }
            gtk4::glib::ControlFlow::Break
        });
    });

    let app_clone_forced = app_instance.clone();
    srt_forced_check.connect_toggled(move |check| {
        let is_active = check.is_active();

        // First update state
        if let Ok(app_ref) = app_clone_forced.try_borrow() {
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.srt_forced = is_active;
                println!("🏷️ SRT Forced: {}", is_active);
            }
        }

        // Schedule async SRT stream update to avoid double borrow
        let app_clone_for_update = app_clone_forced.clone();
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
            if let Ok(mut app_ref) = app_clone_for_update.try_borrow_mut() {
                app_ref.update_srt_stream_in_list();
            }
            gtk4::glib::ControlFlow::Break
        });
    });
}

pub fn setup_process_button_handler(app_instance: Rc<RefCell<MkvProcessorApp>>, process_button: Button) {
    let app_clone = app_instance.clone();
    process_button.connect_clicked(move |_| {
        let mut app_ref = app_clone.borrow_mut();

        if let Some(cancel_mode) = &app_ref.cancel_mode {
            if cancel_mode.load(std::sync::atomic::Ordering::Relaxed) {
                println!("🛑 Process button clicked in cancel mode");

                if let Some(cancel_flag) = &app_ref.cancel_flag_for_button {
                    let current_state = cancel_flag.load(std::sync::atomic::Ordering::Relaxed);
                    if !current_state {
                        cancel_flag.store(true, std::sync::atomic::Ordering::Relaxed);
                        println!("✅ Cancel flag set to true");

                        let clear_button_clone = app_ref.clear_button_bottom.clone();
                        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(2000), move || {
                            clear_button_clone.set_sensitive(true);
                            println!("🔓 Remove file button reactivated - cancel clicked timeout");
                            gtk4::glib::ControlFlow::Break
                        });

                        // 🎯 NOVO: Engine-specific cleanup
                        if let Some(output_file) = &app_ref.output_file_for_cleanup {
                            let output_file_clone = output_file.clone();
                            let engine = {
                                let state_ref = app_ref.state.borrow();
                                state_ref.processing_engine.clone()
                            };

                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_millis(500));

                                // 🎯 CHOOSE CLEANUP METHOD BASED ON ENGINE
                                match engine.as_str() {
                                    "mkvmerge" => {
                                        println!("🛑 Cleaning up MKVMerge processes");
                                        crate::utils::cleanup_mkvmerge_processes(&output_file_clone);
                                    }
                                    "ffmpeg" | _ => {
                                        println!("🛑 Cleaning up FFmpeg processes");
                                        crate::utils::cleanup_ffmpeg_processes(&output_file_clone);
                                    }
                                }
                            });
                        }
                    }
                }
                return;
            }
        }

        println!("🚀 Process button clicked in normal mode");

        app_ref.clear_button_bottom.set_sensitive(false);
        println!("🔒 Remove file button deactivated - Process button clicked");

        app_ref.start_processing_with_bash_progress();
    });
}

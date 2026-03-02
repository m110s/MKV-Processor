use gtk4::prelude::*;
use gtk4::{DropTarget, GestureClick, gdk::DragAction, gio, Box as GtkBox};
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::utils::open_file_dialog;

pub fn setup_main_drag_and_drop(app_instance: Rc<RefCell<MkvProcessorApp>>, drag_drop_page: GtkBox) {
    let drop_target = DropTarget::new(gio::File::static_type(), DragAction::COPY);
    
    let app_clone_drop = app_instance.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(file) = value.get::<gio::File>() {
            if let Some(path) = file.path() {
                let path_str = path.to_string_lossy().to_string();
                let path_lower = path_str.to_lowercase();
                if path_lower.ends_with(".mkv") || path_lower.ends_with(".mp4") || path_lower.ends_with(".avi") {
                    println!("🎬 Dropped file: {}", path_str);
                    app_clone_drop.borrow_mut().load_video_file(path_str);
                    return true;
                }
            }
        }
        false
    });
    
    // Visual feedback for drag enter/leave
    let drag_drop_page_clone_enter = drag_drop_page.clone();
    drop_target.connect_enter(move |_, _, _| {
        if let Some(child) = drag_drop_page_clone_enter.first_child() {
            child.add_css_class("drop-area-active");
        }
        DragAction::COPY
    });
    
    let drag_drop_page_clone_leave = drag_drop_page.clone();
    drop_target.connect_leave(move |_| {
        if let Some(child) = drag_drop_page_clone_leave.first_child() {
            child.remove_css_class("drop-area-active");
        }
    });
    
    // Click handler for file dialog
    let gesture_click = GestureClick::new();
    let app_clone_click = app_instance.clone();
    gesture_click.connect_pressed(move |_, _, _, _| {
        let window = app_clone_click.borrow().window.clone();
        let app_for_callback = app_clone_click.clone();

        open_file_dialog(
            &window,
            "Choose video file for processing",
            &[
                ("Video files", &["*.mkv", "*.mp4"]),
                ("MKV files", &["*.mkv"]),
                ("MP4 files", &["*.mp4"]),
                ("All files", &["*"]),
            ],
            move |path| {
                if let Some(p) = path {
                    println!("📁 Selected file: {}", p);
                    app_for_callback.borrow_mut().load_video_file(p);
                }
            },
        );
    });
    
    drag_drop_page.add_controller(drop_target);
    drag_drop_page.add_controller(gesture_click);
}

pub fn setup_srt_drag_and_drop(app_instance: Rc<RefCell<MkvProcessorApp>>, srt_file_box: GtkBox) {
    let drop_target = DropTarget::new(gio::File::static_type(), DragAction::COPY);
    
    let app_clone_drop = app_instance.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(file) = value.get::<gio::File>() {
            if let Some(path) = file.path() {
                let path_str = path.to_string_lossy().to_string();
                if path_str.to_lowercase().ends_with(".srt") {
                    app_clone_drop.borrow_mut().set_srt_file(path_str);
                    return true;
                }
            }
        }
        false
    });
    
    // Visual feedback
    let srt_box_clone_enter = srt_file_box.clone();
    drop_target.connect_enter(move |_, _, _| {
        srt_box_clone_enter.add_css_class("srt-drop-active");
        DragAction::COPY
    });
    
    let srt_box_clone_leave = srt_file_box.clone();
    drop_target.connect_leave(move |_| {
        srt_box_clone_leave.remove_css_class("srt-drop-active");
    });
    
    srt_file_box.add_controller(drop_target);
}

// NOVO: Setup audio drag and drop
pub fn setup_audio_drag_and_drop(app_instance: Rc<RefCell<MkvProcessorApp>>, audio_file_box: GtkBox) {
    let drop_target = DropTarget::new(gio::File::static_type(), DragAction::COPY);
    
    let app_clone_drop = app_instance.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(file) = value.get::<gio::File>() {
            if let Some(path) = file.path() {
                let path_str = path.to_string_lossy().to_string();
                let path_lower = path_str.to_lowercase();
                // Prihvati različite audio formate
                if path_lower.ends_with(".mp3") || path_lower.ends_with(".aac") || 
                   path_lower.ends_with(".ac3") || path_lower.ends_with(".flac") ||
                   path_lower.ends_with(".wav") || path_lower.ends_with(".ogg") ||
                   path_lower.ends_with(".m4a") {
                    println!("🎵 Dropped audio file: {}", path_str);
                    app_clone_drop.borrow_mut().set_external_audio_file(path_str);
                    return true;
                }
            }
        }
        false
    });
    
    // Visual feedback
    let audio_box_clone_enter = audio_file_box.clone();
    drop_target.connect_enter(move |_, _, _| {
        audio_box_clone_enter.add_css_class("srt-drop-active");  // Koristimo istu CSS klasu kao SRT
        DragAction::COPY
    });
    
    let audio_box_clone_leave = audio_file_box.clone();
    drop_target.connect_leave(move |_| {
        audio_box_clone_leave.remove_css_class("srt-drop-active");
    });
    
    audio_file_box.add_controller(drop_target);
}

pub fn setup_file_section_drag_and_drop(app_instance: Rc<RefCell<MkvProcessorApp>>, file_section: GtkBox) {
    let drop_target = DropTarget::new(gio::File::static_type(), DragAction::COPY);
    
    let app_clone_drop = app_instance.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(file) = value.get::<gio::File>() {
            if let Some(path) = file.path() {
                let path_str = path.to_string_lossy().to_string();
                let path_lower = path_str.to_lowercase();
                if path_lower.ends_with(".mkv") || path_lower.ends_with(".mp4") {
                    // Reset SRT file and state before loading new file
                    {
                        let app_ref = app_clone_drop.borrow();
                        let mut state_ref = app_ref.state.borrow_mut();
                        state_ref.srt_file = None;
                        state_ref.external_audio_file = None;  // NOVO: Reset external audio
                        state_ref.operation = "remux".to_string();
                    }
                    
                    // Reset SRT and Audio UI
                    let app_ref = app_clone_drop.borrow();
                    app_ref.srt_file_label.set_text("No SRT file selected");
                    app_ref.srt_file_label.remove_css_class("file-loaded");
                    app_ref.srt_file_label.add_css_class("dim-label");
                    
                    // NOVO: Reset external audio UI
                    app_ref.external_audio_file_label.set_text("No audio file selected");
                    app_ref.external_audio_file_label.remove_css_class("file-loaded");
                    app_ref.external_audio_file_label.add_css_class("dim-label");
                    
                    app_ref.srt_section.set_visible(false);
                    app_ref.advanced_section.set_visible(false);  // NOVO: Hide advanced section
                    app_ref.remux_radio.set_active(true);
                    app_ref.embed_radio.set_active(false);
                    app_ref.advanced_radio.set_active(false);  // NOVO: Reset advanced radio
                    drop(app_ref);
                    
                    // Load new file
                    app_clone_drop.borrow_mut().load_video_file(path_str);
                    
                    return true;
                }
            }
        }
        false
    });
    
    // Visual feedback
    let file_section_clone_enter = file_section.clone();
    drop_target.connect_enter(move |_, _, _| {
        file_section_clone_enter.add_css_class("file-drop-active");
        DragAction::COPY
    });
    
    let file_section_clone_leave = file_section.clone();
    drop_target.connect_leave(move |_| {
        file_section_clone_leave.remove_css_class("file-drop-active");
    });
    
    file_section.add_controller(drop_target);
}

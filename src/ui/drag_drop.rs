use gtk4::prelude::*;
use gtk4::{DropTarget, GestureClick, gdk, gdk::DragAction, gio, Box as GtkBox};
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
                if crate::utils::file_types::is_video(&path) {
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
            None,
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

/// Spuštanje fajla na listu stream-ova: titl i audio se dodaju, video se
/// učitava umesto trenutnog. Vrsta po ekstenziji (utils::file_types).
pub fn setup_streams_drop(app_instance: Rc<RefCell<MkvProcessorApp>>, target: gtk4::Frame) {
    use crate::utils::file_types::{FileKind, is_audio, is_subtitle, is_video};
    let drop_target = DropTarget::new(gdk::FileList::static_type(), DragAction::COPY);

    let app = app_instance.clone();
    let frame = target.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        frame.remove_css_class("file-drop-active");
        let Ok(list) = value.get::<gdk::FileList>() else { return false };
        let paths: Vec<_> = list.files().iter().filter_map(|f| f.path()).collect();
        // Video zamenjuje trenutni fajl — samo kad je spušten sam
        if let [one] = paths.as_slice() {
            if is_video(one) {
                app.borrow_mut().load_video_file(one.to_string_lossy().to_string());
                return true;
            }
        }
        let mut added = false;
        for path in paths.iter().filter(|p| FileKind::of(p) != FileKind::Video) {
            let p = path.to_string_lossy().to_string();
            if is_subtitle(path) {
                app.borrow_mut().set_srt_file(p);
                added = true;
            } else if is_audio(path) {
                app.borrow_mut().set_external_audio_file(p);
                added = true;
            }
        }
        added
    });

    let t = target.clone();
    drop_target.connect_enter(move |_, _, _| {
        t.add_css_class("file-drop-active");
        DragAction::COPY
    });
    let t = target.clone();
    drop_target.connect_leave(move |_| t.remove_css_class("file-drop-active"));
    target.add_controller(drop_target);
}

pub fn setup_file_section_drag_and_drop(app_instance: Rc<RefCell<MkvProcessorApp>>, file_section: GtkBox) {
    let drop_target = DropTarget::new(gio::File::static_type(), DragAction::COPY);
    
    // Novi video umesto trenutnog (load_video_file sam resetuje eksterne stream-ove)
    let app_clone_drop = app_instance.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        let Some(path) = value.get::<gio::File>().ok().and_then(|f| f.path()) else { return false };
        if !crate::utils::file_types::is_video(&path) {
            return false;
        }
        app_clone_drop.borrow_mut().load_video_file(path.to_string_lossy().to_string());
        true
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

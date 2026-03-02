/// 🚀 POPRAVKA: Setup auto-scroll controller// ui/stream_drag_drop.rs - POPRAVLJENA VERZIJA sa smanjenom brzinom scroll-a i čišćim vizuelima
use gtk4::prelude::*;
use gtk4::{
    ListBox, DropTarget, DragSource, ScrolledWindow, 
    gdk::{DragAction, ContentProvider}, glib, Box as GtkBox,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock; 

use crate::models::AppState;

// 🎯 NOVO: Globalni DnD state koji dele svi delovi koda
static DND_IN_PROGRESS: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Setup drag and drop za stream list reordering
pub fn setup_stream_list_drag_and_drop<F>(
    listbox: &ListBox, 
    state: Rc<RefCell<AppState>>, 
    update_callback: F, 
) 
where 
    F: Fn() + 'static + Clone,
{
    // println!("🎯 Postavlja stream lista drag & drop FĂRĂ plavi okvir");
    
    // Pronađi parent ScrolledWindow za auto-scroll funkcionalnost
    if let Some(scroll) = find_parent_scrolled_window(&listbox.clone().upcast::<gtk4::Widget>()) {
        setup_auto_scroll_controller(&scroll, listbox, state, update_callback);
    } else {
        // println!("⚠️ ScrolledWindow nije pronađen - auto-scroll nedostupan");
    }
}

/// 🚀 RADIKALNO REŠENJE: Auto-scroll SAMO preko motion controller-a
fn setup_auto_scroll_controller<F>(
    scroll: &ScrolledWindow,
    listbox: &ListBox,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
) 
where 
    F: Fn() + 'static + Clone,
{
    // Kreiranje auto-scroll state tracking
    let auto_scroll_active = Arc::new(AtomicBool::new(false));
    let scroll_direction = Arc::new(std::sync::Mutex::new(ScrollDirection::None));

    // 🎯 IZMENI OVO - koristi globalni DND_IN_PROGRESS umesto lokalnog
    let drag_in_progress = DND_IN_PROGRESS.get_or_init(|| Arc::new(AtomicBool::new(false))).clone();
    
    // Motion controller za tracking mouse pozicije tokom drag-a
    let motion_controller = gtk4::EventControllerMotion::new();
    
    let scroll_clone = scroll.clone();
    let auto_scroll_active_clone = auto_scroll_active.clone();
    let scroll_direction_clone = scroll_direction.clone();
    let drag_in_progress_clone = drag_in_progress.clone();
    
    motion_controller.connect_motion(move |_, _x, y| {
        // 🎯 VAŽNO: Proveravaj samo ako je DnD aktivan
        if !drag_in_progress_clone.load(Ordering::Relaxed) {
            // Ako nije DnD aktivan, deaktiviraj auto-scroll
            auto_scroll_active_clone.store(false, Ordering::Relaxed);
            if let Ok(mut direction) = scroll_direction_clone.try_lock() {
                *direction = ScrollDirection::None;
            }
            return;
        }
        
        let scroll_height = scroll_clone.height() as f64;
        let scroll_zone = 40.0;
        
        // Odredi scroll pravac na osnovu mouse pozicije
        let new_direction = if y < scroll_zone {
            ScrollDirection::Up
        } else if y > scroll_height - scroll_zone {
            ScrollDirection::Down
        } else {
            ScrollDirection::None
        };
        
        // Ažuriraj scroll pravac
        if let Ok(mut direction) = scroll_direction_clone.try_lock() {
            *direction = new_direction;
        }
        
        // 🎯 NOVO: Aktiviraj auto-scroll čim uđe u scroll zonu
        if new_direction != ScrollDirection::None {
            auto_scroll_active_clone.store(true, Ordering::Relaxed);
            // println!("📍 Auto-scroll aktiviran (DnD active: {})", drag_in_progress_clone.load(Ordering::Relaxed));
        } else {
            auto_scroll_active_clone.store(false, Ordering::Relaxed);
        }
    });
    
    // Motion leave - deaktiviraj auto-scroll
    let auto_scroll_active_leave = auto_scroll_active.clone();
    motion_controller.connect_leave(move |_| {
        auto_scroll_active_leave.store(false, Ordering::Relaxed);
        // println!("🚶 Mouse left scroll area - auto-scroll DEAKTIVIRAN");
    });
    
    // Dodaj motion controller na scroll
    scroll.add_controller(motion_controller);
    
    // Setup auto-scroll timer
    setup_auto_scroll_timer(
        scroll.clone(),
        auto_scroll_active.clone(),
        scroll_direction.clone(),
    );
    
    // 🎯 KRITIČNO: UKLANJAM setup_individual_drag_activation potpuno!
    // Nema više DropTarget-a na listbox-u - auto-scroll radi SAMO preko motion
    
    // 🎯 NOVO: Setup DnD tracking na listbox
    setup_drag_tracking(listbox, drag_in_progress.clone());
    
    // println!("🎯 Auto-scroll SAMO preko motion controller - BEZ DropTarget na listbox");
    
    let _state_ref = state;
    let _update_ref = update_callback;
}

/// 🚀 NAJSPORIJI: Setup auto-scroll timer sa VEOMA SPORIJOM brzinom
fn setup_auto_scroll_timer(
    scroll: ScrolledWindow,
    auto_scroll_active: Arc<AtomicBool>,
    scroll_direction: Arc<std::sync::Mutex<ScrollDirection>>,
) {
    // 🎯 NAJSPORIJI timer: 150ms umesto 100ms za jos sporiji scroll
    glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
        if !auto_scroll_active.load(Ordering::Relaxed) {
            return glib::ControlFlow::Continue;
        }
        
        let direction = if let Ok(dir) = scroll_direction.try_lock() {
            *dir
        } else {
            return glib::ControlFlow::Continue;
        };
        
        match direction {
            ScrollDirection::Up => {
                let vadj = scroll.vadjustment();
                let current = vadj.value();
                // 🎯 NAJSPORIJI scroll: 0.5x step_increment (pola koraka)
                let step = vadj.step_increment() * 0.5; 
                let new_value = (current - step).max(vadj.lower());
                
                if new_value != current {
                    vadj.set_value(new_value);
                    // println!("🔼 Auto-scroll UP (slow): {:.0} -> {:.0}", current, new_value);
                }
            }
            ScrollDirection::Down => {
                let vadj = scroll.vadjustment();
                let current = vadj.value();
                // 🎯 NAJSPORIJI scroll: 0.5x step_increment (pola koraka)
                let step = vadj.step_increment() * 0.5; 
                let max_value = vadj.upper() - vadj.page_size();
                let new_value = (current + step).min(max_value);
                
                if new_value != current {
                    vadj.set_value(new_value);
                    // println!("🔽 Auto-scroll DOWN (slow): {:.0} -> {:.0}", current, new_value);
                }
            }
            ScrollDirection::None => {
                // Ne radi ništa
            }
        }
        
        glib::ControlFlow::Continue
    });
    
    // println!("⏰ Auto-scroll timer setup sa NAJSPORIJOM brzinom");
}

/// Helper enum za scroll direction
#[derive(Debug, Clone, Copy, PartialEq)]
enum ScrollDirection {
    None,
    Up,
    Down,
}

/// 🎯 NOVO: Praćenje DnD stanja preko DragSource signala (bez plavog okvira)
fn setup_drag_tracking(listbox: &ListBox, drag_in_progress: Arc<AtomicBool>) {
    // Umesto DropTarget-a na listbox, koristimo globalni state koji će
    // biti kontrolisan od strane individualnih DragSource-ova na row-ovima
    
    // Ova funkcija sada samo priprema state, a kontrola će biti iz
    // setup_drag_visual_feedback funkcije
    // println!("🎯 DnD tracking pripremljen (bez DropTarget na listbox)");
    
    // Ne dodajemo nikakve controller-e na listbox da izbegnemo plavi okvir
    let _ = listbox; // Samo da izbegnemo warning za nekorišćen parametar
    let _ = drag_in_progress; // Samo da izbegnemo warning za nekorišćen parametar
}

/// Kreiranje drag source-a za stream row
pub fn create_stream_drag_source(display_idx: usize) -> DragSource {
    let drag_source = DragSource::new();
    drag_source.set_actions(DragAction::MOVE);
    
    // Kreiranje content provider sa display index
    let drag_data = format!("stream:{}", display_idx);
    let content = ContentProvider::for_value(&drag_data.to_value());
    drag_source.set_content(Some(&content));
    
    // println!("🎯 Kreiran drag source za stream na poziciji {}", display_idx);
    drag_source
}

/// Kreiranje drop target-a za stream row - ENHANCED sa auto-scroll integration
pub fn create_stream_drop_target<F>(
    display_idx: usize,
    state: Rc<RefCell<AppState>>,
    listbox: ListBox,
    update_callback: F,
) -> DropTarget 
where 
    F: Fn() + 'static + Clone,
{
    let drop_target = DropTarget::new(glib::Type::STRING, DragAction::MOVE);
    
    let state_for_drop = state.clone();
    let update_callback_for_drop = update_callback.clone();
    let listbox_for_drop = listbox.clone();
    
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(drag_data) = value.get::<String>() {
            if let Some(dragged_display_idx_str) = drag_data.strip_prefix("stream:") {
                if let Ok(dragged_display_idx) = dragged_display_idx_str.parse::<usize>() {
                    // println!("📦 Obrađujem drop: {} → {}", dragged_display_idx, display_idx);
                    
                    return handle_stream_drop(
                        dragged_display_idx,
                        display_idx,
                        state_for_drop.clone(),
                        listbox_for_drop.clone(),
                        update_callback_for_drop.clone(),
                    );
                }
            }
        }
        false
    });
    
    // println!("🎯 Kreiran drop target za stream na poziciji {}", display_idx);
    drop_target
}

/// Obradi drop operaciju i reorder
fn handle_stream_drop<F>(
    dragged_idx: usize,
    target_idx: usize,
    state: Rc<RefCell<AppState>>,
    listbox: ListBox,
    update_callback: F,
) -> bool 
where 
    F: Fn() + 'static + Clone,
{
    // Sprečava drop na sebe
    if dragged_idx == target_idx {
        // println!("⚠️ Ne mogu da drop-ujem stream na sebe");
        return false;
    }
    
    // Reorder stream-ova u display order
    if let Ok(mut state_ref) = state.try_borrow_mut() {
        let _old_order = state_ref.streams_display_order.clone();
        state_ref.move_stream_in_display_order(dragged_idx, target_idx);
        
        // println!("🔄 Stream order promenjen:");
        // println!("   Stari: {:?}", old_order);
        // println!("   Novi: {:?}", state_ref.streams_display_order);
    } else {
        // println!("❌ Neuspešan borrow state za reorder");
        return false;
    }
    
    // Osveži UI nakon reorder-a
    schedule_ui_refresh(listbox, state, update_callback);
    
    true
}

/// Zakažaj UI refresh nakon kratkog delay-a
fn schedule_ui_refresh<F>(
    listbox: ListBox,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
) 
where 
    F: Fn() + 'static + Clone,
{
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        refresh_streams_list_after_reorder(listbox.clone(), state.clone(), update_callback.clone());
        glib::ControlFlow::Break
    });
}

/// Osveži celu stream listu nakon reorder-a
fn refresh_streams_list_after_reorder<F>(
    listbox: ListBox,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
) 
where 
    F: Fn() + 'static + Clone,
{
    let state_ref = state.borrow();
    let streams = state_ref.streams.clone();
    drop(state_ref);
    
    // Import populate funkciju iz components
    crate::ui::components::populate_streams_list(&listbox, streams, state, update_callback);
    // println!("🔄 Stream lista osvežena nakon DnD reorder");
}

/// Setup vizuelni feedback za drag operacije
pub fn setup_drag_visual_feedback(
    row_container: &GtkBox,
    drag_source: &DragSource,
    drop_target: &DropTarget,
) {
    // 🎯 Koristi globalni DnD state
    let drag_in_progress = DND_IN_PROGRESS.get_or_init(|| Arc::new(AtomicBool::new(false))).clone();
    
    // Drag begin - dodaj dragging class i označi da je DnD aktivan
    let row_for_drag_begin = row_container.clone();
    let dnd_state_begin = drag_in_progress.clone();
    drag_source.connect_drag_begin(move |_, _| {
        row_for_drag_begin.add_css_class("stream-row-dragging");
        dnd_state_begin.store(true, Ordering::Relaxed);
        // println!("🎯 DnD STARTED - setting global state to TRUE");
        // println!("🎨 Dodat dragging vizuelni feedback");
    });
    
    // Drag end - ukloni dragging class i označi da DnD nije aktivan
    let row_for_drag_end = row_container.clone();
    let dnd_state_end = drag_in_progress.clone();
    drag_source.connect_drag_end(move |_, _, _| {
        row_for_drag_end.remove_css_class("stream-row-dragging");
        dnd_state_end.store(false, Ordering::Relaxed);
        // println!("🎯 DnD ENDED - setting global state to FALSE");
        // println!("🎨 Uklonjen dragging vizuelni feedback");
    });
    
    // Drop enter - dodaj drop target class
    let row_for_drop_enter = row_container.clone();
    drop_target.connect_enter(move |_, _, _| {
        row_for_drop_enter.add_css_class("stream-row-drop-target");
        // println!("🎨 Dodat drop target vizuelni feedback");
        DragAction::MOVE
    });
    
    // Drop leave - ukloni drop target class
    let row_for_drop_leave = row_container.clone();
    drop_target.connect_leave(move |_| {
        row_for_drop_leave.remove_css_class("stream-row-drop-target");
        // println!("🎨 Uklonjen drop target vizuelni feedback");
    });
}

/// 🚀 Helper funkcija za pronalaženje parent ScrolledWindow
fn find_parent_scrolled_window(widget: &gtk4::Widget) -> Option<ScrolledWindow> {
    let mut current = Some(widget.clone());
    while let Some(widget) = current {
        if let Ok(scroll) = widget.clone().downcast::<ScrolledWindow>() {
            // println!("✅ Pronađen parent ScrolledWindow za auto-scroll");
            return Some(scroll);
        }
        current = widget.parent();
    }
    // println!("❌ Parent ScrolledWindow nije pronađen");
    None
}

/// Utility funkcija za pronalaženje actual stream index po display poziciji
pub fn find_stream_index_by_display_position(state: &AppState, display_idx: usize) -> Option<usize> {
    state.streams_display_order.get(display_idx).copied()
}

/// Validacija display order integriteta
pub fn validate_display_order(state: &AppState) -> bool {
    let expected_len = state.streams.len();
    let actual_len = state.streams_display_order.len();
    
    if expected_len != actual_len {
        // println!("❌ Display order length mismatch: expected {}, got {}", expected_len, actual_len);
        return false;
    }
    
    // Proveri za duplikate indekse
    let mut seen_indices = std::collections::HashSet::new();
    for &idx in &state.streams_display_order {
        if !seen_indices.insert(idx) {
            // println!("❌ Duplikat index {} u display order", idx);
            return false;
        }
        
        if idx >= expected_len {
            // println!("❌ Nevaljan index {} u display order (max: {})", idx, expected_len - 1);
            return false;
        }
    }
    
    // println!("✅ Display order je valjan");
    true
}

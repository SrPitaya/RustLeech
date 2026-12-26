use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{CloseRequestResponse, ComponentHandle, SharedString, VecModel};

use crate::config::save_config;
use crate::engine_models::{PendingTorrent, TrackedTorrent};
use crate::helpers::extract_sources;
use crate::ui_bridge::{present_pending, refresh_files_modal, show_toast, sync_ui, AppState};
use crate::ui_format::{folder_display_label, ToastKind};
use crate::{MainWindow, TorrentItemData};

#[derive(Clone)]
pub struct AppContext {
    pub ui: slint::Weak<MainWindow>,
    pub state: Arc<Mutex<AppState>>,
    pub rt: tokio::runtime::Handle,
}

impl AppContext {
    pub fn new(ui: &MainWindow, state: Arc<Mutex<AppState>>, rt: tokio::runtime::Handle) -> Self {
        Self {
            ui: ui.as_weak(),
            state,
            rt,
        }
    }
}

pub fn enqueue_sources(sources: Vec<String>, ctx: AppContext) {
    if sources.is_empty() {
        return;
    }

    let engine = ctx.state.lock().unwrap().engine.clone();
    let rt = ctx.rt.clone();
    rt.spawn(async move {
        for source in sources {
            let result = engine.inspect_source(&source).await;
            let ctx_ui = ctx.clone();
            let _ = slint::invoke_from_event_loop(move || handle_inspected_source(ctx_ui, result));
        }
    });
}

pub fn register_window_events(ui: &MainWindow, ctx: &AppContext) {
    let close_ctx = ctx.clone();
    ui.window().on_close_requested(move || {
        {
            let mut st = close_ctx.state.lock().unwrap();
            st.window_visible = false;
            st.window_focused = false;
        }
        if let Some(window) = close_ctx.ui.upgrade() {
            let _ = window.hide();
        }
        CloseRequestResponse::KeepWindowShown
    });

    let event_ctx = ctx.clone();
    ui.window().on_winit_window_event(move |_window, event| {
        match event {
            winit::event::WindowEvent::Focused(focused) => {
                event_ctx.state.lock().unwrap().window_focused = *focused;
            }
            winit::event::WindowEvent::HoveredFile(_) => {
                if let Some(window) = event_ctx.ui.upgrade() {
                    window.set_is_drag_hover(true);
                }
            }
            winit::event::WindowEvent::HoveredFileCancelled => {
                if let Some(window) = event_ctx.ui.upgrade() {
                    window.set_is_drag_hover(false);
                }
            }
            winit::event::WindowEvent::DroppedFile(path) => {
                if let Some(window) = event_ctx.ui.upgrade() {
                    window.set_is_drag_hover(false);
                }
                if let Some(path_str) = path.to_str() {
                    enqueue_sources(vec![path_str.to_string()], event_ctx.clone());
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

pub fn register_callbacks(
    ui: &MainWindow,
    ctx: &AppContext,
    torrents_model: &Rc<VecModel<TorrentItemData>>,
) {
    register_source_callbacks(ui, ctx);
    register_pending_callbacks(ui, ctx);
    register_torrent_callbacks(ui, ctx, torrents_model);
}

fn register_source_callbacks(ui: &MainWindow, ctx: &AppContext) {
    let submit_ctx = ctx.clone();
    ui.on_submit_source(move |raw| {
        if let Some(window) = submit_ctx.ui.upgrade() {
            window.set_source_input(SharedString::new());
        }
        enqueue_sources(extract_sources(&raw), submit_ctx.clone());
    });

    let change_ctx = ctx.clone();
    ui.on_source_changed(move |raw| {
        let trimmed = raw.trim();
        let is_ready = trimmed.starts_with("magnet:?")
            || (trimmed.ends_with(".torrent") && PathBuf::from(trimmed).exists());
        if is_ready {
            if let Some(window) = change_ctx.ui.upgrade() {
                window.set_source_input(SharedString::new());
            }
            enqueue_sources(vec![trimmed.to_string()], change_ctx.clone());
        }
    });

    let pick_ctx = ctx.clone();
    ui.on_pick_torrent_file(move || {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Torrent files", &["torrent"])
            .pick_files()
        {
            let sources = files
                .into_iter()
                .filter_map(|p| p.to_str().map(str::to_string))
                .collect();
            enqueue_sources(sources, pick_ctx.clone());
        }
    });

    let folder_ctx = ctx.clone();
    ui.on_pick_save_folder(move || {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            let mut st = folder_ctx.state.lock().unwrap();
            st.config.save_path = folder.clone();
            save_config(&st.config);
            if let Some(window) = folder_ctx.ui.upgrade() {
                window.set_save_folder_label(SharedString::from(folder_display_label(&folder)));
                show_toast(
                    &window,
                    &mut st,
                    &format!("Folder: {}", folder.display()),
                    ToastKind::Info,
                );
            }
        }
    });

    let limit_ctx = ctx.clone();
    ui.on_rate_limit_changed(move |mbps| {
        let limit = mbps.max(0) as u32;
        let mut st = limit_ctx.state.lock().unwrap();
        st.config.download_limit_mbps = limit;
        save_config(&st.config);
        st.engine.set_download_limit_mbps(limit);
    });

    let auto_pause_ctx = ctx.clone();
    ui.on_auto_pause_toggled(move |enabled| {
        let mut st = auto_pause_ctx.state.lock().unwrap();
        st.config.auto_pause_on_complete = enabled;
        save_config(&st.config);
    });
}

fn register_pending_callbacks(ui: &MainWindow, ctx: &AppContext) {
    let toggle_ctx = ctx.clone();
    ui.on_toggle_pending_file(move |index| {
        let st = &mut *toggle_ctx.state.lock().unwrap();
        if let Some(front) = st.pending_queue.front_mut() {
            if let Some(file) = front.files.iter_mut().find(|f| f.index as i32 == index) {
                file.selected = !file.selected;
            }
            if let Some(window) = toggle_ctx.ui.upgrade() {
                present_pending(&window, front);
            }
        }
    });

    let select_all_ctx = ctx.clone();
    ui.on_select_all_pending(move |select_all| {
        let st = &mut *select_all_ctx.state.lock().unwrap();
        if let Some(front) = st.pending_queue.front_mut() {
            for file in &mut front.files {
                file.selected = select_all;
            }
            if let Some(window) = select_all_ctx.ui.upgrade() {
                present_pending(&window, front);
            }
        }
    });

    let confirm_ctx = ctx.clone();
    ui.on_confirm_pending_download(move || {
        let (pending, save_path, engine) = {
            let mut st = confirm_ctx.state.lock().unwrap();
            let Some(pending) = pop_and_show_next_pending(&mut st, &confirm_ctx.ui) else {
                return;
            };
            (pending, st.config.save_path.clone(), st.engine.clone())
        };

        let done_ctx = confirm_ctx.clone();
        confirm_ctx.rt.spawn(async move {
            let res = engine.start_pending(pending, save_path.clone()).await;
            let _ = slint::invoke_from_event_loop(move || {
                handle_started_torrent(done_ctx, res, save_path);
            });
        });
    });

    let cancel_ctx = ctx.clone();
    ui.on_cancel_pending_download(move || {
        pop_and_show_next_pending(&mut cancel_ctx.state.lock().unwrap(), &cancel_ctx.ui);
    });
}

fn register_torrent_callbacks(
    ui: &MainWindow,
    ctx: &AppContext,
    torrents_model: &Rc<VecModel<TorrentItemData>>,
) {
    let pause_ctx = ctx.clone();
    ui.on_toggle_pause_id(move |id_str| {
        let Some(id) = parse_torrent_id(&id_str) else {
            return;
        };
        let mut st = pause_ctx.state.lock().unwrap();
        let result = st.engine.toggle_pause(&pause_ctx.rt, id);
        if let Some(window) = pause_ctx.ui.upgrade() {
            match result {
                Ok(Some(true)) => show_toast(&window, &mut st, "Download paused", ToastKind::Info),
                Ok(Some(false)) => {
                    show_toast(&window, &mut st, "Download resumed", ToastKind::Info)
                }
                Ok(None) => {}
                Err(err) => show_toast(&window, &mut st, &err, ToastKind::Error),
            }
        }
    });

    let retry_ctx = ctx.clone();
    ui.on_retry_id(move |id_str| {
        let Some(id) = parse_torrent_id(&id_str) else {
            return;
        };
        let mut st = retry_ctx.state.lock().unwrap();
        if let Some(tracked) = st.torrents.iter_mut().find(|t| t.id == id) {
            tracked.error_notified = false;
        }
        let result = st.engine.retry(&retry_ctx.rt, id);
        if let Some(window) = retry_ctx.ui.upgrade() {
            match result {
                Ok(()) => show_toast(&window, &mut st, "Retrying download", ToastKind::Info),
                Err(err) => show_toast(&window, &mut st, &err, ToastKind::Error),
            }
        }
    });

    let remove_ctx = ctx.clone();
    ui.on_confirm_remove_id(move |id_str, delete_files| {
        let Some(id) = parse_torrent_id(&id_str) else {
            return;
        };
        let mut st = remove_ctx.state.lock().unwrap();
        let result = st.engine.delete(&remove_ctx.rt, id, delete_files);
        if let Some(window) = remove_ctx.ui.upgrade() {
            match result {
                Ok(()) => {
                    st.torrents.retain(|t| t.id != id);
                    let msg = if delete_files {
                        "Torrent and files deleted"
                    } else {
                        "Torrent removed from list"
                    };
                    show_toast(&window, &mut st, msg, ToastKind::Info);
                }
                Err(err) => show_toast(&window, &mut st, &err, ToastKind::Error),
            }
        }
    });

    let files_ctx = ctx.clone();
    ui.on_open_files_modal(move |id_str| {
        let Some(id) = parse_torrent_id(&id_str) else {
            return;
        };
        let st = files_ctx.state.lock().unwrap();
        let title = st
            .torrents
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "Files".to_string());
        if let Some(window) = files_ctx.ui.upgrade() {
            window.set_files_modal_id(id_str);
            window.set_files_modal_title(SharedString::from(title));
            refresh_files_modal(&window, &st.engine, id);
            window.set_files_modal_open(true);
        }
    });

    let open_folder_ctx = ctx.clone();
    ui.on_open_torrent_folder(move |id_str| {
        let Some(id) = parse_torrent_id(&id_str) else {
            return;
        };
        if let Some(tracked) = open_folder_ctx
            .state
            .lock()
            .unwrap()
            .torrents
            .iter()
            .find(|t| t.id == id)
        {
            open_explorer_folder(&tracked.save_path);
        }
    });

    let filter_ctx = ctx.clone();
    let filter_model = torrents_model.clone();
    ui.on_filter_changed(move |_| {
        if let Some(window) = filter_ctx.ui.upgrade() {
            sync_ui(
                &window,
                &mut filter_ctx.state.lock().unwrap(),
                &filter_model,
                &filter_ctx.rt,
            );
        }
    });
}

fn handle_inspected_source(ctx: AppContext, result: Result<PendingTorrent, String>) {
    let Some(window) = ctx.ui.upgrade() else {
        return;
    };
    let mut st = ctx.state.lock().unwrap();
    match result {
        Ok(pending) => {
            let should_open = st.pending_queue.is_empty() && !window.get_add_modal_open();
            st.pending_queue.push_back(pending);
            if should_open {
                if let Some(front) = st.pending_queue.front() {
                    present_pending(&window, front);
                }
            }
        }
        Err(err) => {
            show_toast(
                &window,
                &mut st,
                &format!("Failed to read torrent: {err}"),
                ToastKind::Error,
            );
        }
    }
}

fn handle_started_torrent(
    ctx: AppContext,
    result: Result<(usize, String), String>,
    save_path: PathBuf,
) {
    let Some(window) = ctx.ui.upgrade() else {
        return;
    };
    let mut st = ctx.state.lock().unwrap();
    match result {
        Ok((id, name)) => {
            if !st.torrents.iter().any(|t| t.id == id) {
                st.torrents.push(TrackedTorrent {
                    id,
                    name: name.clone(),
                    save_path,
                    completed_notified: false,
                    error_notified: false,
                });
            }
            show_toast(
                &window,
                &mut st,
                &format!("Downloading: {name}"),
                ToastKind::Success,
            );
        }
        Err(err) => {
            show_toast(
                &window,
                &mut st,
                &format!("Failed to start: {err}"),
                ToastKind::Error,
            );
        }
    }
}

fn pop_and_show_next_pending(
    st: &mut AppState,
    ui_weak: &slint::Weak<MainWindow>,
) -> Option<PendingTorrent> {
    let popped = st.pending_queue.pop_front();
    if let Some(next) = st.pending_queue.front() {
        if let Some(window) = ui_weak.upgrade() {
            present_pending(&window, next);
        }
    }
    popped
}

fn parse_torrent_id(id_str: &SharedString) -> Option<usize> {
    id_str.parse::<usize>().ok()
}

fn open_explorer_folder(path: &Path) {
    let _ = Command::new("explorer").arg(path).spawn();
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod engine;
mod engine_models;
mod handlers;
mod helpers;
mod notify;
mod tray;
mod ui_bridge;
mod ui_format;

use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use config::load_config;
use engine::TorrentEngine;
use handlers::{enqueue_sources, register_callbacks, register_window_events, AppContext};
use tray::{TrayAction, TrayController};
use ui_bridge::{show_toast, sync_ui, AppState};
use ui_format::{folder_display_label, ToastKind};

slint::include_modules!();

fn main() -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()?;
    let rt_handle = rt.handle().clone();

    let cfg = load_config();
    let engine = TorrentEngine::new(&rt_handle, &cfg.save_path, cfg.download_limit_mbps)?;
    let state = Arc::new(Mutex::new(AppState::new(engine, cfg.clone())));
    let tray = TrayController::new();

    let ui = MainWindow::new()?;
    let torrents_model = Rc::new(VecModel::<TorrentItemData>::default());
    ui.set_torrents(ModelRc::from(torrents_model.clone()));
    ui.set_save_folder_label(SharedString::from(folder_display_label(&cfg.save_path)));
    ui.set_download_limit_mbps(cfg.download_limit_mbps as i32);
    ui.set_auto_pause_on_complete(cfg.auto_pause_on_complete);

    let ctx = AppContext::new(&ui, state, rt_handle);
    register_window_events(&ui, &ctx);
    register_callbacks(&ui, &ctx, &torrents_model);

    // Handle .torrent files or magnet: links passed via file/protocol associations.
    let cli_sources: Vec<String> = std::env::args().skip(1).collect();
    if !cli_sources.is_empty() {
        enqueue_sources(cli_sources, ctx.clone());
    }

    let timer = Timer::default();
    let timer_ctx = ctx.clone();
    let timer_model = torrents_model;
    timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        for action in tray.poll_actions() {
            match action {
                TrayAction::OpenWindow => {
                    timer_ctx.state.lock().unwrap().window_visible = true;
                    if let Some(window) = timer_ctx.ui.upgrade() {
                        let _ = window.show();
                    }
                }
                TrayAction::PauseAll => {
                    let mut st = timer_ctx.state.lock().unwrap();
                    st.engine.pause_all(&timer_ctx.rt);
                    if let Some(window) = timer_ctx.ui.upgrade() {
                        show_toast(&window, &mut st, "All downloads paused", ToastKind::Info);
                    }
                }
                TrayAction::Quit => {
                    let _ = slint::quit_event_loop();
                }
            }
        }

        if let Some(window) = timer_ctx.ui.upgrade() {
            sync_ui(
                &window,
                &mut timer_ctx.state.lock().unwrap(),
                &timer_model,
                &timer_ctx.rt,
            );
        }
    });

    ui.show()?;
    // Keep the event loop running after hiding to the system tray until Quit is selected.
    slint::run_event_loop_until_quit()?;
    Ok(())
}

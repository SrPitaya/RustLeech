use std::collections::VecDeque;
use std::rc::Rc;

use slint::{ModelRc, SharedString, VecModel};

use crate::config::AppConfig;
use crate::engine::TorrentEngine;
use crate::engine_models::{PendingTorrent, TorrentSnapshot, TrackedTorrent};
use crate::helpers::format_bytes;
use crate::notify::send_system_notification;
use crate::ui_format::{
    build_sparkline_svg, to_item_data, update_model_in_place, ToastKind, TorrentFilter,
};
use crate::{MainWindow, PendingFileData, TorrentFileData, TorrentItemData};

const SPARKLINE_LEN: usize = 32;
const TOAST_DURATION_TICKS: u8 = 18;

pub struct AppState {
    pub engine: TorrentEngine,
    pub config: AppConfig,
    pub torrents: Vec<TrackedTorrent>,
    pub pending_queue: VecDeque<PendingTorrent>,
    pub dl_history: VecDeque<f64>,
    pub tick: u64,
    pub toast_ticks_left: u8,
    pub window_visible: bool,
    pub window_focused: bool,
    last_sparkline: String,
    last_dl_text: String,
    last_ul_text: String,
    last_peers: i32,
    last_counts: (i32, i32, i32, i32),
    last_pulse_active: bool,
}

#[derive(Default)]
struct TickMetrics {
    total_dl: f64,
    total_ul: f64,
    total_peers: i32,
    count_all: i32,
    count_downloading: i32,
    count_completed: i32,
    count_paused: i32,
    items: Vec<TorrentItemData>,
}

impl AppState {
    pub fn new(engine: TorrentEngine, config: AppConfig) -> Self {
        let torrents = engine.restored_torrents(&config.save_path);
        Self {
            engine,
            config,
            torrents,
            pending_queue: VecDeque::new(),
            dl_history: VecDeque::from(vec![0.0; SPARKLINE_LEN]),
            tick: 0,
            toast_ticks_left: 0,
            window_visible: true,
            window_focused: true,
            last_sparkline: String::new(),
            last_dl_text: String::new(),
            last_ul_text: String::new(),
            last_peers: -1,
            last_counts: (-1, -1, -1, -1),
            last_pulse_active: false,
        }
    }
}

pub fn should_notify_system(window_visible: bool, window_focused: bool) -> bool {
    !window_visible || !window_focused
}

pub fn show_toast(ui: &MainWindow, state: &mut AppState, msg: &str, kind: ToastKind) {
    state.toast_ticks_left = TOAST_DURATION_TICKS;
    ui.set_toast_text(SharedString::from(msg));
    ui.set_toast_kind(SharedString::from(kind.as_str()));
    ui.set_toast_visible(true);
}

pub fn present_pending(ui: &MainWindow, pending: &PendingTorrent) {
    let total_count = pending.files.len() as i32;
    let selected_count = pending.files.iter().filter(|f| f.selected).count() as i32;
    let selected_bytes: u64 = pending
        .files
        .iter()
        .filter(|f| f.selected)
        .map(|f| f.len)
        .sum();
    let total_bytes: u64 = pending.files.iter().map(|f| f.len).sum();

    let items: Vec<PendingFileData> = pending
        .files
        .iter()
        .map(|f| PendingFileData {
            index: f.index as i32,
            name: SharedString::from(&f.name),
            size_text: SharedString::from(format_bytes(f.len as f64)),
            selected: f.selected,
        })
        .collect();

    ui.set_add_modal_title(SharedString::from(&pending.name));
    ui.set_add_modal_summary(SharedString::from(format!(
        "{selected_count} of {total_count} files ({} / {})",
        format_bytes(selected_bytes as f64),
        format_bytes(total_bytes as f64)
    )));
    ui.set_add_modal_selected_count(selected_count);
    ui.set_add_modal_total_count(total_count);
    ui.set_pending_files(ModelRc::new(VecModel::from(items)));
    ui.set_add_modal_open(true);
}

pub fn refresh_files_modal(ui: &MainWindow, engine: &TorrentEngine, id: usize) {
    let files: Vec<TorrentFileData> = engine
        .file_snapshots(id)
        .into_iter()
        .map(|f| {
            let pct = if f.size_bytes > 0 {
                (f.done_bytes as f64 / f.size_bytes as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            TorrentFileData {
                name: SharedString::from(f.name),
                size_text: SharedString::from(format_bytes(f.size_bytes as f64)),
                progress_text: SharedString::from(format!("{:.0}%", pct * 100.0)),
                progress: pct as f32,
                selected: f.selected,
            }
        })
        .collect();
    ui.set_torrent_files(ModelRc::new(VecModel::from(files)));
}

pub fn sync_ui(
    ui: &MainWindow,
    state: &mut AppState,
    torrents_model: &Rc<VecModel<TorrentItemData>>,
    rt: &tokio::runtime::Handle,
) {
    state.tick = state.tick.wrapping_add(1);
    let visible = state.window_visible;
    let focused = state.window_focused;

    if visible {
        tick_toast(ui, state);
    }

    // While hidden in the tray, only evaluate notifications and auto-pause once per second.
    if !visible && !state.tick.is_multiple_of(4) {
        return;
    }

    let filter = TorrentFilter::from_tab_index(if visible { ui.get_active_filter() } else { 0 });
    let metrics = collect_torrent_metrics(state, filter, visible, rt);
    if !visible {
        return;
    }

    push_telemetry_updates(ui, state, &metrics);
    refresh_pulse_phase(ui, state, focused && metrics.count_downloading > 0);
    update_model_in_place(torrents_model, metrics.items);

    if ui.get_files_modal_open() && state.tick.is_multiple_of(4) {
        if let Ok(id) = ui.get_files_modal_id().parse::<usize>() {
            refresh_files_modal(ui, &state.engine, id);
        }
    }
}

fn tick_toast(ui: &MainWindow, state: &mut AppState) {
    if state.toast_ticks_left > 0 {
        state.toast_ticks_left -= 1;
        if state.toast_ticks_left == 0 {
            ui.set_toast_visible(false);
        }
    }
}

fn collect_torrent_metrics(
    state: &mut AppState,
    filter: TorrentFilter,
    visible: bool,
    rt: &tokio::runtime::Handle,
) -> TickMetrics {
    let auto_pause = state.config.auto_pause_on_complete;
    let notify_system = should_notify_system(visible, state.window_focused);
    let mut metrics = TickMetrics {
        items: if visible {
            Vec::with_capacity(state.torrents.len())
        } else {
            Vec::new()
        },
        ..Default::default()
    };

    for tracked in &mut state.torrents {
        let Some(mut snap) = state.engine.refresh_snapshot(tracked) else {
            continue;
        };
        handle_torrent_events(
            &state.engine,
            tracked,
            &mut snap,
            auto_pause,
            notify_system,
            rt,
        );
        if !visible {
            continue;
        }

        metrics.count_all += 1;
        metrics.total_dl += snap.dl_bps;
        metrics.total_ul += snap.ul_bps;
        metrics.total_peers += snap.peers;

        if snap.is_paused {
            metrics.count_paused += 1;
        } else if snap.is_done {
            metrics.count_completed += 1;
        } else {
            metrics.count_downloading += 1;
        }

        if filter.matches(snap.is_done, snap.is_paused) {
            metrics.items.push(to_item_data(&snap));
        }
    }

    metrics
}

fn handle_torrent_events(
    engine: &TorrentEngine,
    tracked: &mut TrackedTorrent,
    snap: &mut TorrentSnapshot,
    auto_pause: bool,
    notify_system: bool,
    rt: &tokio::runtime::Handle,
) {
    if snap.is_done && !tracked.completed_notified {
        tracked.completed_notified = true;
        if auto_pause && !snap.is_paused {
            if let Some(handle) = engine.handle(tracked.id) {
                engine.pause_handle_async(rt, handle);
            }
            snap.is_paused = true;
            snap.state_label = "Paused";
        }
        if notify_system {
            send_system_notification(
                "Download completed".to_string(),
                format!("{} finished successfully.", snap.name),
            );
        }
    }

    if !snap.error_text.is_empty() && !tracked.error_notified {
        tracked.error_notified = true;
        if notify_system {
            send_system_notification(
                "Download error".to_string(),
                format!("{}: {}", snap.name, snap.error_text),
            );
        }
    }
}

fn push_telemetry_updates(ui: &MainWindow, state: &mut AppState, metrics: &TickMetrics) {
    let prev_dl = state.dl_history.back().copied().unwrap_or(0.0);
    if metrics.total_dl != prev_dl
        || metrics.count_downloading > 0
        || state.last_sparkline.is_empty()
    {
        if state.dl_history.len() >= SPARKLINE_LEN {
            state.dl_history.pop_front();
        }
        state.dl_history.push_back(metrics.total_dl);
        let spark = build_sparkline_svg(&state.dl_history);
        if spark != state.last_sparkline {
            ui.set_dl_sparkline_path(SharedString::from(spark.as_str()));
            state.last_sparkline = spark;
        }
    }

    let dl_text = format!("{}/s", format_bytes(metrics.total_dl));
    if dl_text != state.last_dl_text {
        ui.set_total_dl_text(SharedString::from(dl_text.as_str()));
        state.last_dl_text = dl_text;
    }

    let ul_text = format!("{}/s", format_bytes(metrics.total_ul));
    if ul_text != state.last_ul_text {
        ui.set_total_ul_text(SharedString::from(ul_text.as_str()));
        state.last_ul_text = ul_text;
    }

    if metrics.total_peers != state.last_peers {
        ui.set_total_peers(metrics.total_peers);
        state.last_peers = metrics.total_peers;
    }

    let counts = (
        metrics.count_all,
        metrics.count_downloading,
        metrics.count_completed,
        metrics.count_paused,
    );
    if counts != state.last_counts {
        ui.set_count_all(metrics.count_all);
        ui.set_count_downloading(metrics.count_downloading);
        ui.set_count_completed(metrics.count_completed);
        ui.set_count_paused(metrics.count_paused);
        state.last_counts = counts;
    }
}

fn refresh_pulse_phase(ui: &MainWindow, state: &mut AppState, active: bool) {
    if active {
        ui.set_pulse_phase(((state.tick as f32 * 0.45).sin() * 0.5) + 0.5);
    } else if state.last_pulse_active {
        ui.set_pulse_phase(1.0);
    }
    state.last_pulse_active = active;
}

#[cfg(test)]
mod tests {
    use super::should_notify_system;

    #[test]
    fn test_should_notify_system() {
        assert!(!should_notify_system(true, true));
        assert!(should_notify_system(true, false));
        assert!(should_notify_system(false, true));
        assert!(should_notify_system(false, false));
    }
}

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;

use slint::{Model, SharedString, VecModel};

use crate::engine_models::TorrentSnapshot;
use crate::helpers::{format_bytes, format_eta};
use crate::TorrentItemData;

#[derive(Clone, Copy)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

impl ToastKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TorrentFilter {
    All,
    Downloading,
    Completed,
    Paused,
}

impl TorrentFilter {
    pub fn from_tab_index(tab: i32) -> Self {
        match tab {
            1 => Self::Downloading,
            2 => Self::Completed,
            3 => Self::Paused,
            _ => Self::All,
        }
    }

    pub fn matches(self, is_done: bool, is_paused: bool) -> bool {
        match self {
            Self::All => true,
            Self::Downloading => !is_done && !is_paused,
            Self::Completed => is_done,
            Self::Paused => is_paused,
        }
    }
}

pub fn folder_display_label(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn build_sparkline_svg(history: &VecDeque<f64>) -> String {
    let w = 300.0_f64;
    let h = 40.0_f64;
    let pad_y = 4.0_f64;
    let max_val = history.iter().copied().fold(0.0_f64, f64::max).max(1024.0);
    let n = history.len().max(2);
    let mut path = String::with_capacity(n * 16);
    for (i, &val) in history.iter().enumerate() {
        let x = (i as f64 / (n - 1) as f64) * w;
        let ratio = (val / max_val).clamp(0.0, 1.0);
        let y = (h - pad_y) - ratio * (h - pad_y * 2.0);
        let cmd = if i == 0 { "M" } else { " L" };
        let _ = write!(&mut path, "{cmd} {x:.1} {y:.1}");
    }
    path
}

pub fn to_item_data(snap: &TorrentSnapshot) -> TorrentItemData {
    let progress = if snap.total_bytes > 0 {
        (snap.done_bytes as f64 / snap.total_bytes as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let eta = if snap.dl_bps > 1.0 && snap.total_bytes > snap.done_bytes {
        format_eta((snap.total_bytes - snap.done_bytes) as f64 / snap.dl_bps)
    } else {
        "--:--".to_string()
    };
    let size_text = if snap.total_bytes > 0 {
        format!(
            "{} / {}",
            format_bytes(snap.done_bytes as f64),
            format_bytes(snap.total_bytes as f64)
        )
    } else {
        "Fetching metadata...".to_string()
    };
    let peers_text = if snap.connecting > 0 {
        format!("{} peers ({} conn)", snap.peers, snap.connecting)
    } else {
        format!("{} peers", snap.peers)
    };

    TorrentItemData {
        id: SharedString::from(snap.id.to_string()),
        name: SharedString::from(&snap.name),
        state_label: SharedString::from(snap.state_label),
        is_done: snap.is_done,
        is_paused: snap.is_paused,
        progress: progress as f32,
        progress_text: SharedString::from(format!("{:.1}%", progress * 100.0)),
        size_text: SharedString::from(size_text),
        dl_text: SharedString::from(format!("{}/s", format_bytes(snap.dl_bps))),
        ul_text: SharedString::from(format!("{}/s", format_bytes(snap.ul_bps))),
        peers_text: SharedString::from(peers_text),
        eta_text: SharedString::from(eta),
        file_count: snap.file_count,
        error_text: SharedString::from(&snap.error_text),
    }
}

pub fn update_model_in_place(model: &Rc<VecModel<TorrentItemData>>, items: Vec<TorrentItemData>) {
    let common = model.row_count().min(items.len());
    for (i, item) in items.iter().take(common).enumerate() {
        if model.row_data(i).as_ref() != Some(item) {
            model.set_row_data(i, item.clone());
        }
    }
    while model.row_count() > items.len() {
        model.remove(model.row_count() - 1);
    }
    for item in items.into_iter().skip(common) {
        model.push(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_torrent_filter_matching() {
        assert!(TorrentFilter::from_tab_index(0).matches(false, false));
        assert!(TorrentFilter::from_tab_index(1).matches(false, false));
        assert!(!TorrentFilter::from_tab_index(1).matches(true, false));
        assert!(TorrentFilter::from_tab_index(2).matches(true, false));
        assert!(TorrentFilter::from_tab_index(3).matches(false, true));
        assert!(!TorrentFilter::from_tab_index(3).matches(false, false));
    }

    #[test]
    fn test_sparkline_svg_and_folder_label() {
        let history = VecDeque::from(vec![0.0, 512.0, 1024.0]);
        assert_eq!(
            build_sparkline_svg(&history),
            "M 0.0 36.0 L 150.0 20.0 L 300.0 4.0"
        );
        assert_eq!(
            folder_display_label(Path::new(r"C:\Users\Alex\Downloads")),
            "Downloads"
        );
    }
}

use std::path::PathBuf;

pub struct PendingFile {
    pub index: usize,
    pub name: String,
    pub len: u64,
    pub selected: bool,
}

pub struct PendingTorrent {
    pub name: String,
    pub torrent_bytes: Vec<u8>,
    pub files: Vec<PendingFile>,
}

pub struct TrackedTorrent {
    pub id: usize,
    pub name: String,
    pub save_path: PathBuf,
    pub completed_notified: bool,
    pub error_notified: bool,
}

pub struct TorrentFileSnapshot {
    pub name: String,
    pub size_bytes: u64,
    pub done_bytes: u64,
    pub selected: bool,
}

pub struct TorrentSnapshot {
    pub id: usize,
    pub name: String,
    pub state_label: &'static str,
    pub is_done: bool,
    pub is_paused: bool,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub dl_bps: f64,
    pub ul_bps: f64,
    pub peers: i32,
    pub connecting: i32,
    pub file_count: i32,
    pub error_text: String,
}

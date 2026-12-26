use std::collections::HashSet;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ListOnlyResponse, ManagedTorrent, Session,
    SessionOptions, SessionPersistenceConfig, TorrentStatsState,
};

use crate::engine_models::{
    PendingFile, PendingTorrent, TorrentFileSnapshot, TorrentSnapshot, TrackedTorrent,
};
use crate::helpers::normalize_source;

const FALLBACK_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://open.demonii.com:1337/announce",
    "https://tracker.tamersunion.org:443/announce",
    "http://tracker.opentrackr.org:1337/announce",
];

#[derive(Clone)]
pub struct TorrentEngine {
    session: Arc<Session>,
}

impl TorrentEngine {
    pub fn new(
        rt: &tokio::runtime::Handle,
        save_path: &Path,
        dl_limit_mbps: u32,
    ) -> anyhow::Result<Self> {
        std::fs::create_dir_all(save_path)?;
        let opts = SessionOptions {
            fastresume: true,
            // Serialize torrent initialization to avoid RAM spikes when adding batches.
            concurrent_init_limit: Some(1),
            persistence: Some(SessionPersistenceConfig::Json { folder: None }),
            ratelimits: LimitsConfig {
                download_bps: mb_to_bps(dl_limit_mbps),
                upload_bps: None,
            },
            ..Default::default()
        };
        let session = rt.block_on(Session::new_with_opts(save_path.to_path_buf(), opts))?;
        Ok(Self { session })
    }

    pub fn restored_torrents(&self, default_save_path: &Path) -> Vec<TrackedTorrent> {
        self.session.with_torrents(|iter| {
            iter.map(|(id, handle)| TrackedTorrent {
                id,
                name: handle.name().unwrap_or_else(|| "Restoring...".to_string()),
                save_path: default_save_path.to_path_buf(),
                completed_notified: handle.stats().finished,
                error_notified: false,
            })
            .collect()
        })
    }

    pub fn set_download_limit_mbps(&self, mb_per_sec: u32) {
        self.session
            .ratelimits
            .set_download_bps(mb_to_bps(mb_per_sec));
    }

    pub async fn inspect_source(&self, raw_source: &str) -> Result<PendingTorrent, String> {
        let add = build_add_torrent(raw_source).await?;
        let opts = AddTorrentOptions {
            list_only: true,
            trackers: Some(fallback_trackers_vec()),
            ..Default::default()
        };

        match self.session.add_torrent(add, Some(opts)).await {
            Ok(AddTorrentResponse::ListOnly(list)) => Ok(pending_from_list(list)),
            Ok(AddTorrentResponse::AlreadyManaged(id, _)) => {
                Err(format!("This torrent is already in the list (id={id})"))
            }
            Ok(AddTorrentResponse::Added(_, _)) => Err("Unexpected response".to_string()),
            Err(e) => Err(format!("Failed to parse torrent: {e}")),
        }
    }

    pub async fn start_pending(
        &self,
        pending: PendingTorrent,
        save_path: PathBuf,
    ) -> Result<(usize, String), String> {
        std::fs::create_dir_all(&save_path)
            .map_err(|e| format!("Cannot create download folder: {e}"))?;

        let only_files: Vec<usize> = pending
            .files
            .iter()
            .filter(|f| f.selected)
            .map(|f| f.index)
            .collect();
        let opts = AddTorrentOptions {
            overwrite: true,
            output_folder: Some(save_path.to_string_lossy().to_string()),
            only_files: Some(only_files),
            trackers: Some(fallback_trackers_vec()),
            ..Default::default()
        };

        match self
            .session
            .add_torrent(AddTorrent::from_bytes(pending.torrent_bytes), Some(opts))
            .await
        {
            Ok(AddTorrentResponse::Added(id, handle)) => {
                Ok((id, handle.name().unwrap_or(pending.name)))
            }
            Ok(AddTorrentResponse::AlreadyManaged(id, _)) => {
                Err(format!("This torrent is already in the list (id={id})"))
            }
            Ok(AddTorrentResponse::ListOnly(_)) => Err("List-only response".to_string()),
            Err(e) => Err(format!("Failed to start download: {e}")),
        }
    }

    pub fn handle(&self, id: usize) -> Option<Arc<ManagedTorrent>> {
        self.session.get(id.into())
    }

    /// Reads current stats and lazily updates `tracked.name` once metadata resolves.
    pub fn refresh_snapshot(&self, tracked: &mut TrackedTorrent) -> Option<TorrentSnapshot> {
        let handle = self.session.get(tracked.id.into())?;
        if tracked.name.is_empty() || tracked.name == "Restoring..." {
            if let Some(resolved_name) = handle.name() {
                if !resolved_name.is_empty() {
                    tracked.name = resolved_name;
                }
            }
        }

        let stats = handle.stats();
        let is_paused = handle.is_paused();
        let is_done = stats.finished;
        let error_text = stats.error.clone().unwrap_or_default();

        // Avoid showing librqbit's transient pre-allocation progress spike during init.
        let done_bytes = if matches!(stats.state, TorrentStatsState::Initializing) && !is_done {
            0
        } else {
            stats.progress_bytes
        };

        let state_label = derive_state_label(&error_text, is_paused, is_done, &stats.state);
        let (dl_bps, ul_bps, peers, connecting) = match stats.live.as_ref() {
            Some(live) => (
                live.download_speed.mbps * 1024.0 * 1024.0 / 8.0,
                live.upload_speed.mbps * 1024.0 * 1024.0 / 8.0,
                live.snapshot.peer_stats.live as i32,
                live.snapshot.peer_stats.connecting as i32,
            ),
            None => (0.0, 0.0, 0, 0),
        };
        let file_count = handle
            .with_metadata(|meta| meta.file_infos.len() as i32)
            .unwrap_or(0);

        Some(TorrentSnapshot {
            id: tracked.id,
            name: tracked.name.clone(),
            state_label,
            is_done,
            is_paused,
            total_bytes: stats.total_bytes,
            done_bytes,
            dl_bps,
            ul_bps,
            peers,
            connecting,
            file_count,
            error_text,
        })
    }

    pub fn file_snapshots(&self, id: usize) -> Vec<TorrentFileSnapshot> {
        let Some(handle) = self.session.get(id.into()) else {
            return Vec::new();
        };
        let stats = handle.stats();
        let only_set: Option<HashSet<usize>> = handle.only_files().map(|v| v.into_iter().collect());

        handle
            .with_metadata(|meta| {
                meta.file_infos
                    .iter()
                    .enumerate()
                    .map(|(idx, fi)| TorrentFileSnapshot {
                        name: fi.relative_filename.to_string_lossy().to_string(),
                        size_bytes: fi.len,
                        done_bytes: stats.file_progress.get(idx).copied().unwrap_or(0),
                        selected: only_set.as_ref().map(|s| s.contains(&idx)).unwrap_or(true),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn toggle_pause(
        &self,
        rt: &tokio::runtime::Handle,
        id: usize,
    ) -> Result<Option<bool>, String> {
        let Some(handle) = self.session.get(id.into()) else {
            return Ok(None);
        };
        let was_paused = handle.is_paused();
        rt.block_on(async {
            if was_paused {
                self.session.unpause(&handle).await
            } else {
                self.session.pause(&handle).await
            }
        })
        .map_err(|e| format!("Could not change torrent state: {e}"))?;
        Ok(Some(!was_paused))
    }

    pub fn retry(&self, rt: &tokio::runtime::Handle, id: usize) -> Result<(), String> {
        if let Some(handle) = self.session.get(id.into()) {
            rt.block_on(self.session.unpause(&handle))
                .map_err(|e| format!("Retry failed: {e}"))?;
        }
        Ok(())
    }

    pub fn pause_handle_async(&self, rt: &tokio::runtime::Handle, handle: Arc<ManagedTorrent>) {
        let session = self.session.clone();
        rt.spawn(async move {
            let _ = session.pause(&handle).await;
        });
    }

    pub fn pause_all(&self, rt: &tokio::runtime::Handle) {
        let handles: Vec<_> = self
            .session
            .with_torrents(|it| it.map(|(_, h)| h.clone()).collect());
        for handle in handles {
            self.pause_handle_async(rt, handle);
        }
    }

    pub fn delete(
        &self,
        rt: &tokio::runtime::Handle,
        id: usize,
        delete_files: bool,
    ) -> Result<(), String> {
        rt.block_on(self.session.delete(id.into(), delete_files))
            .map_err(|e| format!("Failed to remove torrent: {e}"))
    }
}

async fn build_add_torrent(raw_source: &str) -> Result<AddTorrent<'static>, String> {
    let cleaned = normalize_source(raw_source);
    if cleaned.to_ascii_lowercase().starts_with("magnet:") {
        return Ok(AddTorrent::from_url(cleaned));
    }

    let path = PathBuf::from(&cleaned);
    if !path.is_file() {
        return Err(format!("File not found: {cleaned}"));
    }
    let is_torrent = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("torrent"))
        .unwrap_or(false);
    if !is_torrent {
        return Err("File must have a .torrent extension".to_string());
    }
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|e| format!("Failed to read file: {e}"))?;
    Ok(AddTorrent::from_bytes(bytes))
}

fn pending_from_list(list: ListOnlyResponse) -> PendingTorrent {
    let name = list
        .info
        .name
        .as_ref()
        .map(|b| String::from_utf8_lossy(b.as_ref()).to_string())
        .unwrap_or_else(|| "Untitled torrent".to_string());
    let mut files = Vec::new();
    if let Ok(iter) = list.info.iter_file_details() {
        for (index, fd) in iter.enumerate() {
            let file_name = fd
                .filename
                .to_string()
                .unwrap_or_else(|_| format!("file_{index}"));
            files.push(PendingFile {
                index,
                name: file_name,
                len: fd.len,
                selected: true,
            });
        }
    }
    PendingTorrent {
        name,
        torrent_bytes: list.torrent_bytes.to_vec(),
        files,
    }
}

fn derive_state_label(
    error_text: &str,
    is_paused: bool,
    is_done: bool,
    state: &TorrentStatsState,
) -> &'static str {
    if !error_text.is_empty() {
        "Error"
    } else if is_paused {
        "Paused"
    } else if is_done {
        "Completed"
    } else {
        match state {
            TorrentStatsState::Initializing => "Checking",
            TorrentStatsState::Live => "Downloading",
            TorrentStatsState::Paused => "Paused",
            TorrentStatsState::Error => "Error",
        }
    }
}

fn mb_to_bps(mb_per_sec: u32) -> Option<NonZeroU32> {
    if mb_per_sec == 0 {
        None
    } else {
        NonZeroU32::new(mb_per_sec.saturating_mul(1024 * 1024))
    }
}

fn fallback_trackers_vec() -> Vec<String> {
    FALLBACK_TRACKERS.iter().map(|s| (*s).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mb_to_bps() {
        assert_eq!(mb_to_bps(0), None);
        assert_eq!(mb_to_bps(5).map(|n| n.get()), Some(5 * 1024 * 1024));
    }
}

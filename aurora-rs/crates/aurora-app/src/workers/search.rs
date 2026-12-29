//! Coalescing local file search worker (`aurora-bg-search`): skips stale queries
//! immediately and returns typed `Vec<OmniFileEntry>` with zero JSON allocation.

use std::path::Path;

use aurora_ui::OmniFileEntry;
use aurora_win32::{post_wake_ui, query_omni_local_files};
use crossbeam_channel::{Receiver, Sender};

use super::{BgCommand, BgReply, ComApartmentGuard};

/// Spawns `aurora-bg-search` to serve OmniSearch local file queries without blocking UI or HTTP.
pub fn spawn_search_worker(
    search_rx: Receiver<BgCommand>,
    reply_tx: Sender<BgReply>,
    wake_hwnd: isize,
) {
    let _ = std::thread::Builder::new()
        .name("aurora-bg-search".into())
        .spawn(move || {
            let _com = ComApartmentGuard::enter();
            while let Ok(mut cmd) = search_rx.recv() {
                while let Ok(newer) = search_rx.try_recv() {
                    cmd = newer;
                }
                if let BgCommand::SearchFiles { query, seq } = cmd {
                    let hits = query_omni_local_files(&query, 48);
                    if !search_rx.is_empty() {
                        continue;
                    }
                    let files: Vec<OmniFileEntry> = hits
                        .into_iter()
                        .map(|(name, path)| {
                            let p = Path::new(&path);
                            let is_dir = p.is_dir();
                            let parent_label = p
                                .parent()
                                .and_then(|pr| pr.file_name())
                                .and_then(|n| n.to_str())
                                .unwrap_or("Yerel Disk")
                                .to_string();
                            let ext_badge = if is_dir {
                                "KLASÖR".to_string()
                            } else {
                                p.extension()
                                    .and_then(|e| e.to_str())
                                    .map(|e| e.to_ascii_uppercase())
                                    .filter(|e| !e.is_empty())
                                    .unwrap_or_else(|| "DOSYA".into())
                            };
                            OmniFileEntry {
                                name,
                                path,
                                parent_label,
                                ext_badge,
                            }
                        })
                        .collect();
                    if search_rx.is_empty() {
                        let _ = reply_tx.send(BgReply::FileSearch { seq, files });
                        post_wake_ui(wake_hwnd);
                    }
                }
            }
        });
}

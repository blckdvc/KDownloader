# KDownloader's copy of rqbit

Copied from `github.com/lingdiansr/rqbit`, branch `feat/mse-crypto-primitives`, revision
`9b7877cbd884f77c8923e` (rqbit PR #633, MSE encryption), without `desktop/` and tooling.

KDownloader's patches, to reapply on any update:

- `tracker_comms`: `TorrentStatsProvider::on_swarm_counts` reports each tracker's seeders and leechers.
- `librqbit`: `Session::tracker_swarm` exposes them, keeping the best count across trackers. All-zero answers are ignored: some trackers send them between real counts.
- `librqbit`: `StatsSnapshot::connected_seeds` counts live peers holding every piece.

- `tracker_comms`: log spans show the tracker host only, as private trackers keep a passkey in the URL.
- `librqbit`: on start, a wanted file with downloaded pieces that has vanished puts the torrent in error instead of redownloading it. The empty files and folders the storage has just recreated for it are removed, the torrent's own folder included.
- `librqbit`: `ManagedTorrent::stop_if_file_missing` does the same for a running torrent, whose deleted files would stay readable through their open handles (`TorrentStorage::is_file_missing`).
- `dht`: a failed UDP receive is logged and retried instead of ending the DHT for the whole session.
- `librqbit`: `ManagedTorrent::stats_brief` is `stats` without the per-file progress.
- `librqbit`: `ManagedTorrentShared::ratelimits` holds each torrent's limits, shared with its live state, so they can change while it runs and survive pause/resume.
- `librqbit`: the incoming-connection listener no longer panics when a peer is refused while its limit of pending checks is reached, and after a failed accept it waits 1 s (not 10 s) while the pending checks go on. Test: `tests/listener.rs`.
- `librqbit`: `Session::recheck` hashes a torrent's data again and downloads what's missing or damaged. `ManagedTorrent::is_checking` tells when a check runs. A torrent paused or resumed during a check ends up as asked, and a paused check starts its progress over.
- `librqbit`: `SessionOptions::mark_incomplete_files`, and `Session::set_mark_incomplete_files` while it runs, add `.kdpart` to the name of files that miss pieces (`storage/filesystem/names.rs`). A file is found under either name whatever the setting, and renamed when its last piece arrives, when a check ends and when the torrent pauses. `ManagedTorrent::files_on_disk` lists them.

`desktop/src-tauri` is removed from the workspace members in `Cargo.toml`.

mod direct;
#[cfg(target_os = "macos")]
mod dock;
mod geo;
mod handler;
mod i18n;
mod map;
mod menu;
mod migrate;
mod platform;
mod rss;
mod tray;
mod unpack;
mod update;
mod upnp;
mod watch;
mod zoom;

use std::collections::{HashMap, HashSet};
use std::net::Ipv6Addr;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ListenerMode, ListenerOptions, MseMode, Session, SessionOptions,
    SessionPersistenceConfig,
};

/// Fixed incoming port for peer connections (also UPnP-forwarded). A high
/// ephemeral port avoids the 6881-6889 range some ISPs throttle.
const LISTEN_PORT: u16 = 51413;
/// How long adding a magnet waits for its metadata from the swarm.
const METADATA_WAIT: Duration = Duration::from_secs(5 * 60);
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

// ---------------------------------------------------------------------------
// Persisted configuration
// ---------------------------------------------------------------------------

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Feed {
    url: String,
    category: String,
    save_path: Option<String>,
    /// Title regexes; ANY match adds the item. Empty = match everything.
    rules: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    download_dir: String,
    // Global limits in KiB/s; 0 = unlimited.
    global_down_kbps: u32,
    global_up_kbps: u32,
    // Alternate limits applied during the scheduler window.
    alt_down_kbps: u32,
    alt_up_kbps: u32,
    scheduler_enabled: bool,
    // Minutes from midnight (local time).
    sched_from_min: u32,
    sched_to_min: u32,
    // Watch folder
    watch_enabled: bool,
    watch_dir: String,
    watch_category: String,
    // RSS
    rss_enabled: bool,
    rss_interval_min: u32,
    feeds: Vec<Feed>,
    // Network / connectivity (read at session start: the session is reopened when they change)
    listen_port: u16,
    upnp_enabled: bool,
    utp_enabled: bool,
    /// Bind all networking (incl. UPnP/SSDP discovery) to this interface, e.g.
    /// "en0". Fixes UPnP when VPN/tunnel (utun) interfaces hijack multicast.
    /// Empty = let the OS choose (default).
    bind_device: String,
    /// socks5://[user:password@]host:port for outgoing peer connections.
    proxy_url: String,
    /// A P2P/eMule IP block list (http(s) or file URL, gzip allowed).
    blocklist_url: String,
    /// Trackers added to every public torrent, one URL per line.
    extra_trackers: String,
    /// Most peers per torrent; 0 = librqbit's default.
    peer_limit: u32,
    /// Peer connection encryption (MSE): "preferred", "required" or "off".
    encryption: String,
    /// Extract the archives of torrents that finish downloading.
    torrent_extract: bool,
    /// Then delete them, which stops the torrent from seeding.
    torrent_delete_archive: bool,
    /// Add .kdpart to the name of a torrent's files until they're complete.
    mark_incomplete: bool,
    /// An icon in the menu bar (the notification area on Windows and Linux),
    /// which keeps the app running when its window is closed.
    tray_icon: bool,
    /// "en", "fr", or "" for the system's language.
    language: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: String::new(),
            global_down_kbps: 0,
            global_up_kbps: 0,
            alt_down_kbps: 500,
            alt_up_kbps: 100,
            scheduler_enabled: false,
            sched_from_min: 8 * 60,
            sched_to_min: 18 * 60,
            watch_enabled: false,
            watch_dir: String::new(),
            watch_category: String::new(),
            rss_enabled: false,
            rss_interval_min: 15,
            feeds: Vec::new(),
            listen_port: LISTEN_PORT,
            upnp_enabled: true,
            utp_enabled: false,
            bind_device: String::new(),
            proxy_url: String::new(),
            blocklist_url: String::new(),
            extra_trackers: String::new(),
            peer_limit: 0,
            encryption: "preferred".into(),
            torrent_extract: false,
            torrent_delete_archive: false,
            mark_incomplete: false,
            tray_icon: false,
            language: String::new(),
        }
    }
}

/// Per-torrent app-side metadata, keyed by info-hash so it survives restarts.
#[derive(Clone, Default, Serialize, Deserialize)]
struct TMeta {
    category: String,
    tags: Vec<String>,
    /// Cumulative bytes uploaded across *all* runs. librqbit only counts the
    /// current session, so we accumulate and persist it ourselves — otherwise
    /// the ratio resets to 0 on every restart.
    #[serde(default)]
    uploaded_total: u64,
    /// Last counts the trackers gave. Trackers answer with nothing to an early
    /// re-announce, so a restart would otherwise blank them for up to an hour.
    #[serde(default)]
    tracker_seeds: Option<u64>,
    #[serde(default)]
    tracker_peers: Option<u64>,
    /// This torrent's own limits in KiB/s; 0 = none. librqbit doesn't keep
    /// them across restarts, so they're applied again at launch.
    #[serde(default)]
    down_kbps: u32,
    #[serde(default)]
    up_kbps: u32,
    /// Extract this torrent's archives when it finishes, then delete them,
    /// whatever the global setting says.
    #[serde(default)]
    delete_archive: bool,
}

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Shared {
    /// Swapped for a new one when the network settings change.
    session: Arc<std::sync::RwLock<Arc<Session>>>,
    /// The folder the session was opened with, reused when it's reopened.
    session_dir: PathBuf,
    /// One network reload at a time.
    reloading: Arc<tokio::sync::Mutex<()>>,
    /// Our own UPnP forwarder, restarted with the session.
    upnp: Arc<Mutex<Option<tauri::async_runtime::JoinHandle<()>>>>,
    cfg_dir: PathBuf,
    settings: Arc<Mutex<Settings>>,
    meta: Arc<Mutex<HashMap<String, TMeta>>>,
    meta_saving: Arc<Mutex<()>>,
    rss_seen: Arc<Mutex<HashSet<String>>>,
    http: reqwest::Client,
    /// Last-seen per-session uploaded bytes per info-hash, to fold deltas into
    /// the persisted `uploaded_total`. Runtime only (not persisted).
    last_up: Arc<Mutex<HashMap<String, u64>>>,
}

/// Options shared by every "add" path.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddOpts {
    #[serde(default)]
    category: String,
    #[serde(default)]
    save_path: Option<String>,
    #[serde(default)]
    paused: bool,
    #[serde(default)]
    only_files: Option<Vec<usize>>,
    #[serde(default)]
    down_kbps: u32,
    #[serde(default)]
    up_kbps: u32,
}

fn e2s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn kbps_to_bps(kbps: u32) -> Option<NonZeroU32> {
    NonZeroU32::new(kbps.saturating_mul(1024))
}

fn set_torrent_limits_on(handle: &librqbit::ManagedTorrent, down_kbps: u32, up_kbps: u32) {
    let limits = &handle.shared().ratelimits;
    limits.set_download_bps(kbps_to_bps(down_kbps));
    limits.set_upload_bps(kbps_to_bps(up_kbps));
}

/// Sets one torrent's own speed limits, in KiB/s; 0 removes a limit.
#[tauri::command]
async fn set_torrent_limits(state: State<'_, Shared>, id: u64, down_kbps: u32, up_kbps: u32) -> Result<(), String> {
    let handle = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    set_torrent_limits_on(&handle, down_kbps, up_kbps);
    {
        let mut m = state.meta.lock().map_err(|_| "lock".to_string())?;
        let e = m.entry(hash_hex(&handle)).or_default();
        (e.down_kbps, e.up_kbps) = (down_kbps, up_kbps);
    }
    state.save_meta();
    Ok(())
}

/// Marks one torrent to have its archives extracted, then deleted, when it finishes.
#[tauri::command]
fn set_delete_archive(state: State<'_, Shared>, id: u64, on: bool) -> Result<(), String> {
    let handle = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    state.meta.lock().map_err(|_| "lock".to_string())?.entry(hash_hex(&handle)).or_default().delete_archive = on;
    state.save_meta();
    Ok(())
}

fn hash_hex(h: &Arc<librqbit::ManagedTorrent>) -> String {
    format!("{:?}", h.info_hash())
}

/// Turn a torrent name into a single safe path component for use as the
/// per-torrent sub-folder: no separators, no traversal, no empties.
fn sanitize_component(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '\0' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    // Strip leading/trailing dots & spaces (".", "..", trailing-dot dirs on
    // Windows/macOS edge cases) and fall back to a constant if nothing's left.
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed.to_string()
    }
}

impl Shared {
    fn session(&self) -> Arc<Session> {
        self.session.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Starts our UPnP forwarder for the current settings, stopping the previous one.
    fn restart_upnp(&self) {
        let (enabled, port, map_udp, dev) = match self.settings.lock() {
            Ok(s) => (
                s.upnp_enabled,
                s.listen_port,
                s.utp_enabled,
                Some(s.bind_device.trim().to_string()).filter(|d| !d.is_empty()),
            ),
            Err(_) => return,
        };
        let Ok(mut slot) = self.upnp.lock() else { return };
        if let Some(old) = slot.take() {
            old.abort();
        }
        if enabled {
            *slot = Some(tauri::async_runtime::spawn(upnp::run(self.http.clone(), port, dev, map_udp)));
        }
    }

    /// Applies the network settings by reopening the session: librqbit reads
    /// them only when a session starts. Torrents keep their state, as the old
    /// session pauses them without recording it. Returns the notices to show.
    async fn reload_network(&self) -> anyhow::Result<Vec<String>> {
        let _one = self.reloading.lock().await;
        let settings = self.settings.lock().map_err(|_| anyhow::anyhow!("lock"))?.clone();
        let old = self.session();
        old.stop().await;
        drop(old);
        // The old listener lets go of the port once its task has ended.
        let (session, notices) = open_session(&self.cfg_dir, &self.session_dir, &settings, 5).await?;
        *self.session.write().unwrap_or_else(|e| e.into_inner()) = session;
        if let Ok(mut last) = self.last_up.lock() {
            last.clear();
        }
        self.apply_limits();
        self.apply_torrent_limits();
        self.restart_upnp();
        Ok(notices)
    }

    fn settings_path(&self) -> PathBuf {
        self.cfg_dir.join("settings.json")
    }
    fn meta_path(&self) -> PathBuf {
        self.cfg_dir.join("torrents.json")
    }
    fn rss_seen_path(&self) -> PathBuf {
        self.cfg_dir.join("rss_seen.json")
    }

    fn save_settings(&self) {
        if let Ok(s) = self.settings.lock() {
            let _ = direct::engine::write_atomic(
                &self.settings_path(),
                &serde_json::to_vec_pretty(&*s).unwrap_or_default(),
            );
        }
    }
    /// Puts back each torrent's own limits, which librqbit forgets on restart.
    fn apply_torrent_limits(&self) {
        let Ok(meta) = self.meta.lock() else { return };
        self.session().with_torrents(|it| {
            for (_, handle) in it {
                if let Some(m) = meta.get(&hash_hex(handle)) {
                    if m.down_kbps > 0 || m.up_kbps > 0 {
                        set_torrent_limits_on(handle, m.down_kbps, m.up_kbps);
                    }
                }
            }
        });
    }

    fn save_meta(&self) {
        // Written after the lock is released: list_torrents needs it every second.
        // meta_saving keeps an older copy from landing after a newer one.
        let _saving = self.meta_saving.lock();
        let bytes = match self.meta.lock() {
            Ok(m) => serde_json::to_vec_pretty(&*m).unwrap_or_default(),
            Err(_) => return,
        };
        let _ = direct::engine::write_atomic(&self.meta_path(), &bytes);
    }
    fn save_rss_seen(&self) {
        if let Ok(s) = self.rss_seen.lock() {
            let v: Vec<&String> = s.iter().collect();
            let _ = direct::engine::write_atomic(&self.rss_seen_path(), &serde_json::to_vec(&v).unwrap_or_default());
        }
    }

    fn build_opts(&self, o: &AddOpts) -> AddTorrentOptions {
        // Per-torrent save path wins; otherwise default to the *current*
        // download dir so a change takes effect immediately for new adds
        // (the session's start-up folder is only the fallback).
        let output_folder = o
            .save_path
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| self.settings.lock().ok().map(|s| s.download_dir.clone()).filter(|s| !s.is_empty()));
        AddTorrentOptions {
            paused: o.paused,
            only_files: o.only_files.clone(),
            overwrite: true,
            output_folder,
            ratelimits: LimitsConfig { download_bps: kbps_to_bps(o.down_kbps), upload_bps: kbps_to_bps(o.up_kbps) },
            ..Default::default()
        }
    }

    async fn finish_add(&self, resp: AddTorrentResponse, o: &AddOpts) -> anyhow::Result<u64> {
        let handle = resp.into_handle().ok_or_else(|| anyhow::anyhow!("torrent could not be added"))?;
        let hash = hash_hex(&handle);
        if let Ok(mut m) = self.meta.lock() {
            let e = m.entry(hash).or_default();
            if !o.category.is_empty() {
                e.category = o.category.clone();
            }
            if o.down_kbps > 0 || o.up_kbps > 0 {
                (e.down_kbps, e.up_kbps) = (o.down_kbps, o.up_kbps);
                set_torrent_limits_on(&handle, o.down_kbps, o.up_kbps);
            }
        }
        self.save_meta();
        Ok(handle.id() as u64)
    }

    /// Add a torrent so that its content always lands in its *own* folder
    /// under the save path, named after the torrent.
    ///
    /// Because we always pass an explicit `output_folder` (to honour a live
    /// change of the download dir), librqbit skips the top-level folder it
    /// would otherwise create — so every torrent, single- or multi-file,
    /// would dump straight into the download dir and mix together. We fix that
    /// by resolving the metadata first (list-only) to learn the name, then
    /// re-adding into `<save path>/<name>`.
    async fn add_prepared(&self, add: AddTorrent<'_>, o: AddOpts) -> anyhow::Result<u64> {
        // The session only spots a duplicate after the metadata arrives, which
        // for a magnet means asking the swarm again.
        if let AddTorrent::Url(url) = &add {
            if let Some(hash) = librqbit::Magnet::parse(url).ok().and_then(|m| m.as_id20()) {
                let known = self.session().with_torrents(|it| {
                    let mut found = None;
                    for (id, h) in it {
                        if h.info_hash() == hash {
                            found = Some((id, h.clone()));
                            break;
                        }
                    }
                    found
                });
                if let Some((id, handle)) = known {
                    return self.finish_add(AddTorrentResponse::AlreadyManaged(id, handle), &o).await;
                }
            }
        }
        let mut probe = self.build_opts(&o);
        probe.list_only = true;
        // A magnet nobody seeds would otherwise wait forever, and hold up RSS.
        let resp = tokio::time::timeout(METADATA_WAIT, self.session().add_torrent(add, Some(probe)))
            .await
            .map_err(|_| anyhow::anyhow!("no peer sent this magnet's metadata within 5 minutes"))??;
        let lo = match resp {
            AddTorrentResponse::ListOnly(lo) => lo,
            // Already managed (duplicate) — nothing to place, just return it.
            other => return self.finish_add(other, &o).await,
        };

        let mut opts = self.build_opts(&o);
        let folder = sanitize_component(&lo.info.name_or_else(|| "download"));
        opts.output_folder = Some(lo.output_folder.join(folder).to_string_lossy().into_owned());

        let resp = self.session().add_torrent(AddTorrent::from_bytes(lo.torrent_bytes), Some(opts)).await?;
        self.finish_add(resp, &o).await
    }

    async fn add_source(&self, source: String, o: AddOpts) -> anyhow::Result<u64> {
        let add = AddTorrent::from_cli_argument(&source)?;
        self.add_prepared(add, o).await
    }

    async fn add_bytes(&self, bytes: Vec<u8>, o: AddOpts) -> anyhow::Result<u64> {
        let add = AddTorrent::from_bytes(bytes);
        self.add_prepared(add, o).await
    }

    /// Effective (down, up) KiB/s right now, taking the scheduler into account.
    fn effective_limits(&self) -> (u32, u32) {
        let s = match self.settings.lock() {
            Ok(s) => s,
            Err(_) => return (0, 0),
        };
        let (mut d, mut u) = (s.global_down_kbps, s.global_up_kbps);
        if s.scheduler_enabled {
            let now = local_now_minutes();
            let inwin = if s.sched_from_min <= s.sched_to_min {
                now >= s.sched_from_min && now < s.sched_to_min
            } else {
                now >= s.sched_from_min || now < s.sched_to_min
            };
            if inwin {
                d = s.alt_down_kbps;
                u = s.alt_up_kbps;
            }
        }
        (d, u)
    }

    fn apply_limits(&self) {
        let (d, u) = self.effective_limits();
        self.session().ratelimits.set_download_bps(kbps_to_bps(d));
        self.session().ratelimits.set_upload_bps(kbps_to_bps(u));
    }
}

/// Local wall-clock minutes-from-midnight. Shells out to `date` to avoid a
/// timezone-database dependency; good enough for a once-per-30s scheduler tick.
#[cfg(windows)]
fn local_now_minutes() -> u32 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    now.hour() * 60 + now.minute()
}

#[cfg(unix)]
fn local_now_minutes() -> u32 {
    if let Ok(out) = std::process::Command::new("date").arg("+%H:%M").output() {
        if let Ok(s) = String::from_utf8(out.stdout) {
            if let Some((h, m)) = s.trim().split_once(':') {
                if let (Ok(h), Ok(m)) = (h.parse::<u32>(), m.parse::<u32>()) {
                    return h * 60 + m;
                }
            }
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
async fn add_torrent(state: State<'_, Shared>, source: String, opts: Option<AddOpts>) -> Result<u64, String> {
    let source = source.trim().to_string();
    if source.is_empty() {
        return Err("empty source".into());
    }
    state.add_source(source, opts.unwrap_or_default()).await.map_err(e2s)
}

#[tauri::command]
async fn add_torrent_bytes(state: State<'_, Shared>, bytes: Vec<u8>, opts: Option<AddOpts>) -> Result<u64, String> {
    state.add_bytes(bytes, opts.unwrap_or_default()).await.map_err(e2s)
}

// Async so that it runs off the main thread: its cost grows with the torrent count.
#[tauri::command]
async fn list_torrents(state: State<'_, Shared>) -> Result<Vec<Value>, String> {
    // Lock order: last_up then meta (matches the accounting loop).
    let last_up = state.last_up.lock().map_err(|_| "lock".to_string())?;
    let mut meta = state.meta.lock().map_err(|_| "lock".to_string())?;
    let fresh_counts = std::cell::RefCell::new(Vec::new());
    let out = state.session().with_torrents(|it| {
        let mut v = Vec::new();
        for (id, handle) in it {
            let stats = handle.stats_brief();
            let mut stats_json = serde_json::to_value(&stats).unwrap_or(Value::Null);
            let swarm = state.session().tracker_swarm(&handle.info_hash());
            let hash = format!("{:?}", handle.info_hash());
            if let Some(counts) = swarm {
                fresh_counts.borrow_mut().push((hash.clone(), counts));
            }
            let name = handle.name().unwrap_or_else(|| format!("torrent {id}"));
            let folder = handle.output_folder().to_string_lossy().to_string();
            let m = meta.get(&hash).cloned().unwrap_or_default();
            // Show cumulative upload (persisted base + this session's delta).
            let total_up =
                m.uploaded_total + stats.uploaded_bytes.saturating_sub(last_up.get(&hash).copied().unwrap_or(0));
            if let Some(obj) = stats_json.as_object_mut() {
                obj.insert("uploaded_bytes".to_string(), json!(total_up));
                // Left empty by stats_brief: nothing here reads it.
                obj.remove("file_progress");
            }
            v.push(json!({
                "id": id,
                "name": name,
                "info_hash": hash,
                "output_folder": folder,
                "paused": handle.is_paused(),
                "checking": handle.is_checking(),
                "category": m.category,
                "tags": m.tags,
                "stats": stats_json,
                "tracker_seeds": swarm.map(|s| s.0).or(m.tracker_seeds),
                "tracker_peers": swarm.map(|s| s.1).or(m.tracker_peers),
                "down_kbps": m.down_kbps,
                "up_kbps": m.up_kbps,
                "has_archives": unpack::has_archives(handle),
                "delete_archive": m.delete_archive,
            }));
        }
        v
    });
    for (hash, (seeds, peers)) in fresh_counts.into_inner() {
        let known = meta.entry(hash).or_default();
        known.tracker_seeds = Some(seeds);
        known.tracker_peers = Some(peers);
    }
    Ok(out)
}

#[tauri::command]
fn list_files(state: State<'_, Shared>, id: u64) -> Result<Vec<Value>, String> {
    let h = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    let selected: Option<Vec<usize>> = h.only_files();
    let sel_set: Option<HashSet<usize>> = selected.map(|v| v.into_iter().collect());
    let files = h
        .with_metadata(|m| {
            m.file_infos
                .iter()
                .enumerate()
                .map(|(i, fi)| {
                    let checked = sel_set.as_ref().map(|s| s.contains(&i)).unwrap_or(true);
                    json!({
                        "index": i,
                        "name": fi.relative_filename.to_string_lossy(),
                        "len": fi.len,
                        "selected": checked,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(files)
}

#[tauri::command]
async fn set_files(state: State<'_, Shared>, id: u64, indices: Vec<usize>) -> Result<(), String> {
    let session = state.session().clone();
    let h = session.get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    let set: HashSet<usize> = indices.into_iter().collect();
    session.update_only_files(&h, &set).await.map_err(e2s)
}

#[tauri::command]
// async keeps the save's disk flush off the main thread.
async fn set_category(state: State<'_, Shared>, id: u64, category: String) -> Result<(), String> {
    let h = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    let hash = hash_hex(&h);
    {
        let mut m = state.meta.lock().map_err(|_| "lock".to_string())?;
        m.entry(hash).or_default().category = category;
    }
    state.save_meta();
    Ok(())
}

#[tauri::command]
// async keeps the save's disk flush off the main thread.
async fn set_tags(state: State<'_, Shared>, id: u64, tags: Vec<String>) -> Result<(), String> {
    let h = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    let hash = hash_hex(&h);
    {
        let mut m = state.meta.lock().map_err(|_| "lock".to_string())?;
        m.entry(hash).or_default().tags = tags;
    }
    state.save_meta();
    Ok(())
}

#[tauri::command]
async fn pause_torrent(state: State<'_, Shared>, id: u64) -> Result<(), String> {
    let session = state.session().clone();
    let handle = session.get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    session.pause(&handle).await.map_err(e2s)
}

#[tauri::command]
async fn resume_torrent(state: State<'_, Shared>, id: u64) -> Result<(), String> {
    let session = state.session().clone();
    let handle = session.get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    session.unpause(&handle).await.map_err(e2s)
}

/// Force a fresh tracker announce + peer re-discovery. `unpause` rebuilds the
/// peer stream with announce=true, so pausing (if live) then unpausing makes
/// the torrent re-announce — the fix when a private-tracker torrent comes back
/// from a restart with 0 peers (DHT is disabled for private torrents).
#[tauri::command]
async fn reannounce(state: State<'_, Shared>, id: u64) -> Result<(), String> {
    let session = state.session().clone();
    let handle = session.get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    // A paused or errored torrent has nothing to announce, and must stay as it is.
    if handle.live().is_none() {
        return Ok(());
    }
    session.pause(&handle).await.map_err(e2s)?;
    session.unpause(&handle).await.map_err(e2s)
}

/// Checks a torrent's files against its hashes again, then downloads the pieces
/// that are missing or damaged.
#[tauri::command]
async fn recheck_torrent(state: State<'_, Shared>, id: u64) -> Result<(), String> {
    let session = state.session().clone();
    let handle = session.get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    session.recheck(&handle).await.map_err(e2s)
}

#[tauri::command]
async fn remove_torrent(state: State<'_, Shared>, id: u64, delete_files: bool) -> Result<(), String> {
    // Capture the hash first so we can drop app-side metadata too.
    let handle = state.session().get((id as usize).into());
    let hash = handle.as_ref().map(hash_hex);
    // Listed before the torrent goes: KDownloader deletes through the Trash, so the
    // session only forgets it.
    let (files, dirs) = handle.as_ref().filter(|_| delete_files).map(|h| torrent_paths(h)).unwrap_or_default();
    state.session().delete((id as usize).into(), false).await.map_err(e2s)?;
    if let Some(hash) = hash {
        if let Ok(mut m) = state.meta.lock() {
            m.remove(&hash);
        }
        state.save_meta();
    }
    if !files.is_empty() {
        direct::engine::to_trash(&files).map_err(e2s)?;
    }
    // Folders the files leave empty, deepest first; remove_dir keeps any that aren't.
    for dir in dirs {
        // Finder's own .DS_Store doesn't make a folder worth keeping.
        let _ = std::fs::remove_file(dir.join(".DS_Store"));
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

/// A torrent's files on disk, and the folders that only it created.
fn torrent_paths(handle: &librqbit::ManagedTorrent) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let root = handle.output_folder().to_path_buf();
    let files = handle
        .with_metadata(|m| m.file_infos.iter().map(|f| root.join(&f.relative_filename)).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut dirs: Vec<PathBuf> =
        files.iter().flat_map(|f| f.ancestors().skip(1).take_while(|d| *d != root).map(Path::to_path_buf)).collect();
    // The torrent's own folder, as add_prepared names it; never a shared save path.
    let name = handle.name().map(|n| sanitize_component(&n));
    if name.is_some_and(|n| root.file_name().is_some_and(|f| f.to_string_lossy() == n)) {
        dirs.push(root.clone());
    }
    dirs.sort_by(|a, b| b.components().count().cmp(&a.components().count()).then(a.cmp(b)));
    dirs.dedup();
    (handle.files_on_disk(), dirs)
}

/// Live per-peer list for the selected torrent (Peers tab).
#[tauri::command]
fn list_peers(state: State<'_, Shared>, geo: State<'_, Arc<geo::Geo>>, id: u64) -> Result<Vec<Value>, String> {
    let h = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    let live = match h.live() {
        Some(l) => l,
        None => return Ok(vec![]),
    };
    let snap = live.per_peer_stats_snapshot(Default::default());
    let mut peers: Vec<Value> = snap
        .peers
        .into_iter()
        .map(|(addr, p)| {
            let place = addr.parse::<std::net::SocketAddr>().ok().and_then(|a| geo.locate(a.ip()));
            json!({
                "code": place.as_ref().and_then(|p| p.code.clone()),
                "place": place.map(|p| [p.city, p.country].into_iter().flatten().collect::<Vec<_>>().join(", ")),
                "addr": addr,
                "state": p.state,
                "kind": p.conn_kind.map(|k| format!("{k:?}")),
                "client": p.client_name,
                "down": p.counters.fetched_bytes,
                "up": p.counters.uploaded_bytes,
            })
        })
        .collect();
    peers.sort_by(|a, b| a["addr"].as_str().cmp(&b["addr"].as_str()));
    Ok(peers)
}

/// Tracker URLs configured for the selected torrent (Trackers tab).
#[tauri::command]
fn list_trackers(state: State<'_, Shared>, id: u64) -> Result<Vec<String>, String> {
    let h = state.session().get((id as usize).into()).ok_or_else(|| "torrent not found".to_string())?;
    let mut t: Vec<String> = h.shared().trackers.iter().map(|u| u.to_string()).collect();
    t.sort();
    Ok(t)
}

#[tauri::command]
fn get_settings(state: State<'_, Shared>) -> Result<Settings, String> {
    state.settings.lock().map(|s| s.clone()).map_err(|_| "lock".into())
}

impl Settings {
    /// The settings librqbit reads when its session starts.
    fn network(&self) -> impl PartialEq + '_ {
        (
            self.listen_port,
            self.upnp_enabled,
            self.utp_enabled,
            self.bind_device.trim(),
            self.proxy_url.trim(),
            self.blocklist_url.trim(),
            self.extra_trackers.as_str(),
            self.peer_limit,
            self.encryption.as_str(),
        )
    }
}

/// Saves the settings. When the network ones changed, the session is reopened
/// with them, and the notices it gives (a proxy or port that failed) come back.
#[tauri::command]
async fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    settings: Settings,
) -> Result<Vec<String>, String> {
    // Ensure the download folder exists so new torrents can be saved there.
    if !settings.download_dir.is_empty() {
        std::fs::create_dir_all(&settings.download_dir).map_err(e2s)?;
    }
    let (network_changed, language_changed, marking_changed, tray) = {
        let mut s = state.settings.lock().map_err(|_| "lock".to_string())?;
        let changed = (
            s.network() != settings.network(),
            s.language != settings.language,
            s.mark_incomplete != settings.mark_incomplete,
            settings.tray_icon,
        );
        *s = settings.clone();
        changed
    };
    state.save_settings();
    state.apply_limits();
    if language_changed {
        i18n::set(&settings.language);
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if language_changed {
            if let Ok(menu) = menu::build(&handle) {
                let _ = handle.set_menu(menu);
            }
            // Rebuilt in the new language.
            tray::apply(&handle, false);
        }
        tray::apply(&handle, tray);
    });
    if marking_changed {
        // Renames files, which a slow disk can hold up.
        let session = state.session();
        tokio::task::spawn_blocking(move || session.set_mark_incomplete_files(settings.mark_incomplete))
            .await
            .map_err(e2s)?;
    }
    if network_changed {
        return state.reload_network().await.map_err(|e| format!("{e:#}"));
    }
    Ok(Vec::new())
}

/// Change the default download folder. Takes effect immediately for new
/// torrents (existing ones keep their folder; the session default is unchanged
/// until next launch, but new adds now default to this path).
#[tauri::command]
fn set_download_dir(state: State<'_, Shared>, path: String) -> Result<(), String> {
    let path = path.trim().to_string();
    if path.is_empty() {
        return Err("empty path".into());
    }
    std::fs::create_dir_all(&path).map_err(e2s)?;
    {
        let mut s = state.settings.lock().map_err(|_| "lock".to_string())?;
        s.download_dir = path;
    }
    state.save_settings();
    Ok(())
}

#[tauri::command]
fn download_dir(state: State<'_, Shared>) -> String {
    state.settings.lock().map(|s| s.download_dir.clone()).unwrap_or_default()
}

/// Opens a picker for .torrent files and returns their contents.
#[tauri::command]
async fn pick_torrent_files(app: tauri::AppHandle) -> Result<Vec<Vec<u8>>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().add_filter("Torrent", &["torrent"]).pick_files(move |picked| {
        let _ = tx.send(picked.unwrap_or_default());
    });
    let paths = rx.await.unwrap_or_default();
    paths
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display())))
        .collect()
}

/// Open a native folder picker and return the chosen path (None if cancelled).
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |picked| {
        let _ = tx.send(picked.map(|p| p.to_string()));
    });
    rx.await.ok().flatten()
}

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    platform::open(&path)
}

// ---------------------------------------------------------------------------
// Background workers
// ---------------------------------------------------------------------------

/// Re-applies effective speed limits every 30s so the scheduler window turns
/// alternate limits on/off automatically.
async fn scheduler_loop(shared: Shared) {
    loop {
        shared.apply_limits();
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

/// How often the files of running torrents are looked for on disk.
const MISSING_FILES_EVERY: Duration = Duration::from_secs(10);

/// Stops the torrents whose files the user deleted or moved: open files stay
/// readable, so they would be shared until the app quits, and keep their disk
/// space. Nothing is downloaded again until the user resumes the torrent.
async fn missing_files_loop(shared: Shared) {
    loop {
        tokio::time::sleep(MISSING_FILES_EVERY).await;
        let session = shared.session();
        let _ = tokio::task::spawn_blocking(move || stop_torrents_missing_files(&session)).await;
    }
}

fn stop_torrents_missing_files(session: &Session) {
    let handles: Vec<_> = session.with_torrents(|it| it.map(|(_, h)| h.clone()).collect());
    let suspects: Vec<_> = handles.into_iter().filter(|h| h.missing_file().is_some()).collect();
    if suspects.is_empty() {
        return;
    }
    // Looked for twice: a program that saves a file may replace it, leaving none for an instant.
    std::thread::sleep(Duration::from_secs(1));
    for handle in suspects {
        if handle.stop_if_file_missing() {
            tracing::warn!("torrent {} stopped: its files are gone", handle.name().unwrap_or_default());
        }
    }
}

/// Accumulates and persists each torrent's uploaded bytes so the ratio
/// survives restarts (librqbit only tracks the current session).
async fn upload_accounting_loop(shared: Shared) {
    let mut ticks: u32 = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        // Snapshot (hash -> current session uploaded) without holding locks.
        let live: Vec<(String, u64)> = shared.session().with_torrents(|it| {
            it.map(|(_, h)| (format!("{:?}", h.info_hash()), h.stats_brief().uploaded_bytes)).collect()
        });
        {
            let mut last = match shared.last_up.lock() {
                Ok(l) => l,
                Err(_) => continue,
            };
            let mut meta = match shared.meta.lock() {
                Ok(m) => m,
                Err(_) => continue,
            };
            for (hash, up) in live {
                let prev = last.get(&hash).copied().unwrap_or(0);
                let delta = up.saturating_sub(prev); // resets to 0 on restart -> delta = up
                if delta > 0 {
                    meta.entry(hash.clone()).or_default().uploaded_total += delta;
                }
                last.insert(hash, up);
            }
        }
        ticks += 1;
        if ticks % 5 == 0 {
            shared.save_meta(); // persist roughly every 15s
        }
    }
}

// ---------------------------------------------------------------------------
// App bootstrap
// ---------------------------------------------------------------------------

fn load_json<T: for<'de> Deserialize<'de> + Default>(path: &std::path::Path) -> T {
    direct::engine::read_state(path)
}

const MAX_LOG_BYTES: u64 = 20 * 1024 * 1024;
const KEPT_LOG_BYTES: u64 = 5 * 1024 * 1024;
const LOG_CHECK_EVERY: Duration = Duration::from_secs(600);

/// Cuts the log back to its latest lines. The logger appends, so it carries on
/// from the new end; a line written during the cut can be lost.
fn trim_log(path: &Path) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    // Not opened for appending: Windows doesn't let such a handle truncate.
    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    if file.metadata()?.len() <= MAX_LOG_BYTES {
        return Ok(());
    }
    file.seek(SeekFrom::End(-(KEPT_LOG_BYTES as i64)))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&tail)
}

async fn log_trim_loop(path: PathBuf) {
    loop {
        tokio::time::sleep(LOG_CHECK_EVERY).await;
        let path = path.clone();
        let _ = tokio::task::spawn_blocking(move || trim_log(&path)).await;
    }
}

/// Apps started from Finder get a soft limit of 256 open files, which a session
/// of multi-file torrents exceeds at startup: peers fail, and so can a torrent's
/// resume data. Returns the limit in force.
#[cfg(unix)]
fn raise_open_file_limit() -> Option<u64> {
    // macOS rejects more than OPEN_MAX even when the hard limit is "unlimited".
    const WANTED: libc::rlim_t = 10240;
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: both calls only read or write the struct we pass.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) != 0 {
            return None;
        }
        if limit.rlim_cur < WANTED {
            let raised = libc::rlimit { rlim_cur: WANTED.min(limit.rlim_max), ..limit };
            if libc::setrlimit(libc::RLIMIT_NOFILE, &raised) == 0 {
                limit = raised;
            }
        }
    }
    Some(limit.rlim_cur)
}

#[cfg(all(test, unix))]
#[test]
fn open_file_limit_leaves_the_256_default_behind() {
    assert!(raise_open_file_limit().unwrap() >= 1024);
}

/// Opens the torrent session with the network settings, with fastresume and
/// on-disk persistence so torrents resume. A proxy or block list that fails
/// stops a session from starting, so it then opens without them; a port that
/// can't be bound is tried `listener_tries` times, a second apart, before the
/// session opens without incoming peers. Returns the notices to show.
async fn open_session(
    cfg_dir: &Path,
    dl: &Path,
    settings: &Settings,
    listener_tries: u32,
) -> anyhow::Result<(Arc<Session>, Vec<String>)> {
    let mut notices = Vec::new();
    let proxy_url = Some(settings.proxy_url.trim().to_string()).filter(|u| !u.is_empty());
    let blocklist_url = Some(settings.blocklist_url.trim().to_string()).filter(|u| !u.is_empty());
    // Session-wide trackers: librqbit leaves private torrents to their own.
    let extra_trackers: HashSet<reqwest::Url> =
        settings.extra_trackers.lines().filter_map(|l| reqwest::Url::parse(l.trim()).ok()).collect();
    let session_opts = |with_listener: bool, with_extras: bool| {
        let mut opts = SessionOptions {
            fastresume: true,
            persistence: Some(SessionPersistenceConfig::Json { folder: Some(cfg_dir.join("session")) }),
            ratelimits: LimitsConfig {
                download_bps: kbps_to_bps(settings.global_down_kbps),
                upload_bps: kbps_to_bps(settings.global_up_kbps),
            },
            bind_device_name: Some(settings.bind_device.trim().to_string()).filter(|d| !d.is_empty()),
            // Preferred tries encrypted (MSE) connections and falls back to
            // plaintext: peers that require encryption (common on private
            // trackers) and plaintext public peers both stay reachable.
            mse_mode: match settings.encryption.as_str() {
                "required" => MseMode::Forced,
                "off" => MseMode::Disabled,
                _ => MseMode::Enabled,
            },
            // Accept incoming peer connections so we can actually seed:
            // without a listener, peers can't reach us and the ratio never
            // moves once a torrent finishes. UPnP opens the port on the
            // router automatically.
            listen: Some(ListenerOptions {
                // TCP by default (stable); µTP optional for advanced users
                // (adds UDP peers + NAT traversal, but macOS caps the UDP
                // buffer so it can lose packets at high speed).
                mode: if settings.utp_enabled { ListenerMode::TcpAndUtp } else { ListenerMode::TcpOnly },
                listen_addr: (Ipv6Addr::UNSPECIFIED, settings.listen_port).into(),
                // librqbit's forwarder only speaks IGD v1; we run our own
                // (v1+v2) forwarder instead.
                enable_upnp_port_forwarding: false,
                ..Default::default()
            }),
            trackers: extra_trackers.clone(),
            peer_limit: Some(settings.peer_limit as usize).filter(|&n| n > 0),
            mark_incomplete_files: settings.mark_incomplete,
            ..Default::default()
        };
        if with_extras {
            opts.connect = proxy_url
                .clone()
                .map(|proxy_url| librqbit::ConnectionOptions { proxy_url: Some(proxy_url), ..Default::default() });
            opts.blocklist_url = blocklist_url.clone();
        }
        if !with_listener {
            opts.listen = None;
        }
        opts
    };
    let open = |opts| Session::new_with_opts(dl.to_path_buf(), opts);
    let mut has_extras = proxy_url.is_some() || blocklist_url.is_some();
    let mut tries = 0;
    let opened = loop {
        tries += 1;
        match open(session_opts(true, has_extras)).await {
            Ok(session) => break Ok(session),
            Err(e) => {
                let msg = format!("{e:#}");
                if has_extras
                    && (msg.contains("blocklist") || msg.contains("proxy") || msg.contains("stream connector"))
                {
                    notices.push(format!(
                        "KDownloader started without its proxy and IP block list: {msg}. Check them in Settings."
                    ));
                    has_extras = false;
                } else if tries >= listener_tries {
                    break Err(e);
                } else {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    };
    let session = match opened {
        Ok(session) => session,
        // Usually the port is taken. Downloads still work, just without incoming peers.
        Err(e) => {
            notices.push(format!("KDownloader can't accept incoming peers: {e:#}. Check the port in Settings."));
            match open(session_opts(false, has_extras)).await {
                Ok(session) => session,
                Err(_) => open(session_opts(false, false)).await?,
            }
        }
    };
    Ok((session, notices))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    migrate::run();
    tauri::Builder::default()
        .menu(menu::build)
        .on_menu_event(|app, event| {
            if zoom::handle_menu(app, event.id().as_ref()) {
                return;
            }
            let _ = tauri::Emitter::emit(app, "menu", event.id().as_ref());
        })
        // Both copies of the app share one session and port: focus the running one.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            tray::show_window(app);
            // macOS hands links over through Opened events instead.
            if !cfg!(target_os = "macos") {
                handler::open(app, handler::from_args(&args, std::path::Path::new(&cwd)));
            }
        }))
        // With the tray icon on, closing the window keeps the app running behind it.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && tray::is_on(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Remembers the main window only: captcha popups keep their own size.
        .plugin(tauri_plugin_window_state::Builder::default().with_filter(|label| label == "main").build())
        .setup(|app| {
            let cfg_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join(migrate::NEW_ID));
            std::fs::create_dir_all(&cfg_dir)?;

            // Persistent logging (stderr + a rolling file in the config dir) so
            // connectivity issues (UPnP, listener, peers) are diagnosable.
            // Restarted past a size cap, as the log only grows while running.
            let log_file = cfg_dir.join("kdownloader.log");
            if std::fs::metadata(&log_file).is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
                let _ = std::fs::remove_file(&log_file);
            }
            let log_path = cfg_dir.join("kdownloader.log").to_string_lossy().to_string();
            // init_logging spawns a tokio task, so it must run inside the
            // async runtime (the setup closure itself is not in one).
            tauri::async_runtime::block_on(async {
                let _ = librqbit::tracing_subscriber_config_utils::init_logging(
                    librqbit::tracing_subscriber_config_utils::InitLoggingOptions {
                        default_rust_log_value: Some("info"),
                        log_file: Some(&log_path),
                        // The live module logs every piece: 100 KB/s at full speed.
                        // "librqbit" also matches the librqbit_* crates by prefix; DHT,
                        // tracker and task debug lines were 90% of the log, then one line per peer
                        // connection.
                        log_file_rust_log: Some("info,librqbit=debug,librqbit::torrent_state::live=info,librqbit::stream_connect=info,librqbit_dht=info,librqbit_core=info,librqbit_tracker_comms=info,librqbit_upnp=debug"),
                        log_file_json: false,
                    },
                );
            });

            #[cfg(unix)]
            tracing::info!(limit = ?raise_open_file_limit(), "open file limit");

            // Load persisted settings; default the download dir on first run.
            let mut settings: Settings = load_json(&cfg_dir.join("settings.json"));
            if settings.download_dir.is_empty() {
                let base = app.path().download_dir().unwrap_or_else(|_| std::env::temp_dir());
                settings.download_dir = base.join("KDownloader").to_string_lossy().to_string();
            }
            i18n::set(&settings.language);
            app.set_menu(menu::build(app.handle())?)?;
            let tray_icon = settings.tray_icon;
            let mut notices = Vec::new();
            let mut dl = PathBuf::from(&settings.download_dir);
            if let Err(e) = std::fs::create_dir_all(&dl) {
                // An unplugged disk mustn't stop the app from opening.
                let base = app.path().download_dir().unwrap_or_else(|_| std::env::temp_dir());
                let fallback = base.join("KDownloader");
                notices.push(format!(
                    "The download folder {} isn't available ({e}). Using {} for now.",
                    dl.display(),
                    fallback.display()
                ));
                std::fs::create_dir_all(&fallback)?;
                dl = fallback;
            }

            let meta: HashMap<String, TMeta> = load_json(&cfg_dir.join("torrents.json"));
            let rss_seen_vec: Vec<String> = load_json(&cfg_dir.join("rss_seen.json"));
            let rss_seen: HashSet<String> = rss_seen_vec.into_iter().collect();

            let (session, session_notices) =
                tauri::async_runtime::block_on(open_session(&cfg_dir, &dl, &settings, 1))?;
            notices.extend(session_notices);

            let http = reqwest::Client::builder()
                .user_agent("KDownloader/0.2")
                .build()
                .unwrap_or_default();

            let shared = Shared {
                session: Arc::new(std::sync::RwLock::new(session)),
                session_dir: dl.clone(),
                reloading: Arc::default(),
                upnp: Arc::default(),
                cfg_dir: cfg_dir.clone(),
                settings: Arc::new(Mutex::new(settings)),
                meta: Arc::new(Mutex::new(meta)),
                meta_saving: Arc::default(),
                rss_seen: Arc::new(Mutex::new(rss_seen)),
                http,
                last_up: Arc::new(Mutex::new(HashMap::new())),
            };
            shared.apply_limits();
            shared.apply_torrent_limits();
            app.manage(shared.clone());
            app.manage(Arc::new(geo::Geo::new(cfg_dir.clone())));
            app.manage(map::MapHistory::default());
            let zoom = zoom::Zoom::load(&cfg_dir);
            let level = zoom.level();
            app.manage(zoom);
            if level != 1.0 {
                zoom::set(app.handle(), level);
            }
            tauri::async_runtime::spawn(map::record(app.handle().clone()));
            app.manage(update::Updates::default());
            tauri::async_runtime::spawn(update::watch(app.handle().clone()));

            // Background workers.
            tauri::async_runtime::spawn(log_trim_loop(log_file));
            tauri::async_runtime::spawn(scheduler_loop(shared.clone()));
            tauri::async_runtime::spawn(upload_accounting_loop(shared.clone()));
            tauri::async_runtime::spawn(missing_files_loop(shared.clone()));
            tauri::async_runtime::spawn(unpack::run(shared.clone()));
            shared.restart_upnp();
            tray::apply(app.handle(), tray_icon);
            tauri::async_runtime::spawn(tray::speeds_loop(app.handle().clone(), shared.clone()));
            tauri::async_runtime::spawn(watch::watch_loop(shared.clone()));
            tauri::async_runtime::spawn(rss::rss_loop(shared.clone()));

            // Live ↓/↑ bandwidth painted onto the macOS dock icon (qBittorrent-style).
            #[cfg(target_os = "macos")]
            tauri::async_runtime::spawn(dock::dock_loop(shared.clone(), app.handle().clone()));
            let _ = &shared;

            direct::init(app, &cfg_dir)?;
            #[cfg(target_os = "macos")]
            handler::keep_default();
            #[cfg(not(target_os = "macos"))]
            if let Ok(cwd) = std::env::current_dir() {
                let args: Vec<String> = std::env::args().collect();
                handler::open(app.handle(), handler::from_args(&args, &cwd));
            }
            handler::flush(app.handle());
            for notice in notices {
                app.dialog().message(notice).title("KDownloader").show(|_| {});
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            map::map_snapshot,
            zoom::ui_zoom,
            update::update_pending,
            update::update_check,
            update::update_install,
            i18n::ui_language,
            map::map_download_db,
            add_torrent,
            add_torrent_bytes,
            list_torrents,
            list_files,
            set_files,
            set_category,
            set_tags,
            set_torrent_limits,
            set_delete_archive,
            list_peers,
            list_trackers,
            pause_torrent,
            resume_torrent,
            reannounce,
            recheck_torrent,
            remove_torrent,
            get_settings,
            save_settings,
            download_dir,
            set_download_dir,
            reveal_path,
            pick_folder,
            pick_torrent_files,
            direct::dd_grab,
            direct::dd_add,
            direct::dd_list_unchecked,
            #[cfg(target_os = "macos")]
            handler::mac::is_default_handler,
            #[cfg(target_os = "macos")]
            handler::mac::make_default_handler,
            direct::open_donation_page,
            direct::dd_retry_extraction,
            direct::dd_move,
            direct::dd_notify,
            direct::dd_list,
            direct::dd_pause,
            direct::dd_resume,
            direct::dd_pause_all,
            direct::dd_resume_all,
            direct::dd_remove,
            direct::dd_clear_done,
            direct::dd_get_settings,
            direct::dd_set_settings,
            direct::dd_list_accounts,
            direct::dd_connect_account,
            direct::dd_disconnect_account,
            direct::dd_open_key_page,
            direct::dd_reveal,
            direct::dd_open_url,
            direct::captcha::dd_open_captcha
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => {
                direct::flush(app);
                if let Some(shared) = app.try_state::<Shared>() {
                    shared.save_meta();
                }
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Opened { urls } => handler::open(app, urls),
            // A click on the Dock icon brings back a window hidden behind the tray icon.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => tray::show_window(app),
            _ => {}
        });
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn trim_keeps_the_latest_bytes_and_later_appends() {
        let path = std::env::temp_dir().join(format!("kd-log-{}", std::process::id()));
        std::fs::write(&path, vec![b'x'; MAX_LOG_BYTES as usize + 1]).unwrap();
        let mut logger = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        trim_log(&path).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), KEPT_LOG_BYTES);
        std::io::Write::write_all(&mut logger, b"after").unwrap();
        let log = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(log.len() as u64, KEPT_LOG_BYTES + 5);
        assert!(log.ends_with(b"after"));
    }

    #[test]
    fn trim_leaves_a_small_log_alone() {
        let path = std::env::temp_dir().join(format!("kd-log-small-{}", std::process::id()));
        std::fs::write(&path, b"short").unwrap();
        trim_log(&path).unwrap();
        let log = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(log, b"short");
    }
}

#[cfg(test)]
mod missing_file_tests {
    use librqbit::api::TorrentIdOrHash;
    use librqbit::spawn_utils::BlockingSpawner;
    use librqbit::{
        create_torrent, AddTorrent, AddTorrentOptions, CreateTorrentOptions, ManagedTorrentState, Session,
        SessionOptions, SessionPersistenceConfig,
    };
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    async fn session(dir: &Path) -> Arc<Session> {
        Session::new_with_opts(
            dir.to_path_buf(),
            SessionOptions {
                dht: None,
                fastresume: true,
                persistence: Some(SessionPersistenceConfig::Json { folder: Some(dir.join("session")) }),
                listen: None,
                ..Default::default()
            },
        )
        .await
        .unwrap()
    }

    async fn wait_for(session: &Session, id: TorrentIdOrHash, done: impl Fn(&ManagedTorrentState) -> bool) -> bool {
        for _ in 0..200 {
            if session.get(id).is_some_and(|t| t.with_state(&done)) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    /// Adds a torrent over data already on disk, then restarts the session.
    async fn restarted(name: &str, delete: bool) -> (PathBuf, Arc<Session>, TorrentIdOrHash) {
        let dir = std::env::temp_dir().join(format!("kdownloader-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("data.bin");
        std::fs::write(&file, vec![7u8; 256 * 1024]).unwrap();
        let options = CreateTorrentOptions { piece_length: Some(16 * 1024), ..Default::default() };
        let torrent = create_torrent(&file, options, &BlockingSpawner::new(1)).await.unwrap();
        let id = TorrentIdOrHash::Hash(torrent.info_hash());

        let first = session(&dir).await;
        let add = AddTorrentOptions {
            output_folder: Some(dir.to_string_lossy().into_owned()),
            overwrite: true,
            ..Default::default()
        };
        first.add_torrent(AddTorrent::from_bytes(torrent.as_bytes().unwrap()), Some(add)).await.unwrap();
        assert!(wait_for(&first, id, |s| matches!(s, ManagedTorrentState::Live(_))).await);
        first.stop().await;
        drop(first);

        if delete {
            std::fs::remove_file(&file).unwrap();
        }
        let second = session(&dir).await;
        (dir, second, id)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_deleted_file_is_an_error_until_the_user_resumes() {
        let (dir, session, id) = restarted("deleted", true).await;
        assert!(wait_for(&session, id, |s| matches!(s, ManagedTorrentState::Error(_))).await);
        let error = session.get(id).unwrap().with_state(|s| match s {
            ManagedTorrentState::Error(e) => format!("{e:#}"),
            _ => String::new(),
        });
        assert!(error.contains("file missing from disk: data.bin"), "{error}");
        // The storage recreates the file empty to open it; nothing of that may stay.
        assert!(!dir.join("data.bin").exists(), "an empty data.bin was left behind");

        let handle = session.get(id).unwrap();
        session.unpause(&handle).await.unwrap();
        assert!(wait_for(&session, id, |s| matches!(s, ManagedTorrentState::Live(_))).await);
        session.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_file_that_goes_while_seeding_stops_the_torrent() {
        let (dir, session, id) = restarted("seeding", false).await;
        let is_live = |s: &ManagedTorrentState| matches!(s, ManagedTorrentState::Live(_));
        assert!(wait_for(&session, id, is_live).await);
        let handle = session.get(id).unwrap();
        assert!(handle.stats().finished);
        let look = || {
            let session = session.clone();
            tokio::task::spawn_blocking(move || super::stop_torrents_missing_files(&session))
        };
        look().await.unwrap();
        assert!(handle.with_state(is_live), "an intact torrent was stopped");

        // As the Trash does: the open file is still readable, elsewhere.
        let (file, trash) = (dir.join("data.bin"), dir.join("trashed.bin"));
        std::fs::rename(&file, &trash).unwrap();
        look().await.unwrap();
        let stats = handle.stats();
        assert_eq!(stats.error.as_deref(), Some("file missing from disk: data.bin"));
        assert!(stats.live.is_none() && !stats.finished);
        assert!(!file.exists(), "the deleted file came back");

        // Put back, it's shared again once the user resumes.
        std::fs::rename(&trash, &file).unwrap();
        session.unpause(&handle).await.unwrap();
        assert!(wait_for(&session, id, is_live).await);
        assert!(handle.stats().finished);

        // Deleted for good this time.
        std::fs::remove_file(&file).unwrap();
        look().await.unwrap();
        assert!(handle.stats().error.is_some());
        session.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_unselected_or_paused_file_may_go() {
        let (dir, session, id) = restarted("unwanted", false).await;
        let is_live = |s: &ManagedTorrentState| matches!(s, ManagedTorrentState::Live(_));
        assert!(wait_for(&session, id, is_live).await);
        let handle = session.get(id).unwrap();
        std::fs::remove_file(dir.join("data.bin")).unwrap();
        assert!(handle.missing_file().is_some());
        session.update_only_files(&handle, &Default::default()).await.unwrap();
        assert_eq!(handle.missing_file(), None);
        session.update_only_files(&handle, &[0].into()).await.unwrap();
        session.pause(&handle).await.unwrap();
        assert_eq!(handle.missing_file(), None);
        session.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_intact_file_starts_normally() {
        let (dir, session, id) = restarted("intact", false).await;
        assert!(wait_for(&session, id, |s| matches!(s, ManagedTorrentState::Live(_))).await);
        session.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    const PIECE: usize = 16 * 1024;
    const LEN: usize = 64 * PIECE;

    fn content() -> Vec<u8> {
        (0..LEN).map(|i| (i / PIECE * 31 + i % 251) as u8).collect()
    }

    /// A torrent complete in `dir/mine`, and whose data a second session shares
    /// from `dir/theirs` when `seeded`.
    async fn complete(name: &str, seeded: bool) -> (PathBuf, Arc<Session>, Option<Arc<Session>>, TorrentIdOrHash) {
        let dir = std::env::temp_dir().join(format!("kdownloader-recheck-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for side in ["mine", "theirs"] {
            std::fs::create_dir_all(dir.join(side)).unwrap();
            std::fs::write(dir.join(side).join("data.bin"), content()).unwrap();
        }
        let options = CreateTorrentOptions { piece_length: Some(PIECE as u32), ..Default::default() };
        let torrent = create_torrent(&dir.join("mine/data.bin"), options, &BlockingSpawner::new(1)).await.unwrap();
        let id = TorrentIdOrHash::Hash(torrent.info_hash());
        let add = |side: &str, initial_peers| AddTorrentOptions {
            output_folder: Some(dir.join(side).to_string_lossy().into_owned()),
            overwrite: true,
            initial_peers,
            ..Default::default()
        };

        let seeder = if seeded {
            let options = SessionOptions {
                dht: None,
                persistence: None,
                listen: Some(librqbit::ListenerOptions {
                    mode: librqbit::ListenerMode::TcpOnly,
                    listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let seeder = Session::new_with_opts(dir.join("theirs"), options).await.unwrap();
            let torrent = AddTorrent::from_bytes(torrent.as_bytes().unwrap());
            seeder.add_torrent(torrent, Some(add("theirs", None))).await.unwrap();
            assert!(wait_for(&seeder, id, |s| matches!(s, ManagedTorrentState::Live(_))).await);
            Some(seeder)
        } else {
            None
        };
        let peers = seeder.as_ref().map(|s| vec![s.listen_addr().unwrap()]);
        let mine = session(&dir.join("mine")).await;
        mine.add_torrent(AddTorrent::from_bytes(torrent.as_bytes().unwrap()), Some(add("mine", peers))).await.unwrap();
        assert!(wait_for(&mine, id, |s| matches!(s, ManagedTorrentState::Live(_))).await);
        assert!(mine.get(id).unwrap().stats().finished);
        (dir, mine, seeder, id)
    }

    /// Overwrites two pieces, as a failing disk would: the length stays the same.
    fn damage(file: &Path) {
        let mut data = content();
        data[5 * PIECE + 3] ^= 0xff;
        data[40 * PIECE] ^= 0xff;
        std::fs::write(file, data).unwrap();
    }

    async fn repaired(session: &Session, id: TorrentIdOrHash, file: &Path) -> bool {
        for _ in 0..300 {
            if session.get(id).unwrap().stats().finished && std::fs::read(file).is_ok_and(|d| d == content()) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_recheck_downloads_damaged_pieces_again() {
        let (dir, session, seeder, id) = complete("damaged", true).await;
        let file = dir.join("mine/data.bin");
        damage(&file);
        let handle = session.get(id).unwrap();
        session.recheck(&handle).await.unwrap();
        assert!(repaired(&session, id, &file).await, "the damaged pieces weren't replaced");
        assert!(!handle.is_paused());
        // Only those two pieces: the rest was kept.
        let fetched = handle.live().unwrap().stats_snapshot().fetched_bytes;
        assert_eq!(fetched, 2 * PIECE as u64);
        session.stop().await;
        seeder.unwrap().stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_recheck_downloads_a_deleted_file_again_even_when_paused() {
        let (dir, session, seeder, id) = complete("deleted", true).await;
        let file = dir.join("mine/data.bin");
        let handle = session.get(id).unwrap();
        session.pause(&handle).await.unwrap();
        std::fs::remove_file(&file).unwrap();
        session.recheck(&handle).await.unwrap();
        assert!(repaired(&session, id, &file).await, "the deleted file wasn't downloaded");
        assert!(!handle.is_paused());
        session.stop().await;
        seeder.unwrap().stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_downloading_file_is_marked_until_its_last_piece() {
        let (dir, session, seeder, id) = complete("downloading", true).await;
        let seeder = seeder.unwrap();
        session.set_mark_incomplete_files(true);
        let torrent = session.get(id).unwrap().with_metadata(|m| m.torrent_bytes.clone()).unwrap();
        session.delete(id, true).await.unwrap();
        let (file, marked) = (dir.join("mine/data.bin"), dir.join("mine/data.bin.kdpart"));
        assert!(!file.exists() && !marked.exists());

        // Slow enough to be caught halfway.
        let slow = librqbit::limits::LimitsConfig {
            download_bps: std::num::NonZeroU32::new(4 * PIECE as u32),
            ..Default::default()
        };
        let add = AddTorrentOptions {
            output_folder: Some(dir.join("mine").to_string_lossy().into_owned()),
            overwrite: true,
            initial_peers: Some(vec![seeder.listen_addr().unwrap()]),
            ratelimits: slow,
            ..Default::default()
        };
        session.add_torrent(AddTorrent::from_bytes(torrent), Some(add)).await.unwrap();
        let handle = session.get(id).unwrap();
        for _ in 0..200 {
            if handle.live().is_some() && handle.stats().progress_bytes > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(handle.stats().progress_bytes > 0 && !handle.stats().finished);
        assert!(marked.exists() && !file.exists(), "a file being downloaded isn't marked");
        assert_eq!(handle.files_on_disk(), std::slice::from_ref(&marked));

        handle.shared().ratelimits.set_download_bps(None);
        assert!(repaired(&session, id, &file).await, "the complete file didn't get its name");
        assert!(!marked.exists());
        session.stop().await;
        seeder.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn marked_files_are_found_by_rechecks_restarts_and_the_setting() {
        let (dir, session, _, id) = complete("marked", false).await;
        let mine = dir.join("mine");
        let (file, marked) = (mine.join("data.bin"), mine.join("data.bin.kdpart"));
        let is_live = |s: &ManagedTorrentState| matches!(s, ManagedTorrentState::Live(_));
        let left = (LEN - 2 * PIECE) as u64;
        session.set_mark_incomplete_files(true);
        assert!(file.exists() && !marked.exists(), "a complete file was marked");

        // Damaged: marked once checked, and found again by the next check.
        damage(&file);
        for _ in 0..2 {
            let handle = session.get(id).unwrap();
            session.recheck(&handle).await.unwrap();
            assert!(wait_for(&session, id, is_live).await);
            assert_eq!(handle.stats().progress_bytes, left);
            assert!(marked.exists() && !file.exists());
        }
        // Not taken for a deleted file.
        assert_eq!(session.get(id).unwrap().missing_file(), None);

        // The setting renames open files, both ways, running or paused.
        session.set_mark_incomplete_files(false);
        assert!(file.exists() && !marked.exists());
        session.pause(&session.get(id).unwrap()).await.unwrap();
        session.set_mark_incomplete_files(true);
        assert!(marked.exists() && !file.exists());
        session.unpause(&session.get(id).unwrap()).await.unwrap();
        session.stop().await;
        drop(session);

        // A restart with the setting off still finds the marked file, and renames it.
        let session = self::session(&mine).await;
        assert!(wait_for(&session, id, is_live).await);
        assert_eq!(session.get(id).unwrap().stats().progress_bytes, left);
        assert!(file.exists() && !marked.exists());

        // Deleted while marked: an error at the next start, with nothing left behind.
        session.set_mark_incomplete_files(true);
        session.stop().await;
        drop(session);
        std::fs::remove_file(&marked).unwrap();
        let session = self::session(&mine).await;
        assert!(wait_for(&session, id, |s| matches!(s, ManagedTorrentState::Error(_))).await);
        assert!(!file.exists() && !marked.exists());
        session.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_recheck_leaves_a_paused_torrent_paused_unless_it_lost_data() {
        let (dir, session, _, id) = complete("paused", false).await;
        let handle = session.get(id).unwrap();
        let is_paused = |s: &ManagedTorrentState| matches!(s, ManagedTorrentState::Paused(_));
        let is_live = |s: &ManagedTorrentState| matches!(s, ManagedTorrentState::Live(_));

        // Complete and intact: stays paused.
        session.pause(&handle).await.unwrap();
        session.recheck(&handle).await.unwrap();
        assert!(wait_for(&session, id, is_paused).await);
        assert!(handle.is_paused() && handle.stats().finished);

        // Damaged since: starts, to download what's missing.
        damage(&dir.join("mine/data.bin"));
        session.recheck(&handle).await.unwrap();
        assert!(wait_for(&session, id, is_live).await);
        assert_eq!(handle.stats().progress_bytes, (LEN - 2 * PIECE) as u64);

        // Paused by the user while incomplete: stays paused.
        session.pause(&handle).await.unwrap();
        session.recheck(&handle).await.unwrap();
        assert!(wait_for(&session, id, is_paused).await);
        assert!(handle.is_paused() && !handle.stats().finished);
        session.stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod network_reload_tests {
    use super::*;
    use librqbit::api::TorrentIdOrHash;
    use librqbit::spawn_utils::BlockingSpawner;
    use librqbit::{create_torrent, CreateTorrentOptions, ManagedTorrentState};

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    async fn shared(dir: &Path, settings: Settings) -> Shared {
        let (session, notices) = open_session(dir, dir, &settings, 1).await.unwrap();
        assert!(notices.is_empty(), "{notices:?}");
        Shared {
            session: Arc::new(std::sync::RwLock::new(session)),
            session_dir: dir.to_path_buf(),
            reloading: Arc::default(),
            upnp: Arc::default(),
            cfg_dir: dir.to_path_buf(),
            settings: Arc::new(Mutex::new(settings)),
            meta: Arc::default(),
            meta_saving: Arc::default(),
            rss_seen: Arc::default(),
            http: reqwest::Client::new(),
            last_up: Arc::default(),
        }
    }

    async fn state_is(shared: &Shared, id: TorrentIdOrHash, want: fn(&ManagedTorrentState) -> bool) -> bool {
        for _ in 0..200 {
            if shared.session().get(id).is_some_and(|t| t.with_state(want)) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_new_port_applies_without_a_restart_and_torrents_keep_their_state() {
        let dir = std::env::temp_dir().join(format!("kdownloader-reload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let settings = Settings { listen_port: free_port(), upnp_enabled: false, ..Default::default() };
        let shared = shared(&dir, settings.clone()).await;
        let first_port = shared.session().listen_addr().unwrap().port();

        // One torrent seeding, one paused.
        let mut ids = Vec::new();
        for name in ["seeding.bin", "paused.bin"] {
            let file = dir.join(name);
            std::fs::write(&file, vec![name.len() as u8; 64 * 1024]).unwrap();
            let options = CreateTorrentOptions { piece_length: Some(16 * 1024), ..Default::default() };
            let torrent = create_torrent(&file, options, &BlockingSpawner::new(1)).await.unwrap();
            let add = AddTorrentOptions {
                output_folder: Some(dir.to_string_lossy().into_owned()),
                overwrite: true,
                paused: name == "paused.bin",
                ..Default::default()
            };
            shared.session().add_torrent(AddTorrent::from_bytes(torrent.as_bytes().unwrap()), Some(add)).await.unwrap();
            ids.push(TorrentIdOrHash::Hash(torrent.info_hash()));
        }
        assert!(state_is(&shared, ids[0], |s| matches!(s, ManagedTorrentState::Live(_))).await);
        assert!(state_is(&shared, ids[1], |s| matches!(s, ManagedTorrentState::Paused(_))).await);

        // The same port again: the old listener must let it go in time.
        shared.settings.lock().unwrap().encryption = "required".into();
        assert_eq!(shared.reload_network().await.unwrap(), Vec::<String>::new());
        assert_eq!(shared.session().listen_addr().unwrap().port(), first_port);

        let new_port = free_port();
        shared.settings.lock().unwrap().listen_port = new_port;
        assert_eq!(shared.reload_network().await.unwrap(), Vec::<String>::new());
        assert_eq!(shared.session().listen_addr().unwrap().port(), new_port);

        assert!(state_is(&shared, ids[0], |s| matches!(s, ManagedTorrentState::Live(_))).await);
        assert!(state_is(&shared, ids[1], |s| matches!(s, ManagedTorrentState::Paused(_))).await);
        shared.session().stop().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}

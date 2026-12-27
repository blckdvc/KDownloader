//! Extracts the archives of torrents that finish downloading, when the user
//! turned it on or marked the torrent, and optionally deletes them afterwards. A torrent whose
//! archives are deleted can't seed them any more, so it's paused.

use crate::direct::engine::{extract_archive, unique_path};
use crate::direct::links;
use crate::Shared;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// One archive of a torrent: the file to open, every file it's made of, and
/// the folder it unpacks into.
#[derive(Debug, PartialEq)]
struct Archive {
    lead: PathBuf,
    volumes: Vec<PathBuf>,
    stem: String,
}

/// The archives among a torrent's files. A RAR set counts once, and only when
/// its first volume is there.
fn archives(files: &[PathBuf]) -> Vec<Archive> {
    let mut sets: BTreeMap<(PathBuf, String), Vec<(u32, PathBuf)>> = BTreeMap::new();
    let mut found = Vec::new();
    for file in files {
        let Some(name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
        let dir = file.parent().unwrap_or(Path::new("")).to_path_buf();
        if let Some((set, number)) = links::rar_volume(&name) {
            sets.entry((dir, set)).or_default().push((number, file.clone()));
        } else if links::is_extractable(&name) {
            found.push(Archive { lead: file.clone(), volumes: vec![file.clone()], stem: links::archive_stem(&name) });
        }
    }
    for (_, mut volumes) in sets {
        volumes.sort();
        let Some((1, lead)) = volumes.first().cloned() else { continue };
        let name = lead.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        found.push(Archive {
            lead,
            volumes: volumes.into_iter().map(|(_, f)| f).collect(),
            stem: links::package_name(&name),
        });
    }
    found
}

/// Whether a torrent's file list holds something to extract.
pub fn has_archives(handle: &librqbit::ManagedTorrent) -> bool {
    handle
        .with_metadata(|m| {
            m.file_infos.iter().any(|f| {
                let name = f.relative_filename.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                links::rar_volume(&name).map_or_else(|| links::is_extractable(&name), |(_, n)| n == 1)
            })
        })
        .unwrap_or(false)
}

/// Extracts a finished torrent's archives next to them, and deletes them
/// afterwards when asked.
async fn unpack(shared: Shared, handle: Arc<librqbit::ManagedTorrent>, delete: bool) {
    // A torrent counts as finished just before its last file takes its final name.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let root = handle.output_folder().to_path_buf();
    let files: Vec<PathBuf> = handle
        .with_metadata(|m| m.file_infos.iter().map(|f| root.join(&f.relative_filename)).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.exists())
        .collect();
    let found = archives(&files);
    if found.is_empty() {
        return;
    }
    let name = handle.name().unwrap_or_default();
    let (mut paused, mut deleted) = (false, false);
    for archive in found {
        let dir = archive.lead.parent().unwrap_or(&root).to_path_buf();
        let target = unique_path(&dir, &archive.stem);
        if let Err(e) = tokio::fs::create_dir_all(&target).await {
            tracing::warn!("torrent extraction of {}: {e}", archive.lead.display());
            continue;
        }
        tracing::info!("extracting {} from torrent {name}", archive.lead.display());
        if let Err(e) = extract_archive(&archive.lead, &target).await {
            tracing::warn!("torrent extraction of {} failed: {e}", archive.lead.display());
            let _ = tokio::fs::remove_dir_all(&target).await;
            continue;
        }
        if delete {
            // Paused first: a running torrent whose files go is put in error.
            if !paused {
                tracing::info!("pausing torrent {name}: it can't seed the archives about to be deleted");
                match shared.session().pause(&handle).await {
                    Ok(()) => paused = true,
                    Err(e) => tracing::warn!("pausing torrent {name}: {e}"),
                }
            }
            for volume in &archive.volumes {
                deleted |= tokio::fs::remove_file(volume).await.is_ok();
            }
        }
    }
    if paused && !deleted {
        tracing::warn!("no archive of torrent {name} could be deleted: resuming it");
        if let Err(e) = shared.session().unpause(&handle).await {
            tracing::warn!("resuming torrent {name}: {e}");
        }
    }
}

/// Whether a torrent is complete, or None while its files are being checked: a
/// complete one that's re-checked hasn't just finished downloading.
fn completion(handle: &librqbit::ManagedTorrent) -> Option<bool> {
    let checking = handle.with_state(|s| matches!(s, librqbit::ManagedTorrentState::Initializing(_)));
    (!checking).then(|| handle.stats_brief().finished)
}

/// Watches for torrents that finish downloading during this session. One that
/// was already complete when first seen is left alone, so turning the setting
/// on doesn't unpack every old torrent.
pub async fn run(shared: Shared) {
    let mut finished: HashMap<String, bool> = HashMap::new();
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let now: Vec<(String, Option<bool>, Arc<librqbit::ManagedTorrent>)> = shared
            .session()
            .with_torrents(|it| it.map(|(_, h)| (format!("{:?}", h.info_hash()), completion(h), h.clone())).collect());
        let (extract, delete) = shared
            .settings
            .lock()
            .map(|s| (s.torrent_extract, s.torrent_extract && s.torrent_delete_archive))
            .unwrap_or_default();
        let mut seen = HashMap::with_capacity(now.len());
        for (hash, done, handle) in now {
            let Some(done) = done.or_else(|| finished.get(&hash).copied()) else {
                continue;
            };
            if done && finished.get(&hash) == Some(&false) {
                // A torrent marked from its menu is extracted, then cleaned up, on its own.
                let marked = shared.meta.lock().is_ok_and(|m| m.get(&hash).is_some_and(|t| t.delete_archive));
                if extract || marked {
                    tauri::async_runtime::spawn(unpack(shared.clone(), handle, delete || marked));
                }
            }
            seen.insert(hash, done);
        }
        finished = seen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_whole_archives_and_rar_sets() {
        let files: Vec<PathBuf> = [
            "/t/Show/show.part1.rar",
            "/t/Show/show.part2.rar",
            "/t/Show/show.nfo",
            "/t/Old/old.rar",
            "/t/Old/old.r00",
            "/t/extras.zip",
            "/t/half/half.part2.rar",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        let mut found = archives(&files);
        found.sort_by(|a, b| a.lead.cmp(&b.lead));
        let leads: Vec<&str> = found.iter().map(|a| a.lead.to_str().unwrap()).collect();
        assert_eq!(
            leads,
            ["/t/Old/old.rar", "/t/Show/show.part1.rar", "/t/extras.zip"],
            "a set without its first volume is skipped"
        );
        assert_eq!(found[0].volumes.len(), 2);
        assert_eq!(found[1].volumes.len(), 2);
        assert_eq!(found[1].stem, "show");
        assert_eq!(found[2].stem, "extras");
    }
}

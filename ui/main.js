const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const val = (id) => $(id).value.trim();
const num = (id) => Math.max(0, parseInt($(id).value, 10) || 0);

let torrents = [];
let settingsCache = null;
let selectedId = null;
let selectedIds = new Set(); // every selected row; selectedId is the one the detail pane shows
let anchorId = null;        // where a shift-click range starts
let statusFilter = "all";
let catFilter = "";     // "" = all; "\u0000none" = uncategorized
let tagFilter = "";
let sort = { col: "name", dir: 1 };
let detailTab = "general";
let contentFor = null;  // selection id whose Content tab is loaded

// ---- helpers -------------------------------------------------------------
function showError(m) {
  const e = $("error");
  e.textContent = String(m); e.hidden = false; e.classList.remove("info");
  clearTimeout(showError._t); showError._t = setTimeout(() => (e.hidden = true), 6000);
}
function showNotice(m) {
  const e = $("error");
  e.textContent = String(m); e.hidden = false; e.classList.add("info");
  clearTimeout(showError._t); showError._t = setTimeout(() => { e.hidden = true; e.classList.remove("info"); }, 7000);
}
function bytes(n) {
  if (n == null || isNaN(n)) return "—";
  n = Number(n); const u = ["B", "KB", "MB", "GB", "TB"]; let i = 0;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return `${n.toFixed(i ? 1 : 0)} ${u[i]}`;
}
function speedBps(s) {
  if (typeof s === "number") return s;
  if (s && typeof s === "object") {
    if (typeof s.bytes_per_second === "number") return s.bytes_per_second;
    if (typeof s.mbps === "number") return s.mbps * 1024 * 1024;
  }
  return 0;
}
function etaText(t) {
  const tr = t?.stats?.live?.time_remaining;
  if (!tr) return "";
  if (typeof tr === "string") return tr;
  if (typeof tr.human_readable === "string") return tr.human_readable;
  return "";
}
function classify(t) {
  const st = t.stats || {};
  if (t.checking) return "checking";
  if (t.paused) return "paused";
  if (st.error) return "error";
  if (st.finished) return st.live ? "seeding" : "completed";
  if (st.live) return "downloading";
  const s = st.state;
  if (typeof s === "object" && s && "Initializing" in s) return "initializing";
  if (typeof s === "string") return s.toLowerCase();
  return "idle";
}
const LABEL = { downloading: "Downloading", seeding: "Seeding", completed: "Completed", paused: "Paused", error: "Errored", stalled: "Stalled", checking: "Checking", initializing: "Initializing", idle: "Idle" };
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const toHHMM = (m) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const fromHHMM = (s) => { const [h, m] = (s || "0:0").split(":").map(Number); return (h || 0) * 60 + (m || 0); };

// Rounded down, so that 100% only shows once nothing is missing.
const pctText = (m) => `${(Math.floor(m.pct * 10 + 1e-9) / 10).toFixed(1)}%`;

// "Stalled": incomplete, not paused, and no data coming in. It starts when no peer is
// left, or after a minute without data from the connected ones, and only ends when data
// arrives: peers that come and go with nothing to give don't switch the status.
const STALL_AFTER_MS = 60_000;
const flow = new Map(); // info hash -> { done, since, stalled }
function isStalled(hash, done, dl, peers, now = Date.now()) {
  const f = flow.get(hash);
  if (!f || dl > 0 || done !== f.done) {
    const stalled = dl === 0 && peers === 0;
    flow.set(hash, { done, since: now, stalled });
    return stalled;
  }
  f.stalled ||= peers === 0 || now - f.since >= STALL_AFTER_MS;
  return f.stalled;
}

// Each refresh brings new objects, so a result lasts exactly one refresh.
const metricsCache = new WeakMap();
function metrics(t) {
  let m = metricsCache.get(t);
  if (!m) { m = computeMetrics(t); metricsCache.set(t, m); }
  return m;
}
function computeMetrics(t) {
  const st = t.stats || {}, live = st.live || null, snap = live ? live.snapshot : null, ps = snap ? snap.peer_stats : null;
  const total = Number(st.total_bytes || 0), done = Number(st.progress_bytes || 0), up = Number(st.uploaded_bytes || 0);
  const dl = t.paused || !live ? 0 : speedBps(live.download_speed);
  const ul = t.paused || !live ? 0 : speedBps(live.upload_speed);
  const pct = total > 0 ? Math.min(100, (done / total) * 100) : st.finished ? 100 : 0;
  const peers = ps ? ps.live || 0 : 0, swarm = ps ? ps.seen || 0 : 0;
  const seeds = snap ? snap.connected_seeds || 0 : 0, leechers = Math.max(0, peers - seeds);
  const ratio = done > 0 ? up / done : up > 0 ? Infinity : 0;
  const etaSec = !t.paused && dl > 0 && total > done ? (total - done) / dl : st.finished ? -1 : Infinity;
  let kind = classify(t);
  // Flagged like hard errors, as missing or damaged data often shows this way.
  if (kind === "downloading" || kind === "idle") {
    if (isStalled(t.info_hash, done, dl, peers)) kind = "stalled";
  } else flow.delete(t.info_hash);
  // Files deleted or moved since: resuming downloads them again, or finds them if put back.
  const label = /^file missing from disk/.test(st.error || "") ? "Missing files" : LABEL[kind] || kind;
  return { st, live, snap, ps, label, total, done, up, dl, ul, pct, peers, swarm, seeds, leechers, ratio, etaSec, kind };
}

// ---- add / options -------------------------------------------------------
function addOpts() {
  return { category: val("o-category"), savePath: val("o-savepath") || null, paused: $("o-paused").checked, downKbps: num("o-down"), upKbps: num("o-up") };
}
$("add-form").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const source = $("magnet").value.trim(); if (!source) return;
  try { await invoke("add_torrent", { source, opts: addOpts() }); $("magnet").value = ""; await refresh(); }
  catch (e) { showError(e); }
});
$("file").addEventListener("change", async () => {
  const f = $("file").files[0]; if (!f) return;
  try { const buf = new Uint8Array(await f.arrayBuffer()); await invoke("add_torrent_bytes", { bytes: Array.from(buf), opts: addOpts() }); await refresh(); }
  catch (e) { showError(e); } finally { $("file").value = ""; }
});
async function browseInto(input) { try { const p = await invoke("pick_folder"); if (p) input.value = p; } catch (e) { showError(e); } }
document.addEventListener("click", (e) => {
  const b = e.target.closest("button.browse[data-target]");
  if (b) { const i = $(b.dataset.target); if (i) browseInto(i); }
});

// ---- sidebar -------------------------------------------------------------
const STATUSES = [
  ["all", "All"], ["downloading", "Downloading"], ["seeding", "Seeding"],
  ["completed", "Completed"], ["paused", "Paused"], ["active", "Active"],
  ["inactive", "Inactive"], ["stalled", "Stalled"], ["errored", "Errored"],
];
function matchStatus(t, f) {
  const m = metrics(t), k = m.kind;
  switch (f) {
    case "all": return true;
    case "downloading": return k === "downloading" || k === "initializing" || k === "checking";
    case "seeding": return k === "seeding";
    case "completed": return k === "completed" || k === "seeding";
    case "paused": return k === "paused";
    case "active": return !t.paused && (m.dl > 0 || m.ul > 0);
    case "inactive": return t.paused || (m.dl === 0 && m.ul === 0);
    case "stalled": return k === "stalled";
    case "errored": return k === "error";
    default: return true;
  }
}
function renderSidebar() {
  setHtml($("status-filters"), STATUSES.map(([k, label]) => {
    const n = torrents.filter((t) => matchStatus(t, k)).length;
    return `<li data-status="${k}" tabindex="0" class="${statusFilter === k ? "active" : ""}"><span>${label}</span><span class="cnt">${n}</span></li>`;
  }).join(""));

  const cats = {};
  for (const t of torrents) { const c = t.category || ""; cats[c] = (cats[c] || 0) + 1; }
  const catKeys = Object.keys(cats).filter((c) => c).sort();
  let catHtml = `<li data-cat="" class="${catFilter === "" ? "active" : ""}"><span>All</span><span class="cnt">${torrents.length}</span></li>`;
  if (cats[""]) catHtml += `<li data-cat="\u0000none" class="${catFilter === "\u0000none" ? "active" : ""}"><span>Uncategorized</span><span class="cnt">${cats[""]}</span></li>`;
  catHtml += catKeys.map((c) => `<li data-cat="${esc(c)}" class="${catFilter === c ? "active" : ""}"><span>${esc(c)}</span><span class="cnt">${cats[c]}</span></li>`).join("");
  setHtml($("cat-filters"), catHtml);

  const tags = {};
  for (const t of torrents) for (const tg of t.tags || []) tags[tg] = (tags[tg] || 0) + 1;
  const tagKeys = Object.keys(tags).sort();
  let tagHtml = `<li data-tag="" class="${tagFilter === "" ? "active" : ""}"><span>All</span><span class="cnt">${torrents.length}</span></li>`;
  tagHtml += tagKeys.length ? tagKeys.map((tg) => `<li data-tag="${esc(tg)}" class="${tagFilter === tg ? "active" : ""}"><span>${esc(tg)}</span><span class="cnt">${tags[tg]}</span></li>`).join("")
    : `<li class="empty-hint">no tags</li>`;
  setHtml($("tag-filters"), tagHtml);
}
$("status-filters").addEventListener("click", (e) => { const li = e.target.closest("li[data-status]"); if (li) { statusFilter = li.dataset.status; refresh(); } });
$("cat-filters").addEventListener("click", (e) => { const li = e.target.closest("li[data-cat]"); if (li) { catFilter = li.dataset.cat; refresh(); } });
$("tag-filters").addEventListener("click", (e) => { const li = e.target.closest("li[data-tag]"); if (li) { tagFilter = li.dataset.tag; refresh(); } });

// ---- table ---------------------------------------------------------------
const search = searchField($("search"), () => refresh());
function visibleTorrents() {
  return torrents.filter((t) =>
    matchStatus(t, statusFilter) &&
    search.matches(t.name, t.category, t.tags || []) &&
    (catFilter === "" || (catFilter === "\u0000none" ? !t.category : t.category === catFilter)) &&
    (tagFilter === "" || (t.tags || []).includes(tagFilter))
  );
}
function sortVal(t, col) {
  const m = metrics(t);
  switch (col) {
    case "name": return (t.name || "").toLowerCase();
    case "size": return m.total;
    case "progress": return m.pct;
    case "status": return m.kind;
    case "seeds": return t.tracker_seeds ?? m.seeds;
    case "peers": return t.tracker_peers ?? m.leechers;
    case "down": return m.dl;
    case "up": return m.ul;
    case "eta": return m.etaSec;
    case "ratio": return m.ratio === Infinity ? 1e18 : m.ratio;
    default: return 0;
  }
}
// "connected (in the swarm)", as in qBittorrent; the total comes from trackers.
const swarmCell = (connected, total) => (total == null ? `${connected}` : `${connected} (${total})`);
function renderTable() {
  const rows = visibleTorrents().sort((a, b) => {
    const x = sortVal(a, sort.col), y = sortVal(b, sort.col);
    if (x < y) return -1 * sort.dir; if (x > y) return 1 * sort.dir; return 0;
  });
  // Actions apply to what the user can see: rows a filter hides leave the selection.
  const shown = new Set(rows.map((t) => t.id));
  for (const id of selectedIds) if (!shown.has(id)) selectedIds.delete(id);
  if (selectedId != null && !selectedIds.has(selectedId)) selectedId = [...selectedIds].pop() ?? null;
  patchRows($("tbody"), rows.map((t) => {
    const m = metrics(t);
    const dl = m.dl > 0 ? `${bytes(m.dl)}/s` : "", ul = m.ul > 0 ? `${bytes(m.ul)}/s` : "";
    const eta = t.paused ? "" : etaText(t);
    const ratio = m.ratio === Infinity ? "∞" : m.ratio.toFixed(2);
    const cat = t.category ? `<span class="cat-tag">${esc(t.category)}</span>` : "";
    const cls = selectedIds.has(t.id) ? `s-${m.kind} selected` : `s-${m.kind}`;
    return { id: t.id, cls, html: `
      <td class="col-name" title="${esc(t.name)}">${esc(t.name)}${cat}</td>
      <td class="num">${bytes(m.total)}</td>
      <td><span class="pbar"><span style="width:${m.pct}%"></span><em>${pctText(m)}</em></span></td>
      <td><span class="st"${m.st.error ? ` title="${esc(m.st.error)}"` : ""}>${m.label}</span></td>
      <td class="num">${swarmCell(m.seeds, t.tracker_seeds)}</td>
      <td class="num">${swarmCell(m.leechers, t.tracker_peers)}</td>
      <td class="num">${dl}</td>
      <td class="num">${ul}</td>
      <td class="num">${eta}</td>
      <td class="num">${ratio}</td>` };
  }));
  $("empty").style.display = torrents.length ? "none" : "flex";
  $("no-match").hidden = !(torrents.length && !rows.length && search.active());
  const n = rows.length;
  setText($("count"), `${n} torrent${n === 1 ? "" : "s"}${torrents.length !== n ? ` / ${torrents.length}` : ""}`);
  $("clear-completed").disabled = !completedIds().length;
  $("clear-errored").disabled = !erroredIds().length;

  // sort indicators
  document.querySelectorAll("thead th[data-sort]").forEach((th) => {
    th.classList.toggle("sorted", th.dataset.sort === sort.col);
    th.classList.toggle("asc", th.dataset.sort === sort.col && sort.dir === 1);
  });
}
$("tbody").addEventListener("click", (e) => { const tr = e.target.closest("tr[data-id]"); if (tr) pickRow(Number(tr.dataset.id), e); });
$("tbody").addEventListener("dblclick", async (e) => {
  const tr = e.target.closest("tr[data-id]"); if (!tr) return;
  const t = torrents.find((x) => x.id === Number(tr.dataset.id));
  if (t?.output_folder) { try { await invoke("reveal_path", { path: t.output_folder }); } catch (err) { showError(err); } }
});
document.querySelectorAll("thead th[data-sort]").forEach((th) => {
  th.addEventListener("click", () => {
    const c = th.dataset.sort;
    if (sort.col === c) sort.dir *= -1; else { sort.col = c; sort.dir = 1; }
    renderTable();
  });
});

// ---- fixed + resizable columns -------------------------------------------
resizableColumns({
  storageKey: "kdownloader-colw",
  defaults: { size: 80, progress: 150, status: 130, seeds: 84, peers: 84, down: 92, up: 92, eta: 80, ratio: 72 },
  table: document.querySelector("#view-torrent .ttable"),
  headers: document.querySelectorAll("#view-torrent thead th[data-sort]"),
  headerKey: (th) => th.dataset.sort,
  column: (key) => document.querySelector(`col[data-col="${key}"]`),
  minName: 240,
});

// ---- toolbar actions -----------------------------------------------------
// An errored torrent resumes (fetching what's missing) but can't be paused.
const canResume = (t) => t.paused || !!metrics(t).st.error;
const canPause = (t) => !t.paused && !metrics(t).st.error;
const pickedIds = (test, ids = [...selectedIds]) => torrents.filter((t) => ids.includes(t.id) && test(t)).map((t) => t.id);
function syncToolbar() {
  const picked = torrents.filter((x) => selectedIds.has(x.id));
  $("tb-resume").disabled = !picked.some(canResume);
  $("tb-pause").disabled = !picked.some(canPause);
  $("tb-remove").disabled = !picked.length;
}
async function forSelected(command, ids = [...selectedIds]) {
  try { await Promise.all(ids.map((id) => invoke(command, { id }))); await refresh(); } catch (e) { showError(e); }
}
$("tb-resume").addEventListener("click", () => forSelected("resume_torrent", pickedIds(canResume)));
$("tb-pause").addEventListener("click", () => forSelected("pause_torrent", pickedIds(canPause)));

let rmTarget = null;
function openRemoveModal(ids = [...selectedIds]) {
  const picked = torrents.filter((x) => ids.includes(x.id)); if (!picked.length) return;
  const saved = rememberedRemoval();
  if (saved) { removeNow(picked.map((t) => t.id), saved === "trash"); return; }
  setTimeout(() => $("rm-cancel").focus());
  rmTarget = picked.map((t) => t.id);
  $("rm-name").textContent = picked.length === 1 ? picked[0].name || `torrent ${picked[0].id}` : `${picked.length} torrents selected`;
  $("rm-modal").hidden = false;
}
async function removeNow(ids, del) {
  try {
    await Promise.all(ids.map((id) => invoke("remove_torrent", { id, deleteFiles: del })));
    for (const id of ids) selectedIds.delete(id);
    if (!selectedIds.size) { selectedId = null; loadTab(); }
    await refresh();
  } catch (e) { showError(e); }
}
$("tb-remove").addEventListener("click", () => openRemoveModal());
// Like "Clear completed" in Direct Download: the torrents go, their files stay.
// Every finished torrent counts, whether it's seeding or paused.
const completedIds = () => torrents.filter((t) => t.stats?.finished && !t.stats.error).map((t) => t.id);
$("clear-completed").addEventListener("click", () => removeNow(completedIds(), false));
const erroredIds = () => torrents.filter((t) => metrics(t).kind === "error").map((t) => t.id);
$("clear-errored").addEventListener("click", () => removeNow(erroredIds(), false));
// The menu entry already says what happens, so only a first-time user is asked.
function confirmTrash(ids) {
  if (rememberedRemoval()) removeNow(ids, true);
  else openRemoveModal(ids);
}
async function doRemove(del) {
  $("rm-modal").hidden = true; if (rmTarget == null) return;
  if ($("rm-remember").checked) setRememberedRemoval(del ? "trash" : "keep");
  $("rm-remember").checked = false;
  const ids = rmTarget; rmTarget = null;
  await removeNow(ids, del);
}
$("rm-cancel").addEventListener("click", () => ($("rm-modal").hidden = true));
$("rm-keep").addEventListener("click", () => doRemove(false));
$("rm-del").addEventListener("click", () => doRemove(true));

// ---- right-click context menu -------------------------------------------
$("tbody").addEventListener("scroll", () => hideCtx(true), true);

$("tbody").addEventListener("contextmenu", (e) => {
  const tr = e.target.closest("tr[data-id]"); if (!tr) return;
  e.preventDefault();
  const id = Number(tr.dataset.id);
  if (!selectedIds.has(id)) selectTorrent(id);
  const t = torrents.find((x) => x.id === id); if (!t) return;
  const ids = [...selectedIds];
  const items = ids.length > 1 ? [
    { key: "⌘/", label: `▶ Resume ${ids.length} torrents`, act: () => forSelected("resume_torrent", pickedIds(canResume, ids)) },
    { key: "⌘.", label: `⏸ Pause ${ids.length} torrents`, act: () => forSelected("pause_torrent", pickedIds(canPause, ids)) },
    { label: `📡 Force re-announce ${ids.length} torrents`, act: () => forSelected("reannounce", ids) },
    { label: `🔍 Force re-check ${ids.length} torrents`, act: () => forSelected("recheck_torrent", ids) },
    { key: "⇧⌘L", label: `⚡ Speed limits for ${ids.length} torrents…`, act: () => openTorrentLimits(ids) },
    { sep: true },
    { key: "⌫", label: `✕ Remove ${ids.length} torrents (keep files)`, act: () => removeNow(ids, false) },
    { key: "⌥⌘⌫", label: `🗑 Remove ${ids.length} torrents + move files to Trash`, danger: true, act: () => confirmTrash(ids) },
  ] : [
    t.paused || metrics(t).st.error
      ? { key: "⌘/", label: metrics(t).st.error ? "▶ Resume (downloads what's missing)" : "▶ Resume", act: () => invoke("resume_torrent", { id }).then(refresh).catch(showError) }
      : { key: "⌘.", label: "⏸ Pause", act: () => invoke("pause_torrent", { id }).then(refresh).catch(showError) },
    { label: "📡 Force re-announce (reconnect peers)", act: () => invoke("reannounce", { id }).then(refresh).catch(showError) },
    { label: "🔍 Force re-check (downloads what's missing)", act: () => invoke("recheck_torrent", { id }).then(refresh).catch(showError) },
    { key: "⇧⌘L", label: `⚡ Speed limits…${t.down_kbps || t.up_kbps ? ` (${limitText(t)})` : ""}`, act: () => openTorrentLimits([id]) },
    { key: "⌘R", label: "📂 Open destination folder", act: () => t.output_folder && invoke("reveal_path", { path: t.output_folder }).catch(showError) },
    { key: "⌘I", label: "ⓘ Details / category…", act: () => { selectTorrent(id); showDetails(true); } },
    ...archiveEntry(t),
    { sep: true },
    { label: "📋 Copy info hash", act: () => { try { navigator.clipboard.writeText(t.info_hash || ""); } catch (_) {} } },
    { sep: true },
    { key: "⌫", label: "✕ Remove (keep files)", act: () => removeNow([id], false) },
    { key: "⌥⌘⌫", label: "🗑 Remove + move files to Trash", danger: true, act: () => confirmTrash([id]) },
  ];
  showContextMenu(e, items);
});

// Only a torrent with archives still to download gets the entry, and only
// while Settings doesn't already delete every torrent's archives.
function archiveEntry(t) {
  const s = settingsCache || {};
  if (!t.has_archives || t.stats?.finished || (s.torrent_extract && s.torrent_delete_archive)) return [];
  const on = !!t.delete_archive;
  return [{
    label: on ? "✓ Delete archive after extraction" : "🗜 Delete archive after extraction",
    act: () => invoke("set_delete_archive", { id: t.id, on: !on }).then(() => {
      if (!on) showNotice("When it finishes, this torrent's archives will be extracted, then deleted: it will stop seeding them.");
      refresh();
    }).catch(showError),
  }];
}

// ---- per-torrent speed limits -------------------------------------------
const limitText = (t) => [t.down_kbps && `↓ ${t.down_kbps}`, t.up_kbps && `↑ ${t.up_kbps}`].filter(Boolean).join(" ") + " KiB/s";
let tlTarget = null;
function openTorrentLimits(ids) {
  const picked = torrents.filter((t) => ids.includes(t.id)); if (!picked.length) return;
  tlTarget = picked.map((t) => t.id);
  // Several torrents show their shared values, or nothing when they differ.
  const same = (key) => (picked.every((t) => t[key] === picked[0][key]) ? picked[0][key] || "" : "");
  $("tl-name").textContent = picked.length === 1 ? picked[0].name : `${picked.length} torrents`;
  $("tl-down").value = same("down_kbps"); $("tl-up").value = same("up_kbps");
  $("tl-modal").hidden = false;
  setTimeout(() => $("tl-down").focus());
}
async function applyTorrentLimits() {
  const ids = tlTarget; tlTarget = null; $("tl-modal").hidden = true;
  if (!ids) return;
  const downKbps = num("tl-down"), upKbps = num("tl-up");
  try { await Promise.all(ids.map((id) => invoke("set_torrent_limits", { id, downKbps, upKbps }))); await refresh(); } catch (e) { showError(e); }
}
$("tl-ok").addEventListener("click", applyTorrentLimits);
$("tl-cancel").addEventListener("click", () => { $("tl-modal").hidden = true; tlTarget = null; });
$("tl-modal").addEventListener("keydown", (e) => {
  if (e.key === "Enter") { e.preventDefault(); applyTorrentLimits(); }
  else if (e.key === "Escape") { e.preventDefault(); $("tl-modal").hidden = true; tlTarget = null; }
});

// ---- keyboard ------------------------------------------------------------
function rowOrder() { return [...document.querySelectorAll("#tbody tr[data-id]")].map((tr) => Number(tr.dataset.id)); }

document.addEventListener("keydown", (e) => {
  // Remove dialog open: Esc cancels, Enter removes (⇧/⌘ also deletes files).
  if (!$("rm-modal").hidden) {
    if (e.key === "Escape") { e.preventDefault(); $("rm-modal").hidden = true; rmTarget = null; }
    else if (e.key === "Enter") { e.preventDefault(); doRemove(e.shiftKey || e.metaKey || e.ctrlKey); }
    return;
  }
  const tag = (e.target.tagName || "").toLowerCase();
  if (tag === "input" || tag === "textarea" || e.target.isContentEditable) return;
  if (!$("modal").hidden) { if (e.key === "Escape") $("modal").hidden = true; return; } // settings open
  if ($("view-torrent").hidden) return; // keys belong to the visible tab

  const target = listTarget(e, rowOrder(), selectedId);
  if (target !== undefined) {
    e.preventDefault();
    if (e.shiftKey) selectRows(rangeTo(rowOrder(), anchorId, target), target);
    else selectTorrent(target);
    document.querySelector(`#tbody tr[data-id="${target}"]`)?.scrollIntoView({ block: "nearest" });
  } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "a") {
    e.preventDefault();
    selectRows(rowOrder());
  } else if (e.key === "Delete" || e.key === "Backspace") {
    if (!selectedIds.size) return;
    e.preventDefault();
    if (e.altKey && (e.metaKey || e.ctrlKey)) confirmTrash([...selectedIds]);
    else openRemoveModal();
  } else if (e.key === " ") {
    e.preventDefault();
    toggleSelected();
  } else if (e.key === "Enter") {
    if (!selectedIds.size) return;
    e.preventDefault();
    revealSelected();
  } else if (e.key === "Escape") {
    // One step back at a time: the menu, then the details, then the selection.
    if (!contextMenu.hidden) hideCtx(true);
    else if (!$("detail").hidden) showDetails(false);
    else selectRows([]);
  }
});

// Space pauses the selection when any of it runs, and resumes it otherwise.
function toggleSelected() {
  const pausable = pickedIds(canPause);
  if (pausable.length) forSelected("pause_torrent", pausable);
  else forSelected("resume_torrent", pickedIds(canResume));
}
function revealSelected() {
  const t = torrents.find((x) => x.id === selectedId) || torrents.find((x) => selectedIds.has(x.id));
  if (t?.output_folder) invoke("reveal_path", { path: t.output_folder }).catch(showError);
}
async function openTorrentFiles() {
  try {
    const files = await invoke("pick_torrent_files");
    if (!files.length) return;
    $("app-tab-torrent").click();
    for (const bytes of files) await invoke("add_torrent_bytes", { bytes, opts: addOpts() });
    await refresh();
  } catch (e) { showError(e); }
}
onMenu("torrent", {
  resume: () => forSelected("resume_torrent", pickedIds(canResume)),
  pause: () => forSelected("pause_torrent", pickedIds(canPause)),
  "resume-all": () => forSelected("resume_torrent", torrents.filter((t) => t.paused && !metrics(t).st.error).map((t) => t.id)),
  "pause-all": () => forSelected("pause_torrent", torrents.filter(canPause).map((t) => t.id)),
  reveal: revealSelected,
  limits: () => openTorrentLimits([...selectedIds]),
  reannounce: () => forSelected("reannounce", [...selectedIds]),
  recheck: () => forSelected("recheck_torrent", [...selectedIds]),
  details: () => showDetails($("detail").hidden),
  remove: () => openRemoveModal(),
  "remove-trash": () => selectedIds.size && confirmTrash([...selectedIds]),
});
onMenu("any", {
  "add-links": () => { $("app-tab-torrent").click(); $("magnet").focus(); },
  "open-torrent": openTorrentFiles,
  about: () => $("about-open").click(),
});
onMenu("bandwidth", { settings: () => $("settings-btn").click() });
onMenu("torrent", { settings: () => $("settings-btn").click(), find: () => search.focus() });

// ---- detail pane ---------------------------------------------------------
function paintSelection() {
  document.querySelectorAll("#tbody tr").forEach((tr) => tr.classList.toggle("selected", selectedIds.has(Number(tr.dataset.id))));
  syncToolbar();
}
function selectTorrent(id) {
  selectedId = id; anchorId = id; selectedIds = new Set([id]); contentFor = null;
  paintSelection(); loadTab();
}
function selectRows(ids, current = ids[ids.length - 1]) {
  selectedIds = new Set(ids); selectedId = current ?? null; contentFor = null;
  paintSelection();
  loadTab();
}
function pickRow(id, e) {
  const picked = nextSelection(selectedIds, rowOrder(), anchorId, id, e);
  if (!picked) { selectTorrent(id); return; }
  if (e.metaKey || e.ctrlKey) anchorId = id;
  selectRows(picked);
}
// The pane is the user's to open: clicking a row only selects it.
const DETAILS_KEY = "kdownloader-details-open";
function showDetails(open) {
  $("detail").hidden = !open;
  $("details-toggle").setAttribute("aria-pressed", String(open));
  try { localStorage.setItem(DETAILS_KEY, open ? "1" : ""); } catch (e) {}
  contentFor = null;
  loadTab();
}
$("detail-close").addEventListener("click", () => showDetails(false));
$("details-toggle").addEventListener("click", () => showDetails($("detail").hidden));
try { showDetails(localStorage.getItem(DETAILS_KEY) === "1"); } catch (e) {}
document.querySelectorAll(".dtab").forEach((b) => b.addEventListener("click", () => {
  detailTab = b.dataset.tab; contentFor = null;
  document.querySelectorAll(".dtab").forEach((x) => x.classList.toggle("active", x === b));
  loadTab();
}));
function curTorrent() { return torrents.find((t) => t.id === selectedId) || null; }

function loadTab() {
  if ($("detail").hidden) return;
  if (selectedId == null) { $("detail-body").innerHTML = '<p class="muted">Select a torrent to see its details.</p>'; return; }
  if (detailTab === "general") renderGeneral();
  else if (detailTab === "trackers") fetchTrackers();
  else if (detailTab === "peers") fetchPeers();
  else if (detailTab === "content") fetchContent();
}
function renderGeneral() {
  const t = curTorrent(); if (!t) return;
  const m = metrics(t);
  const ratio = m.ratio === Infinity ? "∞" : m.ratio.toFixed(3);
  const pieces = m.snap ? m.snap.downloaded_and_checked_pieces : 0;
  patchList($("detail-body"), `<dl class="kv">
    <dt>Name</dt><dd>${esc(t.name)}</dd>
    <dt>Status</dt><dd>${m.label}</dd>
    ${m.st.error ? `<dt>Error</dt><dd class="err-text">${esc(m.st.error)}</dd>` : ""}
    <dt>Size</dt><dd>${bytes(m.done)} / ${bytes(m.total)} (${pctText(m)})</dd>
    ${m.total > m.done ? `<dt>Missing</dt><dd>${bytes(m.total - m.done)}</dd>` : ""}
    <dt>Download / Upload</dt><dd>↓ ${m.dl > 0 ? bytes(m.dl) + "/s" : "—"} · ↑ ${m.ul > 0 ? bytes(m.ul) + "/s" : "—"}</dd>
    <dt>Downloaded / Uploaded</dt><dd>${bytes(m.done)} / ${bytes(m.up)}</dd>
    <dt>Ratio</dt><dd>${ratio}</dd>
    <dt>Peers / Swarm</dt><dd>${m.peers} connected · ${m.swarm} seen</dd>
    <dt>Pieces done</dt><dd>${pieces}</dd>
    <dt>ETA</dt><dd>${etaText(t) || "—"}</dd>
    <dt>Category</dt><dd>${esc(t.category) || "—"}</dd>
    <dt>Tags</dt><dd>${(t.tags || []).map(esc).join(", ") || "—"}</dd>
    <dt>Save path</dt><dd>${esc(t.output_folder)}</dd>
    <dt>Own limits</dt><dd>${t.down_kbps || t.up_kbps ? limitText(t) : "none"}</dd>
    <dt>Info hash</dt><dd>${esc(t.info_hash)}</dd>
  </dl>`);
}
async function fetchTrackers() {
  const id = selectedId; $("detail-body").innerHTML = '<p class="muted">Loading…</p>';
  try {
    const tr = await invoke("list_trackers", { id });
    if (selectedId !== id || detailTab !== "trackers") return;
    $("detail-body").innerHTML = tr.length
      ? `<table class="dtable"><thead><tr><th>Tracker URL</th></tr></thead><tbody>${tr.map((u) => `<tr><td>${esc(u)}</td></tr>`).join("")}</tbody></table>`
      : '<p class="muted">No trackers (DHT / magnet-only, or none announced).</p>';
  } catch (e) { showError(e); }
}
async function fetchPeers() {
  const id = selectedId;
  try {
    const peers = await invoke("list_peers", { id });
    if (selectedId !== id || detailTab !== "peers") return;
    $("detail-body").innerHTML = peers.length
      ? `<table class="dtable"><thead><tr><th>Address</th><th>Client</th><th>Conn</th><th>State</th><th class="num">↓ total</th><th class="num">↑ total</th></tr></thead><tbody>${peers.map((p) =>
          `<tr><td title="${esc(p.place || "")}">${flagHtml(p.code)}${esc(p.addr)}</td><td>${esc(p.client || "—")}</td><td>${esc(p.kind || "—")}</td><td>${esc(p.state || "")}</td><td class="num">${bytes(p.down)}</td><td class="num">${bytes(p.up)}</td></tr>`).join("")}</tbody></table>`
      : '<p class="muted">No connected peers.</p>';
  } catch (e) { showError(e); }
}
async function fetchContent() {
  const id = selectedId;
  if (contentFor === id) return; // already loaded for this torrent; don't clobber edits
  contentFor = id;
  $("detail-body").innerHTML = '<p class="muted">Loading…</p>';
  const t = curTorrent();
  let files = [];
  try { files = await invoke("list_files", { id }); } catch (e) { showError(e); }
  if (selectedId !== id || detailTab !== "content") return;
  const body = $("detail-body"); body.innerHTML = "";
  const meta = document.createElement("div");
  meta.className = "detail-row";
  meta.innerHTML = `<input type="text" class="d-cat" placeholder="category" value="${esc(t?.category || "")}" />
    <input type="text" class="d-tags" placeholder="tags (comma-separated)" value="${esc((t?.tags || []).join(", "))}" />
    <button class="ghost d-save">Save</button>`;
  body.appendChild(meta);
  meta.querySelector(".d-save").addEventListener("click", async () => {
    try {
      await invoke("set_category", { id, category: meta.querySelector(".d-cat").value.trim() });
      await invoke("set_tags", { id, tags: meta.querySelector(".d-tags").value.split(",").map((s) => s.trim()).filter(Boolean) });
      await refresh();
    } catch (e) { showError(e); }
  });
  if (!files.length) { const p = document.createElement("p"); p.className = "muted"; p.textContent = "File list not available yet (metadata resolving)."; body.appendChild(p); return; }
  const list = document.createElement("div"); list.className = "files-list";
  list.innerHTML = files.map((f) => `<label class="file-item"><input type="checkbox" data-idx="${f.index}" ${f.selected ? "checked" : ""} /><span class="fname" title="${esc(f.name)}">${esc(f.name)}</span><span class="fsize">${bytes(f.len)}</span></label>`).join("");
  body.appendChild(list);
  const bar = document.createElement("div"); bar.className = "detail-row";
  bar.innerHTML = `<button class="ghost f-all">Select all</button><button class="ghost f-none">None</button><button class="primary f-apply">Apply selection</button>`;
  body.appendChild(bar);
  const boxes = () => [...list.querySelectorAll('input[type="checkbox"]')];
  bar.querySelector(".f-all").addEventListener("click", () => boxes().forEach((b) => (b.checked = true)));
  bar.querySelector(".f-none").addEventListener("click", () => boxes().forEach((b) => (b.checked = false)));
  bar.querySelector(".f-apply").addEventListener("click", async () => {
    try { await invoke("set_files", { id, indices: boxes().filter((b) => b.checked).map((b) => Number(b.dataset.idx)) }); }
    catch (e) { showError(e); }
  });
}

// ---- settings (unchanged logic) -----------------------------------------
function feedRow(feed = { url: "", category: "", save_path: "", rules: [] }) {
  const el = document.createElement("div"); el.className = "feed";
  el.innerHTML = `<div class="feed-head"><input type="text" class="f-url" placeholder="Feed URL (RSS)" value="${esc(feed.url)}" /><button class="ghost f-del" title="Remove feed">✕</button></div>
    <div class="grid2"><input type="text" class="f-cat" placeholder="category" value="${esc(feed.category)}" /><span class="withbtn"><input type="text" class="f-save" placeholder="save path (optional)" value="${esc(feed.save_path || "")}" /><button type="button" class="ghost f-browse">Browse…</button></span></div>
    <textarea class="f-rules" placeholder="title regex rules, one per line (empty = all)">${esc((feed.rules || []).join("\n"))}</textarea>`;
  el.querySelector(".f-del").addEventListener("click", () => el.remove());
  el.querySelector(".f-browse").addEventListener("click", () => browseInto(el.querySelector(".f-save")));
  return el;
}
async function syncDefaultButton() {
  const isDefault = await invoke("is_default_handler").catch(() => false);
  $("make-default").disabled = isDefault;
  $("make-default").textContent = isDefault ? "KDownloader opens magnet links and .torrent files" : "Open magnet links and .torrent files with KDownloader";
}
$("make-default").addEventListener("click", () => invoke("make_default_handler").then(syncDefaultButton).catch(showError));

// One Settings window for both tabs; each tab's ⚙ opens it on its own page.
function showSettingsTab(tab) {
  for (const b of document.querySelectorAll("[data-settings-tab]")) {
    const on = b.dataset.settingsTab === tab;
    b.classList.toggle("active", on); b.setAttribute("aria-selected", on);
  }
  $("settings-torrent").hidden = tab !== "torrent";
  $("settings-direct").hidden = tab !== "direct";
  $("settings-torrent").scrollTop = 0; $("settings-direct").scrollTop = 0;
}
for (const b of document.querySelectorAll("[data-settings-tab]")) b.addEventListener("click", () => showSettingsTab(b.dataset.settingsTab));
function syncArchiveOptions() {
  $("s-delete").disabled = !$("s-extract").checked;
  $("s-delete-warn").classList.toggle("on", $("s-extract").checked && $("s-delete").checked);
}
$("s-extract").addEventListener("change", syncArchiveOptions);
$("s-delete").addEventListener("change", syncArchiveOptions);
async function openSettings(tab = "torrent") {
  const s = settingsCache || {};
  syncDefaultButton();
  $("s-downloaddir").value = s.download_dir || "";
  $("s-gdown").value = s.global_down_kbps ?? 0; $("s-gup").value = s.global_up_kbps ?? 0;
  $("s-sched").checked = !!s.scheduler_enabled; $("s-from").value = toHHMM(s.sched_from_min ?? 480); $("s-to").value = toHHMM(s.sched_to_min ?? 1080);
  $("s-adown").value = s.alt_down_kbps ?? 0; $("s-aup").value = s.alt_up_kbps ?? 0;
  $("s-watch").checked = !!s.watch_enabled; $("s-watchdir").value = s.watch_dir || ""; $("s-watchcat").value = s.watch_category || "";
  $("s-rss").checked = !!s.rss_enabled; $("s-rssint").value = s.rss_interval_min ?? 15;
  $("s-port").value = s.listen_port ?? 51413; $("s-upnp").checked = s.upnp_enabled ?? true; $("s-utp").checked = !!s.utp_enabled; $("s-bind").value = s.bind_device || "";
  $("s-proxy").value = s.proxy_url || ""; $("s-blocklist").value = s.blocklist_url || ""; $("s-peers").value = s.peer_limit || ""; $("s-trackers").value = s.extra_trackers || ""; $("s-encryption").value = s.encryption || "preferred";
  $("s-tray").checked = !!s.tray_icon; $("s-lang").value = s.language || "";
  $("s-extract").checked = !!s.torrent_extract; $("s-delete").checked = !!s.torrent_delete_archive; syncArchiveOptions();
  $("s-incomplete").checked = !!s.mark_incomplete;
  const fe = $("feeds"); fe.innerHTML = ""; (s.feeds || []).forEach((f) => fe.appendChild(feedRow(f)));
  showSettingsTab(tab);
  $("modal").hidden = false;
  await window.ddSettings?.fill();
}
window.openSettings = openSettings;
async function saveSettings() {
  const feeds = [...$("feeds").querySelectorAll(".feed")].map((el) => ({
    url: el.querySelector(".f-url").value.trim(), category: el.querySelector(".f-cat").value.trim(),
    save_path: el.querySelector(".f-save").value.trim() || null,
    rules: el.querySelector(".f-rules").value.split("\n").map((r) => r.trim()).filter(Boolean),
  })).filter((f) => f.url);
  const settings = {
    download_dir: val("s-downloaddir") || settingsCache?.download_dir || "",
    global_down_kbps: num("s-gdown"), global_up_kbps: num("s-gup"), alt_down_kbps: num("s-adown"), alt_up_kbps: num("s-aup"),
    scheduler_enabled: $("s-sched").checked, sched_from_min: fromHHMM($("s-from").value), sched_to_min: fromHHMM($("s-to").value),
    watch_enabled: $("s-watch").checked, watch_dir: val("s-watchdir"), watch_category: val("s-watchcat"),
    rss_enabled: $("s-rss").checked, rss_interval_min: Math.max(1, num("s-rssint")), feeds,
    listen_port: Math.min(65535, Math.max(1, num("s-port") || 51413)), upnp_enabled: $("s-upnp").checked, utp_enabled: $("s-utp").checked, bind_device: val("s-bind"),
    proxy_url: val("s-proxy"), blocklist_url: val("s-blocklist"), peer_limit: num("s-peers"), extra_trackers: $("s-trackers").value.trim(), encryption: $("s-encryption").value,
    torrent_extract: $("s-extract").checked, torrent_delete_archive: $("s-extract").checked && $("s-delete").checked,
    mark_incomplete: $("s-incomplete").checked, tray_icon: $("s-tray").checked, language: $("s-lang").value,
  };
  const networkKeys = ["listen_port", "upnp_enabled", "utp_enabled", "bind_device", "proxy_url", "blocklist_url", "peer_limit", "extra_trackers", "encryption"];
  const networkChanged = settingsCache && networkKeys.some((k) => settings[k] !== settingsCache[k]);
  const save = $("modal-save");
  const previous = settingsCache;
  try {
    save.disabled = true;
    // Reopening the session takes a few seconds: torrents pause and pick up again.
    if (networkChanged) showNotice("Applying the network settings…");
    const notices = await invoke("save_settings", { settings }); settingsCache = settings; updateLimitsBadge(); updateDirLabel();
    await window.ddSettings?.save();
    $("modal").hidden = true;
    // The window translates itself as it loads.
    if ((settings.language || "") !== (previous?.language || "")) { location.reload(); return; }
    if (notices?.length) showError(notices.join(" "));
    else if (networkChanged) showNotice("Network settings applied.");
  }
  catch (e) { showError(e); }
  finally { save.disabled = false; }
}
$("settings-btn").addEventListener("click", () => openSettings("torrent"));
$("limits-badge").addEventListener("click", () => { openSettings(); $("s-gdown").select(); });
$("modal-close").addEventListener("click", () => ($("modal").hidden = true));
$("modal-cancel").addEventListener("click", () => ($("modal").hidden = true));
$("modal-save").addEventListener("click", saveSettings);
$("add-feed").addEventListener("click", () => $("feeds").appendChild(feedRow()));

// ---- status bar ----------------------------------------------------------
function updateLimitsBadge() {
  const s = settingsCache; if (!s) { $("limits-badge").textContent = ""; return; }
  const f = (v) => (v > 0 ? v : "∞");
  $("limits-badge").textContent = `limit ↓${f(s.global_down_kbps)} ↑${f(s.global_up_kbps)} KiB/s${s.scheduler_enabled ? " ⏱" : ""}`;
}
function updateDirLabel() {
  const dir = settingsCache?.download_dir || "";
  const base = dir.split("/").filter(Boolean).pop() || dir;
  $("reveal").textContent = dir ? `📁 ${base}` : "Download folder";
  $("reveal").title = dir ? `Reveal ${dir} in Finder` : "Reveal in Finder";
}
$("reveal").addEventListener("click", async () => {
  try { const dir = settingsCache?.download_dir || (await invoke("download_dir")); await invoke("reveal_path", { path: dir }); }
  catch (e) { showError(e); }
});

// ---- poll loop -----------------------------------------------------------
let refreshing = false;
const hiddenTicks = { n: 0 };
document.addEventListener("visibilitychange", () => { if (!document.hidden) refresh(); });
async function refresh() {
  if (refreshing) return;
  refreshing = true;
  try { torrents = await invoke("list_torrents"); } catch (e) { showError(e); return; } finally { refreshing = false; }
  const hashes = new Set(torrents.map((t) => t.info_hash));
  for (const h of flow.keys()) if (!hashes.has(h)) flow.delete(h); // removed torrents
  // The Bandwidth tab reads `torrents`, so only the drawing is skipped when hidden.
  if ($("view-torrent").hidden) return;
  if (selectedId != null && !torrents.some((t) => t.id === selectedId)) { selectedId = null; loadTab(); }
  renderSidebar(); renderTable(); syncToolbar();
  let td = 0, tu = 0;
  for (const t of torrents) { const m = metrics(t); td += m.dl; tu += m.ul; }
  setText($("totals"), `↓ ${bytes(td)}/s\u00a0\u00a0↑ ${bytes(tu)}/s`);
  // live detail refresh
  if (!$("detail").hidden && selectedId != null) {
    if (detailTab === "general") renderGeneral();
    else if (detailTab === "peers") fetchPeers();
  }
}
window.addEventListener("kdownloader-tab", refresh);

// ---- about ---------------------------------------------------------------
$("about-logo").append(document.querySelector("#about-open .logo").cloneNode(true));
$("about-open").addEventListener("click", async () => {
  try { $("about-title").textContent = `KDownloader ${await window.__TAURI__.app.getVersion()}`; } catch (e) {}
  $("about-modal").hidden = false;
  $("about-close").focus();
});
$("about-close").addEventListener("click", () => ($("about-modal").hidden = true));
$("about-donate").addEventListener("click", () => invoke("open_donation_page").catch(showError));
document.addEventListener("keydown", (e) => { if (e.key === "Escape") $("about-modal").hidden = true; });

// Sidebar entries work from the keyboard, and icon buttons say what they do.
document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.matches?.("li[tabindex]")) e.target.click();
});
document.querySelectorAll("button[title]").forEach((b) => b.setAttribute("aria-label", b.title));
async function init() {
  try { settingsCache = await invoke("get_settings"); updateLimitsBadge(); updateDirLabel(); } catch (e) { showError(e); }
  await refresh();
  setInterval(() => idleTick(hiddenTicks) || refresh(), 1000);
}
init();

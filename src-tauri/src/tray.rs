//! The optional icon in the menu bar (the notification area on Windows and
//! Linux): current speeds, pause and resume everything, and the window. While
//! it's shown, closing the window keeps KDownloader running behind the icon.

use std::time::Duration;

use librqbit::ManagedTorrentState;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::{direct, Shared};

const ID: &str = "main";

pub fn is_on(app: &AppHandle) -> bool {
    app.tray_by_id(ID).is_some()
}

/// Shows or removes the icon.
pub fn apply(app: &AppHandle, on: bool) {
    if !on {
        let _ = app.remove_tray_by_id(ID);
        return;
    }
    if is_on(app) {
        return;
    }
    if let Err(e) = build(app) {
        tracing::warn!("tray icon: {e:#}");
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let tr = crate::i18n::tr;
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "tray-show", tr("Show KDownloader"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "tray-pause-all", tr("Pause All"), true, None::<&str>)?,
            &MenuItem::with_id(app, "tray-resume-all", tr("Resume All"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "tray-quit", tr("Quit KDownloader"), true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id(ID)
        .menu(&menu)
        .tooltip("KDownloader")
        // A left click shows the window on Windows and Linux; the menu stays on the right button.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-show" => show_window(app),
            "tray-pause-all" => pause_all(app, true),
            "tray-resume-all" => pause_all(app, false),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                if !cfg!(target_os = "macos") {
                    show_window(tray.app_handle());
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Pauses or resumes every torrent and every Direct Download.
fn pause_all(app: &AppHandle, pause: bool) {
    if let Some(engine) = app.try_state::<direct::engine::Engine>() {
        if pause {
            engine.pause_all();
        } else {
            engine.resume_all();
        }
    }
    let Some(shared) = app.try_state::<Shared>() else { return };
    let session = shared.session();
    tauri::async_runtime::spawn(async move {
        let handles = session.with_torrents(|it| it.map(|(_, h)| h.clone()).collect::<Vec<_>>());
        for handle in handles {
            let (live, paused) = handle.with_state(|s| {
                (matches!(s, ManagedTorrentState::Live(_)), matches!(s, ManagedTorrentState::Paused(_)))
            });
            let result = match (pause, live, paused) {
                (true, true, _) => session.pause(&handle).await,
                (false, _, true) => session.unpause(&handle).await,
                _ => Ok(()),
            };
            if let Err(e) = result {
                tracing::warn!("tray: {e:#}");
            }
        }
    });
}

/// Compact speed, e.g. "850 K", "1.2 M".
fn speed(bps: u64) -> String {
    let b = bps as f64;
    if b < 1024.0 * 1024.0 {
        format!("{:.0} K", b / 1024.0)
    } else {
        format!("{:.1} M", b / (1024.0 * 1024.0))
    }
}

/// Keeps the speeds on the icon up to date: next to it in the macOS menu bar,
/// in its tooltip elsewhere.
pub async fn speeds_loop(app: AppHandle, shared: Shared) {
    let mut last = String::new();
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let Some(tray) = app.tray_by_id(ID) else { continue };
        let snap = shared.session().stats_snapshot();
        let down = snap.download_speed.as_bytes() + direct::download_speed(&app);
        let up = snap.upload_speed.as_bytes();
        let text = if down == 0 && up == 0 { String::new() } else { format!("↓{} ↑{}", speed(down), speed(up)) };
        if text == last {
            continue;
        }
        last = text.clone();
        #[cfg(target_os = "macos")]
        let _ = tray.set_title(Some(text.as_str()).filter(|t| !t.is_empty()));
        let tooltip = if text.is_empty() { "KDownloader".to_string() } else { format!("KDownloader  {text}") };
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

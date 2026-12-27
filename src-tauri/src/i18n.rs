//! The app's language: English or French, from the setting or else the
//! system's. The window translates itself (ui/i18n.js); this side covers the
//! menus and the tray icon.

use std::sync::atomic::{AtomicBool, Ordering};

static FRENCH: AtomicBool = AtomicBool::new(false);

/// "fr", "en", or "" for the system's language.
pub fn set(setting: &str) {
    let lang = match setting {
        "fr" | "en" => setting.to_string(),
        _ => sys_locale::get_locale().unwrap_or_default(),
    };
    FRENCH.store(is_french(&lang), Ordering::Relaxed);
}

fn is_french(locale: &str) -> bool {
    locale.to_ascii_lowercase().starts_with("fr")
}

/// The language in use, for the window.
pub fn current() -> &'static str {
    if FRENCH.load(Ordering::Relaxed) {
        "fr"
    } else {
        "en"
    }
}

#[tauri::command]
pub fn ui_language() -> &'static str {
    current()
}

/// The text in the language in use.
pub fn tr(en: &str) -> String {
    let fr = FRENCH.load(Ordering::Relaxed).then(|| FR.iter().find(|(e, _)| *e == en)).flatten();
    fr.map_or(en, |(_, fr)| fr).to_string()
}

const FR: &[(&str, &str)] = &[
    // Menu bar
    ("About KDownloader", "À propos de KDownloader"),
    ("Check for Updates…", "Rechercher des mises à jour…"),
    ("Settings…", "Réglages…"),
    ("File", "Fichier"),
    ("Open Torrent File…", "Ouvrir un fichier torrent…"),
    ("Add Magnet or Links…", "Ajouter un magnet ou des liens…"),
    ("Edit", "Édition"),
    ("Search", "Rechercher"),
    ("Transfers", "Transferts"),
    ("Resume Selected", "Reprendre la sélection"),
    ("Pause Selected", "Suspendre la sélection"),
    ("Resume All", "Tout reprendre"),
    ("Pause All", "Tout suspendre"),
    ("Show in Finder", "Afficher dans le Finder"),
    ("Show in Folder", "Afficher dans le dossier"),
    ("Speed Limits…", "Limites de vitesse…"),
    ("Force Re-announce", "Forcer la réannonce"),
    ("Force Re-check", "Forcer la revérification"),
    ("Move to Top of Queue", "Placer en tête de file"),
    ("Move to Bottom of Queue", "Placer en fin de file"),
    ("Remove…", "Supprimer…"),
    ("Remove and Move Files to Trash", "Supprimer et mettre les fichiers à la corbeille"),
    ("View", "Présentation"),
    ("Torrents", "Torrents"),
    ("Direct Download", "Téléchargement direct"),
    ("Link Grabber", "Collecteur de liens"),
    ("Bandwidth", "Bande passante"),
    ("Show or Hide Details", "Afficher ou masquer les détails"),
    ("Show or Hide Add Options", "Afficher ou masquer les options d'ajout"),
    ("Actual Size", "Taille réelle"),
    ("Zoom In", "Agrandir"),
    ("Zoom Out", "Réduire"),
    ("Window", "Fenêtre"),
    ("Help", "Aide"),
    ("Keyboard Shortcuts", "Raccourcis clavier"),
    // Tray icon
    ("Show KDownloader", "Afficher KDownloader"),
    ("Quit KDownloader", "Quitter KDownloader"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_locales_are_recognised() {
        assert!(is_french("fr-FR"));
        assert!(is_french("fr_CA.UTF-8"));
        assert!(!is_french("en-US"));
        assert!(!is_french(""));
    }

    #[test]
    fn every_entry_is_translated_once() {
        let mut seen = std::collections::HashSet::new();
        for (en, fr) in FR {
            assert!(seen.insert(en), "{en} twice");
            assert!(!fr.is_empty(), "{en}");
        }
    }
}

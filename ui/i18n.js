// French translation of the window. The app is written in English; when the
// language in use is French (Settings → Application, or the system's), every
// text and title/placeholder is looked up here, including what the other
// scripts add later. Sentences with numbers or names in them go through PATTERNS.
// To translate a new string, add it to FR with the exact English text.
(() => {
  const FR = {
    // Tabs, toolbars and status bars
    "Torrent": "Torrent", "Direct Download": "Téléchargement direct", "Add": "Ajouter", ".torrent…": ".torrent…",
    "Options ▾": "Options ▾", "Options ▴": "Options ▴", "Category": "Catégorie", "Save to": "Enregistrer dans",
    "Browse…": "Parcourir…", "Start paused": "Démarrer en pause", "Status": "État", "Categories": "Catégories",
    "Tags": "Étiquettes", "Name": "Nom", "Size": "Taille", "Progress": "Progression", "Seeds": "Sources",
    "Peers": "Pairs", "↓ Speed": "↓ Vitesse", "↑ Speed": "↑ Vitesse", "ETA": "Restant", "Ratio": "Ratio",
    "No torrents.": "Aucun torrent.", "Paste a magnet link above, or add a": "Collez un lien magnet ci-dessus, ou ajoutez un fichier",
    "file.": ".", "General": "Général", "Trackers": "Trackers", "Content": "Contenu", "0 torrents": "0 torrent",
    "Details": "Détails", "Clear errored": "Retirer ceux en erreur", "Download folder": "Dossier de téléchargement",
    "Connections per file": "Connexions par fichier", "Simultaneous downloads": "Téléchargements simultanés",
    "Don't extract": "Ne pas extraire", "Review": "À vérifier", "Packages": "Paquets", "Conn": "Conn.",
    "Service": "Service", "Package": "Paquet", "No downloads.": "Aucun téléchargement.",
    "Paste links above, or copy one anywhere.": "Collez des liens ci-dessus, ou copiez-en un n'importe où.",
    "Add all": "Tout ajouter", "Add selected": "Ajouter la sélection", "Clear list": "Vider la liste",
    "Click to select, ⌘ or ⇧ for several. Right-click or Delete to remove.": "Cliquez pour sélectionner, ⌘ ou ⇧ pour plusieurs. Clic droit ou Suppr pour retirer.",
    "Nothing to review.": "Rien à vérifier.", "Links you copy appear here before they start.": "Les liens que vous copiez apparaissent ici avant de démarrer.",
    "0 downloads": "0 téléchargement", "Start all": "Tout démarrer", "Pause all": "Tout suspendre",
    "Clear completed": "Retirer les terminés", "Clear Link Grabber": "Vider le collecteur de liens",
    "Bandwidth": "Bande passante", "Chart": "Graphique", "Map": "Carte", "Live": "En direct",
    "Since launch": "Depuis le lancement", "Torrent ↓": "Torrent ↓", "Torrent ↑": "Torrent ↑", "Direct ↓": "Direct ↓",
    "Total": "Total", "Collecting the first samples…": "Collecte des premières mesures…", "Series": "Série",
    "Now": "Actuelle", "Peak": "Pic", "Average": "Moyenne", "now": "maintenant",
    "Locate peers and servers": "Localiser les pairs et les serveurs",
    "The map places addresses with DB-IP's free city database, kept on your Mac: no address is sent anywhere to be located.":
      "La carte situe les adresses avec la base de villes gratuite de DB-IP, gardée sur votre ordinateur : aucune adresse n'est envoyée nulle part pour être localisée.",
    "Download the database (60 MB)": "Télécharger la base (60 Mo)", "Try again": "Réessayer",
    "Approximate locations.": "Emplacements approximatifs.", "IP Geolocation by DB-IP": "Géolocalisation IP par DB-IP",
    "By country": "Par pays", "Country": "Pays", "No torrent peers connected.": "Aucun pair torrent connecté.",
    "No torrent peers since launch.": "Aucun pair torrent depuis le lancement.",
    "Nothing downloaded since launch.": "Rien de téléchargé depuis le lancement.", "No download running.": "Aucun téléchargement en cours.",
    "Direct Download servers": "Serveurs du téléchargement direct", "Unknown place": "Lieu inconnu", "Unknown": "Inconnu",
    "Download": "Réception", "Upload": "Envoi", "Server": "Serveur",
    // Statuses
    "All": "Tous", "Initializing": "Initialisation", "Downloading": "Téléchargement", "Seeding": "Partage",
    "Completed": "Terminé", "Paused": "En pause", "Errored": "En erreur", "Stalled": "Bloqué", "Checking": "Vérification", "Idle": "Inactif",
    "Active": "Actifs", "Inactive": "Inactifs", "Uncategorized": "Sans catégorie", "no tags": "aucune étiquette",
    "Missing files": "Introuvable", "Missing": "Manquant",
    "Queued": "En attente", "Waiting to retry": "Nouvel essai bientôt", "Extracting…": "Extraction…",
    "Not checked yet": "Pas encore vérifié", "Already in queue": "Déjà dans la file", "Offline": "Hors ligne",
    "Online": "En ligne", "Online (no resume)": "En ligne (sans reprise)", "Solve captcha": "Résoudre le captcha",
    "Open in browser": "Ouvrir dans le navigateur", "Link Grabber": "Collecteur de liens",
    "No links found": "Aucun lien trouvé", "Not connected": "Non connecté", "Disconnect": "Déconnecter",
    "API key": "Clé API", "Connect": "Connecter", "Get key": "Obtenir la clé", "↓ no limit": "↓ sans limite",
    "Download finished": "Téléchargement terminé", "Drag to resize": "Glisser pour redimensionner",
    // Context menus
    "▶ Resume": "▶ Reprendre", "▶ Resume (downloads what's missing)": "▶ Reprendre (télécharge ce qui manque)",
    "⏸ Pause": "⏸ Suspendre", "📡 Force re-announce (reconnect peers)": "📡 Forcer la réannonce (reconnecte les pairs)",
    "🔍 Force re-check (downloads what's missing)": "🔍 Forcer la revérification (télécharge ce qui manque)",
    "⚡ Speed limits…": "⚡ Limites de vitesse…", "📂 Open destination folder": "📂 Ouvrir le dossier de destination",
    "ⓘ Details / category…": "ⓘ Détails / catégorie…", "📋 Copy info hash": "📋 Copier l'info hash",
    "✕ Remove (keep files)": "✕ Supprimer (garder les fichiers)", "🗑 Remove + move files to Trash": "🗑 Supprimer et mettre les fichiers à la corbeille",
    "✓ Delete archive after extraction": "✓ Supprimer l'archive après extraction", "🗜 Delete archive after extraction": "🗜 Supprimer l'archive après extraction",
    "↻ Retry extraction": "↻ Relancer l'extraction", "▶ Retry": "▶ Réessayer", "⤒ Move to top of queue": "⤒ Placer en tête de file",
    "⤓ Move to bottom of queue": "⤓ Placer en fin de file", "📂 Show in Finder": "📂 Afficher dans le Finder",
    "📋 Copy link": "📋 Copier le lien", "📋 Copy links": "📋 Copier les liens", "▶ Add to queue": "▶ Ajouter à la file",
    "🧩 Solve captcha": "🧩 Résoudre le captcha", "🌐 Open in browser": "🌐 Ouvrir dans le navigateur",
    "✕ Remove from list": "✕ Retirer de la liste",
    // Details panel
    "Select a torrent to see its details.": "Sélectionnez un torrent pour voir ses détails.", "Loading…": "Chargement…",
    "Download / Upload": "Réception / Envoi", "Downloaded / Uploaded": "Reçu / Envoyé", "Peers / Swarm": "Pairs / Essaim",
    "Pieces done": "Pièces reçues", "Save path": "Emplacement", "Own limits": "Limites propres", "none": "aucune",
    "Info hash": "Info hash", "Tracker URL": "URL du tracker", "No trackers (DHT / magnet-only, or none announced).": "Aucun tracker (DHT / magnet seul, ou aucun annoncé).",
    "No connected peers.": "Aucun pair connecté.", "category": "catégorie", "tags (comma-separated)": "étiquettes (séparées par des virgules)",
    "Save": "Enregistrer", "File list not available yet (metadata resolving).": "Liste des fichiers pas encore disponible (métadonnées en cours).",
    "Select all": "Tout sélectionner", "None": "Aucun", "Apply selection": "Appliquer la sélection",
    "Feed URL (RSS)": "URL du flux (RSS)", "Remove feed": "Retirer le flux", "title regex rules, one per line (empty = all)": "règles regex sur le titre, une par ligne (vide = tout)",
    "Hide details": "Masquer les détails", "Show details of the selected torrent (⌘I)": "Afficher les détails du torrent sélectionné (⌘I)",
    // Keyboard shortcuts
    "Keyboard shortcuts": "Raccourcis clavier", "Torrents, Direct Download, Link Grabber, Bandwidth": "Torrents, téléchargement direct, collecteur de liens, bande passante",
    "Open a .torrent file": "Ouvrir un fichier .torrent", "Type a magnet link or download links": "Saisir un lien magnet ou des liens de téléchargement",
    "Show or hide the add options": "Afficher ou masquer les options d'ajout", "Settings": "Réglages",
    "Zoom in, zoom out, actual size": "Agrandir, réduire, taille réelle", "This list": "Cette liste", "Lists": "Listes",
    "Search the list; Esc clears it": "Rechercher dans la liste ; Échap l'efface",
    "No torrent matches the search.": "Aucun torrent ne correspond à la recherche.",
    "No download matches the search.": "Aucun téléchargement ne correspond à la recherche.",
    "Move the selection": "Déplacer la sélection", "Extend the selection": "Étendre la sélection",
    "First or last row": "Première ou dernière ligne", "Ten rows at a time": "Dix lignes à la fois",
    "Pick several rows": "Choisir plusieurs lignes", "Close the menu or details, then clear the selection": "Fermer le menu ou les détails, puis vider la sélection",
    "Torrents and downloads": "Torrents et téléchargements", "Space": "Espace", "Pause or resume the selection": "Suspendre ou reprendre la sélection",
    "Resume or pause the selection": "Reprendre ou suspendre la sélection", "Resume or pause everything": "Tout reprendre ou tout suspendre",
    "↩ or ⌘R": "↩ ou ⌘R", "Show in Finder": "Afficher dans le Finder", "Details (torrents)": "Détails (torrents)",
    "Speed limits (torrents)": "Limites de vitesse (torrents)", "Top or bottom of the queue (downloads)": "Haut ou bas de la file (téléchargements)",
    "Remove": "Supprimer", "Remove and move the files to Trash": "Supprimer et mettre les fichiers à la corbeille",
    "Add the selected links": "Ajouter les liens sélectionnés", "Remove them from the list": "Les retirer de la liste",
    // About, dialogs
    "OK": "OK", "BitTorrent client and download manager: torrents, premium accounts, captcha window, archive extraction and bandwidth history (librqbit engine).":
      "Client BitTorrent et gestionnaire de téléchargements : torrents, comptes premium, fenêtre de captcha, extraction d'archives et historique de bande passante (moteur librqbit).",
    "by blckdvc": "par blckdvc", "Free & open-source — if you feel like it, buy me a few tokens:": "Gratuit et open source : si le cœur vous en dit, offrez-moi quelques tokens :",
    "Includes librqbit, Tauri and UnRAR (© Alexander Roshal), under their own licenses.": "Inclut librqbit, Tauri et UnRAR (© Alexander Roshal), sous leurs propres licences.",
    "Remove download": "Supprimer le téléchargement", "Remember my choice": "Retenir mon choix", "Cancel": "Annuler",
    "Remove, keep files": "Supprimer, garder les fichiers", "Remove + move files to Trash": "Supprimer et mettre les fichiers à la corbeille",
    "Remove torrent": "Supprimer le torrent", "↓ Download, KiB/s": "↓ Réception, Kio/s", "↑ Upload, KiB/s": "↑ Envoi, Kio/s",
    "For these torrents only, on top of the global limits. Empty or 0 means no limit of their own.": "Pour ces torrents seulement, en plus des limites globales. Vide ou 0 : pas de limite propre.",
    "Apply": "Appliquer", "A new version is available": "Une nouvelle version est disponible", "What's new": "Nouveautés",
    "Later": "Plus tard", "Install and restart": "Installer et redémarrer", "Open the release page": "Ouvrir la page de la version",
    "Downloading…": "Téléchargement…", "Installing…": "Installation…", "About KDownloader": "À propos de KDownloader",
    // Settings
    "Folders": "Dossiers", "Default download folder": "Dossier de téléchargement par défaut",
    "New torrents download here; per-torrent save paths override it.": "Les nouveaux torrents sont téléchargés ici, sauf s'ils ont leur propre emplacement.",
    "Watch a folder and auto-add .torrent files": "Surveiller un dossier et ajouter automatiquement les fichiers .torrent",
    "Watch folder": "Dossier surveillé", "Category for watched": "Catégorie des fichiers surveillés", "Speed limits": "Limites de vitesse",
    "Global download (KiB/s, 0 = ∞)": "Réception globale (Kio/s, 0 = ∞)", "Global upload (KiB/s, 0 = ∞)": "Envoi global (Kio/s, 0 = ∞)",
    "Incomplete files": "Fichiers incomplets", "Add .kdpart to the name of incomplete files": "Ajouter .kdpart au nom des fichiers incomplets",
    "Until a file is fully downloaded, its name ends in .kdpart, so it can't be mistaken for a complete one. Files you left out of a torrent can keep it. Direct downloads don't need this: they only appear once complete.":
      "Tant qu'un fichier n'est pas entièrement téléchargé, son nom se termine par .kdpart, pour ne pas le confondre avec un fichier complet. Les fichiers exclus d'un torrent peuvent le garder. Les téléchargements directs n'en ont pas besoin : ils n'apparaissent qu'une fois complets.",
    "Archives": "Archives", "Extract archives when a torrent finishes": "Extraire les archives quand un torrent se termine",
    "Delete archive after extraction": "Supprimer l'archive après extraction",
    "⚠︎ Deleting the archive stops the torrent from seeding: its files are gone, so KDownloader pauses it. On private trackers this can hurt your ratio.":
      "⚠︎ Supprimer l'archive empêche le torrent de partager : ses fichiers n'existent plus, donc KDownloader le met en pause. Sur les trackers privés, cela peut nuire à votre ratio.",
    "Links": "Liens", "Open magnet links and .torrent files with KDownloader": "Ouvrir les liens magnet et les fichiers .torrent avec KDownloader",
    "KDownloader opens magnet links and .torrent files": "KDownloader ouvre les liens magnet et les fichiers .torrent",
    "Application": "Application", "Show an icon in the menu bar": "Afficher une icône dans la barre des menus",
    "Show an icon in the notification area": "Afficher une icône dans la zone de notification",
    "It shows the current speeds and pauses or resumes everything. While it's there, closing the window keeps KDownloader running.":
      "Elle affiche les vitesses et permet de tout suspendre ou reprendre. Tant qu'elle est là, fermer la fenêtre laisse KDownloader tourner.",
    "Language": "Langue", "System": "Système", "English": "English", "Français": "Français",
    "Network": "Réseau", "Incoming port": "Port entrant", "Open the port automatically (UPnP)": "Ouvrir le port automatiquement (UPnP)",
    "Enable µTP (UDP peers) — advanced": "Activer µTP (pairs UDP), avancé", "Bind to interface": "Lier à l'interface",
    "Needed to seed: peers connect to you on this port. Applied as soon as you save: torrents pause for a few seconds. If your router blocks UPnP, forward this port (TCP + UDP) to this Mac. µTP adds UDP peers but may lose packets at high speed on macOS.":
      "Nécessaire pour partager : les pairs se connectent à vous sur ce port. Appliqué dès l'enregistrement : les torrents s'arrêtent quelques secondes. Si votre routeur bloque l'UPnP, redirigez ce port (TCP + UDP) vers cet ordinateur. µTP ajoute des pairs UDP mais peut perdre des paquets à haut débit sur macOS.",
    ": if you run a VPN/Private Relay (many": " : avec un VPN ou Relais privé (beaucoup d'interfaces",
    "interfaces), UPnP discovery can fail — set your LAN interface (e.g.": "), la découverte UPnP peut échouer. Indiquez votre interface réseau local (par ex.",
    ") to force it through your router.": ") pour passer par votre routeur.",
    "Peers and privacy": "Pairs et confidentialité", "SOCKS5 proxy": "Proxy SOCKS5", "IP block list": "Liste de blocage IP",
    "Max peers per torrent": "Pairs max. par torrent", "Encryption": "Chiffrement",
    "Preferred: encrypt when the peer can": "Préféré : chiffrer quand le pair le peut", "Required: only encrypted peers": "Obligatoire : pairs chiffrés seulement",
    "Off: never encrypt": "Désactivé : ne jamais chiffrer", "Trackers added to every public torrent, one per line": "Trackers ajoutés à chaque torrent public, un par ligne",
    "Applied as soon as you save. The proxy carries connections to peers, not to trackers or the DHT. Peers in the block list can't connect either way. Private torrents never get the extra trackers. 0 peers keeps the default. Encryption hides BitTorrent traffic from providers that slow it down; it doesn't hide your IP address. Required loses the peers that can't encrypt.":
      "Appliqué dès l'enregistrement. Le proxy transporte les connexions aux pairs, pas aux trackers ni au DHT. Les pairs de la liste de blocage ne peuvent se connecter dans aucun sens. Les torrents privés ne reçoivent jamais les trackers supplémentaires. 0 pair garde la valeur par défaut. Le chiffrement cache le trafic BitTorrent aux fournisseurs qui le ralentissent ; il ne cache pas votre adresse IP. Obligatoire perd les pairs qui ne savent pas chiffrer.",
    "Scheduler — alternate limits during a window": "Planificateur : autres limites pendant une plage horaire",
    "From": "De", "To": "À", "Alt ↓ KiB/s": "Autre ↓ Kio/s", "Alt ↑ KiB/s": "Autre ↑ Kio/s", "RSS auto-download": "Téléchargement automatique RSS",
    "Check every": "Vérifier toutes les", "minutes": "minutes", "+ Add feed": "+ Ajouter un flux",
    "Rules are title regexes, one per line; empty = everything in the feed.": "Les règles sont des regex sur le titre, une par ligne ; vide = tout le flux.",
    "Downloads": "Téléchargements", "Speed limit (KiB/s, 0 = unlimited)": "Limite de vitesse (Kio/s, 0 = illimitée)",
    "Behaviour": "Comportement", "Extract archives when finished": "Extraire les archives une fois terminé",
    "Watch the clipboard for links": "Surveiller le presse-papiers pour les liens", "Start copied links automatically": "Démarrer automatiquement les liens copiés",
    "When removing items": "À la suppression d'éléments", "Always ask": "Toujours demander", "Keep the files": "Garder les fichiers",
    "Move the files to Trash": "Mettre les fichiers à la corbeille", "Premium accounts": "Comptes premium",
    "Keys are stored in the macOS Keychain. Only links from hosts your account supports are sent to the service.":
      "Les clés sont gardées dans le trousseau du système. Seuls les liens des hébergeurs pris en charge par votre compte sont envoyés au service.",
    "Network settings applied.": "Réglages réseau appliqués.", "Applying the network settings…": "Application des réglages réseau…",
    "When it finishes, this torrent's archives will be extracted, then deleted: it will stop seeding them.":
      "Une fois terminé, les archives de ce torrent seront extraites puis supprimées : il arrêtera de les partager.",
    // Titles and placeholders
    "Open Bandwidth": "Ouvrir la bande passante", "Paste a magnet link or http(s) .torrent URL…": "Collez un lien magnet ou une URL http(s) de .torrent…",
    "Add a .torrent file": "Ajouter un fichier .torrent", "Resume selected": "Reprendre la sélection", "Pause selected": "Suspendre la sélection",
    "Remove selected": "Supprimer la sélection", "Add options": "Options d'ajout", "e.g. linux": "par ex. linux", "(default folder)": "(dossier par défaut)",
    "Connected seeds (seeds in the swarm, from trackers)": "Sources connectées (sources dans l'essaim, d'après les trackers)",
    "Connected peers (peers in the swarm, from trackers)": "Pairs connectés (pairs dans l'essaim, d'après les trackers)",
    "Forget completed torrents, which stops seeding them, keeping their files": "Oublier les torrents terminés, ce qui arrête leur partage, en gardant leurs fichiers",
    "Forget errored torrents, keeping their files": "Oublier les torrents en erreur, en gardant leurs fichiers",
    "Change speed limits": "Modifier les limites de vitesse", "Reveal download folder in Finder": "Afficher le dossier de téléchargement dans le Finder",
    "Reveal in Finder": "Afficher dans le Finder",
    "Paste hoster or direct links, or a page that lists files…": "Collez des liens d'hébergeurs ou directs, ou une page qui liste des fichiers…",
    "Connections": "Connexions", "Resume everything paused or failed": "Reprendre tout ce qui est en pause ou a échoué",
    "Forget completed downloads, keeping their files": "Oublier les téléchargements terminés, en gardant leurs fichiers",
    "Empty the Link Grabber's list": "Vider la liste du collecteur de liens", "Change speed limit": "Modifier la limite de vitesse",
    "View": "Affichage", "Period": "Période", "Time range": "Durée", "Transfer speeds over time": "Vitesses de transfert dans le temps",
    "Where the current transfers come from and go to": "D'où viennent et où vont les transferts en cours",
    "Zoom in": "Agrandir", "Zoom out": "Réduire", "(download folder)": "(dossier de téléchargement)", "/path/to/watch": "/chemin/à/surveiller",
    "Search": "Rechercher",
    "Show only torrents whose name, category or tag contains these words (⌘F)": "N'afficher que les torrents dont le nom, la catégorie ou une étiquette contient ces mots (⌘F)",
    "Show only downloads whose name or package contains these words (⌘F)": "N'afficher que les téléchargements dont le nom ou le paquet contient ces mots (⌘F)",
    "(optional)": "(facultatif)", "(auto) — e.g. en0": "(auto), par ex. en0",
    "https://… or file:///… (P2P or eMule format, .gz allowed)": "https://… ou file:///… (format P2P ou eMule, .gz accepté)",
  };

  const PATTERNS = [
    [/^(\d+) torrents?(.*)$/, (n, rest) => `${n} torrent${n > 1 ? "s" : ""}${rest}`],
    [/^(\d+) downloads?(.*)$/, (n, rest) => `${n} téléchargement${n > 1 ? "s" : ""}${rest}`],
    [/^(\d+) torrents selected$/, (n) => `${n} torrents sélectionnés`],
    [/^(\d+) downloads selected$/, (n) => `${n} téléchargements sélectionnés`],
    [/^▶ Resume (\d+) torrents$/, (n) => `▶ Reprendre ${n} torrents`],
    [/^⏸ Pause (\d+) torrents$/, (n) => `⏸ Suspendre ${n} torrents`],
    [/^📡 Force re-announce (\d+) torrents$/, (n) => `📡 Forcer la réannonce de ${n} torrents`],
    [/^🔍 Force re-check (\d+) torrents$/, (n) => `🔍 Forcer la revérification de ${n} torrents`],
    [/^⚡ Speed limits for (\d+) torrents…$/, (n) => `⚡ Limites de vitesse de ${n} torrents…`],
    [/^✕ Remove (\d+) torrents \(keep files\)$/, (n) => `✕ Supprimer ${n} torrents (garder les fichiers)`],
    [/^🗑 Remove (\d+) torrents \+ move files to Trash$/, (n) => `🗑 Supprimer ${n} torrents et mettre les fichiers à la corbeille`],
    [/^▶ Resume (\d+) downloads$/, (n) => `▶ Reprendre ${n} téléchargements`],
    [/^⏸ Pause (\d+) downloads$/, (n) => `⏸ Suspendre ${n} téléchargements`],
    [/^⤒ Move (\d+) downloads to top$/, (n) => `⤒ Placer ${n} téléchargements en tête`],
    [/^⤓ Move (\d+) downloads to bottom$/, (n) => `⤓ Placer ${n} téléchargements en fin`],
    [/^✕ Remove (\d+) downloads \(keep files\)$/, (n) => `✕ Supprimer ${n} téléchargements (garder les fichiers)`],
    [/^🗑 Remove (\d+) downloads \+ move files to Trash$/, (n) => `🗑 Supprimer ${n} téléchargements et mettre les fichiers à la corbeille`],
    [/^▶ Add (\d+) links? to queue$/, (n) => `▶ Ajouter ${n} lien${n > 1 ? "s" : ""} à la file`],
    [/^✕ Remove (\d+) links from list$/, (n) => `✕ Retirer ${n} liens de la liste`],
    [/^⚡ Speed limits… \((.*)\)$/, (l) => `⚡ Limites de vitesse… (${l})`],
    [/^Extracting… (\d+%)$/, (p) => `Extraction… ${p}`],
    [/^limit (.*)$/, (l) => `limite ${l.replace("KiB/s", "Kio/s")}`],
    [/^↓ limit (.*)$/, (l) => `↓ limite ${l}`],
    [/^Reveal (.+) in Finder$/, (d) => `Afficher ${d} dans le Finder`],
    [/^(.+): no active premium$/, (u) => `${u} : pas de premium actif`],
    [/^Premium until (.+)$/, (d) => `Premium jusqu'au ${d}`],
    [/^(\d+) min ago$/, (n) => `il y a ${n} min`],
    [/^(\d+) peers · (\d+) (country|countries)(.*)$/, (p, c, _w, rest) =>
      `${p} pairs · ${c} pays${rest.replace(" · since ", " · depuis ")}`],
    [/^You · (.*)$/, (c) => `Vous · ${c}`],
    [/^(\d+) connected · (\d+) seen$/, (a, b) => `${a} connectés · ${b} vus`],
    [/^Downloading… (.*) MB$/, (s) => `Téléchargement… ${s.replace(" of ", " sur ")} Mo`],
    [/^The download failed: (.*)$/, (e) => `Le téléchargement a échoué : ${e}`],
    [/^Added (\d+)\. (.*)$/, (n, rest) => `${n} ajouté(s). ${tr(rest)}`],
    [/^(\d+) links? couldn't start: see Link Grabber\.$/, (n) => `${n} lien(s) n'ont pas pu démarrer : voir le collecteur de liens.`],
    [/^Clipboard unavailable: (.*)$/, (e) => `Presse-papiers indisponible : ${e}`],
    [/^The update couldn't be installed: (.*)$/, (e) => `La mise à jour n'a pas pu être installée : ${e}`],
    [/^Couldn't check for updates: (.*)$/, (e) => `Impossible de rechercher les mises à jour : ${e}`],
    [/^file missing from disk: (.*)$/, (f) => `fichier absent du disque : ${f}`],
    [/^KDownloader (\S+) is the latest version\.$/, (v) => `KDownloader ${v} est la dernière version.`],
  ];

  let french = false;
  const tr = (text) => {
    if (!french || !text) return text;
    const key = text.replace(/\s+/g, " ").trim();
    if (!key) return text;
    const wrap = (out) => text.match(/^\s*/)[0] + out + text.match(/\s*$/)[0];
    const exact = FR[key];
    if (exact !== undefined) return wrap(exact);
    if (!/[A-Za-z]{2}/.test(key)) return text;
    for (const [re, fn] of PATTERNS) {
      const m = key.match(re);
      if (m) return wrap(fn(...m.slice(1)));
    }
    return text;
  };
  window.t = tr;

  const ATTRS = ["title", "placeholder", "aria-label"];
  const SKIP = new Set(["SCRIPT", "STYLE", "TEXTAREA", "CODE"]);
  function translateNode(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      if (node.parentElement && SKIP.has(node.parentElement.tagName)) return;
      const out = tr(node.nodeValue);
      if (out !== node.nodeValue) node.nodeValue = out;
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE || SKIP.has(node.tagName)) return;
    // Names of torrents and files are the user's: not translated.
    if (node.tagName === "TD" && node.classList.contains("col-name")) return;
    for (const a of ATTRS) {
      const v = node.getAttribute(a);
      if (v) { const out = tr(v); if (out !== v) node.setAttribute(a, out); }
    }
    for (const child of node.childNodes) translateNode(child);
  }

  async function start() {
    try {
      french = (await window.__TAURI__.core.invoke("ui_language")) === "fr";
    } catch { french = false; }
    if (!french) return;
    document.documentElement.lang = "fr";
    translateNode(document.body);
    new MutationObserver((records) => {
      for (const r of records) {
        if (r.type === "childList") r.addedNodes.forEach(translateNode);
        else if (r.type === "characterData") translateNode(r.target);
        else if (r.type === "attributes") {
          const v = r.target.getAttribute(r.attributeName);
          const out = v && tr(v);
          if (out && out !== v) r.target.setAttribute(r.attributeName, out);
        }
      }
    }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();

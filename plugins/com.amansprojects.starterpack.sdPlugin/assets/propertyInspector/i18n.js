// Translates the text of the setting panels when the application language is French.
// The language comes from the `info` argument OpenDeck passes to connectElgatoStreamDeckSocket (application.language).
(function () {
	const FR = {
		"Action": "Action", "Add": "Ajouter", "Alt": "Alt", "Application": "Application", "Arguments": "Arguments", "Audio file": "Fichier audio",
		"Browse...": "Parcourir...", "Button": "Bouton", "Click": "Clic", "Ctrl": "Ctrl", "Data": "Données", "Decrease": "Diminuer",
		"Delay (ms)": "Délai (ms)", "Destination X": "Destination X", "Destination Y": "Destination Y", "Dial down": "Appui sur la molette",
		"Dial press": "Appui sur la molette", "Dial rotate": "Rotation de la molette", "Dial rotate anticlockwise": "Rotation à gauche",
		"Dial rotate clockwise": "Rotation à droite", "Dial up": "Relâchement de la molette", "Drag and drop with mouse": "Glisser-déposer à la souris",
		"Error: ": "Erreur : ", "Event": "Évènement", "Force close": "Forcer la fermeture", "Hold keys": "Touches maintenues", "Hotkey": "Raccourci",
		"IP Address": "Adresse IP", "Increase": "Augmenter", "Increase Volume": "Augmenter le volume", "Key": "Touche", "Key ": "Touche ",
		"Key down": "Appui sur la touche", "Key up": "Relâchement de la touche", "LongPress": "Appui long", "Loop / Stop": "Boucle / Arrêt",
		"Lower Volume": "Baisser le volume", "Mouse Click": "Clic de souris", "Mouse Double Click": "Double clic de souris", "Mouse Move": "Déplacement de la souris",
		"Mouse Wheel Scroll": "Défilement de la molette de souris", "Mute": "Muet", "Next": "Suivant", "Open/Display": "Ouvrir/Afficher",
		"Operation": "Opération", "Password": "Mot de passe", "Path": "Chemin", "Play / Pause": "Lecture / Pause", "Play/Pause": "Lecture/Pause",
		"Playback": "Lecture", "Port": "Port", "Press Enter": "Appuyer sur Entrée", "Previous": "Précédent", "Profile": "Profil", "Scroll": "Défilement",
		"Scroll amount": "Quantité de défilement", "Set": "Définir", "Settings": "Réglages", "Shift": "Maj", "Shortcut": "Raccourci", "Show on key": "Afficher sur la touche",
		"Stop": "Arrêt", "Syntax help": "Aide sur la syntaxe", "Text": "Texte", "Turn left": "Tourner à gauche", "Turn right": "Tourner à droite", "URL": "URL",
		"Use copy-and-paste input": "Utiliser la saisie par copier-coller", "Vertical": "Vertical", "Volume": "Volume", "Win": "Win", "Write to path": "Écrire dans le chemin",
		"(do nothing)": "(ne rien faire)", "(missing)": "(introuvable)", "Default": "Par défaut", "Device": "Appareil", "Display:": "Affichage :",
		"Click here, then press the shortcut": "Cliquez ici, puis appuyez sur le raccourci",
		"Click a field and press the shortcut. Backspace or Delete clears it. Combinations Windows keeps for itself (such as Win+Shift+S) cannot be typed: press the modifiers, then choose the key in the list. LongPress sends the shortcut when the key is held for 3 seconds.":
			"Cliquez dans un champ et appuyez sur le raccourci. Retour arrière ou Suppr l'efface. Les combinaisons que Windows garde pour lui (comme Win+Maj+S) ne peuvent pas être saisies : appuyez sur les modificateurs, puis choisissez la touche dans la liste. L'appui long envoie le raccourci quand la touche est maintenue 3 secondes.",
		"Lowers the system volume.": "Baisse le volume du système.", "Raises the system volume.": "Augmente le volume du système.",
		"Mutes or unmutes the default microphone.": "Coupe ou rétablit le micro par défaut.", "Mutes or unmutes the system volume.": "Coupe ou rétablit le son du système.",
		"Opens the default browser on its home page.": "Ouvre le navigateur par défaut sur sa page d'accueil.", "Opens the Control Panel.": "Ouvre le Panneau de configuration.",
		"Opens the Windows Calculator.": "Ouvre la Calculatrice Windows.", "Opens the Windows Mail app.": "Ouvre l'application Courrier de Windows.",
		"Opens the Windows music player.": "Ouvre le lecteur de musique de Windows.", "Puts the PC to sleep, or hibernates it if sleep is not available.": "Met le PC en veille, ou en veille prolongée si la veille n'est pas disponible.",
		"This action has no settings.": "Cette action n'a pas de réglages.",
		"Sends the key vMix has bound to the function. Bind the keys in vMix: Settings > Shortcuts.": "Envoie la touche que vMix associe à la fonction. Associez les touches dans vMix : Settings > Shortcuts.",
		"Start Or Stop Recording (key 1)": "Démarrer ou arrêter l'enregistrement (touche 1)", "Start Or Stop External Output (key 2)": "Démarrer ou arrêter la sortie externe (touche 2)",
		"Start Or Stop Stream (key 3)": "Démarrer ou arrêter le stream (touche 3)", "Set up the push server (URL) (key 4)": "Définir le serveur de diffusion (URL) (touche 4)",
		"Set Stream Password (key 5)": "Définir le mot de passe du stream (touche 5)", "Start Or Stop MultiCorder (key 6)": "Démarrer ou arrêter MultiCorder (touche 6)",
		"Preview Previous Input (key 7)": "Aperçu de l'entrée précédente (touche 7)", "Preview Next Input (key 8)": "Aperçu de l'entrée suivante (touche 8)",
		"Restart (key 9)": "Redémarrer (touche 9)", "Take A Snapshot Of The Output Image (key 0)": "Capturer l'image de sortie (touche 0)",
		"Shortcut key A": "Touche de raccourci A", "Shortcut key B": "Touche de raccourci B", "Shortcut key H": "Touche de raccourci H",
		"Please enter the data you need to send": "Entrez les données à envoyer", "Please enter the port number": "Entrez le numéro de port",
		"Path of an application to add": "Chemin d'une application à ajouter",
		"Enter the complete file path in the white box above.": "Saisissez le chemin complet du fichier dans la case blanche ci-dessus."
	};
	let lang = "en";
	function tr(text) {
		const key = text.trim();
		const value = FR[key];
		if (!value) return text;
		return text.replace(key, value);
	}
	function walk(node) {
		if (node.nodeType === 3) {
			const parent = node.parentNode && node.parentNode.nodeName;
			if (parent === "SCRIPT" || parent === "STYLE" || parent === "TEXTAREA") return;
			const translated = tr(node.nodeValue);
			if (translated !== node.nodeValue) node.nodeValue = translated;
			return;
		}
		if (node.nodeType !== 1) return;
		if (node.placeholder) node.placeholder = tr(node.placeholder);
		if (node.title) node.title = tr(node.title);
		if (node.nodeName === "SCRIPT" || node.nodeName === "STYLE") return;
		node.childNodes.forEach(walk);
	}
	function start() {
		walk(document.body);
		new MutationObserver((records) => records.forEach((record) => record.addedNodes.forEach(walk))).observe(document.body, { childList: true, subtree: true });
	}
	const original = window.connectElgatoStreamDeckSocket;
	window.connectElgatoStreamDeckSocket = function (port, uuid, registerEvent, info, actionInfo) {
		try {
			lang = JSON.parse(info).application.language || "en";
		} catch (e) {}
		const result = original.apply(this, arguments);
		if (lang === "fr") setTimeout(start, 0);
		return result;
	};
})();

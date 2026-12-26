# Tests de la version release

Cases cochées `[x]` : vérifié. Cases vides `[ ]` : à tester sur ta machine avec le N3E.
Je coche au fur et à mesure que tu me confirmes un résultat. Ce que j'ai pu vérifier seul (compilation, types) est en tête.

## Vérifié sans le boîtier

- [x] L'interface passe `svelte-check` (0 erreur, 0 avertissement)
- [x] Le code Rust compile (`cargo check`)
- [x] Le plugin « starterpack » compile en release (avec les 17 actions rapides)
- [x] Les 34 icônes des actions rapides existent et sont dans le manifeste

## Lancement et installation

- [ ] La version release s'ouvre par double-clic, sans terminal ni serveur Vite
- [ ] Aucune image cassée dans la liste d'actions, les groupes ni les pages
- [ ] La fenêtre s'ouvre à 1201 × 801 et peut être redimensionnée
- [ ] Le menu clic droit du navigateur (Back, Refresh, Print, Inspect) n'apparaît plus
- [ ] Le logo OpenStreamDock est partout : exécutable, fenêtre, zone de notification, favicon

## Réglages > General

- [ ] Changer la langue (Français, Deutsch) traduit les textes d'OpenDeck
- [ ] « Power on (launch at startup) » : après un redémarrage de Windows, l'application se lance
- [ ] « Always on top » : la fenêtre reste au premier plan quand on l'active, et plus quand on la désactive
- [ ] « Minimize (keep running in the background) » : fermer la fenêtre laisse l'application active
- [ ] « Refresh the current device » efface et redessine les écrans, sans demander de confirmation (l'onglet Device a la même carte Refresh)
- [ ] « Refresh all devices » fait de même
- [ ] « Restore factory settings » demande Yes / No, puis laisse un seul profil « Default » vide
- [ ] Après le retour d'usine : tous les réglages sont par défaut (luminosité 50 %, rotation 0)

## Réglages > Backups

- [ ] « Backup » crée un fichier `.zip` (profils, images, réglages, plugins installés)
- [ ] Le zip s'ouvre avec l'explorateur de Windows et contient `settings.json`, `profiles/`, `images/`, `plugins/`
- [ ] « Restore » remplace tout par le contenu du zip, puis redémarre l'application
- [ ] Après la restauration, les profils, les pages, les icônes et les réglages sont identiques à ceux d'avant le Backup
- [ ] Les plugins installés (Monitoring, Weather, ...) fonctionnent encore après la restauration
- [ ] Une restauration annulée dans la fenêtre de choix du fichier ne change rien
- [ ] « Configuration folder » ouvre `%APPDATA%\opendeck`
- [ ] « Logs folder » ouvre le dossier des logs

## Réglages > Device

- [ ] La luminosité se règle au curseur sans clignotement des écrans
- [ ] La rotation (0, 90, 180, 270) tourne les icônes dans l'aperçu et sur le boîtier
- [ ] « Replace… » (logo de démarrage) : le logo choisi s'affiche au démarrage du boîtier
- [ ] Après l'envoi du logo, les écrans se rafraîchissent tout seuls au bout de 5 secondes (le message l'annonce)
- [ ] Le logo de démarrage reste après avoir débranché puis rebranché le boîtier
- [ ] Le N3E s'affiche avec les bonnes proportions dans l'aperçu (miniature en bas à gauche)
- [ ] « Turn the screens off after » (1 minute) éteint les écrans à l'inactivité, et un appui sur le boîtier les rallume (l'appui ne déclenche pas d'action)
- [ ] « Turn the screens off when the computer is locked » : verrouiller Windows (Win + L) éteint les écrans, déverrouiller les rallume
- [ ] La carte « Refresh » et la carte rouge « Restore factory settings » de l'onglet Device fonctionnent
- [ ] L'onglet Debug contient le « Key image test » (plus dans Device)

## Réglages : plus d'onglet Scenes
- [ ] Il n'y a plus d'onglet Scenes dans les réglages (un profil et une scène, c'est la même chose : tout se fait dans la liste de la page d'accueil)

## Réglages > Debug et Thanks

- [ ] L'onglet Debug affiche les informations de version et la liste des dépendances
- [ ] L'onglet Thanks affiche le message de remerciement avec les liens (étoile GitHub, sponsor)
- [ ] L'onglet Thanks liste les auteurs : toi, Claude (co-auteur) et Aman Khanna (auteur d'OpenDeck), avec leurs liens
- [ ] Le bas de la fenêtre de réglages n'affiche plus ces informations
- [ ] Les sept onglets tiennent sur une ligne

## Réglages > Style

- [ ] Changer la police s'applique tout de suite à tous les titres de touches non personnalisés, sans recharger, aussi sur le boîtier
- [ ] Même chose pour la taille, gras, italique, souligné, couleur, position et « Do Not Show Title »
- [ ] Taille, gras, italique, souligné, couleur et position s'appliquent
- [ ] Une touche dont le style a été modifié avec le bouton « T » garde son propre style
- [ ] Les touches du plugin Monitoring (température CPU/GPU) suivent aussi le style global
- [ ] « Restore » remet le style par défaut

## Fermeture du boîtier

- [ ] Quitter l'application depuis la zone de notification : le boîtier affiche son logo de démarrage
- [ ] Le logo reste affiché (il ne redevient pas noir au bout de quelques secondes)
- [ ] Relancer l'application remet les icônes sur les touches sans débrancher le boîtier
- [ ] Fermer la fenêtre (avec « Minimize » désactivé) donne le même résultat

## Boîtier : entrées

- [ ] Les 6 touches LCD et les 3 boutons ronds réagissent
- [ ] Grande molette : rotation et clic (volume, mute)
- [ ] Petite molette gauche : rotation (luminosité)
- [ ] Petite molette droite : rotation et clic (média)
- [ ] Molette de luminosité : un cran change la luminosité de 10 %, sans lenteur ni clignotement (nécessite le plugin installé à 20:11)

## Images sur les touches

- [ ] Les icônes sont nettes et complètes, sans coin coupé (images 64 × 64)
- [ ] Les icônes tournent dans le bon sens
- [ ] Changer de page ou de profil met les écrans à jour sans clignoter

## Profils et pages

- [ ] La liste des profils suit l'ordre de Stream Dock (Basic, Photoshop, Word, ...)
- [ ] Renommer le profil actif avec le crayon fonctionne
- [ ] Basic affiche ses pages « 1 », « 2 » et « + », et le « + » est centré
- [ ] Clic droit sur une page : copier, coller, supprimer
- [ ] Scene Shift (suivante, précédente, une scène précise) change bien de scène
- [ ] Previous Page / Next Page / Change Page bouclent après la dernière page

## Toolbox (actions de Stream Dock)

- [ ] Hotkey : le champ capte un raccourci (par exemple Ctrl + Maj + une lettre) et l'envoie
- [ ] Hotkey Switch : alterne entre deux raccourcis
- [ ] Text : tape le texte, avec ou sans Entrée
- [ ] Website : ouvre le site dans le navigateur par défaut (le panneau ne demande que l'adresse)
- [ ] Open : ouvre un fichier, un dossier ou une application
- [ ] Open Apps / Close / Password / Super Hotkey / Mouse event
- [ ] Multimedia : les 7 opérations de la liste (précédent, lecture/pause, suivant, stop, muet, volume + / −)
- [ ] System Volume (molette)

## Actions rapides (Toolbox)

- [ ] Calculator, Control panel, Home page (Edge)
- [ ] Mail et Music : s'ouvrent seulement si les applications Windows « Courrier » et « Lecteur multimédia » sont installées
- [ ] Sleep : met le PC en veille (attention : il faut le réveiller ensuite)
- [ ] Microphone : coupe puis réactive le micro par défaut
- [ ] Emoticons (Win + .), Notification (Win + N), Task Manager, Search bar (Win + S)
- [ ] Switch screen (Win + P), Speech recognition (Win + H), Display desktop (Win + D)
- [ ] Mute, Lower the volume, Increase the volume
- [ ] Chaque action rapide affiche une description dans son panneau, sans réglage

## Operation Flow et Audio Player

- [ ] Multi Action exécute tous ses enfants à la suite
- [ ] Multi Action LunBo exécute un seul enfant par appui, en boucle
- [ ] Delay fonctionne dans un Multi Action
- [ ] Play Audio joue le fichier choisi (volume et mode)
- [ ] Stop Audio arrête tout

## Inspecteur de touche

- [ ] Cliquer une touche affiche l'en-tête (icône, roue dentée, champ Title)
- [ ] Le champ Title est grisé « Disabled » pour Monitoring, Calendar, Weather
- [ ] Menu de l'icône : Select Local File, Screen Capture, Reset to default
- [ ] Screen Capture : on trace un rectangle sur l'écran et il devient l'icône
- [ ] La zone de réglages du bas se redimensionne à la souris
- [ ] Glisser-déposer d'une action sur une touche occupée la remplace

## Journal

- [ ] La console n'affiche plus « Mirabox: 1 device(s) found » en boucle (une seule ligne, au démarrage)

## À corriger ou à faire (connu)

- [ ] Traduction : les textes écrits à la main (General, Device, Style, Backups) ne sont pas dans les fichiers `translations/`
- [ ] Hotkey : appui long (3 s)
- [ ] Action Wheel, Action Trigger, Knob Operating Group
- [ ] Scene Shift vers des scènes disparues (16 dans les profils importés)

## Profils (page d'accueil) : ordre, import, export
- [ ] Glisser un profil dans la liste de gauche le déplace, un trait bleu montre où il tombera
- [ ] Le nouvel ordre est gardé après redémarrage
- [ ] Les icônes de la barre du bas importent (flèche vers le bas) et exportent (flèche vers le haut) le profil sélectionné
- [ ] Export : « Basic » donne un fichier `.osdscene`, avec ses pages et ses images
- [ ] Import de ce fichier : la scène arrive sous « Basic 2 », avec ses pages et ses icônes
- [ ] Importer un fichier qui n'est pas une scène affiche une erreur et ne crée rien

## Backups : garde-fous
- [ ] Restore demande « Yes / No » avant de remplacer quoi que ce soit
- [ ] Restore d'un zip qui n'est pas une sauvegarde est refusé avec un message, sans rien changer
- [ ] Backup puis Restore : profils, images, réglages et plugins sont identiques après redémarrage

## Operation Flow : molettes
- [ ] Les trois actions « Multi Action ActionTrigger », « Multi Action ActionWheel » et « KnobOperatingGroup » sont dans Operation Flow, et seulement sur une molette
- [ ] Cliquer une molette qui en porte une ouvre la liste des enfants, avec « Press / Turn left / Turn right » pour ActionTrigger
- [ ] ActionTrigger : appui, cran à gauche et cran à droite lancent chacun leur action
- [ ] KnobOperatingGroup : un appui passe à l'action suivante, la rotation lance l'action choisie
- [ ] ActionWheel : la rotation choisit une action, l'appui la lance (sens de la rotation à confirmer)

## Fenêtre des profils (crayon de la liste)
- [ ] Un profil avec des pages (X225FRANC) a une ligne de titre avec duplication, crayon et corbeille
- [ ] Le crayon du titre renomme le profil et toutes ses pages, sans changer sa place dans la liste
- [ ] La duplication copie toutes les pages, la copie arrive juste après l'original
- [ ] La corbeille du titre demande Yes / No et n'apparaît pas sur le profil affiché sur le boîtier
- [ ] Renommer une page ou un profil seul garde sa place dans la liste
- [ ] La fenêtre a deux onglets, « Profiles » et « Application profiles »
- [ ] L'onglet Profiles a deux cartes : « New profile » et « Your profiles » (avec Import et Export en haut à droite)
- [ ] Le titre d'un profil avec pages a sa case, son nombre de pages et la mention « on device » quand il est affiché
- [ ] La ligne du profil ou de la page affichée sur le boîtier est surlignée
- [ ] Le glisser-déposer marche aussi dans cette fenêtre (poignée « ≡ » pour un profil avec pages)

## Profils par application (deuxième onglet de la fenêtre des profils)
- [ ] L'onglet a un encadré d'explication et deux cartes : « Profile used for each application » et « Add an application »
- [ ] Chaque application a son sélecteur de profil et une corbeille qui retire l'association
- [ ] Choisir une application puis un profil dans la carte du bas ajoute la paire dans la liste du haut
- [ ] Avec une application associée, passer sur cette application sur le PC change bien de profil sur le boîtier
- [ ] Sans aucune association, le message « No application has its own profile yet » s'affiche
- [ ] Create ne crée que des profils : le champ refuse le « / », la fenêtre reste ouverte et le champ est vidé
- [ ] Créer un nom qui existe déjà affiche « A profile named ... already exists » et ne crée rien
- [ ] Appuyer sur Entrée dans le champ crée le profil comme le bouton Create

## Boîtes de dialogue
- [ ] Supprimer un profil, la réinitialisation d'usine, la restauration d'une sauvegarde et l'installation ou la suppression d'un plugin ouvrent une boîte à l'intérieur de la fenêtre (fond assombri), pas une fenêtre Windows séparée
- [ ] Entrée valide la boîte, Échap l'annule
- [ ] Les messages d'erreur (renommage impossible, plugin, import) s'affichent dans la même boîte, en rouge
- [ ] Le message « installé » / « mis à jour » et l'annonce d'une nouvelle version s'affichent aussi dans la fenêtre
- [ ] Les sélecteurs de fichier (Backup, Restore, Import, Export, logo de démarrage) restent ceux de Windows : c'est voulu

## Pages d'un profil
- [ ] Une page se déplace en la tirant par sa poignée « ≡ » : un trait bleu montre où elle tombera
- [ ] Après un déplacement, les pages sont renumérotées « Page 1, Page 2, ... » dans l'ordre choisi, avec leurs touches et leurs icônes
- [ ] Les boutons de page sous la grille (1, 2, 3) suivent le nouvel ordre
- [ ] Si la page affichée sur le boîtier est déplacée, le boîtier montre toujours cette même page (sous son nouveau numéro)
- [ ] Une page n'a pas de crayon : son nom est son numéro. Le crayon du titre du profil renomme le profil et toutes ses pages

## Garde-fous (profils et veille)
- [ ] Créer un profil dont le nom est celui d'un profil avec pages (« test » alors que « test/Page 1 » existe) affiche une erreur dans une boîte, et ne crée rien
- [ ] Si la sélection de l'appareil pointe sur un profil disparu, l'application ouvre une page du même nom (ou un autre profil) au lieu d'un profil vide, et l'interface reste affichée
- [ ] Un profil vide qui porte le même nom qu'un profil avec pages est retiré tout seul (un profil avec du contenu n'est jamais touché)
- [ ] Veille de l'écran (délai ou verrouillage de Windows) : les touches s'éteignent vraiment, même avec un widget qui se redessine (température CPU/GPU)
- [ ] Au réveil, la luminosité revient et les icônes se redessinent

## Pages : boutons sous la grille
- [ ] Un profil neuf n'a qu'une page ; le bouton « + » sous la grille lui ajoute « Page 2 » (le profil devient « Nom/Page 1 » et « Nom/Page 2 »)
- [ ] Le bouton « − » supprime la page affichée après un Yes / No, renumérote les autres et affiche la page voisine
- [ ] Le bouton « − » est grisé quand il ne reste qu'une page
- [ ] « Page deletion » du clic droit demande aussi Yes / No
- [ ] Chaque profil de la liste a un lien « ＋ Add a page » sous ses pages : il ajoute la page suivante (« Page 2 » pour un profil simple, qui devient « Nom/Page 1 »)
- [ ] « Add a page » sur un profil qui n'est pas affiché ne change pas ce qui est affiché sur le boîtier

## Liste des applications (profils par application)
- [ ] L'onglet « Application profiles » propose tout de suite toutes les applications qui ont une fenêtre ouverte (navigateur, éditeur, terminal...), sans avoir à passer dessus
- [ ] Ouvrir une application pendant que l'onglet est affiché la fait apparaître dans la liste sous quelques secondes
- [ ] Le nom choisi dans la liste fonctionne : passer sur cette application change bien le profil du boîtier

## Profils : vérifications croisées (fenêtre Profiles)
- [ ] Créer « Essai » (sans page), lui mettre une icône sur une touche, puis « Add a page » : le profil devient « Essai » avec 2 pages, l'icône est toujours sur la page 1
- [ ] Même chose avec « + » sous la grille sur un profil sans page : l'icône de la page 1 reste affichée
- [ ] Dupliquer une page (icône de copie de la page) : une page est ajoutée à la fin avec les mêmes touches et icônes
- [ ] Supprimer la page 2 d'un profil à 3 pages (Yes) : l'ancienne page 3 devient « Page 2 », le profil garde 2 pages
- [ ] Supprimer la seule page d'un profil refuse avec un message (il faut supprimer le profil)
- [ ] Tirer la page 3 au-dessus de la page 1 : les touches et icônes suivent la page, la numérotation reste 1, 2, 3
- [ ] Renommer, dupliquer, supprimer un profil à pages (icônes du titre) fonctionne, l'ordre de la liste est gardé
- [ ] Après chaque opération, quitter puis relancer l'application : la liste est identique et aucun profil vide parasite n'apparaît

## Molettes et connexion de l'appareil
- [ ] Tourner vite une molette dans un sens pendant 10 s (volume, luminosité) : aucun cran n'est perdu, le résultat est le même à chaque essai
- [ ] Alterner gauche et droite rapidement : chaque cran est pris en compte, sans retard par à-coups
- [ ] Utiliser l'appareil 10 minutes : l'interface n'affiche plus « rien n'est connecté » un instant
- [ ] Débrancher l'appareil : l'interface le signale en moins d'une seconde ; le rebrancher : il revient dans les 10 s avec ses icônes
- [ ] Dans le journal, les lignes « read failed » sont absentes en usage normal (quelques-unes isolées sont acceptables)
- [ ] Settings > Device > Knob compensation est à ×3 par défaut ; la grande molette (luminosité) avance nettement plus vite quand on la tourne en continu
- [ ] Un cran isolé après une pause d'une seconde et demie compte pour exactement un cran (10 % de luminosité)
- [ ] Passer la compensation à « Off (exact) » : on retrouve le comportement précédent
- [ ] Changer de sens en pleine rotation : le premier cran dans le nouveau sens compte pour un seul
- [ ] Après avoir trouvé le bon réglage (×2 à ×5), le garder : il reste après un redémarrage
- [ ] La petite molette gauche (luminosité) réagit à chaque série de crans, même avec la fenêtre réduite ou cachée dans la zone de notification
- [ ] Le curseur de luminosité des réglages suit la molette quand la fenêtre est ouverte
- [ ] Après des tours rapides, la luminosité affichée par le boîtier et celle du curseur sont identiques

## Copier / coller des touches
- [ ] Clic droit sur une touche occupée : Edit, Copy, Paste, Delete ; Paste est grisé tant que rien n'a été copié
- [ ] Copier une touche puis Paste sur une touche vide : la copie apparaît avec ses réglages et son icône
- [ ] Copier une touche puis Paste sur une touche occupée : l'ancienne action est remplacée par la copie
- [ ] Paste d'une touche sur elle-même ne change rien
- [ ] Ctrl+C puis Ctrl+V sur les touches fonctionnent comme le menu

## Aperçu de l'icône dans l'inspecteur
- [ ] Touche Time : l'icône sous la grille affiche l'heure en direct, comme la touche, et suit « Show Secs » / « Show Day » dès qu'on coche
- [ ] Touche CPU / GPU Temperature : l'icône sous la grille suit la température
- [ ] Choisir une icône personnalisée avec le menu de l'icône fonctionne toujours (le plugin ne l'écrase pas)

## Open et Website
- [ ] Touche Open avec Mystify.scr : l'économiseur d'écran se lance (plus de « This screen saver has no options »)
- [ ] Open/Display décoché : l'application s'ouvre réduite ; coché (par défaut) : elle s'ouvre normalement

## Hotkey (panneau)
- [ ] Le raccourci est centré dans son champ et s'écrit comme Stream Dock (L-Alt+3, R-Ctrl+A)
- [ ] La flèche sous le champ montre deux raccourcis de plus, envoyés l'un après l'autre
- [ ] Click envoie le raccourci à l'appui ; LongPress l'envoie quand la touche est maintenue 3 secondes, et ne fait rien en dessous
- [ ] Le réglage Click / LongPress est gardé après redémarrage
- [ ] Les champs de texte et les listes des autres panneaux sont centrés

## Cases à cocher et boutons radio des panneaux
- [ ] Hotkey : Click et LongPress montrent chacun un bouton rond, celui du mode choisi est rempli
- [ ] Open : « Open/Display » montre une case, cochée par défaut
- [ ] Close (Force close), Text et Password (envoi d'Entrée), Mouse event (Hold keys) : chaque case est visible, cochée ou non selon le réglage
- [ ] Les lignes sans libellé n'affichent plus de « : » seul
- [ ] Les boutons ronds Click / LongPress sont de petits ronds (pas de barres grises), comme dans Stream Dock, et se cochent au clic

## Super Hotkeys (profil Basic, touche « super »)
- [ ] La touche 7 est maintenant une action « Super Hotkeys » (plus « Simulate Input ») avec Shift+Win et la touche S
- [ ] Appuyer dessus ouvre l'outil de capture de Windows (Win+Maj+S)
- [ ] Dans Hotkey, la flèche ▾ cache la liste « Key » et les deux raccourcis supplémentaires ; elle les affiche d'un clic

## Switch Profile
- [ ] Le panneau ne propose qu'une liste Profile (les profils du boîtier sélectionné en bas à gauche, dans l'ordre de la fenêtre des profils), plus « (do nothing) »
- [ ] Choisir un profil puis appuyer sur la touche affiche ce profil ; un profil avec pages s'ouvre sur sa page 1
- [ ] Sans profil choisi, la touche ne fait rien et ne crée aucun profil vide
- [ ] Si le profil choisi a été supprimé ensuite, il apparaît « (missing) » dans la liste et la touche ne fait rien
- [ ] Sur une molette : « Dial press », « anticlockwise » et « clockwise » ont chacun leur liste
- [ ] Switch screen (Toolbox) ouvre le panneau « Projeter » de Windows

## En-tête du panneau de réglages
- [ ] Au-dessus des réglages, le titre indique d'où vient l'action : « Toolbox : Website », « OpenStreamDock : Switch Profile », « Operation Flow : Multi Action »

## Raccourcis envoyés par le plugin (Hotkey, Super Hotkeys, actions rapides)
- [ ] Display desktop (Win+D) affiche puis ré-affiche le bureau
- [ ] Notification (Win+N), Search bar (Win+S), Emoticons (Win+.) et Speech recognition (Win+H) ouvrent leur panneau
- [ ] Task Manager (Ctrl+Maj+Échap) ouvre le gestionnaire des tâches
- [ ] Mute, Lower the volume et Increase the volume changent le volume de Windows
- [ ] Super Hotkeys Win+Maj+S (touche « super » de Basic) ouvre l'outil de capture
- [ ] Hotkey Alt+1 / Alt+2 / Alt+3 (Basic) fonctionnent toujours
- [ ] Dans un jeu qui ignore les raccourcis normaux, une Super Hotkey passe (touches envoyées par code matériel)

## Perte de connexion du boîtier
- [ ] Si Windows coupe la lecture du boîtier (journal : « read failed » puis « reopening it »), l'interface ne montre plus « No devices detected » : le boîtier est rouvert sur place en quelques secondes, ses images reviennent et la luminosité est réappliquée
- [ ] Débrancher réellement le câble : « No devices detected » apparaît après environ 6 secondes d'échecs, puis le boîtier revient tout seul au rebranchement

## Capture d'écran (icône d'une touche)
- [ ] « Screen Capture » : l'écran se fige, le curseur est bien à l'endroit où l'on voit la loupe et la sélection (essayer sur chaque écran)
- [ ] La zone sélectionnée est exactement celle capturée (comparer avec l'icône obtenue)
- [ ] Échap ou clic droit annule et ramène la fenêtre principale

## Fonctions natives ajoutées (portage Stream Dock)
- [ ] Browser : Back (Alt+←), Forward (Alt+→), Refresh (Ctrl+R), Collect (Ctrl+D) dans Toolbox, avec leurs icônes
- [ ] Go to Page (groupe OpenStreamDock) : choisir « Page 2 » dans la liste, appuyer sur la touche affiche la page 2 du profil ; un numéro inexistant ne fait rien
- [ ] Page Indicator : la touche affiche « 1/3 » puis « 2/3 » quand on change de page ; décocher « Show the page number » retire le texte ; l'appuyer ne fait rien
- [ ] Device Sleep : l'appui éteint les écrans du boîtier ; un appui sur n'importe quelle touche les rallume avec les images
- [ ] Create Folder : un appui ouvre un profil vide avec une touche « Go back » en haut à gauche ; « Go back » revient au profil d'origine ; réappuyer sur Create Folder rouvre le même dossier avec son contenu
- [ ] Les profils de dossier (« __folder_… ») n'apparaissent pas dans la liste des profils ni dans Scene Shift
- [ ] UDP : n'existe pas dans cette version de Stream Dock (l'action est déclarée mais sans code) : non portée

## Retouches (Home page, dossiers, profils par application)
- [ ] Home page (Toolbox) ouvre ton navigateur par défaut (Vivaldi) et non Edge
- [ ] Create Folder puis Go back : le dossier s'ouvre (profil vide avec « Go back » en haut à gauche) et le retour ramène au profil d'origine
- [ ] Profils par application : la liste affiche « X225FRANC / Page 1 » et non « Page 1 » seul

## vMix et UDP (Toolbox)
- [ ] « vMix Shortcut » propose 13 fonctions (enregistrement, sortie externe, stream, serveur, mot de passe, MultiCorder, entrée précédente/suivante, redémarrage, capture de la sortie, touches A, B et H) et garde le choix
- [ ] Appuyer sur la touche envoie la bonne touche (1 à 9, 0, A, B, H) à vMix s'il est ouvert et que ses raccourcis sont réglés
- [ ] « UDP » a trois champs (IP Address, Port, Data) et envoie un paquet UDP à l'adresse : vérifier avec un écouteur (par exemple `nc -u -l 9000`) ; un port invalide n'envoie rien et n'écrit qu'un avertissement dans le journal

## GIF animés sur les touches
- [ ] Choisir un GIF avec « Replace » (ou le glisser sur l'aperçu) l'anime sur la touche de la grille, et il s'anime aussi sur le boîtier
- [ ] Un GIF de plus de 3 Mo reste une image fixe (première image) ; un GIF d'une seule image aussi
- [ ] Le délai entre deux images ne descend jamais sous 100 ms : pas de clignotement des écrans
- [ ] Changer de page, ou supprimer le GIF, arrête l'animation

## Bouton « Browse... » (Open et Close)
- [ ] Les panneaux Open et Close ont un bouton « Browse... » à droite du champ de chemin
- [ ] Il ouvre la fenêtre Windows de choix de fichier, au premier plan ; le fichier choisi remplit le champ et est enregistré
- [ ] Annuler la fenêtre ne change rien

## Options de cycle du Multi Action (Operation Flow)
- [ ] La fenêtre du Multi Action a une case « Open loop » ; cochée, elle affiche « Number of cycles » et « Loop delay »
- [ ] Avec 0 cycle, les actions se répètent jusqu'à un second appui sur la touche, qui arrête la boucle
- [ ] Avec 3 cycles, elles s'enchaînent trois fois puis s'arrêtent d'elles-mêmes
- [ ] Changer de page ou de profil arrête la boucle
- [ ] Sans « Open loop », le Multi Action se comporte comme avant

## Plugins de Stream Dock installés en plus
- [ ] Dans la liste d'actions apparaissent : Lyrics, Useful notes (memo), DateTime, Eat Gold Coins, Emoji, Time (h1time), Time Options, MusicalRhythm (deux), OBS Studio (18 actions), Emoticons, Pigment mixing, PR, Screensaver, Water tank
- [ ] Les actions de ces plugins se placent sur une touche et fonctionnent (au moins une par plugin)

## Traduction française
- [ ] Réglages > General > Language : « Français » traduit toute l'interface (réglages, fenêtre des profils, boîtes de dialogue, éditeur d'icône) ; plus aucun texte anglais visible
- [ ] Les noms et infobulles des actions (Raccourci, Site web, Ouvrir…) sont en français dans la liste de droite
- [ ] Les panneaux de réglage des actions (Hotkey, Open, Text, Switch Profile…) sont en français
- [ ] Les actions des plugins ajoutés restent dans leur langue d'origine : normal
- [ ] En passant en English, tout revient en anglais sans erreur

## Fond d'écran de plugin (setBackground) et GIF
- [ ] Un plugin qui envoie `setBackground` (ex. Screensaver, une fois l'écran de veille déclenché) étale son image sur les 6 touches (3 colonnes × 2 lignes) ; `stopBackground` rend les icônes du profil
- [ ] Pendant un fond d'écran, les icônes normales ne le recouvrent pas ; à la fin elles reviennent toutes seules
- [ ] Les événements propres à Stream Dock (Touch Bar, `getUserInfo`, etc.) ne produisent plus d'avertissement dans le journal
- [ ] Un GIF déposé sur une touche s'anime sur la grille ET sur le boîtier (la touche de test « UDP » à la position 4 de Basic / Page 3 affiche un cercle qui change de couleur toutes les 0,3 s)
- [ ] Un GIF choisi avec « Select local file » dans l'en-tête d'icône reste animé

## Touches figées (horloge bloquée) après un long moment
- [ ] Laisser l'application réduite plus d'une heure : la touche Time affiche toujours l'heure exacte, sans redémarrage
- [ ] Après une mise en veille ou une hibernation : les touches se redessinent et l'horloge repart

## Hotkey (refait d'après le code de Stream Dock)
- [ ] Hotkey en mode Click : le raccourci part une fois à l'appui
- [ ] Hotkey en mode LongPress : le raccourci reste enfoncé tant que la touche est tenue, avec répétition après 0,4 s (essayer avec une simple lettre dans le Bloc-notes : elle se répète), et se relâche avec la touche
- [ ] Hotkey Switch : deux touches Switch différentes alternent chacune de leur côté (avant, elles partageaient le même état)
- [ ] Une touche Hotkey n'envoie que le premier raccourci (les trois raccourcis ne servent qu'aux molettes : gauche, droite, appui)
- [ ] Win+L verrouille l'ordinateur au relâchement de la touche

## Molettes et Multi Action (d'après le code de Stream Dock)
- [ ] Molette « Page change » : tourner vite ne saute plus plusieurs pages, un seul changement par 100 ms (comme `triggerInterval`)
- [ ] Molette « Scene Shift » : tourner à droite passe à la scène suivante, à gauche à la précédente (même limite de 100 ms)
- [ ] Molette « Microphone » : tourner règle le volume du micro de 2 points par cran, appuyer coupe / remet le son
- [ ] « Action Toggle » (ancien « Multi Action LunBo ») : chaque appui lance l'action suivante
- [ ] « Carousel process » (LunBo) : la touche fait défiler ses images toute seule (1500 ms par défaut, champ « Durée de chaque image »), un appui lance celle affichée
- [ ] « Random Play » : chaque appui lance une des actions au hasard, jamais deux en même temps
- [ ] Molette « Mouse event », Turn: scroll the wheel : tourner fait défiler (vertical ou horizontal selon le bouton), le montant suit « Scroll amount »
- [ ] Molette « Mouse event », Turn: move the pointer : chaque cran déplace le pointeur de X / Y pixels, dans l'autre sens à gauche
- [ ] Molette « Mouse event » avec Ctrl coché : Ctrl reste enfoncé pendant qu'on tourne et se relâche 500 ms après le dernier cran (zoom fluide dans un navigateur)
- [ ] Molette « Mouse event », appui : clic (ou double clic) du bouton choisi (gauche, droit, milieu, roulette horizontale, précédent, suivant)
- [ ] Réimporter un profil Stream Dock qui contient des touches Toggle, LunBo ou Random : chacune retrouve son type (et non un Multi Action qui lance tout)
- [ ] Hotkey (touche, mode Click) : le champ « Executions » envoie le raccourci N fois à chaque appui (1 par défaut) ; il disparaît en mode LongPress

## Plugins web figés (horloge Time bloquée après une veille)
- [ ] Laisser l'ordinateur se mettre en veille, le réveiller : l'horloge Time se met à l'heure d'elle-même dans les 15 secondes qui suivent le réveil
- [ ] Les autres plugins web (Weather, Cosmetic Key, Screensaver) reprennent aussi sans relancer l'application
- [ ] Journal `OpenStreamDock.log` : la ligne « Webview plugin ... did not survive the sleep; restarting it » apparaît après un réveil où un plugin était figé
- [ ] Aucun redémarrage inutile en usage normal : pas de ligne « stopped responding » pendant plusieurs heures
- [ ] Après un réveil, les fenêtres cachées des plugins web existent toujours (Time, Weather, Cosmetic Key, Screensaver) : l'horloge se remet à l'heure, aucune ligne « could not be started again » dans le journal
- [ ] Le journal garde plusieurs heures d'historique (jusqu'à 5 Mo × 5 fichiers) au lieu de quelques minutes

// Settings page (SettingsPage.svelte) UI strings —— French
//
// Notes:
// - Technical identifiers (`pandoc` / `typst` / `PATH` / `API Key` / `Base URL` /
//   `RMS` / `MiB` / `token` / `Map-Reduce` / `KWS` / `ASR` / `LLM`, …) are kept
//   verbatim across all languages; there is nothing to translate.
// - `settings.savedWithWarnings` carries a `{n}` placeholder filled in at runtime.
// - `settings.noteWakeWordUsage` / `settings.noteWakeWordEngine` contain inline
//   `<strong>` markup rendered with `{@html}`; keep those two tags as they are.
export const settings: Record<string, string> = {
  // ── Chargement et notifications ──
  "settings.loading": "Chargement…",
  "settings.configSaved": "Paramètres enregistrés",
  "settings.unsavedLeave": "Cette page contient des paramètres non enregistrés. Les quitter les annulera. Quitter quand même ?",
  "settings.savedWithWarnings": "Enregistré, {n} avertissement(s)",
  "settings.savedWarningsTitle": "Afficher le détail des avertissements",
  "settings.confirmDeleteKey":
    "Supprimer cette API Key du trousseau de clés du système ? Les tâches associées échoueront immédiatement à l'authentification et elle ne pourra pas être récupérée.",
  "settings.keyStored": "Clé stockée dans le trousseau de clés du système",
  "settings.keyDeleted": "Clé supprimée",
  "settings.defaultWakeWord": "Nouveau mot de réveil",
  "settings.wakeWordItem": "Mot de réveil {n}",
  "settings.thresholdItem": "Sensibilité {n}",

  // ── Indications sur le regroupement interrupteurs / paramètres ──
  // Les interrupteurs prennent effet et sont écrits immédiatement ; les
  // paramètres attendent le bouton « Enregistrer » en bas.
  "settings.tagInstant": "Pris en compte immédiatement",
  "settings.tagPending": "Non enregistré",
  "settings.applied": "Appliqué",
  "settings.pendingHint": "Certains paramètres ne sont pas encore enregistrés — cliquez sur Enregistrer pour les sauvegarder.",
  "settings.noPendingHint": "Tous les paramètres sont enregistrés. Les modifications des interrupteurs s'appliquent immédiatement.",

  // ── Flux de traitement (en haut : les interrupteurs que l'on cherche d'abord) ──
  "settings.flow": "Flux de traitement",
  "settings.autoAsr": "Transcription automatique (mise en file juste après l'import)",
  "settings.autoLlm": "Résumé automatique (mis en file juste après la transcription)",
  "settings.chineseSimplified": "Convertir le chinois en simplifié",
  "settings.simplifyAll": "Transcriptions existantes",
  "settings.simplifyAllAction": "Convertir en simplifié",
  "settings.simplifyAllRunning": "Conversion…",
  "settings.simplifyAllConfirm": "Convertir les transcriptions existantes et les brouillons affinés en chinois simplifié ? Vos propres modifications ne seront pas touchées.",
  "settings.simplifyAllDone": "{n} transcriptions converties",
  "settings.hintSimplifyAll": "Transcription et texte affiné uniquement",
  "settings.hintFlow":
    "Les deux automatisations sont désactivées par défaut : les enregistrements et fichiers analysés sont seulement référencés. Cliquez sur Traiter dans la bibliothèque d'enregistrements pour tout traiter en une fois — les enregistrements non transcrits sont mis en file de transcription, ceux sans brouillon affiné sont mis en file de résumé. Activez la transcription automatique pour une mise en file juste après l'import ; le résumé automatique détermine si le résumé suit la transcription.",

  // ── Général ──
  "settings.general": "Général",
  "settings.uiLanguage": "Langue de l'interface",
  "settings.languageSystem": "Suivre le système",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "Thème",
  "settings.themeSystem": "Suivre le système",
  "settings.themeLight": "Clair",
  "settings.themeDark": "Sombre",
  "settings.recursiveScan": "Analyser les sous-dossiers récursivement",

  // ── Enregistrement ──
  "settings.recording": "Enregistrement",
  "settings.maxDurationSecs": "Durée maximale par enregistrement (secondes)",
  "settings.silenceThreshold": "Seuil de silence (RMS)",
  "settings.silenceWarnSecs": "Délai d'avertissement de silence (secondes)",

  // ── Archivage ──
  "settings.archive": "Archivage",
  "settings.archiveStrategy": "Stratégie d'archivage",
  "settings.archiveNone": "Ne pas archiver automatiquement",
  "settings.archiveCopy": "Copier uniquement",
  "settings.archiveMove": "Déplacer le fichier d'origine (les imports restent copiés)",
  "settings.archiveDir": "Dossier d'archivage",
  "settings.openArchiveDir": "Ouvrir le dossier d'archivage",
  "settings.hintArchive":
    "S'exécute après la réussite de l'affinage. La copie laisse un doublon dans assets/archive sous le dossier de données. Le déplacement ne s'applique qu'aux enregistrements réalisés dans l'application ; les fichiers importés ne sont jamais retirés de leur dossier d'origine. Un échec d'archivage n'affecte pas les comptes rendus — réessayez depuis la ligne développée dans la bibliothèque d'enregistrements.",

  // ── Mot de réveil ──
  "settings.wakeWord": "Mot de réveil",
  "settings.enable": "Activer",
  "settings.sensitivity": "Sensibilité",
  // Vérification du microphone : requise avant d'activer le mot de réveil
  "settings.kwsMicCheck": "Vérification du microphone",
  "settings.kwsMicCheckAction": "Vérifier le microphone",
  "settings.kwsMicChecking": "Vérification…",
  "settings.kwsMicOk": "microphone disponible",
  "settings.kwsMicFail": "microphone indisponible",
  "settings.kwsNeedMic":
    "Le microphone doit réussir la vérification avant d'activer le mot de réveil — les commandes sont captées par le microphone, elles n'arriveraient donc jamais si l'appareil est inutilisable.",
  "settings.commandWindowMs": "Fenêtre de commande (ms)",
  "settings.hintCommandWindow":
    "Après le réveil, les commandes « Démarrer »/« Arrêter » sont acceptées pendant cette fenêtre",
  "settings.cooldownMs": "Délai de refroidissement (ms)",
  "settings.playSound": "Jouer un son d'alerte",
  "settings.showPopup": "Afficher la fenêtre principale au mot de réveil",
  "settings.addWakeWord": "Ajouter un mot de réveil",
  "settings.noteWakeWordUsage":
    "Les mots de réveil doivent éviter le vocabulaire courant des réunions. « Démarrer » et « Arrêter » reviennent bien trop souvent en réunion pour convenir comme mots de réveil ; ils servent ici uniquement de <strong>mots de commande</strong>, vous devez donc d'abord réveiller l'application puis donner la commande.",
  "settings.noteWakeWordEngine":
    "Les mots de réveil doivent éviter le vocabulaire courant des réunions. « Démarrer » et « Arrêter » reviennent bien trop souvent en réunion ; ils servent donc uniquement de <strong>mots de commande</strong> — prononcez d'abord le mot de réveil, puis donnez la commande dans la fenêtre de commande.",

  // ── ASR distant / LLM / stockage vectoriel : libellés communs ──
  "settings.baseUrl": "Base URL",
  "settings.model": "Modèle",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "Défini (saisissez pour remplacer)",
  "settings.keyPlaceholderUnset": "Non défini",

  // ── Modèle ASR ──
  "settings.remoteAsr": "Modèle ASR",
  "settings.timeoutSecs": "Délai d'expiration (secondes)",

  // ── LLM ──
  "settings.temperature": "Température",
  "settings.maxOutputTokens": "Tokens de sortie max.",
  "settings.mapThresholdTokens": "Seuil Map-Reduce (tokens)",
  "settings.hintMapReduce": "Au-delà de cette valeur, les textes longs passent en Map-Reduce",

  // ── Tâches ──
  "settings.tasks": "Tâches",
  "settings.concurrency": "Concurrence maximale",
  "settings.hintConcurrency": "Pris en compte après redémarrage de l'application",
  "settings.maxRetry": "Nombre maximal de tentatives",
  "settings.chunkMaxMib": "Taille maximale des segments (MiB)",
  "settings.hintChunkMaxMib": "La limite distante est de 25 MiB — gardez une marge",
  "settings.chunkOverlapSecs": "Chevauchement des segments (secondes)",
  "settings.taskTimeoutSecs": "Délai d'expiration des tâches (s)",
  "settings.hintTaskTimeout": "Délai d'expiration strict pour une tentative de tâche ; à l'expiration, elle est interrompue et marquée en échec afin qu'une tâche bloquée ne monopolise pas toute la concurrence.",

  // ── Fenêtre et zone de notification ──
  "settings.windowAndTray": "Fenêtre et zone de notification",
  "settings.trayEnabled": "Activer la zone de notification",
  "settings.trayOn": "Zone de notification activée",
  "settings.trayOff": "Zone de notification désactivée",
  "settings.hintTray": "Si désactivée, aucune icône n'est enregistrée dans la zone de notification ; fermer ou réduire la fenêtre ne la masquera pas dans la zone de notification.",
  "settings.closeToTray": "Réduire dans la zone de notification à la fermeture",
  "settings.hintKeepRunning": "La réduction dans la zone de notification à la fermeture maintient l'application en arrière-plan ; le mot de réveil et les raccourcis globaux nécessitent que l'application reste en cours d'exécution",
  "settings.minimizeToTray": "Réduire dans la zone de notification",
  "settings.hintMinimizeToTray": "Cliquer sur Réduire masque la fenêtre dans la zone de notification au lieu de la barre des tâches ; activez d'abord la zone de notification",
  "settings.autostart": "Démarrer dans la zone de notification à l'ouverture de session",
  "settings.hintAutostart": "Démarre en arrière-plan après votre connexion à Windows ; activez d'abord la zone de notification. Désactiver l'interrupteur principal de la zone de notification désactive aussi cette option",

  // ── Raccourcis globaux ──
  "settings.shortcuts": "Raccourcis globaux",
  "settings.shortcutsEnabled": "Activer les raccourcis globaux",
  "settings.shortcutsHint": "Fonctionnent même lorsque la fenêtre n'a pas le focus, p. ex. CommandOrControl+Shift+R",
  "settings.shortcutRecord": "Démarrer / arrêter l'enregistrement",
  "settings.shortcutKws": "Activer/désactiver l'écoute du mot de réveil",
  "settings.shortcutSilence": "Insérer un marqueur de silence",
  "settings.shortcutPlaceholder": "Laisser vide pour dissocier",
  "settings.shortcutsFailed": "Ces raccourcis n'ont pas pu être enregistrés :",
  "settings.shortcutDuplicate": "Doublon d'un autre raccourci",
  "settings.shortcutRejected": "Rejeté par le système : {reason}",

  // ── Moteur de mot de réveil ──
  "settings.wakeEngine": "Moteur de mot de réveil",
  "settings.kwsModelMissingTitle": "Dossier du modèle KWS introuvable : ",
  "settings.kwsModelMissingHint":
    "Téléchargez le modèle KWS chinois pour sherpa-onnx (encoder/decoder/joiner/tokens) et placez-le dans ce dossier.",

  // ── Diarisation des locuteurs ──
  "settings.diarization": "Diarisation des locuteurs",
  "settings.diarizationModelMissingTitle": "Modèle de diarisation introuvable : ",
  "settings.diarizationModelMissingHint":
    "Nécessite un modèle de segmentation pyannote et un modèle d'embedding 3D-Speaker (tous deux en .onnx).",
  "settings.noteDiarization":
    "Les résultats de diarisation sont associés aux segments de la transcription par chevauchement temporel (les segments qui se chevauchent à moins de 30 % ne sont pas annotés pour éviter les faux positifs liés aux interruptions). Vous pouvez lancer la diarisation d'un seul enregistrement depuis la page Bibliothèque.",

  // ── Modèle d'embedding ──
  "settings.vectorKb": "Modèle d'embedding",
  "settings.vectorDimension": "Dimension vectorielle",
  "settings.hintRebuildIndex": "Changer de modèle nécessite de reconstruire l'index",
  "settings.topK": "Nombre de résultats à récupérer",
  "settings.kbProvider": "Source d'embedding",
  "settings.kbProviderRemote": "API distante",
  "settings.kbProviderLocal": "Plugin local",
  "settings.kbLocalPlugin": "Modèle d'embedding local",
  "settings.kbLocalPluginAuto": "Automatique (premier plugin utilisable)",
  "settings.kbLocalNoPlugin":
    "Aucun plugin d'embedding local utilisable pour le moment. Suivez les étapes de la page Plugins pour installer llama-embedding et un modèle GGUF.",
  "settings.hintKbLocal":
    "Entièrement hors ligne : llama.cpp s'exécute en sous-processus et charge un modèle GGUF local. Les vecteurs locaux et distants ne sont pas interchangeables ; vous devez donc reconstruire l'index après le changement.",
  "settings.hintKbRemote":
    "Appelle un point de terminaison /v1/embeddings compatible OpenAI. Les vecteurs distants et locaux ne sont pas interchangeables ; vous devez donc reconstruire l'index après le changement.",

  // ── Moteur de transcription (choix du fournisseur, comme la KB vectorielle) ──
  "settings.asrProvider": "Moteur de transcription",
  "settings.asrProviderRemote": "API distante",
  "settings.asrProviderLocal": "ASR par plugin local",
  "settings.asrLocalPlugin": "Plugin ASR local",
  "settings.asrLocalPluginAuto": "Automatique (premier plugin utilisable)",
  "settings.asrLocalNoPlugin":
    "Aucun plugin ASR local utilisable pour le moment. Suivez les étapes de la page Plugins pour installer whisper-local et son fichier de modèle.",
  "settings.hintAsrLocal":
    "Entièrement hors ligne : invoque le plugin local whisper-cli sur l'audio. Une fois Local sélectionné, l'API distante ne participe plus à la transcription.",
  "settings.hintAsrRemote":
    "Appelle un point de terminaison /v1/audio/transcriptions compatible OpenAI. Les échecs distants ne basculent PAS vers le local ; revenez manuellement en Local si nécessaire.",

  // ── Page Modèles ──
  "models.lead":
    "Les modèles cloud et les identifiants API se configurent ici. Enregistrez en bas après modification ; les clés API sont écrites séparément dans le trousseau de clés du système et ne sont jamais enregistrées dans le fichier de configuration.",

  // ── Export ──
  "settings.export": "Export",
  "settings.pandocPath": "Chemin de pandoc",
  "settings.exportDefaultDir": "Dossier d'export par défaut",
  "settings.exportDefaultDirPlaceholder": "Vide = dossier exports dans le dossier de données",
  "settings.exportDefaultDirChoose": "Choisir un dossier…",
  "settings.exportDefaultDirClear": "Utiliser le chemin par défaut",
  "settings.placeholderPandocPath": "Utilisé lorsque pandoc est introuvable dans le PATH",
  "settings.pdfEngine": "Moteur PDF",
  "settings.pdfEngineAuto": "Automatique (préférer typst)",
  "settings.pdfEngineFromPlugin": "plugin : {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "Aucun moteur PDF détecté — export PDF indisponible",
  "settings.defaultExporter": "Plugin d'export par défaut",
  "settings.defaultExporterNone": "Aucun plugin (style pandoc par défaut)",
  "settings.exporterBundled": "intégré",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "pandoc introuvable : seul le Markdown peut être exporté, les autres formats sont indisponibles.",

  // ── Badges de statut ──
  "settings.enabled": "Activé",
  "settings.disabled": "Désactivé",
  "settings.modelReady": "Modèle prêt",
  "settings.modelMissing": "Modèle manquant",

  // ── Boutons d'action ──
  "settings.save": "Enregistrer",
  "settings.delete": "Supprimer",
  "settings.saveConfig": "Enregistrer les paramètres",

  // ── Notes ──
  "settings.noteKeychain":
    "Les clés sont écrites dans le trousseau de clés du système (Windows Credential Manager / macOS Keychain / Linux Secret Service) ; aucun texte en clair n'est jamais conservé dans le fichier de configuration ou la base de données.",

  // ---- Vérification de l'environnement ----
  "settings.environmentTitle": "Vérification de l'environnement",
  "settings.environmentRecheck": "Vérifier à nouveau",

  // ---- Nettoyage du stockage (fichiers temporaires / en cache) ----
  "settings.storageCleanup": "Nettoyer le stockage",
  "settings.storageBusyLabel": "Nettoyage…",
  "settings.storageBusy": "{n} tâche(s) en cours. Attendez qu'elles se terminent avant de nettoyer.",
  "settings.storageNothing": "Aucun fichier temporaire à nettoyer.",
  "settings.storageConfirm": "Libérer environ {size} de fichiers temporaires (enregistrements et transcriptions intacts). Continuer ?",
  "settings.storageDone": "Nettoyage terminé, {size} libérés.",
  "settings.storageDonePartial": "{size} libérés ; {n} élément(s) n'ont pas pu être nettoyés.",
  "settings.storageCat.serverLogs": "Journaux du serveur d'embedding local",
  "settings.storageCat.asrProbe": "Audio de test de transcription",
  "settings.storageCat.exportTmp": "Dossiers temporaires d'export",
  "settings.storageCat.asrStage": "Dossier de préparation de la transcription",
  "settings.storageCat.chunks": "Segments audio résiduels",
  "settings.environmentPdfEngine": "Moteur PDF",
  "settings.environmentCjkFont": "Police CJK",
  "settings.environmentMic": "Microphone",
  "settings.environmentMicUnavailable": "Capture indisponible",
  "settings.micNoSignal": "S'ouvre, mais aucun signal sonore",
  "settings.environmentMicOpenSettings": "Ouvrir les paramètres du microphone",
  "settings.environmentNotInstalled": "Non installé",
  "settings.environmentNotDetected": "Non détecté",
  "settings.environmentFfmpegOptional": " (facultatif — l'audio est décodé par le décodeur intégré, rien ne casse sans lui)",
  "settings.environmentFfmpegBroken": "Trouvé mais ne peut pas s'exécuter",
  "settings.environmentPdfEngineRecommended": " (typst recommandé)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc est distribué sous licence GPL v2+ ; l'intégrer à l'installateur déclencherait l'obligation de mise à disposition des sources ; les utilisateurs l'installent eux-mêmes et l'application se contente de le détecter et de l'invoquer. Sans police CJK, le texte chinois du PDF **disparaîtra entièrement** (sans se transformer en caractères illisibles) ; l'export vérifie donc sa présence au préalable.",
  "settings.pandocSourcePath": "(depuis le PATH)",
  "settings.pandocSourceConfigured": "(depuis un chemin personnalisé)",
  "settings.pandocSourcePlugin": "(depuis le plugin intégré)",

  // ---- Page Paramètres des modèles : test de connexion et désactivation ----
  "models.testAction": "Tester la connexion",
  "models.testing": "Test…",
  "models.testOk": "Connexion OK",
  "models.testFail": "Échec de la connexion",
  "models.asrDisabledHint": "Si désactivé, la transcription est indisponible (ni le local ni le distant ne s'exécute).",
  "models.llmDisabledHint": "Si désactivé, les résumés automatiques sont ignorés sans mise en file ; un clic sur Résumer signale manuellement que le LLM est désactivé dans les paramètres des modèles.",
  "models.kbDisabledHint": "Si désactivé, l'accès aux questions-réponses de la base de connaissances est indisponible ; les données d'index existantes sont conservées.",
  "settings.recycleRetention": "Durée de conservation dans la corbeille",
  "settings.hintRecycleRetention": "Les enregistrements, transcriptions et comptes rendus supprimés vont d'abord dans la corbeille de l'application ; à l'expiration ou après vidage manuel, ils sont déplacés dans la corbeille du système et jamais supprimés définitivement.",
  "settings.recycleDays7": "7 jours (une semaine)",
  "settings.recycleDays30": "30 jours (un mois)",
  "settings.recycleDays90": "90 jours (un trimestre)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "La langue de l'interface sert aussi à la sortie du résumé, du peaufinage et des questions-réponses. SenseVoice local ne prend en charge que le chinois, l'anglais, le japonais, le coréen et le cantonais ; les autres langues basculent en détection automatique. Les modèles d'embedding locaux sont optimisés pour le chinois, la recherche dans la base de connaissances dans d'autres langues peut donc être limitée.",
};

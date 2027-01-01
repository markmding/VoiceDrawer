// Plugins page (PluginsPage.svelte) UI strings —— French
//
// Notes:
// - Les identifiants techniques et noms propres tels que `pandoc`, `whisper.cpp`,
//   `MIT`, `GPL`, `Lua`, `typst` et `ASR` restent tels quels.
// - Les espaces réservés `{path}`, `{model}`, `{manifest}`, `{filter}`, `{dir}`,
//   `{modelsDir}`, `{exampleDir}` et `{example}` sont remplacés par des chemins,
//   noms de dossiers et noms de fichiers : ne pas traduire leur valeur.
// - Les clés `localAsrStepDownload*` (et les clés `exporterStepPandoc*`)
//   fonctionnent avec un lien `<a>` externe : préfixe → texte du lien → suffixe.
//   Les concaténer dans cet ordre sans répéter le texte du lien.
export const plugins: Record<string, string> = {
  // ── Titres des panneaux ──
  "plugins.localAsrTitle": "Plugin ASR local",
  "plugins.localEmbeddingTitle": "Plugin d'embedding local",
  "plugins.exporterTitle": "Plugins d'export (pandoc)",

  // ── Boutons ──
  "plugins.refresh": "Actualiser",

  // ── Plugin ASR local : état vide ──
  "plugins.localAsrEmpty": "Aucun plugin ASR local installé pour le moment.",
  // Étape 1 : préfixe / texte du lien / suffixe
  "plugins.localAsrStepDownloadPrefix": "Téléchargez l'archive pour votre plateforme depuis",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "(environ 8 Mo sous Windows x64, environ 10 Mo sous Linux x64)",
  // Étape 2 : {path} = dossier d'installation du plugin, p. ex. plugins/asr/<id>/
  "plugins.localAsrStepExtract": "Décompressez-la dans {path} (dossier du programme ou dossier de données ; les deux sont analysés, le dossier du programme a priorité)",
  // Étape 3 : {model} = nom du fichier de modèle, {modelsDir} = nom du dossier des modèles
  "plugins.localAsrStepModel":
    "Téléchargez le modèle (p. ex. {model}, environ 148 Mo) et placez-le dans {modelsDir} sous le dossier du plugin",
  // Étape 4 : {manifest} = nom du fichier manifeste, {exampleDir} = dossier d'implémentation de référence
  "plugins.localAsrStepManifest":
    "Placez {manifest} dans le même dossier ; voir {exampleDir} pour une implémentation de référence",
  "plugins.localAsrNote":
    "L'application n'embarque ni les binaires ni les modèles whisper : les modèles sont volumineux et, bien que whisper.cpp soit sous licence MIT, les binaires précompilés doivent être obtenus séparément. Le plugin s'exécute dans un processus séparé : un plantage n'affecte donc jamais l'application.",

  // ── Plugin d'embedding local : état vide ──
  "plugins.localEmbeddingEmpty": "Aucun plugin d'embedding local installé pour le moment.",
  "plugins.localEmbeddingStepDownloadPrefix": "Téléchargez l'archive pour votre plateforme depuis",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "(sous Windows, choisissez le paquet win-x64 incluant les DLL ; après décompression, les DLL doivent se trouver à côté de l'exécutable)",
  "plugins.localEmbeddingStepExtract": "Décompressez-la dans {path} (dossier du programme ou dossier de données ; les deux sont analysés, le dossier du programme a priorité)",
  "plugins.localEmbeddingStepModel": "Placez le modèle GGUF dans {modelsDir} sous le dossier du plugin",
  "plugins.localEmbeddingStepManifest":
    "Placez {manifest} dans le même dossier ; voir {exampleDir} pour une implémentation de référence",
  "plugins.localEmbeddingNote":
    "L'application n'embarque ni llama.cpp ni les modèles GGUF (les modèles pèsent des centaines de Mo). Le plugin s'exécute dans un processus séparé : un plantage n'affecte donc jamais l'application. Sous Windows, gardez le chemin du plugin en ASCII pur : llama.cpp peut échouer à ouvrir des chemins contenant des caractères non ASCII.",

  // ── Plugins d'export : pandoc est une dépendance obligatoire ──
  "plugins.pandocMissingBadge": "non installé",
  "plugins.envChecking": "Vérification de l'environnement d'export…",
  "plugins.envProbeFailed": "Échec de la vérification de l'environnement",
  "plugins.envRetry": "Vérifier à nouveau",
  "plugins.envProbeTimeout": "La vérification de l'environnement d'export a expiré. Veuillez réessayer.",
  "plugins.pluginListTimeout": "Le chargement de la liste des plugins a expiré. Veuillez réessayer.",
  "plugins.pandocMissingHint":
    "Les plugins d'export ne sont que des filtres de style Lua pour pandoc ; sans pandoc, aucun export n'est possible.",
  "plugins.pandocInstallLink": "Guide d'installation de pandoc",
  "plugins.exporterEmpty": "Aucun plugin d'export disponible pour le moment.",
  "plugins.exporterStepPandocPrefix": "Installez d'abord",
  "plugins.exporterStepPandocLink": "pandoc (≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    ": sous Windows, utilisez winget install JohnMacFarlane.Pandoc ou l'installateur officiel ; sous macOS, brew install pandoc ; sous Linux, apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "Placez le dossier du plugin d'export sous {path} (le dossier du programme ou celui des données est analysé)",
  "plugins.exporterStepReference":
    "Le dossier doit contenir manifest.json et filter.lua ; voir {exampleDir} pour un modèle",
  "plugins.exporterStepPdf":
    "L'export PDF nécessite en plus un moteur PDF pour pandoc (typst recommandé) et des polices CJK — sans polices, le texte chinois disparaît silencieusement du PDF",
  "plugins.exporterNote":
    "L'application n'embarque pas pandoc : pandoc est sous GPL v2+ et son intégration déclencherait l'obligation de mise à disposition des sources. Le plugin n'est qu'un filtre de style ; après avoir installé pandoc, cliquez sur Actualiser — aucun redémarrage n'est nécessaire.",

  // ── Colonnes des tableaux ──
  "plugins.columnName": "Nom",
  "plugins.columnSource": "Source",
  "plugins.columnVersion": "Version",
  "plugins.columnType": "Type",
  "plugins.columnCapabilities": "Capacités",
  "plugins.columnModelId": "ID du modèle",
  "plugins.columnDimension": "Dimension",
  "plugins.columnSupportedFormats": "Formats pris en charge",
  "plugins.columnDescription": "Description",
  "plugins.columnStatus": "Statut",
  "plugins.columnRuntime": "Runtime",
  "plugins.columnLanguages": "Groupes de langues",

  // ── Plugin OCR local : liste, état vide et essai sur une image ──
  "plugins.localOcrTitle": "Plugins OCR locaux",
  "plugins.localOcrEmpty": "Aucun plugin OCR local installé pour le moment.",
  "plugins.localOcrStepExtract":
    "Décompressez le paquet du plugin OCR dans {path} (dossier du programme ou dossier de données ; les deux sont analysés, le dossier du programme a priorité)",
  "plugins.localOcrStepManifest":
    "Le dossier du plugin doit contenir {manifest}, les configurations de langue et les modèles ; voir {exampleDir} pour une référence",
  "plugins.localOcrNote":
    "L'application n'embarque pas de moteur OCR : PaddleOCR-json s'exécute dans un processus séparé, un plantage n'affecte donc jamais l'application. La première version ne prend en charge que Windows x64 et nécessite un processeur de classe AVX (les anciens Pentium / Celeron / Atom ne sont pas garantis). L'analyse de PDF des bibliothèques de documents n'est pas encore connectée et les résultats d'essai ne sont pas écrits dans la bibliothèque.",
  "plugins.ocrTrialTitle": "Essayer la reconnaissance",
  "plugins.ocrTrialHint": "Choisissez une image locale pour essayer ; le résultat n'est pas écrit dans la bibliothèque.",
  "plugins.ocrPluginLabel": "Plugin",
  "plugins.ocrLanguageLabel": "Langue de reconnaissance",
  "plugins.ocrPickImage": "Choisir une image",
  "plugins.ocrNoImage": "Aucune image choisie",
  "plugins.ocrRecognize": "Reconnaître",
  "plugins.ocrRecognizing": "Reconnaissance…",
  "plugins.ocrSelectImageFirst": "Veuillez d'abord choisir une image.",
  "plugins.ocrNoUsablePlugin":
    "Aucun plugin OCR utilisable : vérifiez l'exécutable, les configurations de modèle et le runtime.",
  "plugins.ocrImageFilterName": "Images",
  "plugins.ocrResultTitle": "Résultat de la reconnaissance",
  "plugins.ocrEmptyResult": "Aucun texte reconnu.",
  "plugins.ocrElapsed": "Durée écoulée : {ms} ms",
  "plugins.ocrLineMeta": "Ligne {index} · score {score}",
  "plugins.ocrLineBox": "Boîte {box}",
  "plugins.ocrLanguageChinese": "Chinois simplifié",
  "plugins.ocrLanguageChineseCht": "Chinois traditionnel",
  "plugins.ocrLanguageEnglish": "Anglais",
  "plugins.ocrLanguageJapanese": "Japonais",
  "plugins.ocrLanguageKorean": "Coréen",
  "plugins.ocrLanguageCyrillic": "Cyrillique",

  // ── Plugins de moteur PDF (le runtime de --pdf-engine de Pandoc) ──
  "plugins.localPdfEngineTitle": "Plugins de moteur PDF",
  "plugins.localPdfEngineEmpty": "Aucun plugin de moteur PDF installé pour le moment.",
  "plugins.localPdfEngineStepExtract":
    "Décompressez le paquet du plugin de moteur PDF dans {path} (dossier du programme ou dossier de données ; les deux sont analysés, le dossier du programme a priorité)",
  "plugins.localPdfEngineStepManifest":
    "Placez {manifest} dans le dossier du plugin : le type doit être pandoc-pdf-engine, pandoc_engine est la clé canonique du moteur (typst est pris en charge en premier) et entry pointe vers l'exécutable ; voir {exampleDir} pour une référence",
  "plugins.localPdfEngineNote":
    "L'application n'embarque pas de moteur PDF : Typst est pris en charge en premier (installez-le sur le système ou utilisez le paquet intégré qui l'inclut). Les plugins ont priorité sur un moteur du même nom dans le PATH ; si plusieurs plugins déclarent le même moteur, l'application signale un conflit au lieu d'en choisir un silencieusement selon l'ordre d'analyse. Le paquet intégré utilise toujours les polices CJK du système.",

  // ── Source du plugin ──
  "plugins.sourceBundled": "Fourni avec l'application",
  "plugins.sourceUser": "Utilisateur",

  // ── Source du runtime (paquet du plugin ou runtime) ──
  "plugins.runtimeSystem": "Système",
  "plugins.runtimeBundled": "Intégré",
  "plugins.runtimeSystemHint":
    "Appelle un programme installé sur le système (whisper-cli / pandoc dans le PATH) ; paquet minimal par défaut",
  "plugins.runtimeBundledHint":
    "Inclut le runtime dans le paquet du plugin ; aucune installation système nécessaire (paquet plus complet)",

  // ── Badges de statut ──
  "plugins.statusReady": "Prêt",
  "plugins.statusExecutableMissing": "Exécutable manquant",
  "plugins.statusModelMissing": "Modèle manquant",
  "plugins.statusPandocMissing": "pandoc manquant",
  "plugins.columnPdfEngineKey": "Clé du moteur",
  "plugins.columnEntry": "Point d'entrée",

  // ── Vérification de l'environnement d'export ──
};

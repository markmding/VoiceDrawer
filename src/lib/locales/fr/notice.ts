// Backend notices (`UserNotice`) — French
//
// Keys are mapped from backend codes by `src/lib/warnings.svelte.ts`.
// Technical identifiers (pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL, …) stay verbatim.
export const notice: Record<string, string> = {
  // ── Config validation ──
  "notice.config.concurrencyZero": "La concurrence des tâches est à 0 — les tâches ne peuvent pas s'exécuter",
  "notice.config.chunkMaxZero": "La taille maximale des segments est à 0 — le découpage échouera",
  "notice.config.asrBaseUrlEmpty": "L'URL de base (Base URL) de l'ASR distant est vide",
  "notice.config.llmBaseUrlEmpty": "L'URL de base (Base URL) du LLM est vide",
  "notice.config.kwsNoWakeWords": "L'écoute du mot de réveil est activée mais aucun mot de réveil n'est défini",
  "notice.config.kwsThresholdMismatch":
    "Le nombre de mots de réveil et de réglages de sensibilité diffère ; les valeurs par défaut combleront les manques",

  // ── Config read/write ──
  "notice.config.readFailed": "Impossible de lire le fichier de configuration ; les valeurs par défaut sont utilisées : {error}",
  "notice.config.parseFailed": "Le fichier de configuration est mal formé ; les valeurs par défaut sont utilisées : {error}",
  "notice.config.backedUp": "Le fichier d'origine a été sauvegardé sous {path}",
  "notice.config.backupFailed":
    "Impossible de sauvegarder le fichier d'origine ({error}) ; il reste en place et sera écrasé à la prochaine sauvegarde",
  "notice.config.migrated":
    "Paramètres mis à niveau : la transcription et le résumé automatiques sont désormais désactivés par défaut. Utilisez « Traiter » sur une bibliothèque d'enregistrements pour des traitements par lot.",

  // ── Export environment ──
  "notice.export.customPandocMissing":
    "Le chemin pandoc personnalisé n'existe pas ({path}) ; utilisation de pandoc trouvé dans le PATH",
  "notice.export.pluginPandoc":
    "Utilisation du pandoc fourni avec le plugin d'export (pas celui du système). Installer pandoc sur le système est recommandé pour une meilleure compatibilité.",
  "notice.export.pandocMissing":
    "pandoc est introuvable. Installez-le pour activer l'export docx / pdf / html (l'export md fonctionne toujours).",
  "notice.export.pandocOld":
    "pandoc {version} est ancien ; la mise à niveau vers 3.0+ est recommandée (le moteur Typst et les indications de polices CJK nécessitent la 3.x)",
  "notice.export.noPdfEngine":
    "Aucun moteur PDF utilisable trouvé (typst recommandé) ; l'export PDF est indisponible",
  "notice.export.pdfEngineConflict":
    "Le moteur PDF {engine} est revendiqué par plusieurs plugins ({plugins}) ; le moteur est ignoré. N'en gardez qu'un seul.",
  "notice.export.pdfEngineRuntimeMissing":
    "Le moteur PDF {engine} du plugin {plugin} est indisponible : l'exécutable est manquant ({path})",
  "notice.export.noCjkFont":
    "Aucune police CJK détectée ; le texte chinois des PDF pourrait s'afficher en blanc (pas en caractères illisibles)",

  // ── Export result ──
  "notice.export.cjkFontMissing":
    "Aucune police CJK système détectée : le texte chinois du PDF pourrait disparaître entièrement. Installez une police Noto CJK et réessayez.",
  "notice.export.verifyFailed":
    "Impossible de vérifier le texte chinois du PDF (échec de pdftotext) : {detail}",
  "notice.export.verifyNoPdftotext":
    "Impossible de vérifier le texte chinois du PDF : pdftotext (poppler) n'est pas installé. Si le chinois manque à l'ouverture, installez une police CJK et exportez à nouveau.",
  "notice.export.verifyError": "Impossible de vérifier le texte chinois du PDF : {detail}",

  // ── Command errors (error.*) ──
  "error.library.pathMissing": "Le dossier n'existe pas : {path}",
  "error.library.pathInvalid": "Impossible de résoudre le chemin du dossier : {path}",
  "error.library.pathNotDir": "Ce n'est pas un dossier : {path}",
  "error.library.pathOverlap":
    "Ce dossier chevauche la bibliothèque activée « {name} » (même dossier ou sous-dossier). Retirez d'abord l'un des deux, sinon les mêmes fichiers seraient importés et transcrits deux fois.",
  "error.library.notFound": "Bibliothèque d'enregistrements introuvable : {id}",
  "error.database.locked": "La base de données est temporairement indisponible. Veuillez réessayer.",
  "error.database.queryFailed": "Impossible de lire les données locales. Veuillez réessayer : {detail}",
  "error.export.transcriptMissing": "La transcription n'existe pas ; elle a peut-être été supprimée",
  "error.export.pluginMissing": "Plugin d'export introuvable : {id}",
  "error.export.pandocMissing":
    "pandoc est introuvable. Installez-le et réessayez (l'export md fonctionne toujours).",
  "error.task.notCancellable":
    "La tâche n'existe pas ou est déjà terminée ; elle ne peut pas être annulée",
  "error.task.notSuspendable":
    "La tâche n'existe pas ou est déjà en cours ; elle ne peut pas être suspendue",
  "error.task.notResumable":
    "La tâche n'existe pas ou n'est pas suspendue ; elle ne peut pas être reprise",
  "error.task.notDeletable":
    "La tâche n'existe pas ou est en cours d'exécution (annulez-la d'abord)",
  "error.task.stillRunning":
    "La tâche est toujours en cours ; attendez qu'elle se termine avant de réessayer",
  "error.task.notRetryable": "La tâche n'existe pas, ou est encore en file ou en cours",
  "error.recording.archiveDisabled":
    "La stratégie d'archivage est réglée sur « ne pas archiver automatiquement »",
  "error.kb.disabled": "La base de connaissances est désactivée dans les paramètres Modèles",
  "error.llm.disabled": "Le LLM est désactivé dans les paramètres Modèles",
  "error.transcript.noText":
    "Il n'y a pas encore de texte à résumer. Transcrivez ou modifiez-le d'abord.",
  "error.transcript.notFound": "La transcription n'existe pas ; elle a peut-être été supprimée",
  "error.transcript.noRecording":
    "Cette transcription n'est liée à aucun enregistrement ; elle ne peut pas être résumée",
  "error.transcript.emptyTitle": "Le titre ne peut pas être vide",
  "error.secret.notFound": "Le secret n'existe pas",
  "error.secret.unavailable": "Le trousseau de clés du système est indisponible : {detail}",
  "error.secret.failed": "Échec de l'opération sur le trousseau de clés : {detail}",
  "error.diarization.modelMissing":
    "Dossier du modèle de diarisation des locuteurs introuvable. Emplacements recherchés : {paths}",
  "error.diarization.noTranscript":
    "Cet enregistrement n'a pas encore de transcription ; la diarisation ne peut pas s'exécuter",
  "error.diarization.decodeFailed":
    "Cet enregistrement ne peut pas servir à la diarisation (normalisez d'abord l'audio) : {detail}",
  "error.recording.notFound": "Enregistrement introuvable : {uuid}",
  "error.docs.changedDuringProcess":
    "Le document a changé pendant sa synthèse. Le résultat a été ignoré ; veuillez réessayer.",
  "error.llmTemplate.missingPlaceholder":
    "Il manque le marqueur {placeholder} dans le modèle de prompt. Ajoutez-le au prompt utilisateur avant d'enregistrer.",
  "notice.kb.syncFailed":
    "La synchronisation en arrière-plan de la base de connaissances a échoué ; elle a été remise en file pour une nouvelle tentative automatique ultérieure : {error}",
};

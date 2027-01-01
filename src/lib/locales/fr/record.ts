// Recording page (RecordPage.svelte) UI strings —— French
//
// Notes:
// - Technical identifiers such as `WAV` / `16bit` / `Hz` / `ASR` / `LLM` are kept
//   verbatim across all languages; there is nothing to translate.
// - `record.formatValue` / `record.sampleRateValue` carry a `{rate}` placeholder
//   that is filled in at runtime.
export const record: Record<string, string> = {
  // ── Mode d'enregistrement ──
  "record.modeClick": "Appuyer pour démarrer/arrêter",
  "record.modePress": "Maintenir pour enregistrer",

  // ── Statut ──
  "record.statusRecording": "Enregistrement en cours",
  "record.statusListening": "En attente du mot de réveil",
  "record.statusIdle": "Inactif",

  // ── Détection du mot de réveil ──
  "record.keywordHit": "Mot de réveil « {keyword} » détecté",

  // ── Retour lorsqu'un mot de commande n'a pas pris effet ──
  // Le backend n'envoie que des codes de raison neutres ; le libellé est ici.
  "record.kwsNotApplied": "La commande n'a pas été prise en compte : {reason}",
  "record.silenceMarked": "Marqueur de silence de {n} secondes inséré",
  "record.silenceNeedsRecording": "Les marqueurs de silence ne sont disponibles que pendant l'enregistrement",
  "record.silenceDetected": "Aucun son détecté pendant {n} secondes — vérifiez le périphérique d'entrée",
  "record.maxDurationReached": "Durée maximale d'enregistrement ({n} s) atteinte — arrêt automatique",
  "record.kwsReasonNotRecording": "aucun enregistrement en cours",
  "record.kwsReasonAlreadyRecording": "un enregistrement est déjà en cours",
  "record.kwsReasonAlreadyPaused": "l'enregistrement est déjà en pause",
  "record.kwsReasonNotPaused": "l'enregistrement n'est pas en pause",
  "record.kwsReasonStartFailed": "impossible de démarrer l'enregistrement — vérifiez le microphone",
  "record.kwsReasonStopFailed": "impossible d'arrêter l'enregistrement — consultez l'erreur sur cette page",
  "record.kwsReasonUnknown": "raison inconnue",

  // ── État de l'écoute du mot de réveil (KWS) ──
  "record.kwsState": "État : {state}",
  "record.kwsStateWaiting": "En attente du mot de réveil",
  "record.kwsStateCommandWindow": "Fenêtre de commande",
  "record.kwsStateCooldown": "Délai de refroidissement",
  "record.kwsWakeWords": "Mots de réveil : {words}",
  "record.listSeparator": ", ",

  // ── Vumètre ──
  "record.levelLabel": "Niveau",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "Affiche le pic du dernier autotest ; en direct uniquement pendant l'enregistrement",
  "record.levelNoProbeHint": "Aucun autotest pour le moment, donc pas de données de niveau. Lancez l'autotest pour voir un pic ici.",

  // ── Boutons d'action ──
  "record.holdToRecord": "Maintenir pour enregistrer",
  "record.releaseToStop": "Relâchez pour arrêter",
  "record.startRecording": "Démarrer l'enregistrement",
  "record.stopRecording": "Arrêter l'enregistrement",
  "record.startKeywordListening": "Activer l'écoute du mot de réveil",
  "record.stopKeywordListening": "Désactiver l'écoute du mot de réveil",

  // ── Barre latérale : périphérique d'entrée ──
  "record.inputDeviceTitle": "Périphérique d'entrée",
  "record.systemDefaultDevice": "Par défaut du système",
  "record.defaultDeviceSuffix": " (par défaut)",

  // ── Barre latérale : paramètres de capture ──
  "record.activeDevice": "Périphérique actif",
  "record.diagnosticsTitle": "Autotest du microphone",
  "record.captureParamsTitle": "Paramètres de capture",
  "record.channels": "Canaux",
  "record.nativeSampleRate": "Fréquence d'échantillonnage native de l'appareil",
  "record.targetSampleRate": "Fréquence d'échantillonnage cible",
  "record.format": "Format",
  "record.formatValue": "16bit · mono · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── Barre latérale : indication sur la bibliothèque ──
  "record.libraryTitle": "Bibliothèque",
  "record.hintSavedAs": "Enregistré automatiquement sous",
  "record.timestampPlaceholder": "horodatage",
  "record.hintQueued":
    "et ajouté à la bibliothèque. Pour transcrire, utilisez Bibliothèque → Traiter ; ou activez la transcription automatique dans Paramètres → Flux de traitement.",

  // ── Barre latérale : actualisation et repli des périphériques ──
  "record.refreshDevices": "Actualiser",
  "record.refreshDevicesTitle": "Analyser à nouveau les périphériques d'entrée",
  "record.deviceRefreshFailed": "Impossible de lire la liste des périphériques : {error}",
  "record.noDevices": "Aucun périphérique d'entrée trouvé",
  "record.deviceListHint":
    "La liste provient du système. Si votre microphone est absent, activez-le d'abord dans les paramètres sonores du système, puis cliquez sur Actualiser.",
  "record.deviceUnavailable": " (indisponible)",
  "record.deviceFallback":
    "Utilisation du périphérique par défaut du système « {actual} » car « {requested} » est indisponible.",

  // ── Autotest de capture ──
  "record.selfTest": "Tester",
  "record.selfTesting": "Test en cours… veuillez parler dans le microphone",
  "record.selfTestOk": "Capture opérationnelle : {device} ({rate} Hz · {channels} canaux)",
  "record.selfTestPeak": "Niveau de crête {peak}",
  "record.selfTestNoSignal":
    "Le périphérique s'ouvre, mais aucun signal sonore n'est détecté (pic {peak}). Le microphone est peut-être débranché, coupé en matériel ou utilisé par un autre programme.",
  "record.selfTestFailed": "Échec de l'autotest",
  "record.openMicSettings": "Ouvrir les paramètres du microphone",

  // ── Erreurs de capture : conseils par catégorie ──
  "record.captureErrorAccessDenied":
    "Le système a refusé l'accès au microphone. Cliquez sur « Ouvrir les paramètres du microphone » pour autoriser cette application, puis réessayez.",
  "record.captureErrorDeviceBusy":
    "Le microphone est utilisé par un autre programme. Fermez les applications qui enregistrent ou en appellent, puis réessayez.",
  "record.captureErrorDeviceMissing":
    "Aucun microphone disponible. Vérifiez que le périphérique est branché et activé dans les paramètres sonores du système, puis cliquez sur Actualiser.",
  "record.captureErrorConfigUnsupported":
    "Le format audio de ce périphérique ne peut pas être utilisé pour la capture. Essayez un autre périphérique d'entrée, ou débranchez-le puis rebranchez-le.",
  "record.captureErrorStreamError":
    "Le flux audio s'est arrêté : le périphérique a peut-être été débranché ou l'autorisation révoquée.",
  "record.captureErrorWriteError":
    "L'écriture du fichier d'enregistrement a échoué : le disque est peut-être plein, en lecture seule ou la file d'écriture saturée. Arrêtez l'enregistrement, vérifiez le disque, puis réessayez.",
  "record.captureErrorSilentInput":
    "Le périphérique s'ouvre, mais aucun signal sonore n'est reçu. Le microphone est peut-être débranché, coupé en matériel ou utilisé par un autre programme. Vérifiez qu'il est connecté et non coupé, puis réessayez.",
  "record.captureErrorOther": "Échec de la capture du microphone.",
  "record.captureErrorDetail": "Détails : {message}",
};

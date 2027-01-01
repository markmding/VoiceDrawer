// Library page UI strings —— French
export const library: Record<string, string> = {
  // ── Section titles ──
  "library.section.libraries": "Bibliothèques",
  "library.section.recordings": "Enregistrements ({n})",

  // ── Table columns ──
  "library.column.name": "Nom",
  "library.column.path": "Chemin",
  "library.column.status": "Statut",
  "library.column.lastScan": "Dernière analyse",
  "library.column.title": "Titre",
  "library.column.fileType": "Type",
  "library.column.duration": "Durée",
  "library.column.created": "Ajouté",

  // ── Actions ──
  "library.action.add": "Ajouter",
  "library.action.addFolder": "Ajouter un dossier",
  "library.action.remove": "Exclure",
  "library.action.scan": "Analyser",
  "library.action.scanning": "Analyse…",
  "library.action.start": "Transcrire en un clic",
  "library.action.stop": "Arrêter",
  "library.action.transcribe": "Transcrire",
  "library.action.retranscribe": "Transcrire à nouveau",
  "library.action.transcribing": "Transcription en cours, veuillez patienter",
  "library.action.chooseFolder": "Choisir un dossier",
  "library.action.openFolder": "Ouvrir le dossier contenant",
  "library.action.collapse": "Réduire",

  // ── Stages (the library only handles transcription) ──
  "library.stage.none": "Non commencé",

  // ── Forms ──
  "library.form.pathPlaceholder": "Chemin absolu du dossier d'enregistrements",
  "library.form.namePlaceholder": "Nom d'affichage (laisser vide pour utiliser le nom du dossier)",

  // ── Tags ──
  "library.tag.filterLabel": "Filtrer par étiquette",
  "library.tag.all": "Toutes",
  "library.tag.remove": "Retirer l'étiquette",
  "library.delete.confirm": "Déplacer cet enregistrement vers la corbeille ? Le fichier audio reste où il est ; vous pourrez le restaurer depuis la corbeille de l'application.",
  "library.delete.confirmFile": "Déplacer cet enregistrement et son fichier audio ensemble vers la corbeille ? Restaurez-les depuis la corbeille de l'application ; à l'expiration ou au vidage, ils vont dans la corbeille du système.",
  "library.delete.partial": "Déplacé vers la corbeille, mais {n} fichier(s) n'ont pas pu être déplacés.",
  "library.archive.path": "Fichier archivé",
  "library.archive.failed": "Échec de l'archivage",
  "library.archive.retrying": "Archivage…",
  "library.action.openArchive": "Ouvrir l'emplacement de l'archive",
  "library.action.retryArchive": "Réessayer l'archivage",

  "library.tag.placeholder": "Étiquette",
  "library.tag.button": "Étiquettes",
  "library.tag.manage": "Gérer les étiquettes",
  "library.tag.panelTitle": "Gérer les étiquettes",
  "library.tag.empty": "Aucune étiquette pour le moment.",
  "library.tag.add": "Ajouter",
  "library.batch.count": "{n} sélectionné(s)",
  "library.batch.selectAll": "Tout sélectionner",
  "library.batch.selectOne": "Sélectionner {title}",
  "library.batch.transcribe": "Transcrire",
  "library.batch.tag": "Ajouter une étiquette",
  "library.batch.ignore": "Exclure la sélection",
  "library.batch.delete": "Supprimer",
  "library.batch.clear": "Effacer la sélection",
  "library.batch.progress": "Traitement {done}/{total}",
  "library.batch.done": "Terminé : {n} élément(s)",
  "library.batch.queued": "{n} tâche(s) de transcription mise(s) en file",
  "library.batch.failed": "{failed} sur {total} en échec",
  "library.batch.confirmDelete": "Supprimer les {n} enregistrement(s) sélectionné(s) et leurs fichiers sur le disque ? Cette action est irréversible.",
  "library.batch.confirmIgnore": "Exclure les {n} enregistrement(s) sélectionné(s) de la liste ? Les fichiers sur le disque ne sont ni déplacés ni supprimés ; vous pouvez annuler depuis la liste d'exclusion.",
  "library.batch.tagPrompt": "Ajouter une étiquette aux {n} enregistrement(s) sélectionné(s) — saisissez le nom de l'étiquette",

  // ---- Preview and ignored-file list ----
  "library.preview.play": "Écouter",
  "library.preview.stop": "Arrêter",
  "library.preview.hint": "Lire cet enregistrement dans le lecteur ci-dessous",
  "library.ignore.hint": "Les éléments exclus restent intacts sur le disque ; vous pouvez annuler depuis la liste d'exclusion.",
  "library.ignore.fileMissing": "Fichier manquant",
  "library.ignore.restore": "Restaurer",
  "library.ignore.moved": "Restauré",
  "library.search.placeholder": "Rechercher un titre ou un nom de fichier",
  "library.search.format": "Format",
  "library.search.formatAll": "Tous les formats",
  "library.search.time": "Date d'ajout",
  "library.search.from": "Du",
  "library.search.to": "Au",
  "library.search.clear": "Effacer les filtres",
  "library.search.empty": "Aucun enregistrement ne correspond à ces filtres.",
  "library.search.resultCount": "{n} enregistrements sur {total} correspondent",

  // ── Pagination ──
  "library.list.loadMore": "Charger plus ({n} restant(s))",
  "library.list.pageInfo": "Affichage de {shown} sur {total}",

  // ── Status badges ──
  "library.badge.normal": "Normal",
  "library.badge.abnormal": "Anormal",
  "library.badge.unmounted": "Démonté",

  // ── Empty states ──
  "library.empty.libraries":
    "Aucune bibliothèque pour le moment. Cliquez sur « {action} » pour monter un dossier contenant des enregistrements.",
  "library.empty.recordings":
    "Aucun enregistrement pour le moment. Enregistrez depuis la page « Enregistreur », ou montez un dossier externe et analysez-le.",

  // ── Scan result ──
  "library.scan.summary":
    "Analyse terminée : {added} ajouté(s), {changed} modifié(s), {skipped} ignoré(s), {missing} manquant(s), {errors} erreur(s)",
  "library.scan.skippedLinks": "Liens symboliques ignorés : {n} (non suivis)",

  "library.process.summary":
    "Lancé : {added} nouveau(x), {transcribe} mis en file de transcription, {already} déjà en file, {errors} erreur(s)",
  "library.process.nothing": "Rien à transcrire",

  // ── Recording status (only serves the next step: transcribe / transcribe again) ──
  "library.status.untranscribed": "Non transcrit",
  "library.status.transcribed": "Transcrit",
  "library.status.failed": "Échec",
  "library.status.missing": "Fichier manquant",
  "library.hint.fileMissing":
    "Le fichier audio n'est plus sur le disque. Analysez à nouveau pour le restaurer, ou supprimez cet enregistrement.",

  // ── Source ──
  "library.source.internal": "Enregistrement local",
  "library.source.external": "Import externe",

  // ── Other ──
  "library.transcribeTemplateTitle": "Choisir les modèles",
  "library.asrTemplateLabel": "Modèle de transcription (prompt ASR)",
  "library.summarizeTemplateLabel": "Modèle de résumé (automatique après transcription)",
};

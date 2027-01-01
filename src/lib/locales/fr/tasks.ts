// Tasks page (TasksPage.svelte) UI strings —— French
//
// Notes:
// - `tasks.stat.*` / `tasks.flow.*` use placeholders such as `{n}`.
// - `tasks.flow.step*Prefix` and `tasks.flow.step*Suffix` are a pair: the
//   `<code>asr</code>` / `<code>llm</code>` in between are technical identifiers
//   rendered as-is by the template, so the two parts must be concatenated in
//   order into one complete sentence.
// - `tasks.status.*` / `tasks.type.*` are display names for states and types;
//   unknown values are shown as the raw technical identifier (not translated).
export const tasks: Record<string, string> = {
  // ── Barre de statistiques ──
  "tasks.stat.pending": "{n} en attente",
  "tasks.stat.running": "{n} en cours",
  "tasks.stat.suspended": "{n} en pause",
  "tasks.stat.success": "{n} réussie(s)",
  "tasks.stat.failed": "{n} en échec",

  // ── Boutons d'action ──
  "tasks.action.refresh": "Actualiser",
  "tasks.action.clear": "Effacer l'historique",
  "tasks.action.cancel": "Annuler",
  "tasks.action.suspend": "Mettre en pause",
  "tasks.action.resume": "Reprendre",
  "tasks.action.delete": "Supprimer",
  "tasks.action.retry": "Réessayer",
  "tasks.clearConfirm":
    "Effacer tous les enregistrements des tâches terminées (réussies / en échec / annulées) ? Les tâches en attente et en cours seront conservées.",
  "tasks.deleteConfirm": "Supprimer cet enregistrement de tâche ?",

  // ── Indications intégrées ──
  "tasks.hint.queued": "En attente d'exécution",

  // ── État vide ──
  "tasks.empty":
    "Aucune tâche pour le moment. Une tâche ASR est créée automatiquement à la fin d'un enregistrement ou après l'analyse d'une bibliothèque.",
  "tasks.list.truncated":
    "Affichage des {shown} tâches les plus récentes sur {total}. Effacez les tâches terminées pour réduire le total.",

  // ── Colonnes des tableaux ──
  "tasks.column.type": "Type",
  "tasks.column.recording": "Enregistrement",
  "tasks.column.status": "Statut",
  "tasks.column.duration": "Durée",
  "tasks.column.retry": "Tentative",
  "tasks.column.updatedAt": "Mis à jour",
  "tasks.column.error": "Erreur",

  // ── Statut des tâches ──
  "tasks.status.pending": "En attente",
  "tasks.status.running": "En cours",
  "tasks.status.suspended": "En pause",
  "tasks.status.success": "Réussie",
  "tasks.status.failed": "Échouée",
  "tasks.status.cancelled": "Annulée",

  // ── Type de tâche ──
  "tasks.type.asr": "Reconnaissance vocale",
  "tasks.type.llm": "Structuration IA",
  "tasks.type.polish": "Peaufinage des comptes rendus",

  // ── Explication du flux ──
  "tasks.flow.title": "Flux des tâches",
  "tasks.flow.stepAsrPrefix": "Enregistrement sauvegardé ou bibliothèque analysée → créer une tâche",
  "tasks.flow.stepAsrSuffix": "(découpage → ASR distant/local → fusion et dédoublonnage)",
  "tasks.flow.stepLlmPrefix": "ASR réussi (et résumé automatique activé) → créer une tâche",
  "tasks.flow.stepLlmSuffix": "(un seul appel pour un texte court, Map-Reduce pour un texte long)",
  "tasks.flow.stepWrite": "LLM terminé → écriture dans la bibliothèque de transcriptions et construction de l'index de recherche",
  "tasks.flow.note":
    "Les erreurs d'authentification (401/403) ne sont pas réessayées automatiquement ; les délais réseau sont réessayés avec un recul exponentiel. Les tâches inachevées sont conservées dans SQLite après la fermeture de l'application et reprennent automatiquement au redémarrage. La transcription automatique / le résumé automatique peuvent être désactivés dans les paramètres : l'import seul, la transcription seule ou le résumé seul fonctionnent donc indépendamment. La page Bibliothèque et la file de tâches permettent aussi de déclencher et de réessayer manuellement.",
};

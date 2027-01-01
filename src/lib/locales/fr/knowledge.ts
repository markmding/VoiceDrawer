// Knowledge Q&A page (KnowledgePage.svelte) UI strings —— French
//
// Notes:
// - Technical identifiers such as `Rust` / `CJK` / `unigram` / `bigram` /
//   `SQLite FTS5` / `sqlite-vec` / `LLM` / `ASR` / `embedding` are kept verbatim
//   across all languages; there is nothing to translate.
// - `knowledge.note.*` values carry `<strong>` tags that reproduce the bold
//   emphasis of the source text; they are inserted as HTML. **Keep the tags
//   balanced and in the same position**, and translate the rest.
// - Keys carrying `{n}` get the number filled in at runtime; keep the placeholder.
export const knowledge: Record<string, string> = {
  // ── Page header and status labels ──
  "knowledge.title": "Base de connaissances",
  "knowledge.indexedChunks": "{n} segments indexés",

  // ── Indexed documents list ──
  "knowledge.index.title": "Documents récemment indexés",
  "knowledge.index.count": "{n} documents",
  "knowledge.index.empty": "Aucun document indexé pour le moment.",
  "knowledge.index.loading": "Chargement…",
  "knowledge.index.chunks": "{n} segments",
  "knowledge.index.raw": "Brut",
  "knowledge.index.final": "Final",
  "knowledge.index.indexedAt": "Indexé {time}",
  "knowledge.index.excerptNote":
    "L'extrait correspond aux 120 premiers caractères du premier segment — pas un résumé généré par le LLM.",
  "knowledge.index.noChunks":
    "Ce document n'a aucun segment indexé (ils sont effacés quand la dimension d'embedding change — reconstruisez l'index).",
  "knowledge.notIndexed": "Pas encore indexé",
  "knowledge.dimension": "{n} dimensions",
  "knowledge.disabledChip": "Désactivé",
  "knowledge.staleChip": "Reconstruction nécessaire",
  "knowledge.providerRemote": "API distante",
  "knowledge.providerLocal": "Plugin local {id}",

  // ── Index rebuild ──
  "knowledge.rebuildIndex": "Reconstruire l'index",
  "knowledge.rebuilding": "Reconstruction…",
  "knowledge.rebuildCompleted": "Index reconstruit, {n} segments écrits",

  // ── Retrieval input ──
  "knowledge.searchPlaceholder":
    "Décrivez ce que vous recherchez en langage naturel, p. ex. « la discussion du trimestre dernier sur les tarifs »",

  // ── Action buttons ──
  "knowledge.ask": "Demander",
  "knowledge.thinking": "Réflexion…",
  "knowledge.keywordSearch": "Recherche par mots-clés",
  "knowledge.clear": "Effacer le mot-clé",
  "knowledge.collapse": "Réduire",
  "knowledge.expand": "Développer",
  "knowledge.updatedAt": "Mis à jour {time}",
  "knowledge.searchHistory": "Historique de recherche",
  "knowledge.clearHistory": "Effacer l'historique",
  "knowledge.removeHistory": "Supprimer cette entrée",
  "knowledge.openDoc": "Ouvrir le document",

  // ── Hints ──
  "knowledge.vectorIndexMissing":
    "L'index vectoriel n'est pas encore construit : seule la recherche par mots-clés est disponible. Cliquez sur « Reconstruire l'index » pour vectoriser les transcriptions organisées (un service d'embedding et sa clé configurés dans les Paramètres sont requis).",
  "knowledge.disabledHint":
    "La base de connaissances vectorielle est désactivée dans les paramètres Modèles : seule la recherche par mots-clés est disponible.",
  "knowledge.staleHint":
    "L'index a été construit par un autre modèle d'embedding et ne correspond pas aux paramètres actuels. Reconstruisez l'index avant de poser une question, sinon vous interrogerez un autre espace vectoriel.",

  // ── Results ──
  "knowledge.answerLabel": "Réponse",
  "knowledge.sourcesLabel": "Sources",
  "knowledge.keywordHits": "Correspondances par mots-clés ({n})",
  "knowledge.noHits": "Aucun contenu correspondant. Essayez un mot-clé plus court ou une autre formulation.",
  "knowledge.answerEmpty":
    "Aucun élément de la base de connaissances ne correspond à cette question. Essayez un mot-clé plus court ou une autre formulation, ou importez les transcriptions pertinentes et reconstruisez l'index.",
  "knowledge.answerWeakBadge": "Indices faibles",
  "knowledge.answerUnavailable":
    "Le modèle n'a pas produit de réponse cette fois. Reformulez, ou consultez les correspondances brutes par mots-clés ci-dessus.",
  "knowledge.sourceKeyword": "mot-clé",

  // ── Retrieval notes ──
  "knowledge.notesTitle": "Fonctionnement de la recherche",
  "knowledge.note.keywordSearch":
    "<strong>Recherche par mots-clés</strong> : segmentation CJK unigramme+bigramme en Rust pur, les mots de 2 caractères comme « 会议 » sont donc aussi trouvés (le tokenizer SQLite FTS5 intégré ne sait pas le faire).",
  "knowledge.note.semanticAsk":
    "<strong>Questions-réponses sémantiques (Q&amp;A)</strong> : découper les transcriptions → vectoriser (sqlite-vec) → recherche de similarité → assembler le contexte → le LLM rédige une réponse <strong>avec les citations des sources</strong>.",
  "knowledge.note.embeddingModelSwitch":
    "Changer de modèle d'embedding modifie la dimension vectorielle : l'application <strong>refusera les requêtes et vous demandera de reconstruire l'index</strong> plutôt que de renvoyer de mauvais résultats.",
  "knowledge.note.searchScope":
    "La reconstruction de l'index stocke séparément la transcription brute et le brouillon final actuel (le brouillon modifié en priorité, sinon le brouillon affiné) dans le stockage vectoriel ; la recherche par mots-clés choisit son texte dans l'ordre affiné → modifié → ASR brut.",
};

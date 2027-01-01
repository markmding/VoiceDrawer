// Knowledge Q&A page (KnowledgePage.svelte) UI strings —— German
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
  "knowledge.title": "Wissensdatenbank",
  "knowledge.indexedChunks": "{n} Abschnitte indexiert",

  // ── Indexed documents list ──
  "knowledge.index.title": "Kürzlich indexierte Dokumente",
  "knowledge.index.count": "{n} Dokumente",
  "knowledge.index.empty": "Noch keine indexierten Dokumente.",
  "knowledge.index.loading": "Wird geladen…",
  "knowledge.index.chunks": "{n} Abschnitte",
  "knowledge.index.raw": "Original",
  "knowledge.index.final": "Endfassung",
  "knowledge.index.indexedAt": "Indexiert: {time}",
  "knowledge.index.excerptNote":
    "Der Auszug umfasst die ersten 120 Zeichen des ersten Abschnitts – keine von einem LLM erzeugte Zusammenfassung.",
  "knowledge.index.noChunks":
    "Dieses Dokument enthält keine indexierten Abschnitte (sie werden gelöscht, wenn sich die Embedding-Dimension ändert – bauen Sie den Index neu auf).",
  "knowledge.notIndexed": "Noch nicht indexiert",
  "knowledge.dimension": "{n} Dimensionen",
  "knowledge.disabledChip": "Deaktiviert",
  "knowledge.staleChip": "Neuaufbau nötig",
  "knowledge.providerRemote": "Remote-API",
  "knowledge.providerLocal": "Lokales Plugin {id}",

  // ── Index rebuild ──
  "knowledge.rebuildIndex": "Index neu aufbauen",
  "knowledge.rebuilding": "Wird neu aufgebaut…",
  "knowledge.rebuildCompleted": "Index neu aufgebaut, {n} Abschnitte geschrieben",

  // ── Retrieval input ──
  "knowledge.searchPlaceholder":
    "Beschreiben Sie in natürlicher Sprache, wonach Sie suchen, z. B. „Diskussion über die Preisgestaltung im letzten Quartal“",

  // ── Action buttons ──
  "knowledge.ask": "Fragen",
  "knowledge.thinking": "Denkt nach…",
  "knowledge.keywordSearch": "Stichwortsuche",
  "knowledge.clear": "Stichwort löschen",
  "knowledge.collapse": "Einklappen",
  "knowledge.expand": "Ausklappen",
  "knowledge.updatedAt": "Aktualisiert: {time}",
  "knowledge.searchHistory": "Suchverlauf",
  "knowledge.clearHistory": "Verlauf löschen",
  "knowledge.removeHistory": "Diesen Eintrag entfernen",
  "knowledge.openDoc": "Dokument öffnen",

  // ── Hints ──
  "knowledge.vectorIndexMissing":
    "Der Vektorindex wurde noch nicht erstellt; daher ist nur die Stichwortsuche verfügbar. Klicken Sie auf „Index neu aufbauen“, um die aufbereiteten Transkripte zu vektorisieren (erfordert einen in den Einstellungen konfigurierten Embedding-Dienst und Schlüssel).",
  "knowledge.disabledHint":
    "Die Vektor-Wissensdatenbank ist in den Modelleinstellungen deaktiviert; daher ist nur die Stichwortsuche verfügbar.",
  "knowledge.staleHint":
    "Der Index wurde mit einem anderen Embedding-Modell erstellt und passt nicht zu den aktuellen Einstellungen. Bauen Sie den Index vor dem Fragen neu auf, sonst suchen Sie in einem anderen Vektorraum.",

  // ── Results ──
  "knowledge.answerLabel": "Antwort",
  "knowledge.sourcesLabel": "Quellen",
  "knowledge.keywordHits": "Stichworttreffer ({n})",
  "knowledge.noHits": "Keine passenden Inhalte. Versuchen Sie es mit einem kürzeren Stichwort oder einer anderen Formulierung.",
  "knowledge.answerEmpty":
    "Zur Frage wurden keine passenden Materialien in der Wissensdatenbank gefunden. Versuchen Sie ein kürzeres Stichwort oder eine andere Formulierung, oder importieren Sie relevante Transkripte und bauen Sie den Index neu auf.",
  "knowledge.answerWeakBadge": "Schwache Hinweise",
  "knowledge.answerUnavailable":
    "Das Modell hat diesmal keine Antwort erzeugt. Formulieren Sie die Frage um oder prüfen Sie die Stichworttreffer oben.",
  "knowledge.sourceKeyword": "Stichwort",

  // ── Retrieval notes ──
  "knowledge.notesTitle": "So funktioniert die Suche",
  "knowledge.note.keywordSearch":
    "<strong>Stichwortsuche</strong>: reine Rust-Segmentierung für CJK-Unigramme und -Bigramme, daher werden auch Wörter aus zwei Zeichen wie „会议“ gefunden (der integrierte SQLite-FTS5-Tokenizer kann das nicht).",
  "knowledge.note.semanticAsk":
    "<strong>Semantische Fragen &amp; Antworten</strong>: Transkripte in Abschnitte teilen → vektorisieren (sqlite-vec) → Ähnlichkeitssuche → Kontext zusammenstellen → das LLM verfasst eine Antwort <strong>mit Quellenangaben</strong>.",
  "knowledge.note.embeddingModelSwitch":
    "Ein Wechsel des Embedding-Modells ändert die Vektordimension; deshalb wird die App <strong>Abfragen ablehnen und Sie zum Neuaufbau des Index auffordern</strong>, statt falsche Ergebnisse zu liefern.",
  "knowledge.note.searchScope":
    "Beim Neuaufbau des Index werden das Rohtranskript und der aktuelle endgültige Entwurf (zuerst bearbeiteter Entwurf, sonst aufbereiteter Entwurf) getrennt im Vektorspeicher abgelegt; die Stichwortsuche wählt ihren Haupttext in der Reihenfolge aufbereitet → bearbeitet → Roh-ASR.",
};

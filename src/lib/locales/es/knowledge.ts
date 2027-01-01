// Knowledge Q&A page (KnowledgePage.svelte) UI strings —— Spanish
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
  "knowledge.title": "Base de conocimiento",
  "knowledge.indexedChunks": "{n} fragmentos indexados",

  // ── Indexed documents list ──
  "knowledge.index.title": "Documentos indexados recientemente",
  "knowledge.index.count": "{n} documentos",
  "knowledge.index.empty": "Aún no hay documentos indexados.",
  "knowledge.index.loading": "Cargando…",
  "knowledge.index.chunks": "{n} fragmentos",
  "knowledge.index.raw": "Original",
  "knowledge.index.final": "Final",
  "knowledge.index.indexedAt": "Indexado: {time}",
  "knowledge.index.excerptNote":
    "El extracto son los primeros 120 caracteres del primer fragmento; no es un resumen generado por el LLM.",
  "knowledge.index.noChunks":
    "Este documento no tiene fragmentos indexados (se borran cuando cambia la dimensión de los embeddings; vuelve a construir el índice).",
  "knowledge.notIndexed": "Aún sin indexar",
  "knowledge.dimension": "{n}-dim",
  "knowledge.disabledChip": "Desactivado",
  "knowledge.staleChip": "Hay que reconstruir",
  "knowledge.providerRemote": "API remota",
  "knowledge.providerLocal": "Complemento local {id}",

  // ── Index rebuild ──
  "knowledge.rebuildIndex": "Reconstruir índice",
  "knowledge.rebuilding": "Reconstruyendo…",
  "knowledge.rebuildCompleted": "Índice reconstruido, {n} fragmentos escritos",

  // ── Retrieval input ──
  "knowledge.searchPlaceholder":
    "Describe en lenguaje natural lo que buscas; p. ej., «la conversación del trimestre pasado sobre precios»",

  // ── Action buttons ──
  "knowledge.ask": "Preguntar",
  "knowledge.thinking": "Pensando…",
  "knowledge.keywordSearch": "Búsqueda por palabras clave",
  "knowledge.clear": "Borrar palabras clave",
  "knowledge.collapse": "Contraer",
  "knowledge.expand": "Expandir",
  "knowledge.updatedAt": "Actualizado: {time}",
  "knowledge.searchHistory": "Historial de búsquedas",
  "knowledge.clearHistory": "Borrar historial",
  "knowledge.removeHistory": "Quitar esta entrada",
  "knowledge.openDoc": "Abrir documento",

  // ── Hints ──
  "knowledge.vectorIndexMissing":
    "El índice vectorial aún no se ha construido, así que solo está disponible la búsqueda por palabras clave. Haz clic en «Reconstruir índice» para vectorizar las transcripciones refinadas (requiere un servicio de embeddings y una clave configurados en Ajustes).",
  "knowledge.disabledHint":
    "La base de conocimiento vectorial está desactivada en los ajustes de Modelos, así que solo está disponible la búsqueda por palabras clave.",
  "knowledge.staleHint":
    "El índice se construyó con un modelo de embeddings diferente y no coincide con los ajustes actuales. Reconstruye el índice antes de preguntar; de lo contrario, buscarás en un espacio vectorial distinto.",

  // ── Results ──
  "knowledge.answerLabel": "Respuesta",
  "knowledge.sourcesLabel": "Fuentes",
  "knowledge.keywordHits": "Coincidencias de palabras clave ({n})",
  "knowledge.noHits": "No hay contenido que coincida. Prueba con una palabra clave más corta o con otra frase.",
  "knowledge.answerEmpty":
    "Ningún material de la base de conocimiento coincidió con esta pregunta. Prueba con una palabra clave más corta u otra formulación, o importa transcripciones relevantes y reconstruye el índice.",
  "knowledge.answerWeakBadge": "Pistas débiles",
  "knowledge.answerUnavailable":
    "El modelo no produjo una respuesta esta vez. Intenta reformular la pregunta o revisa las coincidencias de palabras clave de arriba.",
  "knowledge.sourceKeyword": "palabra clave",

  // ── Retrieval notes ──
  "knowledge.notesTitle": "Cómo funciona la recuperación",
  "knowledge.note.keywordSearch":
    "<strong>Búsqueda por palabras clave</strong>: segmentación CJK unigram+bigram en Rust puro, así que también se encuentran palabras de 2 caracteres como «会议» (el tokenizador integrado de SQLite FTS5 no puede hacerlo).",
  "knowledge.note.semanticAsk":
    "<strong>Q&amp;A semántico</strong>: fragmentar las transcripciones → vectorizar (sqlite-vec) → búsqueda por similitud → ensamblar el contexto → el LLM escribe una respuesta <strong>con citas de las fuentes</strong>.",
  "knowledge.note.embeddingModelSwitch":
    "Cambiar el modelo de embeddings cambia la dimensión del vector, así que la aplicación <strong>rechazará las consultas y te pedirá que reconstruyas el índice</strong> en lugar de devolver resultados incorrectos.",
  "knowledge.note.searchScope":
    "Al reconstruir el índice, la transcripción original y el borrador final actual (primero el borrador editado; si no, el refinado) se guardan por separado en el almacén vectorial; la búsqueda por palabras clave elige el texto del cuerpo en el orden refinado → editado → ASR original.",
};

// Página de perguntas e respostas da base de conhecimento (KnowledgePage.svelte) —— português
//
// Notas:
// - Identificadores técnicos como `Rust` / `CJK` / `unigram` / `bigram` /
//   `SQLite FTS5` / `sqlite-vec` / `LLM` / `ASR` / `embedding` são mantidos como
//   estão em todos os idiomas; não há nada a traduzir.
// - Os valores de `knowledge.note.*` contêm tags `<strong>` que reproduzem a
//   ênfase em negrito do texto de origem; elas são inseridas como HTML. **Mantenha
//   as tags balanceadas e na mesma posição** e traduza o restante.
// - As chaves com `{n}` recebem o número em tempo de execução; mantenha o placeholder.
export const knowledge: Record<string, string> = {
  // ── Cabeçalho da página e rótulos de status ──
  "knowledge.title": "Base de conhecimento",
  "knowledge.indexedChunks": "{n} trechos indexados",

  // ── Lista de documentos indexados ──
  "knowledge.index.title": "Documentos indexados recentemente",
  "knowledge.index.count": "{n} documentos",
  "knowledge.index.empty": "Nenhum documento indexado ainda.",
  "knowledge.index.loading": "Carregando…",
  "knowledge.index.chunks": "{n} trechos",
  "knowledge.index.raw": "Original",
  "knowledge.index.final": "Final",
  "knowledge.index.indexedAt": "Indexado em {time}",
  "knowledge.index.excerptNote":
    "O trecho exibido são os primeiros 120 caracteres do primeiro chunk — não é um resumo gerado por LLM.",
  "knowledge.index.noChunks":
    "Este documento não tem chunks indexados (eles são limpos quando a dimensão do embedding muda — reconstrua o índice).",
  "knowledge.notIndexed": "Ainda não indexado",
  "knowledge.dimension": "{n} dimensões",
  "knowledge.disabledChip": "Desativado",
  "knowledge.staleChip": "Reconstrução necessária",
  "knowledge.providerRemote": "API remota",
  "knowledge.providerLocal": "Plugin local {id}",

  // ── Reconstrução do índice ──
  "knowledge.rebuildIndex": "Reconstruir índice",
  "knowledge.rebuilding": "Reconstruindo…",
  "knowledge.rebuildCompleted": "Índice reconstruído, {n} trechos gravados",

  // ── Campo de consulta ──
  "knowledge.searchPlaceholder":
    "Descreva o que você procura em linguagem natural, ex.: \"a discussão sobre preços no último trimestre\"",

  // ── Botões de ação ──
  "knowledge.ask": "Perguntar",
  "knowledge.thinking": "Pensando…",
  "knowledge.keywordSearch": "Busca por palavra-chave",
  "knowledge.clear": "Limpar palavra-chave",
  "knowledge.collapse": "Recolher",
  "knowledge.expand": "Expandir",
  "knowledge.updatedAt": "Atualizado em {time}",
  "knowledge.searchHistory": "Histórico de buscas",
  "knowledge.clearHistory": "Limpar histórico",
  "knowledge.removeHistory": "Remover esta entrada",
  "knowledge.openDoc": "Abrir documento",

  // ── Dicas ──
  "knowledge.vectorIndexMissing":
    "O índice vetorial ainda não foi criado, então apenas a busca por palavra-chave está disponível. Clique em \"Reconstruir índice\" para vetorizar as transcrições organizadas (requer um serviço de embedding e uma chave configurados em Configurações).",
  "knowledge.disabledHint":
    "A base de conhecimento vetorial está desativada nas configurações de Modelos, então apenas a busca por palavra-chave está disponível.",
  "knowledge.staleHint":
    "O índice foi criado por outro modelo de embedding e não corresponde às configurações atuais. Reconstrua o índice antes de perguntar; caso contrário, você pesquisará em um espaço vetorial diferente.",

  // ── Resultados ──
  "knowledge.answerLabel": "Resposta",
  "knowledge.sourcesLabel": "Fontes",
  "knowledge.keywordHits": "Ocorrências por palavra-chave ({n})",
  "knowledge.noHits": "Nenhum conteúdo correspondente. Tente uma palavra-chave mais curta ou outra frase.",
  "knowledge.answerEmpty":
    "Nenhum material da base de conhecimento correspondeu a esta pergunta. Tente uma palavra-chave mais curta ou outra formulação, ou importe transcrições relevantes e reconstrua o índice.",
  "knowledge.answerWeakBadge": "Pistas fracas",
  "knowledge.answerUnavailable":
    "O modelo não produziu uma resposta desta vez. Tente reformular ou verifique as ocorrências brutas por palavra-chave acima.",
  "knowledge.sourceKeyword": "palavra-chave",

  // ── Notas sobre a recuperação ──
  "knowledge.notesTitle": "Como a recuperação funciona",
  "knowledge.note.keywordSearch":
    "<strong>Busca por palavra-chave</strong>: segmentação CJK unigram+bigram em Rust puro, então palavras de 2 caracteres como \"会议\" também são encontradas (o tokenizador SQLite FTS5 integrado não consegue fazer isso).",
  "knowledge.note.semanticAsk":
    "<strong>Perguntas e respostas semânticas</strong>: divida as transcrições em chunks → vetorize (sqlite-vec) → busca por similaridade → monte o contexto → o LLM escreve uma resposta <strong>com citações das fontes</strong>.",
  "knowledge.note.embeddingModelSwitch":
    "Trocar o modelo de embedding muda a dimensão do vetor, então o app vai <strong>recusar consultas e pedir para reconstruir o índice</strong> em vez de retornar resultados errados.",
  "knowledge.note.searchScope":
    "Reconstruir o índice armazena separadamente no banco vetorial a transcrição original e o rascunho final atual (rascunho editado primeiro, senão o rascunho refinado); a busca por palavra-chave escolhe o corpo do texto na ordem refinado → editado → ASR original.",
};

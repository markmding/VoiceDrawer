// Textos da interface da página de plugins (PluginsPage.svelte) —— português
//
// Notas:
// - Identificadores técnicos e nomes próprios como `pandoc` / `whisper.cpp` /
//   `MIT` / `GPL` / `Lua` / `typst` / `ASR` são mantidos como estão; não há nada
//   a traduzir.
// - Os placeholders `{path}` / `{model}` / `{manifest}` / `{filter}` / `{dir}` / `{modelsDir}` /
//   `{exampleDir}` / `{example}` são preenchidos com **caminhos, nomes de diretório
//   e nomes de arquivo** que não devem ser traduzidos — o template da página os
//   passa; não reescreva seus valores.
// - As três chaves `localAsrStepDownload*` funcionam com um link `<a>` externo:
//   prefixo → texto do link → sufixo. Concatene-as nessa ordem e não repita o
//   texto do link.
export const plugins: Record<string, string> = {
  // ── Títulos dos painéis ──
  "plugins.localAsrTitle": "Plugin de ASR local",
  "plugins.localEmbeddingTitle": "Plugin de embedding local",
  "plugins.exporterTitle": "Plugins exportadores (pandoc)",

  // ── Botões ──
  "plugins.refresh": "Atualizar",

  // ── Plugin de ASR local: estado vazio ──
  "plugins.localAsrEmpty": "Nenhum plugin de ASR local instalado ainda.",
  // Passo 1: prefixo / texto do link / sufixo
  "plugins.localAsrStepDownloadPrefix": "Baixe o pacote para sua plataforma em",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "(cerca de 8MB no Windows x64, cerca de 10MB no Linux x64)",
  // Passo 2: {path} = diretório de instalação do plugin, ex.: plugins/asr/<id>/
  "plugins.localAsrStepExtract": "Extraia para {path} (o diretório do programa ou o diretório de dados; ambos são verificados, o diretório do programa tem prioridade)",
  // Passo 3: {model} = nome do arquivo de modelo, {modelsDir} = nome do diretório de modelos
  "plugins.localAsrStepModel":
    "Baixe o modelo (ex.: {model}, cerca de 148MB) e coloque-o em {modelsDir} dentro do diretório do plugin",
  // Passo 4: {manifest} = nome do arquivo de manifesto, {exampleDir} = diretório da implementação de referência
  "plugins.localAsrStepManifest":
    "Coloque {manifest} no mesmo diretório; veja {exampleDir} para uma implementação de referência",
  "plugins.localAsrNote":
    "O app não inclui binários ou modelos do whisper: os modelos são grandes e, embora o whisper.cpp use a licença MIT, os binários pré-compilados precisam ser obtidos separadamente. O plugin roda como um processo separado, então uma falha nunca afeta o app.",

  // ── Plugin de embedding local: estado vazio ──
  "plugins.localEmbeddingEmpty": "Nenhum plugin de embedding local instalado ainda.",
  "plugins.localEmbeddingStepDownloadPrefix": "Baixe o pacote para sua plataforma em",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "(no Windows, escolha o pacote win-x64 que inclui as DLLs; após extrair, as DLLs devem ficar ao lado do executável)",
  "plugins.localEmbeddingStepExtract": "Extraia para {path} (o diretório do programa ou o diretório de dados; ambos são verificados, o diretório do programa tem prioridade)",
  "plugins.localEmbeddingStepModel": "Coloque o modelo GGUF em {modelsDir} dentro do diretório do plugin",
  "plugins.localEmbeddingStepManifest":
    "Coloque {manifest} no mesmo diretório; veja {exampleDir} para uma implementação de referência",
  "plugins.localEmbeddingNote":
    "O app não inclui o llama.cpp nem modelos GGUF (os modelos têm centenas de MB). O plugin roda como um processo separado, então uma falha nunca afeta o app. No Windows, mantenha o caminho do plugin em ASCII puro: o llama.cpp ainda pode falhar ao abrir caminhos com caracteres não ASCII.",

  // ── Plugins exportadores: pandoc é uma dependência obrigatória ──
  "plugins.pandocMissingBadge": "não instalado",
  "plugins.envChecking": "Verificando o ambiente de exportação…",
  "plugins.envProbeFailed": "Falha na verificação do ambiente",
  "plugins.envRetry": "Verificar novamente",
  "plugins.envProbeTimeout": "A verificação do ambiente de exportação expirou. Tente novamente.",
  "plugins.pluginListTimeout": "O carregamento da lista de plugins expirou. Tente novamente.",
  "plugins.pandocMissingHint":
    "Plugins de exportação são apenas filtros de estilo Lua para o pandoc; sem o pandoc nada pode ser exportado.",
  "plugins.pandocInstallLink": "guia de instalação do pandoc",
  "plugins.exporterEmpty": "Nenhum plugin de exportação disponível ainda.",
  "plugins.exporterStepPandocPrefix": "Instale",
  "plugins.exporterStepPandocLink": "pandoc (≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    " primeiro: no Windows, use winget install JohnMacFarlane.Pandoc ou o instalador oficial; no macOS, use brew install pandoc; no Linux, use apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "Coloque o diretório do exportador em {path} (o diretório do programa ou o diretório de dados são verificados)",
  "plugins.exporterStepReference":
    "O diretório precisa de manifest.json e filter.lua; veja {exampleDir} para um template",
  "plugins.exporterStepPdf":
    "A exportação para PDF também precisa de um mecanismo de PDF do pandoc (recomenda-se typst) e fontes CJK — sem fontes, o texto em chinês desaparece silenciosamente do PDF",
  "plugins.exporterNote":
    "O app não inclui o pandoc: o pandoc é GPL v2+, e incluí-lo acionaria obrigações de fornecimento do código-fonte. O plugin é apenas um filtro de estilo; após instalar o pandoc, clique em Atualizar — não é preciso reiniciar.",

  // ── Colunas da tabela ──
  "plugins.columnName": "Nome",
  "plugins.columnSource": "Origem",
  "plugins.columnVersion": "Versão",
  "plugins.columnType": "Tipo",
  "plugins.columnCapabilities": "Recursos",
  "plugins.columnModelId": "ID do modelo",
  "plugins.columnDimension": "Dimensão",
  "plugins.columnSupportedFormats": "Formatos suportados",
  "plugins.columnDescription": "Descrição",
  "plugins.columnStatus": "Status",
  "plugins.columnRuntime": "Runtime",
  "plugins.columnLanguages": "Grupos de idiomas",

  // ── Plugin de OCR local: lista, estado vazio e teste de imagem única ──
  "plugins.localOcrTitle": "Plugins de OCR locais",
  "plugins.localOcrEmpty": "Nenhum plugin de OCR local instalado ainda.",
  "plugins.localOcrStepExtract":
    "Extraia o pacote do plugin de OCR para {path} (o diretório do programa ou o diretório de dados; ambos são verificados, o diretório do programa tem prioridade)",
  "plugins.localOcrStepManifest":
    "O diretório do plugin precisa de {manifest}, configurações de idioma e modelos; veja {exampleDir} para uma referência",
  "plugins.localOcrNote":
    "O app não inclui um mecanismo de OCR: o PaddleOCR-json roda como um processo separado, então uma falha nunca afeta o app. A primeira versão suporta apenas Windows x64 e requer uma CPU de classe AVX (CPUs mais antigas como Pentium / Celeron / Atom não têm garantia de funcionamento). A verificação de PDFs da biblioteca de documentos ainda não está conectada, e os resultados do teste não são gravados na biblioteca.",
  "plugins.ocrTrialTitle": "Testar reconhecimento",
  "plugins.ocrTrialHint": "Escolha uma imagem local para testar; o resultado não é gravado na biblioteca.",
  "plugins.ocrPluginLabel": "Plugin",
  "plugins.ocrLanguageLabel": "Idioma de reconhecimento",
  "plugins.ocrPickImage": "Escolher imagem",
  "plugins.ocrNoImage": "Nenhuma imagem escolhida",
  "plugins.ocrRecognize": "Reconhecer",
  "plugins.ocrRecognizing": "Reconhecendo…",
  "plugins.ocrSelectImageFirst": "Escolha uma imagem primeiro.",
  "plugins.ocrNoUsablePlugin":
    "Nenhum plugin de OCR utilizável: verifique o executável, as configurações de modelo e o runtime.",
  "plugins.ocrImageFilterName": "Imagens",
  "plugins.ocrResultTitle": "Resultado do reconhecimento",
  "plugins.ocrEmptyResult": "Nenhum texto reconhecido.",
  "plugins.ocrElapsed": "Tempo decorrido {ms} ms",
  "plugins.ocrLineMeta": "Linha {index} · pontuação {score}",
  "plugins.ocrLineBox": "Caixa {box}",
  "plugins.ocrLanguageChinese": "Chinês simplificado",
  "plugins.ocrLanguageChineseCht": "Chinês tradicional",
  "plugins.ocrLanguageEnglish": "Inglês",
  "plugins.ocrLanguageJapanese": "Japonês",
  "plugins.ocrLanguageKorean": "Coreano",
  "plugins.ocrLanguageCyrillic": "Cirílico",

  // ── Plugins de mecanismo de PDF (runtime do --pdf-engine do pandoc) ──
  "plugins.localPdfEngineTitle": "Plugins de mecanismo de PDF",
  "plugins.localPdfEngineEmpty": "Nenhum plugin de mecanismo de PDF instalado ainda.",
  "plugins.localPdfEngineStepExtract":
    "Extraia o pacote do plugin de mecanismo de PDF para {path} (o diretório do programa ou o diretório de dados; ambos são verificados, o diretório do programa tem prioridade)",
  "plugins.localPdfEngineStepManifest":
    "Coloque {manifest} no diretório do plugin: o tipo deve ser pandoc-pdf-engine, pandoc_engine é a chave canônica do mecanismo (typst é suportado primeiro) e entry aponta para o executável; veja {exampleDir} para uma referência",
  "plugins.localPdfEngineNote":
    "O app não inclui um mecanismo de PDF: o Typst é suportado primeiro (instale-o no sistema ou use o pacote integrado que o inclui). Plugins têm precedência sobre um mecanismo de mesmo nome no PATH; se vários plugins declararem o mesmo mecanismo, o app relata um conflito em vez de escolher silenciosamente um pela ordem de verificação. O pacote integrado ainda usa as fontes CJK do sistema.",

  // ── Origem do plugin ──
  "plugins.sourceBundled": "Incluído no app",
  "plugins.sourceUser": "Usuário",

  // ── Origem do runtime (pacote do plugin vs runtime) ──
  "plugins.runtimeSystem": "Sistema",
  "plugins.runtimeBundled": "Integrado",
  "plugins.runtimeSystemHint":
    "Chama um programa instalado no sistema (whisper-cli / pandoc no PATH); o pacote mínimo padrão",
  "plugins.runtimeBundledHint":
    "Inclui o runtime dentro do pacote do plugin; não precisa de instalação no sistema (pacote plus)",

  // ── Selos de status ──
  "plugins.statusReady": "Pronto",
  "plugins.statusExecutableMissing": "Executável ausente",
  "plugins.statusModelMissing": "Modelo ausente",
  "plugins.statusPandocMissing": "pandoc ausente",
  "plugins.columnPdfEngineKey": "Chave do mecanismo",
  "plugins.columnEntry": "Entrada",

  // ── Verificação do ambiente de exportação ──
  // A parte **desaparece completamente** é uma marcação Markdown de negrito
  // pré-existente (o template Svelte a renderiza como texto simples); mantenha-a
  // como está para preservar a renderização atual.
};

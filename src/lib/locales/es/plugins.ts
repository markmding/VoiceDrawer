// Plugins page (PluginsPage.svelte) UI strings —— Spanish
//
// Notes:
// - Technical identifiers and proper nouns such as `pandoc` / `whisper.cpp` /
//   `MIT` / `GPL` / `Lua` / `typst` / `ASR` are kept verbatim; there is nothing
//   to translate.
// - The `{path}` / `{model}` / `{manifest}` / `{filter}` / `{dir}` / `{modelsDir}` /
//   `{exampleDir}` / `{example}` placeholders are filled with **paths, directory
//   names and file names** that must not be translated — the page template passes
//   them in, do not rewrite their values.
// - The three `localAsrStepDownload*` keys work with an external `<a>` link:
//   prefix → link text → suffix. Concatenate them in that order and do not
//   repeat the link text.
export const plugins: Record<string, string> = {
  // ── Panel titles ──
  "plugins.localAsrTitle": "Complemento local de ASR",
  "plugins.localEmbeddingTitle": "Complemento local de embeddings",
  "plugins.exporterTitle": "Complementos de exportación (pandoc)",

  // ── Buttons ──
  "plugins.refresh": "Actualizar",

  // ── Local ASR plugin: empty state ──
  "plugins.localAsrEmpty": "Aún no hay ningún complemento local de ASR instalado.",
  // Step 1: prefix / link text / suffix
  "plugins.localAsrStepDownloadPrefix": "Descarga el archivo para tu plataforma desde",
  "plugins.localAsrStepDownloadLink": "Versiones de whisper.cpp",
  "plugins.localAsrStepDownloadSuffix":
    "(unos 8 MB en Windows x64, unos 10 MB en Linux x64)",
  // Step 2: {path} = plugin install directory, e.g. plugins/asr/<id>/
  "plugins.localAsrStepExtract": "Extráelo en {path} (ya sea en el directorio del programa o en el de datos; se escanean ambos y tiene prioridad el del programa)",
  // Step 3: {model} = model file name, {modelsDir} = model directory name
  "plugins.localAsrStepModel":
    "Descarga el modelo (p. ej. {model}, unos 148 MB) y colócalo en {modelsDir} dentro del directorio del complemento",
  // Step 4: {manifest} = manifest file name, {exampleDir} = reference implementation dir
  "plugins.localAsrStepManifest":
    "Coloca {manifest} en el mismo directorio; consulta {exampleDir} para ver una implementación de referencia",
  "plugins.localAsrNote":
    "La aplicación no incluye binarios ni modelos de whisper: los modelos son grandes y, aunque whisper.cpp usa la licencia MIT, los binarios precompilados deben obtenerse por separado. El complemento se ejecuta como proceso independiente, así que un fallo nunca afecta a la aplicación.",

  // ── Local embedding plugin: empty state ──
  "plugins.localEmbeddingEmpty": "Aún no hay ningún complemento local de embeddings instalado.",
  "plugins.localEmbeddingStepDownloadPrefix": "Descarga el archivo para tu plataforma desde",
  "plugins.localEmbeddingStepDownloadLink": "Versiones de llama.cpp",
  "plugins.localEmbeddingStepDownloadSuffix":
    "(en Windows elige el paquete win-x64 que incluye las DLL; tras extraerlo, las DLL deben estar junto al ejecutable)",
  "plugins.localEmbeddingStepExtract": "Extráelo en {path} (ya sea en el directorio del programa o en el de datos; se escanean ambos y tiene prioridad el del programa)",
  "plugins.localEmbeddingStepModel": "Coloca el modelo GGUF en {modelsDir} dentro del directorio del complemento",
  "plugins.localEmbeddingStepManifest":
    "Coloca {manifest} en el mismo directorio; consulta {exampleDir} para ver una implementación de referencia",
  "plugins.localEmbeddingNote":
    "La aplicación no incluye llama.cpp ni modelos GGUF (los modelos ocupan cientos de MB). El complemento se ejecuta como proceso independiente, así que un fallo nunca afecta a la aplicación. En Windows, mantén la ruta del complemento solo con caracteres ASCII: llama.cpp puede fallar al abrir rutas con caracteres no ASCII.",

  // ── Exporter plugins: pandoc is a hard dependency ──
  "plugins.pandocMissingBadge": "no instalado",
  "plugins.envChecking": "Comprobando el entorno de exportación…",
  "plugins.envProbeFailed": "Error al comprobar el entorno",
  "plugins.envRetry": "Comprobar de nuevo",
  "plugins.envProbeTimeout": "La comprobación del entorno de exportación agotó el tiempo de espera. Inténtalo de nuevo.",
  "plugins.pluginListTimeout": "La carga de la lista de complementos agotó el tiempo de espera. Inténtalo de nuevo.",
  "plugins.pandocMissingHint":
    "Los complementos de exportación no son más que filtros de estilo Lua para pandoc; sin pandoc no se puede exportar nada.",
  "plugins.pandocInstallLink": "guía de instalación de pandoc",
  "plugins.exporterEmpty": "Aún no hay complementos de exportación disponibles.",
  "plugins.exporterStepPandocPrefix": "Instala primero",
  "plugins.exporterStepPandocLink": "pandoc (≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    " (obligatorio): en Windows usa winget install JohnMacFarlane.Pandoc o el instalador oficial; en macOS usa brew install pandoc; en Linux usa apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "Coloca el directorio del exportador en {path} (se escanea el directorio del programa o el de datos)",
  "plugins.exporterStepReference":
    "El directorio necesita manifest.json y filter.lua; consulta {exampleDir} para ver una plantilla",
  "plugins.exporterStepPdf":
    "La exportación a PDF necesita además un motor de PDF de pandoc (se recomienda typst) y fuentes CJK; sin fuentes, el texto chino desaparece silenciosamente del PDF",
  "plugins.exporterNote":
    "La aplicación no incluye pandoc: pandoc es GPL v2+ e incluirlo conllevaría la obligación de ofrecer el código fuente. El complemento solo es un filtro de estilo; tras instalar pandoc, haz clic en Actualizar; no hace falta reiniciar.",

  // ── Table columns ──
  "plugins.columnName": "Nombre",
  "plugins.columnSource": "Origen",
  "plugins.columnVersion": "Versión",
  "plugins.columnType": "Tipo",
  "plugins.columnCapabilities": "Capacidades",
  "plugins.columnModelId": "ID del modelo",
  "plugins.columnDimension": "Dimensión",
  "plugins.columnSupportedFormats": "Formatos admitidos",
  "plugins.columnDescription": "Descripción",
  "plugins.columnStatus": "Estado",
  "plugins.columnRuntime": "Entorno de ejecución",
  "plugins.columnLanguages": "Grupos de idiomas",

  // ── Local OCR plugin: list, empty state and single-image trial ──
  "plugins.localOcrTitle": "Complementos locales de OCR",
  "plugins.localOcrEmpty": "Aún no hay ningún complemento local de OCR instalado.",
  "plugins.localOcrStepExtract":
    "Extrae el paquete del complemento OCR en {path} (ya sea en el directorio del programa o en el de datos; se escanean ambos y tiene prioridad el del programa)",
  "plugins.localOcrStepManifest":
    "El directorio del complemento necesita {manifest}, configuraciones de idiomas y modelos; consulta {exampleDir} para ver una referencia",
  "plugins.localOcrNote":
    "La aplicación no incluye un motor OCR: PaddleOCR-json se ejecuta como proceso independiente, así que un fallo nunca afecta a la aplicación. La primera versión solo admite Windows x64 y requiere una CPU de clase AVX (no se garantiza el funcionamiento en CPU Pentium / Celeron / Atom más antiguas). El escaneo de PDF en la biblioteca de documentos aún no está conectado y los resultados de prueba no se guardan en la biblioteca.",
  "plugins.ocrTrialTitle": "Probar reconocimiento",
  "plugins.ocrTrialHint": "Elige una imagen local para probar; el resultado no se guarda en la biblioteca.",
  "plugins.ocrPluginLabel": "Complemento",
  "plugins.ocrLanguageLabel": "Idioma de reconocimiento",
  "plugins.ocrPickImage": "Elegir imagen",
  "plugins.ocrNoImage": "Ninguna imagen elegida",
  "plugins.ocrRecognize": "Reconocer",
  "plugins.ocrRecognizing": "Reconociendo…",
  "plugins.ocrSelectImageFirst": "Elige primero una imagen.",
  "plugins.ocrNoUsablePlugin":
    "No hay ningún complemento OCR utilizable: revisa el ejecutable, las configuraciones de los modelos y el entorno de ejecución.",
  "plugins.ocrImageFilterName": "Imágenes",
  "plugins.ocrResultTitle": "Resultado del reconocimiento",
  "plugins.ocrEmptyResult": "No se reconoció ningún texto.",
  "plugins.ocrElapsed": "Tiempo: {ms} ms",
  "plugins.ocrLineMeta": "Línea {index} · puntuación {score}",
  "plugins.ocrLineBox": "Cuadro {box}",
  "plugins.ocrLanguageChinese": "Chino simplificado",
  "plugins.ocrLanguageChineseCht": "Chino tradicional",
  "plugins.ocrLanguageEnglish": "Inglés",
  "plugins.ocrLanguageJapanese": "Japonés",
  "plugins.ocrLanguageKorean": "Coreano",
  "plugins.ocrLanguageCyrillic": "Cirílico",

  // ── PDF engine plugins (the runtime for Pandoc's --pdf-engine) ──
  "plugins.localPdfEngineTitle": "Complementos de motor de PDF",
  "plugins.localPdfEngineEmpty": "Aún no hay ningún complemento de motor de PDF instalado.",
  "plugins.localPdfEngineStepExtract":
    "Extrae el paquete del complemento de motor de PDF en {path} (ya sea en el directorio del programa o en el de datos; se escanean ambos y tiene prioridad el del programa)",
  "plugins.localPdfEngineStepManifest":
    "Coloca {manifest} en el directorio del complemento: type debe ser pandoc-pdf-engine, pandoc_engine es la clave canónica del motor (typst es el primero admitido) y entry apunta al ejecutable; consulta {exampleDir} para ver una referencia",
  "plugins.localPdfEngineNote":
    "La aplicación no incluye un motor de PDF: Typst es el primero admitido (instálalo en el sistema o usa el paquete integrado que lo incluye). Los complementos tienen prioridad sobre un motor con el mismo nombre en el PATH; si varios complementos declaran el mismo motor, la aplicación informa de un conflicto en lugar de elegir uno silenciosamente según el orden de escaneo. El paquete integrado sigue usando las fuentes CJK del sistema.",

  // ── Plugin source ──
  "plugins.sourceBundled": "Incluido con la aplicación",
  "plugins.sourceUser": "Usuario",

  // ── Runtime source (plugin package vs runtime) ──
  "plugins.runtimeSystem": "Sistema",
  "plugins.runtimeBundled": "Integrado",
  "plugins.runtimeSystemHint":
    "Llama a un programa instalado en el sistema (whisper-cli / pandoc en el PATH); el paquete mínimo predeterminado",
  "plugins.runtimeBundledHint":
    "Incluye el entorno de ejecución dentro del paquete del complemento; no hace falta instalarlo en el sistema (paquete plus)",

  // ── Status badges ──
  "plugins.statusReady": "Listo",
  "plugins.statusExecutableMissing": "Falta el ejecutable",
  "plugins.statusModelMissing": "Falta el modelo",
  "plugins.statusPandocMissing": "Falta pandoc",
  "plugins.columnPdfEngineKey": "Clave del motor",
  "plugins.columnEntry": "Entrada",

  // ── Export environment check ──
  // The **disappears entirely** part is a pre-existing Markdown bold marker (the
  // Svelte template renders it as plain text); keep it verbatim to preserve the
  // current rendering.
};

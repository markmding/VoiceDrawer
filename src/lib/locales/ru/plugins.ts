// Страница плагинов (PluginsPage.svelte) — русский
export const plugins: Record<string, string> = {
  // ── Заголовки панелей ──
  "plugins.localAsrTitle": "Локальный ASR-плагин",
  "plugins.localEmbeddingTitle": "Локальный плагин эмбеддингов",
  "plugins.exporterTitle": "Плагины экспорта (pandoc)",

  // ── Кнопки ──
  "plugins.refresh": "Обновить",

  // ── Локальный ASR-плагин: пустое состояние ──
  "plugins.localAsrEmpty": "Локальный ASR-плагин ещё не установлен.",
  "plugins.localAsrStepDownloadPrefix": "Скачайте архив для своей платформы со страницы",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "(около 8 МБ в Windows x64, около 10 МБ в Linux x64)",
  "plugins.localAsrStepExtract": "Распакуйте его в {path} (подойдёт папка программы или папка данных; сканируются обе, приоритет у папки программы)",
  "plugins.localAsrStepModel":
    "Скачайте модель (например, {model}, около 148 МБ) и поместите её в {modelsDir} внутри папки плагина",
  "plugins.localAsrStepManifest":
    "Поместите {manifest} в ту же папку; пример реализации см. в {exampleDir}",
  "plugins.localAsrNote":
    "Приложение не включает бинарники или модели whisper: модели занимают много места, а хотя whisper.cpp распространяется по лицензии MIT, готовые сборки нужно получать отдельно. Плагин работает в отдельном процессе, поэтому его сбой не влияет на приложение.",

  // ── Локальный плагин эмбеддингов: пустое состояние ──
  "plugins.localEmbeddingEmpty": "Локальный плагин эмбеддингов ещё не установлен.",
  "plugins.localEmbeddingStepDownloadPrefix": "Скачайте архив для своей платформы со страницы",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "(в Windows выберите пакет win-x64 с DLL; после распаковки DLL должны лежать рядом с исполняемым файлом)",
  "plugins.localEmbeddingStepExtract": "Распакуйте его в {path} (подойдёт папка программы или папка данных; сканируются обе, приоритет у папки программы)",
  "plugins.localEmbeddingStepModel": "Поместите модель GGUF в {modelsDir} внутри папки плагина",
  "plugins.localEmbeddingStepManifest":
    "Поместите {manifest} в ту же папку; пример реализации см. в {exampleDir}",
  "plugins.localEmbeddingNote":
    "Приложение не включает llama.cpp или модели GGUF (модели занимают сотни МБ). Плагин работает в отдельном процессе, поэтому его сбой не влияет на приложение. В Windows путь к плагину должен содержать только ASCII: llama.cpp может не открыть пути с не-ASCII символами.",

  // ── Плагины экспорта: pandoc — обязательная зависимость ──
  "plugins.pandocMissingBadge": "не установлен",
  "plugins.envChecking": "Проверка среды экспорта…",
  "plugins.envProbeFailed": "Ошибка проверки среды",
  "plugins.envRetry": "Проверить снова",
  "plugins.envProbeTimeout": "Проверка среды экспорта превысила время ожидания. Попробуйте ещё раз.",
  "plugins.pluginListTimeout": "Превышено время ожидания загрузки списка плагинов. Попробуйте ещё раз.",
  "plugins.pandocMissingHint":
    "Плагины экспорта — это всего лишь Lua-фильтры стилей для pandoc; без pandoc экспорт невозможен.",
  "plugins.pandocInstallLink": "Руководство по установке pandoc",
  "plugins.exporterEmpty": "Плагины экспорта пока недоступны.",
  "plugins.exporterStepPandocPrefix": "Установите",
  "plugins.exporterStepPandocLink": "pandoc (≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    " — в Windows выполните winget install JohnMacFarlane.Pandoc или используйте официальный установщик; в macOS — brew install pandoc; в Linux — apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "Поместите папку экспортёра в {path} (сканируются папка программы или папка данных)",
  "plugins.exporterStepReference":
    "В папке должны быть manifest.json и filter.lua; шаблон см. в {exampleDir}",
  "plugins.exporterStepPdf":
    "Для экспорта в PDF также нужны PDF-движок pandoc (рекомендуется typst) и шрифты CJK — без них китайский текст молча исчезнет из PDF",
  "plugins.exporterNote":
    "Приложение не включает pandoc: pandoc распространяется по лицензии GPL v2+, и его включение в поставку создало бы обязанность предоставить исходный код. Плагин — это только фильтр стиля; после установки pandoc нажмите \"Обновить\" — перезапуск не нужен.",

  // ── Столбцы таблицы ──
  "plugins.columnName": "Название",
  "plugins.columnSource": "Источник",
  "plugins.columnVersion": "Версия",
  "plugins.columnType": "Тип",
  "plugins.columnCapabilities": "Возможности",
  "plugins.columnModelId": "ID модели",
  "plugins.columnDimension": "Размерность",
  "plugins.columnSupportedFormats": "Поддерживаемые форматы",
  "plugins.columnDescription": "Описание",
  "plugins.columnStatus": "Статус",
  "plugins.columnRuntime": "Среда выполнения",
  "plugins.columnLanguages": "Языковые группы",

  // ── Локальный OCR-плагин ──
  "plugins.localOcrTitle": "Локальные OCR-плагины",
  "plugins.localOcrEmpty": "Локальный OCR-плагин ещё не установлен.",
  "plugins.localOcrStepExtract":
    "Распакуйте пакет OCR-плагина в {path} (подойдёт папка программы или папка данных; сканируются обе, приоритет у папки программы)",
  "plugins.localOcrStepManifest":
    "В папке плагина должны быть {manifest}, языковые конфигурации и модели; пример см. в {exampleDir}",
  "plugins.localOcrNote":
    "Приложение не включает OCR-движок: PaddleOCR-json работает в отдельном процессе, поэтому его сбой не влияет на приложение. Первый выпуск поддерживает только Windows x64 и требует процессор класса AVX (старые Pentium / Celeron / Atom не гарантируются). Сканирование PDF в библиотеке документов пока не подключено, а результаты пробной проверки не записываются в библиотеку.",
  "plugins.ocrTrialTitle": "Проверить распознавание",
  "plugins.ocrTrialHint": "Выберите локальное изображение для проверки; результат не записывается в библиотеку.",
  "plugins.ocrPluginLabel": "Плагин",
  "plugins.ocrLanguageLabel": "Язык распознавания",
  "plugins.ocrPickImage": "Выбрать изображение",
  "plugins.ocrNoImage": "Изображение не выбрано",
  "plugins.ocrRecognize": "Распознать",
  "plugins.ocrRecognizing": "Распознавание…",
  "plugins.ocrSelectImageFirst": "Сначала выберите изображение.",
  "plugins.ocrNoUsablePlugin":
    "Нет подходящего OCR-плагина: проверьте исполняемый файл, конфигурации моделей и среду выполнения.",
  "plugins.ocrImageFilterName": "Изображения",
  "plugins.ocrResultTitle": "Результат распознавания",
  "plugins.ocrEmptyResult": "Текст не распознан.",
  "plugins.ocrElapsed": "Затрачено {ms} мс",
  "plugins.ocrLineMeta": "Строка {index} · оценка {score}",
  "plugins.ocrLineBox": "Область {box}",
  "plugins.ocrLanguageChinese": "Упрощённый китайский",
  "plugins.ocrLanguageChineseCht": "Традиционный китайский",
  "plugins.ocrLanguageEnglish": "Английский",
  "plugins.ocrLanguageJapanese": "Японский",
  "plugins.ocrLanguageKorean": "Корейский",
  "plugins.ocrLanguageCyrillic": "Кириллица",

  // ── Плагины PDF-движков (среда выполнения для --pdf-engine pandoc) ──
  "plugins.localPdfEngineTitle": "Плагины PDF-движков",
  "plugins.localPdfEngineEmpty": "Плагин PDF-движка ещё не установлен.",
  "plugins.localPdfEngineStepExtract":
    "Распакуйте пакет плагина PDF-движка в {path} (подойдёт папка программы или папка данных; сканируются обе, приоритет у папки программы)",
  "plugins.localPdfEngineStepManifest":
    "Поместите {manifest} в папку плагина: type должен быть pandoc-pdf-engine, pandoc_engine — канонический ключ движка (сначала поддерживается typst), а entry указывает на исполняемый файл; пример см. в {exampleDir}",
  "plugins.localPdfEngineNote":
    "Приложение не включает PDF-движок: первым поддерживается Typst (установите его в системе или используйте встроенный пакет с ним). Плагины имеют приоритет над одноимённым движком в PATH; если несколько плагинов заявляют один и тот же движок, приложение сообщает о конфликте, а не выбирает его молча по порядку сканирования. Встроенный пакет всё равно использует системные шрифты CJK.",

  // ── Источник плагина ──
  "plugins.sourceBundled": "Входит в состав приложения",
  "plugins.sourceUser": "Пользовательский",

  // ── Источник среды выполнения (пакет плагина или система) ──
  "plugins.runtimeSystem": "Системная",
  "plugins.runtimeBundled": "Встроенная",
  "plugins.runtimeSystemHint":
    "Вызывает программу, установленную в системе (whisper-cli / pandoc в PATH); минимальный пакет по умолчанию",
  "plugins.runtimeBundledHint":
    "Содержит среду выполнения внутри пакета плагина; установка в систему не требуется (пакет plus)",

  // ── Статусы ──
  "plugins.statusReady": "Готов",
  "plugins.statusExecutableMissing": "Нет исполняемого файла",
  "plugins.statusModelMissing": "Нет модели",
  "plugins.statusPandocMissing": "pandoc не найден",
  "plugins.columnPdfEngineKey": "Ключ движка",
  "plugins.columnEntry": "Точка входа",
};

// Страница настроек (SettingsPage.svelte) — русский
export const settings: Record<string, string> = {
  // ── Загрузка и уведомления ──
  "settings.loading": "Загрузка…",
  "settings.configSaved": "Настройки сохранены",
  "settings.unsavedLeave": "На этой странице есть несохранённые настройки. При уходе они будут потеряны. Всё равно уйти?",
  "settings.savedWithWarnings": "Сохранено, предупреждений: {n}",
  "settings.savedWarningsTitle": "Показать подробности предупреждений",
  "settings.confirmDeleteKey":
    "Удалить этот API Key из системного хранилища ключей? Связанные задачи сразу начнут завершаться ошибкой аутентификации, и восстановить ключ будет нельзя.",
  "settings.keyStored": "Ключ сохранён в системном хранилище ключей",
  "settings.keyDeleted": "Ключ удалён",
  "settings.defaultWakeWord": "Новое слово активации",
  "settings.wakeWordItem": "Слово активации {n}",
  "settings.thresholdItem": "Чувствительность {n}",

  // ── Подсказки о переключателях и параметрах ──
  "settings.tagInstant": "Применено",
  "settings.tagPending": "Не сохранено",
  "settings.applied": "Применено",
  "settings.pendingHint": "Некоторые параметры ещё не сохранены — нажмите \"Сохранить\", чтобы записать их.",
  "settings.noPendingHint": "Все параметры сохранены. Переключатели применяются сразу.",

  // ── Поток обработки ──
  "settings.flow": "Поток обработки",
  "settings.autoAsr": "Авто-расшифровка (ставить в очередь сразу после импорта)",
  "settings.autoLlm": "Авто-обобщение (ставить в очередь сразу после расшифровки)",
  "settings.chineseSimplified": "Преобразовать китайский в упрощённый",
  "settings.simplifyAll": "Существующие расшифровки",
  "settings.simplifyAllAction": "Преобразовать в упрощённый",
  "settings.simplifyAllRunning": "Преобразование…",
  "settings.simplifyAllConfirm": "Преобразовать существующие расшифровки и обработанные черновики в упрощённый китайский? Ваши собственные правки останутся без изменений.",
  "settings.simplifyAllDone": "Преобразовано расшифровок: {n}",
  "settings.hintSimplifyAll": "Только расшифровки и обработанный текст",
  "settings.hintFlow":
    "Обе автоматизации по умолчанию выключены: записи и просканированные файлы только регистрируются. Нажмите \"Обработать\" в библиотеке записей, чтобы обработать всё сразу: нерасшифрованные записи ставятся в очередь на расшифровку, а расшифрованные без обработанного черновика — на обобщение. Включите \"Авто-расшифровку\", чтобы ставить их в очередь сразу после импорта; \"Авто-обобщение\" определяет, следует ли за расшифровкой обобщение.",

  // ── Общие ──
  "settings.general": "Общие",
  "settings.uiLanguage": "Язык интерфейса",
  "settings.languageSystem": "Как в системе",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "Тема",
  "settings.themeSystem": "Как в системе",
  "settings.themeLight": "Светлая",
  "settings.themeDark": "Тёмная",
  "settings.recursiveScan": "Включать подпапки",

  // ── Запись ──
  "settings.recording": "Запись",
  "settings.maxDurationSecs": "Макс. длительность записи (секунды)",
  "settings.silenceThreshold": "Порог тишины (RMS)",
  "settings.silenceWarnSecs": "Задержка предупреждения о тишине (секунды)",

  // ── Архив ──
  "settings.archive": "Архив",
  "settings.archiveStrategy": "Стратегия архивирования",
  "settings.archiveNone": "Не архивировать автоматически",
  "settings.archiveCopy": "Только копировать",
  "settings.archiveMove": "Перемещать исходный файл (импорт всё равно копируется)",
  "settings.archiveDir": "Папка архива",
  "settings.openArchiveDir": "Открыть папку архива",
  "settings.hintArchive":
    "Выполняется после успешной доработки. Копирование оставляет дубликат в assets/archive внутри папки данных. Перемещение применяется только к записям, созданным в приложении; импортированные файлы никогда не удаляются из своих папок. Ошибка архивирования не влияет на результат — повторите попытку из развёрнутой строки в библиотеке записей.",

  // ── Слово активации ──
  "settings.wakeWord": "Слово активации",
  "settings.enable": "Включить",
  "settings.sensitivity": "Чувствительность",
  "settings.kwsMicCheck": "Проверка микрофона",
  "settings.kwsMicCheckAction": "Проверить микрофон",
  "settings.kwsMicChecking": "Проверка…",
  "settings.kwsMicOk": "микрофон доступен",
  "settings.kwsMicFail": "микрофон недоступен",
  "settings.kwsNeedMic":
    "Чтобы включить слово активации, микрофон должен пройти проверку: команды принимаются через микрофон, и при неисправном устройстве они никогда не поступят.",
  "settings.commandWindowMs": "Окно команды (мс)",
  "settings.hintCommandWindow":
    "После активации команды \"Старт\"/\"Стоп\" принимаются в течение этого окна",
  "settings.cooldownMs": "Пауза перед следующей командой (мс)",
  "settings.playSound": "Воспроизводить звуковой сигнал",
  "settings.showPopup": "Показывать главное окно при срабатывании слова активации",
  "settings.addWakeWord": "Добавить слово активации",
  "settings.noteWakeWordUsage":
    "Для слов активации избегайте частых слов из совещаний. \"Старт\" и \"Стоп\" слишком часто звучат на встречах, поэтому здесь они используются только как <strong>команды</strong>: сначала разбудите приложение, затем отдайте команду.",
  "settings.noteWakeWordEngine":
    "Для слов активации избегайте частых слов из совещаний. \"Старт\" и \"Стоп\" слишком часто звучат на встречах, поэтому они используются только как <strong>команды</strong>: сначала произнесите слово активации, затем отдайте команду в течение окна команды.",

  // ── Удалённые ASR / LLM / векторное хранилище: общие подписи ──
  "settings.baseUrl": "Base URL",
  "settings.model": "Модель",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "Установлен (введите новый для замены)",
  "settings.keyPlaceholderUnset": "Не установлен",

  // ── Модель ASR ──
  "settings.remoteAsr": "Модель ASR",
  "settings.timeoutSecs": "Тайм-аут (секунды)",

  // ── LLM ──
  "settings.temperature": "Температура",
  "settings.maxOutputTokens": "Макс. число выходных токенов",
  "settings.mapThresholdTokens": "Порог Map-Reduce (токены)",
  "settings.hintMapReduce": "Более длинный текст обрабатывается через Map-Reduce при превышении этого значения",

  // ── Задачи ──
  "settings.tasks": "Задачи",
  "settings.concurrency": "Макс. параллельность",
  "settings.hintConcurrency": "Вступает в силу после перезапуска приложения",
  "settings.maxRetry": "Макс. число повторов",
  "settings.chunkMaxMib": "Лимит размера фрагмента (MiB)",
  "settings.hintChunkMaxMib": "Удалённый лимит — 25MiB; оставьте небольшой запас",
  "settings.chunkOverlapSecs": "Перекрытие фрагментов (секунды)",
  "settings.taskTimeoutSecs": "Тайм-аут задачи (с)",
  "settings.hintTaskTimeout": "Жёсткий тайм-аут одной попытки выполнения задачи; при превышении задача прерывается и помечается как неуспешная, чтобы зависшая задача не занимала всю очередь.",

  // ── Окно и трей ──
  "settings.windowAndTray": "Окно и трей",
  "settings.trayEnabled": "Включить системный трей",
  "settings.trayOn": "Трей включён",
  "settings.trayOff": "Трей отключён",
  "settings.hintTray": "Если выключено, значок в трее не регистрируется; закрытие или свёртывание окна не будет скрывать его в трей.",
  "settings.closeToTray": "Скрывать в трей при закрытии",
  "settings.hintKeepRunning": "При закрытии окно скрывается в трей, а приложение продолжает работать в фоне; для слова активации и глобальных горячих клавиш приложение должно оставаться запущенным",
  "settings.minimizeToTray": "Свёртывать в трей",
  "settings.hintMinimizeToTray": "Кнопка свёртывания скрывает окно в трей вместо панели задач; сначала включите системный трей",
  "settings.autostart": "Запускать в трее при входе",
  "settings.hintAutostart": "Запускается в фоне после входа в Windows; сначала включите системный трей. Выключение общего переключателя трея также отключает этот параметр",

  // ── Глобальные сочетания клавиш ──
  "settings.shortcuts": "Глобальные сочетания клавиш",
  "settings.shortcutsEnabled": "Включить глобальные сочетания клавиш",
  "settings.shortcutsHint": "Работают, даже когда окно не в фокусе, например CommandOrControl+Shift+R",
  "settings.shortcutRecord": "Начать / остановить запись",
  "settings.shortcutKws": "Переключить прослушивание слова активации",
  "settings.shortcutSilence": "Вставить маркер тишины",
  "settings.shortcutPlaceholder": "Оставьте пустым, чтобы отвязать",
  "settings.shortcutsFailed": "Не удалось зарегистрировать эти сочетания клавиш:",
  "settings.shortcutDuplicate": "Совпадает с другим сочетанием",
  "settings.shortcutRejected": "Отклонено системой: {reason}",

  // ── Движок слова активации ──
  "settings.wakeEngine": "Движок распознавания слова активации",
  "settings.kwsModelMissingTitle": "Папка модели KWS не найдена: ",
  "settings.kwsModelMissingHint":
    "Скачайте китайскую модель KWS для sherpa-onnx (encoder/decoder/joiner/tokens) и поместите её в эту папку.",

  // ── Диаризация говорящих ──
  "settings.diarization": "Диаризация говорящих",
  "settings.diarizationModelMissingTitle": "Модель диаризации не найдена: ",
  "settings.diarizationModelMissingHint":
    "Нужны модель сегментации pyannote и модель эмбеддингов 3D-Speaker (обе .onnx).",
  "settings.noteDiarization":
    "Результаты диаризации наносятся на сегменты расшифровки по перекрытию во времени (сегменты с перекрытием менее 30% остаются без метки, чтобы избежать ложных срабатываний из-за наложения голосов). Диаризацию одной записи можно запустить на странице \"Библиотека\".",

  // ── Модель эмбеддингов ──
  "settings.vectorKb": "Модель эмбеддингов",
  "settings.vectorDimension": "Размерность векторов",
  "settings.hintRebuildIndex": "После смены модели требуется перестроить индекс",
  "settings.topK": "Количество извлекаемых результатов",
  "settings.kbProvider": "Источник эмбеддингов",
  "settings.kbProviderRemote": "Удалённый API",
  "settings.kbProviderLocal": "Локальный плагин",
  "settings.kbLocalPlugin": "Локальная модель эмбеддингов",
  "settings.kbLocalPluginAuto": "Автоматически (первый подходящий плагин)",
  "settings.kbLocalNoPlugin":
    "Пока нет подходящего локального плагина эмбеддингов. Следуйте шагам на странице \"Плагины\", чтобы установить llama-embedding и модель GGUF.",
  "settings.hintKbLocal":
    "Полностью офлайн: llama.cpp работает как подпроцесс и загружает локальную модель GGUF. Локальные и удалённые векторы несовместимы, поэтому после переключения необходимо перестроить индекс.",
  "settings.hintKbRemote":
    "Вызывает совместимую с OpenAI конечную точку /v1/embeddings. Удалённые и локальные векторы несовместимы, поэтому после переключения необходимо перестроить индекс.",

  // ── Движок расшифровки ──
  "settings.asrProvider": "Движок расшифровки",
  "settings.asrProviderRemote": "Удалённый API",
  "settings.asrProviderLocal": "Локальный ASR-плагин",
  "settings.asrLocalPlugin": "Локальный ASR-плагин",
  "settings.asrLocalPluginAuto": "Автоматически (первый подходящий плагин)",
  "settings.asrLocalNoPlugin":
    "Пока нет подходящего локального ASR-плагина. Следуйте шагам на странице \"Плагины\", чтобы установить whisper-local и файл его модели.",
  "settings.hintAsrLocal":
    "Полностью офлайн: вызывает локальный плагин whisper-cli для обработки аудио. После выбора локального варианта удалённый API больше не участвует в расшифровке.",
  "settings.hintAsrRemote":
    "Вызывает совместимую с OpenAI конечную точку /v1/audio/transcriptions. При сбое удалённого сервиса перехода на локальный вариант НЕ происходит; при необходимости переключитесь на него вручную.",

  // ── Страница моделей ──
  "models.lead":
    "Здесь находятся облачные модели и учётные данные API. После редактирования сохраните настройки внизу; API Key отдельно записываются в системное хранилище ключей и никогда не сохраняются в файл конфигурации.",

  // ── Экспорт ──
  "settings.export": "Экспорт",
  "settings.pandocPath": "Путь к pandoc",
  "settings.exportDefaultDir": "Папка экспорта по умолчанию",
  "settings.exportDefaultDirPlaceholder": "Пусто — папка exports внутри папки данных",
  "settings.exportDefaultDirChoose": "Выбрать папку…",
  "settings.exportDefaultDirClear": "Использовать по умолчанию",
  "settings.placeholderPandocPath": "Используется, если pandoc не найден в PATH",
  "settings.pdfEngine": "PDF-движок",
  "settings.pdfEngineAuto": "Авто (предпочесть typst)",
  "settings.pdfEngineFromPlugin": "плагин: {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "PDF-движок не обнаружен — экспорт в PDF недоступен",
  "settings.defaultExporter": "Плагин экспорта по умолчанию",
  "settings.defaultExporterNone": "Без плагина (стандартный стиль pandoc)",
  "settings.exporterBundled": "встроенный",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "pandoc не найден: можно экспортировать только Markdown, другие форматы недоступны.",

  // ── Статусы ──
  "settings.enabled": "Включено",
  "settings.disabled": "Отключено",
  "settings.modelReady": "Модель готова",
  "settings.modelMissing": "Модель отсутствует",

  // ── Кнопки действий ──
  "settings.save": "Сохранить",
  "settings.delete": "Удалить",
  "settings.saveConfig": "Сохранить настройки",

  // ── Примечания ──
  "settings.noteKeychain":
    "Ключи записываются в системное хранилище ключей (Windows Credential Manager / macOS Keychain / Linux Secret Service); в файле конфигурации и базе данных никогда не хранится открытый текст.",

  // ── Проверка среды ──
  "settings.environmentTitle": "Проверка среды",
  "settings.environmentRecheck": "Проверить снова",

  // ── Очистка хранилища ──
  "settings.storageCleanup": "Очистить хранилище",
  "settings.storageBusyLabel": "Очистка…",
  "settings.storageBusy": "Выполняется задач: {n}. Дождитесь их завершения перед очисткой.",
  "settings.storageNothing": "Нет временных файлов для очистки.",
  "settings.storageConfirm": "Освободить около {size} временных файлов (записи и расшифровки не затрагиваются). Продолжить?",
  "settings.storageDone": "Очищено, освобождено {size}.",
  "settings.storageDonePartial": "Освобождено {size}; не удалось очистить элементов: {n}.",
  "settings.storageCat.serverLogs": "Журналы локального сервера эмбеддингов",
  "settings.storageCat.asrProbe": "Тестовое аудио для расшифровки",
  "settings.storageCat.exportTmp": "Временные папки экспорта",
  "settings.storageCat.asrStage": "Папка промежуточных данных расшифровки",
  "settings.storageCat.chunks": "Оставшиеся фрагменты аудио",
  "settings.environmentPdfEngine": "PDF-движок",
  "settings.environmentCjkFont": "Шрифт CJK",
  "settings.environmentMic": "Микрофон",
  "settings.environmentMicUnavailable": "Захват недоступен",
  "settings.micNoSignal": "Открывается, но звукового сигнала нет",
  "settings.environmentMicOpenSettings": "Открыть настройки микрофона",
  "settings.environmentNotInstalled": "Не установлено",
  "settings.environmentNotDetected": "Не обнаружено",
  "settings.environmentFfmpegOptional": " (необязательно — звук декодируется встроенным декодером, поэтому без ffmpeg всё работает)",
  "settings.environmentFfmpegBroken": "Найден, но не запускается",
  "settings.environmentPdfEngineRecommended": " (рекомендуется typst)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc распространяется по лицензии GPL v2+, поэтому его включение в установщик создало бы обязанность предоставить исходный код; пользователи устанавливают его сами, а приложение только обнаруживает и вызывает его. Без шрифта CJK китайский текст в PDF **полностью исчезнет** (не превратится в кракозябры), поэтому перед экспортом проверяется его наличие.",
  "settings.pandocSourcePath": "(из PATH)",
  "settings.pandocSourceConfigured": "(из указанного пути)",
  "settings.pandocSourcePlugin": "(из встроенного плагина)",

  // ── Проверка подключения и отключение моделей ──
  "models.testAction": "Проверить подключение",
  "models.testing": "Проверка…",
  "models.testOk": "Подключение работает",
  "models.testFail": "Ошибка подключения",
  "models.asrDisabledHint": "Если отключено, расшифровка недоступна (не запускаются ни локальный, ни удалённый вариант).",
  "models.llmDisabledHint": "Если отключено, автоматическое обобщение пропускается без постановки в очередь; при нажатии \"Обобщить\" вручную появится сообщение о том, что LLM отключена в настройках моделей.",
  "models.kbDisabledHint": "Если отключено, раздел вопросов и ответов по базе знаний недоступен; существующие данные индекса сохраняются.",
  "settings.recycleRetention": "Срок хранения в корзине",
  "settings.hintRecycleRetention": "Удалённые записи/расшифровки/протоколы сначала попадают в корзину приложения; по истечении срока или при ручной очистке они перемещаются в корзину ОС и никогда не удаляются безвозвратно.",
  "settings.recycleDays7": "7 дней (одна неделя)",
  "settings.recycleDays30": "30 дней (один месяц)",
  "settings.recycleDays90": "90 дней (один квартал)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "Язык интерфейса также используется для вывода сводок, редактуры и ответов на вопросы. Локальная SenseVoice поддерживает только китайский, английский, японский, корейский и кантонский; для остальных языков включается автоопределение. Локальные модели эмбеддингов оптимизированы для китайского, поэтому поиск по базе знаний на других языках может работать хуже.",
};

// Уведомления бэкенда (`UserNotice`) — русский
export const notice: Record<string, string> = {
  // ── Проверка конфигурации ──
  "notice.config.concurrencyZero": "Параллелизм задач равен 0 — задачи не могут выполняться",
  "notice.config.chunkMaxZero": "Ограничение размера фрагмента равно 0 — разбиение не сработает",
  "notice.config.asrBaseUrlEmpty": "Пустой Base URL удалённого ASR",
  "notice.config.llmBaseUrlEmpty": "Пустой Base URL LLM",
  "notice.config.kwsNoWakeWords": "Слежение за ключевыми словами включено, но слово активации не задано",
  "notice.config.kwsThresholdMismatch":
    "Количество слов активации и значений чувствительности различается; недостающие заполнятся значениями по умолчанию",

  // ── Чтение и запись конфигурации ──
  "notice.config.readFailed": "Не удалось прочитать файл конфигурации; используются значения по умолчанию: {error}",
  "notice.config.parseFailed": "Файл конфигурации повреждён; используются значения по умолчанию: {error}",
  "notice.config.backedUp": "Исходный файл сохранён в резервной копии: {path}",
  "notice.config.backupFailed":
    "Не удалось создать резервную копию исходного файла ({error}); он остался на месте и будет перезаписан при следующем сохранении",
  "notice.config.migrated":
    "Настройки обновлены: авто-расшифровка и авто-обобщение теперь по умолчанию выключены. Для пакетной обработки используйте “Обработать” в библиотеке записей.",

  // ── Среда экспорта ──
  "notice.export.customPandocMissing":
    "Указанный путь к pandoc не существует ({path}); используется pandoc из PATH",
  "notice.export.pluginPandoc":
    "Используется pandoc из комплекта плагина экспорта (не системный). Для лучшей совместимости рекомендуется установить системный pandoc.",
  "notice.export.pandocMissing":
    "pandoc не найден. Установите его, чтобы включить экспорт в docx / pdf / html (экспорт в md всё ещё работает).",
  "notice.export.pandocOld":
    "pandoc {version} устарел; рекомендуется обновить до 3.0+ (движку Typst и подсказкам по шрифтам CJK нужна версия 3.x)",
  "notice.export.noPdfEngine":
    "Не найден подходящий PDF-движок (рекомендуется typst); экспорт в PDF недоступен",
  "notice.export.pdfEngineConflict":
    "PDF-движок {engine} заявлен несколькими плагинами ({plugins}); движок пропущен. Оставьте только один из них.",
  "notice.export.pdfEngineRuntimeMissing":
    "PDF-движок {engine} из плагина {plugin} недоступен: отсутствует исполняемый файл ({path})",
  "notice.export.noCjkFont":
    "Шрифт CJK не обнаружен; китайский текст в PDF может отображаться пустым (а не искажённым)",

  // ── Результат экспорта ──
  "notice.export.cjkFontMissing":
    "Системный шрифт CJK не обнаружен: китайский текст в PDF может полностью исчезнуть. Установите шрифт Noto CJK и повторите попытку.",
  "notice.export.verifyFailed":
    "Не удалось проверить китайский текст в PDF (сбой pdftotext): {detail}",
  "notice.export.verifyNoPdftotext":
    "Не удалось проверить китайский текст в PDF: pdftotext (poppler) не установлен. Если при открытии китайский текст отсутствует, установите шрифт CJK и экспортируйте снова.",
  "notice.export.verifyError": "Не удалось проверить китайский текст в PDF: {detail}",

  // ── Ошибки команд (error.*) ──
  "error.library.pathMissing": "Папка не существует: {path}",
  "error.library.pathInvalid": "Не удалось определить путь к папке: {path}",
  "error.library.pathNotDir": "Это не папка: {path}",
  "error.library.pathOverlap":
    "Эта папка пересекается с включённой библиотекой “{name}” (та же папка или вложенная). Сначала удалите одну из них, иначе одни и те же файлы будут импортированы и расшифрованы дважды.",
  "error.library.notFound": "Библиотека записей не найдена: {id}",
  "error.database.locked": "База данных временно недоступна. Попробуйте ещё раз.",
  "error.database.queryFailed": "Не удалось прочитать локальные данные. Попробуйте ещё раз: {detail}",
  "error.export.transcriptMissing": "Расшифровка не существует; возможно, она была удалена",
  "error.export.pluginMissing": "Плагин экспорта не найден: {id}",
  "error.export.pandocMissing":
    "pandoc не найден. Установите его и повторите попытку (экспорт в md всё ещё работает).",
  "error.task.notCancellable":
    "Задача не существует или уже завершена; её нельзя отменить",
  "error.task.notSuspendable":
    "Задача не существует или уже выполняется; её нельзя приостановить",
  "error.task.notResumable":
    "Задача не существует или не приостановлена; её нельзя возобновить",
  "error.task.notDeletable":
    "Задача не существует или сейчас выполняется (сначала отмените её)",
  "error.task.stillRunning":
    "Задача всё ещё выполняется; дождитесь её завершения, прежде чем повторить попытку",
  "error.task.notRetryable": "Задача не существует или всё ещё в очереди либо выполняется",
  "error.recording.archiveDisabled":
    "Стратегия архивирования — “не архивировать автоматически”",
  "error.kb.disabled": "База знаний отключена в настройках моделей",
  "error.llm.disabled": "LLM отключена в настройках моделей",
  "error.transcript.noText":
    "Пока нет текста для обобщения. Сначала расшифруйте или отредактируйте его.",
  "error.transcript.notFound": "Расшифровка не существует; возможно, она была удалена",
  "error.transcript.noRecording":
    "У этой расшифровки нет связанной записи, поэтому её нельзя обобщить",
  "error.transcript.emptyTitle": "Название не может быть пустым",
  "error.secret.notFound": "Секрет не существует",
  "error.secret.unavailable": "Системное хранилище ключей недоступно: {detail}",
  "error.secret.failed": "Ошибка работы с хранилищем ключей: {detail}",
  "error.diarization.modelMissing":
    "Папка модели диаризации говорящих не найдена. Поиск выполнялся в: {paths}",
  "error.diarization.noTranscript":
    "У этой записи ещё нет расшифровки, поэтому диаризацию нельзя запустить",
  "error.diarization.decodeFailed":
    "Эту запись нельзя использовать для диаризации (сначала нормализуйте аудио): {detail}",
  "error.recording.notFound": "Запись не найдена: {uuid}",
  "error.docs.changedDuringProcess":
    "Документ изменился во время обработки. Результат отброшен; попробуйте ещё раз.",
  "error.llmTemplate.missingPlaceholder":
    "В шаблоне промпта отсутствует плейсхолдер {placeholder}. Добавьте его в пользовательский промпт перед сохранением.",
  "notice.kb.syncFailed":
    "Не удалось синхронизировать базу знаний в фоновом режиме; задача снова поставлена в очередь на автоматическую повторную попытку позже: {error}",
};

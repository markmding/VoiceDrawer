// Страница записи (RecordPage.svelte) — русский
export const record: Record<string, string> = {
  // ── Режим записи ──
  "record.modeClick": "Нажмите для запуска/остановки",
  "record.modePress": "Удерживайте для записи",

  // ── Состояние ──
  "record.statusRecording": "Идёт запись",
  "record.statusListening": "Ожидание слова активации",
  "record.statusIdle": "Ожидание",

  // ── Срабатывание слова активации ──
  "record.keywordHit": "Обнаружено слово активации \"{keyword}\"",

  // ── Сообщения, когда команда не выполнена ──
  "record.kwsNotApplied": "Команда не выполнена: {reason}",
  "record.silenceMarked": "Вставлен маркер тишины на {n} с",
  "record.silenceNeedsRecording": "Маркеры тишины доступны только во время записи",
  "record.silenceDetected": "Звук не обнаружен в течение {n} с — проверьте устройство ввода",
  "record.maxDurationReached": "Достигнута максимальная длительность записи ({n} с) — запись остановлена автоматически",
  "record.kwsReasonNotRecording": "сейчас нет записи",
  "record.kwsReasonAlreadyRecording": "запись уже идёт",
  "record.kwsReasonAlreadyPaused": "запись уже приостановлена",
  "record.kwsReasonNotPaused": "запись не приостановлена",
  "record.kwsReasonStartFailed": "не удалось начать запись — проверьте микрофон",
  "record.kwsReasonStopFailed": "не удалось остановить запись — посмотрите ошибку на этой странице",
  "record.kwsReasonUnknown": "неизвестная причина",

  // ── Состояние прослушивания слова активации (KWS) ──
  "record.kwsState": "Состояние: {state}",
  "record.kwsStateWaiting": "Ожидание слова активации",
  "record.kwsStateCommandWindow": "Окно команды",
  "record.kwsStateCooldown": "Пауза перед следующей командой",
  "record.kwsWakeWords": "Слова активации: {words}",
  "record.listSeparator": ", ",

  // ── Индикатор уровня ──
  "record.levelLabel": "Уровень",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "Показывает пик последней самопроверки; обновляется только во время записи",
  "record.levelNoProbeHint": "Самопроверка ещё не проводилась, поэтому данных об уровне нет. Запустите её, чтобы увидеть пик.",

  // ── Кнопки действий ──
  "record.holdToRecord": "Удерживайте для записи",
  "record.releaseToStop": "Отпустите, чтобы остановить",
  "record.startRecording": "Начать запись",
  "record.stopRecording": "Остановить запись",
  "record.startKeywordListening": "Запустить прослушивание слова активации",
  "record.stopKeywordListening": "Остановить прослушивание слова активации",

  // ── Боковая панель: устройство ввода ──
  "record.inputDeviceTitle": "Устройство ввода",
  "record.systemDefaultDevice": "Системное по умолчанию",
  "record.defaultDeviceSuffix": " (по умолчанию)",

  // ── Боковая панель: параметры захвата ──
  "record.activeDevice": "Активное устройство",
  "record.diagnosticsTitle": "Самопроверка микрофона",
  "record.captureParamsTitle": "Параметры захвата",
  "record.channels": "Каналы",
  "record.nativeSampleRate": "Собственная частота дискретизации устройства",
  "record.targetSampleRate": "Целевая частота дискретизации",
  "record.format": "Формат",
  "record.formatValue": "16bit · моно · WAV",
  "record.sampleRateValue": "{rate} Гц",

  // ── Боковая панель: подсказка о библиотеке ──
  "record.libraryTitle": "Библиотека",
  "record.hintSavedAs": "Автоматически сохраняется как",
  "record.timestampPlaceholder": "метка времени",
  "record.hintQueued":
    "и добавляется в библиотеку. Для расшифровки используйте «Библиотека → Обработать» или включите «Авто-расшифровку» в разделе «Настройки → Поток обработки».",

  // ── Боковая панель: обновление устройств и резервный вариант ──
  "record.refreshDevices": "Обновить",
  "record.refreshDevicesTitle": "Повторно найти устройства ввода",
  "record.deviceRefreshFailed": "Не удалось получить список устройств: {error}",
  "record.noDevices": "Устройства ввода не найдены",
  "record.deviceListHint":
    "Список берётся из системы. Если микрофон отсутствует, сначала включите его в системных настройках звука, затем нажмите \"Обновить\".",
  "record.deviceUnavailable": " (недоступно)",
  "record.deviceFallback":
    "Используется системное устройство по умолчанию \"{actual}\", поскольку \"{requested}\" недоступно.",

  // ── Самопроверка захвата ──
  "record.selfTest": "Проверить",
  "record.selfTesting": "Проверка… говорите в микрофон",
  "record.selfTestOk": "Захват работает: {device} ({rate} Гц · {channels} кан.)",
  "record.selfTestPeak": "Пиковый уровень {peak}",
  "record.selfTestNoSignal":
    "Устройство открывается, но звуковой сигнал не обнаружен (пик {peak}). Микрофон может быть отключён, приглушён аппаратно или занят другой программой.",
  "record.selfTestFailed": "Самопроверка не пройдена",
  "record.openMicSettings": "Открыть настройки микрофона",

  // ── Ошибки захвата: советы по категориям ──
  "record.captureErrorAccessDenied":
    "Система запретила доступ к микрофону. Нажмите \"Открыть настройки микрофона\", разрешите доступ для приложения и повторите попытку.",
  "record.captureErrorDeviceBusy":
    "Микрофон занят другой программой. Закройте приложения, которые записывают звук или находятся в звонке, и повторите попытку.",
  "record.captureErrorDeviceMissing":
    "Микрофон недоступен. Убедитесь, что устройство подключено и включено в системных настройках звука, затем нажмите \"Обновить\".",
  "record.captureErrorConfigUnsupported":
    "Аудиоформат этого устройства не подходит для захвата. Попробуйте другое устройство ввода или переподключите его.",
  "record.captureErrorStreamError":
    "Аудиопоток остановлен: возможно, устройство отключили или отозвали разрешение.",
  "record.captureErrorWriteError":
    "Не удалось записать файл записи: возможно, диск заполнен, недоступен для записи или очередь записи переполнена. Остановите запись, проверьте диск и повторите попытку.",
  "record.captureErrorSilentInput":
    "Устройство открывается, но звуковой сигнал не поступает. Микрофон может быть отключён, приглушён аппаратно или занят другой программой. Проверьте подключение и что он не приглушён, затем повторите попытку.",
  "record.captureErrorOther": "Не удалось захватить звук с микрофона.",
  "record.captureErrorDetail": "Подробности: {message}",
};

// Страница редактора (EditorPage.svelte) — русский
export const editor: Record<string, string> = {
  // ── Пустое состояние и загрузка ──
  "editor.noTranscriptSelected": "Выберите расшифровку в разделе \"Документы\".",
  "editor.goToLibrary": "Перейти к расшифровкам",
  "editor.loading": "Загрузка…",

  // ── Панель инструментов ──
  "editor.back": "Назад",
  "editor.unsavedLeave":
    "Эта расшифровка ещё не сохранена. Всё равно уйти и потерять несохранённые изменения?",
  "editor.leaveAnyway": "Отменить изменения и уйти",
  "editor.saving": "Сохранение…",
  "editor.savedAt": "Сохранено {time}",
  "editor.edited": "Изменено",
  "editor.notModified": "Без изменений",
  "editor.editMode": "Редактирование",
  "editor.previewMode": "Предпросмотр",
  "editor.rawAsr": "Исходная расшифровка",
  "editor.exportPlugin": "Плагин экспорта",
  "editor.exportPluginNone": "Стиль по умолчанию",
  "editor.exportFormat": "Формат экспорта",
  "editor.exportAction": "Экспорт",
  "editor.exporting": "Экспорт…",
  "editor.exportNeedsPandoc": "pandoc не найден: экспортировать можно только Markdown.",
  "editor.editBaseStale": "Расшифровка изменилась после сохранения этого черновика. Проверьте её перед повторной доработкой.",

  // ── Панель исходного ASR ──
  "editor.rawAsrPanelTitle": "Исходный текст расшифровки (эталон только для чтения; доработка его не перезаписывает)",

  // ── Действия и подсказки ──
  "editor.renameTitlePrompt": "Новое название",
  "editor.exportedTo": "Экспортировано в {path}",
  "editor.exportedWithWarnings": "Экспортировано в {path} с предупреждениями:",
  "editor.polish": "Доработать",
  "editor.polishQueued": "Поставлено в очередь на доработку — редактор обновится после завершения",
  "editor.polishFailed": "Ошибка доработки",
  "editor.source.raw": "Исходная расшифровка",
  "editor.source.polished": "Протоколы",
  "editor.source.edit": "Отредактированный черновик",
};

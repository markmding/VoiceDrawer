// Страница библиотеки записей — русский
export const library: Record<string, string> = {
  // ── Заголовки разделов ──
  "library.section.libraries": "Библиотеки",
  "library.section.recordings": "Записи ({n})",

  // ── Столбцы таблицы ──
  "library.column.name": "Название",
  "library.column.path": "Путь",
  "library.column.status": "Статус",
  "library.column.lastScan": "Последнее сканирование",
  "library.column.title": "Название",
  "library.column.fileType": "Тип",
  "library.column.duration": "Длительность",
  "library.column.created": "Добавлено",

  // ── Действия ──
  "library.action.add": "Добавить",
  "library.action.addFolder": "Добавить папку",
  "library.action.remove": "Исключить",
  "library.action.scan": "Сканировать",
  "library.action.scanning": "Сканирование…",
  "library.action.start": "Транскрибировать одним нажатием",
  "library.action.stop": "Остановить",
  "library.action.transcribe": "Расшифровать",
  "library.action.retranscribe": "Расшифровать заново",
  "library.action.transcribing": "Идёт расшифровка, подождите",
  "library.action.chooseFolder": "Выбрать папку",
  "library.action.openFolder": "Открыть папку с файлом",
  "library.action.collapse": "Свернуть",

  // ── Этапы (библиотека отвечает только за расшифровку) ──
  "library.stage.none": "Не запущено",

  // ── Формы ──
  "library.form.pathPlaceholder": "Абсолютный путь к папке с записями",
  "library.form.namePlaceholder": "Отображаемое название (оставьте пустым, чтобы использовать имя папки)",

  // ── Теги ──
  "library.tag.filterLabel": "Фильтр по тегу",
  "library.tag.all": "Все",
  "library.tag.remove": "Удалить тег",
  "library.delete.confirm": "Переместить эту запись в корзину? Аудиофайл останется на месте; запись можно восстановить из корзины приложения.",
  "library.delete.confirmFile": "Переместить эту запись вместе с аудиофайлом в корзину? Восстановить можно из корзины приложения; после истечения срока или очистки корзины они попадут в корзину системы.",
  "library.delete.partial": "Перемещено в корзину, но не удалось переместить файлов: {n}.",
  "library.archive.path": "Архивный файл",
  "library.archive.failed": "Ошибка архивирования",
  "library.archive.retrying": "Архивирование…",
  "library.action.openArchive": "Открыть расположение архива",
  "library.action.retryArchive": "Повторить архивирование",

  "library.tag.placeholder": "Тег",
  "library.tag.button": "Теги",
  "library.tag.manage": "Управление тегами",
  "library.tag.panelTitle": "Управление тегами",
  "library.tag.empty": "Тегов пока нет.",
  "library.tag.add": "Добавить",
  "library.batch.count": "Выбрано: {n}",
  "library.batch.selectAll": "Выбрать все",
  "library.batch.selectOne": "Выбрать {title}",
  "library.batch.transcribe": "Расшифровать",
  "library.batch.tag": "Добавить тег",
  "library.batch.ignore": "Исключить выбранные",
  "library.batch.delete": "Удалить",
  "library.batch.clear": "Снять выделение",
  "library.batch.progress": "Обработка {done}/{total}",
  "library.batch.done": "Готово, элементов: {n}",
  "library.batch.queued": "Поставлено в очередь задач на расшифровку: {n}",
  "library.batch.failed": "Не удалось: {failed} из {total}",
  "library.batch.confirmDelete": "Удалить выбранные записи ({n}) и их файлы на диске? Это действие нельзя отменить.",
  "library.batch.confirmIgnore": "Исключить выбранные записи ({n}) из списка? Файлы на диске не перемещаются и не удаляются; отменить можно в списке исключений.",
  "library.batch.tagPrompt": "Добавить тег выбранным записям ({n}) — введите название тега",

  // ── Предпросмотр и список исключённых файлов ──
  "library.preview.play": "Прослушать",
  "library.preview.stop": "Остановить",
  "library.preview.hint": "Воспроизвести запись в плеере ниже",
  "library.ignore.hint": "Исключённые элементы остаются на диске без изменений; отменить можно в списке исключений.",
  "library.ignore.fileMissing": "Файл отсутствует",
  "library.ignore.restore": "Восстановить",
  "library.ignore.moved": "Восстановлено",
  "library.search.placeholder": "Поиск по названию или имени файла",
  "library.search.format": "Формат",
  "library.search.formatAll": "Все форматы",
  "library.search.time": "Дата добавления",
  "library.search.from": "С",
  "library.search.to": "По",
  "library.search.clear": "Сбросить фильтры",
  "library.search.empty": "Нет записей, соответствующих фильтрам.",
  "library.search.resultCount": "Подходит записей: {n} из {total}",

  // ── Постраничный вывод ──
  "library.list.loadMore": "Показать ещё (осталось {n})",
  "library.list.pageInfo": "Показано {shown} из {total}",

  // ── Статусы ──
  "library.badge.normal": "Норма",
  "library.badge.abnormal": "Ошибка",
  "library.badge.unmounted": "Отключена",

  // ── Пустые состояния ──
  "library.empty.libraries":
    "Библиотек пока нет. Нажмите \"{action}\", чтобы подключить папку с записями.",
  "library.empty.recordings":
    "Записей пока нет. Запишите на странице \"Диктофон\" или подключите внешнюю папку и просканируйте её.",

  // ── Результат сканирования ──
  "library.scan.summary":
    "Сканирование завершено: добавлено {added}, изменено {changed}, пропущено {skipped}, отсутствует {missing}, ошибок {errors}",
  "library.scan.skippedLinks": "Символических ссылок пропущено: {n} (по ним не переходим)",

  "library.process.summary":
    "Запущено: новых {added}, поставлено в очередь на расшифровку {transcribe}, уже в очереди {already}, ошибок {errors}",
  "library.process.nothing": "Нечего расшифровывать",

  // ── Статус записи (нужен только для следующего шага: расшифровать / расшифровать заново) ──
  "library.status.untranscribed": "Не расшифровано",
  "library.status.transcribed": "Расшифровано",
  "library.status.failed": "Ошибка",
  "library.status.missing": "Файл отсутствует",
  "library.hint.fileMissing":
    "Аудиофайл больше не существует на диске. Просканируйте снова для восстановления или удалите эту запись.",

  // ── Источник ──
  "library.source.internal": "Локальная запись",
  "library.source.external": "Внешний импорт",

  // ── Прочее ──
  "library.transcribeTemplateTitle": "Выберите шаблоны",
  "library.asrTemplateLabel": "Шаблон расшифровки (промпт ASR)",
  "library.summarizeTemplateLabel": "Шаблон обобщения (автоматически после расшифровки)",
};

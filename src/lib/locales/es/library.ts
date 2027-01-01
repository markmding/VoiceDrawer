// Library page UI strings —— Spanish
export const library: Record<string, string> = {
  // ── Section titles ──
  "library.section.libraries": "Bibliotecas",
  "library.section.recordings": "Grabaciones ({n})",

  // ── Table columns ──
  "library.column.name": "Nombre",
  "library.column.path": "Ruta",
  "library.column.status": "Estado",
  "library.column.lastScan": "Último escaneo",
  "library.column.title": "Título",
  "library.column.fileType": "Tipo",
  "library.column.duration": "Duración",
  "library.column.created": "Añadido",

  // ── Actions ──
  "library.action.add": "Añadir",
  "library.action.addFolder": "Añadir carpeta",
  "library.action.remove": "Excluir",
  "library.action.scan": "Escanear",
  "library.action.scanning": "Escaneando…",
  "library.action.start": "Transcribir con un clic",
  "library.action.stop": "Detener",
  "library.action.transcribe": "Transcribir",
  "library.action.retranscribe": "Volver a transcribir",
  "library.action.transcribing": "Transcripción en curso; espera por favor",
  "library.action.chooseFolder": "Elegir carpeta",
  "library.action.openFolder": "Abrir carpeta contenedora",
  "library.action.collapse": "Contraer",

  // ── Stages (the library only handles transcription) ──
  "library.stage.none": "Sin iniciar",

  // ── Forms ──
  "library.form.pathPlaceholder": "Ruta absoluta del directorio de grabaciones",
  "library.form.namePlaceholder": "Nombre visible (déjalo vacío para usar el nombre del directorio)",

  // ── Tags ──
  "library.tag.filterLabel": "Filtrar por etiqueta",
  "library.tag.all": "Todas",
  "library.tag.remove": "Quitar etiqueta",
  "library.delete.confirm": "¿Mover esta grabación a la papelera de reciclaje? El archivo de audio permanece donde está; puedes restaurarla desde la papelera de la aplicación.",
  "library.delete.confirmFile": "¿Mover esta grabación y su archivo de audio juntos a la papelera de reciclaje? Restáuralos desde la papelera de la aplicación; al caducar o vaciarla pasan a la papelera del sistema.",
  "library.delete.partial": "Movido a la papelera de reciclaje, pero no se pudieron mover {n} archivo(s).",
  "library.archive.path": "Archivo archivado",
  "library.archive.failed": "Error al archivar",
  "library.archive.retrying": "Archivando…",
  "library.action.openArchive": "Abrir ubicación del archivo",
  "library.action.retryArchive": "Reintentar archivado",

  "library.tag.placeholder": "Etiqueta",
  "library.tag.button": "Etiquetas",
  "library.tag.manage": "Gestionar etiquetas",
  "library.tag.panelTitle": "Gestionar etiquetas",
  "library.tag.empty": "Aún no hay etiquetas.",
  "library.tag.add": "Añadir",
  "library.batch.count": "{n} seleccionadas",
  "library.batch.selectAll": "Seleccionar todo",
  "library.batch.selectOne": "Seleccionar {title}",
  "library.batch.transcribe": "Transcribir",
  "library.batch.tag": "Añadir etiqueta",
  "library.batch.ignore": "Excluir seleccionadas",
  "library.batch.delete": "Eliminar",
  "library.batch.clear": "Quitar selección",
  "library.batch.progress": "Procesando {done}/{total}",
  "library.batch.done": "Listo: {n} elemento(s)",
  "library.batch.queued": "{n} tarea(s) de transcripción en cola",
  "library.batch.failed": "{failed} de {total} fallaron",
  "library.batch.confirmDelete": "¿Eliminar las {n} grabación(es) seleccionada(s) y sus archivos del disco? Esta acción no se puede deshacer.",
  "library.batch.confirmIgnore": "¿Excluir de la lista las {n} grabación(es) seleccionada(s)? Los archivos del disco no se mueven ni se eliminan; puedes deshacerlo en la Lista de exclusiones.",
  "library.batch.tagPrompt": "Añadir una etiqueta a las {n} grabación(es) seleccionada(s): escribe el nombre de la etiqueta",

  // ---- Vista previa y lista de archivos ignorados ----
  "library.preview.play": "Vista previa",
  "library.preview.stop": "Detener",
  "library.preview.hint": "Reproduce esta grabación en el reproductor de abajo",
  "library.ignore.hint": "Los elementos excluidos permanecen en el disco sin cambios; puedes deshacerlo en la Lista de exclusiones.",
  "library.ignore.fileMissing": "Archivo no encontrado",
  "library.ignore.restore": "Restaurar",
  "library.ignore.moved": "Restaurado",
  "library.search.placeholder": "Buscar título o nombre de archivo",
  "library.search.format": "Formato",
  "library.search.formatAll": "Todos los formatos",
  "library.search.time": "Fecha de alta",
  "library.search.from": "Desde",
  "library.search.to": "Hasta",
  "library.search.clear": "Limpiar filtros",
  "library.search.empty": "No hay grabaciones que coincidan con los filtros.",
  "library.search.resultCount": "{n} de {total} grabaciones coinciden",

  // ── Pagination ──
  "library.list.loadMore": "Cargar más (quedan {n})",
  "library.list.pageInfo": "Mostrando {shown} de {total}",

  // ── Status badges ──
  "library.badge.normal": "Normal",
  "library.badge.abnormal": "Anómalo",
  "library.badge.unmounted": "Sin montar",

  // ── Empty states ──
  "library.empty.libraries":
    "Aún no hay bibliotecas. Haz clic en «{action}» para montar un directorio que contenga grabaciones.",
  "library.empty.recordings":
    "Aún no hay grabaciones. Graba en la página «Grabadora» o monta un directorio externo y escanéalo.",

  // ── Scan result ──
  "library.scan.summary":
    "Escaneo completado: {added} añadidos, {changed} modificados, {skipped} omitidos, {missing} ausentes, {errors} errores",
  "library.scan.skippedLinks": "Enlaces simbólicos omitidos: {n} (no se siguen)",

  "library.process.summary":
    "Iniciado: {added} nuevos, {transcribe} en cola para transcribir, {already} ya en cola, {errors} errores",
  "library.process.nothing": "Nada que transcribir",

  // ── Recording status (only serves the next step: transcribe / transcribe again) ──
  "library.status.untranscribed": "Sin transcribir",
  "library.status.transcribed": "Transcrita",
  "library.status.failed": "Fallida",
  "library.status.missing": "Archivo no encontrado",
  "library.hint.fileMissing":
    "El archivo de audio ya no está en el disco. Vuelve a escanear para restaurarlo o elimina este registro.",

  // ── Source ──
  "library.source.internal": "Grabación local",
  "library.source.external": "Importación externa",

  // ── Other ──
  "library.transcribeTemplateTitle": "Elegir plantillas",
  "library.asrTemplateLabel": "Plantilla de transcripción (prompt de ASR)",
  "library.summarizeTemplateLabel": "Plantilla de resumen (automática tras transcribir)",
};

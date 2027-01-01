// Tasks page (TasksPage.svelte) UI strings —— Spanish
//
// Notes:
// - `tasks.stat.*` / `tasks.flow.*` use placeholders such as `{n}`.
// - `tasks.flow.step*Prefix` and `tasks.flow.step*Suffix` are a pair: the
//   `<code>asr</code>` / `<code>llm</code>` in between are technical identifiers
//   rendered as-is by the template, so the two parts must be concatenated in
//   order into one complete sentence.
// - `tasks.status.*` / `tasks.type.*` are display names for states and types;
//   unknown values are shown as the raw technical identifier (not translated).
export const tasks: Record<string, string> = {
  // ── Top statistics bar ──
  "tasks.stat.pending": "{n} en cola",
  "tasks.stat.running": "{n} en ejecución",
  "tasks.stat.suspended": "{n} en pausa",
  "tasks.stat.success": "{n} completadas",
  "tasks.stat.failed": "{n} fallidas",

  // ── Action buttons ──
  "tasks.action.refresh": "Actualizar",
  "tasks.action.clear": "Borrar registros",
  "tasks.action.cancel": "Cancelar",
  "tasks.action.suspend": "Pausar",
  "tasks.action.resume": "Reanudar",
  "tasks.action.delete": "Eliminar",
  "tasks.action.retry": "Reintentar",
  "tasks.clearConfirm":
    "¿Borrar todos los registros de tareas finalizadas (completadas, fallidas o canceladas)? Las tareas en cola y en ejecución se conservarán.",
  "tasks.deleteConfirm": "¿Eliminar este registro de tarea?",

  // ── Inline hints ──
  "tasks.hint.queued": "En espera de ejecución",

  // ── Empty state ──
  "tasks.empty":
    "Aún no hay tareas. Se crea una tarea de ASR automáticamente cuando termina una grabación o se escanea una biblioteca.",
  "tasks.list.truncated":
    "Se muestran las últimas {shown} de {total}. Borra las tareas finalizadas para reducir el total.",

  // ── Table columns ──
  "tasks.column.type": "Tipo",
  "tasks.column.recording": "Grabación",
  "tasks.column.status": "Estado",
  "tasks.column.duration": "Duración",
  "tasks.column.retry": "Reintentos",
  "tasks.column.updatedAt": "Actualizado",
  "tasks.column.error": "Error",

  // ── Task status ──
  "tasks.status.pending": "En cola",
  "tasks.status.running": "En ejecución",
  "tasks.status.suspended": "En pausa",
  "tasks.status.success": "Completada",
  "tasks.status.failed": "Fallida",
  "tasks.status.cancelled": "Cancelada",

  // ── Task type ──
  "tasks.type.asr": "Reconocimiento de voz",
  "tasks.type.llm": "Estructuración con IA",
  "tasks.type.polish": "Pulido de actas",

  // ── Flow explanation ──
  "tasks.flow.title": "Flujo de tareas",
  "tasks.flow.stepAsrPrefix": "Grabación guardada o biblioteca escaneada → crear la tarea",
  "tasks.flow.stepAsrSuffix": "(fragmentar → ASR remoto/local → combinar y deduplicar)",
  "tasks.flow.stepLlmPrefix": "ASR completado (y resumen automático activado) → crear la tarea",
  "tasks.flow.stepLlmSuffix": "(una llamada para texto corto, Map-Reduce para texto largo)",
  "tasks.flow.stepWrite": "LLM terminado → escribir en la biblioteca de transcripciones y construir el índice de búsqueda",
  "tasks.flow.note":
    "Los errores de autenticación (401/403) no se reintentan automáticamente; los tiempos de espera de red se reintentan con retroceso exponencial. Las tareas sin terminar se conservan en SQLite al salir de la aplicación y se reanudan automáticamente al reiniciarla. La transcripción y el resumen automáticos se pueden desactivar en Ajustes, así que solo importar, solo transcribir o solo resumir funcionan de forma independiente; la página de la biblioteca y la Cola de tareas también permiten lanzar y reintentar manualmente.",
};

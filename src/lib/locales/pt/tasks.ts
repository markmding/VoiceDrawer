// Textos da interface da página de tarefas (TasksPage.svelte) —— português
//
// Notas:
// - `tasks.stat.*` / `tasks.flow.*` usam placeholders como `{n}`.
// - `tasks.flow.step*Prefix` e `tasks.flow.step*Suffix` formam um par: o
//   `<code>asr</code>` / `<code>llm</code>` no meio são identificadores técnicos
//   renderizados como estão pelo template, então as duas partes devem ser
//   concatenadas em ordem formando uma frase completa.
// - `tasks.status.*` / `tasks.type.*` são nomes de exibição de estados e tipos;
//   valores desconhecidos aparecem como o identificador técnico bruto (não traduzido).
export const tasks: Record<string, string> = {
  // ── Barra superior de estatísticas ──
  "tasks.stat.pending": "{n} na fila",
  "tasks.stat.running": "{n} em execução",
  "tasks.stat.suspended": "{n} pausadas",
  "tasks.stat.success": "{n} concluídas",
  "tasks.stat.failed": "{n} com falha",

  // ── Botões de ação ──
  "tasks.action.refresh": "Atualizar",
  "tasks.action.clear": "Limpar registros",
  "tasks.action.cancel": "Cancelar",
  "tasks.action.suspend": "Pausar",
  "tasks.action.resume": "Retomar",
  "tasks.action.delete": "Excluir",
  "tasks.action.retry": "Tentar novamente",
  "tasks.clearConfirm":
    "Limpar todos os registros de tarefas finalizadas (concluídas / com falha / canceladas)? Tarefas na fila e em execução serão mantidas.",
  "tasks.deleteConfirm": "Excluir este registro de tarefa?",

  // ── Dicas em linha ──
  "tasks.hint.queued": "Aguardando execução",

  // ── Estado vazio ──
  "tasks.empty":
    "Nenhuma tarefa ainda. Uma tarefa de ASR é criada automaticamente quando uma gravação termina ou uma biblioteca é verificada.",
  "tasks.list.truncated":
    "Mostrando as {shown} mais recentes de {total}. Limpe as tarefas finalizadas para reduzir o total.",

  // ── Colunas da tabela ──
  "tasks.column.type": "Tipo",
  "tasks.column.recording": "Gravação",
  "tasks.column.status": "Status",
  "tasks.column.duration": "Duração",
  "tasks.column.retry": "Tentativas",
  "tasks.column.updatedAt": "Atualizado",
  "tasks.column.error": "Erro",

  // ── Status da tarefa ──
  "tasks.status.pending": "Na fila",
  "tasks.status.running": "Em execução",
  "tasks.status.suspended": "Pausada",
  "tasks.status.success": "Concluída",
  "tasks.status.failed": "Falhou",
  "tasks.status.cancelled": "Cancelada",

  // ── Tipo de tarefa ──
  "tasks.type.asr": "Reconhecimento de fala",
  "tasks.type.llm": "Estruturação por IA",
  "tasks.type.polish": "Polimento de atas",

  // ── Explicação do fluxo ──
  "tasks.flow.title": "Fluxo de tarefas",
  "tasks.flow.stepAsrPrefix": "Gravação salva ou biblioteca verificada → criar",
  "tasks.flow.stepAsrSuffix": "tarefa (divisão em chunks → ASR remoto/local → mesclar e deduplicar)",
  "tasks.flow.stepLlmPrefix": "ASR concluído (e resumo automático ativado) → criar",
  "tasks.flow.stepLlmSuffix": "tarefa (uma chamada para texto curto, Map-Reduce para texto longo)",
  "tasks.flow.stepWrite": "LLM concluído → gravar na biblioteca de transcrições e construir o índice de busca",
  "tasks.flow.note":
    "Erros de autenticação (401/403) não são repetidos automaticamente; timeouts de rede são repetidos com backoff exponencial. Tarefas inacabadas são mantidas no SQLite após o app fechar e retomam automaticamente ao reiniciar. Transcrever automaticamente / resumir automaticamente podem ser desativados nas configurações, então importar apenas, transcrever apenas ou resumir apenas funcionam de forma independente; a página da biblioteca e a Fila de tarefas também permitem acionamentos e novas tentativas manuais.",
};

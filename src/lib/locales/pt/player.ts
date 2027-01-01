// Componente do player (Player.svelte) —— português
//
// Notas:
// - Os símbolos visíveis de reproduzir/pausar (⏸ / ▶) não são traduzidos, apenas
//   seus rótulos acessíveis.
// - `player.playbackFailed` contém o placeholder `{message}`, preenchido com a
//   mensagem de erro subjacente em tempo de execução.
export const player: Record<string, string> = {
  // ── Controle de reprodução ──
  "player.play": "Reproduzir",
  "player.pause": "Pausar",

  // ── Forma de onda ──
  "player.waveformProgress": "Progresso da forma de onda",

  // ── Erros ──
  "player.playbackFailed": "Falha na reprodução: {message}",
};

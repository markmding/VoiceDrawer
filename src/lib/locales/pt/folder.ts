// Gerenciamento de pastas (compartilhado pela biblioteca de gravações e pela biblioteca de documentos) — português
//
// A barra de visão geral e o modal de gerenciamento de pastas são compartilhados
// pelas duas bibliotecas, por isso seus textos ficam em um fragmento próprio. Os
// nomes das bibliotecas e os textos específicos ("gravações" / "documentos") são
// passados pela página como parâmetros.
export const folder: Record<string, string> = {
  // ── Barra de visão geral ──
  "folder.bar.count": "{n} pastas",
  "folder.bar.andMore": " +{n} mais",
  "folder.bar.lastScan": "Última verificação {time}",
  "folder.bar.attention": "{n} precisam de atenção",
  "folder.bar.ignored": "Lista de exclusão {n}",
  "folder.bar.manage": "Gerenciar",
  "folder.bar.empty":
    "Nenhuma pasta de verificação montada ainda — apenas gravações locais e documentos recém-criados aparecem aqui",

  // ── Modal de gerenciamento ──
  "folder.scanAll": "Verificar tudo",
  "folder.neverScanned": "Nunca verificado",
  "folder.title": "Gerenciar {lib}",
  "folder.tabFolders": "Pastas ({n})",
  "folder.tabIgnored": "Lista de exclusão ({n})",
  "folder.countColumn": "{unit}",
  "folder.adding": "Adicionando…",

  // ── Notas de rodapé do modal ──
  "folder.footFolders":
    "Remover uma pasta apenas a desmonta e oculta suas entradas — nenhum arquivo é excluído do disco.",
  "folder.footIgnored": "Itens excluídos permanecem no disco; desfazer a exclusão os traz de volta. \"Mover para a lixeira\" os move para a lixeira do app, não é uma exclusão permanente.",

  // ── Lista de itens excluídos ──
  "folder.ignoredEmpty": "A lista de exclusão está vazia. Itens excluídos por \"⋯\" → \"Excluir\" aparecem aqui.",
  "folder.delete": "Mover para a lixeira",
  "folder.deleteConfirm": "Mover \"{title}\" para a lixeira? Você pode restaurá-lo a partir da lixeira do app; não é uma exclusão permanente.",
};

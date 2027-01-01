// VoiceDrawer · 声屉 —— Dicionário português (agregado)
//
// Dividido em arquivos por página neste diretório para manutenção paralela e
// comparação de traduções.
// As chaves não podem se repetir entre os fragmentos (uma repetição seria sobrescrita pela posterior).

import { app } from "./app";
import { record } from "./record";
import { library } from "./library";
import { folder } from "./folder";
import { transcripts } from "./transcripts";
import { editor } from "./editor";
import { tasks } from "./tasks";
import { knowledge } from "./knowledge";
import { plugins } from "./plugins";
import { settings } from "./settings";
import { player } from "./player";
import { notice } from "./notice";

export const pt: Record<string, string> = {
  ...app,
  ...record,
  ...library,
  ...folder,
  ...transcripts,
  ...editor,
  ...tasks,
  ...knowledge,
  ...plugins,
  ...settings,
  ...player,
  ...notice,
};

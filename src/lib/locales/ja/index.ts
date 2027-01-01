// VoiceDrawer · 声屉 —— 日本語辞書（集約）
//
// ページごとにこのディレクトリ下のファイルへ分割して管理しています。
// 分割ファイル間でキーが重複してはいけません（後のものが前のものを上書きします）。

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

export const ja: Record<string, string> = {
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

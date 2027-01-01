// VoiceDrawer · 声屉 —— 简体中文词典（汇总）
//
// 按页面分片存放于同目录下的各个文件，便于并行维护与翻译对照。
// 各分片之间 key 不允许重复（重复会被后面的覆盖）。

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

export const zh: Record<string, string> = {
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

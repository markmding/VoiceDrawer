// VoiceDrawer · 声屉 —— Spanish dictionary (aggregate)
//
// Split into per-page files in this directory for parallel maintenance and
// translation comparison.
// Keys must not repeat across shards (a repeat would be overwritten by the later one).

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

export const es: Record<string, string> = {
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

// VoiceDrawer · 声屉 —— 한국어 사전(집합)
//
// 페이지별로 이 디렉터리의 파일로 나누어 관리합니다.
// 분할 파일 간에 키가 중복되면 안 됩니다(뒤의 것이 앞의 것을 덮어씁니다).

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

export const ko: Record<string, string> = {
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

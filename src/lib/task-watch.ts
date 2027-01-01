/**
 * 共享任务 watcher：任务进度事件优先，2 秒轮询兜底。
 *
 * 以前文稿库（润色 / 整理）和编辑器（润色）各自起一个 `setInterval`，每轮都调
 * `taskList(200)` 拉全量任务；页面隐藏时定时器也不会停。这里合并成一个模块级
 * 管理器：
 * - 同一时刻只有一个刷新在飞，期间的新请求合并为「结束后再补一次」；
 * - 只按关心的 task id 查询（`taskListByIds`），不再拉 200 条全表；
 * - `document.hidden` 时停掉兜底定时器，恢复可见立即补一次；
 * - 页面卸载时调用返回的 stop 函数；没有订阅者后定时器随之停止。
 */
import { api, events, type TaskItem } from "./tauri";

const POLL_MS = 2_000;
/** 单次 IPC 的 id 上限，留在后端 512 上限之内 */
const QUERY_BATCH = 400;

export type TaskWatchCallback = (
  tasks: TaskItem[],
  allTerminal: boolean,
) => void | Promise<void>;

interface WatchEntry {
  ids: Set<number>;
  cb: TaskWatchCallback;
}

const ACTIVE_STATUSES = new Set(["pending", "running", "suspended"]);
const watchers = new Set<WatchEntry>();
const lastStatuses = new Map<number, string>();

let timer: number | undefined;
let inflight: Promise<void> | null = null;
let refreshQueued = false;
let bound = false;

function isActiveStatus(status: string): boolean {
  return ACTIVE_STATUSES.has(status);
}

function clearTimer(): void {
  if (timer !== undefined) {
    window.clearTimeout(timer);
    timer = undefined;
  }
}

function watchedIds(): number[] {
  const ids = new Set<number>();
  for (const w of watchers) {
    for (const id of w.ids) ids.add(id);
  }
  return [...ids];
}

function scheduleTimer(): void {
  clearTimer();
  if (watchers.size === 0 || document.hidden) return;
  timer = window.setTimeout(() => {
    timer = undefined;
    requestRefresh();
  }, POLL_MS);
}

function deliver(queried: Set<number>, tasks: TaskItem[]): void {
  const byId = new Map<number, TaskItem>();
  for (const task of tasks) byId.set(task.id, task);
  for (const watcher of [...watchers]) {
    // 请求期间 watcher 已被停止：不能再回调已卸载的页面
    if (!watchers.has(watcher)) continue;
    let covered = true;
    for (const id of watcher.ids) {
      if (!queried.has(id)) {
        covered = false;
        break;
      }
    }
    if (!covered) continue;

    const own: TaskItem[] = [];
    let allTerminal = true;
    for (const id of watcher.ids) {
      const task = byId.get(id);
      // 任务被清理/删除：不再等待它，视作已终结；仍把其它已查到的任务交给回调
      if (!task) continue;
      own.push(task);
      if (isActiveStatus(task.status)) allTerminal = false;
    }
    if (own.length > 0) {
      for (const task of own) lastStatuses.set(task.id, task.status);
    }
    try {
      const result = watcher.cb(own, allTerminal);
      if (result instanceof Promise) {
        void result.catch((e) => console.warn("任务 watcher 回调失败", e));
      }
    } catch (e) {
      console.warn("任务 watcher 回调失败", e);
    }
  }
}

async function performRefresh(): Promise<void> {
  const ids = watchedIds();
  if (ids.length === 0) return;
  const queried = new Set(ids);
  try {
    const batches: number[][] = [];
    for (let i = 0; i < ids.length; i += QUERY_BATCH) {
      batches.push(ids.slice(i, i + QUERY_BATCH));
    }
    const results = await Promise.all(
      batches.map((batch) => api.taskListByIds(batch)),
    );
    // 等待期间窗口被隐藏：结果先不写，恢复可见后会再刷新一次
    if (document.hidden) return;
    deliver(queried, results.flat());
  } catch {
    /* 读取失败：下一轮兜底定时器再试 */
  }
}

function requestRefresh(): void {
  if (watchers.size === 0 || document.hidden) return;
  if (inflight) {
    refreshQueued = true;
    return;
  }
  clearTimer();
  inflight = performRefresh().finally(() => {
    inflight = null;
    if (refreshQueued) {
      refreshQueued = false;
      if (watchers.size > 0 && !document.hidden) {
        requestRefresh();
        return;
      }
    }
    scheduleTimer();
  });
}

function onVisibilityChange(): void {
  if (document.hidden) {
    clearTimer();
    return;
  }
  if (watchers.size > 0) requestRefresh();
}

function bindManager(): void {
  if (bound) return;
  bound = true;
  document.addEventListener("visibilitychange", onVisibilityChange);
  void events
    .onTaskProgress((p) => {
      if (watchers.size === 0) return;
      let watched = false;
      for (const w of watchers) {
        if (w.ids.has(p.task_id)) {
          watched = true;
          break;
        }
      }
      if (!watched) return;
      // 进度事件按百分比高频触发；页面只关心状态变化，同状态不额外打 IPC
      if (lastStatuses.get(p.task_id) === p.status) return;
      lastStatuses.set(p.task_id, p.status);
      requestRefresh();
    })
    .catch(() => {
      /* 脱离 Tauri 运行时（纯浏览器预览）没有事件通道，兜底轮询仍可用 */
    });
}

/**
 * 订阅一组任务。`cb` 在每次精确查询（或相关进度事件）后触发，传入当前
 * watched id 对应到的任务以及「是否全部离开活动状态（含任务被删除）」。
 * 返回停止函数，组件 `onDestroy` 时务必调用。
 */
export function watchTaskIds(ids: number[], cb: TaskWatchCallback): () => void {
  const unique = [...new Set(ids)];
  if (unique.length === 0) return () => {};
  bindManager();
  const entry: WatchEntry = { ids: new Set(unique), cb };
  watchers.add(entry);
  requestRefresh();

  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    watchers.delete(entry);
    if (watchers.size === 0) {
      refreshQueued = false;
      lastStatuses.clear();
      clearTimer();
    }
  };
}

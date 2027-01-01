import type { AppConfig } from "./tauri";

/**
 * 配置草稿的全局指纹：整份配置比较。
 *
 * 不按页拆字段 —— 设置页与模型页共享同一个 `config` 草稿，局部指纹会
 * 互相看不见对方的改动，导致「切页即丢草稿」和「按钮灰着却显示待保存」。
 * 即时保存的字段写盘后会同步基线，所以全量比较不会误报。
 */
export function configFingerprint(c: AppConfig): string {
  return JSON.stringify(c);
}

/**
 * 设置页跨挂载的状态。
 *
 * 设置页随导航销毁重建，而 `config` 是 `App.svelte` 里的共享对象。若把
 * 「保存基线」放在组件内部，下一次挂载时会把**内存里改过的值**当成磁盘值：
 * 字段显示新值、按钮却显示「无待保存的更改」，关掉程序就丢。
 *
 * 因此基线放在模块级，并在每次挂载时从磁盘重新读取：
 * - 没有未保存草稿 → 磁盘值覆盖内存（显示真实生效值）；
 * - 有未保存草稿 → 保留草稿，但基线用磁盘值（保存按钮保持可用）。
 */
export const settingsState = $state({
  /** 上次从磁盘读到 / 成功保存后的配置快照 */
  savedConfig: null as AppConfig | null,
  /** 参数区是否有未保存改动；离开页面时据此确认 */
  dirty: false,
});

/** 用户确认放弃未保存参数后调用：下次挂载会重新采用磁盘值。 */
export function discardSettingsDraft(): void {
  settingsState.savedConfig = null;
  settingsState.dirty = false;
}

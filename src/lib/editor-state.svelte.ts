// VoiceDrawer · 声屉 —— 编辑器的跨组件状态
//
// 编辑器只在打开文稿时挂载；外壳（侧边栏导航、窗口关闭）需要在**切换页面或
// 退出前**把 1.5 秒防抖窗口里的改动写完。把 flush 句柄放在模块级，App 才能
// 在销毁组件之前调用它 —— 组件内部的 `onDestroy` 已经太晚：
// 关闭窗口时 Promise 可能送不出去，切页后失败也没人提示。

export const editorState = $state({
  /** 有未落盘的改动（含仍在防抖窗口里的） */
  dirty: false,
  /**
   * 由 EditorPage 在挂载时注册：把未落盘内容写完。
   *
   * 返回 `true` = 已安全落盘（或本来就没有改动）；`false` = 保存失败，
   * 调用方应询问用户是否放弃修改。
   */
  flush: null as null | (() => Promise<boolean>),
  /** 用户已确认放弃未保存的改动：组件销毁时不得再补一次保存 */
  discard: false,
});

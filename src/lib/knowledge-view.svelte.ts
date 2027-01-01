import type { RagAnswer, SearchHit } from "./tauri";

// 知识库页的检索状态。
//
// 页面切换时 App.svelte 会销毁 KnowledgePage（编辑器就是这样打开的），
// 组件内 $state 会随之归零。把「用户输入了什么、搜到了什么」放在模块级，
// 从文稿编辑返回时就能原样恢复，不必重新输入关键词。

export const knowledgeView = $state({
  question: "",
  answer: null as RagAnswer | null,
  hits: [] as SearchHit[],
  /** 是否已经执行过检索：用于区分「没搜过」和「搜了但 0 条」 */
  searched: false,
});

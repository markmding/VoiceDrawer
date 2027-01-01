/**
 * 文件夹管理共用的视图模型。
 *
 * 录音库（`library` 表，媒体类型 audio）与文稿库（同表，media_kind = document）
 * 在数据层是两个类型，但「概览条 + 管理模态」这两个组件不该知道区别，所以
 * 由页面各自映射成下面这两个形状再传进来。
 */

/** 一个挂载的扫描文件夹 */
export interface FolderEntry {
  id: number;
  name: string;
  path: string;
  /** 上次扫描时间（秒）；从未扫描为 null */
  lastScanAt: number | null;
  /** ok = 正常 · error = 有异常 · off = 已卸载 */
  status: "ok" | "error" | "off";
  /** 该文件夹下已入库的条数 */
  count: number;
}

/** 忽略清单里的一条（被「移除」的录音或文稿） */
export interface IgnoredEntry {
  uuid: string;
  title: string;
  /** 文件路径 / 文档路径，用于副行展示与悬浮提示 */
  path: string;
  /** 来源标签：录音 / 文档 */
  kindLabel: string;
  /** 磁盘上的文件是否还在 */
  fileExists: boolean;
  /** 自动忽略原因（如视频无音轨 / 静音）；手动移除为空 */
  reason?: string | null;
}

/**
 * 录音库本地检索：纯函数，方便单测，也避免把筛选规则散落在页面里。
 *
 * 列表已从后端一次性取回，检索在内存中完成，不额外扫描磁盘。
 * 时间按本地自然日比较（录入时间 created_at 是 Unix 秒）。
 */

export const NO_FORMAT = "__none__";

export interface SearchableRecording {
  uuid: string;
  title: string | null;
  raw_file_path: string;
  file_type: string;
  created_at: number;
}

export interface RecordingSearchFilter {
  /** 标题或文件名（忽略大小写） */
  query: string;
  /** 空串 = 全部格式；NO_FORMAT = 无扩展名 */
  format: string;
  /** YYYY-MM-DD，本地自然日，含当天 */
  fromDate: string;
  /** YYYY-MM-DD，本地自然日，含当天 */
  toDate: string;
  /** 空串 = 全部标签 */
  tag: string;
}

export function fileNameFromPath(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** Unix 秒 → 本地 YYYY-MM-DD（用于与 <input type="date"> 比较） */
export function localDateKey(epochSeconds: number): string {
  const d = new Date(epochSeconds * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function filterRecordings<T extends SearchableRecording>(
  items: T[],
  filter: RecordingSearchFilter,
  tagsOf: (uuid: string) => readonly { name: string }[] = () => [],
): T[] {
  const query = filter.query.trim().toLowerCase();
  return items.filter((item) => {
    if (query) {
      const title = (item.title ?? "").toLowerCase();
      const file = fileNameFromPath(item.raw_file_path).toLowerCase();
      if (!title.includes(query) && !file.includes(query)) return false;
    }
    if (filter.format) {
      const actual = item.file_type || NO_FORMAT;
      if (actual !== filter.format) return false;
    }
    if (filter.fromDate || filter.toDate) {
      const day = localDateKey(item.created_at);
      if (filter.fromDate && day < filter.fromDate) return false;
      if (filter.toDate && day > filter.toDate) return false;
    }
    if (filter.tag && !tagsOf(item.uuid).some((tag) => tag.name === filter.tag)) return false;
    return true;
  });
}

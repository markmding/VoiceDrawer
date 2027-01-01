//! VoiceDrawer · 声屉 —— 全文检索
//!
//! 基于 SQLite FTS5，配合 [`cjk`] 的应用层切分实现中文可用的检索。
//!
//! 索引表（见 `db.rs` 的 MIGRATIONS v5）：
//! ```sql
//! CREATE VIRTUAL TABLE transcript_fts USING fts5(
//!     title, body,
//!     tokenize='unicode61'
//! );
//! ```
//!
//! 这是**独立内容表**（不是 external content）：标题与正文都经过
//! [`cjk`] 的应用层切分后直接存进 FTS5。这样既能支持中文二元切分，
//! 也避免了 external content 表与 `transcript` 列不一致导致的
//! "database disk image is malformed"。
//!
//! 写入统一走 [`Searcher::index_transcript`]（先删同 rowid 再插入，幂等），
//! 删除走 [`Searcher::remove_transcript`]。

pub mod cjk;

use rusqlite::{Connection, Result};

use crate::types::SearchHit;

/// FTS 查询的原始结果（尚未做高亮摘要）。
pub struct RawSearchHit {
    pub transcript_uuid: String,
    pub title: String,
    pub updated_at: i64,
    pub body: String,
}

impl RawSearchHit {
    /// 在数据库锁外生成带 `‹›` 标记的摘要。
    pub fn into_hit(self, query: &str) -> SearchHit {
        let snippet = if self.body.is_empty() {
            self.title.clone()
        } else {
            cjk::highlight(&self.body, query, 60)
        };
        SearchHit {
            transcript_uuid: self.transcript_uuid,
            title: self.title,
            snippet,
            updated_at: self.updated_at,
        }
    }
}

/// 检索器
pub struct Searcher<'a> {
    conn: &'a Connection,
}

impl<'a> Searcher<'a> {
    /// 创建检索器
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// 把一条文稿写入索引。
    ///
    /// `body` 应当是 [`compose_index_body`] 拼出的**完整正文**：编辑稿 +
    /// 提炼稿 + ASR 原文。只索引其中一个会让另外两处的独有词搜不到
    /// （例如整理后原始转写里的数字、编辑后提炼稿里的段落）。
    ///
    /// 索引表是**独立内容表**（非 external content），因此写入前先删同 rowid
    /// 的旧记录再插入，天然幂等，也不会出现 "database disk image is malformed"。
    pub fn index_transcript(
        &self,
        transcript_id: i64,
        title: &str,
        body: &str,
    ) -> Result<(), String> {
        let title_tok = cjk::tokenize_for_index(title);
        let body_tok = cjk::tokenize_for_index(body);
        let version = index_version(title, body);

        // 删除 + 插入 + 版本记录必须是原子的：中途失败不能留下空索引或
        // 新旧共存的索引；保存点允许嵌套在调用方已有的事务里。
        crate::db::with_savepoint(self.conn, "search_index_transcript", || {
            self.conn
                .execute(
                    "DELETE FROM transcript_fts WHERE rowid = ?1",
                    rusqlite::params![transcript_id],
                )
                .map_err(|e| format!("移除旧索引失败: {e}"))?;

            self.conn
                .execute(
                    "INSERT INTO transcript_fts(rowid, title, body) VALUES(?1, ?2, ?3)",
                    rusqlite::params![transcript_id, title_tok, body_tok],
                )
                .map_err(|e| format!("写入索引失败: {e}"))?;

            self.conn
                .execute(
                    "INSERT INTO transcript_fts_meta(transcript_id, content_hash)
                     VALUES(?1, ?2)
                     ON CONFLICT(transcript_id) DO UPDATE SET content_hash = excluded.content_hash",
                    rusqlite::params![transcript_id, version],
                )
                .map_err(|e| format!("写入索引版本失败: {e}"))?;
            Ok(())
        })
    }

    /// 从索引移除一条文稿。
    pub fn remove_transcript(&self, transcript_id: i64) -> Result<(), String> {
        crate::db::with_savepoint(self.conn, "search_remove_transcript", || {
            self.conn
                .execute(
                    "DELETE FROM transcript_fts WHERE rowid = ?1",
                    rusqlite::params![transcript_id],
                )
                .map_err(|e| format!("移除索引失败: {e}"))?;
            self.conn
                .execute(
                    "DELETE FROM transcript_fts_meta WHERE transcript_id = ?1",
                    rusqlite::params![transcript_id],
                )
                .map_err(|e| format!("移除索引版本失败: {e}"))?;
            Ok(())
        })
    }

    /// 搜索文稿。
    ///
    /// 查询文本经 [`cjk::tokenize_for_query`] 切分后转成 FTS5 MATCH 表达式，
    /// 命中位置由应用层还原高亮（不用 FTS5 的 highlight()，对中文不可靠）。
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, String> {
        Ok(self
            .search_raw(query, limit)?
            .into_iter()
            .map(|r| r.into_hit(query))
            .collect())
    }

    /// 只查 FTS 索引，不生成高亮摘要。
    ///
    /// 调用方可在释放数据库锁之后调用 [`RawSearchHit::into_hit`] 做高亮，避免
    /// 整篇正文的切分/高亮占用 DB 锁。
    pub fn search_raw(&self, query: &str, limit: usize) -> Result<Vec<RawSearchHit>, String> {
        let match_expr = match cjk::build_match_query(query) {
            Some(m) => m,
            None => return Ok(Vec::new()),
        };
        self.query_with_match_expr(&match_expr, limit)
    }

    /// 放宽为 OR 的关键词检索，用作语义取证不足时的补充召回。
    ///
    /// 自然语言问句常带有「是什么机构」等虚词，严格 AND 会把仅提到关键词的
    /// 文稿全部排除。本方法只保留二字及以上的 token（若没有则退回全部 token）
    /// 并用 OR 组合；匹配到的文稿仍需在调用方按 token 重合度筛选块。
    pub fn search_relaxed(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, String> {
        Ok(self
            .search_relaxed_raw(query, limit)?
            .into_iter()
            .map(|r| r.into_hit(query))
            .collect())
    }

    fn search_relaxed_raw(&self, query: &str, limit: usize) -> Result<Vec<RawSearchHit>, String> {
        let mut tokens = cjk::tokenize(query);
        let longer: Vec<String> = tokens
            .iter()
            .filter(|t| t.chars().count() >= 2)
            .cloned()
            .collect();
        if !longer.is_empty() {
            tokens = longer;
        }
        let mut unique: Vec<String> = Vec::new();
        for token in tokens {
            if !unique.contains(&token) {
                unique.push(token);
            }
        }
        if unique.is_empty() {
            return Ok(Vec::new());
        }
        let match_expr = unique
            .iter()
            .map(|t| format!("\"{}\"", t.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" OR ");
        self.query_with_match_expr(&match_expr, limit)
    }

    fn query_with_match_expr(
        &self,
        match_expr: &str,
        limit: usize,
    ) -> Result<Vec<RawSearchHit>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.uuid, t.title, t.updated_at,
                        COALESCE(t.edit_content, ''),
                        COALESCE(t.polished_text, ''),
                        COALESCE(t.raw_asr_text, '')
                 FROM transcript_fts f
                 JOIN transcript t ON t.id = f.rowid
                 WHERE transcript_fts MATCH ?1 AND t.ignored = 0
                 ORDER BY bm25(transcript_fts)
                 LIMIT ?2",
            )
            .map_err(|e| format!("准备检索语句失败: {e}"))?;

        let rows = stmt
            .query_map(rusqlite::params![match_expr, limit as i64], |r| {
                let uuid: String = r.get(0)?;
                let title: String = r.get(1)?;
                let updated_at: i64 = r.get(2)?;
                let edit: String = r.get(3)?;
                let polished: String = r.get(4)?;
                let raw: String = r.get(5)?;
                // 摘要用同一份完整正文，命中原文独有词时才能标到正确位置
                Ok(RawSearchHit {
                    transcript_uuid: uuid,
                    title,
                    updated_at,
                    body: compose_index_body(&edit, &polished, &raw),
                })
            })
            .map_err(|e| format!("执行检索失败: {e}"))?;

        let mut hits = Vec::new();
        for row in rows {
            hits.push(row.map_err(|e| format!("读取结果失败: {e}"))?);
        }
        Ok(hits)
    }

    /// 重建全部索引（切换分词策略或数据损坏后使用）。
    pub fn rebuild_all(&self) -> Result<usize, String> {
        // 清空 + 逐行重建必须在同一个事务里：中途失败（约束、I/O 错误等）
        // 不能留下半个索引或空索引，否则搜索会立刻丢失全部文稿。
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("开启索引重建事务失败: {e}"))?;
        tx.execute("DELETE FROM transcript_fts", [])
            .map_err(|e| format!("清空索引失败: {e}"))?;
        tx.execute("DELETE FROM transcript_fts_meta", [])
            .map_err(|e| format!("清空索引版本失败: {e}"))?;

        let mut stmt = tx
            .prepare(
                "SELECT id, title,
                        COALESCE(edit_content, ''),
                        COALESCE(polished_text, ''),
                        COALESCE(raw_asr_text, '')
                 FROM transcript",
            )
            .map_err(|e| format!("准备重建语句失败: {e}"))?;

        let rows: Vec<(i64, String, String)> = stmt
            .query_map([], |r| {
                let edit: String = r.get(2)?;
                let polished: String = r.get(3)?;
                let raw: String = r.get(4)?;
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    compose_index_body(&edit, &polished, &raw),
                ))
            })
            .map_err(|e| format!("读取文稿失败: {e}"))?
            .collect::<Result<Vec<_>>>()
            .map_err(|e| format!("读取文稿失败: {e}"))?;

        drop(stmt);

        let mut n = 0usize;
        for (id, title, body) in rows {
            let version = index_version(&title, &body);
            tx.execute(
                "INSERT INTO transcript_fts(rowid, title, body) VALUES(?1, ?2, ?3)",
                rusqlite::params![
                    id,
                    cjk::tokenize_for_index(&title),
                    cjk::tokenize_for_index(&body)
                ],
            )
            .map_err(|e| format!("写入索引失败: {e}"))?;
            tx.execute(
                "INSERT INTO transcript_fts_meta(transcript_id, content_hash) VALUES(?1, ?2)",
                rusqlite::params![id, version],
            )
            .map_err(|e| format!("写入索引版本失败: {e}"))?;
            n += 1;
        }
        tx.commit()
            .map_err(|e| format!("提交索引重建事务失败: {e}"))?;
        Ok(n)
    }
}

/// 索引正文的内容版本：标题与拼接后正文的 BLAKE3。
///
/// 记录在 `transcript_fts_meta` 里，供 [`ensure_index`] 检查「索引行还在但
/// 内容已过期」的情况。它只负责变更检测，不代表索引的词元布局。
fn index_version(title: &str, body: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(title.as_bytes());
    hasher.update(&[0]);
    hasher.update(body.as_bytes());
    hasher.finalize().to_hex().to_string()
}

/// 拼接全文索引正文：编辑稿 + 提炼稿 + ASR 原文。
///
/// 三者任意一个为空或与已加入的段**完全重复**时跳过；顺序即优先级
/// （摘要从编辑稿开始找命中）。不做截断：搜索的价值在于「原文里说过的
/// 细节也能找到」，截断会重新制造「整理后搜不到原文」的问题。
pub fn compose_index_body(edit: &str, polished: &str, raw: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in [edit, polished, raw] {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        if parts.contains(&t) {
            continue;
        }
        parts.push(t);
    }
    parts.join("\n")
}

/// 确保全文索引与 `transcript` 表一致。
///
/// 启动时调用：检查缺少索引行、索引残留行、残留版本行，以及**内容版本不一致**
/// （正文已改但索引还是旧的，例如写入索引失败后遗留的状态）。任何不一致都
/// 触发全量重建 —— 旧实现只看行数，内容过期会永久漏检。
///
/// 旧版本把 `transcript_fts` 建成了 external content 表（且索引为空），
/// 迁移 v5 会把它重建为空表 —— 这里负责把已有文稿回填进去，否则用户升级后
/// 搜索永远返回 0 条。
pub fn ensure_index(conn: &Connection) -> Result<usize, String> {
    let missing: i64 = conn
        .query_row(
            "SELECT count(*) FROM transcript t
             WHERE NOT EXISTS (SELECT 1 FROM transcript_fts f WHERE f.rowid = t.id)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("检查索引缺失失败: {e}"))?;
    let stale: i64 = conn
        .query_row(
            "SELECT count(*) FROM transcript_fts f
             WHERE NOT EXISTS (SELECT 1 FROM transcript t WHERE t.id = f.rowid)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("检查索引残留失败: {e}"))?;
    let meta_orphan: i64 = conn
        .query_row(
            "SELECT count(*) FROM transcript_fts_meta m
             WHERE NOT EXISTS (SELECT 1 FROM transcript t WHERE t.id = m.transcript_id)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("检查索引版本残留失败: {e}"))?;

    let mut content_stale: i64 = 0;
    {
        let mut stmt = conn
            .prepare(
                "SELECT t.title,
                        COALESCE(t.edit_content, ''),
                        COALESCE(t.polished_text, ''),
                        COALESCE(t.raw_asr_text, ''),
                        m.content_hash
                 FROM transcript t
                 LEFT JOIN transcript_fts_meta m ON m.transcript_id = t.id",
            )
            .map_err(|e| format!("准备索引版本检查失败: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let title: String = r.get(0)?;
                let edit: String = r.get(1)?;
                let polished: String = r.get(2)?;
                let raw: String = r.get(3)?;
                let recorded: Option<String> = r.get(4)?;
                Ok((title, edit, polished, raw, recorded))
            })
            .map_err(|e| format!("执行索引版本检查失败: {e}"))?;
        for row in rows {
            let (title, edit, polished, raw, recorded) =
                row.map_err(|e| format!("读取索引版本检查结果失败: {e}"))?;
            let body = compose_index_body(&edit, &polished, &raw);
            let expected = index_version(&title, &body);
            if recorded.as_deref() != Some(expected.as_str()) {
                content_stale += 1;
            }
        }
    }

    if missing == 0 && stale == 0 && meta_orphan == 0 && content_stale == 0 {
        return Ok(0);
    }
    Searcher::new(conn).rebuild_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        db::migrate(&conn).unwrap();
        conn
    }

    fn insert_transcript(conn: &Connection, id: i64, title: &str, body: &str) {
        conn.execute(
            "INSERT INTO transcript (id, uuid, title, polished_text, edit_content, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, '', 0, 0)",
            rusqlite::params![id, format!("uuid-{id}"), title, body],
        )
        .unwrap();
    }

    #[test]
    fn index_and_search_two_char_chinese_word() {
        let conn = setup();
        insert_transcript(&conn, 1, "产品周会", "我们讨论了沙箱环境部署的方案和时间点");
        let s = Searcher::new(&conn);
        s.index_transcript(1, "产品周会", "我们讨论了沙箱环境部署的方案和时间点")
            .unwrap();

        // 「沙箱」是 2 字词——这正是 FTS5 默认分词器做不到的
        let hits = s.search("沙箱", 10).unwrap();
        assert_eq!(hits.len(), 1, "2 字中文词应能命中");
        assert!(hits[0].snippet.contains("沙箱"));
    }

    #[test]
    fn search_single_char() {
        let conn = setup();
        insert_transcript(&conn, 1, "标题", "会议记录内容");
        let s = Searcher::new(&conn);
        s.index_transcript(1, "标题", "会议记录内容").unwrap();
        let hits = s.search("会", 10).unwrap();
        assert_eq!(hits.len(), 1, "单字查询应能命中");
    }

    #[test]
    fn search_no_match_returns_empty() {
        let conn = setup();
        insert_transcript(&conn, 1, "标题", "完全无关的内容");
        let s = Searcher::new(&conn);
        s.index_transcript(1, "标题", "完全无关的内容").unwrap();
        let hits = s.search("沙箱部署", 10).unwrap();
        assert!(hits.is_empty());
    }

    #[test]
    fn ignored_transcripts_are_excluded_from_search() {
        let conn = setup();
        insert_transcript(&conn, 1, "标题", "会议记录内容");
        let s = Searcher::new(&conn);
        s.index_transcript(1, "标题", "会议记录内容").unwrap();
        conn.execute("UPDATE transcript SET ignored = 1 WHERE id = 1", [])
            .unwrap();
        let hits = s.search("会议", 10).unwrap();
        assert!(hits.is_empty(), "被移除的文稿不该出现在搜索结果里");
    }

    #[test]
    fn empty_query_returns_empty_without_error() {
        let conn = setup();
        let s = Searcher::new(&conn);
        assert!(s.search("", 10).unwrap().is_empty());
        assert!(s.search("  ", 10).unwrap().is_empty());
    }

    #[test]
    fn latin_search_works() {
        let conn = setup();
        insert_transcript(
            &conn,
            1,
            "Meeting notes",
            "we discussed the deployment timeline",
        );
        let s = Searcher::new(&conn);
        s.index_transcript(1, "Meeting notes", "we discussed the deployment timeline")
            .unwrap();
        let hits = s.search("deployment", 10).unwrap();
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn relaxed_search_is_or_and_matches_natural_questions() {
        let conn = setup();
        insert_transcript(
            &conn,
            1,
            "中国网信网",
            "中国网信网是国家互联网信息办公室主办的官方网站",
        );
        let s = Searcher::new(&conn);
        s.index_transcript(
            1,
            "中国网信网",
            "中国网信网是国家互联网信息办公室主办的官方网站",
        )
        .unwrap();
        let question = "中国网信网是什么机构";
        assert!(
            s.search(question, 10).unwrap().is_empty(),
            "严格 AND 会被问句里的虚词拖垮"
        );
        let relaxed = s.search_relaxed(question, 10).unwrap();
        assert_eq!(relaxed.len(), 1);
        assert_eq!(relaxed[0].transcript_uuid, "uuid-1");
        assert!(s.search_relaxed("", 10).unwrap().is_empty());
    }

    #[test]
    fn rebuild_all_reindexes() {
        let conn = setup();
        insert_transcript(&conn, 1, "甲", "沙箱部署");
        insert_transcript(&conn, 2, "乙", "会议记录");
        let s = Searcher::new(&conn);
        let n = s.rebuild_all().unwrap();
        assert_eq!(n, 2);
        assert_eq!(s.search("沙箱", 10).unwrap().len(), 1);
    }

    #[test]
    fn reindex_is_idempotent() {
        let conn = setup();
        insert_transcript(&conn, 1, "甲", "沙箱部署");
        let s = Searcher::new(&conn);
        s.index_transcript(1, "甲", "沙箱部署").unwrap();
        s.index_transcript(1, "甲", "沙箱部署").unwrap();
        assert_eq!(s.search("沙箱", 10).unwrap().len(), 1);
    }

    #[test]
    fn migrates_old_external_content_index_and_backfills() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        // 复刻旧版本的库：transcript_fts 是 external content，且索引为空
        conn.execute_batch(
            r#"
            CREATE TABLE transcript (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                uuid TEXT NOT NULL UNIQUE,
                recording_uuid TEXT,
                title TEXT NOT NULL,
                raw_asr_text TEXT,
                polished_text TEXT,
                edit_content TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            -- 真实旧库里一定有 recording（v1 建立）：
            -- v6 迁移回填 asr_source_hash、v9 迁移加 ignored 列并建
            -- (library_id, ignored) 索引，所以这两列都要按真实 schema 建出来
            CREATE TABLE recording (
                uuid TEXT PRIMARY KEY,
                library_id INTEGER,
                content_hash TEXT NOT NULL,
                mtime INTEGER NOT NULL DEFAULT 0
            );
            -- llm_template 也在 v1 建立；v10 迁移给它加系统提示词相关列，
            -- 缺表会让迁移直接失败
            CREATE TABLE llm_template (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                template_type TEXT NOT NULL,
                prompt TEXT NOT NULL,
                is_default INTEGER DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER
            );
            -- library 同样在 v1 建立；v11 迁移给它加 media_kind（文档库）
            CREATE TABLE library (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                path TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                last_scan_at INTEGER,
                last_error TEXT,
                created_at INTEGER NOT NULL
            );
            -- task_queue 在初始 schema 就存在；迁移 19 会给它加覆盖索引。
            CREATE TABLE task_queue (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                recording_uuid TEXT NOT NULL,
                task_type TEXT NOT NULL,
                status TEXT NOT NULL
            );
            -- kb_chunk 在早期迁移建立；迁移 21 会给它加 (transcript_uuid, chunk_idx) 索引。
            CREATE TABLE kb_chunk (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transcript_uuid TEXT NOT NULL,
                chunk_idx INTEGER NOT NULL
            );
            CREATE VIRTUAL TABLE transcript_fts USING fts5(
                title, body,
                content='transcript',
                content_rowid='id',
                tokenize='unicode61'
            );
            INSERT INTO transcript
                (id, uuid, title, polished_text, created_at, updated_at)
            VALUES (1, 'u1', '产品周会', '我们讨论了沙箱环境部署的方案', 0, 0);
            PRAGMA user_version = 4;
            "#,
        )
        .unwrap();

        db::migrate(&conn).unwrap();
        assert_eq!(ensure_index(&conn).unwrap(), 1, "迁移后应回填一条索引");

        let hits = Searcher::new(&conn).search("沙箱", 10).unwrap();
        assert_eq!(hits.len(), 1, "旧库迁移后应能搜到正文");
        assert!(hits[0].snippet.contains("沙箱"));
    }

    #[test]
    fn ensure_index_rebuilds_when_content_changed_without_reindex() {
        let conn = setup();
        insert_transcript(&conn, 1, "会议", "ALPHA-OLD 沙箱部署");
        let s = Searcher::new(&conn);
        s.index_transcript(1, "会议", "ALPHA-OLD 沙箱部署").unwrap();
        assert_eq!(ensure_index(&conn).unwrap(), 0);

        // 模拟「正文已更新、索引写入失败」遗留的状态：索引行还在但内容已过期。
        conn.execute(
            "UPDATE transcript SET polished_text = NULL, raw_asr_text = 'OMEGA-NEW 量子纠缠' WHERE id = 1",
            [],
        )
        .unwrap();
        assert!(s.search("OMEGA", 10).unwrap().is_empty());
        assert_eq!(ensure_index(&conn).unwrap(), 1, "版本不一致应触发重建");
        assert!(!s.search("OMEGA", 10).unwrap().is_empty());
        assert!(s.search("ALPHA", 10).unwrap().is_empty());
    }

    #[test]
    fn compose_index_body_dedupes_and_keeps_priority_order() {
        // 编辑稿优先，重复段落不重复入索引
        assert_eq!(
            compose_index_body("甲", "甲", "乙"),
            "甲\n乙",
            "重复段落应合并，且编辑稿排在最前"
        );
        // 空段全部跳过
        assert_eq!(compose_index_body("", "  ", ""), "");
        // 提炼稿与原文都在时都要保留 —— 少一段就少一批可搜索的词
        assert_eq!(compose_index_body("", "纪要", "原文"), "纪要\n原文");
    }

    #[test]
    fn rebuild_indexes_refined_and_raw_bodies() {
        // 整理完成后，只在原文里出现过的细节仍然必须能搜到（P1-7）
        let conn = setup();
        conn.execute(
            "INSERT INTO transcript (id, uuid, title, raw_asr_text, polished_text, edit_content,
                                     created_at, updated_at)
             VALUES (1, 'u1', '产品周会', '原文提到集装箱编号 A1234 与两位候选人', '## 结论\n先做迁移', '', 0, 0)",
            [],
        )
        .unwrap();

        let s = Searcher::new(&conn);
        assert_eq!(s.rebuild_all().unwrap(), 1);

        assert_eq!(s.search("集装箱", 10).unwrap().len(), 1, "原文独有词应命中");
        assert_eq!(s.search("候选人", 10).unwrap().len(), 1);
        assert_eq!(s.search("迁移", 10).unwrap().len(), 1, "提炼稿内容也应命中");
    }
}

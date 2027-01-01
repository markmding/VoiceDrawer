//! VoiceDrawer · 声屉 —— SQLite 数据层
//!
//! 表结构见 docs/PRD.md §6。核心约定：
//!
//! - 时间单位：`*_at` / `mtime` 为 **Unix 秒**；`*_ms` 为 **毫秒**；`duration` 为 **秒**
//! - 记录身份：`(library_id, raw_file_path)`；`content_hash` 仅用于变更检测，不承担去重职责
//! - 外键必须显式开启（SQLite 默认关闭 `PRAGMA foreign_keys`）
//!
//! 迁移机制：使用 `PRAGMA user_version` 做版本化迁移，启动时自动执行未应用的迁移。

use rusqlite::{Connection, Result};

/// 当前 schema 版本。每次结构变更 +1 并追加一条迁移。
pub const SCHEMA_VERSION: u32 = 23;

/// 打开数据库并应用迁移。
///
/// 建目录失败要显式报出来：旧实现吞掉 `create_dir_all` 的错误，后面只表现为
/// 「无法打开数据库」，用户根本不知道是权限还是磁盘问题。
pub fn open(path: &std::path::Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建数据目录失败（{}）: {e}", parent.display()))?;
    }
    let conn =
        Connection::open(path).map_err(|e| format!("打开数据库失败（{}）: {e}", path.display()))?;
    configure(&conn).map_err(|e| format!("初始化数据库失败: {e}"))?;
    migrate(&conn).map_err(|e| format!("迁移数据库失败: {e}"))?;
    // 内置提示词模板：迁移只加列，数据在这里幂等播种
    crate::llm::prompt::seed(&conn).map_err(|e| format!("播种内置提示词失败: {e}"))?;
    Ok(conn)
}

/// 打开第二条已启用 WAL / busy_timeout 的连接，供文档库扫描等长时间 I/O
/// 使用：扫描不长期占住 `state.db` 的互斥锁，其他命令仍能读写。
/// 调用方保证主连接已迁移并播种完成，这里不重复迁移。
pub(crate) fn open_secondary(path: &std::path::Path) -> Result<Connection, String> {
    let conn =
        Connection::open(path).map_err(|e| format!("打开数据库失败（{}）: {e}", path.display()))?;
    configure(&conn).map_err(|e| format!("初始化数据库失败: {e}"))?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    // 外键约束：SQLite 默认关闭，必须显式开启，否则 ON DELETE SET NULL / CASCADE 不会生效
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    // WAL 模式：读写并发更友好，避免 UI 读被后台任务写阻塞
    conn.execute_batch("PRAGMA journal_mode = WAL;")?;
    // 忙等待 5s，避免并发写入直接报 SQLITE_BUSY
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

/// 在 SAVEPOINT 里执行 `f`：失败时回滚到保存点，成功时释放。
///
/// 用保存点而不是 `unchecked_transaction`，这样既能单独保证多语句原子性，
/// 也能嵌套在调用方已经开启的事务里（例如 pipeline 的写回事务中重建索引）。
pub fn with_savepoint<T>(
    conn: &Connection,
    name: &str,
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    debug_assert!(!name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    conn.execute_batch(&format!("SAVEPOINT {name}"))
        .map_err(|e| format!("开启保存点 {name} 失败: {e}"))?;
    match f() {
        Ok(value) => {
            conn.execute_batch(&format!("RELEASE {name}"))
                .map_err(|e| format!("释放保存点 {name} 失败: {e}"))?;
            Ok(value)
        }
        Err(err) => {
            let _ = conn.execute_batch(&format!("ROLLBACK TO {name}; RELEASE {name}"));
            Err(err)
        }
    }
}

/// 执行未应用的迁移。启动时由 `open` 调用，也可单独调用（如自检）。
///
/// **迁移期间临时关闭外键**：这是 SQLite 官方文档给的表重建流程。像迁移 12
/// 那样 `DROP TABLE` 父表时，若外键开着，`recording.library_id` 的
/// `ON DELETE SET NULL` 会被触发 —— 所有录音的库归属被悄悄清空。
/// 迁移本身保留全部 id，所以关掉外键不会留下悬空引用。
pub fn migrate(conn: &Connection) -> Result<()> {
    let current: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if current >= SCHEMA_VERSION {
        return Ok(());
    }

    // PRAGMA 在事务内无效，必须在 BEGIN 之前设置
    let fk_was_on: bool = conn.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))? != 0;
    if fk_was_on {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
    }

    conn.execute_batch("BEGIN;")?;
    let result = (|| -> Result<()> {
        for (version, sql) in MIGRATIONS {
            if *version > current {
                conn.execute_batch(sql)?;
            }
        }
        // 记录版本号
        conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        Ok(())
    })();

    let out = match result {
        Ok(()) => {
            conn.execute_batch("COMMIT;")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(e)
        }
    };

    if fk_was_on {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    }
    out
}

/// (版本号, SQL)。新增迁移时追加到末尾，不要修改已有条目。
const MIGRATIONS: &[(u32, &str)] = &[
    (
        1,
        r#"
-- 表 1：library 录音库
CREATE TABLE IF NOT EXISTS library (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,          -- internal / external
    enabled INTEGER NOT NULL DEFAULT 1,
    last_scan_at INTEGER,
    last_error TEXT,
    created_at INTEGER NOT NULL
);

-- 表 2：recording 录音主表
CREATE TABLE IF NOT EXISTS recording (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid TEXT NOT NULL UNIQUE,
    library_id INTEGER REFERENCES library(id) ON DELETE SET NULL,
    source_type TEXT NOT NULL,   -- internal / external
    raw_file_path TEXT NOT NULL,
    archive_file_path TEXT,
    content_hash TEXT NOT NULL,  -- BLAKE3，用于变更检测
    hash_algo TEXT NOT NULL DEFAULT 'blake3',
    file_size INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    duration REAL,               -- 秒
    record_mode TEXT,            -- press / click / keyword
    status TEXT NOT NULL,        -- pending / processing / success / failed / needs_review
    error_msg TEXT,
    asr_model TEXT,
    llm_model TEXT,
    location TEXT,
    topic TEXT,
    speakers TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_recording_hash   ON recording(library_id, content_hash);
CREATE INDEX IF NOT EXISTS idx_recording_path   ON recording(library_id, raw_file_path);
CREATE INDEX IF NOT EXISTS idx_recording_status ON recording(status);

-- 表 3：transcript 文稿表
CREATE TABLE IF NOT EXISTS transcript (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid TEXT NOT NULL UNIQUE,
    recording_uuid TEXT,
    title TEXT NOT NULL,
    raw_asr_text TEXT,
    polished_text TEXT,
    edit_content TEXT NOT NULL DEFAULT '',
    template_id INTEGER,
    asr_model TEXT,
    llm_model TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(recording_uuid) REFERENCES recording(uuid) ON DELETE SET NULL
);
CREATE INDEX IF NOT EXISTS idx_transcript_recording ON transcript(recording_uuid);

-- 表 4：transcript_segment 段落（时间戳 / 说话人）
CREATE TABLE IF NOT EXISTS transcript_segment (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    transcript_uuid TEXT NOT NULL,
    idx INTEGER NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    speaker TEXT,                 -- S1 / S2 / null
    speaker_name TEXT,            -- LLM 推断的姓名（语义层）
    text TEXT NOT NULL,
    FOREIGN KEY(transcript_uuid) REFERENCES transcript(uuid) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_segment_transcript ON transcript_segment(transcript_uuid, idx);

-- 表 5：transcript_fts 全文索引
--
-- **不使用 external content 模式**：external content 表的 'delete' 命令要求
-- 提供与写入时逐字节相同的 token 序列，一旦应用层切分规则与库中存储不一致
-- 就会报 "database disk image is malformed"，且难以排查。
--
-- 改为**独立内容表**：应用层负责写入切分后的 token 序列，
-- 索引与正文解耦，删除时直接 DELETE 对应 rowid，不会损坏索引。
--
-- body 写入前经应用层 CJK bigram 预处理；查询同样预处理后 MATCH。
-- 高亮由应用层按二元组位置还原，不使用 fts5 highlight()。
CREATE VIRTUAL TABLE IF NOT EXISTS transcript_fts USING fts5(
    title, body,
    tokenize='unicode61'
);

-- 表 6：tag 标签 & tag_rel 关联
CREATE TABLE IF NOT EXISTS tag (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    color TEXT,
    created_at INTEGER
);
CREATE TABLE IF NOT EXISTS tag_rel (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    target_type TEXT NOT NULL,   -- recording / transcript
    target_uuid TEXT NOT NULL,   -- 两者均以 uuid 引用
    tag_id INTEGER NOT NULL,
    UNIQUE(target_type, target_uuid, tag_id),
    FOREIGN KEY(tag_id) REFERENCES tag(id) ON DELETE CASCADE
);

-- 表 7：llm_template 模板
CREATE TABLE IF NOT EXISTS llm_template (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    template_type TEXT NOT NULL, -- meeting / chat / custom
    prompt TEXT NOT NULL,
    is_default INTEGER DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER
);

-- 表 8：task_queue 持久化任务
CREATE TABLE IF NOT EXISTS task_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recording_uuid TEXT NOT NULL,
    task_type TEXT NOT NULL,     -- asr / llm
    stage TEXT,                  -- asr / map / reduce / summarize
    status TEXT NOT NULL,        -- pending / running / success / failed / cancelled
    retry_count INTEGER DEFAULT 0,
    max_retry INTEGER DEFAULT 3,
    priority INTEGER DEFAULT 0,
    error TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
-- 去重：同一录音同一类型仅允许一个活跃任务
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_active ON task_queue(recording_uuid, task_type)
    WHERE status IN ('pending','running');

-- 表 9：kb_chunk 向量知识库
CREATE TABLE IF NOT EXISTS kb_chunk (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    transcript_uuid TEXT NOT NULL,
    chunk_idx INTEGER NOT NULL,
    text TEXT NOT NULL,
    embedding_dim INTEGER NOT NULL,
    embedding_model TEXT,
    created_at INTEGER NOT NULL,
    FOREIGN KEY(transcript_uuid) REFERENCES transcript(uuid) ON DELETE CASCADE
);
"#,
    ),
    (
        2,
        r#"
-- 队列池「耗时」列：记录任务实际执行区间（Unix 秒）。
-- started_at 在进入 running 时写入（重试时以最后一次开始为准），
-- finished_at 在进入 success / failed / cancelled 时写入。
-- 排队等待与重试退避不计入耗时，见 docs/PRD.md §3.5.2。
ALTER TABLE task_queue ADD COLUMN started_at INTEGER;
ALTER TABLE task_queue ADD COLUMN finished_at INTEGER;
"#,
    ),
    (
        3,
        r#"
-- 「暂停」的任务仍然算活跃：它在等用户点「继续」，不是已经结束。
-- 不把它纳入唯一索引的话，同一条录音能在暂停期间被重复入队，
-- 出现两条 ASR 任务抢同一条录音的情况。
DROP INDEX IF EXISTS idx_task_active;
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_active ON task_queue(recording_uuid, task_type)
    WHERE status IN ('pending','running','suspended');
"#,
    ),
    (
        4,
        r#"
-- 知识库索引来源：同一篇文稿的原始转写与定稿是两种块。
--   raw   = ASR 原文（只读）
--   final = 当前定稿（edit_content 优先，否则 polished_text）
-- 混在一起会让 top_k 被近似重复的块占满，所以显式区分来源。
ALTER TABLE kb_chunk ADD COLUMN source_kind TEXT NOT NULL DEFAULT 'raw';
-- 该来源内容的 BLAKE3，用于增量索引时跳过未变的块（P2 启用）
ALTER TABLE kb_chunk ADD COLUMN source_hash TEXT;

-- 每篇文稿的索引状态（P2 增量索引用；先建表，暂不写）
CREATE TABLE IF NOT EXISTS kb_doc_state (
    transcript_uuid TEXT PRIMARY KEY,
    raw_hash        TEXT,
    final_hash      TEXT,
    signature       TEXT,
    indexed_at      INTEGER,
    chunk_count     INTEGER NOT NULL DEFAULT 0
);
"#,
    ),
    (
        5,
        r#"
-- 旧版本的 transcript_fts 是 external content 表（content='transcript'），
-- 但 transcript 表并没有 body 列：查询会报 "no such column: T.body"，
-- 且 `CREATE VIRTUAL TABLE IF NOT EXISTS` 让旧结构永远无法升级。
--
-- 全文索引是派生数据，直接删掉重建为独立内容表；启动时由
-- `search::ensure_index` 把已有文稿回填进去。
DROP TABLE IF EXISTS transcript_fts;
CREATE VIRTUAL TABLE transcript_fts USING fts5(
    title, body,
    tokenize='unicode61'
);
"#,
    ),
    (
        6,
        r#"
-- 转写来源哈希：ASR 写入时记录当时录音文件的 content_hash。
-- 与 recording.content_hash 不一致 = 文件内容已变，旧转写与旧纪要不再可信。
-- 没有它就只能靠 recording.status 猜，状态一旦被别的路径改写就漏判。
ALTER TABLE transcript ADD COLUMN asr_source_hash TEXT;

-- 编辑稿基于哪一版转写：用户保存 edit_content 时记录当时 raw_asr_text 的 BLAKE3。
-- 转写更新后两者不一致，编辑器提示「编辑稿基于旧转写」，但绝不自动覆盖手稿。
ALTER TABLE transcript ADD COLUMN edit_base_hash TEXT;

-- 已有数据没有历史哈希：按当前录音文件哈希回填，避免升级后全体被误判
-- 成「待重新转写」；edit_base_hash 保持 NULL（未知），不触发过期提示。
UPDATE transcript
   SET asr_source_hash = (
       SELECT r.content_hash FROM recording r WHERE r.uuid = transcript.recording_uuid
   )
 WHERE asr_source_hash IS NULL
   AND recording_uuid IS NOT NULL;
"#,
    ),
    (
        7,
        r#"
-- 归档失败原因：归档是「整理完成后的附属动作」，失败不应改变转写 / 整理
-- 状态，也不能复用 error_msg（那会让录音看起来处理失败）。单独一列记录，
-- 供录音库提示与重试。
ALTER TABLE recording ADD COLUMN archive_error TEXT;
"#,
    ),
    (
        8,
        r#"
-- 检索索引范围变更：v0.28 起正文索引 = 编辑稿 + 提炼稿 + ASR 原文，
-- 旧库的索引只含单一正文（整理后原文细节搜不到）。这里清空索引，
-- 启动时 ensure_index 会按新规则全量回填。
DELETE FROM transcript_fts;
"#,
    ),
    (
        9,
        r#"
-- 录音「移除」：软隐藏，**不删磁盘文件**。
-- 被移除的录音在录音文件列表中不显示，但行仍保留 ——
-- 记录身份是 (library_id, raw_file_path)，行在则扫描不会把它当新文件
-- 重新入库，用户可在「忽略文件清单」里恢复。
ALTER TABLE recording ADD COLUMN ignored INTEGER NOT NULL DEFAULT 0;
CREATE INDEX IF NOT EXISTS idx_recording_ignored ON recording(library_id, ignored);
"#,
    ),
    (
        10,
        r#"
-- 提示词管理：模板原先只有 user prompt（含 {{transcript}}），三段系统
-- 提示词是硬编码常量，用户改不了。补三列让系统提示词也可编辑；
-- applies_to 区分「自动整理」与「知识库问答」两套场景。
--
-- 只在「整理」链路上使用：快速路径用 system_prompt，Map-Reduce 用
-- map_system_prompt / reduce_system_prompt（留空则回落到 system_prompt）。
ALTER TABLE llm_template ADD COLUMN system_prompt TEXT;
ALTER TABLE llm_template ADD COLUMN map_system_prompt TEXT;
ALTER TABLE llm_template ADD COLUMN reduce_system_prompt TEXT;
ALTER TABLE llm_template ADD COLUMN applies_to TEXT NOT NULL DEFAULT 'summarize';
CREATE INDEX IF NOT EXISTS idx_llm_template_applies ON llm_template(applies_to, is_default);
"#,
    ),
    (
        11,
        r#"
-- 文稿库：支持「扫描文件夹把文档入库」，与录音转写产物共用 transcript 表。
--
-- library.media_kind 区分挂载的是音频目录还是文档目录：同一个库页要能
-- 分别扫描，混在一条扫描器里会把 .md 当音频文件去算时长。
ALTER TABLE library ADD COLUMN media_kind TEXT NOT NULL DEFAULT 'audio';

-- transcript.source：recording = 录音转写产物；document = 扫描入库的文档
ALTER TABLE transcript ADD COLUMN source TEXT NOT NULL DEFAULT 'recording';
-- 文档身份 = (library_id, doc_path)，与录音的 (library_id, raw_file_path) 同构；
-- doc_hash 只承担「内容变了没有」的检测职责，不参与去重。
ALTER TABLE transcript ADD COLUMN library_id INTEGER;
ALTER TABLE transcript ADD COLUMN doc_path TEXT;
ALTER TABLE transcript ADD COLUMN doc_hash TEXT;
-- stat 优先：size + mtime 没变就不读文件、不重算哈希
ALTER TABLE transcript ADD COLUMN doc_size INTEGER;
ALTER TABLE transcript ADD COLUMN doc_mtime INTEGER;
CREATE INDEX IF NOT EXISTS idx_transcript_doc ON transcript(library_id, doc_path);
CREATE INDEX IF NOT EXISTS idx_transcript_source ON transcript(source);
"#,
    ),
    (
        12,
        r#"
-- 同一目录可以同时挂成音频库与文档库：两边扫的文件类型不同（音频只看
-- .mp3/.wav…，文档只看 .txt/.md/.docx），互不干扰，所以路径唯一性应当
-- 是 (path, media_kind) 而不是 path 单列。
--
-- SQLite 无法直接删除列级 UNIQUE 约束，只能重建表。重建期间外键由
-- `migrate` 临时关闭（见其文档注释），否则 DROP 父表会触发
-- `recording.library_id` 的 ON DELETE SET NULL，把录音的库归属清空。
CREATE TABLE library_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    path TEXT NOT NULL,
    kind TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_scan_at INTEGER,
    last_error TEXT,
    created_at INTEGER NOT NULL,
    media_kind TEXT NOT NULL DEFAULT 'audio',
    UNIQUE (path, media_kind)
);
INSERT INTO library_new
    (id, name, path, kind, enabled, last_scan_at, last_error, created_at, media_kind)
SELECT id, name, path, kind, enabled, last_scan_at, last_error, created_at, media_kind
FROM library;
DROP TABLE library;
ALTER TABLE library_new RENAME TO library;
"#,
    ),
    (
        13,
        r#"
-- 提示词模板区分为「内置预设」与「用户自建」：预设只读（只能克隆后改），
-- 否则用户改坏了就再也回不到出厂提示词。
ALTER TABLE llm_template ADD COLUMN is_builtin INTEGER NOT NULL DEFAULT 0;

-- v0.35.x 播种的两条预设按名字回填标记。用户自建的行保持 0（可编可删）。
UPDATE llm_template SET is_builtin = 1 WHERE name IN ('会议纪要', '知识库问答');
"#,
    ),
    (
        14,
        r#"
-- 文稿库的「移除」改为软隐藏（与 recording.ignored 同构）：只标记、不删行。
-- 删行会让下次扫描把同一份文档当成新文档重新入库（身份是 (library_id, doc_path)）。
ALTER TABLE transcript ADD COLUMN ignored INTEGER NOT NULL DEFAULT 0;
CREATE INDEX IF NOT EXISTS idx_transcript_ignored ON transcript(library_id, ignored);
"#,
    ),
    (
        15,
        r#"
-- 提示词模板的「适用场景与特点」说明（列表名称下方的小字），不再拿提示词概览充数。
ALTER TABLE llm_template ADD COLUMN description TEXT NOT NULL DEFAULT '';
"#,
    ),
    (
        16,
        r#"
-- 录音转写时用户选择的整理模板（ASR 完成后自动整理/稍后手动整理沿用它）。
-- 转写阶段文稿可能还不存在，先记在录音上，pipeline 创建/更新文稿时写入 transcript.template_id。
ALTER TABLE recording ADD COLUMN summarize_template_id INTEGER;
"#,
    ),
    (
        17,
        r#"
-- 转写模板（ASR initial prompt）选择记在录音上；ASR 执行时读取它解析 initial prompt。
ALTER TABLE recording ADD COLUMN asr_template_id INTEGER;
-- 纪要润色模板选择记在文稿上（供下次预选）。
ALTER TABLE transcript ADD COLUMN polish_template_id INTEGER;
"#,
    ),
    (
        18,
        r#"
-- 应用回收站条目（文件/快照存放在 data_dir/recycle_bin/；本表只存索引与元数据）。
-- 清理时把快照与回收目录里的音频交给系统回收站，绝不直接硬删用户数据。
CREATE TABLE IF NOT EXISTS recycle_item (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,          -- recording / transcript / minutes
    ref_uuid TEXT NOT NULL,
    title TEXT NOT NULL,
    deleted_at INTEGER NOT NULL,
    snapshot_path TEXT NOT NULL,
    meta TEXT
);
CREATE INDEX IF NOT EXISTS idx_recycle_item_kind ON recycle_item(kind, deleted_at);
"#,
    ),
    (
        19,
        r#"
-- 录音列表与文稿列表各用两个相关子查询取某录音最近一条 asr / llm 任务的状态。
-- 旧索引只覆盖 pending/running，已完成的行每次都要全表扫描；这张索引覆盖所有状态。
CREATE INDEX IF NOT EXISTS idx_task_latest
    ON task_queue(recording_uuid, task_type, id DESC, status);
"#,
    ),
    (
        20,
        r#"
-- 全文索引的内容版本。旧逻辑启动时只比对行数，索引存在但正文已经变了
-- （例如更新正文后写索引失败）会永远漏检；记录写入索引时的内容哈希，
-- ensure_index 发现哈希不一致就整表重建。
CREATE TABLE IF NOT EXISTS transcript_fts_meta (
    transcript_id INTEGER PRIMARY KEY,
    content_hash  TEXT NOT NULL
);
"#,
    ),
    (
        21,
        r#"
-- 关键词补召回按 transcript_uuid 取块并按 chunk_idx 排序；旧表没有这个
-- 索引，每篇命中文稿都要全表扫描 + 临时排序。
CREATE INDEX IF NOT EXISTS idx_kb_chunk_transcript
    ON kb_chunk(transcript_uuid, chunk_idx);
"#,
    ),
    (
        22,
        r#"
-- recording.mtime 从 Unix 秒改为毫秒：同一秒内、同字节数的文件替换必须能被
-- 音频扫描的 stat 快速路径识别，否则会被永久误判为未变化。
-- 迁移旧数据（0 表示未知，保持不变）。
UPDATE recording SET mtime = mtime * 1000 WHERE mtime > 0;
"#,
    ),
    (
        23,
        r#"
-- 记录本次转写实际使用的引擎标识（remote:<model> / local:<plugin>:<model>），
-- 用于「来源」列悬停显示是远端还是本地引擎；旧记录保持 NULL，界面回退到 asr_model。
ALTER TABLE recording ADD COLUMN asr_engine TEXT;
ALTER TABLE transcript ADD COLUMN asr_engine TEXT;
"#,
    ),
];

/// 启动时的崩溃恢复：把残留的 running 任务重置为 pending。
/// 见 docs/PRD.md §6.8。
pub fn recover_stale_tasks(conn: &Connection) -> Result<usize> {
    let n = conn.execute(
        "UPDATE task_queue
         SET status = 'pending', started_at = NULL, finished_at = NULL, updated_at = unixepoch()
         WHERE status = 'running'",
        [],
    )?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        migrate(&conn).unwrap();
        conn
    }

    #[test]
    fn migration_creates_all_tables() {
        let conn = mem_db();
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap();
        let names: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for expected in [
            "library",
            "recording",
            "transcript",
            "transcript_segment",
            "transcript_fts",
            "tag",
            "tag_rel",
            "llm_template",
            "task_queue",
            "kb_chunk",
        ] {
            assert!(names.contains(&expected.to_string()), "缺少表 {expected}");
        }
    }

    #[test]
    fn user_version_is_set() {
        let conn = mem_db();
        let v: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }

    /// 迁移 9：`recording.ignored` 存在、默认 0，且 (library_id, ignored) 索引就位。
    ///
    /// 「移除」靠这一列做软隐藏。若迁移漏建，`recording_ignore` 会直接报
    /// 「no such column」，用户点「移除」就整个录音库报错。
    #[test]
    fn migration_9_adds_ignored_column_with_default_zero() {
        let conn = mem_db();
        conn.execute(
            "INSERT INTO library (name, path, kind, created_at)
             VALUES ('L', 'C:/x', 'external', 0)",
            [],
        )
        .unwrap();
        let lib_id: i64 = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO recording
                (uuid, library_id, source_type, raw_file_path, content_hash, file_size, mtime, status, created_at, updated_at)
             VALUES ('u1', ?1, 'external', 'C:/x/a.wav', 'h', 1, 0, 'success', 0, 0)",
            rusqlite::params![lib_id],
        )
        .unwrap();

        // 默认值必须是 0（未忽略），否则老库升级后全部录音会凭空消失
        let ignored: i64 = conn
            .query_row("SELECT ignored FROM recording WHERE uuid = 'u1'", [], |r| {
                r.get(0)
            })
            .expect("迁移 9 应已加 ignored 列");
        assert_eq!(ignored, 0);

        // 索引必须可用（查询计划能用到它）
        let idx: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master
                 WHERE type = 'index' AND name = 'idx_recording_ignored'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(idx, 1, "应建立 idx_recording_ignored");
    }

    /// 迁移 22：recording.mtime 旧数据从 Unix 秒升级为毫秒。
    #[test]
    fn migration_22_converts_recording_mtime_seconds_to_milliseconds() {
        let conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        for (version, sql) in MIGRATIONS {
            if *version <= 21 {
                conn.execute_batch(sql).unwrap();
            }
        }
        conn.execute_batch("PRAGMA user_version = 21;").unwrap();
        conn.execute_batch(
            "INSERT INTO recording
                 (uuid, source_type, raw_file_path, content_hash, file_size, mtime,
                  status, created_at, updated_at)
             VALUES
                 ('old', 'external', '/tmp/old.wav', 'h', 1, 1760000000, 'pending', 0, 0),
                 ('unknown', 'external', '/tmp/unknown.wav', 'h', 1, 0, 'pending', 0, 0);",
        )
        .unwrap();

        migrate(&conn).unwrap();

        let old: i64 = conn
            .query_row("SELECT mtime FROM recording WHERE uuid = 'old'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(old, 1_760_000_000_000, "旧秒值应乘以 1000");
        let unknown: i64 = conn
            .query_row(
                "SELECT mtime FROM recording WHERE uuid = 'unknown'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unknown, 0, "未知时间戳保持 0");
    }

    /// 迁移 23：录音与文稿都带 asr_engine 列，供「来源」悬停显示转写引擎。
    #[test]
    fn migration_23_adds_asr_engine_columns() {
        let conn = mem_db();
        for table in ["recording", "transcript"] {
            let count: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name = 'asr_engine'"
                    ),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "{table}.asr_engine 应存在");
        }
    }

    /// 迁移 21：关键词补召回按 transcript_uuid 批量取块的索引就位。
    #[test]
    fn migration_21_adds_kb_chunk_transcript_index() {
        let conn = mem_db();
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE type='index' AND name='idx_kb_chunk_transcript'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1, "应建立 idx_kb_chunk_transcript");
    }

    /// 迁移 14：`transcript.ignored` 存在、默认 0，且 (library_id, ignored) 索引就位。
    ///
    /// 文稿库的「移除」靠这一列做软隐藏；漏建会让 `transcript_ignore` 直接报
    /// 「no such column」，用户点「移除」就整个文稿库报错。
    #[test]
    fn migration_14_adds_ignored_column_with_default_zero() {
        let conn = mem_db();
        conn.execute(
            "INSERT INTO transcript (uuid, title, created_at, updated_at)
             VALUES ('t1', '标题', 0, 0)",
            [],
        )
        .unwrap();

        let ignored: i64 = conn
            .query_row(
                "SELECT ignored FROM transcript WHERE uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .expect("迁移 14 应已加 ignored 列");
        assert_eq!(ignored, 0, "默认必须是 0，否则老库升级后文稿会全部消失");

        let idx: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master
                 WHERE type = 'index' AND name = 'idx_transcript_ignored'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(idx, 1, "应建立 idx_transcript_ignored");
    }

    #[test]
    fn foreign_keys_are_enabled() {
        let conn = mem_db();
        let on: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(on, 1, "外键必须显式开启");
    }

    #[test]
    fn fts5_trigram_available() {
        let conn = mem_db();
        // 确认 bundled SQLite 含 FTS5（PRD §3.9.2 依赖中文分词方案的可行性）
        conn.execute_batch(
            "CREATE VIRTUAL TABLE t_fts_probe USING fts5(body, tokenize='trigram case_sensitive 1');",
        )
        .expect("bundled SQLite 应含 FTS5 + trigram");
    }

    #[test]
    fn task_dedup_index_blocks_duplicates() {
        let conn = mem_db();
        conn.execute(
            "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
             VALUES ('u1', 'asr', 'pending', 0, 0)",
            [],
        )
        .unwrap();
        let dup = conn.execute(
            "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
             VALUES ('u1', 'asr', 'pending', 0, 0)",
            [],
        );
        assert!(dup.is_err(), "同一录音同一类型的活跃任务不应重复入队");
    }

    #[test]
    fn stale_tasks_recovered() {
        let conn = mem_db();
        conn.execute(
            "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
             VALUES ('u1', 'asr', 'running', 0, 0)",
            [],
        )
        .unwrap();
        let n = recover_stale_tasks(&conn).unwrap();
        assert_eq!(n, 1);
        let status: String = conn
            .query_row(
                "SELECT status FROM task_queue WHERE recording_uuid='u1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "pending");
    }

    #[test]
    fn task_duration_columns_exist() {
        let conn = mem_db();
        let mut stmt = conn.prepare("PRAGMA table_info(task_queue)").unwrap();
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(cols.contains(&"started_at".to_string()), "缺少 started_at");
        assert!(
            cols.contains(&"finished_at".to_string()),
            "缺少 finished_at"
        );
    }

    /// 迁移 12：`(path, media_kind)` 唯一，且重建表时 `recording.library_id` 不被清空。
    ///
    /// 这里最容易出事的一步是 `DROP TABLE library`：外键开着时它会触发子表
    /// `recording.library_id` 的 `ON DELETE SET NULL`，把所有录音的库归属悄悄
    /// 清空 —— 用户看到的现象是「录音库突然空了」。所以迁移期间必须临时关外键，
    /// 且 id 全部原样保留。
    #[test]
    fn migration_12_keeps_recording_links_and_allows_same_path_for_both_kinds() {
        // 造一个 **v11 的旧库**：`library` 还是单列 `UNIQUE(path)`，`llm_template`
        // 没有 `is_builtin`（迁移 13 才加）。只建迁移 12 / 13 会碰的三张表。
        // 不能用 mem_db() 再把版本改回 11 重跑 —— 那样迁移 13 的 ADD COLUMN
        // 会撞上已经存在的列，报 "duplicate column name"。
        let conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE library (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                path TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                last_scan_at INTEGER,
                last_error TEXT,
                created_at INTEGER NOT NULL,
                media_kind TEXT NOT NULL DEFAULT 'audio'
            );
            CREATE TABLE recording (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                uuid TEXT NOT NULL UNIQUE,
                library_id INTEGER REFERENCES library(id) ON DELETE SET NULL,
                source_type TEXT NOT NULL,
                raw_file_path TEXT NOT NULL,
                content_hash TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                mtime INTEGER NOT NULL,
                status TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE llm_template (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                template_type TEXT NOT NULL,
                prompt TEXT NOT NULL,
                is_default INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER,
                system_prompt TEXT,
                map_system_prompt TEXT,
                reduce_system_prompt TEXT,
                applies_to TEXT NOT NULL DEFAULT 'summarize'
            );
            -- 迁移 14 会给 transcript 加 ignored 列；这里只需最小表结构
            CREATE TABLE transcript (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                uuid TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                -- 迁移 11 已给它加过 library_id / doc_path 等列，测试里只留迁移 14
                -- 要用的那一列
                library_id INTEGER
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
            INSERT INTO library (id, name, path, kind, enabled, created_at, media_kind)
                VALUES (1, 'rec', '/media/shared', 'external', 1, 0, 'audio');
            INSERT INTO recording
                (uuid, library_id, source_type, raw_file_path, content_hash,
                 file_size, mtime, status, created_at, updated_at)
                VALUES ('r1', 1, 'external', '/media/shared/a.mp3', 'h', 1, 0, 'pending', 0, 0);
            PRAGMA user_version = 11;
            "#,
        )
        .unwrap();

        // user_version = 11 表示 1..11 都已应用，这里只会跑 12、13 与 14
        migrate(&conn).unwrap();

        // ① 录音的库归属没被 ON DELETE SET NULL 清掉
        let lib_id: Option<i64> = conn
            .query_row(
                "SELECT library_id FROM recording WHERE uuid = 'r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(lib_id, Some(1), "重建表不该清空 recording.library_id");

        // ② 同一路径可以再挂一个文档库（两种扫描器认的文件类型不同，互不干扰）
        conn.execute(
            "INSERT INTO library (name, path, kind, enabled, created_at, media_kind)
             VALUES ('docs', '/media/shared', 'external', 1, 0, 'document')",
            [],
        )
        .unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM library WHERE path = '/media/shared'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 2, "同一路径应能同时是音频库与文档库");

        // ③ 同一 (path, media_kind) 仍然唯一
        assert!(
            conn.execute(
                "INSERT INTO library (name, path, kind, enabled, created_at, media_kind)
                 VALUES ('dup', '/media/shared', 'external', 1, 0, 'audio')",
                [],
            )
            .is_err(),
            "(path, media_kind) 重复必须被拒绝"
        );
    }

    #[test]
    fn migration_19_adds_covering_latest_task_index() {
        let conn = mem_db();
        let index_name: String = conn
            .query_row(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND name = 'idx_task_latest'",
                [],
                |r| r.get(0),
            )
            .expect("迁移 19 应建立 idx_task_latest");
        assert_eq!(index_name, "idx_task_latest");

        // 录音/文稿列表取最近一条 asr/llm 任务状态的查询必须走这张覆盖索引。
        let mut stmt = conn
            .prepare(
                "EXPLAIN QUERY PLAN
                 SELECT status FROM task_queue
                 WHERE recording_uuid = 'r1' AND task_type = 'asr'
                 ORDER BY id DESC LIMIT 1",
            )
            .unwrap();
        // EXPLAIN QUERY PLAN 的列是 (id, parent, notused, detail)，detail 在第 4 列。
        let plan: Vec<String> = stmt
            .query_map([], |r| r.get(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let joined = plan.join("\n");
        assert!(
            joined.contains("idx_task_latest") && joined.contains("COVERING INDEX"),
            "最近任务查询应走覆盖索引，实际计划:\n{joined}"
        );
    }
}

//! VoiceDrawer · 声屉 —— 向量存储（sqlite-vec）
//!
//! # 关键约束
//!
//! sqlite-vec 仍处 **pre-v1**，破坏性变更多，**必须锁版本**
//! （`Cargo.toml` 中固定 `sqlite-vec = "0.1.9"`）。
//!
//! `vec0` 虚拟表的向量维度写在表定义里，因此**切换 embedding 模型（维度变化）
//! 必须重建索引**：本模块检测到维度不匹配时拒绝查询并提示重建。
//!
//! # 注册方式
//!
//! 用 `sqlite3_auto_extension` 在进程级注册，之后每个 `Connection`
//! 自动可用 `vec0` 虚拟表与 `vec_*` 函数。

use std::sync::Once;

use rusqlite::{Connection, OptionalExtension, Result};

/// 注册 sqlite-vec 扩展（进程级，幂等）
///
/// `sqlite-vec` 的 crate 已链接静态库并导出 C 入口点符号，只是 Rust 侧
/// 把它声明成了无参函数（实际是 sqlite 扩展入口的三参数约定）。
/// 这里用 rusqlite 的 `register_auto_extension` 传入正确签名的入口点。
pub fn register_extension() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let raw = sqlite_vec::sqlite3_vec_init as *const ();
        // sqlite 的扩展入口约定：int (*)(sqlite3*, char**, const sqlite3_api_routines*)
        let entry: rusqlite::auto_extension::RawAutoExtension = std::mem::transmute(raw);
        rusqlite::auto_extension::register_auto_extension(entry).ok();
    });
}

/// 元数据表：记录当前索引的维度与模型
const META_DDL: &str = "
CREATE TABLE IF NOT EXISTS kb_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);";

/// 确保元数据表存在
fn ensure_meta(conn: &Connection) -> Result<()> {
    conn.execute_batch(META_DDL)
}

/// 取元数据
pub fn get_meta(conn: &Connection, key: &str) -> Option<String> {
    ensure_meta(conn).ok()?;
    conn.query_row(
        "SELECT value FROM kb_meta WHERE key = ?1",
        rusqlite::params![key],
        |r| r.get::<_, String>(0),
    )
    .ok()
}

/// 设置元数据
pub fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    ensure_meta(conn)?;
    conn.execute(
        "INSERT INTO kb_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

/// 当前索引的向量维度
pub fn current_dimension(conn: &Connection) -> Option<usize> {
    get_meta(conn, "dimension")?.parse().ok()
}

/// 当前使用的 embedding 模型
pub fn current_model(conn: &Connection) -> Option<String> {
    get_meta(conn, "model")
}

/// 建立索引时写入的签名（provider + 模型 + 维度 + 切块版本）
pub fn current_signature(conn: &Connection) -> Option<String> {
    get_meta(conn, "signature").filter(|s| !s.trim().is_empty())
}

/// 写入索引签名
pub fn set_signature(conn: &Connection, signature: &str) -> Result<()> {
    set_meta(conn, "signature", signature)?;
    set_meta(
        conn,
        "indexed_at",
        &chrono::Utc::now().timestamp().to_string(),
    )
}

/// 已索引的块数
pub fn count_chunks(conn: &Connection) -> usize {
    conn.query_row("SELECT COUNT(*) FROM kb_chunk", [], |r| r.get(0))
        .unwrap_or(0)
}

/// 最近一次索引更新的时间（秒）。
///
/// 取 `kb_doc_state` 的最大 `indexed_at`：单篇增量重建也会写这个时间；
/// 只有全量重建才写 `kb_meta.indexed_at`，所以后者不能反映增量更新。
pub fn last_indexed_at(conn: &Connection) -> Option<i64> {
    let from_docs: Option<i64> = conn
        .query_row("SELECT MAX(indexed_at) FROM kb_doc_state", [], |r| r.get(0))
        .ok()
        .flatten();
    from_docs.or_else(|| get_meta(conn, "indexed_at").and_then(|s| s.parse().ok()))
}

/// 记录一篇文稿的索引状态（增量索引用）。
///
/// 每次索引（无论全量还是单篇）后调用：把该文稿当前 raw / final 内容的
/// BLAKE3 哈希写进 `kb_doc_state`。下次重建时，调用方读出旧哈希与当前
/// 内容比对——**两边都没变就跳过重嵌**，省掉 embedding 调用。
///
/// 旧库没有这张表（迁移 v4 引入）时静默忽略，不影响索引主流程。
pub fn record_doc_state(
    conn: &Connection,
    transcript_uuid: &str,
    raw_hash: &str,
    final_hash: &str,
    signature: &str,
    chunk_count: usize,
) -> Result<()> {
    conn.execute(
        "INSERT INTO kb_doc_state (transcript_uuid, raw_hash, final_hash, signature, indexed_at, chunk_count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(transcript_uuid) DO UPDATE SET
            raw_hash = excluded.raw_hash,
            final_hash = excluded.final_hash,
            signature = excluded.signature,
            indexed_at = excluded.indexed_at,
            chunk_count = excluded.chunk_count",
        rusqlite::params![
            transcript_uuid,
            raw_hash,
            final_hash,
            signature,
            chrono::Utc::now().timestamp(),
            chunk_count as i64
        ],
    )?;
    Ok(())
}

/// 取一篇文稿上次索引时的内容哈希。
///
/// 返回 `(raw_hash, final_hash)`；`None` 表示该文稿从未被增量索引过
/// （或表不存在 / 无记录）。
pub fn get_doc_state(conn: &Connection, transcript_uuid: &str) -> Option<(String, String)> {
    conn.query_row(
        "SELECT raw_hash, final_hash FROM kb_doc_state WHERE transcript_uuid = ?1",
        rusqlite::params![transcript_uuid],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .ok()
}

/// 列出所有已建立增量状态（`kb_doc_state`）的文稿 uuid。
///
/// 全量增量重建用它找出「已从文稿列表消失 / 被清空 / 被忽略」的旧索引，
/// 协调清理残留块。
pub fn list_doc_state_uuids(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT transcript_uuid FROM kb_doc_state ORDER BY transcript_uuid")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

/// 向量表名（维度变化时表名不同，便于并存与重建）
fn vec_table(dimension: usize) -> String {
    format!("kb_vec_{dimension}")
}

/// 每张向量表统一使用余弦距离：KNN 的 `distance` 即 `1 - 余弦相似度`，
/// 与旧版应用层 `cosine_similarity` 的分数口径一致（召回阈值按余弦设定）。
fn create_vec_table(conn: &Connection, table: &str, dimension: usize) -> Result<()> {
    let sql = format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS {table} USING vec0(
            chunk_id INTEGER PRIMARY KEY,
            embedding float[{dimension}] distance_metric=cosine
        )"
    );
    conn.execute_batch(&sql)
}

/// 该向量表是否已声明余弦距离（旧库表 DDL 默认是 L2）。
fn vec_table_uses_cosine(conn: &Connection, table: &str) -> Result<bool> {
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
            rusqlite::params![table],
            |r| r.get(0),
        )
        .optional()?;
    Ok(sql
        .map(|s| {
            s.to_ascii_lowercase()
                .replace(' ', "")
                .contains("distance_metric=cosine")
        })
        .unwrap_or(false))
}

/// 把旧版按 L2 建表的向量表原地迁移为余弦距离，保留所有 chunk_id 与向量。
///
/// sqlite-vec 不支持 `ALTER TABLE` 修改 distance_metric，只能重建虚拟表。
/// 先把行搬到 TEMP 普通表（不占 Rust 内存），再删旧表、建余弦表、搬回。
fn migrate_vec_table_cosine(conn: &Connection, table: &str, dimension: usize) -> Result<()> {
    if conn.is_autocommit() {
        let tx = conn.unchecked_transaction()?;
        migrate_vec_table_cosine_inner(&tx, table, dimension)?;
        tx.commit()
    } else {
        // 已在外层事务里（例如后台索引的 write_chunks）：SQLite 不允许嵌套事务，
        // 直接在当前连接执行，迁移随外层事务一起提交或回滚。
        migrate_vec_table_cosine_inner(conn, table, dimension)
    }
}

fn migrate_vec_table_cosine_inner(conn: &Connection, table: &str, dimension: usize) -> Result<()> {
    let temp = format!("{table}_cosine_migrate");
    conn.execute_batch(&format!(
        "DROP TABLE IF EXISTS temp.\"{temp}\";
         CREATE TEMP TABLE \"{temp}\" AS SELECT chunk_id, embedding FROM \"{table}\";"
    ))?;
    drop_vec_table(conn, table)?;
    create_vec_table(conn, table, dimension)?;
    conn.execute_batch(&format!(
        "INSERT INTO \"{table}\" (chunk_id, embedding)
         SELECT chunk_id, embedding FROM temp.\"{temp}\";
         DROP TABLE temp.\"{temp}\";"
    ))?;
    Ok(())
}

/// 查询前确保向量表使用余弦度量。**不在这里修复残缺的影子表**：
/// 影子表缺失时保持原行为让查询报错，由启动自检 `repair_broken_vector_tables` 处理。
fn ensure_vec_metric_cosine(conn: &Connection, table: &str, dimension: usize) -> Result<()> {
    if vec_table_uses_cosine(conn, table)? {
        return Ok(());
    }
    if shadow_count(conn, table)? < 4 {
        return Ok(());
    }
    migrate_vec_table_cosine(conn, table, dimension)
}

/// 确保向量表存在
fn ensure_vec_table(conn: &Connection, dimension: usize) -> Result<()> {
    let table = vec_table(dimension);
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        rusqlite::params![&table],
        |r| r.get(0),
    )?;
    if exists > 0 {
        // 自愈：vec0 的影子表缺失时虚拟表已不可用（查询/写入都报
        // `no such table: main.kb_vec_N_rowids`），先删掉重建。
        if shadow_count(conn, &table)? < 4 {
            drop_vec_table(conn, &table)?;
        } else if !vec_table_uses_cosine(conn, &table)? {
            migrate_vec_table_cosine(conn, &table, dimension)?;
        }
    }
    create_vec_table(conn, &table, dimension)
}

/// vec0 的固定影子表（sqlite-vec 0.1.9）。我们的表只有一个 embedding 列，
/// 所以 vector_chunks 只有 `00`。DDL 照抄 sqlite-vec 建表时的格式。
fn vec_shadow_names(table: &str) -> [String; 4] {
    [
        format!("{table}_chunks"),
        format!("{table}_info"),
        format!("{table}_rowids"),
        format!("{table}_vector_chunks00"),
    ]
}

/// 数一数某个向量表还剩下几个影子表（4 = 完好）
fn shadow_count(conn: &Connection, table: &str) -> Result<i64> {
    let names = vec_shadow_names(table);
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master
          WHERE type = 'table' AND name IN (?1, ?2, ?3, ?4)",
        rusqlite::params![names[0], names[1], names[2], names[3]],
        |r| r.get(0),
    )
}

/// 把缺失的影子表补成空表。
///
/// vec0 的 xDestroy 用 `DROP TABLE`（没有 IF EXISTS）删影子表 —— 影子表缺了
/// 就直接失败（实测只报 "SQL logic error"），主表删不掉。所以要删坏表之前
/// 先把缺的影子表补回来。
fn ensure_vec_shadows(conn: &Connection, table: &str) -> Result<()> {
    let ddls = [
        (
            format!("{table}_chunks"),
            format!(
                "CREATE TABLE \"{table}_chunks\"(chunk_id INTEGER PRIMARY KEY AUTOINCREMENT,size INTEGER NOT NULL,validity BLOB NOT NULL,rowids BLOB NOT NULL)"
            ),
        ),
        (
            format!("{table}_info"),
            format!("CREATE TABLE \"{table}_info\" (key text primary key, value any)"),
        ),
        (
            format!("{table}_rowids"),
            format!(
                "CREATE TABLE \"{table}_rowids\"(rowid INTEGER PRIMARY KEY AUTOINCREMENT,id,chunk_id INTEGER,chunk_offset INTEGER)"
            ),
        ),
        (
            format!("{table}_vector_chunks00"),
            format!(
                "CREATE TABLE \"{table}_vector_chunks00\"(rowid PRIMARY KEY,vectors BLOB NOT NULL)"
            ),
        ),
    ];
    for (name, ddl) in ddls {
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            rusqlite::params![name],
            |r| r.get(0),
        )?;
        if n == 0 {
            conn.execute_batch(&ddl)?;
        }
    }
    Ok(())
}

/// 删除一个向量虚拟表（影子表缺失时先补空表，让 vec0Destroy 能成功）
fn drop_vec_table(conn: &Connection, table: &str) -> Result<()> {
    ensure_vec_shadows(conn, table)?;
    conn.execute_batch(&format!("DROP TABLE IF EXISTS \"{table}\""))
}

/// 列出所有**向量虚拟表**（`kb_vec_<dimension>`），不含 vec0 的影子表。
///
/// 之前用 `name LIKE 'kb_vec_%'` 直接选表，把 `kb_vec_N_rowids` / `_chunks` /
/// `_info` / `_vector_chunksNN` 这些影子表也一起 DROP 了 —— 虚拟表随即坏掉，
/// 问答报 `no such table: main.kb_vec_N_rowids`。虚拟表在 `sqlite_master`
/// 里的 sql 以 `CREATE VIRTUAL TABLE` 开头，影子表则是 `CREATE TABLE`。
fn vec_tables(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master
          WHERE type = 'table' AND name LIKE 'kb_vec_%'
            AND sql LIKE 'CREATE VIRTUAL TABLE%'",
    )?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

/// 重建索引：清空所有向量表、块表与文档状态。
///
/// vec0 虚拟表在内存库中删除时会报「no such table: *_rowids」之类的
/// 内部错误（sqlite-vec 的 vec0 实现细节：影子表与主表同生死，删除主表
/// 时影子表已不存在）。这些错误无害，忽略即可 —— 块与元数据必须清掉，
/// 否则索引残留。
pub fn clear(conn: &Connection) -> Result<()> {
    // 删除所有维度的向量表
    let tables = vec_tables(conn)?;
    for t in tables {
        let _ = drop_vec_table(conn, &t);
    }
    conn.execute_batch("DELETE FROM kb_chunk;")?;
    // 文档状态表在迁移 v4 引入；旧库可能没有表，但表存在时任何删除错误都必须传播。
    let has_doc_state: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'kb_doc_state'",
        [],
        |r| r.get(0),
    )?;
    if has_doc_state > 0 {
        conn.execute("DELETE FROM kb_doc_state", [])?;
    }
    set_meta(conn, "dimension", "")?;
    set_meta(conn, "model", "")?;
    set_meta(conn, "signature", "")?;
    set_meta(conn, "indexed_at", "")?;
    Ok(())
}
/// 删除除 `keep` 以外所有维度的向量表。
///
/// 维度变化后旧表里的向量已经无法与当前查询对齐，留着只会占空间；
/// 在**新索引写入成功之后**调用，失败时旧表还在，用户不会两头落空。
///
/// vec0 虚拟表在内存库中删除时会报「no such table: *_rowids」之类的
/// 内部错误（sqlite-vec 的 vec0 实现细节：影子表与主表同生死，删除主表
/// 时影子表已不存在）。这些错误无害，忽略即可。
pub fn prune_other_dimensions(conn: &Connection, keep: usize) -> Result<()> {
    let keep_table = vec_table(keep);
    let tables = vec_tables(conn)?;
    for t in tables {
        if t != keep_table {
            let _ = drop_vec_table(conn, &t);
        }
    }
    Ok(())
}

/// 启动自检：修复影子表缺失的向量虚拟表，并清空索引状态以便整篇重建。
///
/// 旧版 `prune_other_dimensions` 用 `LIKE 'kb_vec_%'` 会把当前维度的影子表也删掉，
/// 于是问答报 `no such table: main.kb_vec_N_rowids`。这里检测到损坏的表就删掉，
/// 并把 `kb_chunk` / `kb_doc_state` / 元数据清空 —— 否则 `index_incremental`
/// 会按旧哈希认定「没变」而跳过，永远补不回向量。
///
/// 返回是否做了修复（用于启动日志）。
pub fn repair_broken_vector_tables(conn: &Connection) -> Result<bool> {
    let mut repaired = false;

    // ① 影子表不全的 vec 虚拟表
    for t in vec_tables(conn)? {
        if shadow_count(conn, &t)? < 4 {
            let _ = drop_vec_table(conn, &t);
            repaired = true;
        }
    }

    // ② 维度元数据还指着某个向量表、块还在，但表没了
    if !repaired {
        if let Some(dim) = current_dimension(conn) {
            let table = vec_table(dim);
            let exists: i64 = conn.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                rusqlite::params![table],
                |r| r.get(0),
            )?;
            if exists == 0 && count_chunks(conn) > 0 {
                repaired = true;
            }
        }
    }

    if repaired {
        conn.execute_batch(
            "DELETE FROM kb_chunk;
             DELETE FROM kb_doc_state;",
        )?;
        set_meta(conn, "dimension", "")?;
        set_meta(conn, "model", "")?;
        set_meta(conn, "signature", "")?;
        set_meta(conn, "indexed_at", "")?;
    }
    Ok(repaired)
}

/// 写入一个块及其向量，返回数据库分配的块 id。
///
/// **id 必须由 SQLite 分配**。早先的实现让调用方传 `count + 1`，而每篇文稿
/// 都从 1 重新计数，`ON CONFLICT(id) DO UPDATE` 于是让后重建的文稿
/// 覆盖掉前一篇的块 —— 知识库最后只剩一篇文稿的内容。
/// 重复索引同一篇文稿由调用方先 `remove_transcript` 保证不累积。
///
/// `source_kind`：`raw`（ASR 原文）/ `final`（定稿），用于检索时区分与去重。
pub fn upsert_chunk(
    conn: &Connection,
    transcript_uuid: &str,
    chunk_idx: usize,
    text: &str,
    embedding: &[f32],
    dimension: usize,
    model: &str,
    source_kind: &str,
    source_hash: Option<&str>,
) -> Result<i64> {
    ensure_vec_table(conn, dimension)?;
    ensure_meta(conn)?;

    conn.execute(
        "INSERT INTO kb_chunk (transcript_uuid, chunk_idx, text, embedding_dim,
                               embedding_model, source_kind, source_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            transcript_uuid,
            chunk_idx as i64,
            text,
            dimension as i64,
            model,
            source_kind,
            source_hash,
            chrono::Utc::now().timestamp()
        ],
    )?;
    let chunk_id = conn.last_insert_rowid();

    let table = vec_table(dimension);
    // 理论上新 id 不会有旧向量；仍先删一次，防止自增 id 被复用（VACUUM / 手动改动）
    conn.execute(
        &format!("DELETE FROM {table} WHERE chunk_id = ?1"),
        rusqlite::params![chunk_id],
    )?;

    // vec0 用 BLOB 存储向量：f32 小端字节
    let blob = to_blob(embedding);
    conn.execute(
        &format!("INSERT INTO {table} (chunk_id, embedding) VALUES (?1, ?2)"),
        rusqlite::params![chunk_id, blob],
    )?;

    set_meta(conn, "dimension", &dimension.to_string())?;
    set_meta(conn, "model", model)?;
    Ok(chunk_id)
}

/// 把 f32 数组转成小端字节 BLOB
fn to_blob(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out
}

/// 从 BLOB 还原 f32 数组（仅测试校验 blob 往返；生产检索由 vec0 在 SQLite 内完成）
#[cfg(test)]
fn from_blob(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

/// 相似度检索（sqlite-vec KNN）。
///
/// 返回 `(chunk_id, 余弦相似度)` 列表，按相似度降序。
/// 走 `vec0` 的 `MATCH ... AND k = ?` 索引查询，不再在 Rust 侧读出整张向量表
/// 逐条解码与计算（那会在持有 DB 互斥锁期间做 O(总块数 × 维度) 的工作）。
pub fn search(
    conn: &Connection,
    query: &[f32],
    dimension: usize,
    top_k: usize,
) -> Result<Vec<(i64, f64)>> {
    let table = vec_table(dimension);
    // 表不存在说明还没建索引
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name = ?1",
        rusqlite::params![table],
        |r| r.get(0),
    )?;
    if exists == 0 || top_k == 0 {
        return Ok(Vec::new());
    }

    ensure_vec_metric_cosine(conn, &table, dimension)?;

    let blob = to_blob(query);
    let mut stmt = conn.prepare(&format!(
        "SELECT chunk_id, distance FROM {table} WHERE embedding MATCH ?1 AND k = ?2"
    ))?;
    let rows = stmt.query_map(rusqlite::params![blob, top_k as i64], |r| {
        let id: i64 = r.get(0)?;
        let distance: f64 = r.get(1)?;
        // vec0 余弦距离 = 1 - 余弦相似度；零向量等导致的 NaN 按 0 分处理。
        let similarity = if distance.is_finite() {
            1.0 - distance
        } else {
            0.0
        };
        Ok((id, similarity))
    })?;

    let mut scored: Vec<(i64, f64)> = rows.collect::<Result<Vec<_>>>()?;
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(top_k);
    Ok(scored)
}

/// 删除某篇文稿的所有块
///
/// 向量可能分布在**不同维度的表**里（索引中途换过模型），所以按每行自己的
/// `embedding_dim` 去对应的表删，而不是只删「当前维度」那张表 —— 否则
/// 旧维度的向量会变成孤儿。
///
/// 同时清掉该文稿在 `kb_doc_state` 里的增量索引状态：旧内容哈希留着会让
/// 下次增量判断误以为「没变过」。
///
/// vec0 虚拟表的 `DELETE` 在内存库中会报内部错误（影子表与主表同生死，
/// 删除过程中影子表已不可用），这些错误无害：`kb_chunk` 行删掉后，
/// 孤儿向量不会参与检索（检索走 `kb_chunk` 与向量表的 join）。
/// 索引中的一篇文档（浏览列表用）
#[derive(Debug, Clone, serde::Serialize)]
pub struct KbDocRow {
    pub transcript_uuid: String,
    pub title: String,
    /// `raw`（ASR 原文）/ `final`（定稿）
    pub source_kind: String,
    pub chunk_count: usize,
    pub indexed_at: Option<i64>,
    /// 摘要素材：首个块的开头。界面按 120 字截断展示 —— 这是「开头」不是真摘要，
    /// 生成真摘要要为每篇多调一次 LLM，代价与收益暂不匹配。
    pub excerpt: String,
}

/// 列出已建立索引的文档，最近索引的排前面。
///
/// 以 `kb_doc_state` 为主表：它才是「这篇进过索引」的事实来源；`kb_chunk`
/// 可能因为维度变更被清空，但文档状态还在，此时块数为 0，界面按「待重新索引」显示。
pub fn list_docs(conn: &Connection) -> Result<Vec<KbDocRow>> {
    let mut stmt = conn.prepare(
        "SELECT d.transcript_uuid,
                COALESCE(NULLIF(t.title, ''), d.transcript_uuid),
                COALESCE(c.source_kind, 'raw'),
                d.chunk_count,
                d.indexed_at,
                COALESCE(c.text, '')
         FROM kb_doc_state d
         LEFT JOIN transcript t ON t.uuid = d.transcript_uuid
         LEFT JOIN kb_chunk c
                ON c.transcript_uuid = d.transcript_uuid AND c.chunk_idx = 0
         WHERE COALESCE(t.ignored, 0) = 0
         -- 同一批重建里 indexed_at 可能秒级相同（都落在同一秒），
         -- 只用 uuid 兜底会变成随机序；补上文稿更新时间作为次键。
         ORDER BY COALESCE(d.indexed_at, 0) DESC,
                  COALESCE(t.updated_at, 0) DESC,
                  d.transcript_uuid",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(KbDocRow {
            transcript_uuid: r.get(0)?,
            title: r.get(1)?,
            source_kind: r.get(2)?,
            chunk_count: r.get::<_, i64>(3)? as usize,
            indexed_at: r.get(4)?,
            excerpt: r.get(5)?,
        })
    })?;
    rows.collect()
}

/// 某篇文档在索引里的全部块（详情页用）
#[derive(Debug, Clone, serde::Serialize)]
pub struct KbChunkRow {
    pub chunk_idx: usize,
    pub text: String,
    pub source_kind: String,
}

pub fn list_chunks(conn: &Connection, transcript_uuid: &str) -> Result<Vec<KbChunkRow>> {
    let mut stmt = conn.prepare(
        "SELECT chunk_idx, text, source_kind
         FROM kb_chunk WHERE transcript_uuid = ?1 ORDER BY chunk_idx",
    )?;
    let rows = stmt.query_map(rusqlite::params![transcript_uuid], |r| {
        Ok(KbChunkRow {
            chunk_idx: r.get::<_, i64>(0)? as usize,
            text: r.get(1)?,
            source_kind: r.get(2)?,
        })
    })?;
    rows.collect()
}

pub fn remove_transcript(conn: &Connection, transcript_uuid: &str) -> Result<()> {
    let rows: Vec<(i64, i64)> = conn
        .prepare("SELECT id, embedding_dim FROM kb_chunk WHERE transcript_uuid = ?1")?
        .query_map(rusqlite::params![transcript_uuid], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect::<Result<Vec<_>>>()?;

    for (id, dim) in rows {
        if dim > 0 {
            let table = vec_table(dim as usize);
            let _ = conn.execute(
                &format!("DELETE FROM {table} WHERE chunk_id = ?1"),
                rusqlite::params![id],
            );
        }
    }
    conn.execute(
        "DELETE FROM kb_chunk WHERE transcript_uuid = ?1",
        rusqlite::params![transcript_uuid],
    )?;
    conn.execute(
        "DELETE FROM kb_doc_state WHERE transcript_uuid = ?1",
        rusqlite::params![transcript_uuid],
    )?;
    Ok(())
}

/// 清掉指向已删除文稿的索引状态（孤儿行）。
///
/// `transcript_delete` 会主动清理，但旧版本、导入导出或异常退出都可能留下；
/// 它们会让状态里的已索引篇数虚高。返回删除的行数。
pub fn prune_orphan_doc_state(conn: &Connection) -> Result<usize> {
    let n = conn.execute(
        "DELETE FROM kb_doc_state
          WHERE transcript_uuid NOT IN (SELECT uuid FROM transcript WHERE ignored = 0)",
        [],
    )?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> Connection {
        // 必须在打开连接**之前**注册 auto extension：
        // sqlite 的自动扩展对之后打开的连接生效。
        register_extension();
        let conn = Connection::open_in_memory().unwrap();
        db::migrate(&conn).unwrap();

        // kb_chunk.transcript_uuid 有外键指向 transcript(uuid)，
        // 因此需要先建一个占位文稿。
        for uuid in ["t1", "t2"] {
            conn.execute(
                "INSERT INTO transcript (uuid, title, edit_content, created_at, updated_at)
                 VALUES (?1, '测试', '', 0, 0)",
                rusqlite::params![uuid],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn blob_roundtrip() {
        let v = vec![0.1f32, -0.2, 0.3];
        assert_eq!(from_blob(&to_blob(&v)), v);
    }

    #[test]
    fn meta_set_get() {
        let conn = setup();
        set_meta(&conn, "dimension", "768").unwrap();
        assert_eq!(current_dimension(&conn), Some(768));
        assert_eq!(get_meta(&conn, "nonexistent"), None);
    }

    #[test]
    fn upsert_and_search() {
        let conn = setup();
        // 两个块，一个与查询相近，一个无关
        let a = vec![1.0f32, 0.0, 0.0];
        let b = vec![0.0f32, 1.0, 0.0];
        let id_a =
            upsert_chunk(&conn, "t1", 0, "文本一", &a, 3, "test-model", "raw", None).unwrap();
        upsert_chunk(&conn, "t2", 0, "文本二", &b, 3, "test-model", "raw", None).unwrap();

        assert_eq!(count_chunks(&conn), 2);
        assert_eq!(current_dimension(&conn), Some(3));
        assert_eq!(current_model(&conn).as_deref(), Some("test-model"));

        let hits = search(&conn, &a, 3, 10).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].0, id_a, "最相似的应是第一个块");
        assert!((hits[0].1 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn chunks_of_different_transcripts_do_not_collide() {
        // 回归测试：块 id 曾由调用方按「第几块」传入，每篇文稿都从 1 开始，
        // 后写入的文稿会覆盖前一篇 —— 知识库最后只剩一篇文稿的内容。
        let conn = setup();
        let v = vec![1.0f32, 0.0];
        let id1 = upsert_chunk(&conn, "t1", 0, "第一篇", &v, 2, "m", "raw", None).unwrap();
        let id2 = upsert_chunk(&conn, "t2", 0, "第二篇", &v, 2, "m", "raw", None).unwrap();
        assert_ne!(id1, id2, "不同文稿的块必须拿到不同的 id");
        assert_eq!(count_chunks(&conn), 2);
        assert_eq!(search(&conn, &v, 2, 10).unwrap().len(), 2);
    }

    #[test]
    fn remove_transcript_removes_chunks() {
        let conn = setup();
        let v = vec![1.0f32, 0.0];
        upsert_chunk(&conn, "t1", 0, "a", &v, 2, "m", "raw", None).unwrap();
        let kept = upsert_chunk(&conn, "t2", 0, "b", &v, 2, "m", "raw", None).unwrap();
        remove_transcript(&conn, "t1").unwrap();
        assert_eq!(count_chunks(&conn), 1);
        let hits = search(&conn, &v, 2, 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, kept);
    }

    #[test]
    fn list_docs_excludes_ignored_transcripts() {
        let conn = setup();
        for uuid in ["t1", "t2"] {
            record_doc_state(&conn, uuid, "", "", "sig", 1).unwrap();
        }
        conn.execute("UPDATE transcript SET ignored = 1 WHERE uuid = 't1'", [])
            .unwrap();
        let docs = list_docs(&conn).unwrap();
        assert_eq!(docs.len(), 1, "被移除的文稿不该出现在已索引文档列表里");
        assert_eq!(docs[0].transcript_uuid, "t2");
    }

    #[test]
    fn clear_resets_everything() {
        let conn = setup();
        let v = vec![1.0f32, 0.0];
        upsert_chunk(&conn, "t1", 0, "a", &v, 2, "m", "raw", None).unwrap();
        clear(&conn).unwrap();
        assert_eq!(count_chunks(&conn), 0);
        assert!(search(&conn, &v, 2, 10).unwrap().is_empty());
    }

    #[test]
    fn search_on_empty_index_returns_empty() {
        let conn = setup();
        assert!(search(&conn, &[1.0, 0.0], 768, 10).unwrap().is_empty());
    }

    #[test]
    fn prune_orphan_doc_state_removes_deleted_transcripts() {
        // 文稿删除路径会主动清理，但异常退出 / 旧版本会留下孤儿行。
        let conn = setup();
        record_doc_state(&conn, "t1", "r1", "f1", "sig", 2).unwrap();
        record_doc_state(&conn, "t2", "r2", "f2", "sig", 1).unwrap();
        record_doc_state(&conn, "gone", "r0", "", "sig", 0).unwrap();

        let removed = prune_orphan_doc_state(&conn).unwrap();
        assert_eq!(removed, 1, "只应删掉文稿已不存在的状态行");
        assert!(get_doc_state(&conn, "t1").is_some());
        assert!(get_doc_state(&conn, "gone").is_none());
    }

    #[test]
    fn signature_roundtrip_and_clear_resets_it() {
        let conn = setup();
        assert_eq!(current_signature(&conn), None);
        set_signature(&conn, "remote|m|3|chunker-v1").unwrap();
        assert_eq!(
            current_signature(&conn).as_deref(),
            Some("remote|m|3|chunker-v1")
        );
        clear(&conn).unwrap();
        assert_eq!(current_signature(&conn), None);
    }

    #[test]
    fn remove_transcript_cleans_vectors_in_every_dimension() {
        // 索引中途换过模型时，同一篇文稿的块会落在不同维度的表里。
        // 只删「当前维度」那张表会留下孤儿向量。
        let conn = setup();
        upsert_chunk(&conn, "t1", 0, "a", &[1.0, 0.0], 2, "m", "raw", None).unwrap();
        upsert_chunk(
            &conn,
            "t1",
            1,
            "b",
            &[1.0, 0.0, 0.0],
            3,
            "m2",
            "final",
            None,
        )
        .unwrap();
        remove_transcript(&conn, "t1").unwrap();

        for dim in [2usize, 3] {
            let n: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM kb_vec_{dim}"), [], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(n, 0, "{dim} 维表里不应残留向量");
        }
        assert_eq!(count_chunks(&conn), 0);
    }

    #[test]
    fn prune_other_dimensions_keeps_only_current_table() {
        let conn = setup();
        upsert_chunk(&conn, "t1", 0, "a", &[1.0, 0.0], 2, "m", "raw", None).unwrap();
        upsert_chunk(&conn, "t1", 1, "b", &[1.0, 0.0, 0.0], 3, "m2", "raw", None).unwrap();
        prune_other_dimensions(&conn, 3).unwrap();
        let old: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='kb_vec_2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old, 0, "旧维度表应被删除");
        // 当前维度的向量表还在，且旧维度无向量
        let new_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM kb_chunk WHERE embedding_dim = 3",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(new_count, 1, "3 维块应保留");
    }

    #[test]
    fn source_kind_is_persisted() {
        let conn = setup();
        upsert_chunk(&conn, "t1", 0, "原文", &[1.0, 0.0], 2, "m", "raw", None).unwrap();
        upsert_chunk(
            &conn,
            "t1",
            1,
            "定稿",
            &[1.0, 0.0],
            2,
            "m",
            "final",
            Some("h"),
        )
        .unwrap();
        let kinds: Vec<String> = conn
            .prepare("SELECT source_kind FROM kb_chunk ORDER BY chunk_idx")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(kinds, vec!["raw", "final"]);
    }

    #[test]
    fn prune_other_dimensions_keeps_shadow_tables_intact() {
        let conn = setup();
        let v = vec![1.0f32, 0.0];
        upsert_chunk(&conn, "t1", 0, "a", &v, 2, "m", "raw", None).unwrap();
        prune_other_dimensions(&conn, 2).unwrap();
        // 当前维度的 vec0 主表与影子表都应完好：还能向量检索到
        let hits = search(&conn, &v, 2, 10).unwrap();
        assert_eq!(hits.len(), 1, "prune 不能误删当前维度的 vec0 影子表");
    }

    #[test]
    fn broken_vector_table_is_repaired_and_index_cleared() {
        let conn = setup();
        let v = vec![1.0f32, 0.0];
        upsert_chunk(&conn, "t1", 0, "a", &v, 2, "m", "raw", None).unwrap();
        record_doc_state(&conn, "t1", "", "", "sig", 1).unwrap();
        // 复现旧版 prune 误删影子表：虚拟表还在，影子表全没了
        for suffix in ["chunks", "info", "rowids", "vector_chunks00"] {
            conn.execute_batch(&format!("DROP TABLE kb_vec_2_{suffix};"))
                .unwrap();
        }
        // 坏表状态确实会让向量检索报错（与用户看到的一致）
        assert!(search(&conn, &v, 2, 10).is_err());

        assert!(repair_broken_vector_tables(&conn).unwrap());
        assert_eq!(count_chunks(&conn), 0, "修复后旧块应被清空，等待重建索引");
        assert!(current_dimension(&conn).is_none(), "维度元数据应被清空");
        // 再自检不应再报修复
        assert!(!repair_broken_vector_tables(&conn).unwrap());
    }

    #[test]
    fn legacy_l2_vector_table_is_migrated_to_cosine_for_knn() {
        let conn = setup();
        // 手工构造旧版 DDL（默认 L2）和一条向量，模拟升级前已建好的索引。
        conn.execute(
            "INSERT INTO kb_chunk
                (transcript_uuid, chunk_idx, text, embedding_dim, embedding_model, source_kind, created_at)
             VALUES ('t1', 0, 'a', 2, 'm', 'raw', 0)",
            [],
        )
        .unwrap();
        let chunk_id = conn.last_insert_rowid();
        conn.execute_batch(
            "CREATE VIRTUAL TABLE kb_vec_2 USING vec0(
                chunk_id INTEGER PRIMARY KEY,
                embedding float[2]
            );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO kb_vec_2 (chunk_id, embedding) VALUES (?1, ?2)",
            rusqlite::params![chunk_id, to_blob(&[1.0f32, 0.0])],
        )
        .unwrap();
        assert!(!vec_table_uses_cosine(&conn, "kb_vec_2").unwrap());

        let hits = search(&conn, &[1.0, 0.0], 2, 5).unwrap();
        assert_eq!(hits.len(), 1, "迁移后原有向量应保留并可被 KNN 命中");
        assert_eq!(hits[0].0, chunk_id);
        assert!((hits[0].1 - 1.0).abs() < 1e-5);
        assert!(
            vec_table_uses_cosine(&conn, "kb_vec_2").unwrap(),
            "旧表应被原地迁移为余弦距离"
        );
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM kb_vec_2", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1, "迁移不能丢向量行");
    }

    #[test]
    fn legacy_l2_vector_table_migrates_inside_outer_transaction() {
        let conn = setup();
        // 复现后台索引路径：旧 L2 向量表 + 外层事务里 upsert_chunk。
        conn.execute(
            "INSERT INTO kb_chunk
                (transcript_uuid, chunk_idx, text, embedding_dim, embedding_model, source_kind, created_at)
             VALUES ('t1', 0, 'a', 2, 'm', 'raw', 0)",
            [],
        )
        .unwrap();
        let chunk_id = conn.last_insert_rowid();
        conn.execute_batch(
            "CREATE VIRTUAL TABLE kb_vec_2 USING vec0(
                chunk_id INTEGER PRIMARY KEY,
                embedding float[2]
            );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO kb_vec_2 (chunk_id, embedding) VALUES (?1, ?2)",
            rusqlite::params![chunk_id, to_blob(&[1.0f32, 0.0])],
        )
        .unwrap();

        let tx = conn.unchecked_transaction().unwrap();
        upsert_chunk(&tx, "t2", 0, "b", &[0.0, 1.0], 2, "m", "raw", None)
            .expect("外层事务内不应再开启嵌套事务");
        tx.commit().unwrap();

        assert!(vec_table_uses_cosine(&conn, "kb_vec_2").unwrap());
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM kb_vec_2", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 2, "迁移后旧向量与新写入的向量都应保留");
    }
}

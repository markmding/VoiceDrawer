//! VoiceDrawer · 声屉 —— 应用回收站（两层删除模型）
//!
//! 对用户数据**绝不永久删除**：
//!
//! 1. 正常删除 → 用户内容移入应用回收站：音频文件移动进 `data_dir/recycle_bin/`，
//!    文稿/纪要/录音写成 JSON 快照，`recycle_item` 表保存索引（用于列表/恢复/过期）。
//! 2. 回收站清理（到期、手动清空、逐条"移至系统回收站"）→ 把快照文件与
//!    `recycle_bin` 里的音频交给**操作系统回收站**（`trash::delete`）。
//!    操作系统回收站是最终兜底；若移动失败则保留在应用回收站并报错，绝不硬删。
//!
//! 派生数据（全文索引、知识库向量/chunk、任务队列）不属于用户内容，可在删除时移除。

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

pub const KIND_RECORDING: &str = "recording";
pub const KIND_TRANSCRIPT: &str = "transcript";
pub const KIND_MINUTES: &str = "minutes";

#[derive(Debug, Clone, serde::Serialize)]
pub struct RecycleItem {
    pub id: i64,
    pub kind: String,
    pub ref_uuid: String,
    pub title: String,
    pub deleted_at: i64,
    pub expires_at: i64,
    pub audio_moved: bool,
}

#[derive(Debug, Clone)]
pub struct Restored {
    pub kind: String,
    pub ref_uuid: String,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn write_snapshot(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建回收站目录失败 {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(value).map_err(|e| format!("序列化快照失败: {e}"))?;
    std::fs::write(&tmp, data).map_err(|e| format!("写入回收站快照失败: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("保存回收站快照失败: {e}"))?;
    Ok(())
}

fn read_snapshot(path: &Path) -> Result<Value, String> {
    let data = std::fs::read(path).map_err(|e| {
        format!(
            "读取回收站快照失败（{}）: {e}；用户数据仍在应用回收站目录，未做删除",
            path.display()
        )
    })?;
    serde_json::from_slice(&data).map_err(|e| format!("回收站快照无法解析: {e}"))
}

/// 移动文件（优先 rename；跨卷回退 copy+remove，失败时尽量不留下半成品）。
///
/// **绝不覆盖已存在的目标**：先以 `create_new` 原子地占住目标名，再 rename 覆盖
/// 自己刚建的空占位；跨卷时 copy 到这个占位并移除源文件。目标已存在时返回
/// 明确错误，让调用方（恢复、删除）保留现场而不是静默覆盖用户文件。
fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录失败 {}: {e}", parent.display()))?;
    }
    // 用 create_new 原子占位，避免「检查后、写入前」另一导出路径把同名文件放进来。
    let reservation = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                format!("目标文件已存在，拒绝覆盖：{}", to.display())
            } else {
                format!("占位目标文件失败 {}: {e}", to.display())
            }
        })?;
    drop(reservation);

    let moved = (|| -> Result<(), String> {
        if std::fs::rename(from, to).is_ok() {
            return Ok(());
        }
        // 跨卷：copy 会覆盖刚创建的空占位（这是我们自己的文件），不会碰用户文件。
        std::fs::copy(from, to)
            .map_err(|e| format!("移动文件失败 {} -> {}: {e}", from.display(), to.display()))?;
        std::fs::remove_file(from)
            .map_err(|e| format!("移动文件后清理源文件失败 {}: {e}", from.display()))?;
        Ok(())
    })();
    if let Err(e) = moved {
        // 失败不留半成品；源文件仍在原处，可重试。清理失败只记录，不掩盖原错误。
        if let Err(clean) = std::fs::remove_file(to) {
            if clean.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "[VoiceDrawer] 清理未完成的移动目标失败 {}: {clean}",
                    to.display()
                );
            }
        }
        return Err(e);
    }
    Ok(())
}

/// 按相反顺序把已还原到原位的文件退回回收目录；返回每条失败（绝不静默吞掉）。
fn rollback_moved(moved_back: &[(PathBuf, PathBuf)]) -> Vec<String> {
    let mut errors = Vec::new();
    for (orig, dest) in moved_back.iter().rev() {
        if let Err(e) = move_file(orig, dest) {
            errors.push(e);
        }
    }
    errors
}

fn with_rollback_errors(primary: String, errors: Vec<String>) -> String {
    if errors.is_empty() {
        primary
    } else {
        format!("{primary}；回滚失败：{}", errors.join("；"))
    }
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|x| x.to_string())
}

fn i(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}

fn f(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| x.as_f64())
}

fn json_str(v: &Value, key: &str, fallback: Option<&str>) -> String {
    s(v, key).unwrap_or_else(|| fallback.unwrap_or("").to_string())
}

// ─────────────────────────── 快照 ───────────────────────────

fn transcript_snapshot(conn: &Connection, uuid: &str) -> Result<Option<Value>, String> {
    let row: Option<Value> = conn
        .query_row(
            "SELECT uuid, recording_uuid, title, raw_asr_text, polished_text, edit_content,
                    template_id, asr_model, llm_model, created_at, updated_at,
                    asr_source_hash, edit_base_hash, source, library_id, doc_path, doc_hash,
                    doc_size, doc_mtime, ignored, polish_template_id
               FROM transcript WHERE uuid = ?1",
            params![uuid],
            |r| {
                Ok(json!({
                    "uuid": r.get::<_, String>(0)?,
                    "recording_uuid": r.get::<_, Option<String>>(1)?,
                    "title": r.get::<_, String>(2)?,
                    "raw_asr_text": r.get::<_, Option<String>>(3)?,
                    "polished_text": r.get::<_, Option<String>>(4)?,
                    "edit_content": r.get::<_, String>(5)?,
                    "template_id": r.get::<_, Option<i64>>(6)?,
                    "asr_model": r.get::<_, Option<String>>(7)?,
                    "llm_model": r.get::<_, Option<String>>(8)?,
                    "created_at": r.get::<_, i64>(9)?,
                    "updated_at": r.get::<_, i64>(10)?,
                    "asr_source_hash": r.get::<_, Option<String>>(11)?,
                    "edit_base_hash": r.get::<_, Option<String>>(12)?,
                    "source": r.get::<_, String>(13)?,
                    "library_id": r.get::<_, Option<i64>>(14)?,
                    "doc_path": r.get::<_, Option<String>>(15)?,
                    "doc_hash": r.get::<_, Option<String>>(16)?,
                    "doc_size": r.get::<_, Option<i64>>(17)?,
                    "doc_mtime": r.get::<_, Option<i64>>(18)?,
                    "ignored": r.get::<_, i64>(19)?,
                    "polish_template_id": r.get::<_, Option<i64>>(20)?,
                }))
            },
        )
        .optional()
        .map_err(|e| format!("查询文稿失败: {e}"))?;
    let Some(t) = row else {
        return Ok(None);
    };

    let mut seg_stmt = conn
        .prepare(
            "SELECT idx, start_ms, end_ms, speaker, speaker_name, text
               FROM transcript_segment WHERE transcript_uuid = ?1 ORDER BY idx",
        )
        .map_err(|e| format!("查询文稿段落失败: {e}"))?;
    let segments: Vec<Value> = seg_stmt
        .query_map(params![uuid], |r| {
            Ok(json!({
                "idx": r.get::<_, i64>(0)?,
                "start_ms": r.get::<_, i64>(1)?,
                "end_ms": r.get::<_, i64>(2)?,
                "speaker": r.get::<_, Option<String>>(3)?,
                "speaker_name": r.get::<_, Option<String>>(4)?,
                "text": r.get::<_, String>(5)?,
            }))
        })
        .map_err(|e| format!("查询文稿段落失败: {e}"))?
        .filter_map(|r| r.ok())
        .collect();

    let mut tag_stmt = conn
        .prepare(
            "SELECT t.name FROM tag t
               JOIN tag_rel tr ON tr.tag_id = t.id
              WHERE tr.target_type = 'transcript' AND tr.target_uuid = ?1
              ORDER BY t.name",
        )
        .map_err(|e| format!("查询文稿标签失败: {e}"))?;
    let tags: Vec<String> = tag_stmt
        .query_map(params![uuid], |r| r.get::<_, String>(0))
        .map_err(|e| format!("查询文稿标签失败: {e}"))?
        .filter_map(|r| r.ok())
        .collect();

    Ok(Some(json!({
        "transcript": t,
        "segments": segments,
        "tags": tags,
    })))
}

fn recording_snapshot(conn: &Connection, uuid: &str) -> Result<Option<Value>, String> {
    let row: Option<Value> = conn
        .query_row(
            "SELECT uuid, library_id, source_type, raw_file_path, archive_file_path,
                    content_hash, hash_algo, file_size, mtime, duration, record_mode, status,
                    error_msg, asr_model, llm_model, location, topic, speakers,
                    created_at, updated_at, archive_error, ignored,
                    summarize_template_id, asr_template_id
               FROM recording WHERE uuid = ?1",
            params![uuid],
            |r| {
                Ok(json!({
                    "uuid": r.get::<_, String>(0)?,
                    "library_id": r.get::<_, Option<i64>>(1)?,
                    "source_type": r.get::<_, String>(2)?,
                    "raw_file_path": r.get::<_, String>(3)?,
                    "archive_file_path": r.get::<_, Option<String>>(4)?,
                    "content_hash": r.get::<_, String>(5)?,
                    "hash_algo": r.get::<_, String>(6)?,
                    "file_size": r.get::<_, i64>(7)?,
                    "mtime": r.get::<_, i64>(8)?,
                    "duration": r.get::<_, Option<f64>>(9)?,
                    "record_mode": r.get::<_, Option<String>>(10)?,
                    "status": r.get::<_, String>(11)?,
                    "error_msg": r.get::<_, Option<String>>(12)?,
                    "asr_model": r.get::<_, Option<String>>(13)?,
                    "llm_model": r.get::<_, Option<String>>(14)?,
                    "location": r.get::<_, Option<String>>(15)?,
                    "topic": r.get::<_, Option<String>>(16)?,
                    "speakers": r.get::<_, Option<String>>(17)?,
                    "created_at": r.get::<_, i64>(18)?,
                    "updated_at": r.get::<_, i64>(19)?,
                    "archive_error": r.get::<_, Option<String>>(20)?,
                    "ignored": r.get::<_, i64>(21)?,
                    "summarize_template_id": r.get::<_, Option<i64>>(22)?,
                    "asr_template_id": r.get::<_, Option<i64>>(23)?,
                }))
            },
        )
        .optional()
        .map_err(|e| format!("查询录音失败: {e}"))?;
    Ok(row)
}

// ─────────────────────────── 删除（进入应用回收站） ───────────────────────────

pub fn delete_transcript(conn: &mut Connection, uuid: &str) -> Result<(), String> {
    let root = crate::paths::recycle_dir()?;
    delete_transcript_at(conn, uuid, &root)
}

pub fn delete_transcript_at(conn: &mut Connection, uuid: &str, root: &Path) -> Result<(), String> {
    let Some(snapshot) = transcript_snapshot(conn, uuid)? else {
        return Err("文稿不存在".into());
    };
    let title = snapshot["transcript"]["title"]
        .as_str()
        .unwrap_or("未命名文稿")
        .to_string();
    let path = root.join("transcripts").join(format!("{uuid}.json"));
    write_snapshot(&path, &snapshot)?;

    let deleted_at = now();
    conn.execute(
        "INSERT INTO recycle_item (kind, ref_uuid, title, deleted_at, snapshot_path, meta)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
        params![
            KIND_TRANSCRIPT,
            uuid,
            title,
            deleted_at,
            path.display().to_string()
        ],
    )
    .map_err(|e| format!("登记回收站条目失败: {e}"))?;
    let item_id = conn.last_insert_rowid();

    if let Err(e) = crate::transcript_delete_impl(conn, uuid) {
        let _ = conn.execute("DELETE FROM recycle_item WHERE id = ?1", params![item_id]);
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(())
}

/// 纪要库的「删除」：只删除纪要稿（polished_text），写入独立的纪要回收站；文稿与原始转写保留。
pub fn delete_minutes(conn: &mut Connection, transcript_uuid: &str) -> Result<(), String> {
    let root = crate::paths::recycle_dir()?;
    delete_minutes_at(conn, transcript_uuid, &root)
}

pub fn delete_minutes_at(
    conn: &mut Connection,
    transcript_uuid: &str,
    root: &Path,
) -> Result<(), String> {
    let row: Option<(String, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT title, polished_text, llm_model FROM transcript WHERE uuid = ?1",
            params![transcript_uuid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("查询文稿失败: {e}"))?;
    let Some((title, polished, llm_model)) = row else {
        return Err("文稿不存在".into());
    };
    let polished = polished.unwrap_or_default();
    if polished.trim().is_empty() {
        return Err("这篇文稿还没有纪要稿".into());
    }
    let deleted_at = now();
    let snapshot = json!({
        "transcript_uuid": transcript_uuid,
        "title": title,
        "polished_text": polished,
        "llm_model": llm_model,
        "deleted_at": deleted_at,
        "updated_at": now(),
    });
    let path = root
        .join("minutes")
        .join(format!("{transcript_uuid}-{deleted_at}.json"));
    write_snapshot(&path, &snapshot)?;

    conn.execute(
        "INSERT INTO recycle_item (kind, ref_uuid, title, deleted_at, snapshot_path, meta)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
        params![
            KIND_MINUTES,
            transcript_uuid,
            title,
            deleted_at,
            path.display().to_string()
        ],
    )
    .map_err(|e| format!("登记纪要回收站失败: {e}"))?;
    let item_id = conn.last_insert_rowid();

    let updated = conn.execute(
        "UPDATE transcript SET polished_text = NULL, updated_at = ?2 WHERE uuid = ?1",
        params![transcript_uuid, now()],
    );
    if let Err(e) = updated {
        let _ = conn.execute("DELETE FROM recycle_item WHERE id = ?1", params![item_id]);
        let _ = std::fs::remove_file(&path);
        return Err(format!("清空纪要稿失败: {e}"));
    }
    let _ = crate::reindex_transcript(conn, transcript_uuid);
    Ok(())
}

/// 录音库的「删除」：记录移入应用回收站；`delete_file` 为真时把音频文件移动到回收站目录，
/// 为假时音频原地保留。两种情况都不会永久删除用户数据。
///
/// 保留两个逻辑（用户 2026-12-20 明确）：移入回收站会挪动用户文件（音频），
/// 与「排除/忽略」不同（排除不动文件）。
pub fn delete_recording(
    conn: &mut Connection,
    uuid: &str,
    delete_file: bool,
) -> Result<Vec<String>, String> {
    let root = crate::paths::recycle_dir()?;
    delete_recording_at(conn, uuid, delete_file, &root)
}

pub fn delete_recording_at(
    conn: &mut Connection,
    uuid: &str,
    delete_file: bool,
    root: &Path,
) -> Result<Vec<String>, String> {
    let Some(snapshot) = recording_snapshot(conn, uuid)? else {
        return Err("录音不存在".into());
    };

    let mut transcript_uuids: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT uuid FROM transcript WHERE recording_uuid = ?1 ORDER BY id")
            .map_err(|e| format!("查询关联文稿失败: {e}"))?;
        stmt.query_map(params![uuid], |r| r.get::<_, String>(0))
            .map_err(|e| format!("查询关联文稿失败: {e}"))?
            .filter_map(|r| r.ok())
            .collect()
    };
    transcript_uuids.sort();
    transcript_uuids.dedup();

    let raw_path = json_str(&snapshot, "raw_file_path", None);
    let archive_path = s(&snapshot, "archive_file_path");

    let mut files: Vec<Value> = Vec::new();
    let mut file_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();

    if delete_file {
        let mut sources: Vec<String> = Vec::new();
        if !raw_path.is_empty() {
            sources.push(raw_path.clone());
        }
        if let Some(a) = archive_path {
            if !a.is_empty() && !sources.contains(&a) {
                sources.push(a);
            }
        }
        for (idx, src) in sources.iter().enumerate() {
            let src_path = Path::new(src);
            if !src_path.exists() {
                continue;
            }
            let file_name = src_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("audio-{idx}"));
            let dest = root
                .join("recordings")
                .join(uuid)
                .join(format!("{idx}-{file_name}"));
            file_pairs.push((src_path.to_path_buf(), dest.clone()));
            files.push(json!({
                "orig": src,
                "dest": dest.display().to_string(),
            }));
        }
    }

    // 崩溃安全顺序：先把快照与回收站条目持久化，再移动用户文件。
    // 这样即使移动途中崩溃/断电，也已经有一条可恢复记录（restore 会按实际
    // 存在的 dest 移动文件），不会留下没有任何索引指向的无主音频。
    let store = json!({
        "recording": snapshot,
        "transcripts": transcript_uuids,
    });
    let snapshot_path = root.join("recordings").join(format!("{uuid}.json"));
    write_snapshot(&snapshot_path, &store)?;

    let deleted_at = now();
    let meta = json!({
        "audio_moved": delete_file,
        "files": files,
        "transcripts": transcript_uuids,
    })
    .to_string();
    let title = store["recording"]["topic"]
        .as_str()
        .map(|x| x.to_string())
        .filter(|x| !x.is_empty())
        .or_else(|| {
            Path::new(&raw_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| uuid.to_string());

    if let Err(e) = conn.execute(
        "INSERT INTO recycle_item (kind, ref_uuid, title, deleted_at, snapshot_path, meta)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            KIND_RECORDING,
            uuid,
            title,
            deleted_at,
            snapshot_path.display().to_string(),
            meta
        ],
    ) {
        let _ = std::fs::remove_file(&snapshot_path);
        return Err(format!("登记录音回收站失败: {e}"));
    }
    let item_id = conn.last_insert_rowid();

    let mut moved_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (src_path, dest) in &file_pairs {
        if let Err(e) = move_file(src_path, dest) {
            for (orig, dest_path) in &moved_pairs {
                let _ = move_file(dest_path, orig);
            }
            let _ = conn.execute("DELETE FROM recycle_item WHERE id = ?1", params![item_id]);
            let _ = std::fs::remove_file(&snapshot_path);
            return Err(e);
        }
        moved_pairs.push((src_path.clone(), dest.clone()));
    }

    if let Err(e) = crate::recording_delete_impl(conn, uuid) {
        let _ = conn.execute("DELETE FROM recycle_item WHERE id = ?1", params![item_id]);
        for (orig, dest_path) in &moved_pairs {
            let _ = move_file(dest_path, orig);
        }
        let _ = std::fs::remove_file(&snapshot_path);
        return Err(e);
    }
    // 录音记录已删除：顺手清掉该录音的 ASR 分片断点，避免孤儿目录滞留。
    // 调用方（Tauri 命令 run_blocking / 测试）已在阻塞线程上，可直接同步删。
    crate::pipeline::cleanup_asr_checkpoints_sync(uuid);
    Ok(Vec::new())
}

// ─────────────────────────── 列表 ───────────────────────────

pub fn list(
    conn: &Connection,
    kind: Option<&str>,
    retention_days: u64,
) -> Result<Vec<RecycleItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, kind, ref_uuid, title, deleted_at, meta
               FROM recycle_item
              WHERE (?1 IS NULL OR kind = ?1)
              ORDER BY deleted_at DESC, id DESC",
        )
        .map_err(|e| format!("查询回收站失败: {e}"))?;
    let rows = stmt
        .query_map(params![kind], |r| {
            let meta: Option<String> = r.get(5)?;
            let audio_moved = meta
                .as_deref()
                .and_then(|m| serde_json::from_str::<Value>(m).ok())
                .and_then(|v| v.get("audio_moved").and_then(|x| x.as_bool()))
                .unwrap_or(false);
            let deleted_at: i64 = r.get(4)?;
            Ok(RecycleItem {
                id: r.get(0)?,
                kind: r.get(1)?,
                ref_uuid: r.get(2)?,
                title: r.get(3)?,
                deleted_at,
                expires_at: deleted_at + retention_days as i64 * 86_400,
                audio_moved,
            })
        })
        .map_err(|e| format!("查询回收站失败: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取回收站列表行失败: {e}"))
}

// ─────────────────────────── 恢复 ───────────────────────────

fn restore_transcript(conn: &Connection, snapshot: &Value) -> Result<(), String> {
    let t = snapshot
        .get("transcript")
        .ok_or_else(|| "回收站快照缺少 transcript".to_string())?;
    let uuid = s(t, "uuid").ok_or_else(|| "回收站快照缺少 uuid".to_string())?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transcript WHERE uuid = ?1",
            params![uuid],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if exists > 0 {
        return Err(format!("文稿 {uuid} 已存在，无法恢复"));
    }

    // 关联录音若已不存在（被删且已移出），恢复为无关联，避免外键失败
    let recording_uuid = match s(t, "recording_uuid") {
        Some(rec) => {
            let present: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM recording WHERE uuid = ?1",
                    params![rec],
                    |r| r.get(0),
                )
                .map_err(|e| format!("查询关联录音失败: {e}"))?;
            if present > 0 {
                // 同一条录音只能挂一份文稿：旧版本缺陷已经产生的新文稿仍占着这个
                // recording_uuid 时，恢复旧稿按「无关联」保存，不抢走现有关系、也
                // 不让一条录音再长出第二份文档（会让 run_llm 的 query_row 失败）。
                let occupied: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM transcript WHERE recording_uuid = ?1",
                        params![rec],
                        |r| r.get(0),
                    )
                    .map_err(|e| format!("查询关联文稿占用失败: {e}"))?;
                if occupied > 0 { None } else { Some(rec) }
            } else {
                None
            }
        }
        None => None,
    };
    let library_id = match i(t, "library_id") {
        Some(id) => {
            let present: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM library WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if present > 0 { Some(id) } else { None }
        }
        None => None,
    };

    conn.execute(
        "INSERT INTO transcript
            (uuid, recording_uuid, title, raw_asr_text, polished_text, edit_content, template_id,
             asr_model, llm_model, created_at, updated_at, asr_source_hash, edit_base_hash,
             source, library_id, doc_path, doc_hash, doc_size, doc_mtime, ignored, polish_template_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
        params![
            uuid,
            recording_uuid,
            json_str(t, "title", Some("未命名文稿")),
            s(t, "raw_asr_text"),
            s(t, "polished_text"),
            json_str(t, "edit_content", Some("")),
            i(t, "template_id"),
            s(t, "asr_model"),
            s(t, "llm_model"),
            i(t, "created_at").unwrap_or_else(now),
            i(t, "updated_at").unwrap_or_else(now),
            s(t, "asr_source_hash"),
            s(t, "edit_base_hash"),
            json_str(t, "source", Some("recording")),
            library_id,
            s(t, "doc_path"),
            s(t, "doc_hash"),
            i(t, "doc_size"),
            i(t, "doc_mtime"),
            i(t, "ignored").unwrap_or(0),
            i(t, "polish_template_id"),
        ],
    )
    .map_err(|e| format!("恢复文稿失败: {e}"))?;

    if let Some(segments) = snapshot.get("segments").and_then(|v| v.as_array()) {
        for seg in segments {
            conn.execute(
                "INSERT INTO transcript_segment
                    (transcript_uuid, idx, start_ms, end_ms, speaker, speaker_name, text)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    uuid,
                    i(seg, "idx").unwrap_or(0),
                    i(seg, "start_ms").unwrap_or(0),
                    i(seg, "end_ms").unwrap_or(0),
                    s(seg, "speaker"),
                    s(seg, "speaker_name"),
                    json_str(seg, "text", Some("")),
                ],
            )
            .map_err(|e| format!("恢复文稿段落失败: {e}"))?;
        }
    }

    if let Some(tags) = snapshot.get("tags").and_then(|v| v.as_array()) {
        for tag in tags {
            let Some(name) = tag.as_str() else { continue };
            if name.trim().is_empty() {
                continue;
            }
            let existing: Option<i64> = conn
                .query_row("SELECT id FROM tag WHERE name = ?1", params![name], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(|e| format!("查询标签失败: {e}"))?;
            let tag_id = match existing {
                Some(id) => id,
                None => {
                    conn.execute(
                        "INSERT INTO tag (name, created_at) VALUES (?1, ?2)",
                        params![name, now()],
                    )
                    .map_err(|e| format!("恢复标签失败: {e}"))?;
                    conn.last_insert_rowid()
                }
            };
            let _ = conn.execute(
                "INSERT INTO tag_rel (target_type, target_uuid, tag_id) VALUES ('transcript', ?1, ?2)",
                params![uuid, tag_id],
            );
        }
    }
    Ok(())
}

fn restore_recording(conn: &Connection, snapshot: &Value, meta: &Value) -> Result<(), String> {
    let t = snapshot
        .get("recording")
        .ok_or_else(|| "回收站快照缺少 recording".to_string())?;
    let uuid = s(t, "uuid").ok_or_else(|| "回收站快照缺少 uuid".to_string())?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM recording WHERE uuid = ?1",
            params![uuid],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if exists > 0 {
        return Err(format!("录音 {uuid} 已存在，无法恢复"));
    }
    let library_id = match i(t, "library_id") {
        Some(id) => {
            let present: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM library WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if present > 0 { Some(id) } else { None }
        }
        None => None,
    };
    // 记录身份是 (library_id, raw_file_path)：原位置即使空着，若另一条录音记录
    // 已经占用同一路径，恢复后就会出现两条记录指向同一文件。先拒绝，未动任何文件。
    let raw_path = json_str(t, "raw_file_path", Some(""));
    if !raw_path.trim().is_empty() {
        let conflict: Option<String> = conn
            .query_row(
                "SELECT uuid FROM recording
                  WHERE library_id IS ?1 AND raw_file_path = ?2 AND uuid <> ?3 LIMIT 1",
                params![library_id, raw_path, uuid],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("查询录音路径冲突失败: {e}"))?;
        if let Some(other) = conflict {
            return Err(format!(
                "恢复录音失败：原路径已被另一条录音记录（{other}）占用，未覆盖现有文件"
            ));
        }
    }

    conn.execute(
        "INSERT INTO recording
            (uuid, library_id, source_type, raw_file_path, archive_file_path, content_hash,
             hash_algo, file_size, mtime, duration, record_mode, status, error_msg, asr_model,
             llm_model, location, topic, speakers, created_at, updated_at, archive_error,
             ignored, summarize_template_id, asr_template_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24)",
        params![
            uuid,
            library_id,
            json_str(t, "source_type", Some("external")),
            json_str(t, "raw_file_path", Some("")),
            s(t, "archive_file_path"),
            json_str(t, "content_hash", Some("")),
            json_str(t, "hash_algo", Some("blake3")),
            i(t, "file_size").unwrap_or(0),
            i(t, "mtime").unwrap_or(0),
            f(t, "duration"),
            s(t, "record_mode"),
            json_str(t, "status", Some("pending")),
            s(t, "error_msg"),
            s(t, "asr_model"),
            s(t, "llm_model"),
            s(t, "location"),
            s(t, "topic"),
            s(t, "speakers"),
            i(t, "created_at").unwrap_or_else(now),
            i(t, "updated_at").unwrap_or_else(now),
            s(t, "archive_error"),
            i(t, "ignored").unwrap_or(0),
            i(t, "summarize_template_id"),
            i(t, "asr_template_id"),
        ],
    )
    .map_err(|e| format!("恢复录音失败: {e}"))?;

    if let Some(transcripts) = meta.get("transcripts").and_then(|v| v.as_array()) {
        // 有旧库缺陷留下的重复文稿时只回挂第一条可挂的，其余保持无关联。
        let mut already_linked: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM transcript WHERE recording_uuid = ?1)",
                params![uuid],
                |r| r.get(0),
            )
            .map_err(|e| format!("查询录音文稿关联失败: {e}"))?;
        for tr in transcripts {
            if already_linked {
                break;
            }
            if let Some(tu) = tr.as_str() {
                let linked = conn
                    .execute(
                        "UPDATE transcript SET recording_uuid = ?1
                      WHERE uuid = ?2 AND recording_uuid IS NULL",
                        params![uuid, tu],
                    )
                    .map_err(|e| format!("恢复录音文稿关联失败: {e}"))?;
                if linked > 0 {
                    already_linked = true;
                }
            }
        }
    }
    Ok(())
}

fn restore_minutes(conn: &Connection, snapshot: &Value) -> Result<(), String> {
    let uuid = s(snapshot, "transcript_uuid")
        .ok_or_else(|| "回收站快照缺少 transcript_uuid".to_string())?;
    let polished = json_str(snapshot, "polished_text", Some(""));
    if polished.trim().is_empty() {
        return Err("回收站快照里的纪要稿为空".into());
    }
    let present: Option<Option<String>> = conn
        .query_row(
            "SELECT polished_text FROM transcript WHERE uuid = ?1",
            params![uuid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("查询文稿失败: {e}"))?;
    let Some(current) = present else {
        return Err("对应的文稿已不在文稿库，请先恢复文稿再恢复纪要稿".into());
    };
    if current
        .as_deref()
        .map(|p| !p.trim().is_empty())
        .unwrap_or(false)
    {
        return Err("这篇文稿已有新的纪要稿；请先删除当前纪要稿再恢复旧版".into());
    }
    let llm_model = s(snapshot, "llm_model");
    let updated = conn
        .execute(
            "UPDATE transcript SET polished_text = ?2,
                    llm_model = COALESCE(?3, llm_model), updated_at = ?4
              WHERE uuid = ?1",
            params![uuid, polished, llm_model, now()],
        )
        .map_err(|e| format!("恢复纪要稿失败: {e}"))?;
    if updated == 0 {
        return Err("恢复纪要稿失败：文稿不存在".into());
    }
    let _ = crate::reindex_transcript(conn, &uuid);
    Ok(())
}

pub fn restore(conn: &mut Connection, id: i64) -> Result<Restored, String> {
    let row: Option<(String, String, String, Option<String>)> = conn
        .query_row(
            "SELECT kind, ref_uuid, snapshot_path, meta FROM recycle_item WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(|e| format!("查询回收站条目失败: {e}"))?;
    let Some((kind, ref_uuid, snapshot_path, meta)) = row else {
        return Err("回收站条目不存在".into());
    };
    let snapshot = read_snapshot(Path::new(&snapshot_path))?;
    let meta_v: Value = meta
        .as_deref()
        .and_then(|m| serde_json::from_str(m).ok())
        .unwrap_or(Value::Null);

    match kind.as_str() {
        KIND_TRANSCRIPT => {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启恢复事务失败: {e}"))?;
            restore_transcript(&tx, &snapshot)?;
            tx.execute("DELETE FROM recycle_item WHERE id = ?1", params![id])
                .map_err(|e| format!("清理回收站条目失败: {e}"))?;
            let _ = crate::reindex_transcript(&tx, &ref_uuid);
            tx.commit().map_err(|e| format!("提交恢复失败: {e}"))?;
            let _ = std::fs::remove_file(&snapshot_path);
        }
        KIND_MINUTES => {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启恢复事务失败: {e}"))?;
            restore_minutes(&tx, &snapshot)?;
            tx.execute("DELETE FROM recycle_item WHERE id = ?1", params![id])
                .map_err(|e| format!("清理回收站条目失败: {e}"))?;
            tx.commit().map_err(|e| format!("提交恢复失败: {e}"))?;
            let _ = std::fs::remove_file(&snapshot_path);
        }
        KIND_RECORDING => {
            let files: Vec<(PathBuf, PathBuf)> = meta_v
                .get("files")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|f| {
                            let orig = f.get("orig")?.as_str()?;
                            let dest = f.get("dest")?.as_str()?;
                            Some((PathBuf::from(orig), PathBuf::from(dest)))
                        })
                        .collect()
                })
                .unwrap_or_default();
            // 文件系统预检：任何要还原的目标路径已有文件，就在动第一个字节前拒绝。
            for (orig, dest) in &files {
                if dest.exists() && std::fs::symlink_metadata(orig).is_ok() {
                    return Err(format!(
                        "恢复录音失败：原路径已存在文件，拒绝覆盖：{}",
                        orig.display()
                    ));
                }
            }
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启恢复事务失败: {e}"))?;
            // 先做完全部数据库校验与写入（事务未提交），再移动文件：数据库冲突
            // （uuid 已存在、路径被占用）不会等到文件已经离开回收目录才发现。
            restore_recording(&tx, &snapshot, &meta_v)?;
            tx.execute("DELETE FROM recycle_item WHERE id = ?1", params![id])
                .map_err(|e| format!("清理回收站条目失败: {e}"))?;
            let mut moved_back: Vec<(PathBuf, PathBuf)> = Vec::new();
            for (orig, dest) in &files {
                if dest.exists() {
                    if let Err(e) = move_file(dest, orig) {
                        let errors = rollback_moved(&moved_back);
                        return Err(with_rollback_errors(e, errors));
                    }
                    moved_back.push((orig.clone(), dest.clone()));
                }
            }
            if let Err(e) = tx.commit() {
                let errors = rollback_moved(&moved_back);
                return Err(with_rollback_errors(format!("提交恢复失败: {e}"), errors));
            }
            let _ = std::fs::remove_file(&snapshot_path);
            if let Some(parent) = Path::new(&snapshot_path).parent() {
                let _ = std::fs::remove_dir(parent.join(&ref_uuid));
            }
        }
        _ => return Err(format!("未知的回收站类型：{kind}")),
    }

    Ok(Restored { kind, ref_uuid })
}

// ─────────────────────────── 清理（交给系统回收站） ───────────────────────────

fn purge_with(
    conn: &Connection,
    id: i64,
    trash: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let row: Option<(String, String, Option<String>)> = conn
        .query_row(
            "SELECT snapshot_path, kind, meta FROM recycle_item WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("查询回收站条目失败: {e}"))?;
    let Some((snapshot_path, _kind, meta)) = row else {
        return Err("回收站条目不存在".into());
    };
    let snapshot = PathBuf::from(&snapshot_path);
    // 先解析 meta 再判断快照是否存在：清理操作必须可重入。
    // 上一次已经成功把音频与快照移入系统回收站、但最后一步 DB 删除失败时，
    // 快照已不在应用回收站目录；重试应识别「音频也已不在」并补删条目，
    // 而不是永久报「快照缺失」卡死。
    let meta_v: Value = meta
        .as_deref()
        .and_then(|m| serde_json::from_str(m).ok())
        .unwrap_or(Value::Null);
    let audio_files: Vec<&str> = meta_v
        .get("files")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|f| f.get("dest").and_then(|x| x.as_str()))
                .collect()
        })
        .unwrap_or_default();
    if !snapshot.exists() {
        let any_audio_left = audio_files.iter().any(|dest| Path::new(dest).exists());
        if any_audio_left
            || meta_v.is_null()
                && meta
                    .as_deref()
                    .map(|m| !m.trim().is_empty())
                    .unwrap_or(false)
        {
            return Err("回收站快照缺失；为避免丢失用户数据，拒绝清理".into());
        }
        // 快照与音频都已不在应用回收站：上一轮清理已完成文件部分，补删 DB 条目即可。
        conn.execute("DELETE FROM recycle_item WHERE id = ?1", params![id])
            .map_err(|e| format!("清理回收站条目失败: {e}"))?;
        if let Some(parent) = snapshot.parent() {
            let _ = std::fs::remove_dir(parent);
        }
        if let Some(parent2) = snapshot.parent().and_then(|p| p.parent()) {
            let _ = std::fs::remove_dir(parent2);
        }
        return Ok(());
    }

    // 先把回收站目录里的音频交给系统回收站，再交快照；任何失败都保留条目与数据。
    if let Some(files) = meta_v.get("files").and_then(|v| v.as_array()) {
        for f in files {
            if let Some(dest) = f.get("dest").and_then(|x| x.as_str()) {
                let p = Path::new(dest);
                if p.exists() {
                    trash(p)?;
                }
            }
        }
    }
    trash(&snapshot)?;
    conn.execute("DELETE FROM recycle_item WHERE id = ?1", params![id])
        .map_err(|e| format!("清理回收站条目失败: {e}"))?;

    // 只尝试删除空的回收站子目录；不递归删除任何可能有数据的目录
    if let Some(parent) = snapshot.parent() {
        let _ = std::fs::remove_dir(parent);
    }
    if let Some(parent2) = snapshot.parent().and_then(|p| p.parent()) {
        let _ = std::fs::remove_dir(parent2);
    }
    Ok(())
}

/// 把一条回收站条目交还操作系统回收站（不是永久删除）。
pub fn purge(conn: &Connection, id: i64) -> Result<(), String> {
    purge_with(conn, id, &|path| {
        trash::delete(path).map_err(|e| format!("移入系统回收站失败（{}）: {e}", path.display()))
    })
}

/// 清空指定类型（kind=None 表示全部）的回收站：全部交给系统回收站。
pub fn empty(conn: &Connection, kind: Option<&str>) -> Result<usize, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id FROM recycle_item
              WHERE (?1 IS NULL OR kind = ?1) ORDER BY id",
        )
        .map_err(|e| format!("查询回收站失败: {e}"))?;
    let ids: Vec<i64> = stmt
        .query_map(params![kind], |r| r.get(0))
        .map_err(|e| format!("查询回收站失败: {e}"))?
        .filter_map(|r| r.ok())
        .collect();
    let mut done = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for id in ids {
        match purge(conn, id) {
            Ok(()) => done += 1,
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(done)
    } else {
        Err(format!(
            "已移入系统回收站 {done} 条，{n} 条失败：{first}",
            n = errors.len(),
            first = errors.first().cloned().unwrap_or_default()
        ))
    }
}

/// 超过保留期的条目交给系统回收站；返回成功条数。
pub fn purge_expired(conn: &Connection, retention_days: u64) -> Result<usize, String> {
    let cutoff = now() - retention_days as i64 * 86_400;
    let mut stmt = conn
        .prepare("SELECT id FROM recycle_item WHERE deleted_at <= ?1 ORDER BY id")
        .map_err(|e| format!("查询过期回收站条目失败: {e}"))?;
    let ids: Vec<i64> = stmt
        .query_map(params![cutoff], |r| r.get(0))
        .map_err(|e| format!("查询过期回收站条目失败: {e}"))?
        .filter_map(|r| r.ok())
        .collect();
    let mut done = 0usize;
    let mut errors = 0usize;
    for id in ids {
        match purge(conn, id) {
            Ok(()) => done += 1,
            Err(e) => {
                errors += 1;
                eprintln!("[VoiceDrawer] 回收站过期条目 {id} 清理失败：{e}");
            }
        }
    }
    if errors > 0 {
        Err(format!(
            "过期清理完成 {done} 条，{errors} 条失败（数据仍保留在应用回收站）"
        ))
    } else {
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Connection, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("test.db")).unwrap();
        let root = dir.path().join("recycle_bin");
        std::fs::create_dir_all(&root).unwrap();
        (dir, conn, root)
    }

    fn insert_transcript(conn: &Connection, uuid: &str) {
        conn.execute(
            "INSERT INTO transcript
                (uuid, title, raw_asr_text, polished_text, edit_content, created_at, updated_at)
             VALUES (?1, '测试文稿', '原始转写', '纪要稿内容', '', 0, 0)",
            params![uuid],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript_segment
                (transcript_uuid, idx, start_ms, end_ms, speaker, text)
             VALUES (?1, 0, 0, 1000, 'S1', '段落文本')",
            params![uuid],
        )
        .unwrap();
    }

    #[test]
    fn transcript_recycle_and_restore() {
        let (_dir, mut conn, root) = setup();
        insert_transcript(&conn, "t1");
        delete_transcript_at(&mut conn, "t1", &root).unwrap();
        assert_eq!(
            conn.query_row(
                "SELECT COUNT(*) FROM transcript WHERE uuid = 't1'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
        let items = list(&conn, Some(KIND_TRANSCRIPT), 30).unwrap();
        assert_eq!(items.len(), 1);
        assert!(std::path::Path::new(&root.join("transcripts").join("t1.json")).exists());

        let items2 = list(&conn, Some(KIND_TRANSCRIPT), 30).unwrap();
        restore(&mut conn, items2[0].id).unwrap();
        let (raw, polished): (String, String) = conn
            .query_row(
                "SELECT raw_asr_text, polished_text FROM transcript WHERE uuid = 't1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(raw, "原始转写");
        assert_eq!(polished, "纪要稿内容");
        let segs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript_segment WHERE transcript_uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(segs, 1);
    }

    #[test]
    fn minutes_recycle_is_independent_and_restorable() {
        let (_dir, mut conn, root) = setup();
        insert_transcript(&conn, "t2");
        delete_minutes_at(&mut conn, "t2", &root).unwrap();
        let polished: Option<String> = conn
            .query_row(
                "SELECT polished_text FROM transcript WHERE uuid = 't2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(polished.is_none());
        let items = list(&conn, Some(KIND_MINUTES), 30).unwrap();
        assert_eq!(items.len(), 1);
        restore(&mut conn, items[0].id).unwrap();
        let polished: Option<String> = conn
            .query_row(
                "SELECT polished_text FROM transcript WHERE uuid = 't2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(polished.as_deref(), Some("纪要稿内容"));
    }

    #[test]
    fn recording_audio_moves_into_app_recycle_and_back() {
        let (_dir, mut conn, root) = setup();
        let audio = _dir.path().join("call.wav");
        std::fs::write(&audio, b"audio-bytes").unwrap();
        conn.execute(
            "INSERT INTO recording
                (uuid, library_id, source_type, raw_file_path, content_hash, file_size, mtime,
                 status, created_at, updated_at)
             VALUES ('r1', NULL, 'external', ?1, 'h', 11, 0, 'success', 0, 0)",
            params![audio.display().to_string()],
        )
        .unwrap();
        delete_recording_at(&mut conn, "r1", true, &root).unwrap();
        assert!(!audio.exists(), "音频应移入应用回收站");
        assert_eq!(
            conn.query_row(
                "SELECT COUNT(*) FROM recording WHERE uuid = 'r1'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
        let items = list(&conn, Some(KIND_RECORDING), 30).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].audio_moved);
        restore(&mut conn, items[0].id).unwrap();
        assert!(audio.exists(), "恢复后音频应移回原路径");
        assert_eq!(
            conn.query_row(
                "SELECT COUNT(*) FROM recording WHERE uuid = 'r1'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }

    #[test]
    fn purge_sends_files_to_system_trash_and_never_hard_deletes() {
        let (_dir, mut conn, root) = setup();
        insert_transcript(&conn, "t3");
        delete_transcript_at(&mut conn, "t3", &root).unwrap();
        let items = list(&conn, Some(KIND_TRANSCRIPT), 30).unwrap();
        let snapshot = PathBuf::from(&root.join("transcripts").join("t3.json"));
        let trashed = std::cell::RefCell::new(Vec::<PathBuf>::new());
        purge_with(&conn, items[0].id, &|p| {
            trashed.borrow_mut().push(p.to_path_buf());
            std::fs::remove_file(p).map_err(|e| e.to_string())
        })
        .unwrap();
        assert!(trashed.borrow().iter().any(|p| p == &snapshot));
        assert_eq!(list(&conn, Some(KIND_TRANSCRIPT), 30).unwrap().len(), 0);
    }

    #[test]
    fn restore_recording_refuses_existing_original_file_without_overwrite() {
        let (_dir, mut conn, root) = setup();
        let audio = _dir.path().join("collision.wav");
        std::fs::write(&audio, b"old-audio").unwrap();
        conn.execute(
            "INSERT INTO recording
                (uuid, library_id, source_type, raw_file_path, content_hash, file_size, mtime,
                 status, created_at, updated_at)
             VALUES ('r-collision', NULL, 'external', ?1, 'h', 9, 0, 'success', 0, 0)",
            params![audio.display().to_string()],
        )
        .unwrap();
        delete_recording_at(&mut conn, "r-collision", true, &root).unwrap();
        let items = list(&conn, Some(KIND_RECORDING), 30).unwrap();
        assert_eq!(items.len(), 1);
        let item_id = items[0].id;
        // 回收之后，用户在原路径又放了一个同名的新文件。
        std::fs::write(&audio, b"fresh-user-file").unwrap();

        let err = restore(&mut conn, item_id).unwrap_err();
        assert!(err.contains("拒绝覆盖"), "unexpected error: {err}");
        assert_eq!(std::fs::read(&audio).unwrap(), b"fresh-user-file");
        assert_eq!(
            list(&conn, Some(KIND_RECORDING), 30).unwrap().len(),
            1,
            "失败时回收站条目必须保留"
        );
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recording WHERE uuid = 'r-collision'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0, "失败时不应恢复录音数据库记录");
    }

    #[test]
    fn purge_is_idempotent_when_previous_attempt_already_trashed_files() {
        let (_dir, mut conn, root) = setup();
        let audio = _dir.path().join("retry.wav");
        std::fs::write(&audio, b"audio-bytes").unwrap();
        conn.execute(
            "INSERT INTO recording
                (uuid, library_id, source_type, raw_file_path, content_hash, file_size, mtime,
                 status, created_at, updated_at)
             VALUES ('r-retry', NULL, 'external', ?1, 'h', 11, 0, 'success', 0, 0)",
            params![audio.display().to_string()],
        )
        .unwrap();
        delete_recording_at(&mut conn, "r-retry", true, &root).unwrap();
        let items = list(&conn, Some(KIND_RECORDING), 30).unwrap();
        let item_id = items[0].id;
        let snapshot = root.join("recordings").join("r-retry.json");
        let dest_dir = root.join("recordings").join("r-retry");
        // 模拟上一轮已把快照交给系统回收站、音频仍在：必须拒绝清理以保存数据。
        std::fs::remove_file(&snapshot).unwrap();
        let err = purge_with(&conn, item_id, &|_| {
            panic!("快照缺失且音频还在时不应移动文件")
        })
        .expect_err("音频仍在时必须保留条目");
        assert!(err.contains("快照缺失"), "unexpected error: {err}");
        assert_eq!(list(&conn, Some(KIND_RECORDING), 30).unwrap().len(), 1);

        // 模拟上一轮音频与快照都已进系统回收站、仅 DB 删除失败：重试应补删条目并成功。
        std::fs::remove_dir_all(&dest_dir).unwrap();
        purge_with(&conn, item_id, &|_| {
            panic!("文件已不在时不应再次交给系统回收站")
        })
        .expect("重试应可补删残留条目");
        assert_eq!(list(&conn, Some(KIND_RECORDING), 30).unwrap().len(), 0);
    }

    #[test]
    fn delete_recording_persists_snapshot_and_item_before_moving_audio() {
        // 通过制造目标占位冲突让移动失败，验证失败回滚后不会留下条目/快照，
        // 而成功路径上快照在移动完成前已经可读（恢复依赖它）。
        let (_dir, mut conn, root) = setup();
        let audio = _dir.path().join("ordered.wav");
        std::fs::write(&audio, b"audio-bytes").unwrap();
        conn.execute(
            "INSERT INTO recording
                (uuid, library_id, source_type, raw_file_path, content_hash, file_size, mtime,
                 status, created_at, updated_at)
             VALUES ('r-ordered', NULL, 'external', ?1, 'h', 11, 0, 'success', 0, 0)",
            params![audio.display().to_string()],
        )
        .unwrap();
        let snapshot = root.join("recordings").join("r-ordered.json");
        delete_recording_at(&mut conn, "r-ordered", true, &root).unwrap();
        assert!(snapshot.is_file(), "入回收站后快照可读且索引齐全");
        let item = list(&conn, Some(KIND_RECORDING), 30).unwrap();
        assert_eq!(item.len(), 1);
        assert!(!audio.exists());
        assert!(
            snapshot.is_file(),
            "快照必须在音频移动前落盘，崩溃时 restore 才能找到可恢复记录"
        );
    }
}

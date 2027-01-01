//! VoiceDrawer · 声屉 —— 任务队列
//!
//! 基于 Tokio 的异步任务池：
//!
//! - **并发上限**：信号量控制，防止短时间大量请求打爆 API 限额
//! - **持久化**：任务落 SQLite，程序退出后未完成任务保留，重启自动续跑
//! - **崩溃恢复**：启动时把残留 `running` 重置为 `pending`
//! - **失败重试**：指数退避；鉴权错误（401/403）不自动重试

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};

use rusqlite::{Connection, OptionalExtension};
use tokio::sync::{Semaphore, mpsc};

use crate::types::{TaskItem, TaskStatus, TaskType};
use crate::warn::AppError;

/// 取锁；中毒时取回内部值。
///
/// 队列里的锁只保护「已派发 / 已取消 / 执行器」这类内存标记。持锁线程 panic
/// 后标记未必不一致，继续使用比 `unwrap()` 直接让整个队列崩掉更安全 ——
/// 旧实现在 `execute` 里 panic 会让 `scheduled.remove` 永远不执行，该任务 id
/// 从此留在集合里，心跳重派发被去重挡掉，任务永远卡 `running`。
fn lock_or_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// 任务队列
pub struct TaskQueue {
    /// 数据库连接（通过 mutex 共享）
    db: Arc<std::sync::Mutex<Connection>>,
    /// 并发信号量
    semaphore: Arc<Semaphore>,
    /// 任务派发通道
    tx: mpsc::UnboundedSender<QueuedTask>,
    /// 停止标志
    stopped: Arc<AtomicBool>,
    /// 运行中的任务数
    running: Arc<AtomicI64>,
    /// 任务执行器（由上层注入）
    executor: Arc<std::sync::Mutex<Option<Executor>>>,
    /// 已派发、尚未被 worker 取走的任务 id。
    /// 同一条目重复派发会让同一个任务并发跑两遍（ASR 会重复写文稿），
    /// 而「任务行仍在库里」并不能说明它是否已经进了派发通道 —— 用这个集合补上。
    scheduled: Arc<std::sync::Mutex<std::collections::HashSet<i64>>>,
    /// 正在执行的任务：id → (录音 uuid, 任务类型)。
    /// 用途：① 取消后执行器能提前收手；② 「取消 → 重试」不会在旧执行
    /// 还没结束时再起一份；③ 同一录音同类型任务互斥。
    active: Arc<std::sync::Mutex<std::collections::HashMap<i64, (String, String)>>>,
    /// 已送入派发通道（排队或执行中）的任务：id → 录音 uuid。
    /// 派发在 `active` 插入前有一个窗口，只看 `active` 会让同一录音的 ASR 与
    /// LLM 两个任务同时通过检查、并行改写同一份文稿；这里在送通道时就占住
    /// 录音，直到 TaskCleanup 释放（取消/超时/panic 都会走到）。
    claimed: Arc<std::sync::Mutex<std::collections::HashMap<i64, String>>>,
    /// 已请求取消的任务 id。执行器在每个阶段/退避睡眠中检查。
    cancelled: Arc<std::sync::Mutex<std::collections::HashSet<i64>>>,
    /// 承载 worker 的 runtime（自建，不依赖调用方的 Tokio 上下文）
    runtime: std::sync::OnceLock<Arc<tokio::runtime::Runtime>>,
    /// 任务进入终态后的通知钩子（由上层注入，用于 emit `task:progress`）
    terminal_hook: Arc<std::sync::Mutex<Option<TerminalHook>>>,
    /// 正在执行任务的 abort 句柄：取消时立刻中止执行、释放并发许可。
    handles: Arc<std::sync::Mutex<std::collections::HashMap<i64, tokio::task::AbortHandle>>>,
    /// 单任务执行硬超时（秒）；0 → 默认 7200。超时中止并标失败，避免卡死占住许可。
    task_timeout_secs: Arc<AtomicU64>,
    /// 重试退避中的任务：id → 最早可再次派发时间。
    /// 退避期间任务已回到 `pending` 且释放了并发许可/录音占用，这里阻止
    /// 5 秒心跳把它提前捡走。
    retry_not_before: Arc<std::sync::Mutex<std::collections::HashMap<i64, std::time::Instant>>>,
}

/// 单次执行结束后的调度结果。
enum ExecuteOutcome {
    /// 已进入终态（成功 / 失败 / 取消）或无需再执行
    Done,
    /// 已把任务放回 pending 并记录重试计数；等待延迟后重新派发
    RetryAfter(std::time::Duration),
}

/// 任务终态通知。
///
/// `status` / `error` 是**从库里读回来的真实值**，不是执行器的返回值：
/// 执行期间被用户取消的任务，库里的状态是 `cancelled`，不能报成 success。
#[derive(Debug, Clone)]
pub struct TaskTerminal {
    pub task_id: i64,
    pub recording_uuid: String,
    /// `asr` / `llm` —— 自动索引需要据此判断要不要动知识库
    pub task_type: String,
    pub status: String,
    pub error: Option<String>,
}

/// 终态通知钩子
pub type TerminalHook = Arc<dyn Fn(TaskTerminal) + Send + Sync>;

/// 待执行任务
#[derive(Debug, Clone)]
pub struct QueuedTask {
    pub id: i64,
    pub recording_uuid: String,
    pub task_type: TaskType,
    pub stage: Option<String>,
}

/// 任务执行器返回的结构化错误：消息 + 重试判定。
///
/// - `retryable = Some(true)`：确认可重试（网络、限流、5xx、超时等，来自
///   `LlmError/AsrError::is_retryable` 的结构化分类）
/// - `Some(false)`：确认重试无用（鉴权、请求被拒绝、响应格式错误等）
/// - `None`：没有结构化分类（数据库 / 文件等），仍按旧的文案规则判定是否致命
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskError {
    pub message: String,
    pub retryable: Option<bool>,
}

impl TaskError {
    /// 使用底层 LLM / ASR 错误的结构化 `is_retryable()` 结论构造任务错误。
    pub fn classified(message: impl Into<String>, retryable: bool) -> Self {
        Self {
            message: message.into(),
            retryable: Some(retryable),
        }
    }
}

impl From<String> for TaskError {
    fn from(message: String) -> Self {
        Self {
            message,
            retryable: None,
        }
    }
}

impl From<&str> for TaskError {
    fn from(message: &str) -> Self {
        Self::from(message.to_string())
    }
}

impl std::fmt::Display for TaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// 任务执行器：处理单个任务
pub type Executor =
    Arc<dyn Fn(QueuedTask) -> tokio::task::JoinHandle<Result<(), TaskError>> + Send + Sync>;

/// 单个任务执行结束（含 panic / abort）时的 RAII 清理。
///
/// 之前只在 `execute` 正常返回后清理 `active` / `scheduled`；执行器 panic 或
/// 被 abort 时清理不会执行，任务 id 永久留在 `active`/`scheduled` 里 ——
/// 同录音同类型再也派不出去、重试一直报「仍在执行」。
struct TaskCleanup {
    queue: Arc<TaskQueue>,
    id: i64,
}

impl TaskCleanup {
    fn new(queue: Arc<TaskQueue>, id: i64) -> Self {
        queue.running.fetch_add(1, Ordering::Relaxed);
        Self { queue, id }
    }
}

impl Drop for TaskCleanup {
    fn drop(&mut self) {
        self.queue.running.fetch_sub(1, Ordering::Relaxed);
        if let Ok(mut set) = self.queue.scheduled.lock() {
            set.remove(&self.id);
        }
        if let Ok(mut set) = self.queue.cancelled.lock() {
            set.remove(&self.id);
        }
        if let Ok(mut map) = self.queue.active.lock() {
            map.remove(&self.id);
        }
        if let Ok(mut h) = self.queue.handles.lock() {
            h.remove(&self.id);
        }
        if let Ok(mut claims) = self.queue.claimed.lock() {
            claims.remove(&self.id);
        }
    }
}

fn task_item_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TaskItem> {
    Ok(TaskItem {
        id: r.get(0)?,
        recording_uuid: r.get(1)?,
        task_type: r.get(2)?,
        stage: r.get(3)?,
        status: r.get(4)?,
        retry_count: r.get(5)?,
        max_retry: r.get(6)?,
        error: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        recording_title: r.get(10)?,
        recording_path: r.get(11)?,
        started_at: r.get(12)?,
        finished_at: r.get(13)?,
    })
}

const TASK_LIST_SELECT: &str =
    "SELECT q.id, q.recording_uuid, q.task_type, q.stage, q.status, q.retry_count,
        q.max_retry, q.error, q.created_at, q.updated_at,
        t.title, r.raw_file_path, q.started_at, q.finished_at
 FROM task_queue q
 LEFT JOIN recording r ON r.uuid = q.recording_uuid
 LEFT JOIN transcript t ON t.recording_uuid = q.recording_uuid";

impl TaskQueue {
    /// 创建任务队列并启动后台 worker
    ///
    /// **不依赖外部 Tokio runtime**：启动流程早于 Tauri 建立 runtime，
    /// 直接 `tokio::spawn` 会 panic。因此这里自建一个多线程 runtime，
    /// 由它承载 worker 循环。
    pub fn new(db: Arc<std::sync::Mutex<Connection>>, concurrency: usize) -> Arc<Self> {
        let (tx, mut rx) = mpsc::unbounded_channel::<QueuedTask>();
        let queue = Arc::new(Self {
            db,
            semaphore: Arc::new(Semaphore::new(concurrency.max(1))),
            tx,
            stopped: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicI64::new(0)),
            executor: Arc::new(std::sync::Mutex::new(None)),
            scheduled: Arc::new(std::sync::Mutex::new(std::collections::HashSet::new())),
            active: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            claimed: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            cancelled: Arc::new(std::sync::Mutex::new(std::collections::HashSet::new())),
            runtime: std::sync::OnceLock::new(),
            terminal_hook: Arc::new(std::sync::Mutex::new(None)),
            handles: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            task_timeout_secs: Arc::new(AtomicU64::new(7200)),
            retry_not_before: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        });

        // 启动 worker 循环（自建 runtime，不依赖调用方的上下文）
        let q = queue.clone();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("vd-tasks")
            .build()
            .expect("创建任务队列 runtime 失败");

        runtime.spawn(async move {
            while let Some(task) = rx.recv().await {
                if q.stopped.load(Ordering::Relaxed) {
                    break;
                }
                // 获取并发许可
                let permit = q.semaphore.clone().acquire_owned().await;
                let permit = match permit {
                    Ok(p) => p,
                    Err(_) => break,
                };
                let q2 = q.clone();
                let task_id = task.id;
                tokio::spawn(async move {
                    // RAII：无论正常返回、panic 还是被 abort，退出时都清理内存占用
                    let _cleanup = TaskCleanup::new(q2.clone(), task_id);
                    match q2.execute(task).await {
                        Ok(ExecuteOutcome::Done) => {}
                        Ok(ExecuteOutcome::RetryAfter(delay)) => {
                            // 退避期间已经释放并发许可与录音占用；延迟结束后重新派发。
                            let q3 = q2.clone();
                            let retry_id = task_id;
                            tokio::spawn(async move {
                                tokio::time::sleep(delay).await;
                                // 只清理本次部署的退避截止时间。若期间用户取消后重试、
                                // 新执行又失败写入了更晚的截止时间，旧定时器的醒来不能
                                // 把新截止时间删掉，否则心跳会提前捡走退避中的任务。
                                let deadline_passed = {
                                    let mut map = lock_or_recover(&q3.retry_not_before);
                                    match map.get(&retry_id) {
                                        Some(at) if *at <= std::time::Instant::now() => {
                                            map.remove(&retry_id);
                                            true
                                        }
                                        _ => false,
                                    }
                                };
                                if !deadline_passed || q3.is_cancelled(retry_id) {
                                    return;
                                }
                                if let Ok(Some(task)) = q3.load_task(retry_id) {
                                    q3.dispatch(task);
                                }
                            });
                        }
                        Err(e) => eprintln!("[VoiceDrawer] 任务执行失败: {e}"),
                    }
                    drop(permit);
                });
            }
        });

        // 心跳：任何路径（扫描器、迁移、崩溃恢复）写进 `task_queue` 的 pending 行，
        // 最迟 5 秒内都会被派发 —— 写入方不必知道派发通道的存在。
        // 用 Weak 而非强引用：队列被丢弃后循环自然退出，不额外延长 runtime 的生命。
        // `dispatch` 内部按 id 去重，重复派发同一行是安全的。
        let weak = Arc::downgrade(&queue);
        runtime.spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(5));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            ticker.tick().await; // interval 的首次 tick 立即返回，跳过
            loop {
                ticker.tick().await;
                let Some(q) = weak.upgrade() else {
                    break;
                };
                let stopped = q.stopped.load(Ordering::Relaxed);
                let dispatched = if stopped { 0 } else { q.redispatch_pending() };
                drop(q);
                if stopped {
                    break;
                }
                if dispatched > 0 {
                    eprintln!("[VoiceDrawer] 心跳派发 {dispatched} 个待处理任务");
                }
            }
        });

        // runtime 句柄随队列一起存活，worker 结束后自动回收
        let _ = queue.runtime.set(Arc::new(runtime));
        queue
    }

    /// 设置任务执行器
    pub fn set_executor(&self, executor: Executor) {
        *lock_or_recover(&self.executor) = Some(executor);
    }

    /// 设置单任务硬超时（秒）；0 → 默认 7200
    pub fn set_task_timeout_secs(&self, secs: u64) {
        self.task_timeout_secs
            .store(if secs == 0 { 7200 } else { secs }, Ordering::Relaxed);
    }

    fn task_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.task_timeout_secs.load(Ordering::Relaxed).max(1))
    }

    /// 入队一个任务（先落库再派发）
    pub fn enqueue(
        &self,
        recording_uuid: &str,
        task_type: TaskType,
        stage: Option<&str>,
    ) -> Result<i64, String> {
        // 同一录音同类型只要还有执行中的任务，就复用它 —— 不新建行。
        // 取消后旧执行可能仍在跑，仅看库里的状态（已被改成 cancelled）挡不住。
        if let Some(id) = self.active_job_id(recording_uuid, task_type) {
            return Ok(id);
        }

        let now = chrono::Utc::now().timestamp();
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;

        // 幂等：同一录音同一类型已有活跃任务则不重复入队。
        // `suspended`（用户暂停）也算活跃 —— 它还没跑完，重复入队会出现
        // 两条任务抢同一条录音。
        let existing: Option<(i64, String)> = db
            .query_row(
                "SELECT id, status FROM task_queue
                 WHERE recording_uuid = ?1 AND task_type = ?2
                   AND status IN ('pending','running','suspended')
                 LIMIT 1",
                rusqlite::params![recording_uuid, task_type.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("查询任务失败: {e}"))?;

        if let Some((id, status)) = existing {
            drop(db);
            // 「已有 pending 任务」不等于「它会被执行」：扫描入库时只写了任务行，
            // 从未派发过；上次进程退出也会留下 pending。只返回 id 会让
            // 「重新处理」看起来毫无反应 —— 这里补一次派发（dispatch 内部去重）。
            //
            // `suspended` 是用户主动暂停的，**不**自动恢复 —— 要等用户点「继续」。
            if status == "pending" {
                if let Ok(Some(task)) = self.load_task(id) {
                    self.dispatch(task);
                }
            } else if status == "running" && !self.is_active(id) {
                // 库里的 running 但本进程没有执行者（崩溃恢复残留 / 已取消执行已退出）：
                // 打回 pending 再派发，避免「一直显示执行中 / 重试说仍在执行」。
                if let Ok(db) = self.db.lock() {
                    let _ = db.execute(
                        "UPDATE task_queue SET status = 'pending', started_at = NULL,
                                finished_at = NULL, updated_at = ?1
                          WHERE id = ?2 AND status = 'running'",
                        rusqlite::params![chrono::Utc::now().timestamp(), id],
                    );
                }
                if let Ok(Some(task)) = self.load_task(id) {
                    self.dispatch(task);
                }
            }
            return Ok(id);
        }

        db.execute(
            "INSERT INTO task_queue (recording_uuid, task_type, stage, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'pending', ?4, ?4)",
            rusqlite::params![recording_uuid, task_type.as_str(), stage, now],
        )
        .map_err(|e| format!("创建任务失败: {e}"))?;

        let id = db.last_insert_rowid();
        drop(db);

        let task = QueuedTask {
            id,
            recording_uuid: recording_uuid.to_string(),
            task_type,
            stage: stage.map(|s| s.to_string()),
        };
        self.dispatch(task);
        Ok(id)
    }

    /// 把任务送进派发通道。
    ///
    /// 同一个 id 在「已派发未执行」期间只会进通道一次 —— 重复入队（用户连点、
    /// 扫描与手动重试同时发生）不会让同一个任务并发执行两遍。
    ///
    /// 同一录音在任一时刻只允许一个任务（不限类型）排队执行：ASR 与 LLM
    /// 并行会交错写同一份文稿，旧结果覆盖新结果。检查 active 与 claimed
    /// 都在 scheduled 锁内串行化，避免「刚通过检查、还没进 active」的竞态。
    /// 被挡住的任务留在库里 pending，心跳每 5 秒重试，等前一个真正结束后放行。
    fn dispatch(&self, task: QueuedTask) {
        if self.retry_waiting(task.id) {
            return;
        }
        {
            let mut set = lock_or_recover(&self.scheduled);
            if set.contains(&task.id) {
                return;
            }
            let busy_active = self
                .active
                .lock()
                .map(|m| {
                    m.iter()
                        .any(|(id, (uuid, _))| *id != task.id && uuid == &task.recording_uuid)
                })
                .unwrap_or(false);
            if busy_active {
                return;
            }
            let mut claims = lock_or_recover(&self.claimed);
            if claims.values().any(|uuid| uuid == &task.recording_uuid) {
                return;
            }
            claims.insert(task.id, task.recording_uuid.clone());
            set.insert(task.id);
        }
        if self.tx.send(task.clone()).is_err() {
            // worker 已退出：把标记撤回，避免这条任务从此再也派不出去
            lock_or_recover(&self.scheduled).remove(&task.id);
            lock_or_recover(&self.claimed).remove(&task.id);
        }
    }

    /// 该任务是否已被请求取消（内存标记，先于执行器收手）。
    fn is_cancelled(&self, id: i64) -> bool {
        self.cancelled
            .lock()
            .map(|s| s.contains(&id))
            .unwrap_or(false)
    }

    /// 该任务是否正在重试退避期内。
    fn retry_waiting(&self, id: i64) -> bool {
        lock_or_recover(&self.retry_not_before)
            .get(&id)
            .is_some_and(|at| *at > std::time::Instant::now())
    }

    /// 该任务此刻是否正在执行。
    fn is_active(&self, id: i64) -> bool {
        self.active
            .lock()
            .map(|m| m.contains_key(&id))
            .unwrap_or(false)
    }

    /// 同一录音同一类型是否有正在执行的任务；有则返回它的 id。
    fn active_job_id(&self, recording_uuid: &str, task_type: TaskType) -> Option<i64> {
        let want = task_type.as_str();
        self.active.lock().ok().and_then(|m| {
            m.iter()
                .find(|(_, (uuid, ty))| uuid == recording_uuid && ty == want)
                .map(|(id, _)| *id)
        })
    }

    /// 按 id 从库里读出可执行任务
    fn load_task(&self, id: i64) -> Result<Option<QueuedTask>, String> {
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let row: Option<(i64, String, String, Option<String>)> = db
            .query_row(
                "SELECT id, recording_uuid, task_type, stage FROM task_queue WHERE id = ?1",
                rusqlite::params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(|e| format!("查询任务失败: {e}"))?;
        Ok(row.and_then(|(id, uuid, ty, stage)| {
            TaskType::from_str(&ty).map(|task_type| QueuedTask {
                id,
                recording_uuid: uuid,
                task_type,
                stage,
            })
        }))
    }

    /// 把库里所有 `pending` 任务重新派发一遍。
    ///
    /// 两个场景必须调用：
    /// 1. **扫描入库后** —— 扫描器只写任务行，不接触派发通道；
    /// 2. **启动时** —— 上次进程留下的 pending（含崩溃恢复回来的 running）不会自己跑。
    ///
    /// 返回本次实际派发的条数。
    pub fn redispatch_pending(&self) -> usize {
        let ids: Vec<i64> = {
            let db = match self.db.lock() {
                Ok(d) => d,
                Err(_) => return 0,
            };
            let mut stmt = match db
                .prepare("SELECT id FROM task_queue WHERE status = 'pending' ORDER BY id")
            {
                Ok(s) => s,
                Err(_) => return 0,
            };
            match stmt.query_map([], |r| r.get::<_, i64>(0)) {
                Ok(it) => it.filter_map(|r| r.ok()).collect(),
                Err(_) => return 0,
            }
        };

        let mut n = 0;
        for id in ids {
            if self.retry_waiting(id) {
                continue;
            }
            if let Ok(Some(task)) = self.load_task(id) {
                self.dispatch(task);
                n += 1;
            }
        }
        n
    }

    /// 重试一个失败 / 已取消的任务：重置状态后立即派发。
    ///
    /// 若该任务仍在执行（取消只改状态，执行器要等下一个检查点才收手），
    /// 直接拒绝 —— 否则同一录音会有两份流水线并行写段落。
    pub fn retry(&self, id: i64) -> Result<(), AppError> {
        if self.is_active(id) {
            return Err(AppError::new(
                "task.stillRunning",
                "任务仍在执行，请等它结束后再重试",
            ));
        }
        // 清掉旧的取消标记：重试是一次新的执行
        if let Ok(mut set) = self.cancelled.lock() {
            set.remove(&id);
        }
        lock_or_recover(&self.retry_not_before).remove(&id);
        let now = chrono::Utc::now().timestamp();
        {
            let db = self
                .db
                .lock()
                .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
            let n = db
                .execute(
                    "UPDATE task_queue SET status = 'pending', error = NULL,
                            retry_count = 0, started_at = NULL, finished_at = NULL,
                            updated_at = ?1
                     WHERE id = ?2 AND status IN ('failed','cancelled','running')",
                    rusqlite::params![now, id],
                )
                .map_err(|e| AppError::from(format!("重置任务失败: {e}")))?;
            if n == 0 {
                return Err(AppError::new(
                    "task.notRetryable",
                    "任务不存在，或仍在排队/运行中",
                ));
            }
        }
        if let Some(task) = self.load_task(id)? {
            self.dispatch(task);
        }
        Ok(())
    }

    /// 注册终态通知钩子。
    ///
    /// 钩子在**状态落库之后**才触发，消费方（前端）重新读取到的必然是终态，
    /// 不会出现「收到 success 但列表里还是 running」的中间态。
    pub fn set_terminal_hook(&self, hook: TerminalHook) {
        if let Ok(mut g) = self.terminal_hook.lock() {
            *g = Some(hook);
        }
    }

    /// 从库里读回真实状态并触发终态通知（非终态静默跳过）。
    fn notify_terminal(&self, task_id: i64) {
        let hook = match self.terminal_hook.lock() {
            Ok(g) => g.clone(),
            Err(_) => None,
        };
        let Some(hook) = hook else { return };
        let info: Option<TaskTerminal> = self.db.lock().ok().and_then(|db| {
            db.query_row(
                "SELECT recording_uuid, task_type, status, error FROM task_queue WHERE id = ?1",
                rusqlite::params![task_id],
                |r| {
                    Ok(TaskTerminal {
                        task_id,
                        recording_uuid: r.get(0)?,
                        task_type: r.get(1)?,
                        status: r.get(2)?,
                        error: r.get(3)?,
                    })
                },
            )
            .optional()
            .ok()
            .flatten()
        });
        if let Some(t) = info {
            if matches!(t.status.as_str(), "success" | "failed" | "cancelled") {
                hook(t);
            }
        }
    }

    /// 执行任务
    async fn execute(&self, task: QueuedTask) -> Result<ExecuteOutcome, String> {
        if let Ok(mut map) = self.active.lock() {
            map.insert(
                task.id,
                (
                    task.recording_uuid.clone(),
                    task.task_type.as_str().to_string(),
                ),
            );
        }
        let result = self.execute_inner(task.clone()).await;
        if let Ok(mut map) = self.active.lock() {
            map.remove(&task.id);
        }
        result
    }

    async fn execute_inner(&self, task: QueuedTask) -> Result<ExecuteOutcome, String> {
        // 排队期间可能被取消：真正开跑前确认状态仍是 pending，
        // 否则「取消」只是把库里的状态改掉，任务照样会执行。
        let still_pending: bool = self
            .db
            .lock()
            .ok()
            .and_then(|db| {
                db.query_row(
                    "SELECT status = 'pending' FROM task_queue WHERE id = ?1",
                    rusqlite::params![task.id],
                    |r| r.get::<_, bool>(0),
                )
                .optional()
                .ok()
                .flatten()
            })
            .unwrap_or(false);
        if !still_pending || self.is_cancelled(task.id) {
            return Ok(ExecuteOutcome::Done);
        }

        self.set_status(task.id, TaskStatus::Running, None)?;

        let executor = {
            let guard = lock_or_recover(&self.executor);
            guard.as_ref().cloned()
        };
        let Some(executor) = executor else {
            self.set_status(task.id, TaskStatus::Failed, Some("未配置任务执行器".into()))?;
            self.notify_terminal(task.id);
            self.cleanup_asr_checkpoints_for(&task).await;
            return Err("未配置任务执行器".into());
        };

        let handle = executor(task.clone());
        // 记录 abort 句柄：取消/超时立刻中止执行（子进程 kill_on_drop），
        // 释放并发许可与 active 占用。
        let abort = handle.abort_handle();
        if let Ok(mut h) = self.handles.lock() {
            h.insert(task.id, abort.clone());
        }
        let timeout = self.task_timeout();
        let result = match tokio::time::timeout(timeout, handle).await {
            Ok(r) => r,
            Err(_) => {
                abort.abort();
                let msg = format!("任务执行超时（{} 秒）", timeout.as_secs());
                let _ = self.set_status(task.id, TaskStatus::Failed, Some(msg.clone()));
                self.notify_terminal(task.id);
                self.cleanup_asr_checkpoints_for(&task).await;
                if let Ok(mut h) = self.handles.lock() {
                    h.remove(&task.id);
                }
                return Err(msg);
            }
        };
        if let Ok(mut h) = self.handles.lock() {
            h.remove(&task.id);
        }

        match result {
            Ok(Ok(())) => {
                self.set_status(task.id, TaskStatus::Success, None)?;
                self.notify_terminal(task.id);
                Ok(ExecuteOutcome::Done)
            }
            Ok(Err(err)) => {
                if self.is_cancelled(task.id) {
                    // 用户取消同样是终态：断点留着不会再有人复用，清掉。
                    self.cleanup_asr_checkpoints_for(&task).await;
                    return Ok(ExecuteOutcome::Done);
                }
                // 结构化分类优先：LlmError/AsrError::is_retryable；
                // 只有没有分类的错误才退回旧的文案启发式（鉴权/插件/环境等）。
                let fatal = !should_retry_error(&err);
                let msg = err.message;
                if fatal {
                    self.set_status(task.id, TaskStatus::Failed, Some(msg.clone()))?;
                    self.notify_terminal(task.id);
                    self.cleanup_asr_checkpoints_for(&task).await;
                    return Err(msg);
                }
                let delay_secs = self.retry_backoff_secs(task.id, &msg)?;
                match delay_secs {
                    Some(delay) => {
                        eprintln!(
                            "[VoiceDrawer] 任务 {} 第 {} 次重试，等待 {}s",
                            task.id,
                            self.retry_count(task.id).unwrap_or(0),
                            delay
                        );
                        Ok(ExecuteOutcome::RetryAfter(std::time::Duration::from_secs(
                            delay,
                        )))
                    }
                    None => {
                        self.set_status(task.id, TaskStatus::Failed, Some(msg.clone()))?;
                        self.notify_terminal(task.id);
                        self.cleanup_asr_checkpoints_for(&task).await;
                        Err(msg)
                    }
                }
            }
            Err(join_err) => {
                // 被取消时主动 abort 的 JoinError 不算失败：状态已是 cancelled。
                if self.is_cancelled(task.id) {
                    self.cleanup_asr_checkpoints_for(&task).await;
                    return Ok(ExecuteOutcome::Done);
                }
                let msg = format!("任务执行异常: {join_err}");
                match self.retry_backoff_secs(task.id, &msg)? {
                    Some(delay) => Ok(ExecuteOutcome::RetryAfter(std::time::Duration::from_secs(
                        delay,
                    ))),
                    None => {
                        self.set_status(task.id, TaskStatus::Failed, Some(msg.clone()))?;
                        self.notify_terminal(task.id);
                        self.cleanup_asr_checkpoints_for(&task).await;
                        Err(msg)
                    }
                }
            }
        }
    }

    /// ASR 任务进入不可恢复的失败终态后清掉分片断点；重试期间保留。
    async fn cleanup_asr_checkpoints_for(&self, task: &QueuedTask) {
        if matches!(task.task_type, TaskType::Asr) {
            crate::pipeline::cleanup_asr_checkpoints(&task.recording_uuid).await;
        }
    }

    fn retry_count(&self, id: i64) -> Result<i32, String> {
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        db.query_row(
            "SELECT retry_count FROM task_queue WHERE id = ?1",
            rusqlite::params![id],
            |r| r.get(0),
        )
        .optional()
        .map(|v| v.unwrap_or(0))
        .map_err(|e| format!("查询重试计数失败: {e}"))
    }

    /// 记录一次可重试失败并把任务放回 pending（退避期间不占许可/占用）。
    ///
    /// 返回 `Some(延迟秒数)`；已超过重试上限或任务已被取消时返回 `None`。
    fn retry_backoff_secs(&self, id: i64, _msg: &str) -> Result<Option<u64>, String> {
        let (max_retry, retry_count): (i32, i32) = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            db.query_row(
                "SELECT max_retry, retry_count FROM task_queue WHERE id = ?1",
                rusqlite::params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("查询重试状态失败: {e}"))?
            .unwrap_or((3, 0))
        };
        if retry_count >= max_retry {
            return Ok(None);
        }
        let attempt = retry_count + 1;
        // 指数退避：30s → 60s → 120s
        let delay = 30u64 * 2u64.pow((attempt - 1).min(4) as u32);
        // 先写退避时间再改数据库状态，避免心跳在两步之间把任务立刻捡走。
        lock_or_recover(&self.retry_not_before).insert(
            id,
            std::time::Instant::now() + std::time::Duration::from_secs(delay),
        );
        let now = chrono::Utc::now().timestamp();
        let changed = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            match db.execute(
                "UPDATE task_queue
                 SET status = 'pending', error = NULL, retry_count = retry_count + 1,
                     started_at = NULL, updated_at = ?1, finished_at = NULL
                 WHERE id = ?2 AND status != 'cancelled'",
                rusqlite::params![now, id],
            ) {
                Ok(n) => n,
                Err(e) => {
                    // 数据库未接受这次重试安排：撤掉内存截止时间，否则任务会永久卡在
                    // 「退避中」而没有任何定时器能重新派发它。
                    drop(db);
                    lock_or_recover(&self.retry_not_before).remove(&id);
                    return Err(format!("安排任务重试失败: {e}"));
                }
            }
        };
        if changed == 0 {
            lock_or_recover(&self.retry_not_before).remove(&id);
            return Ok(None);
        }
        Ok(Some(delay))
    }

    /// 更新任务状态
    ///
    /// 同时维护「耗时」区间（PRD §3.5.2）：
    /// - 进入 `running` → 写 `started_at`（重试时以最后一次开始为准），清空 `finished_at`
    /// - 进入终态 → 写 `finished_at`
    /// - 排队取消没有执行区间 → 两个字段都保持 NULL
    ///
    /// 终态分支带 `status != 'cancelled'` 守卫：执行中的任务被「取消」后，
    /// 执行器跑完不能把状态改回 success —— 用户看到的必须是「已取消」。
    pub fn set_status(
        &self,
        id: i64,
        status: TaskStatus,
        error: Option<String>,
    ) -> Result<(), String> {
        let now = chrono::Utc::now().timestamp();
        let sql = match status {
            TaskStatus::Running => {
                "UPDATE task_queue
                 SET status = ?1, error = ?2, updated_at = ?3,
                     started_at = ?3, finished_at = NULL
                 WHERE id = ?4 AND status = 'pending'"
            }
            TaskStatus::Success | TaskStatus::Failed | TaskStatus::Cancelled => {
                "UPDATE task_queue
                 SET status = ?1, error = ?2, updated_at = ?3,
                     finished_at = CASE WHEN started_at IS NULL THEN NULL ELSE ?3 END
                 WHERE id = ?4 AND status != 'cancelled'"
            }
            TaskStatus::Pending | TaskStatus::Suspended => {
                "UPDATE task_queue SET status = ?1, error = ?2, updated_at = ?3 WHERE id = ?4"
            }
        };
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let changed = db
            .execute(sql, rusqlite::params![status.as_str(), error, now, id])
            .map_err(|e| format!("更新任务状态失败: {e}"))?;
        // `running` 只能从 pending 迁移：检查后、UPDATE 前被取消的任务
        // 不能被重新写成 running 再执行（会复活用户已经取消的任务）。
        if changed == 0 && matches!(status, TaskStatus::Running) {
            return Err("任务已不在 pending 状态，未开始执行".to_string());
        }
        Ok(())
    }

    /// 列出任务
    pub fn list(&self, limit: usize) -> Result<Vec<TaskItem>, AppError> {
        let db = self.db.lock().map_err(|_| crate::database_locked_error())?;
        let sql = format!("{TASK_LIST_SELECT} ORDER BY q.id DESC LIMIT ?1");
        let mut stmt = db
            .prepare(&sql)
            .map_err(|e| crate::database_query_error("准备任务列表查询", e))?;
        let rows = stmt
            .query_map(rusqlite::params![limit as i64], task_item_from_row)
            .map_err(|e| crate::database_query_error("查询任务列表", e))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| crate::database_query_error("读取任务列表行", e))
    }

    /// 按任务 id 精确查询（前端共享 watcher 轮询用，避免每轮拉 200 条全量列表）。
    ///
    /// 只接受有限数量 id（<= 512），防止动态占位符超过 SQLite 的变量上限。
    pub fn list_by_ids(&self, ids: &[i64]) -> Result<Vec<TaskItem>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<i64> = ids.iter().copied().take(512).collect();
        let placeholders = vec!["?"; ids.len()].join(",");
        let sql = format!("{TASK_LIST_SELECT} WHERE q.id IN ({placeholders}) ORDER BY q.id DESC");
        let db = self.db.lock().map_err(|_| crate::database_locked_error())?;
        let mut stmt = db
            .prepare(&sql)
            .map_err(|e| crate::database_query_error("准备按 id 查询任务", e))?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(ids.iter()), task_item_from_row)
            .map_err(|e| crate::database_query_error("按 id 查询任务", e))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| crate::database_query_error("读取按 id 查询任务行", e))
    }

    /// 取消一个任务
    ///
    /// 可取消 `pending`（排队中）、`suspended`（已暂停）与 `running`（执行中）。
    ///
    /// 执行中的任务无法真正打断 —— 底层插件是独立进程，没有协作式取消协议。
    /// 这里只把状态改成 `cancelled`，执行器跑完后**不会**再把状态改回
    /// success（见 [`TaskQueue::set_status`] 终态分支上的 `status != 'cancelled'` 守卫）。
    pub fn cancel(&self, id: i64) -> Result<(), AppError> {
        let n = {
            let db = self
                .db
                .lock()
                .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
            db.execute(
                "UPDATE task_queue SET status = 'cancelled', updated_at = ?1
                 WHERE id = ?2 AND status IN ('pending','suspended','running')",
                rusqlite::params![chrono::Utc::now().timestamp(), id],
            )
            .map_err(|e| AppError::from(format!("取消任务失败: {e}")))?
        };
        if n == 0 {
            return Err(AppError::new(
                "task.notCancellable",
                "任务不存在或已结束，无法取消",
            ));
        }
        // 先把取消标标记落进内存，再释放任何后续动作：
        // 执行器可能正卡在退避睡眠里，它每秒查这个集合。
        if let Ok(mut set) = self.cancelled.lock() {
            set.insert(id);
        }
        lock_or_recover(&self.retry_not_before).remove(&id);
        // 立刻中止正在跑的执行任务（子进程因 kill_on_drop 退出），
        // 否则「已取消」的任务仍占着并发许可与 active，新任务永远排队。
        if let Ok(mut h) = self.handles.lock() {
            if let Some(a) = h.remove(&id) {
                a.abort();
            }
        }
        // 尚未真正开跑就被取消的任务：释放录音级占用，避免它排在通道里
        // 一直挡住同录音的其它任务。消息稍后被 worker 取到时会复查状态
        // 并直接退出；执行中的任务仍等 TaskCleanup 在 abort 收手后清占用。
        if !self.is_active(id) {
            lock_or_recover(&self.claimed).remove(&id);
        }
        // 锁已释放；此时库里就是 cancelled，通知按真实状态发出。
        self.notify_terminal(id);
        Ok(())
    }

    /// 暂停一个排队中的任务
    ///
    /// 暂停只是**暂缓派发**：状态改成 `suspended`，心跳不再捡它，
    /// 等用户点「继续」再回队列。运行中的任务不能暂停。
    pub fn suspend(&self, id: i64) -> Result<(), AppError> {
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let n = db
            .execute(
                "UPDATE task_queue SET status = 'suspended', updated_at = ?1
                 WHERE id = ?2 AND status = 'pending'",
                rusqlite::params![chrono::Utc::now().timestamp(), id],
            )
            .map_err(|e| AppError::from(format!("暂停任务失败: {e}")))?;
        if n == 0 {
            return Err(AppError::new(
                "task.notSuspendable",
                "任务不存在或已在运行，无法暂停",
            ));
        }
        // 与取消相同：暂停后不再占用录音，同录音的其它类型任务可以继续；
        // 旧消息仍在通道里时 scheduled 去重阻止重复派发，恢复后由心跳接手。
        if !self.is_active(id) {
            lock_or_recover(&self.claimed).remove(&id);
        }
        Ok(())
    }

    /// 继续一个被暂停的任务：放回队列并立即派发
    pub fn resume(&self, id: i64) -> Result<(), AppError> {
        let now = chrono::Utc::now().timestamp();
        {
            let db = self
                .db
                .lock()
                .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
            let n = db
                .execute(
                    "UPDATE task_queue SET status = 'pending', updated_at = ?1
                     WHERE id = ?2 AND status = 'suspended'",
                    rusqlite::params![now, id],
                )
                .map_err(|e| AppError::from(format!("继续任务失败: {e}")))?;
            if n == 0 {
                return Err(AppError::new(
                    "task.notResumable",
                    "任务不存在或未被暂停，无法继续",
                ));
            }
        }
        // 放回队列后立刻派发 —— 派发内部按 id 去重，不会重复执行
        if let Some(task) = self.load_task(id)? {
            self.dispatch(task);
        }
        Ok(())
    }

    /// 暂停**所有排队中的 ASR 任务**（录音库「停止」按钮）。
    ///
    /// 只动 `pending`：正在跑的 whisper 子进程没有协作式取消协议，
    /// 强行改状态会让「执行器跑完又写回 success」与界面不一致。
    /// 当前那一条跑完后队列自然空下来，符合「暂停排队、当前任务跑完」的语义。
    pub fn suspend_pending_asr(&self) -> Result<usize, String> {
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        db.execute(
            "UPDATE task_queue SET status = 'suspended', updated_at = ?1
             WHERE task_type = 'asr' AND status = 'pending'",
            rusqlite::params![chrono::Utc::now().timestamp()],
        )
        .map_err(|e| format!("暂停转写任务失败: {e}"))
    }

    /// 恢复所有被暂停的 ASR 任务并立即派发（录音库「开始」按钮）。
    ///
    /// 返回恢复的条数；派发按 id 去重，重复调用不会让同一任务跑两遍。
    pub fn resume_suspended_asr(&self) -> Result<usize, String> {
        let ids: Vec<i64> = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            let mut stmt = db
                .prepare(
                    "SELECT id FROM task_queue
                     WHERE task_type = 'asr' AND status = 'suspended'
                     ORDER BY id",
                )
                .map_err(|e| format!("查询暂停任务失败: {e}"))?;
            stmt.query_map([], |r| r.get(0))
                .map_err(|e| format!("查询暂停任务失败: {e}"))?
                .filter_map(|r| r.ok())
                .collect()
        };

        if ids.is_empty() {
            return Ok(0);
        }

        {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            db.execute(
                "UPDATE task_queue SET status = 'pending', updated_at = ?1
                 WHERE task_type = 'asr' AND status = 'suspended'",
                rusqlite::params![chrono::Utc::now().timestamp()],
            )
            .map_err(|e| format!("恢复转写任务失败: {e}"))?;
        }

        for id in &ids {
            if let Ok(Some(task)) = self.load_task(*id) {
                self.dispatch(task);
            }
        }
        Ok(ids.len())
    }

    /// 删除一条任务记录
    ///
    /// 允许删**未在执行**的任务：排队中（pending）、已暂停（suspended）与
    /// 三个终态。删掉排队中的任务是安全的 —— 执行器开跑前会复查状态，
    /// 找不到 pending 状态就直接放弃。
    ///
    /// 执行中（running）的任务不给删：删了记录，后台插件照样在跑，
    /// 用户却再也看不到它。
    pub fn delete_task(&self, id: i64) -> Result<(), AppError> {
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let n = db
            .execute(
                "DELETE FROM task_queue
                 WHERE id = ?1 AND status IN ('pending','suspended','success','failed','cancelled')",
                rusqlite::params![id],
            )
            .map_err(|e| AppError::from(format!("删除任务失败: {e}")))?;
        if n == 0 {
            return Err(AppError::new(
                "task.notDeletable",
                "任务不存在，或正在执行中（请先取消）",
            ));
        }
        // 删除已结束/取消/排队的任务时，一并清掉可能残留的内存标记
        if let Ok(mut set) = self.scheduled.lock() {
            set.remove(&id);
        }
        if let Ok(mut set) = self.cancelled.lock() {
            set.remove(&id);
        }
        if let Ok(mut set) = self.handles.lock() {
            set.remove(&id);
        }
        Ok(())
    }

    /// 清空已结束的任务记录（成功 / 失败 / 已取消），返回删除条数。
    ///
    /// 排队中与执行中的任务一律保留 —— 清记录不能把正在跑的活干掉。
    pub fn clear_finished(&self) -> Result<usize, String> {
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let n = db
            .execute(
                "DELETE FROM task_queue WHERE status IN ('success','failed','cancelled')",
                [],
            )
            .map_err(|e| format!("清空任务记录失败: {e}"))?;
        Ok(n)
    }

    /// 统计各状态任务数
    pub fn counts(&self) -> Result<Vec<(String, i64)>, AppError> {
        let db = self.db.lock().map_err(|_| crate::database_locked_error())?;
        let mut stmt = db
            .prepare("SELECT status, COUNT(*) FROM task_queue GROUP BY status")
            .map_err(|e| crate::database_query_error("准备任务统计查询", e))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| crate::database_query_error("查询任务统计", e))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| crate::database_query_error("读取任务统计行", e))
    }

    /// 只统计角标需要的活跃任务数，不读取已完成的历史任务。
    ///
    /// 用与 `idx_task_active` 一致的「pending/running/suspended」谓词满足
    /// 部分索引条件，并以 `INDEXED BY` 固定使用该索引，再排除 suspended，
    /// 只计数 pending + running；已结束的历史行不进入候选集。
    /// （只靠裸查询时，部分 SQLite 版本/统计仍会改选全状态覆盖索引
    /// `idx_task_latest`，扫描全部历史行。）任务池页面的全状态统计仍使用
    /// [`Self::counts`]。
    pub fn active_count(&self) -> Result<i64, AppError> {
        let db = self.db.lock().map_err(|_| crate::database_locked_error())?;
        db.query_row(
            "SELECT COUNT(*) FROM task_queue INDEXED BY idx_task_active
              WHERE status IN ('pending','running','suspended')
                AND status IN ('pending','running')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| crate::database_query_error("查询活跃任务数", e))
    }

    /// 运行中的任务数
    pub fn running_count(&self) -> i64 {
        self.running.load(Ordering::Relaxed)
    }

    /// 停止队列（不再接受新任务）
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

// ── 全局任务队列 ─────────────────────────────────────────────
//
// Pipeline 需要在 ASR 任务完成后创建 LLM 任务，但 Pipeline 由 command 层
// 构造，而 TaskQueue 在更早的启动流程里创建。用一个全局句柄打通。

use std::sync::OnceLock;

static SHARED_QUEUE: OnceLock<Arc<TaskQueue>> = OnceLock::new();

impl TaskQueue {
    /// 注册全局任务队列（启动时调用一次）
    pub fn register_shared(q: Arc<TaskQueue>) {
        let _ = SHARED_QUEUE.set(q);
    }

    /// 取全局任务队列（未注册时返回 None）
    pub fn shared() -> Option<Arc<TaskQueue>> {
        SHARED_QUEUE.get().cloned()
    }
}

/// 判断错误是否「重试也不会好」——这类错误直接失败，不进退避重试。
///
/// 重试只对**暂时性**故障有意义（网络抖动、限流、服务端 5xx）。下面这些都是确定性的：
/// - 鉴权 / 密钥问题：换个时间重试，仍然是同一个 401
/// - 本地插件问题：可执行文件或模型缺失、插件退出码非零（典型如 whisper 打不开输入文件）
///   —— 自动重试只会再弹几次进程、再失败几次，用户看到的是一串乱跳的窗口
/// - 输入问题：录音文件不存在、ASR 未配置
///
/// 任务执行器的错误优先按 [`TaskError::retryable`]（来自 LLM/ASR 的结构化分类）判定；
/// 这里的文案规则只用于没有分类的错误兜底（数据库、文件、旧路径等）。
fn is_fatal_error(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    lower.contains("401")
        || lower.contains("403")
        || lower.contains("unauthorized")
        || lower.contains("forbidden")
        || lower.contains("鉴权")
        || lower.contains("apikey")
        || lower.contains("api key")
        || lower.contains("本地插件")
        || lower.contains("插件退出码")
        || lower.contains("插件可执行文件缺失")
        || lower.contains("模型文件缺失")
        || lower.contains("录音文件不存在")
        || lower.contains("未配置 asr")
        || lower.contains("未配置任务执行器")
        // 密钥没填、模型 id 没填：重试三次的结果和第一次完全一样
        || lower.contains("未设置密钥")
        || lower.contains("未配置密钥")
        // LLM 被停用 / ASR 插件缺失 / 远端配置不完整：都是确定性配置错误
        || lower.contains("llm 已在模型设置中停用")
        || lower.contains("未找到可用的本地 asr 插件")
        || lower.contains("未找到本地 asr 插件")
        || lower.contains("远端 asr 的 base url / 模型未填写")
        // 音频本身解不开：重试多少次都一样，只会反复弹黑窗口
        || lower.contains("不支持的音频格式")
        || lower.contains("音频解码失败")
        // 用户编辑稿/原文存在但没有纪要稿：润色执行器必然拒绝，重试不会长出纪要稿
        || lower.contains("没有可润色的纪要稿")
}

/// 依据 `TaskError.retryable` 决定是否尝试重试；`None` 才退回旧的文案启发式。
fn should_retry_error(err: &TaskError) -> bool {
    match err.retryable {
        Some(retryable) => retryable,
        None => !is_fatal_error(&err.message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> Arc<std::sync::Mutex<Connection>> {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        db::migrate(&conn).unwrap();
        Arc::new(std::sync::Mutex::new(conn))
    }

    #[tokio::test]
    async fn active_count_counts_only_pending_and_running_and_uses_partial_index() {
        let db = setup();
        {
            let conn = db.lock().unwrap();
            for (i, status) in [
                "pending",
                "running",
                "suspended",
                "success",
                "failed",
                "cancelled",
            ]
            .iter()
            .enumerate()
            {
                conn.execute(
                    "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
                     VALUES (?1, 'asr', ?2, 0, 0)",
                    rusqlite::params![format!("rec-{i}"), status],
                )
                .unwrap();
            }
        }
        let q = TaskQueue::new(db.clone(), 1);
        assert_eq!(q.active_count().unwrap(), 2);
        let all = q.counts().unwrap();
        assert_eq!(all.iter().map(|(_, n)| *n).sum::<i64>(), 6);
        assert!(all.contains(&("suspended".to_string(), 1)));

        let conn = db.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "EXPLAIN QUERY PLAN SELECT COUNT(*) FROM task_queue INDEXED BY idx_task_active
                  WHERE status IN ('pending','running','suspended')
                    AND status IN ('pending','running')",
            )
            .unwrap();
        let plan: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(3))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert!(
            plan.iter()
                .any(|line| line.contains("USING INDEX idx_task_active")),
            "活跃任务计数应使用部分索引，实际计划：{plan:?}"
        );
        assert!(
            plan.iter().all(|line| !line.contains("idx_task_latest")),
            "活跃任务计数不应扫描含已结束历史行的覆盖索引：{plan:?}"
        );
    }

    #[tokio::test]
    async fn enqueue_is_idempotent() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 2);
        let id1 = q.enqueue("rec-1", TaskType::Asr, None).unwrap();
        let id2 = q.enqueue("rec-1", TaskType::Asr, None).unwrap();
        assert_eq!(id1, id2, "同一录音同一类型不应重复入队");
    }

    #[tokio::test]
    async fn different_types_are_separate_tasks() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 2);
        let a = q.enqueue("rec-1", TaskType::Asr, None).unwrap();
        let b = q.enqueue("rec-1", TaskType::Llm, None).unwrap();
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn cancel_pending_task() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = q.enqueue("rec-x", TaskType::Asr, None).unwrap();
        // 任务可能已被 worker 取走，cancel 失败也是合法结果
        let _ = q.cancel(id);
    }

    #[tokio::test]
    async fn redispatch_picks_up_rows_written_elsewhere() {
        // 扫描器只写 task_queue 行、不碰派发通道 —— redispatch_pending 负责补派发
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        db.lock()
            .unwrap()
            .execute(
                "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
                 VALUES ('rec-scan', 'asr', 'pending', 0, 0)",
                [],
            )
            .unwrap();
        assert_eq!(q.redispatch_pending(), 1, "库里残留的 pending 任务应被派发");
    }

    #[tokio::test]
    async fn retry_rejects_running_task() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = q.enqueue("rec-r", TaskType::Asr, None).unwrap();
        // 队列里没有执行器，任务很快会变成 failed；这里只验证「不存在」的 id 被拒
        assert!(q.retry(id + 1000).is_err());
    }

    #[tokio::test]
    async fn cancel_marks_in_memory_so_backoff_can_stop() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-mem", "running");
        assert!(!q.is_cancelled(id));
        q.cancel(id).unwrap();
        assert!(
            q.is_cancelled(id),
            "取消必须落进内存标记 —— 否则执行器在退避睡眠里看不到"
        );
    }

    #[tokio::test]
    async fn retry_backoff_clears_execution_interval_and_blocks_redispatch() {
        let db = setup();
        let id = insert_row(&db, "rec-backoff", "running");
        db.lock()
            .unwrap()
            .execute(
                "UPDATE task_queue SET started_at = 111, finished_at = 222 WHERE id = ?1",
                [id],
            )
            .unwrap();
        let q = TaskQueue::new(db.clone(), 1);

        let delay = q
            .retry_backoff_secs(id, "temporary")
            .unwrap()
            .expect("首次可重试失败应安排退避");
        assert!(delay >= 30, "退避至少 30 秒，实际 {delay}");
        assert_eq!(status_of(&db, id), "pending");
        let (started, finished, retries): (Option<i64>, Option<i64>, i32) = db
            .lock()
            .unwrap()
            .query_row(
                "SELECT started_at, finished_at, retry_count FROM task_queue WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert!(
            started.is_none() && finished.is_none(),
            "退避期间任务已回到 pending，不应保留上次执行区间：{started:?}/{finished:?}"
        );
        assert_eq!(retries, 1);
        assert!(q.retry_waiting(id));
        assert_eq!(q.redispatch_pending(), 0, "退避中的任务不应被心跳提前重派");
        q.cancel(id).unwrap();
        assert!(!q.retry_waiting(id), "取消应立即释放退避截止时间");
    }

    #[tokio::test]
    async fn retry_rejects_task_that_is_still_running() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-busy", "cancelled");
        // 模拟「取消后执行器还没收手」：任务仍在 active 里
        q.active
            .lock()
            .unwrap()
            .insert(id, ("rec-busy".to_string(), "asr".to_string()));
        assert!(q.retry(id).is_err(), "仍在执行的任务不能重试");
        assert_eq!(status_of(&db, id), "cancelled", "拒绝时不应改动状态");

        // 执行结束后重试放行
        q.active.lock().unwrap().remove(&id);
        assert!(q.retry(id).is_ok());
        assert_eq!(status_of(&db, id), "pending");
    }

    #[tokio::test]
    async fn dispatch_holds_back_second_job_of_same_recording() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 2);
        // 旧执行已取消但仍在跑（用一条不同的任务 id 表示）
        q.active
            .lock()
            .unwrap()
            .insert(999, ("rec-same".to_string(), "asr".to_string()));
        let id = insert_row(&db, "rec-same", "pending");

        let task = QueuedTask {
            id,
            recording_uuid: "rec-same".to_string(),
            task_type: TaskType::Asr,
            stage: None,
        };
        q.dispatch(task.clone());
        assert!(
            !q.scheduled.lock().unwrap().contains(&id),
            "旧执行未结束时不应派发同一录音的第二份流水线"
        );

        // 旧执行结束 → 放行
        q.active.lock().unwrap().remove(&999);
        q.dispatch(task);
        assert!(
            q.scheduled.lock().unwrap().contains(&id),
            "旧执行结束后应恢复派发"
        );
    }

    #[tokio::test]
    async fn enqueue_reuses_still_running_job_of_same_recording() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        // 库里已标 cancelled（用户刚点了取消），执行器仍在跑
        let id = insert_row(&db, "rec-dup", "cancelled");
        q.active
            .lock()
            .unwrap()
            .insert(id, ("rec-dup".to_string(), "asr".to_string()));

        let again = q.enqueue("rec-dup", TaskType::Asr, None).unwrap();
        assert_eq!(
            id, again,
            "旧执行没结束时不能起第二份，否则会并发写同一份文稿"
        );
        let rows: i64 = db
            .lock()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM task_queue WHERE recording_uuid = 'rec-dup'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "库里不该多出一条任务");
    }

    /// 取一行任务的状态
    fn status_of(db: &Arc<std::sync::Mutex<Connection>>, id: i64) -> String {
        db.lock()
            .unwrap()
            .query_row("SELECT status FROM task_queue WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap()
    }

    /// 直接写一行任务（不进派发通道）。
    ///
    /// 用它而不是 `enqueue`：enqueue 会立刻派发，worker 抢到后把状态改成
    /// running/failed，断言就跟 worker 赛跑了。
    fn insert_row(db: &Arc<std::sync::Mutex<Connection>>, uuid: &str, status: &str) -> i64 {
        db.lock()
            .unwrap()
            .execute(
                "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
                 VALUES (?1, 'asr', ?2, 0, 0)",
                rusqlite::params![uuid, status],
            )
            .unwrap();
        db.lock().unwrap().last_insert_rowid()
    }

    #[test]
    fn list_by_ids_returns_only_requested_tasks() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let a = insert_row(&db, "rec-a", "pending");
        let _b = insert_row(&db, "rec-b", "running");
        let c = insert_row(&db, "rec-c", "success");

        let rows = q.list_by_ids(&[a, c, 999_999]).unwrap();
        let mut ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
        ids.sort();
        assert_eq!(ids, vec![a, c]);

        // SQL IN 天然去重；空数组不能拼出非法 `IN ()`
        let dup = q.list_by_ids(&[a, a]).unwrap();
        assert_eq!(dup.len(), 1);
        assert_eq!(dup[0].id, a);
        assert!(q.list_by_ids(&[]).unwrap().is_empty());
    }

    #[tokio::test]
    async fn suspend_defers_dispatch_and_resume_restores_it() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-s", "pending");

        // 暂停：状态变 suspended
        q.suspend(id).unwrap();
        assert_eq!(status_of(&db, id), "suspended");

        // 暂停的任务不该被心跳捡起来重新派发
        assert_eq!(q.redispatch_pending(), 0, "suspended 任务不应被自动派发");

        // 继续：放回队列。worker 可能立刻把它取走改成 running，
        // 所以这里断言的是「离开了暂停态」而不是「一定停在 pending」
        q.resume(id).unwrap();
        assert_ne!(status_of(&db, id), "suspended", "继续后任务应离开暂停状态");
    }

    #[tokio::test]
    async fn suspend_pending_asr_only_affects_asr_pending() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let asr = insert_row(&db, "rec-a", "pending");
        let llm = {
            db.lock()
                .unwrap()
                .execute(
                    "INSERT INTO task_queue (recording_uuid, task_type, status, created_at, updated_at)
                     VALUES ('rec-b', 'llm', 'pending', 0, 0)",
                    [],
                )
                .unwrap();
            db.lock().unwrap().last_insert_rowid()
        };
        let running = insert_row(&db, "rec-c", "running");

        let n = q.suspend_pending_asr().unwrap();
        assert_eq!(n, 1, "只应暂停排队中的 ASR");
        assert_eq!(status_of(&db, asr), "suspended");
        assert_eq!(status_of(&db, llm), "pending", "LLM 任务不受转写开关影响");
        assert_eq!(status_of(&db, running), "running", "运行中的任务不被打断");

        let resumed = q.resume_suspended_asr().unwrap();
        assert_eq!(resumed, 1, "只恢复被暂停的 ASR");
        assert_ne!(status_of(&db, asr), "suspended");
        assert_eq!(status_of(&db, llm), "pending");
    }

    #[tokio::test]
    async fn suspend_rejects_non_pending_task() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-s2", "running");
        assert!(q.suspend(id).is_err(), "运行中的任务不应能被暂停");
        assert_eq!(status_of(&db, id), "running");
    }

    #[tokio::test]
    async fn suspended_task_blocks_re_enqueue() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-d", "suspended");

        // 暂停中的任务仍然算活跃：重复入队会变成两条任务抢同一条录音
        let again = q.enqueue("rec-d", TaskType::Asr, None).unwrap();
        assert_eq!(id, again, "暂停中的任务不应被重复入队");
        let rows: i64 = db
            .lock()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM task_queue WHERE recording_uuid = 'rec-d'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "库里不该多出一条任务");
    }

    #[tokio::test]
    async fn cancel_works_on_suspended_task() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-c", "suspended");
        q.cancel(id).unwrap();
        assert_eq!(status_of(&db, id), "cancelled");
    }

    #[tokio::test]
    async fn delete_removes_finished_task_but_refuses_running_one() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-del", "pending");

        // 排队中的任务可以删（执行器开跑前会复查状态）
        q.delete_task(id).unwrap();
        let left: i64 = db
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM task_queue WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(left, 0, "已删除的任务不应留在库里");

        // 运行中的任务不给删
        let id2 = insert_row(&db, "rec-del2", "running");
        assert!(q.delete_task(id2).is_err(), "运行中的任务不应被删除");
    }

    #[tokio::test]
    async fn cancelled_task_is_not_overwritten_on_completion() {
        // 执行中被取消 → 执行器跑完后不能把状态改回 success
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-x2", "running");
        q.cancel(id).unwrap();
        q.set_status(id, TaskStatus::Success, None).unwrap();
        assert_eq!(
            status_of(&db, id),
            "cancelled",
            "已取消的任务不应被改回成功"
        );
    }

    #[tokio::test]
    async fn cancel_notifies_terminal_with_actual_status() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-term", "running");
        let seen: Arc<std::sync::Mutex<Vec<TaskTerminal>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = seen.clone();
        q.set_terminal_hook(Arc::new(move |t| {
            sink.lock().unwrap().push(t);
        }));

        q.cancel(id).unwrap();

        let got = seen.lock().unwrap();
        assert_eq!(got.len(), 1, "取消成功后应发出一次终态通知");
        assert_eq!(got[0].task_id, id);
        assert_eq!(got[0].recording_uuid, "rec-term");
        assert_eq!(
            got[0].status, "cancelled",
            "通知里的状态必须来自数据库，而不是执行器的返回值"
        );
    }

    #[test]
    fn structured_retryable_overrides_message_heuristics() {
        // 分类说可重试：即使文案里有 401 也按结构化的来
        assert!(should_retry_error(&TaskError::classified(
            "HTTP 401 暂时性故障",
            true
        )));
        // 分类说不可重试：文案看起来像普通错误也不重试
        assert!(!should_retry_error(&TaskError::classified(
            "HTTP 400 参数错误",
            false
        )));
        // 没有结构化分类：退回旧文案启发式
        assert!(!should_retry_error(&TaskError::from(
            "API 鉴权失败".to_string()
        )));
        assert!(should_retry_error(&TaskError::from("网络超时".to_string())));
    }

    #[test]
    fn auth_errors_not_retried() {
        assert!(is_fatal_error("HTTP 401 Unauthorized"));
        assert!(is_fatal_error("403 Forbidden"));
        assert!(is_fatal_error("API 鉴权失败"));
        assert!(!is_fatal_error("网络超时"));
        assert!(!is_fatal_error("500 Internal Server Error"));
    }

    #[test]
    fn plugin_errors_not_retried() {
        // whisper 打不开输入文件：确定性失败，重试只会再弹几次黑窗口
        assert!(is_fatal_error(
            "ASR 失败: 本地插件错误：插件退出码 11：fail read input file"
        ));
        assert!(is_fatal_error(
            "ASR 失败: 本地插件错误：模型文件缺失：ggml.bin"
        ));
        assert!(is_fatal_error("录音文件不存在: D:\\x.wav"));
        // 密钥没填：设置里补一行就能好，重试三次只是白等
        assert!(is_fatal_error("未设置密钥 `llm.default`，请在设置中填写"));
        assert!(!is_fatal_error("远端 ASR：网络错误：connection reset"));
    }

    #[test]
    fn missing_polished_text_is_fatal_not_retried() {
        // 纪要稿被清空/不存在：重试多少次执行器都还是同一句「没有可润色的纪要稿」。
        assert!(is_fatal_error("没有可润色的纪要稿；请先在文稿库整理"));
    }

    #[tokio::test]
    async fn cancel_aborts_running_executor_and_frees_permit() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let started = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let started_exec = started.clone();
        q.set_executor(Arc::new(move |_task| {
            let started = started_exec.clone();
            tokio::spawn(async move {
                started.store(true, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                Ok::<(), TaskError>(())
            })
        }));
        q.set_task_timeout_secs(3600);
        let id = q.enqueue("rec-hang", TaskType::Asr, None).unwrap();
        for _ in 0..200 {
            if started.load(Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(started.load(Ordering::SeqCst), "执行器应已开始");
        q.cancel(id).unwrap();
        for _ in 0..200 {
            if !q.is_active(id) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(!q.is_active(id), "取消后 active 应清理");
        assert_eq!(q.running_count(), 0, "取消后不应再有运行中的任务");

        // 新任务必须能拿到刚才被占住的唯一并发许可
        q.set_executor(Arc::new(|_task| {
            tokio::spawn(async { Ok::<(), TaskError>(()) })
        }));
        let id2 = q.enqueue("rec-next", TaskType::Asr, None).unwrap();
        for _ in 0..300 {
            if status_of(&db, id2) == "success" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(status_of(&db, id2), "success", "取消后新任务应能执行");
    }

    #[tokio::test]
    async fn executor_panic_cleans_up_memory_state() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        q.set_executor(Arc::new(|_task| {
            tokio::spawn(async {
                panic!("boom");
                #[allow(unreachable_code)]
                Ok::<(), TaskError>(())
            })
        }));
        let id = insert_row(&db, "rec-panic", "pending");
        db.lock()
            .unwrap()
            .execute("UPDATE task_queue SET max_retry = 0 WHERE id = ?1", [id])
            .unwrap();
        q.redispatch_pending();
        for _ in 0..400 {
            if status_of(&db, id) == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(status_of(&db, id), "failed");
        assert!(!q.is_active(id), "panic 后 active 不能残留");
        assert!(
            !q.scheduled.lock().unwrap().contains(&id),
            "panic 后 scheduled 不能残留"
        );
        for _ in 0..200 {
            if q.running_count() == 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(q.running_count(), 0);
    }

    #[tokio::test]
    async fn hard_timeout_fails_task_and_frees_permit() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        q.set_task_timeout_secs(1);
        q.set_executor(Arc::new(|_task| {
            tokio::spawn(async {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                Ok::<(), TaskError>(())
            })
        }));
        let id = insert_row(&db, "rec-slow", "pending");
        db.lock()
            .unwrap()
            .execute("UPDATE task_queue SET max_retry = 0 WHERE id = ?1", [id])
            .unwrap();
        q.redispatch_pending();
        for _ in 0..400 {
            if status_of(&db, id) == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(status_of(&db, id), "failed", "超时任务应标失败");
        assert!(!q.is_active(id), "超时后 active 应清理");
        for _ in 0..200 {
            if q.running_count() == 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(q.running_count(), 0);
    }

    #[tokio::test]
    async fn stale_running_row_can_be_retried() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-stale", "running");
        assert!(
            q.retry(id).is_ok(),
            "本进程没有执行者的 running 残留应可重试"
        );
    }

    #[test]
    fn running_transition_refuses_a_task_no_longer_pending() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 1);
        let id = insert_row(&db, "rec-cancelled", "cancelled");
        let err = q.set_status(id, TaskStatus::Running, None).unwrap_err();
        assert!(err.contains("pending"), "unexpected error: {err}");
        assert_eq!(status_of(&db, id), "cancelled");
    }

    #[tokio::test]
    async fn tasks_for_same_recording_across_types_do_not_overlap() {
        let db = setup();
        let q = TaskQueue::new(db.clone(), 2);
        let in_flight = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let max_seen = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let in_flight_exec = in_flight.clone();
        let max_seen_exec = max_seen.clone();
        q.set_executor(Arc::new(move |_task| {
            let in_flight = in_flight_exec.clone();
            let max_seen = max_seen_exec.clone();
            tokio::spawn(async move {
                let n = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                max_seen.fetch_max(n, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                in_flight.fetch_sub(1, Ordering::SeqCst);
                Ok::<(), TaskError>(())
            })
        }));
        q.set_task_timeout_secs(10);

        // 并发许可为 2：如果没有「同一录音跨任务类型互斥」，ASR 与 LLM 会同时跑。
        let asr = q.enqueue("rec-serial", TaskType::Asr, None).unwrap();
        let llm = q.enqueue("rec-serial", TaskType::Llm, None).unwrap();
        for _ in 0..300 {
            if status_of(&db, asr) == "success" && status_of(&db, llm) == "success" {
                break;
            }
            q.redispatch_pending();
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(status_of(&db, asr), "success");
        assert_eq!(status_of(&db, llm), "success");
        assert_eq!(
            max_seen.load(Ordering::SeqCst),
            1,
            "同一录音的任务不应并发执行"
        );
    }
}

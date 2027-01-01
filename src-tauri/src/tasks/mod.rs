//! VoiceDrawer · 声屉 —— 任务调度
//!
//! - [`queue`]：任务池（并发控制、持久化、重试、崩溃恢复）
//! - [`chunk`]：音频分片（字节预算驱动 + 重叠去重）

pub mod chunk;
pub mod queue;

pub use chunk::{Chunk, ChunkParams, ChunkPlan};
pub use queue::{QueuedTask, TaskQueue};

//! VoiceDrawer · 声屉 —— 录音库
//!
//! - [`scan`]：增量扫描（stat 优先，变化才哈希）
//! - [`archive`]：归档命名规则

pub mod archive;
pub mod scan;

pub use scan::Scanner;

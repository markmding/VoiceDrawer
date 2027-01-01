//! VoiceDrawer · 声屉 —— 外部进程启动工具
//!
//! 主程序会以子进程方式调用 whisper-cli 与 pandoc。在 Windows 上，只要父进程
//! 是 GUI 程序（没有自己的控制台），`CreateProcess` 默认会给子进程**新建一个
//! 控制台窗口** —— 转写几十个录音就会看到黑窗口一个接一个往外蹦。
//!
//! 这里统一给子进程挂上 `CREATE_NO_WINDOW`（`0x08000000`）：进程照常运行、
//! stdout/stderr 管道照常可用，只是不再分配可见的控制台窗口。
//!
//! 非 Windows 平台无需此标志，函数是空操作。

use std::sync::Mutex;

/// 版本探测（pandoc / ffmpeg / fc-list）的统一上限：卡死的程序不能把体检拖成永久等待。
pub(crate) const VERSION_PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Windows 的「不创建控制台窗口」进程创建标志
#[cfg(target_os = "windows")]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 已启动、尚未结束的子进程 PID。
///
/// 主程序退出时统一终止这些进程，避免 ASR / pandoc / llama-server 变成
/// 孤儿进程继续占用 CPU 与内存。登记表只在进程生命周期内使用，不做持久化。
static CHILDREN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// 登记一个子进程 PID。
pub fn register_child(pid: u32) {
    if let Ok(mut guard) = CHILDREN.lock() {
        if !guard.contains(&pid) {
            guard.push(pid);
        }
    }
}

/// 注销一个子进程 PID（进程已自行结束）。
pub fn unregister_child(pid: u32) {
    if let Ok(mut guard) = CHILDREN.lock() {
        guard.retain(|p| *p != pid);
    }
}

/// RAII 守卫：离开作用域时自动注销 PID。
///
/// 一次性插件（ASR / pandoc）用这个包住子进程句柄；即使调用方提前返回或
/// future 被取消，也不会在登记表里留下过期 PID。
pub struct ChildGuard {
    pid: Option<u32>,
}

impl ChildGuard {
    /// 登记并托管一个子进程 PID。
    pub fn new(pid: Option<u32>) -> Self {
        if let Some(p) = pid {
            register_child(p);
        }
        Self { pid }
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(p) = self.pid {
            unregister_child(p);
        }
    }
}

/// 终止所有登记的子进程（主程序退出时调用）。
///
/// 先清空登记表再逐个终止：清理过程本身失败也不会让后续调用反复尝试。
pub fn kill_all_children() {
    let pids: Vec<u32> = match CHILDREN.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(_) => return,
    };
    for pid in pids {
        kill_pid(pid);
    }
}

fn kill_pid(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        // `/T` 连同子进程树一起终止：llama-server 之类的插件可能再拉起子进程。
        let mut cmd = std::process::Command::new("taskkill");
        silent(&mut cmd);
        let _ = cmd.args(["/F", "/T", "/PID", &pid.to_string()]).output();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("kill")
            .arg("-9")
            .arg(pid.to_string())
            .output();
    }
}

/// 给 `std::process::Command` 挂上静默标志（Windows 有效，其余平台空操作）。
pub fn silent(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
    cmd
}

/// 给 `tokio::process::Command` 挂上静默标志。
///
/// tokio 的命令类型没有实现 std 的 `CommandExt`，需要先取出内部的
/// `std::process::Command` 再设置 —— 标志只在 `spawn` 时生效，此时设置有效。
pub fn silent_tokio(cmd: &mut tokio::process::Command) -> &mut tokio::process::Command {
    #[cfg(target_os = "windows")]
    {
        silent(cmd.as_std_mut());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 设置静默标志后命令仍可正常构造并执行（标志不改变语义）。
    #[test]
    fn silent_keeps_command_usable() {
        #[cfg(target_os = "windows")]
        {
            let mut cmd = std::process::Command::new("cmd");
            silent(&mut cmd).arg("/C").arg("exit 0");
            let status = cmd.status().expect("cmd 应可执行");
            assert!(status.success());
        }
        #[cfg(not(target_os = "windows"))]
        {
            let mut cmd = std::process::Command::new("true");
            silent(&mut cmd);
            assert!(cmd.status().expect("true 应可执行").success());
        }
    }

    #[test]
    fn child_guard_registers_and_unregisters() {
        let pid = 4_242_424u32;
        {
            let _guard = ChildGuard::new(Some(pid));
            assert!(CHILDREN.lock().unwrap().contains(&pid));
        }
        assert!(!CHILDREN.lock().unwrap().contains(&pid));
    }
}

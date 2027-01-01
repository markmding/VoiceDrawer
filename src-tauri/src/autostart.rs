//! 开机自启动（Windows：当前用户注册表 Run 项）
//!
//! 使用当前用户（HKCU）而不是 HKLM，不需要管理员权限。写入的命令行是
//! `"<当前 exe>" --autostart`，启动时由主程序识别该参数并隐藏到托盘。
//! 关闭开关时只删除本应用自己的 Run 值，不触碰其他启动项。

use std::path::Path;

/// Run 项下的值名，也是卸载/关闭时删除的目标。
const VALUE_NAME: &str = "VoiceDrawer";
/// Windows 当前用户的开机启动注册表位置。
#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 自启动时传给主程序的参数。
pub const AUTOSTART_ARG: &str = "--autostart";

/// 生成注册表里保存的命令行：路径加引号，后跟自启动参数。
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

/// 当前进程是否由开机自启动项拉起。
pub fn launched_by_autostart() -> bool {
    std::env::args().any(|arg| arg == AUTOSTART_ARG)
}

/// 写入或删除当前用户的开机启动项。
pub fn sync(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        sync_windows(enabled)
    }
    #[cfg(not(windows))]
    {
        if enabled {
            Err("当前平台暂不支持开机自动启动".to_string())
        } else {
            Ok(())
        }
    }
}

#[cfg(windows)]
fn sync_windows(enabled: bool) -> Result<(), String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu
        .create_subkey(RUN_KEY)
        .map_err(|e| format!("打开开机启动注册表失败: {e}"))?;

    let command = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("读取程序路径失败: {e}"))?;
        Some(command_line(&exe))
    } else {
        None
    };
    write_run_value(&run, VALUE_NAME, command.as_deref())
}

/// 写入或删除 Run 项下的单个值。`command == None` 表示删除。
/// 独立成函数便于用临时注册表子键测试，不触碰真实开机启动项。
#[cfg(windows)]
fn write_run_value(
    run: &winreg::RegKey,
    value_name: &str,
    command: Option<&str>,
) -> Result<(), String> {
    if let Some(command) = command {
        let command = command.to_string();
        run.set_value(value_name, &command)
            .map_err(|e| format!("写入开机启动项失败: {e}"))?;
    } else {
        match run.delete_value(value_name) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("移除开机启动项失败: {e}")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_quotes_exe_and_adds_autostart_flag() {
        let exe = Path::new(r"C:\Apps\VoiceDrawer\VoiceDrawer.exe");
        assert_eq!(
            command_line(exe),
            r#""C:\Apps\VoiceDrawer\VoiceDrawer.exe" --autostart"#
        );
    }

    #[cfg(windows)]
    #[test]
    fn registry_roundtrip_uses_temporary_key_and_removes_value() {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let root = format!(r"Software\VoiceDrawerAutostartTest-{}", std::process::id());
        let (test_key, _) = hkcu.create_subkey(&root).unwrap();
        let (run, _) = test_key.create_subkey("Run").unwrap();
        let command = r#""C:\Apps\VoiceDrawer\VoiceDrawer.exe" --autostart"#;

        write_run_value(&run, "VoiceDrawerTest", Some(command)).unwrap();
        let saved: String = run.get_value("VoiceDrawerTest").unwrap();
        assert_eq!(saved, command);
        write_run_value(&run, "VoiceDrawerTest", None).unwrap();
        assert!(run.get_value::<String, _>("VoiceDrawerTest").is_err());

        drop(run);
        drop(test_key);
        let _ = hkcu.delete_subkey_all(&root);
    }
}

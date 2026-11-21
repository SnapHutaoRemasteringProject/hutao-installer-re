use anyhow::{anyhow, Result};
use std::process::Command;

/// 隐藏控制台窗口运行命令（安装器是 GUI 程序）。
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub fn command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// 执行 PowerShell 脚本并返回 stdout。
pub fn powershell(script: &str) -> Result<String> {
    let output = command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let out = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(anyhow!(
            "PowerShell failed: {} {}",
            err,
            out
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// 执行 PowerShell 脚本，忽略输出与退出码（用于广播等“尽力而为”的操作）。
pub fn powershell_ignore(script: &str) {
    let _ = command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output();
}

/// 运行并等待，不关心结果。
pub fn spawn_detached(program: &str, args: &[&str]) -> Result<()> {
    command(program).args(args).spawn()?;
    Ok(())
}


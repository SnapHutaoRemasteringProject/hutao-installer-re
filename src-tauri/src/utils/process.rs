use anyhow::{anyhow, Result};
use crate::utils::shell;

/// Snap Hutao 主程序名（与安装包内可执行文件一致）。
pub const HUTAO_EXE: &str = crate::installer::APP_EXE_NAME;

/// 在进程列表中查找 Snap Hutao，返回 `(是否运行, pid)`。
///
/// 使用 `tasklist /FO CSV` 而不是 Win32 快照 API：结果等价，且不依赖 unsafe 代码。
pub fn is_hutao_running() -> (bool, u32) {
    let output = match shell::command("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {HUTAO_EXE}"), "/FO", "CSV", "/NH"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return (false, 0),
    };
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('"') {
            continue;
        }
        // "Snap.Hutao.Remastered.exe","1234","Console","1","123,456 K"
        let mut fields = line.split("\",\"");
        let name = fields.next().unwrap_or("").trim_matches('"');
        if !name.eq_ignore_ascii_case(HUTAO_EXE) {
            continue;
        }
        let pid = fields
            .next()
            .unwrap_or("0")
            .trim_matches('"')
            .trim()
            .parse::<u32>()
            .unwrap_or(0);
        if pid != 0 {
            return (true, pid);
        }
    }
    (false, 0)
}

/// 结束指定进程。
pub fn kill_process(pid: u32) -> Result<()> {
    let output = shell::command("taskkill")
        .args(["/PID", &pid.to_string(), "/F", "/T"])
        .output()?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(anyhow!("Failed to terminate process: {err}"));
    }
    Ok(())
}



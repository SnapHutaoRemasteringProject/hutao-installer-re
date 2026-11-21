//! 单实例控制。
//!
//! 原始实现使用命名互斥体 `HUTAO-INSTALLER-SINGLETON`，并通过内部参数
//! `-sic` / `-siw` / `-sim` 让已有实例切换到对应窗口。这里用等价语义实现：
//! 启动时检查是否存在同名的另一个进程，若存在则唤醒其窗口并退出当前进程。

use crate::utils::shell;

#[allow(dead_code)]
pub const MSG_SWITCH_MAIN: &str = "-sic";
#[allow(dead_code)]
pub const MSG_SWITCH_WEBVIEW: &str = "-siw";
#[allow(dead_code)]
pub const MSG_SWITCH_WV2: &str = "-sim";

/// 返回当前进程的可执行文件名（例如 `Snap.Hutao.Deployment.exe`）。
fn self_image_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "hutao-installer.exe".to_string())
}

/// 列出所有同名进程的 pid。
fn processes_named(image: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let output = match shell::command("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {image}"), "/FO", "CSV", "/NH"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return out,
    };
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('"') {
            continue;
        }
        let mut fields = line.split("\",\"");
        let name = fields.next().unwrap_or("").trim_matches('"');
        if !name.eq_ignore_ascii_case(image) {
            continue;
        }
        if let Ok(pid) = fields.next().unwrap_or("0").trim_matches('"').trim().parse::<u32>() {
            out.push(pid);
        }
    }
    out
}

/// 把已有实例的窗口切到前台。
fn activate_existing_window() {
    let script = "$w = New-Object -ComObject WScript.Shell; \
                  [void]$w.AppActivate('Snap Hutao Deployment')";
    shell::powershell_ignore(script);
}

/// 尝试成为主实例。
///
/// * `true`  —— 当前进程是唯一实例，可以继续启动；
/// * `false` —— 已有实例在运行，已尝试唤醒它，当前进程应直接退出。
pub fn acquire(_switch: Option<&str>) -> bool {
    let self_pid = std::process::id();
    let image = self_image_name();
    let others: Vec<u32> = processes_named(&image)
        .into_iter()
        .filter(|pid| *pid != self_pid)
        .collect();

    if others.is_empty() {
        sentry::add_breadcrumb(sentry::Breadcrumb {
            level: sentry::Level::Info,
            message: Some("Singleton instance created".into()),
            ..Default::default()
        });
        return true;
    }

    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Another instance is running".into()),
        ..Default::default()
    });
    activate_existing_window();
    false
}


//! WebView2 运行环境检测与安装。
//!
//! 原始程序会先检查 WebView2 运行时；缺失时下载 `MicrosoftEdgeWebview2Setup.exe`
//! 并在一个独立窗口中显示安装进度。

use crate::api;
use crate::utils::shell;
use anyhow::{anyhow, Result};
use winreg::enums::*;
use winreg::RegKey;

/// WebView2 Evergreen 运行时的注册表位置（x64 / x86 均需检查）。
const WEBVIEW2_CLIENT: &str = r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const WEBVIEW2_CLIENT_WOW: &str = r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

/// 返回已安装的 WebView2 版本，未安装时返回 `None`。
pub fn installed_version() -> Option<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for key in [hklm, hkcu] {
        for path in [WEBVIEW2_CLIENT, WEBVIEW2_CLIENT_WOW] {
            if let Ok(sub) = key.open_subkey_with_flags(path, KEY_READ) {
                if let Ok(pv) = sub.get_value::<String, _>("pv") {
                    if !pv.trim().is_empty() && pv != "0.0.0.0" {
                        return Some(pv);
                    }
                }
            }
        }
    }
    None
}

pub fn is_installed() -> bool {
    installed_version().is_some()
}

/// 下载并静默安装 WebView2 引导程序。
pub async fn install() -> Result<()> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("WebView2 installer is not running, start downloading".into()),
        ..Default::default()
    });
    let path = std::env::temp_dir().join("MicrosoftEdgeWebview2Setup.exe");
    let bytes = crate::fs::download_bytes(api::WEBVIEW2_BOOTSTRAPPER_URL)
        .await
        .map_err(|e| anyhow!("WebView2 installer failed: {e}"))?;
    std::fs::write(&path, &bytes)?;

    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("WebView2 installer is not running, start installing".into()),
        ..Default::default()
    });
    let status = shell::command(&path.display().to_string())
        .args(["/silent", "/install"])
        .status()
        .map_err(|e| anyhow!("WebView2 installer failed: {e}"))?;
    if !status.success() {
        return Err(anyhow!("WebView2 installer failed: {}", status.code().unwrap_or(-1)));
    }
    Ok(())
}

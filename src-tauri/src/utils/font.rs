use anyhow::{anyhow, Result};
use std::path::PathBuf;

use crate::utils::shell;
use winreg::enums::*;
use winreg::RegKey;

pub const FONT_FILE_NAME: &str = "SegoeIcons.ttf";
pub const FONT_VALUE_NAME: &str = "Segoe Fluent Icons (TrueType)";
const FONT_REG_PATH: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";

fn windows_dir() -> PathBuf {
    std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

fn fonts_dir() -> PathBuf {
    windows_dir().join("Fonts")
}

pub fn installed_font_path() -> PathBuf {
    fonts_dir().join(FONT_FILE_NAME)
}

/// 检查字体是否已安装（注册表登记 + 字体文件存在）。
pub fn is_segoe_fluent_icons_installed() -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = match hklm.open_subkey_with_flags(FONT_REG_PATH, KEY_READ) {
        Ok(k) => k,
        Err(_) => return false,
    };
    let registered: Result<String, _> = key.get_value(FONT_VALUE_NAME);
    match registered {
        Ok(v) => v.to_ascii_lowercase().contains("segoeicons.ttf") && installed_font_path().exists(),
        Err(_) => false,
    }
}

/// 安装字体：写入字体目录、登记注册表、广播 WM_FONTCHANGE。
///
/// 原程序把 `SegoeIcons.ttf` 以 brotli 压缩后内嵌在 exe 中；
/// 由于字体版权原因，本重建仅在启用 `offline` feature 且 `assets/SegoeIcons.ttf`
/// 存在时才内嵌（见 assets/README.md）。
pub fn install_segoe_fluent_icons() -> Result<()> {
    let data = font_bytes()?;
    let target = installed_font_path();
    std::fs::create_dir_all(fonts_dir()).ok();
    std::fs::write(&target, &data)
        .map_err(|e| anyhow!("Failed to copy font file: {e}"))?;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey_with_flags(FONT_REG_PATH, KEY_WRITE)
        .map_err(|e| anyhow!("Failed to open registry key: {e}"))?;
    key.set_value(FONT_VALUE_NAME, &FONT_FILE_NAME)
        .map_err(|e| anyhow!("Failed to set font registry value: {e}"))?;

    broadcast_font_change();
    Ok(())
}

fn font_bytes() -> Result<Vec<u8>> {
    #[cfg(feature = "offline")]
    {
        // 与原始安装包一致：内嵌的 ttf 由构建脚本放入 assets/。
        let embedded: &[u8] = include_bytes!("../../assets/SegoeIcons.ttf");
        return Ok(embedded.to_vec());
    }
    #[cfg(not(feature = "offline"))]
    {
        // 在线版本没有内嵌字体；若系统中已有该字体文件则直接复用它。
        let local = installed_font_path();
        if local.exists() {
            return std::fs::read(&local).map_err(|e| anyhow!("Failed to read font file: {e}"));
        }
        Err(anyhow!(
            "Invalid font file path: embedded SegoeIcons.ttf is not available in this build"
        ))
    }
}

fn broadcast_font_change() {
    // HWND_BROADCAST=0xffff, WM_FONTCHANGE=0x001D, SMTO_ABORTIFHUNG=0x0002
    let script = "Add-Type -Namespace W -Name U -MemberDefinition '[DllImport(\"user32.dll\")] \
        public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, \
        IntPtr lParam, uint fuFlags, uint uTimeout, out IntPtr lpdwResult);' ; \
        $r = [IntPtr]::Zero; [void][W.U]::SendMessageTimeout([IntPtr]0xffff, 0x001D, \
        [IntPtr]::Zero, [IntPtr]::Zero, 2, 1000, [ref]$r)";
    shell::powershell_ignore(script);
}

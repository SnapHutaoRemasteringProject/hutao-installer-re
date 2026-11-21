use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::api;
use crate::fs as downloader;
use crate::utils::{cert, font, hash, shell, version};
use winreg::enums::*;
use winreg::RegKey;

/// Snap Hutao Remastered MSIX 包标识（MSIX Identity Name）。
pub const PACKAGE_NAME: &str = "E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8";
/// 包族名 = Identity Name + 发布者哈希（CN=SnapHutaoRemasteringProject）。
#[allow(dead_code)]
pub const PACKAGE_FAMILY_NAME: &str = "E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8_k3erpsn8bwzzy";
pub const APP_USER_MODEL_ID: &str =
    "shell:AppsFolder\\E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8_k3erpsn8bwzzy!App";
pub const APP_EXE_NAME: &str = "Snap.Hutao.Remastered.exe";
pub const APP_DISPLAY_NAME: &str = "Snap Hutao Remastered";
pub const INSTALLER_FILE_NAME: &str = "Snap.Hutao.Remastered.msix";
pub const SHORTCUT_NAME: &str = "Snap Hutao Remastered.lnk";

const VCRT_REG_PATH: &str = r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";
const VCRT_REG_PATH_WOW: &str = r"SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";
const LONG_PATH_REG_PATH: &str = r"SYSTEM\CurrentControlSet\Control\FileSystem";

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

pub fn package_path() -> PathBuf {
    temp_dir().join(INSTALLER_FILE_NAME)
}

pub fn vcrt_path() -> PathBuf {
    temp_dir().join("vc_redist.x64.exe")
}

/// 是否已安装 MSVC 运行库（VC++ 2015-2022 x64）。
pub fn check_vcrt() -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for path in [VCRT_REG_PATH, VCRT_REG_PATH_WOW] {
        if let Ok(key) = hklm.open_subkey_with_flags(path, KEY_READ) {
            if let Ok(installed) = key.get_value::<u32, _>("Installed") {
                if installed == 1 {
                    return true;
                }
            }
        }
    }
    false
}

/// 下载并静默安装 MSVC 运行库，进度回调 `(written, total)`。
pub async fn install_vcrt<F>(progress: F) -> Result<()>
where
    F: Fn(u64, u64) + Send + Sync + Clone + 'static,
{
    let path = vcrt_path();
    downloader::download_file(api::VCRT_URL, &path, progress)
        .await
        .map_err(|e| anyhow!("Failed to download vcrt installer: {e}"))?;

    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Spawning vcrt installer".into()),
        ..Default::default()
    });

    let status = shell::command(&path.display().to_string())
        .args(["/quiet", "/norestart"])
        .status()
        .map_err(|e| anyhow!("Failed to spawn vcrt installer: {e}"))?;
    let code = status.code().unwrap_or(-1);
    // 0 = 成功，3010 = 成功但需要重启
    if code != 0 && code != 3010 {
        return Err(anyhow!("VCRT installer failed: {code}"));
    }
    Ok(())
}

/// 检查 SnapHutaoRemasteringProject 的 CA / Root CA 证书；
/// 缺失时提示并导入 LocalMachine/Root（需要用户确认）。
pub async fn check_trusted_certificates() -> Result<()> {
    if cert::is_installed() {
        return Ok(());
    }
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Installing SnapHutaoRemasteringProject certificates".into()),
        ..Default::default()
    });

    let message = "Adding certificate to LocalMachine/ThirdParty Root CA store, \
please click [yes] on the [Security Waring] dialog\n\n\
For more security information, please visit the url down below\n\
https://github.com/SnapHutaoRemasteringProject/Snap.Hutao.Remastered";
    crate::dialogs::message("SnapHutaoRemasteringProject Root CA", message);

    let result = tauri::async_runtime::spawn_blocking(cert::install_certificates).await;
    match result {
        Ok(inner) => inner.map_err(|e| anyhow!("Failed to install certificate: {e}"))?,
        Err(error) => return Err(anyhow!("Failed to install certificate: {error}")),
    }
    Ok(())
}

/// 当前安装包是否已下载且校验通过。
pub fn check_temp_package_valid(sha256: &str) -> bool {
    let path = package_path();
    if !path.exists() {
        return false;
    }
    if sha256.is_empty() {
        return true;
    }
    match hash::sha256_file(&path) {
        Ok(actual) => actual.eq_ignore_ascii_case(sha256),
        Err(_) => false,
    }
}

/// 获取远端安装包长度（用于进度条总量）。
pub async fn head_package(mirror_url: &str) -> Result<u64> {
    downloader::content_length(mirror_url).await
}

/// 分块下载安装包到临时目录。
pub async fn download_package<F>(mirror_url: &str, progress: F) -> Result<()>
where
    F: Fn(u64, u64) + Send + Sync + Clone + 'static,
{
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some(format!("Downloading package from {mirror_url}")),
        ..Default::default()
    });

    // 镜像列表里的 "Browser" 类型只是发布页/网盘页，不能当文件下载。
    if mirror_url.contains("github.com") && mirror_url.contains("/releases") {
        return Err(anyhow!(
            "Failed to download msix: mirror is a web page, not a package (choose a Direct mirror)"
        ));
    }

    let path = package_path();
    downloader::download_chunked(mirror_url, &path, progress)
        .await
        .map_err(|e| anyhow!("Failed to download msix: {e}"))?;

    if !downloader::is_package_file(&path)? {
        let _ = std::fs::remove_file(&path);
        return Err(anyhow!(
            "Failed to download msix: the mirror did not return a package (probably an HTML page)"
        ));
    }
    Ok(())
}

/// 离线安装包：把内嵌的 msix 解压到临时目录。
pub fn extract_package() -> Result<()> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Extracting package".into()),
        ..Default::default()
    });
    #[cfg(feature = "offline")]
    {
        let compressed: &[u8] = include_bytes!("../assets/Snap.Hutao.Remastered.msix.br");
        let mut output = Vec::new();
        brotli_decompressor::BrotliDecompress(&mut &compressed[..], &mut output)
            .map_err(|e| anyhow!("Failed to decompress offline package: {e}"))?;
        std::fs::write(package_path(), output)
            .map_err(|e| anyhow!("Failed to write installer: {e}"))?;
        return Ok(());
    }
    #[cfg(not(feature = "offline"))]
    {
        Err(anyhow!(
            "Failed to decompress offline package: this build does not embed an offline package"
        ))
    }
}

/// 用 MSIX 部署 Snap Hutao。
///
/// 原程序通过 WinRT `PackageManager::AddPackageByUriAsync` 部署并汇报真实进度；
/// 这里使用 `Add-AppxPackage`（同一底层部署引擎），进度以阶段值汇报。
pub async fn install_package<F>(sha256: &str, offline_mode: bool, progress: F) -> Result<bool>
where
    F: Fn(u64) + Send + Sync + Clone + 'static,
{
    let path = package_path();
    if !path.exists() {
        if offline_mode {
            extract_package()?;
        } else {
            return Ok(false);
        }
    }

    // 先确认是真正的 MSIX（ZIP），再算哈希——否则只会得到费解的 "Installer hash mismatch"
    if !downloader::is_package_file(&path)? {
        let _ = std::fs::remove_file(&path);
        return Err(anyhow!(
            "Installer hash mismatch: cached file is not an MSIX package (re-download required)"
        ));
    }

    if !sha256.is_empty() {
        let actual = hash::sha256_file(&path).map_err(|e| anyhow!("Failed to hash installer: {e}"))?;
        if !actual.eq_ignore_ascii_case(sha256) {
            return Err(anyhow!("Installer hash mismatch"));
        }
    }

    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some(format!("Installing package: {APP_DISPLAY_NAME}")),
        ..Default::default()
    });

    progress(0);
    let escaped = path.display().to_string().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         Add-AppxPackage -Path '{escaped}' -ForceApplicationShutdown -ForceUpdateFromAnyVersion"
    );
    let child = shell::command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return Err(anyhow!("Failed to create installer: {e}")),
    };
    let status = child.wait()?;
    if !status.success() {
        // 原程序在部署失败时会引导用户打开“开发人员模式”设置页。
        crate::utils::shell::spawn_detached("cmd", &["/c", "start", "ms-settings:developers"]).ok();
        return Err(anyhow!("Failed to add package: HResult Last Error: non-zero exit"));
    }
    progress(100);
    Ok(true)
}

/// 卸载不兼容的旧版本（迁移）。
pub fn remove_outdated_package() -> Result<()> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Removing outdated package".into()),
        ..Default::default()
    });
    let script = format!(
        "Get-AppxPackage -Name '{PACKAGE_NAME}' | ForEach-Object {{ Remove-AppxPackage -Package $_.PackageFullName }}"
    );
    shell::powershell(&script).map_err(|e| anyhow!("Failed to remove package: {e}"))?;
    Ok(())
}

/// 在桌面创建 Snap Hutao 快捷方式。
pub fn create_desktop_lnk() -> Result<()> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Creating desktop lnk".into()),
        ..Default::default()
    });
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         $desktop=[Environment]::GetFolderPath('Desktop'); \
         $lnk=Join-Path $desktop '{SHORTCUT_NAME}'; \
         $w=New-Object -ComObject WScript.Shell; \
         $s=$w.CreateShortcut($lnk); \
         $s.TargetPath='{APP_USER_MODEL_ID}'; \
         $s.WindowStyle=1; \
         $s.Save()"
    );
    shell::powershell(&script).map_err(|e| anyhow!("Failed to save shell link: {e}"))?;
    Ok(())
}

/// 启动已安装的 Snap Hutao。
pub fn launch() -> Result<()> {
    shell::spawn_detached("explorer.exe", &[APP_USER_MODEL_ID])
        .map_err(|e| anyhow!("Failed to launch: {e}"))?;
    Ok(())
}

/// 检查 Win32 长路径支持，未开启则写入注册表。
pub fn check_win32_long_path_support() -> Result<()> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Checking Win32 long path support".into()),
        ..Default::default()
    });
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey_with_flags(LONG_PATH_REG_PATH, KEY_READ | KEY_WRITE)
        .map_err(|e| anyhow!("Failed to open registry key for writing: {e}"))?;
    let enabled: u32 = key.get_value("LongPathsEnabled").unwrap_or(0);
    if enabled == 1 {
        return Ok(());
    }
    key.set_value("LongPathsEnabled", &1u32)
        .map_err(|e| anyhow!("Failed to set registry value: {e}"))?;
    Ok(())
}

/// 检查 Segoe Fluent Icons 字体。
pub fn check_segoe_fluent_icons_font() -> bool {
    font::is_segoe_fluent_icons_installed()
}

/// 安装 Segoe Fluent Icons 字体。
pub fn install_segoe_fluent_icons_font() -> Result<()> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Installing Segoe Fluent Icons font".into()),
        ..Default::default()
    });
    font::install_segoe_fluent_icons()
}

/// 自更新：下载新安装器、替换当前可执行文件并重启。
pub async fn self_update() -> Result<()> {
    let bytes = api::download_latest_installer().await?;
    let current = std::env::current_exe()?;
    let staged = current.with_extension("new.exe");

    std::fs::write(&staged, &bytes).map_err(|e| anyhow!("Failed to write new installer: {e}"))?;

    // 1) 直接覆盖运行中的 exe（通常会失败）
    for attempt in 0..10 {
        match std::fs::rename(&staged, &current) {
            Ok(()) => {
                relaunch(&current)?;
                return Ok(());
            }
            Err(_) => {
                sentry::add_breadcrumb(sentry::Breadcrumb {
                    level: sentry::Level::Debug,
                    message: Some(format!("Rename attempt {attempt} failed")),
                    ..Default::default()
                });
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    // 2) 先把当前 exe 改名，再把新 exe 放到原位置
    let backup = current.with_extension("old.exe");
    let renamed = std::fs::rename(&current, &backup);
    if renamed.is_ok() {
        match std::fs::rename(&staged, &current) {
            Ok(()) => {
                relaunch(&current)?;
                return Ok(());
            }
            Err(e) => {
                // 尽力恢复
                let _ = std::fs::rename(&backup, &current);
                return Err(anyhow!("Failed to update executable: {e}"));
            }
        }
    }

    match std::fs::copy(&staged, &current) {
        Ok(_) => {
            relaunch(&current)?;
            Ok(())
        }
        Err(e) => Err(anyhow!("Failed to update executable: {e}")),
    }
}

fn relaunch(exe: &Path) -> Result<()> {
    shell::spawn_detached(&exe.display().to_string(), &[])?;
    std::process::exit(0);
}

/// 5MB 测速。
pub async fn speedtest_5mb(url: &str) -> f64 {
    downloader::speedtest(url).await
}

/// 与安装流程无关的环境自检：OS 版本是否满足要求。
pub fn check_os_version() -> Option<String> {
    let info = os_info::get();
    let current = info.version().to_string();
    // 需要 Windows 10 19045.5371 (22H2) 及以上
    if version::compare(&current, "10.0.19045") < 0 {
        Some(current)
    } else {
        None
    }
}







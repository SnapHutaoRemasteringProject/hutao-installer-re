use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::api;
use crate::fs as downloader;
use crate::types::InstallKind;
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
pub const SHORTCUT_NAME: &str = "Snap Hutao Remastered.lnk";

const VCRT_REG_PATH: &str = r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";
const VCRT_REG_PATH_WOW: &str = r"SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";
const LONG_PATH_REG_PATH: &str = r"SYSTEM\CurrentControlSet\Control\FileSystem";

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

/// 安装包在临时目录中的路径（两种安装包文件名不同，互不覆盖）。
pub fn package_path(kind: InstallKind) -> PathBuf {
    temp_dir().join(kind.file_name())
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

/// 指定类型的安装包是否已下载且校验通过。
pub fn check_temp_package_valid(sha256: &str, kind: InstallKind) -> bool {
    let path = package_path(kind);
    if !path.exists() {
        return false;
    }
    // 文件头不是安装包（例如缓存下来的错误页）时一律视为无效
    if !downloader::is_package_for(&path, kind).unwrap_or(false) {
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

/// 下载时只记录域名：Mirror酱 的下载地址带时效签名，完整 URL 不应进入日志/遥测。
fn download_host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

/// 下载安装包到临时目录。
///
/// * `multi_thread = true`（官方直链 / R2）：16 MiB 分片 × 8 并发。
/// * `multi_thread = false`（Mirror酱）：**单连接**下载。Mirror酱 的接口按单线程
///   设计，分片并发容易被限速或拒绝，与 `Snap.Hutao.Remastered.Deployment` 的
///   “Mirror酱 single-threaded” 行为一致。
pub async fn download_package<F>(
    mirror_url: &str,
    kind: InstallKind,
    multi_thread: bool,
    progress: F,
) -> Result<()>
where
    F: Fn(u64, u64) + Send + Sync + Clone + 'static,
{
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some(format!(
            "Downloading {} from {} ({})",
            kind.as_str(),
            download_host(mirror_url),
            if multi_thread { "chunked" } else { "single" }
        )),
        ..Default::default()
    });

    // 镜像列表里的 "Browser" 类型只是发布页/网盘页，不能当文件下载。
    if mirror_url.contains("github.com") && mirror_url.contains("/releases") {
        return Err(anyhow!(
            "Failed to download {}: mirror is a web page, not a package (choose a Direct mirror)",
            kind.as_str()
        ));
    }

    let path = package_path(kind);
    if multi_thread {
        downloader::download_chunked(mirror_url, &path, progress)
            .await
            .map_err(|e| anyhow!("Failed to download {}: {e}", kind.as_str()))?;
    } else {
        downloader::download_file(mirror_url, &path, progress)
            .await
            .map_err(|e| anyhow!("Failed to download {}: {e}", kind.as_str()))?;
    }

    if !downloader::is_package_for(&path, kind)? {
        let _ = std::fs::remove_file(&path);
        return Err(anyhow!(
            "Failed to download {}: the mirror did not return a package (probably an HTML page)",
            kind.as_str()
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
        std::fs::write(package_path(InstallKind::Msix), output)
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

/// 部署安装包。
///
/// * MSIX：用 `Add-AppxPackage`（与原程序 `PackageManager::AddPackageByUriAsync`
///   同一底层部署引擎）。
/// * Installer：静默运行 Inno Setup 安装包（`/VERYSILENT`），更新时附带 `/UPDATE`。
pub async fn install_package<F>(
    kind: InstallKind,
    sha256: &str,
    offline_mode: bool,
    is_update: bool,
    create_shortcut: bool,
    progress: F,
) -> Result<bool>
where
    F: Fn(u64) + Send + Sync + Clone + 'static,
{
    let path = package_path(kind);
    if !path.exists() {
        if offline_mode && kind.is_msix() {
            extract_package()?;
        } else {
            return Ok(false);
        }
    }

    // 先确认文件头（MSIX 是 ZIP、Setup 是 PE），再算哈希——否则只会得到费解的哈希错误
    if !downloader::is_package_for(&path, kind)? {
        let _ = std::fs::remove_file(&path);
        return Err(anyhow!(
            "Installer hash mismatch: cached file is not a valid {} package (re-download required)",
            kind.as_str()
        ));
    }

    progress(0);

    if !sha256.is_empty() {
        let actual = hash::sha256_file(&path).map_err(|e| anyhow!("Failed to hash installer: {e}"))?;
        if !actual.eq_ignore_ascii_case(sha256) {
            let _ = std::fs::remove_file(&path);
            return Err(anyhow!("Installer hash mismatch"));
        }
    }

    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some(format!(
            "Installing {} package: {APP_DISPLAY_NAME}",
            kind.as_str()
        )),
        ..Default::default()
    });

    progress(5);

    match kind {
        InstallKind::Msix => install_msix_package(&path)?,
        InstallKind::Installer => install_setup_package(&path, is_update, create_shortcut)?,
    }

    progress(100);
    Ok(true)
}

/// MSIX：`Add-AppxPackage`（开发模式下失败的引导逻辑与原程序一致）。
fn install_msix_package(path: &Path) -> Result<()> {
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
    Ok(())
}

/// Installer：静默运行 Inno Setup 安装包并等待结束。
///
/// `/VERYSILENT` 跳过向导，`/SUPPRESSMSGBOXES` 抑制标准对话框，`/NORESTART` 避免重启；
/// 更新时额外传 `/UPDATE`（与 `Snap.Hutao.Remastered.Deployment` 的 update 模式一致），
/// 用户取消勾选桌面快捷方式时用 `/MERGETASKS=!desktopicon` 关掉 Setup 的 `desktopicon` 任务。
fn install_setup_package(path: &Path, is_update: bool, create_shortcut: bool) -> Result<()> {
    let mut args: Vec<&str> = vec!["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
    if is_update {
        args.push("/UPDATE");
    }
    if !create_shortcut {
        args.push("/MERGETASKS=!desktopicon");
    }
    let status = shell::command(&path.display().to_string())
        .args(&args)
        .status()
        .map_err(|e| anyhow!("Failed to start installer: {e}"))?;
    let code = status.code().unwrap_or(-1);
    // 0 = 成功，3010 = 成功但需要重启
    if code != 0 && code != 3010 {
        return Err(anyhow!("Installer exited with code {code}"));
    }
    Ok(())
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

/// 在桌面创建 Snap Hutao 快捷方式（仅 MSIX 需要，Installer 由 Setup 自己创建）。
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

/// 启动已安装的 Snap Hutao（按安装包类型选择启动方式）。
///
/// 都用 `explorer.exe` 代启，避免把提权后的令牌传给应用。
pub fn launch(kind: InstallKind) -> Result<()> {
    match kind {
        InstallKind::Msix => {
            shell::spawn_detached("explorer.exe", &[APP_USER_MODEL_ID])
                .map_err(|e| anyhow!("Failed to launch: {e}"))?;
        }
        InstallKind::Installer => {
            let location = api::installer_install_location()
                .ok_or_else(|| anyhow!("Failed to launch: installer installation directory not found"))?;
            let exe = Path::new(&location).join(APP_EXE_NAME);
            if !exe.exists() {
                return Err(anyhow!("Failed to launch: {} not found", exe.display()));
            }
            let exe = exe.display().to_string();
            shell::spawn_detached("explorer.exe", &[&exe])
                .map_err(|e| anyhow!("Failed to launch: {e}"))?;
        }
    }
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







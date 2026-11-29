#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod cli;
mod dialogs;
mod fs;
mod installer;
mod module;
mod types;
mod utils;

use tauri::{AppHandle, Emitter, Manager};
use types::{
    Config, HomaResponse, InstallKind, LoginReq, MirrorChyanLatest, Patch, RegisterReq, UserInfo,
};

fn to_err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn emit_pair(app: &AppHandle, event: &str, first: u64, second: u64) {
    let _ = app.emit(event, (first, second));
}

// ---------------------------------------------------------------------------
// 胡桃帐号 (homa) 相关命令
// ---------------------------------------------------------------------------

#[tauri::command]
async fn homa_request_verify_code(username: String) -> Result<HomaResponse<serde_json::Value>, String> {
    api::homa_request_verify_code(&username).await.map_err(to_err)
}

#[tauri::command]
async fn homa_register(register_req: RegisterReq) -> Result<HomaResponse<String>, String> {
    api::homa_register(register_req).await.map_err(to_err)
}

#[tauri::command]
async fn homa_login(login_req: LoginReq) -> Result<HomaResponse<String>, String> {
    api::homa_login(login_req).await.map_err(to_err)
}

#[tauri::command]
async fn homa_use_redeem_code(token: String, code: String) -> Result<HomaResponse<serde_json::Value>, String> {
    api::homa_use_redeem_code(&token, &code).await.map_err(to_err)
}

#[tauri::command]
async fn homa_fetch_userinfo(token: String) -> Result<UserInfo, String> {
    api::homa_fetch_userinfo(&token).await.map_err(to_err)
}

#[tauri::command]
async fn homa_fetch_cdn(token: String, filename: String) -> Result<String, String> {
    api::homa_fetch_cdn(&token, &filename).await.map_err(to_err)
}

// ---------------------------------------------------------------------------
// 通用信息命令
// ---------------------------------------------------------------------------

#[tauri::command]
async fn generic_is_oversea() -> Result<bool, String> {
    api::generic_is_oversea().await.map_err(to_err)
}

/// 主程序补丁（按安装包类型：MSIX / Installer）。
#[tauri::command]
async fn get_patch(kind: InstallKind) -> Result<Patch, String> {
    api::get_patch(kind).await.map_err(to_err)
}

/// 指定安装包类型的已安装版本；未安装时返回 `null`。
#[tauri::command]
async fn get_installed_version(kind: InstallKind) -> Option<String> {
    api::installed_version(kind)
}

/// Mirror酱最新版本（`cdk` 为空时只返回版本，不返回下载地址）。
#[tauri::command]
async fn mirrorchyan_latest(kind: InstallKind, cdk: String) -> Result<MirrorChyanLatest, String> {
    api::mirror_chyan_latest(kind, &cdk).await.map_err(to_err)
}

#[tauri::command]
async fn get_config() -> Result<Config, String> {
    api::build_config().await.map_err(to_err)
}

#[tauri::command]
async fn need_self_update() -> Result<bool, String> {
    api::need_self_update().await.map_err(to_err)
}

#[tauri::command]
async fn self_update() -> Result<(), String> {
    installer::self_update().await.map_err(to_err)
}

#[tauri::command]
async fn get_changelog(lang: String, from: String) -> Result<String, String> {
    api::get_changelog(&lang, &from).await.map_err(to_err)
}

#[tauri::command]
async fn open_browser(url: String) -> Result<(), String> {
    webbrowser::open(&url).map(|_| ()).map_err(|e| format!("Failed to open browser: {e}"))
}

#[tauri::command]
async fn exit(app: AppHandle) {
    app.exit(0);
}

// ---------------------------------------------------------------------------
// 对话框命令
// ---------------------------------------------------------------------------

#[tauri::command]
async fn error_dialog(title: String, message: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        dialogs::error(&title, &message);
    })
    .await
    .map_err(to_err)
}

#[tauri::command]
async fn message_dialog(title: String, message: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        dialogs::message(&title, &message);
    })
    .await
    .map_err(to_err)
}

#[tauri::command]
async fn confirm_dialog(title: String, message: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || dialogs::confirm(&title, &message))
        .await
        .map_err(to_err)
}

#[tauri::command]
async fn two_btn_custom_dialog(
    title: String,
    message: String,
    ok: String,
    cancel: String,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || dialogs::two_btn(&title, &message, &ok, &cancel))
        .await
        .map_err(to_err)
}

#[tauri::command]
async fn three_btn_custom_dialog(
    title: String,
    message: String,
    yes: String,
    no: String,
    cancel: String,
) -> Result<[bool; 3], String> {
    tauri::async_runtime::spawn_blocking(move || {
        dialogs::three_btn(&title, &message, &yes, &no, &cancel)
    })
    .await
    .map_err(to_err)
}

// ---------------------------------------------------------------------------
// 下载 / 安装命令
// ---------------------------------------------------------------------------

#[tauri::command]
async fn speedtest_5mb(url: String) -> f64 {
    installer::speedtest_5mb(&url).await
}

#[tauri::command]
async fn head_package(mirror_url: Option<String>, url: Option<String>) -> Result<u64, String> {
    let target = mirror_url
        .or(url)
        .ok_or_else(|| "Failed to get content length: missing url".to_string())?;
    installer::head_package(&target).await.map_err(to_err)
}

#[tauri::command]
async fn check_temp_package_valid(sha256: String, kind: InstallKind) -> bool {
    installer::check_temp_package_valid(&sha256, kind)
}

#[tauri::command]
async fn download_package(
    app: AppHandle,
    url: String,
    id: String,
    kind: InstallKind,
    multi_thread: bool,
) -> Result<(), String> {
    let handle = app.clone();
    installer::download_package(&url, kind, multi_thread, move |written, total| {
        emit_pair(&handle, &id, written, total);
    })
    .await
    .map_err(to_err)
}

#[tauri::command]
async fn extract_package() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(installer::extract_package)
        .await
        .map_err(to_err)?
        .map_err(to_err)
}

#[tauri::command]
async fn install_package(
    app: AppHandle,
    sha256: String,
    id: String,
    offline_mode: bool,
    kind: InstallKind,
    is_update: bool,
    create_shortcut: bool,
) -> Result<bool, String> {
    let handle = app.clone();
    installer::install_package(
        kind,
        &sha256,
        offline_mode,
        is_update,
        create_shortcut,
        move |percent| {
            let _ = handle.emit(&id, percent);
        },
    )
    .await
    .map_err(to_err)
}

#[tauri::command]
async fn check_vcrt() -> bool {
    installer::check_vcrt()
}

#[tauri::command]
async fn install_vcrt(app: AppHandle, id: String) -> Result<(), String> {
    let handle = app.clone();
    installer::install_vcrt(move |written, total| {
        emit_pair(&handle, &id, written, total);
    })
    .await
    .map_err(to_err)
}

#[tauri::command]
async fn check_trusted_certificates() -> Result<(), String> {
    installer::check_trusted_certificates().await.map_err(to_err)
}

#[tauri::command]
async fn is_hutao_running() -> (bool, u32) {
    utils::process::is_hutao_running()
}

#[tauri::command]
async fn kill_process(pid: u32) -> Result<(), String> {
    utils::process::kill_process(pid).map_err(to_err)
}

#[tauri::command]
async fn remove_outdated_package() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(installer::remove_outdated_package)
        .await
        .map_err(to_err)?
        .map_err(to_err)
}

#[tauri::command]
async fn create_desktop_lnk() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(installer::create_desktop_lnk)
        .await
        .map_err(to_err)?
        .map_err(to_err)
}

#[tauri::command]
async fn launch_and_exit(kind: InstallKind) -> Result<(), String> {
    installer::launch(kind).map_err(to_err)?;
    std::process::exit(0);
}

#[tauri::command]
async fn check_segoe_fluent_icons_font() -> bool {
    installer::check_segoe_fluent_icons_font()
}

#[tauri::command]
async fn install_segoe_fluent_icons_font() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(installer::install_segoe_fluent_icons_font)
        .await
        .map_err(to_err)?
        .map_err(to_err)
}

#[tauri::command]
async fn check_win32_long_path_support() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(installer::check_win32_long_path_support)
        .await
        .map_err(to_err)?
        .map_err(to_err)
}

// ---------------------------------------------------------------------------
// 启动流程
// ---------------------------------------------------------------------------

fn startup_checks() {
    // 1. 系统版本
    if let Some(current) = installer::check_os_version() {
        dialogs::error(
            "不支持的操作系统版本",
            &format!("需要 10.0.19045.5371 及更新版本，当前系统版本: {current}"),
        );
        std::process::exit(1);
    }

    // 2. 切换到临时目录（安装过程中不能占用当前目录）
    let temp = std::env::temp_dir();
    if std::env::set_current_dir(&temp).is_err() {
        dialogs::error("错误", "无法访问临时文件夹");
        std::process::exit(1);
    }
    if temp.canonicalize().is_err() {
        dialogs::error("错误", "无法解析临时文件夹路径");
        std::process::exit(1);
    }

    // 3. WebView2 运行时
    if !module::wv2::is_installed() {
        sentry::capture_message("WebView2 not installed", sentry::Level::Warning);
        let runtime = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
        let result = runtime.block_on(module::wv2::install());
        drop(runtime);
        if result.is_err() || !module::wv2::is_installed() {
            dialogs::error(
                "WebView2 not installed",
                "Make sure it is installed or download it from <A href=\"https://developer.microsoft.com/en-us/microsoft-edge/webview2\">https://developer.microsoft.com/en-us/microsoft-edge/webview2</A>",
            );
            std::process::exit(1);
        }
    }
}

/// Sentry 环境：`SENTRY_ENVIRONMENT` 优先，未设置时按构建类型区分。
fn sentry_environment() -> String {
    std::env::var("SENTRY_ENVIRONMENT")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            if cfg!(debug_assertions) {
                "development".to_owned()
            } else {
                "production".to_owned()
            }
        })
}

fn main() {
    // 命令行（`install` / `update` / `--offline`），与原程序的 `cli::arg::Command` 对应。
    // 解析失败（例如内部参数 -sic）时回退到默认值，不阻塞 GUI 启动。
    match <cli::Args as clap::Parser>::try_parse() {
        Ok(args) => {
            sentry::add_breadcrumb(sentry::Breadcrumb {
                level: sentry::Level::Info,
                message: Some(format!(
                    "CommandMode {:?} command {:?}",
                    args.mode(),
                    args.command
                )),
                ..Default::default()
            });
        }
        Err(error) => {
            use clap::error::ErrorKind;
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) {
                let _ = error.print();
                return;
            }
        }
    }

    let mut sentry_options = sentry::ClientOptions::new()
        .maybe_release(sentry::release_name!())
        .environment(sentry_environment())
        .auto_session_tracking(false);
    // 非法/缺失的 DSN 不应让安装器崩溃：解析失败时退回内置默认值。
    sentry_options.dsn = api::sentry_dsn()
        .parse()
        .ok()
        .or_else(|| api::SENTRY_DSN.parse().ok());
    if sentry_options.release.is_none() {
        sentry_options.release = Some(
            format!("{}@{}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")).into(),
        );
    }
    let _guard = sentry::init(sentry_options);
    sentry::capture_message("HutaoInstaller started", sentry::Level::Info);

    // WebView2 启动参数（原程序同样注入这些开关；二进制中还有一段 14 字节的
    // "HutaoInstaller" 常量，推测为用户数据目录标记，无法确定其确切用途）
    std::env::set_var(
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required",
    );

    startup_checks();

    // 单实例：已有实例时唤醒它并退出
    let switch_arg = std::env::args()
        .find(|arg| arg == "-sic" || arg == "-siw" || arg == "-sim");
    if !module::singleton::acquire(switch_arg.as_deref()) {
        std::process::exit(0);
    }

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            homa_request_verify_code,
            homa_register,
            homa_login,
            homa_use_redeem_code,
            homa_fetch_userinfo,
            homa_fetch_cdn,
            generic_is_oversea,
            get_patch,
            get_installed_version,
            mirrorchyan_latest,
            get_config,
            need_self_update,
            self_update,
            get_changelog,
            open_browser,
            exit,
            error_dialog,
            message_dialog,
            confirm_dialog,
            two_btn_custom_dialog,
            three_btn_custom_dialog,
            speedtest_5mb,
            head_package,
            check_temp_package_valid,
            download_package,
            extract_package,
            install_package,
            check_vcrt,
            install_vcrt,
            check_trusted_certificates,
            is_hutao_running,
            kill_process,
            remove_outdated_package,
            create_desktop_lnk,
            launch_and_exit,
            check_segoe_fluent_icons_font,
            install_segoe_fluent_icons_font,
            check_win32_long_path_support,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Snap Hutao Remastered Deployment");
            }
            sentry::add_breadcrumb(sentry::Breadcrumb {
                level: sentry::Level::Info,
                message: Some("Main window created".into()),
                ..Default::default()
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}



#[cfg(all(test, feature = "custom-protocol"))]
mod embedded_assets_tests {
    use tauri::utils::assets::AssetKey;

    #[test]
    fn embedded_assets_present() {
        let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
        println!("dev_url = {:?}", context.config().build.dev_url);
        println!("frontend_dist = {:?}", context.config().build.frontend_dist);
        let assets = context.assets();
        let mut count = 0usize;
        for (key, _) in assets.iter() {
            count += 1;
            if count <= 10 {
                println!("asset: {}", key.as_ref());
            }
        }
        println!("asset count = {count}");
        let keys = ["/index.html", "/static/js/index.ff7b5a8c.js", "/hutao.png"];
        for key in keys {
            let asset = assets.get(&AssetKey::from(key.to_string()));
            println!("{key} -> {}", if asset.is_some() { "present" } else { "MISSING" });
        }
        assert!(assets.get(&AssetKey::from("/index.html".to_string())).is_some());
    }
}





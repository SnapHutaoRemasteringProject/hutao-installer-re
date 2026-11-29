use anyhow::{anyhow, Result};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

use crate::installer;
use crate::types::{
    Config, HomaResponse, InstallKind, LoginReq, MirrorChyanLatest, Patch, RegisterReq, UserInfo,
};
use crate::utils::{hash, shell, version};
use winreg::enums::*;
use winreg::RegKey;

// ---------------------------------------------------------------------------
// 服务域名（snaphutaorp.org 生态）
// ---------------------------------------------------------------------------

/// 胡桃帐号（homa）服务。
pub const HOMA_BASE_PRIMARY: &str = "https://homa.snaphutaorp.org";
pub const HOMA_BASE_BACKUP: &str = "https://homa.hutaorp.org";
/// 分发 API。
pub const API_BASE_PRIMARY: &str = "https://api.snaphutaorp.org";
pub const API_BASE_BACKUP: &str = "https://api.hutaorp.org";
/// 安装包托管（App Installer / MSIX）。
pub const PACKAGE_BASE: &str = "https://package.snaphutaorp.org";
pub const PACKAGE_CHANNEL: &str = "Publish";

/// Sentry 项目 `snap-hutao-installer` 的默认 DSN（运行时可用同名环境变量覆盖）。
pub const SENTRY_DSN: &str =
    "https://0b8010b194979c206636f951a035db6a@o4510769861820416.ingest.us.sentry.io/4512513793130496";

/// 运行时解析 DSN：`SENTRY_DSN` 优先，便于本地调试或自建部署。
pub fn sentry_dsn() -> String {
    std::env::var("SENTRY_DSN")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| SENTRY_DSN.to_owned())
}

/// VC++ 运行库下载地址。
pub const VCRT_URL: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";
/// WebView2 引导程序地址。
pub const WEBVIEW2_BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
/// 更新日志来源（原 qhy04 CDN 已停用，改用项目 GitHub Releases）。
pub const RELEASES_API: &str =
    "https://api.github.com/repos/SnapHutaoRemasteringProject/Snap.Hutao.Remastered/releases?per_page=10";

/// 设备指纹请求头。
pub const DEVICE_ID_HEADER: &str = "x-hutao-device-id";

/// Mirror酱（MirrorChyan）版本/下载接口。
pub const MIRROR_CHYAN_API: &str = "https://mirrorchyan.com/api/resources";
/// 来源统计（签到源）标识，也是 Mirror酱 接入时登记的客户端名。
pub const MIRROR_CHYAN_USER_AGENT: &str = "SnapHutaoRemastered";

/// Inno Setup 安装包的卸载项：`AppId` 与 MSIX Identity Name 相同。
const INSTALLER_UNINSTALL_KEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8}_is1";
const INSTALLER_UNINSTALL_KEY_WOW: &str =
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8}_is1";

/// 从注册表 MachineGuid + 用户名派生设备 id（与 Remastered 客户端一致：MD5(UserName + MachineGuid)）。
pub fn device_id() -> String {
    let user_name = std::env::var("USERNAME").unwrap_or_default();
    let machine_guid = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Microsoft\Cryptography", KEY_READ)
        .and_then(|k| k.get_value::<String, _>("MachineGuid"))
        .unwrap_or_default();
    hash::md5_hex(&format!("{user_name}{machine_guid}"))
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!(
            "Snap.Hutao.Remastered.Deployment/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(30))
        .default_headers({
            let mut headers = reqwest::header::HeaderMap::new();
            if let Ok(value) = reqwest::header::HeaderValue::from_str(&device_id()) {
                headers.insert(DEVICE_ID_HEADER, value);
            }
            headers
        })
        .build()?)
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

/// Mirror酱 请求用的 client：不携带胡桃设备指纹，超时更短。
fn mirror_chyan_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!(
            "Snap.Hutao.Remastered.Deployment/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(Duration::from_secs(20))
        .build()?)
}

/// 依次尝试主域名与备用域名。
async fn homa_send(
    method: reqwest::Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Result<reqwest::Response> {
    let mut last_error = None;
    for base in [HOMA_BASE_PRIMARY, HOMA_BASE_BACKUP] {
        let mut request = client()?.request(method.clone(), format!("{base}{path}"));
        if let Some(token) = token {
            request = request.header(reqwest::header::AUTHORIZATION, bearer(token));
        }
        if let Some(body) = body.clone() {
            request = request.json(&body);
        }
        match request.send().await {
            Ok(resp) => {
                // 5xx 时换备用域名，其余状态直接返回由上层解析。
                if resp.status().is_server_error() {
                    last_error = Some(anyhow!("{} returned {}", base, resp.status()));
                    continue;
                }
                return Ok(resp);
            }
            Err(error) => last_error = Some(anyhow!("Failed to send request: {error:?}")),
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("Failed to send request: no endpoint available")))
}

async fn parse_envelope<T: serde::de::DeserializeOwned>(
    resp: reqwest::Response,
) -> Result<HomaResponse<T>> {
    let text = resp
        .text()
        .await
        .map_err(|e| anyhow!("Failed to get response content: {e}"))?;
    serde_json::from_str::<HomaResponse<T>>(&text)
        .map_err(|e| anyhow!("Failed to parse json: {e}"))
}

/// 登录返回的 token 集合（v2 接口）。
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TokenSet {
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_in: i64,
}

/// 兼容两种登录返回：`data` 为 TokenSet 对象或直接是 token 字符串。
fn access_token_from(value: Option<Value>) -> Option<String> {
    match value? {
        Value::String(token) => Some(token),
        Value::Object(map) => map
            .get("AccessToken")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        _ => None,
    }
}

pub async fn homa_login(req: LoginReq) -> Result<HomaResponse<String>> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Logging in homa".into()),
        ..Default::default()
    });
    let body = serde_json::to_value(&req)?;
    let resp = homa_send(
        reqwest::Method::POST,
        "/Passport/v2/Login",
        None,
        Some(body),
    )
    .await?;
    let envelope = parse_envelope::<Value>(resp).await?;
    let data = access_token_from(envelope.data);
    Ok(HomaResponse {
        retcode: envelope.retcode,
        message: envelope.message,
        data,
    })
}

pub async fn homa_register(req: RegisterReq) -> Result<HomaResponse<String>> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Registering homa".into()),
        ..Default::default()
    });
    let body = serde_json::to_value(&req)?;
    let resp = homa_send(
        reqwest::Method::POST,
        "/Passport/v2/Register",
        None,
        Some(body),
    )
    .await?;
    let envelope = parse_envelope::<Value>(resp).await?;
    let data = access_token_from(envelope.data);
    Ok(HomaResponse {
        retcode: envelope.retcode,
        message: envelope.message,
        data,
    })
}

pub async fn homa_request_verify_code(username: &str) -> Result<HomaResponse<Value>> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Requesting verify code from homa".into()),
        ..Default::default()
    });
    let body = serde_json::json!({ "UserName": username });
    let resp = homa_send(
        reqwest::Method::POST,
        "/Passport/v2/Verify",
        None,
        Some(body),
    )
    .await?;
    parse_envelope::<Value>(resp).await
}

pub async fn homa_use_redeem_code(token: &str, code: &str) -> Result<HomaResponse<Value>> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Using redeem code on homa".into()),
        ..Default::default()
    });
    let body = serde_json::json!({ "code": code });
    let resp = homa_send(
        reqwest::Method::POST,
        "/Redeem/Use",
        Some(token),
        Some(body),
    )
    .await?;
    parse_envelope::<Value>(resp).await
}

pub async fn homa_fetch_userinfo(token: &str) -> Result<UserInfo> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Fetching userinfo from homa".into()),
        ..Default::default()
    });
    let resp = homa_send(
        reqwest::Method::GET,
        "/Passport/v2/UserInfo",
        Some(token),
        None,
    )
    .await?;
    let envelope = parse_envelope::<UserInfo>(resp).await?;
    if envelope.retcode != 0 {
        return Err(anyhow!("{}", envelope.message));
    }
    envelope
        .data
        .ok_or_else(|| anyhow!("Failed to fetch userinfo: empty data"))
}

/// 获取主程序包下载地址。
///
/// 新生态不再提供按账号授权的 Hutao Cloud 加速；这里改为读取
/// `package.snaphutaorp.org` 上的 App Installer 描述文件，返回其主包地址。
pub async fn homa_fetch_cdn(_token: &str, _filename: &str) -> Result<String> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Fetching package url from app installer".into()),
        ..Default::default()
    });
    let descriptor = format!(
        "{PACKAGE_BASE}/{PACKAGE_CHANNEL}/Snap.Hutao.Remastered.{PACKAGE_CHANNEL}.x64.appinstaller"
    );
    let text = client()?
        .get(&descriptor)
        .send()
        .await
        .map_err(|e| anyhow!("Failed to fetch cdn: {e}"))?
        .text()
        .await
        .map_err(|e| anyhow!("Failed to fetch cdn: {e}"))?;
    if let Some(uri) = extract_main_package_uri(&text) {
        if uri.starts_with("http") {
            return Ok(uri);
        }
        // 相对地址：相对于描述文件所在目录
        let base = descriptor.rsplit_once('/').map(|(b, _)| b).unwrap_or(PACKAGE_BASE);
        return Ok(format!("{base}/{}", uri.trim_start_matches("./")));
    }
    // 兜底：渠道根目录下的稳定文件名
    Ok(format!(
        "{PACKAGE_BASE}/{PACKAGE_CHANNEL}/Snap.Hutao.Remastered.msix"
    ))
}

fn extract_main_package_uri(xml: &str) -> Option<String> {
    let start = xml.find("MainPackage")?;
    let tail = &xml[start..];
    let end = tail.find('>')?;
    let element = &tail[..end];
    let uri_start = element.find("Uri=\"")? + "Uri=\"".len();
    let rest = &element[uri_start..];
    let uri_end = rest.find('"')?;
    Some(rest[..uri_end].to_string())
}

fn unwrap_data(value: Value) -> Value {
    match value.get("data") {
        Some(inner) if !inner.is_null() => inner.clone(),
        _ => value,
    }
}

/// 拉取补丁信息（主程序 MSIX / 主程序 Installer / 安装器自身）。
pub async fn fetch_patch(kind: InstallKind) -> Result<Patch> {
    let mut last_error = None;
    for base in [API_BASE_PRIMARY, API_BASE_BACKUP] {
        let url = format!("{base}/patch/hutao{}", kind.query());
        let resp = match client()?.get(&url).send().await {
            Ok(resp) => resp,
            Err(error) => {
                last_error = Some(anyhow!("Failed to send request: {error:?}"));
                continue;
            }
        };
        if !resp.status().is_success() {
            last_error = Some(anyhow!("Failed to fetch patch: {}", resp.status()));
            continue;
        }
        let text = resp
            .text()
            .await
            .map_err(|e| anyhow!("Failed to get response content: {e}"))?;
        let value: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                last_error = Some(anyhow!("Failed to parse json: {error}"));
                continue;
            }
        };
        // 业务状态：retcode / code 都应为 0
        let retcode = value.get("retcode").and_then(|v| v.as_i64()).unwrap_or(0);
        let code = value.get("code").and_then(|v| v.as_i64()).unwrap_or(0);
        if retcode != 0 || code != 0 {
            last_error = Some(anyhow!(
                "Failed to fetch patch: retcode={retcode} code={code}"
            ));
            continue;
        }
        let data = unwrap_data(value);
        let mut patch: Patch = serde_json::from_value(data.clone())
            .map_err(|e| anyhow!("Failed to parse patch: {e}"))?;
        // 新接口使用 `validation` 字段承载校验值
        if patch.sha256.is_empty() {
            if let Some(validation) = data.get("validation").and_then(|v| v.as_str()) {
                patch.sha256 = validation.to_string();
            }
        }
        // 镜像类型统一成小写，前端按 "direct" 过滤
        for mirror in &mut patch.mirrors {
            mirror.mirror_type = mirror.mirror_type.to_ascii_lowercase();
        }
        if patch.version.is_empty() {
            last_error = Some(anyhow!("Failed to fetch patch: empty version"));
            continue;
        }
        return Ok(patch);
    }
    Err(last_error.unwrap_or_else(|| anyhow!("Failed to fetch patch: no endpoint available")))
}

/// 主程序包补丁（由前端按所选安装包类型调用）。
pub async fn get_patch(kind: InstallKind) -> Result<Patch> {
    fetch_patch(kind).await
}

// ---------------------------------------------------------------------------
// Mirror酱（MirrorChyan）
// ---------------------------------------------------------------------------

/// 查询 Mirror酱 上的最新版本；`cdk` 为空时只返回版本信息（不返回下载地址）。
pub async fn mirror_chyan_latest(kind: InstallKind, cdk: &str) -> Result<MirrorChyanLatest> {
    let res_id = kind.mirror_chyan_res_id();
    // CDK 属于敏感信息：只记录资源 ID，不记录完整 URL。
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some(format!("Fetching MirrorChyan latest: {res_id}")),
        ..Default::default()
    });

    let mut url = url::Url::parse(&format!("{MIRROR_CHYAN_API}/{res_id}/latest"))?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("os", "windows");
        query.append_pair("arch", "amd64");
        query.append_pair("channel", "stable");
        query.append_pair("user_agent", MIRROR_CHYAN_USER_AGENT);
        let cdk = cdk.trim();
        if !cdk.is_empty() {
            query.append_pair("cdk", cdk);
        }
    }

    let response = mirror_chyan_client()?
        .get(url)
        .send()
        .await
        // CDK 是 query 参数，错误里不能带完整 URL
        .map_err(|e| anyhow!("Failed to request MirrorChyan: {}", e.without_url()))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| anyhow!("Failed to get MirrorChyan response: {}", e.without_url()))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| anyhow!("Failed to parse MirrorChyan response: {e}"))?;

    let code = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
    let message = value
        .get("msg")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if code != 0 {
        return Err(anyhow!(mirror_chyan_error(
            code,
            status.as_u16(),
            &message
        )));
    }

    let data = value
        .get("data")
        .ok_or_else(|| anyhow!("MirrorChyan returned no data"))?;
    let version = data
        .get("version_name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if version.is_empty() {
        return Err(anyhow!("MirrorChyan returned no version"));
    }

    Ok(MirrorChyanLatest {
        res_id: res_id.to_string(),
        version,
        url: data
            .get("url")
            .and_then(Value::as_str)
            .map(str::to_string),
        sha256: data
            .get("sha256")
            .and_then(Value::as_str)
            .map(str::to_string),
        filesize: data.get("filesize").and_then(Value::as_u64),
        release_note: data
            .get("release_note")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// 把 Mirror酱 的业务码翻译成用户能看懂的错误（参考官方错误代码表）。
fn mirror_chyan_error(code: i64, http: u16, message: &str) -> String {
    let hint = match code {
        1001 => "Mirror酱 请求参数错误 / invalid parameters",
        7001 => "Mirror酱 CDK 已过期，请更换或续费 / CDK expired",
        7002 => "Mirror酱 CDK 错误，请检查输入 / CDK invalid",
        7003 => "Mirror酱 CDK 今日下载次数已达上限，请明日再试 / daily quota exhausted",
        7004 => "Mirror酱 CDK 类型与当前安装包不匹配 / CDK mismatched",
        7005 => "Mirror酱 CDK 已被封禁，请联系 Mirror酱 售后 / CDK blocked",
        8001 => "Mirror酱 暂无当前平台/通道的可用资源 / no resource available",
        8002 | 8003 | 8004 => "Mirror酱 请求参数错误 / invalid parameters",
        8009 => "Mirror酱 流程测试 CDK 不支持实际下载 / test CDK cannot download",
        _ => "Mirror酱 服务返回错误 / MirrorChyan error",
    };
    if message.is_empty() {
        format!("{hint} (code {code}, HTTP {http})")
    } else {
        format!("{hint} (code {code}, HTTP {http}): {message}")
    }
}

// ---------------------------------------------------------------------------
// 已安装版本（MSIX 包 / Inno Setup 安装包）
// ---------------------------------------------------------------------------

/// Installer 版的安装目录（Inno Setup 的 `InstallLocation`）。
pub fn installer_install_location() -> Option<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for path in [INSTALLER_UNINSTALL_KEY, INSTALLER_UNINSTALL_KEY_WOW] {
        if let Ok(key) = hklm.open_subkey_with_flags(path, KEY_READ) {
            if let Ok(location) = key.get_value::<String, _>("InstallLocation") {
                if !location.trim().is_empty() {
                    return Some(location);
                }
            }
        }
    }
    None
}

/// 已安装的 Installer 版版本号：优先注册表 `DisplayVersion`，其次读主程序的 FileVersionInfo。
pub fn installed_installer_version() -> Option<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for path in [INSTALLER_UNINSTALL_KEY, INSTALLER_UNINSTALL_KEY_WOW] {
        if let Ok(key) = hklm.open_subkey_with_flags(path, KEY_READ) {
            if let Ok(value) = key.get_value::<String, _>("DisplayVersion") {
                let value = value.trim().to_string();
                if !value.is_empty() {
                    return Some(value);
                }
            }
        }
    }

    let location = installer_install_location()?;
    let exe = Path::new(&location).join(installer::APP_EXE_NAME);
    if !exe.exists() {
        return None;
    }
    let escaped = exe.display().to_string().replace('\'', "''");
    let script = format!("(Get-Item -LiteralPath '{escaped}').VersionInfo.FileVersion");
    let output = shell::powershell(&script).ok()?;
    let value = output.trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// 指定安装包类型的已安装版本。
pub fn installed_version(kind: InstallKind) -> Option<String> {
    match kind {
        InstallKind::Msix => installed_package_version(),
        InstallKind::Installer => installed_installer_version(),
    }
}

/// 组装 `get_config` 的返回值。
///
/// 远程不可用时返回本地信息（保持与原始二进制一致的失败位置：`get_patch`）。
pub async fn build_config() -> Result<Config> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Getting config".into()),
        ..Default::default()
    });
    let msix_version = installed_package_version();
    let installer_version = installed_installer_version();
    let installed_kind = if msix_version.is_some() {
        Some(InstallKind::Msix)
    } else if installer_version.is_some() {
        Some(InstallKind::Installer)
    } else {
        None
    };
    let installed = msix_version.or(installer_version);
    let legacy = legacy_package_installed();

    let mut config = Config::default();
    config.embedded_version = Some(env!("CARGO_PKG_VERSION").to_string());
    config.curr_version = installed.clone();
    config.installed_kind = installed_kind;
    config.need_migration = legacy;

    if let Ok(patch) = fetch_patch(InstallKind::Msix).await {
        config.version = patch.version.clone();
        config.is_update = match &installed {
            Some(current) => version::is_newer(&patch.version, current),
            None => !patch.version.is_empty(),
        };
    }
    Ok(config)
}

/// 是否位于中国大陆以外。
pub async fn generic_is_oversea() -> Result<bool> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Checking if oversea".into()),
        ..Default::default()
    });
    let mut last_error = None;
    for base in [API_BASE_PRIMARY, API_BASE_BACKUP] {
        match client()?.get(format!("{base}/ip")).send().await {
            Ok(resp) => {
                let value: Value = resp
                    .json()
                    .await
                    .map_err(|e| anyhow!("Failed to fetch ip info: {e}"))?;
                let data = unwrap_data(value);
                let division = data
                    .get("division")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_uppercase();
                return Ok(!division.is_empty() && division != "CN");
            }
            Err(error) => last_error = Some(anyhow!("Failed to fetch ip info: {error}")),
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("Failed to fetch ip info")))
}

/// 更新日志：GitHub Releases 的最新 release 说明（Markdown）。
pub async fn get_changelog(_lang: &str, from: &str) -> Result<String> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some(format!("Getting changelog: {from}")),
        ..Default::default()
    });
    let resp = client()?
        .get(RELEASES_API)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send request: {e}"))?;
    if !resp.status().is_success() {
        // 拿不到就返回空串，前端只显示版本号，不阻塞安装
        return Ok(String::new());
    }
    let releases: Value = resp
        .json()
        .await
        .map_err(|e| anyhow!("Failed to parse json: {e}"))?;
    let body = releases
        .as_array()
        .and_then(|list| {
            list.iter()
                .filter(|r| !r.get("draft").and_then(|v| v.as_bool()).unwrap_or(false))
                .find_map(|r| r.get("body").and_then(|v| v.as_str()))
        })
        .unwrap_or_default()
        .to_string();
    Ok(body)
}

/// 下载最新安装器本体。
pub async fn download_latest_installer() -> Result<Vec<u8>> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Self-updating".into()),
        ..Default::default()
    });
    let patch = fetch_patch(InstallKind::Installer).await?;
    let url = patch
        .mirrors
        .iter()
        .find(|m| m.mirror_type == "direct")
        .map(|m| m.url.clone())
        .or_else(|| patch.mirrors.first().map(|m| m.url.clone()))
        .ok_or_else(|| anyhow!("Failed to download new installer: no mirror available"))?;
    let resp = client()?
        .get(&url)
        .send()
        .await
        .map_err(|e| anyhow!("Failed to download new installer: {e}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Failed to download new installer: {}",
            resp.status()
        ));
    }
    Ok(resp
        .bytes()
        .await
        .map_err(|e| anyhow!("Failed to get new installer content: {e}"))?
        .to_vec())
}

/// 已安装的 Snap Hutao Remastered 版本（MSIX 包查询）。
pub fn installed_package_version() -> Option<String> {
    let script =
        "(Get-AppxPackage -Name 'E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8' | Select-Object -First 1).Version";
    let out = shell::powershell(script).ok()?;
    let v = out.trim().to_string();
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

/// 旧版 Snap Hutao（60568DGPStudio.SnapHutao）是否仍然安装，用于迁移提示。
pub fn legacy_package_installed() -> bool {
    let script =
        "if (Get-AppxPackage -Name '60568DGPStudio.SnapHutao') { 'true' } else { 'false' }";
    shell::powershell(script)
        .map(|out| out.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// 检查安装器自身是否需要更新（网络不可用时返回 false）。
pub async fn need_self_update() -> Result<bool> {
    sentry::add_breadcrumb(sentry::Breadcrumb {
        level: sentry::Level::Info,
        message: Some("Checking self update".into()),
        ..Default::default()
    });
    let patch = match fetch_patch(InstallKind::Installer).await {
        Ok(patch) => patch,
        Err(_) => return Ok(false),
    };
    if patch.version.is_empty() {
        return Ok(false);
    }
    Ok(version::is_newer(&patch.version, env!("CARGO_PKG_VERSION")))
}


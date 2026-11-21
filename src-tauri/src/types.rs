use serde::{Deserialize, Serialize};

/// Version/状态信息，由 `get_config` 返回给前端。
///
/// 字段与原始程序反编译结果一致（`is_update`、`need_migration`、
/// `skip_self_update`、`is_offline_mode`、`embedded_version`、`curr_version`、`token`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub version: String,
    pub is_update: bool,
    pub need_migration: bool,
    pub skip_self_update: bool,
    pub is_offline_mode: bool,
    pub embedded_version: Option<String>,
    pub curr_version: Option<String>,
    pub token: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            is_update: false,
            need_migration: false,
            skip_self_update: false,
            is_offline_mode: false,
            embedded_version: None,
            curr_version: None,
            token: None,
        }
    }
}

/// `https://api.snaphutaorp.org/patch/hutao` 返回的补丁信息（含 `?type=installer`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Patch {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub mirrors: Vec<Mirror>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mirror {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub mirror_name: String,
    #[serde(default)]
    pub mirror_type: String,
    #[serde(default)]
    pub url: String,
}

/// 胡桃 API 的统一响应包装。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomaResponse<T> {
    #[serde(default)]
    pub retcode: i32,
    #[serde(default)]
    pub message: String,
    /// 缺少 `data` 字段时自动为 `None`（serde 对 `Option` 的默认行为）。
    pub data: Option<T>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LoginReq {
    pub user_name: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RegisterReq {
    pub user_name: String,
    pub password: String,
    pub verify_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserInfo {
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub normalized_user_name: String,
    #[serde(default)]
    pub is_licensed_developer: bool,
    #[serde(default)]
    pub is_maintainer: bool,
    #[serde(default)]
    pub gacha_log_expire_at: Option<String>,
    #[serde(default)]
    pub cdn_expire_at: Option<String>,
}

/// 处理 `three_btn_custom_dialog` 的返回值：`[yes, no, cancel]`。
pub type ThreeButtonResult = [bool; 3];


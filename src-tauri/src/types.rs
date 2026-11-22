use serde::{Deserialize, Serialize};

/// 安装包类型：MSIX（Appx 部署）或 Installer（Inno Setup 的 EXE）。
///
/// 与 `Snap.Hutao.Remastered.Deployment` 的 `--installer-kind`（`Msix` / `Installer`）
/// 一一对应；跨 IPC 时序列化为小写字符串（`"msix"` / `"installer"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    #[default]
    Msix,
    Installer,
}

impl InstallKind {
    /// `/patch/hutao` 的查询串：Installer 版需要 `?type=installer`。
    pub const fn query(self) -> &'static str {
        match self {
            Self::Msix => "",
            Self::Installer => "?type=installer",
        }
    }

    /// 临时目录里保存安装包用的文件名。
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Msix => "Snap.Hutao.Remastered.msix",
            Self::Installer => "Snap.Hutao.Remastered-Setup.exe",
        }
    }

    /// Mirror酱（MirrorChyan）的资源 ID：两种安装包在 Mirror酱 上是两个资源。
    pub const fn mirror_chyan_res_id(self) -> &'static str {
        match self {
            Self::Msix => "SnapHutaoRemastered_msix",
            Self::Installer => "SnapHutaoRemastered",
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Msix => "msix",
            Self::Installer => "installer",
        }
    }

    pub const fn is_msix(self) -> bool {
        matches!(self, Self::Msix)
    }
}

/// Version/状态信息，由 `get_config` 返回给前端。
///
/// 字段与原始程序反编译结果一致（`is_update`、`need_migration`、
/// `skip_self_update`、`is_offline_mode`、`embedded_version`、`curr_version`、`token`），
/// 另外补充 `installed_kind`：检测到的已安装安装包类型（两种都未安装时为 `null`）。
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
    #[serde(default)]
    pub installed_kind: Option<InstallKind>,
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
            installed_kind: None,
        }
    }
}

/// Mirror酱 `GET /api/resources/{res_id}/latest` 的解析结果。
///
/// 没有填写 CDK 时接口仍会返回 `version`（可用来比较版本），但不会返回 `url`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorChyanLatest {
    pub res_id: String,
    pub version: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub filesize: Option<u64>,
    #[serde(default)]
    pub release_note: Option<String>,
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


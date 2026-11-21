use anyhow::{anyhow, Result};
use std::path::Path;

use crate::utils::shell;

/// Remastered 生态使用的两张根证书（内嵌，随安装器分发）。
pub const CA_SUBJECT: &str = "SnapHutaoRemasteringProject";
pub const ROOT_CA_SUBJECT: &str = "SnapHutaoRemasteringProject Root CA";

pub const CA_CER: &[u8] = include_bytes!("../../assets/SnapHutaoRemasteringProjectCA.cer");
pub const ROOT_CA_CER: &[u8] = include_bytes!("../../assets/SnapHutaoRemasteringProjectRootCA.cer");

/// 检查 LocalMachine/Root 中两张证书是否都已安装。
pub fn is_installed() -> bool {
    let script = format!(
        "$c = Get-ChildItem Cert:\\LocalMachine\\Root; \
         $ca = $c | Where-Object {{ $_.Subject -like '*{CA_SUBJECT}*' }}; \
         $root = $c | Where-Object {{ $_.Subject -like '*{ROOT_CA_SUBJECT}*' }}; \
         if ($ca -and $root) {{ 'true' }} else {{ 'false' }}"
    );
    match shell::powershell(&script) {
        Ok(out) => out.trim().eq_ignore_ascii_case("true"),
        Err(_) => false,
    }
}

/// 把内嵌的两张证书导入 LocalMachine/Root。
pub fn install_certificates() -> Result<()> {
    let dir = std::env::temp_dir();
    let ca_path = dir.join("SnapHutaoRemasteringProjectCA.cer");
    let root_path = dir.join("SnapHutaoRemasteringProjectRootCA.cer");
    std::fs::write(&ca_path, CA_CER)
        .map_err(|e| anyhow!("Failed to create certificate file: {e}"))?;
    std::fs::write(&root_path, ROOT_CA_CER)
        .map_err(|e| anyhow!("Failed to create certificate file: {e}"))?;

    for path in [&ca_path, &root_path] {
        import_certificate(path)?;
    }
    Ok(())
}

fn import_certificate(path: &Path) -> Result<()> {
    let escaped = path.display().to_string().replace('\'', "''");
    let script = format!(
        "Import-Certificate -FilePath '{escaped}' -CertStoreLocation Cert:\\LocalMachine\\Root | Out-Null"
    );
    shell::powershell(&script).map_err(|e| anyhow!("Failed to add certificate to store: {e}"))?;
    Ok(())
}

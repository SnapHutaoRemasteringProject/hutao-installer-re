//! 证书存储操作：直接调用 Crypt32（Win32 API），不再经过 PowerShell。
//!
//! 安装器由 `app.manifest` 以 `requireAdministrator` 启动，因此可以像原版
//! Snap.Hutao 一样用 `CertOpenStore` 打开 `LocalMachine\Root`，再通过
//! `CertCreateCertificateContext` + `CertAddCertificateContextToStore`
//! 直接把内嵌的 DER 证书写入本机根存储。

use anyhow::{anyhow, Result};
use std::ffi::c_void;

use windows::Win32::Security::Cryptography::{
    CertAddCertificateContextToStore, CertCloseStore, CertCreateCertificateContext,
    CertFindCertificateInStore, CertFreeCertificateContext, CertOpenStore, CERT_CONTEXT,
    CERT_FIND_EXISTING, CERT_OPEN_STORE_FLAGS, CERT_STORE_ADD_NEW, CERT_STORE_PROV_SYSTEM_A,
    CERT_STORE_READONLY_FLAG, CERT_SYSTEM_STORE_LOCAL_MACHINE, HCERTSTORE, PKCS_7_ASN_ENCODING,
    X509_ASN_ENCODING,
};

/// Remastered 生态使用的两张根证书（内嵌，随安装器分发）。
pub const CA_CER: &[u8] = include_bytes!("../../assets/SnapHutaoRemasteringProjectCA.cer");
pub const ROOT_CA_CER: &[u8] = include_bytes!("../../assets/SnapHutaoRemasteringProjectRootCA.cer");

/// `CERT_STORE_PROV_SYSTEM_A` 的 `pvPara` 是 ANSI 空结尾字符串。
const ROOT_STORE: &[u8] = b"ROOT\0";

/// 打开 `LocalMachine\Root`。
///
/// `read_only` 为 true 时以只读方式打开（普通用户也能读，用于检测）；
/// 否则以可写方式打开（由管理员清单保证权限）。
fn open_root_store(read_only: bool) -> Result<HCERTSTORE> {
    let mut flags = CERT_OPEN_STORE_FLAGS(CERT_SYSTEM_STORE_LOCAL_MACHINE);
    if read_only {
        flags |= CERT_STORE_READONLY_FLAG;
    }

    // SAFETY: `ROOT_STORE` 是 `'static` 的 ANSI 空结尾字符串，调用期间始终有效。
    unsafe {
        CertOpenStore(
            CERT_STORE_PROV_SYSTEM_A,
            X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
            None,
            flags,
            Some(ROOT_STORE.as_ptr() as *const c_void),
        )
        .map_err(|e| anyhow!("Failed to open store: {e}"))
    }
}

/// `HCERTSTORE` 的 RAII 包装，提前返回时也不会泄漏句柄。
struct StoreHandle(HCERTSTORE);

impl Drop for StoreHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CertCloseStore(Some(self.0), 0);
        }
    }
}

/// `CERT_CONTEXT` 的 RAII 包装，离开作用域时自动 `CertFreeCertificateContext`。
struct CertHandle(*mut CERT_CONTEXT);

impl CertHandle {
    /// 把 DER 编码的证书解析成 `CERT_CONTEXT`。
    fn new(der: &[u8]) -> Result<Self> {
        let context = unsafe { CertCreateCertificateContext(X509_ASN_ENCODING, der) };
        if context.is_null() {
            return Err(anyhow!(
                "Failed to create certificate context: {}",
                windows::core::Error::from_thread()
            ));
        }
        Ok(Self(context))
    }

    fn as_ptr(&self) -> *const CERT_CONTEXT {
        self.0
    }
}

impl Drop for CertHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CertFreeCertificateContext(Some(self.0));
        }
    }
}

/// 在存储中查找与给定证书完全一致（整个编码相同）的条目。
///
/// 返回值是只读上下文，调用方负责 `CertFreeCertificateContext`。
fn find_in_store(store: HCERTSTORE, cert: &CertHandle) -> *mut CERT_CONTEXT {
    unsafe {
        CertFindCertificateInStore(
            store,
            X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
            0,
            CERT_FIND_EXISTING,
            Some(cert.as_ptr() as *const c_void),
            None,
        )
    }
}

fn is_in_store(store: HCERTSTORE, der: &[u8]) -> Result<bool> {
    let cert = CertHandle::new(der)?;
    let found = find_in_store(store, &cert);
    if found.is_null() {
        return Ok(false);
    }
    unsafe {
        let _ = CertFreeCertificateContext(Some(found));
    }
    Ok(true)
}

fn add_to_store(store: HCERTSTORE, der: &[u8]) -> Result<()> {
    let cert = CertHandle::new(der)?;

    // 已经存在（例如上一轮安装中途失败）时不重复写入。
    let found = find_in_store(store, &cert);
    if !found.is_null() {
        unsafe {
            let _ = CertFreeCertificateContext(Some(found));
        }
        return Ok(());
    }

    unsafe {
        CertAddCertificateContextToStore(Some(store), cert.as_ptr(), CERT_STORE_ADD_NEW, None)
            .map_err(|e| anyhow!("Failed to add certificate to store: {e}"))?;
    }
    Ok(())
}

/// 检查 `LocalMachine\Root` 中两张证书是否都已安装。
///
/// 按“证书编码完全相同”判断，因此证书续签后旧条目不会被误认为已安装。
pub fn is_installed() -> bool {
    let store = match open_root_store(true) {
        Ok(store) => StoreHandle(store),
        Err(_) => return false,
    };
    match (is_in_store(store.0, CA_CER), is_in_store(store.0, ROOT_CA_CER)) {
        (Ok(ca), Ok(root)) => ca && root,
        _ => false,
    }
}

/// 把内嵌的两张证书导入 `LocalMachine\Root`（需要管理员权限）。
pub fn install_certificates() -> Result<()> {
    let store = StoreHandle(open_root_store(false)?);
    add_to_store(store.0, CA_CER)?;
    add_to_store(store.0, ROOT_CA_CER)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::Cryptography::{CERT_STORE_PROV_MEMORY, CERT_QUERY_ENCODING_TYPE};

    #[test]
    fn embedded_certificates_parse() {
        // 两张内嵌证书都是 DER，Crypt32 能解析出上下文。
        assert!(CertHandle::new(CA_CER).is_ok());
        assert!(CertHandle::new(ROOT_CA_CER).is_ok());
    }

    #[test]
    fn root_store_can_be_opened_read_only() {
        // 只读打开，测试不会写入或删除任何证书。
        let store = StoreHandle(open_root_store(true).expect("LocalMachine\\Root should open"));
        assert!(is_in_store(store.0, CA_CER).is_ok());
        assert!(is_in_store(store.0, ROOT_CA_CER).is_ok());
    }

    #[test]
    fn certificates_can_be_added_to_a_store() {
        // 用内存存储验证写入流程，避免改动本机根存储。
        let store = unsafe {
            CertOpenStore(
                CERT_STORE_PROV_MEMORY,
                CERT_QUERY_ENCODING_TYPE(0),
                None,
                CERT_OPEN_STORE_FLAGS(0),
                None,
            )
        }
        .expect("memory store should open");
        let store = StoreHandle(store);

        assert!(!is_in_store(store.0, CA_CER).unwrap());
        add_to_store(store.0, CA_CER).unwrap();
        add_to_store(store.0, ROOT_CA_CER).unwrap();
        assert!(is_in_store(store.0, CA_CER).unwrap());
        assert!(is_in_store(store.0, ROOT_CA_CER).unwrap());

        // 幂等：重复添加同一张证书不会报错。
        add_to_store(store.0, CA_CER).unwrap();
    }
}

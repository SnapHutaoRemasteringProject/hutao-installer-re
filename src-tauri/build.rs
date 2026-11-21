fn main() {
    // release 构建嵌入自定义清单（requestedExecutionLevel=requireAdministrator，与原始安装器一致）。
    // debug/test 构建保持 Tauri 默认清单，便于本机调试与单元测试。
    let mut attributes = tauri_build::Attributes::new();
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        attributes = attributes.windows_attributes(
            tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest")),
        );
    }
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("failed to run tauri-build: {error}");
    }
}

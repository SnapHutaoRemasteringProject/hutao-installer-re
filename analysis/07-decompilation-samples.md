# 反编译片段（关键函数）

以下为 IDA Hex-Rays 输出的人工整理版，保留原始语义与控制流，省略了状态机样板代码。

## `main`（RVA `0x756A2`，4.6 KB）

```c
v43 = a1;
// 1) 组装 WebView2 启动参数
sub_1DF10E(v122, *(_QWORD*)(a1+8), *(_QWORD*)(a1+16));           // String::from(...)
sub_36D6D6(v122, "HutaoInstaller--disable-features=msWebOOUI,...", 14);  // 取前 14 字节 "HutaoInstaller"
sub_1DF3A9(v95, "main14.010.13C:\\...\\tauri-utils-2.7.0\\src\\platform.rs", 4);
...
// 2) 读取注册表 HKCU\...\appxy 的某个值（自更新/配置缓存）
RegOpenKeyExW(HKEY_CURRENT_USER, ...);
RegQueryValueExW(...);                                            // 2048 字节缓冲，ERROR_MORE_DATA 时扩容
RegCloseKey(...);
// 3) Builder：注册 35 个命令 + setup 回调
sub_E3CB(&v60);                                                   // tauri::Builder::run(...)
```

`sub_1DF3A9` 的第二个参数是 `&str` 的 (ptr,len)，所以 `"Main window created"`（19 字节）等
命令名都在 `0x563180` 的字符串池里被切片引用。

## `get_config`（RVA `0xA3214`，async 状态机）

```c
// 0x2CE1B 是 generate_handler! 生成的 dispatch，0xA3214 是该命令的 poll 实现
if (*(BYTE*)(a1+2608) == 0) sub_40A7C0(a1+1496, a1+392, 1104);   // 初始化 Future 状态
...
sub_1DF3A9(v62, "installerChecking vcrtSOFTWARE\\Microsoft\\VisualStudio\\14.0\\VC\\Runtimes\\x64"
                "SOFTWARE\\WOW6432Node\\...\\Runtimes\\x64Installedsrc\\installer.rs", 9);
sub_1DF3A9(v63, "Getting config", 14);                            // breadcrumb: Getting config
...
sub_3EC05C(&v80);                                                 // 创建 PackageManager
if (v81) { ... }                                                  // 失败 → breadcrumb
else {
  sub_3EBFF1(&v82, v19, "Failed to check if has current: ");      // FindPackagesByPackageFamilyName
  sub_4E128(&v84, v82);                                           // First() 迭代器
  sub_4E0D1(&v77, v84);                                           // 读取 Id / Version
  ...
}
...
// 反序列化远端 patch JSON（字段名直接来自 serde）
sub_33A499(&v60, "is_updateneed_migrationskip_self_updateis_offline_mode"
                  "embedded_versioncurr_versionhttps://secure.globalsign.com/...", 9, v31);
sub_33A499(&v60, "need_migrationskip_self_update...", 14, v53);   // need_migration
sub_33A499(&v60, "skip_self_updateis_offline_mode...", 16, 0);    // skip_self_update
sub_1BEA5A(&v60, 0);                                              // embedded_version
sub_1BEA97(&v60, "curr_version...", 12, &v106);                   // curr_version
sub_1BEA97(&v60, "token", 5, &v108);                              // token
...
sub_954A2(...);                                                   // Resolver::respond(Ok(Config{..}))
```

字段顺序与 `types.rs::Config` 一致：`is_update, need_migration, skip_self_update,
is_offline_mode, embedded_version, curr_version, token`。

## `error_dialog`（RVA `0xE7FDD`）

```c
// 取参数：title / message（两个 &str，来自 IPC JSON）
v34 = &unk_5631F7;  v35 = &unk_6C6A75;   // "error_dialog" + 长度 12
sub_1A1D2D(&v40);                         // 反序列化参数
sub_B16B(&v40, a1 + 3848);                // 构造 TaskDialog
...
sub_7E691(a1 + 3848);                     // 显示
sub_954A2(...);                           // resolve(Ok(()))
```

即：`#[tauri::command] async fn error_dialog(title: String, message: String)`，
内部用原生 TaskDialog（`rfd`/`winsafe` 包装 `TaskDialogIndirect`）展示。

## `download_package`（RVA `0x1A591B`）

```c
// 参数: mirrorUrl: String, id: String（事件名）
sub_1DF3A9(&v34, "Downloading package from ", 24);
...
sub_33A499(...);                         // 读取 args.id / args.mirrorUrl
...
// 分块下载：fs.rs 的 Range 逻辑（见 03-backend-modules.md）
```

事件通过 `AppHandle::emit(id, [written, total])` 发出；前端 `event.listen(uuid, ...)`
接收（uuid 由 vendor bundle 的 module 9980 生成）。

> 说明：本文记录的是原始 DGP-Studio 二进制（2.5.11）的分析结果。当前仓库已把域名与包身份迁移到 snaphutaorp.org / Snap Hutao Remastered，逐项对照见 [08-snaphutaorp-migration.md](08-snaphutaorp-migration.md)。

# 后端模块还原

原始源码路径由二进制中的 panic 位置字符串还原：

```
src\main.rs
src\api.rs
src\installer.rs
src\fs.rs
src\cli\arg.rs              (类型名 hutao_installer::cli::arg::Command)
src\utils\cert.rs
src\utils\font.rs
src\utils\hash.rs
src\utils\process.rs
src\module\wv2.rs
src\module\singleton.rs
```

本仓库的模块划分与之一一对应（`cli::arg::Command` 见 `src/cli.rs`）。

## main.rs

| 行为 | 证据字符串 |
| --- | --- |
| 注入 WebView2 启动参数 | `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required` |
| Sentry 初始化 | `HutaoInstaller started` |
| 系统版本检查 | `不支持的操作系统版本` / `需要 10.0.19045.5371 及更新版本，当前系统版本: ` |
| 切换临时目录 | `无法访问临时文件夹` / `Failed to set current dir to temp dir: ` |
| 临时目录规范化 | `无法解析临时文件夹路径` / `Failed to canonicalize temp dir: , error: ` |
| 单实例 | `HUTAO-INSTALLER-SINGLETON`、`Mutex created`、`Mutex found, but window not found`、`Another instance is running`、`Singleton instance created`、`Singleton instance destroyed` |
| 窗口就绪 | `Main window created` |
| 运行失败 | `error while running tauri application` |
| 环境横幅 | `HutaoInstaller-online/2.5.11-r268.344e4c6+2509162150 Webview2/ Windows/ Threads/` |

## api.rs

| 函数 | 接口 | 说明 |
| --- | --- | --- |
| `homa_login` | `POST https://homa.snapgenshin.com/Passport/Login` | body `{UserName,Password}` |
| `homa_register` | `POST .../Passport/Register` | body `{UserName,Password,VerifyCode}` |
| `homa_request_verify_code` | `POST .../Passport/Verify` | body `{UserName}` |
| `homa_fetch_userinfo` | `GET .../Passport/UserInfo` | `Authorization: Bearer <token>` |
| `homa_use_redeem_code` | `POST .../Redeem/Use` | Bearer + `{Code}` |
| `homa_fetch_cdn` | `GET .../Distribution/GetAcceleratedMirror?Filename=` | Bearer，取返回 urls 的第一个 |
| `generic_get_patch` | `GET https://api.snapgenshin.com/patch/hutao` | `{data:{version,sha256,mirrors[]}}` |
| `generic_is_oversea` | `GET https://api.snapgenshin.com/ip` | `division` 字段判断 |
| `get_config` / `need_self_update` | `GET https://api.snapgenshin.com/patch/hutao-deployment` | `{is_update,need_migration,skip_self_update,is_offline_mode,embedded_version,curr_version,token,version}` |
| `get_changelog` | `GET https://api.qhy04.com/hutaocdn/changelog?lang=&from=` | HTML |
| `self_update` | `GET https://api.qhy04.com/hutaocdn/deployment` | 下载新 exe |

请求特性：
- 自定义头 `x-hutao-device-id`（由 `HKLM\SOFTWARE\Microsoft\Cryptography!MachineGuid` 派生）。
- 日志类 breadcrumb：`Logging in homa`、`Registering homa`、`Fetching userinfo from homa`、
  `Fetching cdn from homa`、`Fetching patch`、`Checking if oversea`、`Fetching ip info`、
  `Requesting verify code from homa`、`Using redeem code on homa`、`Getting config`、
  `Checking self update`、`Self-updating`、`Getting  changelog: `。

## installer.rs

| 功能 | 关键实现 | 证据 |
| --- | --- | --- |
| `check_vcrt` | 读 `HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64!Installed`，再查 `WOW6432Node` | `installerChecking vcrtSOFTWARE\...Runtimes\x64...Installed` |
| `install_vcrt` | 下载 `https://aka.ms/vs/17/release/vc_redist.x64.exe` → `vc_redist.x64.exe /quiet /norestart` | `Downloading vcrt`、`Spawning vcrt installer`、`/quiet`、`/norestart`、`VCRT installer running, wait for it`、`VCRT installer failed: ` |
| `check_globalsign_r45` | 下载 `https://secure.globalsign.com/cacert/codesigningrootr45.crt`，TaskDialog 警告后导入 LocalMachine Root | `Adding certificate to LocalMachine/ThirdParty Root CA store`、`please click [yes] on the [Security Waring] dialog` |
| `is_hutao_running` / `kill_process` | 进程快照查找 `Snap.Hutao.exe`，`OpenProcess`+`TerminateProcess` | `Killing process `、`Failed to terminate process: `、`Failed to open process: ` |
| `head_package` | 取 Content-Length | `Failed to get content length` |
| `download_package` | Range 分块 + 重试写入 `%TEMP%\Snap.Hutao.msix` | `Failed to create HTTP stream for chunk `、`Failed to read chunk `、`Failed to download chunk  retries: `、`Range` |
| `check_temp_package_valid` | 比对 sha256 | `Failed to calculate sha256: ` |
| `extract_package` | brotli 解压内嵌 msix 并写出 | `Extracting package`、`Snap.Hutao.msix`、`Failed to decompress offline package: ` |
| `install_package` | 校验哈希 → WinRT `PackageManager` 部署 | `Installing package`、`Installer hash mismatch`、`Failed to add package: , HResult Last Error: `、`Failed to create AddPackageOptions`、`Failed to create package manager`、`ms-settings:developers` |
| `remove_outdated_package` | `FindPackagesByPackageFamilyName` → `RemovePackageAsync` | `Removing outdated package`、`Failed to find packages by package family name: `、`Failed to remove package: ` |
| `create_desktop_lnk` | `lnk` crate 写 `Desktop\Snap Hutao.lnk`，目标 `shell:AppsFolder\...!App` | `Creating desktop lnk`、`Failed to save shell link: `、`Failed to query shell link persist file: ` |
| `launch_and_exit` | ShellExecute AUMID 后退出 | `shell:AppsFolder\60568DGPStudio.SnapHutao_wbnnev551gwxy!App` |
| `check_win32_long_path_support` | 读/写 `LongPathsEnabled` | `Checking Win32 long path support`、`Enabling long path support` |
| `check/install Segoe Fluent Icons` | 字体目录 + 注册表 + `WM_FONTCHANGE` | `Checking Segoe Fluent Icons font`、`Installing Segoe Fluent Icons font`、`SegoeIcons.ttf` |
| `self_update` | 写 `*.new.exe` → 重命名覆盖 → 重启 | `Rename attempt  failed`、`Rename failed, attempting direct overwrite`、`Failed to update executable: ` |

## fs.rs

- 分块下载：`Range: bytes=<start>-<end>`，每块失败重试。
- 5MB 测速：`Range: bytes=0-5242879`，按耗时换算 MB/s，超时返回 `-1`。
- 证据：`Failed to download: URL  returned `、`Failed to send http request: `、
  `Failed to create target file: `、`bytes=`。

## utils

| 模块 | 行为 |
| --- | --- |
| `hash.rs` | `md5`（设备指纹）、`sha256`（安装包校验） |
| `process.rs` | 进程快照 / 打开 / 结束 / 等待退出（`WaitForSingleObject failed for pid `） |
| `cert.rs` | 直接调用 Crypt32（`CertOpenStore` / `CertCreateCertificateContext` / `CertAddCertificateContextToStore`）查找与导入（`Failed to open store: `、`ROOT`） |
| `font.rs` | 字体文件复制、注册表登记、`WM_FONTCHANGE` 广播、多次重试删除旧字体资源 |
| `version.rs` | `Version{major,minor,build,revision}`，`Version string has too many parts` |

## module

| 模块 | 行为 |
| --- | --- |
| `wv2.rs` | 检查 WebView2 注册表；缺失则下载 `MicrosoftEdgeWebview2Setup.exe` 并安装；文案 `WebView2 installer is not running, start downloading` / `start installing` / `already running, wait for it` / `finished successfully` |
| `singleton.rs` | 单实例；文案 `Singleton window created`、`Switch to webview window`、`Switch to wv2 install window`、`Failed to get window handle: ` |

## 实现差异（等价替换）

| 原始实现 | 本重建 | 影响 |
| --- | --- | --- |
| WinRT `PackageManager` 部署，真实百分比进度 | `Add-AppxPackage` 子进程，阶段进度 0/100 | 功能等价，进度粒度更粗 |
| `lnk` crate 写快捷方式 | PowerShell `WScript.Shell` | 产物一致 |
| `windows` crate 进程 API | `tasklist` / `taskkill` | 结果一致 |
| 命名互斥体 + 窗口消息 | 本地端口占用 + 唤醒包 | 语义一致 |
| `chksum-*` 哈希 | `sha2` / `md5` | 结果一致 |
| `winsafe`/`rfd` 对话框 | `rfd`（同样落到 `TaskDialogIndirect`） | 外观一致 |

# Snap Hutao Remastered Deployment（源码重建 + snaphutaorp.org 迁移）

对一个已消失的 Tauri 安装器（`Snap.Hutao.Deployment.exe`，内部名 `hutao-installer`，
版本 `2.5.11`，DGP-Studio 以 MIT 开源、仓库已 404）做了完整逆向与同功能源码重建，
随后把全部服务域名与包身份**迁移到 SnapHutaoRemasteringProject 生态**（snaphutaorp.org）。

> Windows 安装器：Tauri 2 + Rust 后端 + Vue 3 前端。负责下载 / 校验 / 部署
> **Snap Hutao Remastered** 的 MSIX 包，并补齐 MSVC 运行库、
> `SnapHutaoRemasteringProject` 根证书、Segoe Fluent Icons 字体、Win32 长路径等环境。

迁移明细（每条常量都能追溯到 `Snap.Hutao.Remastered-aot` 或
`Snap.Hutao.Deployment` 源码）：[`analysis/08-snaphutaorp-migration.md`](analysis/08-snaphutaorp-migration.md)。

## 服务与身份（迁移后）

| 项 | 值 |
| --- | --- |
| 帐号服务 | `https://homa.snaphutaorp.org`（备 `homa.hutaorp.org`），`/Passport/v2/*` |
| 分发 API | `https://api.snaphutaorp.org`（备 `api.hutaorp.org`），`/patch/hutao`、`?type=installer` |
| 安装包托管 | `https://package.snaphutaorp.org/Publish/…appinstaller` |
| Sentry | `…@o4510769861820416.ingest.us.sentry.io/4510844382871552` |
| MSIX Identity | `E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8` |
| 包族名 / AUMID | `…_k3erpsn8bwzzy` / `shell:AppsFolder\…!App` |
| 主程序 / 安装包 | `Snap.Hutao.Remastered.exe` / `Snap.Hutao.Remastered.msix` |
| 产品 | `Snap.Hutao.Remastered.Deployment` 2.0.2，identifier `org.snaphutaorp.remastered.deployment` |

## 目录

```
.
├── index.html, package.json, rsbuild.config.ts, tsconfig.json
├── src/                     # Vue 3 + TypeScript 前端（由 bundle 还原）
│   ├── App.vue              # 主界面 + 状态机
│   ├── components/          # Checkbox / CheckIcon / Markdown
│   ├── api/                 # Tauri 命令封装、homa API、RSA
│   ├── i18n/                # chs / cht / en 三套词条
│   ├── styles/index.css     # 原编译产物 CSS（逐字节还原）
│   └── utils/               # 版本号比较、格式化、uuid
├── public/hutao.png         # 安装器左侧主视觉图（Remastered 的 MSIX Logo）
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── app.manifest         # requireAdministrator
│   ├── capabilities/default.json
│   ├── assets/*.cer         # Remastered CA / Root CA（内嵌）
│   ├── icons/icon.ico       # 从 PE 资源提取（13 种尺寸）
│   └── src/
│       ├── main.rs          # 启动流程 + 36 个 IPC 命令
│       ├── api.rs           # homa v2 / patch / package / releases
│       ├── installer.rs     # 安装、部署、证书、字体、快捷方式、自更新
│       ├── fs.rs            # Range 分块下载、5MB 测速
│       ├── dialogs.rs       # 原生 TaskDialog 对话框
│       ├── cli.rs           # clap 命令行
│       ├── types.rs         # 跨 IPC 数据结构
│       ├── module/{wv2,singleton}.rs
│       └── utils/{cert,font,hash,process,shell,version}.rs
├── analysis/                # 逆向记录 + 迁移记录（08）
├── original/                # 分析样本与提取产物（历史）
├── scripts/build.ps1        # 一键构建
└── tools/                   # 提取/校验脚本（可复现）
```

## 构建

前置：Node.js ≥ 18、Rust ≥ 1.77（MSVC 工具链）、WebView2 运行时。

```powershell
npm install
npm run build            # 生成 dist/（前端）

# 一键构建（自动定位 cargo、自动带 custom-protocol、产出重命名后的 exe）
powershell -File scripts\build.ps1          # Windows PowerShell 5.1
pwsh -File scripts\build.ps1                # PowerShell 7（如已安装）
```

等价的手工步骤：

```powershell
cd src-tauri
cargo build --release --features custom-protocol
```

> ⚠️ `custom-protocol` 必须启用：这是 Tauri 发布构建的约定，缺少它时 Tauri 会按
> “dev 模式”运行（读取 `devUrl`、不内嵌 `dist/`）。Tauri CLI 会自动添加，直接
> `cargo build` 时需要手动指定。
>
> 🔧 **`cargo` 不在 PATH**：rustup 默认装到 `%USERPROFILE%\.cargo\bin`，但不会自动加入
> 用户 PATH。`scripts/build.ps1` 已内置查找逻辑（PATH → `%USERPROFILE%\.cargo\bin` →
> `rustup which cargo`），可直接使用；若想在任意终端里用 `cargo`，执行一次：
>
> ```powershell
> $env:Path += ";$env:USERPROFILE\.cargo\bin"        # 仅当前会话
> [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path','User') + ";$env:USERPROFILE\.cargo\bin", 'User')   # 永久（需重开终端）
> ```

构建产物：`src-tauri/target/release/hutao-installer.exe`，脚本会同时复制为
`dist/Snap.Hutao.Remastered.Deployment.exe`。
`src-tauri/app.manifest` 会一并嵌入（`requestedExecutionLevel=requireAdministrator`，
与原始二进制一致；部署 MSIX、写 HKLM 都需要管理员权限）。

> ⚠️ **`app.manifest` 必须是纯 ASCII 且以 `<assembly` 开头**：资源写入时会在最前面填充空格，
> 若首行是 `<?xml ...?>`（前面带空格）或含中文注释，SxS 解析失败会报
> 「应用程序的并行配置不正确」(14001)，程序根本无法启动。改这个文件后务必检查嵌入结果
> （`python tools/verify_manifest.py`）。

> ⚠️ **自更新会替换构建产物**：启动时若远端安装器版本更高，程序会下载官方
> `Snap.Hutao.Remastered-<ver>-Setup.exe` 覆盖自身并重启（原程序行为）。
> 本仓库版本已对齐当前发布版 `2.0.2`，正常不会触发；若把版本改小，运行一次后
> `target/release/hutao-installer.exe` 会被官方安装器替换，重新 `cargo build` 即可恢复。

命令行（与原始 `cli::arg::Command` 对应）：

```powershell
Snap.Hutao.Remastered.Deployment.exe install     # 安装
Snap.Hutao.Remastered.Deployment.exe update      # 更新
Snap.Hutao.Remastered.Deployment.exe --offline   # 离线模式
```

## 功能对照

36 个 IPC 命令与前端调用一一对应，详见 [`analysis/02-ipc-commands.md`](analysis/02-ipc-commands.md)：

| 分组 | 命令 |
| --- | --- |
| 胡桃帐号 | `homa_request_verify_code` `homa_register` `homa_login` `homa_use_redeem_code` `homa_fetch_userinfo` `homa_fetch_cdn` |
| 通用信息 | `generic_is_oversea` `generic_get_patch` `get_config` `need_self_update` `self_update` `get_changelog` `open_browser` `exit` |
| 对话框 | `error_dialog` `message_dialog` `confirm_dialog` `two_btn_custom_dialog` `three_btn_custom_dialog` |
| 下载部署 | `speedtest_5mb` `head_package` `check_temp_package_valid` `download_package` `extract_package` `install_package` |
| 环境依赖 | `check_vcrt` `install_vcrt` `check_trusted_certificates` `check_segoe_fluent_icons_font` `install_segoe_fluent_icons_font` `check_win32_long_path_support` |
| 进程/收尾 | `is_hutao_running` `kill_process` `remove_outdated_package` `create_desktop_lnk` `launch_and_exit` |

安装流程（与前端状态机一致）：

```
get_config → generic_get_patch（版本/validation/镜像）→ 自更新循环（need_self_update/self_update）
→ 镜像选择 + speedtest_5mb → download_package(Range 分块, 事件上报进度)
→ check_vcrt / install_vcrt → check_trusted_certificates
→ is_hutao_running / kill_process → check_segoe_fluent_icons_font / install
→ check_win32_long_path_support → 可选 remove_outdated_package（检测旧版 Snap Hutao）
→ install_package（校验 → MSIX 部署）→ create_desktop_lnk → launch_and_exit
```

## 还原度与已知差异

行为、IPC 契约、UI、文案、状态机、版本比较、镜像测速、进度上报方式（UUID 事件名 +
`event.listen`）与原始二进制一致；域名/包身份按 Remastered 生态替换。实现层面的等价替换
（详见 [`analysis/03-backend-modules.md`](analysis/03-backend-modules.md)）：

1. **对话框**：原程序用 `rfd` 的 `MessageButtons::OkCancelCustom` /
   `YesNoCancelCustom`（底层 `TaskDialogIndirect`）。本重建同样使用 `rfd`。
2. **MSIX 部署**：原程序用 WinRT `PackageManager::AddPackageByUriAsync` 汇报真实进度；
   本重建改用同一部署引擎的 `Add-AppxPackage`，进度以阶段值汇报。
3. **进程/证书/字体/快捷方式**：原程序走 Win32/COM；本重建走系统自带
   `tasklist` / `taskkill` / `powershell`，结果等价。
4. **单实例**：原程序用命名互斥体 + 窗口消息；本重建用本地端口占用 + 唤醒包。
5. **离线包与字体**：不随仓库分发（见 `src-tauri/assets/README.md`）。
6. **窗口尺寸**：按截图与 CSS 推算 840×500，可在 `tauri.conf.json` 调整。
7. **更新日志**：原 `api.qhy04.com/hutaocdn/changelog` 已下线，改为读取项目
   GitHub Releases 的最新 release 正文（Markdown）。
8. **加速下载**：原 `/Distribution/GetAcceleratedMirror` 已下线，改为解析
   `package.snaphutaorp.org` 的 App Installer 描述文件，取主包地址。
9. **镜像选择**：`browser` 类型镜像（GitHub release 页）永不用于下载；排序时 direct 永远在前。
   下载器改为 16 MiB 分片 × 8 并发（适配 1.6 GB 的 MSIX），详见
   [`analysis/09-download-and-mirror-fixes.md`](analysis/09-download-and-mirror-fixes.md)。

## 验证

```powershell
cd src-tauri; cargo test; cd ..
python tools/verify_contract.py     # 前端 36 ↔ 后端 36
```

`analysis/06-verification.md` 记录了完整验证过程与结果；`analysis/08-snaphutaorp-migration.md`
记录了本次迁移的逐项对照。

## 许可

原项目为 MIT（DGP-Studio）。本重建同为 MIT，见 [LICENSE](LICENSE)。
仓库不包含 Snap Hutao 的 MSIX 安装包、Microsoft 字体文件等第三方专有二进制；
`src-tauri/assets/*.cer` 是公开发布的根证书。

# Snap Hutao Remastered Deployment（源码重建 + snaphutaorp.org 迁移）

对一个已消失的 Tauri 安装器（`Snap.Hutao.Deployment.exe`，内部名 `hutao-installer`，
版本 `2.5.11`，DGP-Studio 以 MIT 开源、仓库已 404）做了完整逆向与同功能源码重建，
随后把全部服务域名与包身份**迁移到 SnapHutaoRemasteringProject 生态**（snaphutaorp.org）。

> Windows 安装器：Tauri 2 + Rust 后端 + Vue 3 前端。负责下载 / 校验 / 部署
> **Snap Hutao Remastered** 的安装包，支持两种形态：**MSIX**（Appx 部署）与
> **Installer**（Inno Setup 的 EXE）；下载源可选官方直链镜像或 **Mirror酱
> （MirrorChyan）**。并补齐 MSVC 运行库、`SnapHutaoRemasteringProject` 根证书、
> Segoe Fluent Icons 字体、Win32 长路径等环境。

迁移明细（每条常量都能追溯到 `Snap.Hutao.Remastered-aot` 或
`Snap.Hutao.Deployment` 源码）：[`analysis/08-snaphutaorp-migration.md`](analysis/08-snaphutaorp-migration.md)。

## 服务与身份（迁移后）

| 项 | 值 |
| --- | --- |
| 帐号服务 | `https://homa.snaphutaorp.org`（备 `homa.hutaorp.org`），`/Passport/v2/*` |
| 分发 API | `https://api.snaphutaorp.org`（备 `api.hutaorp.org`），`/patch/hutao`、`?type=installer` |
| 安装包托管 | `https://package.snaphutaorp.org/Publish/…appinstaller` |
| Sentry | `…@o4510769861820416.ingest.us.sentry.io/4512513793130496`（项目 `snap-hutao-installer`） |
| MSIX Identity | `E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8` |
| 包族名 / AUMID | `…_k3erpsn8bwzzy` / `shell:AppsFolder\…!App` |
| 主程序 / 安装包 | `Snap.Hutao.Remastered.exe` / `Snap.Hutao.Remastered.msix` |
| 产品 | `Snap.Hutao.Remastered.Deployment` 2.1.0，identifier `org.snaphutaorp.remastered.deployment` |

## 目录

```
.
├── .github/workflows/       # CI：构建 / 测试 / NuGet 发布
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
│       ├── main.rs          # 启动流程 + 38 个 IPC 命令
│       ├── api.rs           # homa v2 / patch / Mirror酱 / releases / 已安装版本
│       ├── installer.rs     # 下载、MSIX / Setup.exe 部署、证书、字体、快捷方式、自更新
│       ├── fs.rs            # Range 分块下载、5MB 测速
│       ├── dialogs.rs       # 原生 TaskDialog 对话框
│       ├── cli.rs           # clap 命令行
│       ├── types.rs         # 跨 IPC 数据结构
│       ├── module/{wv2,singleton}.rs
│       └── utils/{cert,font,hash,process,shell,version}.rs
├── analysis/                # 逆向记录 + 迁移记录（08、09、10）
├── original/                # 分析样本与提取产物（历史）
├── packaging/               # NuGet 打包工程（Snap.Hutao.Remastered.Deployment.Runtime）
├── scripts/build.ps1        # 一键构建
├── scripts/pack.ps1         # 一键打 NuGet 包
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
> 本仓库版本（`2.1.0`）高于当前发布版 `2.0.2`，正常不会触发；若把版本改小，运行一次后
> `target/release/hutao-installer.exe` 会被官方安装器替换，重新 `cargo build` 即可恢复。

命令行（与原始 `cli::arg::Command` 对应）：

```powershell
Snap.Hutao.Remastered.Deployment.exe install     # 安装
Snap.Hutao.Remastered.Deployment.exe update      # 更新
Snap.Hutao.Remastered.Deployment.exe --offline   # 离线模式
```

## NuGet 打包

`packaging/Snap.Hutao.Remastered.Deployment.Runtime` 与上游 `Snap.Hutao.Deployment`
仓库的 `Snap.Hutao.Remastered.Deployment.Runtime` 打包工程结构一致：把构建出来的
`Snap.Hutao.Remastered.Deployment.exe` 原样放进 NuGet 包，包 id 保持
`Snap.Hutao.Remastered.Deployment.Runtime`，供主程序以 NuGet 依赖的方式携带安装器。

```powershell
# 先构建再打包
pwsh -File scripts\pack.ps1 -Build

# 复用 dist/ 里已有的 exe（版本号自动读取 src-tauri/tauri.conf.json）
pwsh -File scripts\pack.ps1

# 手工等价步骤
Copy-Item dist\Snap.Hutao.Remastered.Deployment.exe packaging\Snap.Hutao.Remastered.Deployment.Runtime\
dotnet pack packaging\Snap.Hutao.Remastered.Deployment.Runtime\Snap.Hutao.Remastered.Deployment.Runtime.csproj -c Release
```

产物：`packaging/Snap.Hutao.Remastered.Deployment.Runtime/bin/Release/Snap.Hutao.Remastered.Deployment.Runtime.<version>.nupkg`。
包内布局与上游一致：`lib/net10.0-windows10.0.26100.0/Snap.Hutao.Remastered.Deployment.exe`。
版本号默认取 `src-tauri/tauri.conf.json` 的 `version`（当前 `2.1.0`），可用 `-Version` 覆盖。

## CI/CD

| 工作流 | 触发 | 内容 |
| --- | --- | --- |
| `.github/workflows/ci.yml` | push `main` / PR / 手动 | `npm ci` → 前端类型检查 → IPC 契约校验 → 前端构建 → `cargo test` → release 构建 → manifest 校验 → 打 NuGet 包并上传 artifact |
| `.github/workflows/publish.yml` | push `main` / 手动 | 构建并打包，通过 NuGet Trusted Publishing（OIDC 换取临时密钥）推送到 nuget.org；重复版本自动跳过 |

发布新版本时先递增 `src-tauri/tauri.conf.json` 的 `version`，NuGet 包版本会自动跟随。

## 功能对照

38 个 IPC 命令与前端调用一一对应，详见 [`analysis/02-ipc-commands.md`](analysis/02-ipc-commands.md)：

| 分组 | 命令 |
| --- | --- |
| 胡桃帐号（保留，安装流程已不调用） | `homa_request_verify_code` `homa_register` `homa_login` `homa_use_redeem_code` `homa_fetch_userinfo` `homa_fetch_cdn` |
| 通用信息 | `generic_is_oversea` `get_patch` `get_installed_version` `mirrorchyan_latest` `get_config` `need_self_update` `self_update` `get_changelog` `open_browser` `exit` |
| 对话框 | `error_dialog` `message_dialog` `confirm_dialog` `two_btn_custom_dialog` `three_btn_custom_dialog` |
| 下载部署 | `speedtest_5mb` `head_package` `check_temp_package_valid` `download_package` `extract_package` `install_package` |
| 环境依赖 | `check_vcrt` `install_vcrt` `check_trusted_certificates` `check_segoe_fluent_icons_font` `install_segoe_fluent_icons_font` `check_win32_long_path_support` |
| 进程/收尾 | `is_hutao_running` `kill_process` `remove_outdated_package` `create_desktop_lnk` `launch_and_exit` |

安装流程（与前端状态机一致）：

```
get_config → get_patch(msix)（版本/validation/镜像）→ 自更新循环（need_self_update/self_update）
→ 点击“开始”→ 选择安装包类型（MSIX / Installer）+ 下载源（官方直链 / Mirror酱 / 浏览器 / 网盘）
→ get_installed_version(kind) 判断“安装 / 更新 / 已是最新”
→ speedtest_5mb（官方直链）→ download_package(Range 分块, 事件上报进度)
→ check_vcrt / install_vcrt → [MSIX] check_trusted_certificates
→ is_hutao_running / kill_process → [MSIX] check_segoe_fluent_icons_font / install
→ check_win32_long_path_support → [MSIX] 可选 remove_outdated_package（检测旧版 Snap Hutao）
→ install_package（校验 → Add-AppxPackage / 静默运行 Setup.exe）
→ [MSIX] create_desktop_lnk → launch_and_exit（AUMID / 注册表安装目录中的 EXE）
```

## 安装包类型与下载源

点击“开始”后先选安装包类型，再选下载源：

| 安装包类型 | 部署方式 | 版本检测 | 适用场景 |
| --- | --- | --- | --- |
| MSIX | `Add-AppxPackage`（`-ForceApplicationShutdown -ForceUpdateFromAnyVersion`） | `Get-AppxPackage -Name <Identity Name>` | 默认推荐，带系统级自动更新 |
| Installer | 静默运行 Inno Setup：`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`（更新时加 `/UPDATE`） | 卸载项 `HKLM\…\Uninstall\{E8B6E2B3-…}_is1\DisplayVersion`，回退读 EXE 的 `FileVersion` | 需要传统 Program Files 安装 / 不受 MSIX 限制 |

下载源：

| 下载源 | 说明 |
| --- | --- |
| 官方直链 | `api.snaphutaorp.org/patch/hutao`（MSIX）或 `?type=installer`（Installer）返回的 `direct` 镜像，带 5 MB 测速与重新测速；下载走 16 MiB 分片 × 8 并发 |
| Mirror酱 | `GET https://mirrorchyan.com/api/resources/{res_id}/latest?os=windows&arch=amd64&user_agent=SnapHutaoRemastered&cdk=…`；下载固定**单连接**（不支持分片并发） |
| 浏览器 / 网盘 | `browser` 类型镜像（GitHub Release 页）与夸克网盘，点击后打开浏览器，不参与下载 |

> 胡桃云 CDN（账号登录 / 注册 / 兑换码）入口已移除；安装器不再需要胡桃帐号。
> 后端仍保留 `homa_*` 命令以维持原始 IPC 面，但安装流程不再调用。

Mirror酱 资源 ID：MSIX = `SnapHutaoRemastered_msix`，Installer = `SnapHutaoRemastered`
（与 `Snap.Hutao.Remastered.Deployment` 的 `--source MirrorChyan` 一致）。实现细节：

* CDK 只保存在本机 `localStorage`（`mirrorchyan.cdk`），不写日志、不带进 Sentry breadcrumb、
  错误信息也不含完整 URL。
* 未填 CDK 时接口只返回 `version_name`；此时提示用户填写 CDK 或改用官方镜像。
* 下载地址有时效：真正开始下载前会重新请求一次，并用本次响应的 `sha256` 做校验。
* **单连接下载**：`download_package` 的 `multi_thread` 参数由下载源决定，Mirror酱 传
  `false`，走 `fs::download_file`；官方直链传 `true`，走分片并发。单连接路径不设总超时，
  改为“等响应头 60 秒 + 每 120 秒必须收到数据”的空闲超时，避免 1.6 GB 慢速下载被
  30 分钟上限中断。
* 业务错误码（7001 过期、7002 错误、7003 配额、7004 不匹配、7005 封禁、8001 无资源…）
  会翻译成可读提示。

> 注：上游 `installer.iss` 的 `IsVCInstalled` 检查了 `…\VisualStudio\VC\Runtimes\AMD64`，
> 与现行 VC++ 运行库写入的 `…\VisualStudio\14.0\VC\Runtimes\x64` 不一致，因此 Setup 的
> `InitializeSetup` 仍可能弹一次“VC 运行库未安装”的确认框（`/SUPPRESSMSGBOXES` 对
> `[Code]` 的 `MsgBox` 无效）。该脚本属于主程序仓库，不在本仓库内。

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
10. **两种安装包 + Mirror酱**：新增 `get_patch(kind)`、`get_installed_version(kind)`、
    `mirrorchyan_latest(kind, cdk)`；MSIX 与 Installer 各有独立的临时文件名、版本检测与
    部署路径，互不覆盖。Installer 不预置根证书 / Segoe 字体（Setup 自己会装），
    也不创建桌面快捷方式（Setup 的 `desktopicon` 任务负责）。详见
    [`analysis/10-installer-msix-mirrorchyan.md`](analysis/10-installer-msix-mirrorchyan.md)。

## 验证

```powershell
cd src-tauri; cargo test; cd ..
python tools/verify_contract.py     # 前端 38 ↔ 后端 38
```

`analysis/06-verification.md` 记录了完整验证过程与结果；`analysis/08-snaphutaorp-migration.md`
记录了迁移的逐项对照；`analysis/10-installer-msix-mirrorchyan.md` 记录本次两种安装包与
Mirror酱 的改造。

## 许可

原项目为 MIT（DGP-Studio）。本重建同为 MIT，见 [LICENSE](LICENSE)。
仓库不包含 Snap Hutao 的 MSIX 安装包、Microsoft 字体文件等第三方专有二进制；
`src-tauri/assets/*.cer` 是公开发布的根证书。

## Sentry

崩溃与错误上报到 `snap-hutao-installer` 项目（`snaphutaoremasteringproject` 组织），
与 Remastered 主程序的 `snap-hutao-remastered` 项目相互独立。

| 环境变量 | 作用 |
| --- | --- |
| `SENTRY_DSN` | 覆盖内置 DSN，便于本地调试或自建部署 |
| `SENTRY_ENVIRONMENT` | 事件环境标签，release 构建默认 `production`，debug 构建默认 `development` |
| `SENTRY_RELEASE` | 构建期写入的 release 名称，未设置时回退为 `hutao-installer@<版本>` |

release 构建保留行号信息（`[profile.release] debug = 1`），符号在同目录的
`hutao_installer.pdb`。`ci.yml` 与 `publish.yml` 在构建后用组织 secret
`SENTRY_API_TOKEN` 执行 `sentry-cli debug-files upload --include-sources`，
保证线上堆栈能解析出函数名、行号与源码上下文。

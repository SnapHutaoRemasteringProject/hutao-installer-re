# 双安装包（MSIX / Installer）与 Mirror酱 接入

参考实现：`D:\SnapHutaoRemasteringProject\Snap.Hutao.Deployment\src\Snap.Hutao.Remastered.Deployment`
（`Invocation.cs` / `ApiService.cs` / `VersionHelper.cs`）。原始 Tauri 安装器只支持
MSIX 一种形态；本次改造把安装包类型做成用户可选项，并把 Mirror酱 作为除官方直链
之外的下载源。

## 1. 行为变化一览

| 场景 | 改造前 | 改造后 |
| --- | --- | --- |
| 点击「开始」 | 有 CDN 权限直接下载；否则进镜像列表 / 登录 | 进入「选择安装包类型 + 下载源」界面 |
| 安装包类型 | 仅 MSIX | MSIX / Installer（Inno Setup EXE） |
| 下载源 | 官方 `mirrors`（direct / browser） | 官方直链、**Mirror酱**（单连接）、浏览器 / 夸克网盘（胡桃云 CDN 入口已移除） |
| 版本检测 | `Get-AppxPackage` | 按所选类型分别检测（Appx / Inno 卸载项） |
| 已是最新 | 启动时直接进入 `mode 6` | 选定类型 + 下载源后再判断，仍进 `mode 6` |
| 更新日志 | 启动时对比 MSIX 版本 | 启动时对比当前已安装类型的版本，展示「旧 -> 新」 |

离线构建（`--offline` + `offline` feature）内嵌的仍是 MSIX，走「直接安装」分支，
不显示选择界面（见 `start()`）。

## 2. 后端

### 2.1 `types.rs`

```rust
pub enum InstallKind { Msix, Installer }   // serde: "msix" / "installer"

impl InstallKind {
    fn query() -> &'static str             // "" / "?type=installer"
    fn file_name() -> &'static str         // 临时目录文件名
    fn mirror_chyan_res_id() -> &'static str
    fn as_str() / fn is_msix()
}

pub struct MirrorChyanLatest {
    res_id, version, url?, sha256?, filesize?, release_note?
}

pub struct Config { …, installed_kind: Option<InstallKind> }
```

`InstallKind` 直接作为 Tauri 命令参数 / 返回值，前端传 `"msix"` / `"installer"`。

### 2.2 `api.rs`

| 函数 | 作用 |
| --- | --- |
| `fetch_patch(kind)` | `/patch/hutao` 或 `/patch/hutao?type=installer`，兼容 `validation` 字段与镜像类型大小写 |
| `get_patch(kind)` | 前端命令入口（原来的 `generic_get_patch` 只支持 MSIX，已删除） |
| `mirror_chyan_latest(kind, cdk)` | Mirror酱 `GET /api/resources/{rid}/latest` |
| `installed_version(kind)` | MSIX → `Get-AppxPackage`；Installer → 卸载项 `DisplayVersion`，回退 EXE `FileVersion` |
| `installed_installer_version()` | 读 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{E8B6E2B3-…}_is1`（含 WOW6432Node 回退） |
| `installer_install_location()` | 卸载项 `InstallLocation`（启动 Installer 版用） |
| `build_config()` | 一次读取两种安装包，`installed_kind` 取 MSIX 优先 |

**Mirror酱 请求**（与官方文档一致）：

```
GET https://mirrorchyan.com/api/resources/{res_id}/latest
    ?os=windows&arch=amd64&channel=stable&user_agent=SnapHutaoRemastered[&cdk=…]
```

* RID：MSIX = `SnapHutaoRemastered_msix`，Installer = `SnapHutaoRemastered`。
* 不带 `current_version`：EXE / APK 安装包按完整包分发（官方文档要求留空）。
* 未填 CDK 时 `code = 0` 但没有 `url`，前端提示「填写有效的 CDK，或改用官方镜像」。
* 业务码翻译：7001 过期、7002 错误、7003 配额、7004 不匹配、7005 封禁、
  8001 无资源、8002–8004 参数错误、8009 测试 CDK、其余回退原始 `msg`。
* **CDK 不进日志**：breadcrumb 只记录 RID；请求错误用 `reqwest::Error::without_url()`
  去掉带 `cdk` 的完整 URL；下载 breadcrumb 只记录域名（Mirror酱 的下载地址有时效签名）。

### 2.3 `installer.rs` / `fs.rs`

| 项 | MSIX | Installer |
| --- | --- | --- |
| 临时文件 | `%TEMP%\Snap.Hutao.Remastered.msix` | `%TEMP%\Snap.Hutao.Remastered-Setup.exe` |
| 文件头校验 | `PK\x03\x04` / `PK\x05\x06` | `MZ` |
| 部署 | `Add-AppxPackage … -ForceApplicationShutdown -ForceUpdateFromAnyVersion`，失败引导「开发人员模式」 | `Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`，更新时加 `/UPDATE`，取消快捷方式时加 `/MERGETASKS=!desktopicon`；等待退出，`0` / `3010` 视为成功 |
| 根证书 | 预置 CA / Root CA | 跳过（Setup 自己处理代码签名证书） |
| Segoe Fluent Icons | 检查 / 安装 | 跳过（Setup 自带） |
| 桌面快捷方式 | 创建指向 AUMID 的 `.lnk` | 跳过（Setup 的 `desktopicon` 任务） |
| 旧版 Snap Hutao 迁移 | `remove_outdated_package` | 跳过 |
| 启动 | `explorer shell:AppsFolder\…!App` | `explorer "…\Snap.Hutao.Remastered.exe"`（走注册表 `InstallLocation`） |
| 进度 | 0 → 100 | 0 → 5（哈希校验后）→ 100（Setup 退出后） |

`check_temp_package_valid(sha256, kind)` 现在会先检查文件头，损坏的缓存（例如上次
下载到的 HTML 错误页）不会再被当成有效安装包。

## 3. 前端

`App.vue` 的状态机新增 `mode 3`（选择安装包类型 / 下载源），并引入安装计划：

```ts
interface InstallPlan {
  kind: 'msix' | 'installer'
  source: 'direct' | 'mirrorchyan' | 'offline'
  url: string
  version: string
  sha256: string
  isUpdate: boolean
}
```

流程：

```
开始 → (离线包? 直接安装 : 选择界面)
选择界面 ── 切换类型 → get_patch(kind) + 测速(官方直链) + 已安装版本
        ── 选择源 → 官方直链 / Mirror酱（输入 CDK）/ 浏览器
        ── 安装 → 版本不高于已安装 → mode 6（可重新安装）
                否则 → install(plan)
install: 下载前按 source 解析 URL（Mirror酱 重新取有时效的地址）
       → download_package(..., multiThread = source === 'direct')
       → 环境准备（VC 运行库；MSIX 额外根证书 / 字体 / 迁移）
       → install_package(kind, sha256, offline, isUpdate, createShortcut)
       → 完成（MSIX 才创建桌面快捷方式）
```

要点：

* 下载源列表由 patch 的 `mirrors` 动态生成：`direct` 参与 5 MB 测速并按速度降序，
  `browser` 排在最后、点击后只打开浏览器；Mirror酱 固定项；夸克网盘按 `oversea` 追加。
  胡桃云 CDN 行、登录 / 注册界面、`homa_*` 前端调用均已移除（后端命令保留）。
* **Mirror酱 单连接下载**：`download_package` 新增 `multi_thread` 参数；官方直链为 `true`
  （16 MiB × 8 分片），Mirror酱 为 `false`（`fs::download_file`）。Mirror酱 的接口按
  单线程设计，分片并发容易被限速或拒绝，这也与 `Snap.Hutao.Remastered.Deployment`
  的 “Mirror酱 single-threaded” 一致。单连接路径不再使用 30 分钟总超时（1.6 GB 慢速
  下载会超时），改为“等响应头 60 秒 + 每 120 秒必须收到数据”的空闲超时。
* **测速不再阻塞界面**：`loadKind()` 只等补丁请求，测速用 `void speedTestSources()`
  在后台跑；`fs::speedtest` 有 8 秒总预算（超时用已下载字节做下限估算），前端再用
  12 秒 `withTimeout` 兜底，接口卡住时行内会变成 `timeout`。这样 R2 慢或连不上时，
  “安装 / 更新”按钮仍然可点（之前要等所有测速结束，表现为一直卡在“测速中”）。
* CDK 存入 `localStorage["mirrorchyan.cdk"]`；选择 Mirror酱 时展开掩码输入框与
  「获取 CDK」链接（`https://mirrorchyan.com/zh/projects?rid=<RID>`）。
* 已安装版本按类型分别展示（`未安装` / `已安装 2.0.2`），按钮文案随
  「可更新」变为「更新」。
* `reinstall()` 回到选择界面并刷新版本，而不是回到开始页。
* 启动时不再因为「MSIX 已是最新」直接锁死界面 —— 用户仍可选 Installer 版。

## 4. 已知限制 / 上游问题

1. **Inno 的 VC 检查路径过时**：`installer.iss` 的 `IsVCInstalled` 查
   `SOFTWARE\Microsoft\VisualStudio\VC\Runtimes\AMD64`，而现行 VC++ 运行库写的是
   `…\VisualStudio\14.0\VC\Runtimes\x64`。因此 `InitializeSetup` 的 `MsgBox` 仍可能
   弹一次确认框；`/SUPPRESSMSGBOXES` 对 `[Code]` 的 `MsgBox` 无效（官方文档明确列出
   5 类不可抑制的消息框）。脚本属于主程序仓库，未在本仓库修改。
2. **`/UPDATE`**：`installer.iss` 未解析该参数，Inno 会忽略未知参数；保留它是为了与
   `Snap.Hutao.Remastered.Deployment` 的 update 模式保持一致。
3. **两种版本可共存**：MSIX 与 Installer 的安装机制互不影响，选择界面会分别展示
   已安装版本，但不会自动卸载另一种；用户自行决定。
4. **胡桃云 CDN 已移除**：下载源列表、登录 / 注册界面以及 `install()` 的 CDN 分支全部删除；
   后端 `homa_*` / `homa_fetch_cdn` 仍保留（原始 IPC 面），但安装流程不再调用。
5. **Mirror酱 增量更新不适用**：EXE / MSIX 都按完整包分发（官方文档），不处理
   `changes.json`。

## 5. 验证

```powershell
npm run typecheck                  # vue-tsc 通过
npm run build                      # rsbuild 通过
cd src-tauri; cargo test           # 13 个测试全过（MZ 魔数 + 2 个测速超时 + 单连接卡死）
cargo check                        # 无警告
python tools/verify_contract.py    # 前端 38 ↔ 后端 38
```

真实网络核对：

* `https://api.snaphutaorp.org/patch/hutao` → `2.0.2.0` + `R2` direct + `Github` browser；
* `https://api.snaphutaorp.org/patch/hutao?type=installer` → `2.0.2.0` + `Setup.exe`；
* `https://mirrorchyan.com/api/resources/SnapHutaoRemastered(_msix)/latest?os=windows&arch=amd64`
  → `code 0`、`version_name 2.0.2`（无 CDK 时不返回 `url`）。

### 界面冒烟测试（Edge headless + mock `__TAURI__`）

把 `dist` 的 `index.html` 复制成 harness，注入 mock 的 `window.__TAURI__`（记录每次
`invoke`），再用 `msedge --headless=new --virtual-time-budget=40000 --dump-dom` 驱动：

| 场景 | 步骤 | 结果 |
| --- | --- | --- |
| A：MSIX + 官方直链 | 开始 → 选 MSIX（已安装 2.0.1.0）→ 保留默认 R2 → 点「更新」 | `download_package(multiThread=true)` → 根证书 / 字体 / 迁移检查 → `install_package(kind=msix, isUpdate=true)` → 「更新完成」，无 JS 错误 |
| B：Installer + Mirror酱 | 开始 → 切到 Installer（未安装，按钮变「安装」）→ 选 Mirror酱 → 填 CDK → 安装 | `get_patch(installer)` → 重新测速 → `mirrorchyan_latest(installer, cdk)`（开始下载前再取一次地址）→ `download_package(multiThread=false)` → 跳过证书 / 字体 → `install_package(kind=installer, isUpdate=false)` → 「安装完成」，无 JS 错误 |

两次运行均验证了下拉源列表内容（`R2` + 速度、`Mirror酱`、`Github` 浏览器、`夸克网盘`，
**没有** `胡桃云 CDN` 行）、类型切换后的重新拉取与「安装 / 更新」文案，以及 CDK 输入框的出现。
下载调用分别带 `multiThread=true`（官方 R2）与 `multiThread=false`（Mirror酱）。

另外专门跑了一个“R2 测速永不返回”的场景：源列表立即出现（`R2 测速中`）、
「安装」按钮保持可点，直接安装可走到「更新完成」；12 秒兜底超时后该行变为 `timeout`。
这正是之前“一直卡在测速中”问题的回归验证。

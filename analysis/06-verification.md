# 验证记录

## 1. 二进制层面

| 检查 | 结果 |
| --- | --- |
| PE 结构 / 节表 | 7,558,656 B，`.text/.rdata/.data/.pdata/.taubndl/.fptable/.rsrc/.reloc` |
| Rust 版本线索 | `hutao_installer.pdb`、`nightly-x86_64-pc-windows-msvc` 工具链路径 |
| 命令名字符串池 | `0x563180`，29 个命令名 + `Main window created` |
| 资源表 | `.rsrc`：13×`RT_ICON`、1×`RT_GROUP_ICON`、1×`RT_VERSION`、1×`RT_MANIFEST` |
| 清单 | `requestedExecutionLevel level="requireAdministrator"`（已复刻到 `src-tauri/app.manifest`） |
| 前端资源表 | 文件偏移 `0x555038`，7 项 32 字节描述符，brotli 数据 |
| 依赖 | 108 个 crate 路径还原（tauri 2.8.5 / reqwest / sentry / rfd / windows …） |

## 2. 资源提取（可复现）

```powershell
# 前端（7 个文件，解压后 1.78 MB）
node tools/extract_assets.cjs --exe original/Snap.Hutao.Deployment.exe --out original/dist

# 图标（13 种尺寸，102,361 B）
python tools/extract_icon.py --exe original/Snap.Hutao.Deployment.exe --out src-tauri/icons
```

| 资源 | 压缩后 | 解压后 |
| --- | --- | --- |
| `/index.html` | 181 | 377 |
| `/static/js/vendor.ceb4a55e.js` | 183,101 | 643,364 |
| `/static/js/index.bfb310d8.js` | 12,365 | 52,216 |
| `/static/css/index.ffb17964.css` | 4,573 | 29,878 |
| `/hutao.png` | 1,039,462 | 1,039,457 |
| `/static/js/…LICENSE.txt` | 335 | 1,226 |

## 3. 前端

| 检查 | 结果 |
| --- | --- |
| `npx vue-tsc --noEmit` | 通过 |
| `npm run build` | 通过（`dist/` 结构：`static/js/{vendor,index}.<hash>.js` + `static/css/index.<hash>.css`） |
| i18n 三套词条 | 与 bundle 中 `JSON.parse('…')` **逐键逐值相同**（87 条 × 3） |
| CSS | 与 `index.ffb17964.css` **逐字节相同**（29,878 B，含 `data-v-a7f2caca`） |
| 与原始 bundle 的 DOM 差分 | jsdom 中挂载同一份 `window.__TAURI__` mock，用相同脚本驱动：开始/安装/完成、登录无 CDN、注册、可更新、已是最新、自更新失败、补丁请求失败、离线模式 —— `document.body.innerHTML` **全部一致**；下载中/部署进度等中间态亦一致 |
| RSA | 两边均为 344 字符 base64（256 B OAEP 密文） |
| 命令序列 | 各场景下 `invoke` 调用序列一致 |

## 4. 后端

| 检查 | 结果 |
| --- | --- |
| `cargo check` | 无警告 |
| `cargo build --release --features custom-protocol` | 通过（LTO + strip） |
| `cargo test` | 4 个单元测试通过（版本解析/比较、MD5、SHA-256） |
| IPC 契约 | `python tools/verify_contract.py` → 前端 36 ↔ 后端 36，**无缺失**，参数名全部一致 |
| 权限清单 | release 产物内含 `requireAdministrator`，无 `asInvoker` |
| 事件协议 | `download_package` / `install_vcrt` → `[current,total]`；`install_package` → 百分比数字；事件名 = 前端 uuid |

## 5. 产物对比与自我往返验证

| 指标 | 原始 | 重建 |
| --- | --- | --- |
| exe 大小 | 7,558,656 B | 7,107,072 B（迁移域名/包身份后） |
| 内嵌资源数 | 7（含 `.gitkeep`） | 6 |
| 前端资源总解压体积 | 1,782,745 B | 1,782,987 B |
| 权限清单 | `requireAdministrator` | `requireAdministrator` |
| 资源表结构 | 32 字节描述符 + brotli | 相同（`tools/extract_assets.cjs` 可自动定位，偏移 `0x55ff80`） |

把重建产物当作输入再跑一次提取脚本，得到的 6 个前端文件与 `dist/` 一一对应
（`index.html` 相差 3 字节：Tauri 在嵌入时用 HTML 序列化器重写了自闭合标签与空属性，
原始程序的嵌入产物同样如此，例如 `defer` → `defer=""`）。

**关键构建约束**：`custom-protocol` feature 未启用时，`tauri` 的 build script 会设置
`cargo:dev=true`，`tauri-codegen` 走 `dev && dev_url.is_some()` 分支 → 内嵌资源为空，
运行时只认 `devUrl`。此时窗口仍是空白/加载失败，而且**不会报错**，非常隐蔽。
本仓库的 `scripts/build.ps1` 与 README 均强制带上该 feature。

## 6. 运行时冒烟测试的限制

在**本会话的沙箱环境**中，GUI 无法启动：Tauri 创建 WebView2 窗口时报
`Failed to setup app: 拒绝访问 (os error 5)`。这是环境限制，不是代码缺陷：

1. 用**最小 Tauri 工程**（仅 `tauri` + 空窗口）做对照，报同样的错误；
2. 用一个 20 行的 Rust 程序验证：子进程对 `%LOCALAPPDATA%\Temp` 的
   `create_dir_all` / `write` 均返回 `PermissionDenied`，而工作区目录可写 ——
   WebView2 需要写 `%LOCALAPPDATA%\<identifier>`，因此失败；
3. 原始二进制之所以能运行，是因为它带 `requireAdministrator`，UAC 提升后的进程
   脱离了该沙箱 Job。

因此本仓库的 release 产物（同样 `requireAdministrator`）在正常桌面环境启动即可，
与原始程序一致；本会话只做到“编译 + 单元测试 + 契约校验 + 前端差分”这一层。

## 7. 复现全部验证

```powershell
npm install
npm run build
cd src-tauri
cargo test
cargo build --release --features custom-protocol
cd ..
python tools/verify_contract.py
```



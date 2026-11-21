> 说明：本文记录的是原始 DGP-Studio 二进制（2.5.11）的分析结果。当前仓库已把域名与包身份迁移到 snaphutaorp.org / Snap Hutao Remastered，逐项对照见 [08-snaphutaorp-migration.md](08-snaphutaorp-migration.md)。

# 二进制总览

## 样本

| 项 | 值 |
| --- | --- |
| 文件名 | `Snap.Hutao.Deployment.exe`（NuGet 包 `snap.hutao.deployment.runtime` 2.5.11 内） |
| 大小 | 7,558,656 字节 |
| MD5 | `7d109f1fe5bc221f571a4e76ad05b4e7` |
| SHA-256 | `009268b92dc2a41c05d8d2a5d13fbf70b5d36cfa88dc43609fe289c85adb7b17` |
| 架构 | x86-64（PE32+，imagebase 0x140000000，image size 0x73d000） |
| 语言 | Rust（MSVC），panic 策略 abort，`hutao_installer.pdb` |
| 版本资源 | FileDescription `hutao-installer`，FileVersion `2.5.11-r268.344e4c6+2509162150` |
| 签名 | GlobalSign Code Signing（安装器会自检 Root R45 证书） |

## 节表

```
.text      vaddr=0x1000   vsize=0x422630
.rdata     vaddr=0x424000 vsize=0x2d5fc6
.data      vaddr=0x6fa000 vsize=0x4910
.pdata     vaddr=0x6ff000 vsize=0x17c28
.taubndl   vaddr=0x717000 vsize=0x10      ← 自定义节（Tauri bundle 标记）
.fptable   vaddr=0x718000 vsize=0x100     ← 自定义节（函数指针表）
.rsrc      vaddr=0x719000 vsize=0x19840   ← 图标资源（13 个 RT_ICON）
.reloc     vaddr=0x733000 vsize=0x96c8
```

`.taubndl` 内容为 `16 87 6c 40 01 00 00 00 03 00 00 00`（即 `0x1406c8716` + `3`），
`.fptable` 在样本中全 0，二者不参与运行逻辑，仅作标记。

## 入口与运行时

- `TlsCallback_0 @ 0x36a16d`、`start @ 0x3f8ae0`（Rust `lang_start`）。
- 使用 `tokio` 多线程运行时（`unable to create thread with 8MiB stack`）。
- 崩溃/panic 上报：`sentry 0.42.0`（`sentry-panic` / `sentry-backtrace` / `sentry-debug-images`）。
- WebView 宿主：`tauri 2.8.5` + `tauri-runtime-wry 2.8.1` + `wry 0.53.3` + `tao 0.34.3`。

## 依赖（由二进制内 Cargo 路径还原）

```
tauri 2.8.5, tauri-utils 2.7.0, tao 0.34.3, wry 0.53.3, webview2-com 0.38.0
reqwest 0.12.23 (hyper 1.7, h2 0.4.12, native-tls/schannel)
tokio 1.47.1, futures-*, serde 1.0.225, serde_json 1.0.145
sentry 0.42.0, anyhow 1.0.99, clap 4.5.47, semver 1.0.27
brotli-decompressor 5.0.0, flate2 1.1.2, infer 0.19.0, regex 1.11.2
chksum-core/-sha2-256/-hash-md5, cfb 0.7.3（`lnk` 生成快捷方式）
os_info 3.12.0, ttf-parser 0.25.1, uuid 1.18.1, webbrowser 1.0.5
rfd 0.15.4（原生 TaskDialog）, winsafe 0.0.25
windows 0.61/0.62, winreg 0.52/0.55, windows-registry 0.5.3
```

## 从二进制中恢复的 `tauri.conf.json` 关键字段

`0x4276a0` 起是一段连续的配置字符串池：

```
productName      = "hutao-installer"
version          = "2.5.11"
identifier       = "hutao.installer"
devUrl           = "http://localhost:1420"
frontendDist     = "../dist"
icon             = "icons/icon.ico"
csp.default-src  = "'self' customprotocol: asset:"
csp.connect-src  = "ipc: http://ipc.localhost"
csp.script-src   = "'self' 'unsafe-eval' 'unsafe-inline'"
csp.img-src      = "'self' asset: http://asset.localhost blob: data:"
csp.style-src    = "'unsafe-inline' 'self'"
```

窗口标题在配置中为默认值，运行时由前端 `getCurrentWindow().setTitle("Snap Hutao Deployment")`
改写；窗口尺寸无法从结构体常量中直接读出，按截图与 CSS 布局推算为 840×500。

## 应用内固定常量

| 常量 | 值 |
| --- | --- |
| MSIX 包名 | `60568DGPStudio.SnapHutao` |
| 包族名 | `60568DGPStudio.SnapHutao_wbnnev551gwxy` |
| 包全名 | `60568DGPStudio.SnapHutao_ebfp3nyc27j86` |
| AUMID | `shell:AppsFolder\60568DGPStudio.SnapHutao_wbnnev551gwxy!App` |
| 单实例互斥体 | `HUTAO-INSTALLER-SINGLETON` |
| 内部参数 | `-sic` / `-siw` / `-sim` |
| 桌面快捷方式 | `%USERPROFILE%\Desktop\Snap Hutao.lnk` |
| 安装包临时文件 | `%TEMP%\Snap.Hutao.msix` |
| 字体 | `SegoeIcons.ttf` → `C:\Windows\Fonts` |
| 长路径注册表 | `HKLM\SYSTEM\CurrentControlSet\Control\FileSystem!LongPathsEnabled` |
| VC++ 检查 | `HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64!Installed` |
| Sentry DSN | `https://59ff148bff0f509baf01516d1f075d11@sentry.snapgenshin.com/10` |

> 说明：本文记录的是原始 DGP-Studio 二进制（2.5.11）的分析结果。当前仓库已把域名与包身份迁移到 snaphutaorp.org / Snap Hutao Remastered，逐项对照见 [08-snaphutaorp-migration.md](08-snaphutaorp-migration.md)。

# 内嵌资源布局与提取

## 1. 前端资源表（.rdata）

`tauri-codegen` 在编译期把 `dist/` 写入 `.rdata`：一个 32 字节描述符数组 + 若干 brotli 流。
数组位于文件偏移 **0x555038**（RVA `0x556438`），每项结构：

```c
struct Asset {
    const char *path_ptr;   // 指向 .rdata 中的路径字符串
    size_t      path_len;
    const uint8_t *data;    // brotli 流（PNG 为未压缩 metablock）
    size_t      data_len;
};
```

| # | 路径 | 压缩后 | 解压后 |
| --- | --- | --- | --- |
| 1 | `/static/js/vendor.ceb4a55e.js.LICENSE.txt` | 335 | 1,226 |
| 2 | `/index.html` | 181 | 377 |
| 3 | `/static/js/index.bfb310d8.js` | 12,365 | 52,216 |
| 4 | `/static/js/vendor.ceb4a55e.js` | 183,101 | 643,364 |
| 5 | `/static/css/index.ffb17964.css` | 4,573 | 29,878 |
| 6 | `/.gitkeep` | 1 | 0 |
| 7 | `/hutao.png` | 1,039,462 | 1,039,457（原始 PNG，brotli 以 stored block 存放） |

提取脚本：`tools/extract_assets.js`（Node 18+，`zlib.brotliDecompressSync`）。
产物即 `original/dist/`，已与前端重建产物对照。

## 2. 图标资源（.rsrc）

`.rsrc` 位于 RVA `0x719000`，含 1 个 `RT_GROUP_ICON`（13 个成员）与 13 个 `RT_ICON`：

```
16x16 4bpp / 32x32 4bpp
16x16 8bpp / 32x32 8bpp / 48x48 8bpp
16x16 32bpp / 20x20 / 24x24 / 32x32 / 40x40 / 48x48 / 64x64 / 256x256
```

提取脚本：`tools/extract_icon.py`，重建出标准 `.ico`（102,361 字节），
已放入 `src-tauri/icons/icon.ico`。

## 3. 内嵌字体

`src\utils\font.rs` 的字符串区之后（文件偏移 `0x56559a` 起）紧跟一段 `SegoeIcons.ttf`
（TrueType，`00010000` 开头），供 `install_segoe_fluent_icons_font` 写盘使用。
原始代码用 `ttf-parser 0.25` 校验字体（`Failed to parse font file: `）。

因 Microsoft 字体许可限制，本仓库不分发该字体；提取脚本
`tools/extract_embedded.py --font` 可从原始 exe 中还原。

## 4. 离线安装包

离线版（CI 的 `only-offline` 构建）会把 `Snap.Hutao.msix` 用 brotli 压缩后内嵌，
运行时由 `extract_package` 解压到 `%TEMP%\Snap.Hutao.msix`。
证据：`Extracting package`、`Failed to decompress offline package: `、
`Failed to write installer: `，以及依赖 `brotli-decompressor`。

在线版（本样本 `HutaoInstaller-online/...`）不含该数据；因此重建版默认 `offline`
feature 关闭，`extract_package` 返回明确错误（与在线版行为一致）。

## 5. 其他固定数据

| 数据 | 位置/说明 |
| --- | --- |
| Sentry DSN | 字符串池，`https://59ff...@sentry.snapgenshin.com/10` |
| 前端 RSA 公钥 | 前端 bundle 内（2048-bit SubjectPublicKeyInfo） |
| CSP / 配置常量 | 字符串池 `0x4276a0` 起 |
| 自定义节 `.taubndl` | 16 字节标记：`0x1406c8716` + `3` |
| 自定义节 `.fptable` | 全 0，未使用 |

# 内嵌资源说明

原始 DGP-Studio 安装器在 `.rdata` 中内嵌了前端资源、离线安装包与字体；
本仓库迁移到 **snaphutaorp.org / Snap Hutao Remastered** 生态后，`assets/` 的用途如下。

| 文件 | 来源 | 是否入库 |
| --- | --- | --- |
| `SnapHutaoRemasteringProjectCA.cer` | 取自 `Snap.Hutao.Deployment` 源码仓库 | ✅ 是（公开证书，随安装器内嵌） |
| `SnapHutaoRemasteringProjectRootCA.cer` | 同上 | ✅ 是 |
| `Snap.Hutao.Remastered.msix.br` | 离线渠道构建产物（brotli 压缩） | ❌ 否（体积大，按需生成） |
| `SegoeIcons.ttf` | Microsoft Segoe Fluent Icons 字体 | ❌ 否（字体许可） |

## 证书

`src/utils/cert.rs` 直接 `include_bytes!` 这两张证书，并通过 Crypt32
（`CertOpenStore` / `CertAddCertificateContextToStore`）检查、导入
`LocalMachine\Root`，按“证书编码完全相同”判断是否已安装：

- `SnapHutaoRemasteringProject`（CA）
- `SnapHutaoRemasteringProject Root CA`

缺失时提示用户并导入，与 Remastered 部署器的 `CertificateService` 行为一致。

## 启用离线构建

```powershell
python tools/extract_embedded.py --exe <离线版安装器> --font   # 提取字体
node   tools/extract_embedded.cjs  --exe <离线版安装器> --out src-tauri/assets  # 提取 msix
cargo build --release --features "custom-protocol offline"
```

`src-tauri/.gitignore` 已忽略上述两个二进制。

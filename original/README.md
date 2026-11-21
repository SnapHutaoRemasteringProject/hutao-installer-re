# original/

逆向分析的目标样本与从其中提取的产物，**不参与构建**：

| 文件 | 说明 |
| --- | --- |
| `Snap.Hutao.Deployment.exe` | 分析对象（`hutao-installer` 2.5.11，MIT 项目 DGP-Studio/hutao-installer 的发布产物） |
| `dist/` | 用 `tools/extract_assets.cjs` 从 `.rdata` 解出的原始前端构建产物（brotli） |

`dist/index.html`、`dist/static/**`、`dist/hutao.png` 可用于与 `npm run build` 的结果对比。
`extract_icon.py` 可复现 `src-tauri/icons/icon.ico`。

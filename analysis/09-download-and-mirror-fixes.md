# 下载 / 镜像选择问题的定位与修复

用户实测报错：**「部署包失败，请重试 / Installer hash mismatch」**。

## 定位过程

1. 检查 `%TEMP%\Snap.Hutao.Remastered.msix`：只有 **165,047 B**，文件头是
   `<!DOCTYPE html>` —— 实际下载到了 GitHub 的 **release 页面**，不是安装包。
2. 核对远端数据：
   - `/patch/hutao` 返回 `validation = 5c58ebf8…af06`；
   - GitHub release 资产 `Snap.Hutao.Remastered-2.0.2.0.msix` 的 digest 正是
     `sha256:5c58ebf8…af06`，大小 **1,785,874,425 B**。
   - 结论：`validation` 确实是 MSIX 的 SHA-256，哈希校验没有写错；是**下载源选错了**。

## 根因 1：Browser 镜像被当成下载源（前端）

`/patch/hutao` 的 `mirrors` 顺序是：

```json
[ { "url": "https://github.com/.../releases/tag/2.0.2", "mirror_type": "Browser" },
  { "url": "https://package.snaphutaorp.org/Snap.Hutao.Remastered-2.0.2.0.msix", "mirror_type": "Direct" } ]
```

原版 UI 的排序只按测速结果：`(b.speed ?? -1) - (a.speed ?? -1)`。
当所有 direct 镜像测速都返回 `-1`（本机到 R2 单连接只有 ≈0.15 MB/s，5 MB 测速常超时），
Browser 镜像的 `speed` 是 `undefined → -1`，与 direct 打平；稳定排序保持原顺序，
于是 `selectedMirror = mirrors[0]` 变成 **GitHub 发布页**。
按钮在 browser 类型时会变成「跳转到浏览器」，但自动开始流程（`start()` → 下载）没有这层判断，
直接把网页当成 msix 下载了。

**修复**（`src/App.vue`）：

- 新增 `compareMirrors`：`direct` 永远排在 `browser` 之前，再按速度降序；
- 下载 URL 选择：CDN → 选中的 direct 镜像 → 第一个 direct 镜像 → 否则报
  「未获取到可用的镜像源」；browser 镜像永不用于下载。

## 根因 2：分片下载器不适合 1.6 GB 文件（后端）

原实现是 **4 个分片**（每个 ≈446 MB）串行下载，且客户端设置了 **60 秒总超时**；
在 0.15–0.6 MB/s 的网络下每个分片必然超时并重试，最终失败。
另外下载完成后没有校验「这到底是不是安装包」。

**修复**（`src-tauri/src/fs.rs` / `installer.rs`）：

| 项 | 旧 | 新 |
| --- | --- | --- |
| 分片大小 | `total / 4` | **16 MiB**（与 `HttpShardCopyWorker` 一致） |
| 并发 | 1（串行） | **8**（`Semaphore` 限制） |
| 超时 | 总超时 60 s | 仅连接超时 15 s，总超时 30 min |
| 重试 | 每片 3 次，无退避 | 每片 3 次 + 300 ms×n 退避 |
| Range 支持 | 假定支持 | 先 `Range: bytes=0-0` 探测，非 206 自动退回单流下载 |
| 完整性 | 只 `set_len` | 校验实际文件长度 == `Content-Length` |
| 内容校验 | 无 | 下载后检查 ZIP 魔数（`PK\x03\x04`），否则删除并报错 |
| 网页镜像 | 无检查 | `github.com/.../releases` 直接拒绝，提示换 Direct 镜像 |
| 缓存文件 | 直接哈希 | 先验魔数，损坏则删除要求重新下载 |

## 验证

新单元测试 `fs::tests::chunked_download_reassembles_shards`：
起一个本地 Range HTTP 服务，提供 56 MB（3.5 个分片）非零模式数据，
用生产代码 `download_chunked` 下载后逐字节比对 —— 通过。
另有 `package_magic_detection` 覆盖 ZIP/HTML 判定。

实测带宽（同一 R2 链接）：

| 并发 | 吞吐 |
| --- | --- |
| 1 | 0.15 MB/s |
| 4 | 0.64 MB/s |

1.66 GB 在 8 并发下预计 25–40 分钟，UI 会显示实时速度，并提供「下载很慢？试试离线包」入口。

## 复现检查

```powershell
cd src-tauri; cargo test          # 6 个测试，含分片下载
python tools/verify_contract.py   # 36↔36
```

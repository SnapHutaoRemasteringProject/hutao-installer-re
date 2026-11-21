# 迁移到 snaphutaorp.org / Snap Hutao Remastered 生态

原重建目标是 DGP-Studio 的 `hutao-installer`（2.5.11），其域名（snapgenshin.com / qhy04.com）
与 MSIX 包身份均已停用。本仓库现在全部改用 **SnapHutaoRemasteringProject** 生态的常量。

依据（本地源码，逐条可查）：

- `D:\Snap.Hutao.Remastered-aot`（`git remote` = `https://github.com/SnapHutaoRemasteringProject/Snap.Hutao.Remastered`）
  - `…\Web\ServerDomainService.cs` —— 主/备域名
  - `…\Web\Endpoint\Hutao\*.cs` —— API 路径（v2 Passport）
  - `…\Web\Hutao\HutaoPassportClient.cs` —— RSA 公钥、加密方式、请求体
  - `…\Web\Response\Response.cs` —— `{retcode,message,data}`
  - `…\Service\Update\UpdateService.cs` —— `package.snaphutaorp.org`、渠道、包名
  - `…\Package.appxmanifest` —— Identity Name / Publisher / Application Id
  - `…\Core\Logging\LoggerFactoryExtension.cs` —— Sentry DSN
  - `…\Core\HutaoRuntime.cs` —— 设备指纹算法
- `D:\SnapHutaoRemasteringProject\Snap.Hutao.Deployment\src\Snap.Hutao.Remastered.Deployment`
  - `ApiService.cs` —— `/patch/hutao`、`?type=installer`、`{retcode,code,data}`、`mirror_type=Direct`
  - `CertificateService.cs` —— 两张根证书的 Subject 与安装方式
  - `Invocation.cs` —— 卸载注册表键、`shell:AppsFolder\{FamilyName}!App`、显示名
  - 同目录两张 `.cer`（已复制到 `src-tauri/assets/`）

## 域名与接口

| 用途 | 旧（DGP-Studio） | 新（snaphutaorp.org） |
| --- | --- | --- |
| 胡桃帐号 | `https://homa.snapgenshin.com` | `https://homa.snaphutaorp.org`（备 `homa.hutaorp.org`） |
| 分发 API | `https://api.snapgenshin.com` | `https://api.snaphutaorp.org`（备 `api.hutaorp.org`） |
| 安装包托管 | –（Hutao Cloud CDN） | `https://package.snaphutaorp.org`（渠道 `Publish`） |
| 更新日志 | `https://api.qhy04.com/hutaocdn/changelog` | GitHub Releases API（旧接口已下线） |
| Sentry | `…@sentry.snapgenshin.com/10` | `…@o4510769861820416.ingest.us.sentry.io/4510844382871552` |
| VC++ 运行库 | `aka.ms/vs/17/...` | 不变 |

接口路径：

| 命令 | 旧路径 | 新路径 |
| --- | --- | --- |
| 登录 | `/Passport/Login` | `/Passport/v2/Login` |
| 注册 | `/Passport/Register` | `/Passport/v2/Register` |
| 验证码 | `/Passport/Verify` | `/Passport/v2/Verify` |
| 用户信息 | `/Passport/UserInfo` | `/Passport/v2/UserInfo` |
| 兑换码 | `/Redeem/Use` | `/Redeem/Use`（body 改为小写 `code`） |
| 补丁 | `/patch/hutao` | `/patch/hutao`（响应新增 `code`、`validation`；`mirror_type` 为 `Direct`） |
| 安装器补丁 | `/patch/hutao-deployment` | `/patch/hutao?type=installer` |
| IP 归属 | `/ip` | `/ip`（字段不变） |
| 加速下载 | `/Distribution/GetAcceleratedMirror` | 已移除 → 读取 App Installer 描述文件的主包地址 |

协议差异（已在 `api.rs` 中处理）：

1. **登录/注册返回 TokenSet**：`{ AccessToken, RefreshToken, ExpiresIn }`。后端仍向前端返回
   `data: "<AccessToken>"`，保持 UI 契约不变。
2. **凭据加密**：前端继续用 RSA-OAEP(SHA-1) 加密 `UserName/Password/VerifyCode` 后发给后端，
   公钥换成 Remastered 的 PKCS#1 公钥（2048-bit，密文 256 B，base64 344 字符）。
3. **补丁校验值**：新接口字段为 `validation`，后端映射为对外的 `sha256` 字段，安装流程不变。
4. **镜像类型**：`Direct/Archive/Browser` → 统一转小写，前端 `mirror_type === "direct"` 逻辑不变。
5. **设备指纹**：`MD5(UserName + MachineGuid)`（与 `HutaoRuntime.InitializeDeviceId` 一致）。

## 包身份

| 项 | 旧 | 新 |
| --- | --- | --- |
| MSIX Identity Name | `60568DGPStudio.SnapHutao` | `E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8` |
| 包族名（PFN） | `60568DGPStudio.SnapHutao_wbnnev551gwxy` | `E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8_k3erpsn8bwzzy` |
| AUMID | `…!App` | `shell:AppsFolder\E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8_k3erpsn8bwzzy!App` |
| 主程序 | `Snap.Hutao.exe` | `Snap.Hutao.Remastered.exe` |
| 安装包 | `Snap.Hutao.msix` | `Snap.Hutao.Remastered.msix` |
| 桌面快捷方式 | `Snap Hutao.lnk` | `Snap Hutao Remastered.lnk` |
| 显示名 | `Snap Hutao` | `Snap Hutao Remastered` |

PFN 的发布者哈希由 Microsoft 的算法推导并在两台已安装包上校验通过：

```
publisher = "CN=SnapHutaoRemasteringProject"
hash      = SHA-256(UTF-16LE(publisher))[:8] → Crockford Base32（13 字符）
          = k3erpsn8bwzzy
```

校验：`CN=Microsoft Corporation, …` → `8wekyb3d8bbwe`；`CN=SignPath Foundation, …` → `wbnnev551gwxy`
（与本机 `Get-AppxPackage` 结果一致）。

## 证书

旧：GlobalSign Code Signing Root R45（从 `secure.globalsign.com` 下载）。
新：`SnapHutaoRemasteringProject` 与 `SnapHutaoRemasteringProject Root CA` 两张证书，
随安装器内嵌（`src-tauri/assets/*.cer`），导入 `LocalMachine\Root`。
IPC 命令 `check_globalsign_r45` 重命名为 **`check_trusted_certificates`**，前端同步修改。

## 迁移提示

`get_config.need_migration` 现在表示“检测到旧版 `60568DGPStudio.SnapHutao` 仍安装”，
前端原有的迁移确认 → `remove_outdated_package` 流程可直接用于卸载旧版。

## 其它品牌串

- 窗口标题：`Snap Hutao Remastered Deployment`
- `tauri.conf.json`：productName `Snap.Hutao.Remastered.Deployment`，identifier
  `org.snaphutaorp.remastered.deployment`，版本 `1.8.1`（对应
  `Snap.Hutao.Remastered.Deployment.Runtime` 1.8.1），publisher `SnapHutaoRemasteringProject`
- `app.manifest` 的 assemblyIdentity 同步改名，`requireAdministrator` 保持不变
- i18n 三套词条中与证书、进程检测相关的 3 条文案已更新键与值

## 未改动

- 36 个 IPC 命令除 `check_globalsign_r45 → check_trusted_certificates` 外全部保留原语义
- 安装流水线（下载 → 校验 → VC++ → 证书 → 结束进程 → 字体 → 长路径 → 迁移 → 部署 → 快捷方式 → 启动）
- 进度事件协议（uuid 事件名 + `emit`）
- 前端 UI 结构与状态机

## 实测：`app.manifest` 与 SxS 14001

迁移后首次运行 release 产物报：

```
应用程序无法启动，因为应用程序的并行配置不正确 (ERROR_SXS_CANT_GEN_ACTCTX, 14001)
```

原因不是 `requireAdministrator`，而是清单本身不合法：

1. 资源写入时会在最前面填充空格，因此首行若是 `<?xml version="1.0" ...?>`，
   XML 声明就不在文档开头 → 解析失败；
2. 清单里残留了一段被错误转码的中文注释（`��ԭʼ...`），UTF-8 解码失败。

修复后清单为纯 ASCII、直接以 `<assembly ...>` 开头（与原始二进制一致），
并用 `tools/verify_manifest.py` 做回归检查：

```
manifest: 663 bytes
  ascii-only          : OK
  starts with <assembly: OK  ('<assembly xmlns="urn:sch')
  requireAdministrator : OK
```

修复后加载器不再报 SxS，改为正常的 `requires elevation`（说明清单已生效）。
注意：DPI 感知由 tao 在运行时设置，`longPathAware` 由安装流程写注册表实现，
因此清单里不需要额外的 `<application><windowsSettings>` 段。

## 与真实服务端联通

`https://api.snaphutaorp.org` **在线可用**，迁移后的接口协议与实际响应一致：

```json
// GET https://api.snaphutaorp.org/patch/hutao
{"data":{"version":"2.0.2.0",
         "validation":"5c58...af06",
         "mirrors":[{"url":"https://github.com/.../releases/tag/2.0.2","mirror_name":"Github","mirror_type":"Browser"},
                    {"url":"https://package.snaphutaorp.org/Snap.Hutao.Remastered...","mirror_name":"...","mirror_type":"Direct"}]},
 "retcode":0,"code":0,"message":"OK"}

// GET https://api.snaphutaorp.org/patch/hutao?type=installer
{"data":{"version":"2.0.2.0","validation":"a6c9...8043",
         "mirrors":[{"url":"https://package.snaphutaorp.org/Snap.Hutao.Remastered-2.0.2.0-Setup.exe",
                     "mirror_name":"R2","mirror_type":"Direct"}]},
 "retcode":0,"code":0,"message":"OK"}
```

`api.rs` 对 `retcode`/`code`、`validation→sha256`、`Direct/Archive/Browser` 的适配均已按此实现。

## 自更新的副作用（重要）

由于服务端在线且安装器版本为 `2.0.2.0`，把本仓库版本设为 `1.8.1` 时启动会立即触发自更新：
下载 `Snap.Hutao.Remastered-2.0.2.0-Setup.exe`（约 168 MB）覆盖自身并重启。
这与原程序行为一致，但会**替换构建产物**。

因此本仓库版本已对齐到 `2.0.2`：

- `Cargo.toml` / `tauri.conf.json` 版本 `2.0.2`
- `need_self_update` 比较结果相等 → 不触发更新
- 若日后远端发版高于本地，仍会自动更新（符合预期）

## 包身份的 C7/C8

Remastered 仓库同时存在两份清单：

| 清单 | Identity Name | 用途 |
| --- | --- | --- |
| `Package.appxmanifest` | `E8B6E2B3-D2A0-4435-A81D-2A16AAF405C8` | 发行（本仓库采用） |
| `Package.development.appxmanifest` | `E8B6E2B3-D2A0-4435-A81D-2A16AAF405C7` | 开发机注册用 |

本机 `Get-AppxPackage` 里能看到的 `…C7_k3erpsn8bwzzy`（2.1.0.0）来自开发清单，
与发行身份无关；两者的发布者哈希相同（`k3erpsn8bwzzy`），验证了 PFN 算法。
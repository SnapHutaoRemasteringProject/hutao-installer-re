> 说明：本文记录的是原始 DGP-Studio 二进制（2.5.11）的分析结果。当前仓库已把域名与包身份迁移到 snaphutaorp.org / Snap Hutao Remastered，逐项对照见 [08-snaphutaorp-migration.md](08-snaphutaorp-migration.md)。

# IPC 命令表（35 个）

来源：二进制 `.rdata` 中 `0x563180` 起的命令名字符串池 + 前端 bundle 中的
`window.__TAURI__.core.invoke` 调用点。两者交叉验证后的完整契约如下。

- `invoke("cmd", args)` 的参数名以 **camelCase** 出现在前端；Tauri 自动映射为 Rust 的 snake_case。
- 进度上报不使用 `Channel`，而是：前端 `uuid.v4()` 生成一个随机字符串作为 **事件名**，
  `event.listen(uuid, handler)` 后把该字符串作为 `id` 参数传给命令；Rust 用
  `AppHandle::emit(id, payload)` 发事件。
- 命令实现函数地址为 IDA 中的 RVA（imagebase 0x140000000 被重定位为 0）。

## 命令一览

| # | 命令 | 前端参数 | 返回 | 实现函数 (RVA) |
| --- | --- | --- | --- | --- |
| 1 | `homa_request_verify_code` | `{username}` | `{retcode, message, data}` | `0xB4CFB` |
| 2 | `homa_register` | `{registerReq:{UserName,Password,VerifyCode}}` | `{retcode,message,data:string(token)}` | `0xA4A04` |
| 3 | `homa_login` | `{loginReq:{UserName,Password}}` | `{retcode,message,data:string(token)}` | `0xBE5A7` |
| 4 | `homa_use_redeem_code` | `{token,code}` | `{retcode,message,data}` | `0xB2F78` |
| 5 | `homa_fetch_userinfo` | `{token}` | `{UserName,NormalizedUserName,IsLicensedDeveloper,IsMaintainer,GachaLogExpireAt,CdnExpireAt}` | `0xA7B9B` |
| 6 | `homa_fetch_cdn` | `{token,filename}` | `string`（加速下载 URL） | `0xADE3C` |
| 7 | `generic_is_oversea` | – | `boolean` | – |
| 8 | `generic_get_patch` | – | `{version,sha256,mirrors:[{mirror_name,mirror_type,url}]}` | – |
| 9 | `get_config` | – | `Config`（见下） | `0xA3214` |
| 10 | `need_self_update` | – | `boolean` | – |
| 11 | `self_update` | – | `void`（成功后重启并退出） | `0xDB449` |
| 12 | `get_changelog` | `{lang,from}` | `string`（HTML） | `0xA137C` |
| 13 | `open_browser` | `{url}` | `void` | `0xA2175` |
| 14 | `exit` | – | `void` | – |
| 15 | `error_dialog` | `{title,message}` | `void` | `0xE7FDD` |
| 16 | `message_dialog` | `{title,message}` | `void` | `0xB1E3B` |
| 17 | `confirm_dialog` | `{title,message}` | `boolean`（确定=true） | `0xC430C` |
| 18 | `two_btn_custom_dialog` | `{title,message,ok,cancel}` | `boolean`（ok=true） | `0xF5A3F` |
| 19 | `three_btn_custom_dialog` | `{title,message,yes,no,cancel}` | `[bool,bool,bool]` | `0xEE0A7` |
| 20 | `speedtest_5mb` | `{url}` | `number`（MB/s，-1=超时） | `0xA9DEC` |
| 21 | `head_package` | `{mirrorUrl}` | `number`（Content-Length） | `0xB9B22` |
| 22 | `check_temp_package_valid` | `{sha256}` | `boolean` | `0xAF811` |
| 23 | `download_package` | `{mirrorUrl,id}` | `void`，事件 `id`→`[written,total]` | `0x1A591B` |
| 24 | `extract_package` | – | `void`（解出内嵌离线 msix） | – |
| 25 | `install_package` | `{sha256,id,offlineMode}` | `boolean`，事件 `id`→`percent` | `0xFA9DE` |
| 26 | `check_vcrt` | – | `boolean` | – |
| 27 | `install_vcrt` | `{id}` | `void`，事件 `id`→`[written,total]` | `0x1A76DE` |
| 28 | `check_trusted_certificates`（原 `check_globalsign_r45`） | – | `void`（缺失则导入 Remastered 根证书） | – |
| 29 | `is_hutao_running` | – | `[boolean, number]`（运行中, pid） | – |
| 30 | `kill_process` | `{pid}` | `void` | `0xE9107` |
| 31 | `remove_outdated_package` | – | `void` | – |
| 32 | `create_desktop_lnk` | – | `void` | – |
| 33 | `launch_and_exit` | – | `void`（启动 Snap Hutao 后退出） | – |
| 34 | `check_segoe_fluent_icons_font` | – | `boolean` | – |
| 35 | `check_win32_long_path_support` | – | `void`（未开启则写注册表） | – |

`install_segoe_fluent_icons_font` 为第 34 条的写入侧，同样存在于命令池中（共 36 个名字，
其中 `Main window created` 是日志文案而非命令）。

## `get_config` 返回结构

反编译 `0xA3214` 可见 serde 字段依次为：

```
is_update, need_migration, skip_self_update, is_offline_mode,
embedded_version, curr_version, token
```

前端 `App.vue` 的默认值补充了 `version` 字段：

```ts
{ version: "0.0.0", is_update: false, need_migration: false,
  skip_self_update: false, is_offline_mode: false,
  embedded_version: null, curr_version: null, token: null }
```

## 进度事件协议

```ts
// download_package / install_vcrt
const id = uuidv4();
const unlisten = await listen(id, ({ payload }) => {
  const [current, total] = payload as [number, number];
});
await invoke("download_package", { mirrorUrl, id });
unlisten();

// install_package
const id = uuidv4();
await listen(id, ({ payload }) => setPercent(payload as number));
await invoke("install_package", { sha256, id, offlineMode });
```

## 前端状态机

`mode`: 1=准备 / 2=登录 / 3=镜像选择 / 4=进度 / 5=完成 / 6=已是最新 / 7=注册

`progress` 分段：0 → 40（下载安装包，`written/total*40`）→ 45（MSVC）→ 50（证书）→
55（字体/长路径）→ 60（部署开始）→ 60+0.39*percent → 99 → 100。

## 当前实现差异（双安装包 + Mirror酱）

上面的命令表是**原始二进制**的契约。当前仓库在保持其余命令不变的前提下做了扩展
（共 38 个命令，替换 1 个、新增 3 个），详见
[10-installer-msix-mirrorchyan.md](10-installer-msix-mirrorchyan.md)：

| 变化 | 命令 | 参数 / 返回 |
| --- | --- | --- |
| 删除 | `generic_get_patch` | 由 `get_patch(kind)` 取代 |
| 新增 | `get_patch` | `{kind:"msix"\|"installer"}` → `Patch` |
| 新增 | `get_installed_version` | `{kind}` → `string \| null` |
| 新增 | `mirrorchyan_latest` | `{kind,cdk}` → `{res_id,version,url?,sha256?,filesize?,release_note?}` |
| 改签名 | `check_temp_package_valid` | `{sha256,kind}` |
| 改签名 | `download_package` | `{url,id,kind,multiThread}`（原 `mirrorUrl` 改为 `url`；`multiThread=false` 时单连接下载） |
| 改签名 | `install_package` | `{sha256,id,offlineMode,kind,isUpdate,createShortcut}` |
| 改签名 | `launch_and_exit` | `{kind}` |

`mode 3` 也从「选镜像」变成「选择安装包类型 + 下载源」；`get_config` 增加
`installed_kind` 字段。胡桃云 CDN / 登录注册界面已移除（`homa_*` 命令保留但不再被前端调用）。

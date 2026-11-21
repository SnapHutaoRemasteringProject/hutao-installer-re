> 说明：本文记录的是原始 DGP-Studio 二进制（2.5.11）的分析结果。当前仓库已把域名与包身份迁移到 snaphutaorp.org / Snap Hutao Remastered，逐项对照见 [08-snaphutaorp-migration.md](08-snaphutaorp-migration.md)。

# 前端还原记录

## 构建产物

原始 `dist/` 以 brotli 压缩内嵌在 `.rdata`（见 05-resources.md），解压后：

| 文件 | 大小 | 说明 |
| --- | --- | --- |
| `/index.html` | 377 B | `<div id="root">`，按顺序加载 vendor + index |
| `/static/js/vendor.ceb4a55e.js` | 643 KB | Vue 3.5 + vue-i18n 11 + buffer + node-forge + uuid |
| `/static/js/index.bfb310d8.js` | 42 KB | 应用代码（单模块 `9356`） |
| `/static/css/index.ffb17964.css` | 30 KB | Fluent Design token + 全部样式 |
| `/hutao.png` | 1.0 MB | 主视觉图（1444×1444） |
| `/.gitkeep` | 0 B | 占位 |
| `/static/js/vendor...LICENSE.txt` | 1.2 KB | 第三方许可清单（vue-i18n、buffer、node-forge） |

构建工具：**Rsbuild**（`<title>Rsbuild App</title>`、`static/js/[name].[contenthash:8].js`、
webpack 兼容运行时 `webpackChunkhutao_installer`）。

## 应用结构（还原后）

```
src/
├── main.ts                  # createApp + i18n + 全局按键/右键拦截
├── App.vue                  # 单文件组件：全部界面与状态机
├── components/Checkbox.vue  # 自定义复选框（16px 指示器 + 内联 svg）
├── components/CheckIcon.vue # 20px 对勾图标
├── api/homa.ts              # 6 个帐号命令
├── api/system.ts            # 配置/补丁/更新/对话框/部署命令
├── api/progress.ts          # uuid 事件名 + listen 的进度封装
├── i18n/{index.ts,chs.json,cht.json,en.json}
├── utils/version.ts         # Version 类（major/minor/build/revision）
├── utils/rsa.ts             # node-forge RSA-OAEP，重试至 256 字节
├── utils/format.ts          # 字节格式化
└── styles/index.css         # 原 CSS 逐字节复用
```

## 界面状态机

```
mode 1 开始页     : 勾选「创建桌面快捷方式」「我已阅读并同意用户协议」→ 开始
mode 2 登录       : 邮箱 + 密码（RSA-OAEP 加密后发送）
mode 7 注册       : 邮箱 + 验证码（60s 倒计时）+ 密码 + 18 位兑换码
mode 3 镜像选择   : direct 镜像自动测速并按速度排序；browser 类型（夸克网盘）跳转浏览器
mode 4 进度       : 三步（准备安装包 / 准备运行环境 / 部署文件）+ 进度条 + 实时状态
mode 5 完成       : 「启动」→ launch_and_exit
mode 6 已是最新   : 「重新安装」/「启动」
```

自更新阶段额外显示 `o`（更新中）/`c`（更新失败，含「重试」「跳过」两个按钮）/`p`（错误详情）。

## 关键逻辑

- **locale 选择**：`navigator.language`；`zh-TW`/`zh-HK` → `cht`，其它 `zh-*` → `chs`，否则原样使用并回退 `en`。
- **文案回退**：`t(key)` 找不到时回退英文，再回退 key 本身；`{0}` 占位替换。
- **RSA**：内置 2048-bit 公钥（`-----BEGIN PUBLIC KEY-----`），
  `publicKey.encrypt(str, 'RSA-OAEP')` 循环直到输出 256 字节后 base64。
- **版本比较**：`Version.parse("2.5.11-r268...+2509...")` 只取前三/四段数字，
  `toString()` = `major.minor.build`。
- **CDN 权限判定**：`IsLicensedDeveloper || IsMaintainer || new Date(CdnExpireAt) > now`。
- **测速**：`speedtest_5mb(url)` 返回 MB/s，`-1` 显示为 `timeout`；每次结果写入 `mirror.speed` 并重排。
- **进度事件**：`const id = uuidv4(); unlisten = await listen(id, ...)` → 作为 `id` 参数传入命令；
  `download_package`/`install_vcrt` 的 payload 是 `[current,total]`，`install_package` 是百分比数字。
- **低俗检测**：下载时每 30 ms 采样一次，若 `speed < 800000 B/s` 累计超过 30 次则显示
  「下载很慢？试试离线包」（指向夸克网盘）。
- **换源**：`generic_get_patch` 的 `mirrors` + 追加夸克网盘项（`mirror_type: "browser"`）。
- **onMounted 顺序**：`setTitle("Snap Hutao Deployment")` → `show()` → `get_config()` →
  `get_patch()` + `is_oversea()` → 自更新循环 → 离线版本比较 → 追加网盘项 →
  `is_update` 分支（已最新 / 更新日志）→ 镜像测速排序 → `ready = true`。
- **禁止刷新/右键**：拦截 `F5`、`Ctrl+R`、`Meta+R` 与 `contextmenu`。

## 文案

`i18n/*.json` 为原始 bundle 中 `JSON.parse('...')` 字符串的逐字解码结果：
chs 87 条、cht 87 条、en 87 条（键为简体中文原文）。UI 中所有可见文字都来自这里，
包括「无法连接到胡桃 API，请检查网络后重启安装器」「正在检查 MSVC 运行库……」等。

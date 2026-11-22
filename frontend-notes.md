# hutao-installer — frontend reconstruction notes

Reconstruction of the Vue 3 + TypeScript frontend of **Snap Hutao Deployment**
(`hutao-installer`, Tauri v2, MIT) from the brotli-compressed bundle recovered
from the binary:

| source of truth | path |
| --- | --- |
| built HTML | `tauri-re/dist/index.html` |
| app bundle (42 KB) | `tauri-re/dist/static/js/index.bfb310d8.js` |
| pretty printed app bundle | `tauri-re/work/index.pretty.js` |
| vendor chunk (Vue 3 / vue-i18n / markdown-it / crypto) | `tauri-re/dist/static/js/vendor.ceb4a55e.js` |
| compiled CSS (29 KB) | `tauri-re/dist/static/css/index.ffb17964.css` |
| i18n dictionaries | `tauri-re/work/i18n/{chs,cht,en}.json` |

(The `tauri-re/` tree is the read-only reverse-engineering workspace; if it is
later archived into this repo's `original/` directory, the paths above move with
it — nothing in the frontend depends on them at build time.)

## 1. Bundle construct → reconstructed file

| bundle (webpack module / symbol) | reconstructed file |
| --- | --- |
| `9356` prologue: `h()`, `w()`, locale bootstrap, `createI18n({legacy:false,…})` (`1816.hU`) | `src/i18n/index.ts` |
| `9356`: `Chs/Cht/En` dictionaries (`JSON.parse('…')`) | `src/i18n/chs.json`, `cht.json`, `en.json` (copied verbatim) |
| `9356`: `o.core.invoke`, `o.event.listen`, `o.window.getCurrentWindow` | `src/api/tauri.ts` (`window.__TAURI__`, see §3) |
| `9356`: `N`, `D` (patch cache), `get_config`, dialogs, install pipeline commands | `src/api/index.ts` |
| `9356`: `M`, `I`, `x`, `V`, `E`, `F`, `G`, `K`, `X` (homa account API) | `src/api/homa.ts` |
| `9356`: `T(e)` (RSA-OAEP + retry-to-256-bytes + base64) and the hard-coded PEM | `src/api/rsa.ts` |
| `9356`: `class aI` (major/minor/build/revision, `compare`, `toString`) | `src/utils/version.ts` |
| `9980` (uuid v4, used as the progress event name) | `src/utils/uuid.ts` |
| `9356`: `Checkbox` component (`v`, `__name:"Checkbox"`) | `src/components/Checkbox.vue` |
| `9356`: `CheckIcon` component (`f`, 20×20 svg) | `src/components/CheckIcon.vue` |
| `3044` tail: `defineComponent((e)=>{…MarkdownIt…h("div",{innerHTML})},{props:["source","options","plugins"]})` | `src/components/Markdown.vue` |
| `9356`: `App` (`eY`) — setup state machine + render function | `src/App.vue` |
| `9356` tail: `createApp(App).use(i18n).mount("#root")` + `contextmenu` / `keydown` listeners | `src/main.ts` |
| `index.ffb17964.css` | `src/styles/index.css` (byte-identical copy, single global import) |
| `dist/hutao.png` | `public/hutao.png` (byte-identical copy, served at `/hutao.png`) |

Variable names inside `App.vue` are the original minified names with the meaning
added as a trailing comment (`// t`, `// o`, …) so the render/state can be
diffed against `index.pretty.js` symbol by symbol.

## 2. Behaviour replicated 1:1 (including quirks)

* `mode` values `1..7`, `stepIndex`, and the whole `install()` pipeline order:
  `extract_package` **or** `check_temp_package_valid` → `download_package` →
  `install_vcrt` → `check_globalsign_r45` → `is_hutao_running`/`kill_process` →
  Segoe Fluent Icons font → Win32 long path → optional `remove_outdated_package`
  → `install_package` → `create_desktop_lnk` → mode 5.
* Progress numbers exactly `0 → 40 → 45 → 50 → 55 → 60 → 60 + 0.39·p → 99 → 100`,
  the `40` factor of the download bar, the UI tick of **30 ms**, the speed
  sampling window of **500 ms**, the low-speed threshold of **800000 B/s**
  (`1e3*speed < 8e5`), `lowSpeedCount > 30` before the “download is slow” link
  appears, and the 5 MB speed test.
* `formatBytes` thresholds `1024` / `1048576` with `toFixed(2)`.
* Verify-code countdown: `60` → tick every `1000 ms`, register requires
  `verifyCode.length === 8`, `redeemCode.length === 18`, and the exact email
  regex `/^[\w-]+(\.[\w-]+)*@[\w-]+(\.[\w-]+)+$/`.
* Startup order: `setTitle("Snap Hutao Deployment")` → `show()` → `get_config` →
  `generic_get_patch` + `generic_is_oversea` (both in one try/catch that shows
  “无法连接到胡桃 API，请检查网络后重启安装器” and calls `exit`) → self-update
  loop (`need_self_update` / `self_update`, 100 ms polling for 重试/跳过) →
  offline detection (`0 >= patchVersion.compare(embeddedVersion)`) → Quark
  mirror push (only when not oversea) → `is_update` branch (mode 6 when
  `0 >= patch.compare(curr)`, otherwise `"a -> b"` + `get_changelog`) →
  `speedTestAll()` → `ready = true`.
* `steps` is translated **once at setup** and then passed through `t()` again in
  the template (double translation); this harmless quirk is preserved.
* `.init-self-updating` error line renders the raw rejection value via `v-show`
  + interpolation (same `String(error)` output as the bundle).
* The bundled render function uses `v-show` for `!ready`, `selfUpdating`,
  `selfUpdateFailed` and `.version`, and `v-if` for the mode screens — kept.
* Changelog anchors are intercepted (`closest("a")` → `preventDefault` →
  `open_browser`) and `speedtest_5mb` failures inside `speedTestAll()` still go
  to `alert(e)`.
* Attribute **order** on every element matches the compiled bundle, so the
  serialized DOM is identical (e.g. `:disabled` before `class`, `type` after
  `class` on `<input>`).
* `data-v-a7f2caca` is preserved in the CSS and applied at runtime through a
  pinned `__scopeId` (see §4).

## 3. Things that had to be inferred / deviated (and why)

1. **Progress “id” is a uuid v4 event name, not a `Channel`.**
   `index.pretty.js:376` does `let i = (0,C.A)()` and
   `await r(i, ({payload}) => {…})` where `r = window.__TAURI__.event.listen`;
   webpack module `9980` in `vendor.ceb4a55e.js` is `uuid` v4
   (`r.d(t,{A:()=>u})`, `crypto.randomUUID` fast path). The id is then passed as
   `id` to `download_package` / `install_vcrt` / `install_package`.
   ⇒ Rust must take `id: String` and `emit` on that name
   (`download_package`/`install_vcrt` payload `[current, total]`,
   `install_package` payload a single percent number).
   `src/api/index.ts` and `src/App.vue` follow the bundle; the brief’s
   “`Channel`” wording was not reproducible from the artefact.
2. **`window.__TAURI__`, not `@tauri-apps/api` imports.** The vendor chunk
   contains zero Tauri code (`grep -c TAURI vendor.js` → 0), so the original
   relied on `withGlobalTauri: true` (already set in `src-tauri/tauri.conf.json`)
   and read `window.__TAURI__.core/event/window`. `@tauri-apps/api` stays a
   dependency as requested but is not imported at runtime.
3. **`node-forge` instead of `crypto-browserify`.** The original vendor chunk
   contains `crypto-browserify` (`publicEncrypt`, `RSA_PKCS1_OAEP_PADDING`); per
   the brief this is re-implemented with `forge.pki.publicKeyFromPem()` +
   `publicKey.encrypt(str, "RSA-OAEP")`, keeping the original
   “retry until the ciphertext is exactly 256 bytes, then base64” loop
   (`Buffer` from `buffer@^6`, exactly like `Buffer.alloc(1)` / `.toString("base64")`).
   Verified: both builds send 344-character base64 fields.
4. **`markdown-it` component for the changelog.** The brief described plain
   `v-html`, but the bundle renders the changelog through a local component
   (`module 3044` = markdown-it + `defineComponent(... h("div",{innerHTML}))`)
   with props `source`, `options`, `plugins`. Without it the CDN markdown would
   be shown raw (or HTML would not be escaped). Reconstructed as
   `src/components/Markdown.vue` + `markdown-it@^14`; output matches the original
   byte for byte (`<p>&lt;h3&gt;…&lt;/p&gt;\n` for a non-markdown payload).
5. **`__scopeId` is pinned by hand.** `src/styles/index.css` must keep its
   `[data-v-a7f2caca]` selectors, but Rsbuild derives a different hash from this
   file. `src/App.vue` therefore uses a second `<script>` block exporting
   `{ __scopeId: "data-v-a7f2caca" }`; the runtime then stamps every element the
   component renders (Vue reads `instance.type.__scopeId`), and child-component
   roots (Checkbox / CheckIcon / Markdown) inherit it through the parent vnode.
   One exception: the hoisted, compiler-*stringified* `.refresh-icon` vnode
   cannot receive a runtime scope id, so that one static fragment carries
   `data-v-a7f2caca` literally in the template (the original compiler baked it in
   because the SFC had `<style scoped>`).
6. **`head_package`** is never called by the recovered bundle (`grep head_package`
   → 0 hits) and appears only in the brief; it is exposed as
   `headPackage(url) → invoke("head_package", { url })` from the naming/args
   convention of the other package commands, and is unused. Treat its exact
   return type (`string | null`) as a guess.
7. **`fetchCdn` signature.** The bundle passes only the filename and uses the
   module-level token (`X(e)`); the token is exposed as an optional second
   argument defaulting to the session token, so call sites behave identically.
8. **uuid dependency avoided.** The 36-char v4 id is generated by
   `src/utils/uuid.ts` (same algorithm as the `uuid` package) instead of adding
   a dependency; the value is only used as an opaque event name.
9. **CSS is reproduced verbatim but re-minified** by Rsbuild, which adds
   `-webkit-user-select` (autoprefixer) — 29 878 B → 30 455 B, a semantic
   superset. No selector or declaration was removed or rewritten by hand.
10. **`getCurrentWindow()` title.** `tauri.conf.json` sets the window title to
    `hutao-installer`; the frontend immediately replaces it with
    `Snap Hutao Deployment` (same as the bundle). `index.html` also carries that
    title (the original built HTML said `Rsbuild App`).
11. **Locale detection quirks preserved**: only `zh-*` is normalised
    (`zh-TW…`/`zh-HK…` → `cht`, other `zh-*` → `chs`), everything else keeps the
    raw browser locale (e.g. `en-US`), which then falls back to `en` in both
    `lookup()` and `fallbackLocale`.

## 4. Verification performed

* `npm install` + `npm run build` → `dist/index.html`,
  `dist/static/js/{vendor,index}.<hash>.js`, `dist/static/css/index.<hash>.css`,
  `dist/hutao.png`.
* `npx vue-tsc --noEmit` → clean.
* `npm run dev` serves `http://localhost:1420` (Tauri `devUrl`) and `/hutao.png`.
* **Differential render test**: the original bundle
  (`vendor.ceb4a55e.js` + `index.bfb310d8.js`) and this rebuild were mounted in
  jsdom against the *same* mocked `window.__TAURI__` and driven through identical
  click/type scripts. `document.body.innerHTML` compared byte for byte for
  `en-US`, `zh-CN` and `zh-TW` in the scenarios: initial screen, mirror list,
  mirror selection, full install, login (invalid → no CDN), register + countdown,
  update-available changelog, already-latest, self-update failure + skip,
  patch error, offline package, plus mid-download, MSVC-runtime progress,
  deploy-progress and speed-test-timeout states. All snapshots matched exactly;
  the Tauri command sequence matched too (`get_config`, `generic_get_patch`,
  `generic_is_oversea`, `need_self_update`, `speedtest_5mb` ×N, …).

## 5. 2026-11 变更：双安装包 + Mirror酱（不再逐字节对齐原 bundle）

按 `Snap.Hutao.Remastered.Deployment` 的安装逻辑改造了 `App.vue`：

* `mode 3` 从「选择镜像源」变成「选择安装包类型（MSIX / Installer）+ 下载源」，
  新增 `.kind-row` / `.kind-item` / `.chooser-note` / `.mirrorchyan-hint` 样式；
* 新增 `InstallPlan`（kind + source + url/version/sha256 + isUpdate），
  `install()` 改为按计划执行；下载源为官方直链、**Mirror酱**（CDK 存
  `localStorage["mirrorchyan.cdk"]`）、浏览器 / 夸克网盘；
* **移除胡桃云 CDN / 登录 / 注册界面**（`mode 2`、`mode 7`）：现在安装器不需要胡桃帐号，
  `api/homa.ts`、`api/rsa.ts` 保留在仓库但不再被打包（vendor chunk 从 547 KB 降到 228 KB）；
* Mirror酱 下载固定**单连接**（`download_package` 的 `multiThread=false`），官方直链仍是
  16 MiB 分片 × 8 并发；Mirror酱 的下载地址在开始下载前重新获取一次；
* 测速移到后台（`void speedTestSources()`），Rust 侧 8 秒预算 + 前端 12 秒兜底，
  不再阻塞「安装 / 更新」按钮；
* 启动时不再因「MSIX 已是最新」直接进入 `mode 6`，改由用户选定类型后再判断；
* 相关 i18n 词条仍是 `chs/cht/en` 三套（新增 20 条），`data-v-a7f2caca` 约定不变；
* 新增命令 `get_patch` / `get_installed_version` / `mirrorchyan_latest`，
  并改了 `check_temp_package_valid`、`download_package`、`install_package`、
  `launch_and_exit` 的签名。

因此本文件第 1–4 节的「逐字节一致」结论只对改造前的版本成立；改造后的界面与
命令序列以 [`analysis/10-installer-msix-mirrorchyan.md`](analysis/10-installer-msix-mirrorchyan.md)
为准。

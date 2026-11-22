import { invoke, listen } from './tauri'
import type { Config, InstallKind, Mirror, MirrorChyanLatest, Patch } from './types'
import type { UnlistenFn } from './tauri'

export type { Config, InstallKind, Mirror, MirrorChyanLatest, Patch }
export { invoke, listen }
export type { UnlistenFn }

/* ------------------------------------------------------------------ *
 * 配置 / 补丁 / 自更新
 * ------------------------------------------------------------------ */

export function getConfig(): Promise<Config> {
  return invoke<Config>('get_config')
}

/** 原 bundle: `N()` */
export function isOversea(): Promise<boolean> {
  return invoke<boolean>('generic_is_oversea')
}

const patchCache = new Map<InstallKind, Patch>()

/**
 * 安装包补丁（`?type=installer` 对应 Installer 版），按类型分别缓存。
 * 原 bundle: `D()`（只支持 MSIX），这里扩展成两种安装包。
 */
export async function getPatch(kind: InstallKind = 'msix'): Promise<Patch> {
  const cached = patchCache.get(kind)
  if (cached) return cached
  const patch = await invoke<Patch | null>('get_patch', { kind })
  if (!patch) throw Error('Failed to fetch patch data')
  if (!patch.mirrors) throw Error('Invalid patch data')
  patchCache.set(kind, patch)
  return patch
}

/** 指定安装包类型的已安装版本；未安装时为 null。 */
export function getInstalledVersion(kind: InstallKind): Promise<string | null> {
  return invoke<string | null>('get_installed_version', { kind })
}

/** Mirror酱最新版本；`cdk` 为空时只返回版本，不返回下载地址。 */
export function mirrorchyanLatest(kind: InstallKind, cdk: string): Promise<MirrorChyanLatest> {
  return invoke<MirrorChyanLatest>('mirrorchyan_latest', { kind, cdk })
}

export function needSelfUpdate(): Promise<boolean> {
  return invoke<boolean>('need_self_update')
}

export function selfUpdate(): Promise<void> {
  return invoke<void>('self_update')
}

export function getChangelog(lang: string, from: string): Promise<string> {
  return invoke<string>('get_changelog', { lang, from })
}

export function exit(): Promise<void> {
  return invoke<void>('exit')
}

/* ------------------------------------------------------------------ *
 * 原生对话框
 * ------------------------------------------------------------------ */

export interface ErrorDialogOptions {
  title: string
  message: string
}

export interface TwoBtnDialogOptions extends ErrorDialogOptions {
  ok: string
  cancel: string
}

export interface ThreeBtnDialogOptions extends ErrorDialogOptions {
  yes: string
  no: string
  cancel: string
}

export function errorDialog(options: ErrorDialogOptions): Promise<void> {
  return invoke<void>('error_dialog', options)
}

export function confirmDialog(options: ErrorDialogOptions): Promise<boolean> {
  return invoke<boolean>('confirm_dialog', options)
}

export function messageDialog(options: ErrorDialogOptions): Promise<void> {
  return invoke<void>('message_dialog', options)
}

export function twoBtnCustomDialog(options: TwoBtnDialogOptions): Promise<boolean> {
  return invoke<boolean>('two_btn_custom_dialog', options)
}

/** 返回 `[yes, no]`。 */
export function threeBtnCustomDialog(options: ThreeBtnDialogOptions): Promise<[boolean, boolean]> {
  return invoke<[boolean, boolean]>('three_btn_custom_dialog', options)
}

/* ------------------------------------------------------------------ *
 * 浏览器 / 测速
 * ------------------------------------------------------------------ */

export function openBrowser(url: string): Promise<void> {
  return invoke<void>('open_browser', { url })
}

export function speedtest5mb(url: string): Promise<number> {
  return invoke<number>('speedtest_5mb', { url })
}

/**
 * 未在恢复出的 bundle 中出现（前端从未调用），按命令名与下载流程的
 * `{ url }` 参数约定补齐，仅用于保持 API 面完整。
 */
export function headPackage(url: string): Promise<string | null> {
  return invoke<string | null>('head_package', { url })
}

/* ------------------------------------------------------------------ *
 * 下载 / 运行环境
 * ------------------------------------------------------------------ */

export function checkTempPackageValid(sha256: string, kind: InstallKind): Promise<boolean> {
  return invoke<boolean>('check_temp_package_valid', { sha256, kind })
}

/**
 * `id` 是一个 uuid v4 字符串，同时作为进度事件名（`event.listen(id, ...)`）。
 * 进度 payload: `[已下载字节, 总字节]`。
 *
 * `multiThread` 为 `false` 时走单连接下载（Mirror酱 不支持分片并发）。
 */
export function downloadPackage(
  url: string,
  id: string,
  kind: InstallKind,
  multiThread: boolean,
): Promise<void> {
  return invoke<void>('download_package', { url, id, kind, multiThread })
}

export function checkVcrt(): Promise<boolean> {
  return invoke<boolean>('check_vcrt')
}

/** `id` 同上；进度 payload: `[当前字节, 总字节]`。 */
export function installVcrt(id: string): Promise<void> {
  return invoke<void>('install_vcrt', { id })
}

export function checkCertificates(): Promise<void> {
  return invoke<void>('check_trusted_certificates')
}

/** 返回 `[是否正在运行, pid]`。 */
export function isHutaoRunning(): Promise<[boolean, number]> {
  return invoke<[boolean, number]>('is_hutao_running')
}

export function killProcess(pid: number): Promise<void> {
  return invoke<void>('kill_process', { pid })
}

export function removeOutdatedPackage(): Promise<void> {
  return invoke<void>('remove_outdated_package')
}

/**
 * `id` 同上；进度 payload: 单个数字（部署百分比 0..100）。
 * `isUpdate` 为真时 Installer 会带 `/UPDATE` 静默更新。
 */
export function installPackage(
  sha256: string,
  id: string,
  offlineMode: boolean,
  kind: InstallKind,
  isUpdate: boolean,
  createShortcut: boolean,
): Promise<boolean> {
  return invoke<boolean>('install_package', {
    sha256,
    id,
    offlineMode,
    kind,
    isUpdate,
    createShortcut,
  })
}

export function createDesktopLnk(): Promise<void> {
  return invoke<void>('create_desktop_lnk')
}

export function checkSegoeFluentIconsFont(): Promise<boolean> {
  return invoke<boolean>('check_segoe_fluent_icons_font')
}

export function installSegoeFluentIconsFont(): Promise<void> {
  return invoke<void>('install_segoe_fluent_icons_font')
}

export function checkWin32LongPathSupport(): Promise<void> {
  return invoke<void>('check_win32_long_path_support')
}

/* ------------------------------------------------------------------ *
 * 其它
 * ------------------------------------------------------------------ */

export function extractPackage(): Promise<void> {
  return invoke<void>('extract_package')
}

/** 启动已安装的 Snap Hutao（MSIX：AUMID；Installer：注册表里的安装目录）。 */
export function launchAndExit(kind: InstallKind): Promise<void> {
  return invoke<void>('launch_and_exit', { kind })
}


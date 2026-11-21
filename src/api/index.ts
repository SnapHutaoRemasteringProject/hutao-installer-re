import { invoke, listen } from './tauri'
import type { Config, Mirror, Patch } from './types'
import type { UnlistenFn } from './tauri'

export type { Config, Mirror, Patch }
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

let patchCache: Patch | null = null

/** 原 bundle: `D()`，带模块级缓存与两条错误。 */
export async function getPatch(): Promise<Patch> {
  if (patchCache) return patchCache
  const patch = await invoke<Patch | null>('generic_get_patch')
  if (!patch) throw Error('Failed to fetch patch data')
  if (!patch.mirrors) throw Error('Invalid patch data')
  return (patchCache = patch)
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

export function checkTempPackageValid(sha256: string): Promise<boolean> {
  return invoke<boolean>('check_temp_package_valid', { sha256 })
}

/**
 * `id` 是一个 uuid v4 字符串，同时作为进度事件名（`event.listen(id, ...)`）。
 * 进度 payload: `[已下载字节, 总字节]`。
 */
export function downloadPackage(mirrorUrl: string, id: string): Promise<void> {
  return invoke<void>('download_package', { mirrorUrl, id })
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
 */
export function installPackage(sha256: string, id: string, offlineMode: boolean): Promise<boolean> {
  return invoke<boolean>('install_package', { sha256, id, offlineMode })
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

export function launchAndExit(): Promise<void> {
  return invoke<void>('launch_and_exit')
}


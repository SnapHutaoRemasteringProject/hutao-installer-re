/**
 * Tauri v2 的全局对象。
 *
 * 原构建产物没有打包 `@tauri-apps/api`（vendor chunk 里不含任何 Tauri 代码），
 * 而是直接使用 `withGlobalTauri` 注入的 `window.__TAURI__`：
 *
 *   let o = window.__TAURI__, s = o.core.invoke, r = o.event.listen;
 *   let u = o.window.getCurrentWindow;
 *
 * 这里保持完全一致的用法。
 */

export type UnlistenFn = () => void

export interface TauriEvent<T> {
  event: string
  id: number
  payload: T
}

export interface TauriWindow {
  setTitle(title: string): Promise<void>
  show(): Promise<void>
}

export interface TauriGlobal {
  core: {
    invoke<T>(cmd: string, args?: object): Promise<T>
  }
  event: {
    listen<T>(event: string, handler: (event: TauriEvent<T>) => void): Promise<UnlistenFn>
  }
  window: {
    getCurrentWindow(): TauriWindow
  }
  path: {
    sep: string
  }
}

declare global {
  interface Window {
    __TAURI__: TauriGlobal
  }
}

/** 原 bundle: `let o = window.__TAURI__`。缺失时与原来一样在模块初始化时抛错。 */
export const tauri: TauriGlobal = window.__TAURI__

export function invoke<T>(cmd: string, args?: object): Promise<T> {
  return tauri.core.invoke<T>(cmd, args)
}

export function listen<T>(
  event: string,
  handler: (event: TauriEvent<T>) => void,
): Promise<UnlistenFn> {
  return tauri.event.listen<T>(event, handler)
}

export function getCurrentWindow(): TauriWindow {
  return tauri.window.getCurrentWindow()
}

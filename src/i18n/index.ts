import { createI18n } from 'vue-i18n'
import chs from './chs.json'
import cht from './cht.json'
import en from './en.json'

/** 与构建产物完全一致的字典：key 为简体中文原文。 */
const messages: Record<string, Record<string, string>> = { chs, cht, en }

/**
 * 原 bundle 的 locale 探测逻辑（见 index.pretty.js:43-49）：
 * 只处理 `zh-*`，繁体只在 `TW` / `HK` 开头时生效，其余直接使用浏览器 locale，
 * 此时 `messages[locale]` 不存在，由 `lookup()` / `fallbackLocale` 兜底到英文。
 */
export const locale = (() => {
  let language = navigator.language || 'en'
  if (language.includes('-') && language.split('-')[0].startsWith('zh')) {
    const region = language.split('-')[1]
    return region.startsWith('TW') || region.startsWith('HK') ? 'cht' : 'chs'
  }
  return language
})()

/**
 * 原 bundle 的 `h()`：当前语言找不到时回退到英文，再回退到 key 本身。
 */
export function lookup(key: string): string {
  return messages[locale] && messages[locale][key] ? messages[locale][key] : messages.en[key] || key
}

/**
 * 原 bundle 的 `w()`：在 `h()` 之上做 `{0}`、`{1}` … 顺序替换。
 */
export function t(key: string, ...args: (string | number)[]): string {
  const text = lookup(key)
  return args.reduce<string>((result, arg, index) => result.replace(`{${index}}`, String(arg)), text)
}

const i18n = createI18n({
  legacy: false,
  locale,
  messages,
  globalInjection: true,
  fallbackLocale: 'en',
})

export default i18n

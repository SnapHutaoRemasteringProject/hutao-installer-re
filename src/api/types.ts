/**
 * `get_config` / `generic_get_patch` / homa 接口的数据结构。
 * 字段名必须与 Tauri 命令（serde）保持一致。
 */

export interface Mirror {
  /** 原始 patch 数据里存在，前端未使用。 */
  key?: string
  url: string
  mirror_name: string
  /** "direct" | "browser" | ... */
  mirror_type: string
  /** 测速结果（MB/s），-1 表示超时，null 表示尚未测速。 */
  speed?: number | null
}

export interface Patch {
  version: string
  sha256: string
  mirrors: Mirror[]
}

export interface Config {
  version: string
  is_update: boolean
  need_migration: boolean
  skip_self_update: boolean
  is_offline_mode: boolean
  embedded_version: string | null
  curr_version: string | null
  token: string | null
}

export interface HomaResponse<T> {
  retcode: number
  message: string
  data?: T | null
}

export interface UserInfo {
  UserName: string
  NormalizedUserName?: string
  IsLicensedDeveloper: boolean
  IsMaintainer: boolean
  GachaLogExpireAt?: string | null
  CdnExpireAt?: string | null
}

export interface RegisterReq {
  UserName: string
  Password: string
  VerifyCode: string
}

export interface LoginReq {
  UserName: string
  Password: string
}

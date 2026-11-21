import { t } from '../i18n'
import { errorDialog, invoke } from './index'
import { encrypt } from './rsa'
import type { HomaResponse, LoginReq, RegisterReq, UserInfo } from './types'

/**
 * 胡桃云（homa）账号流程。
 * 模块级 token 对应原 bundle 的 `L`，`get_config().token` 会通过 `setToken()` 注入。
 */
let sessionToken: string | null = null

/** 原 bundle: `V()` */
export async function isLoggedIn(): Promise<boolean> {
  return !!sessionToken
}

/** 原 bundle: `E()` */
export async function logout(): Promise<void> {
  sessionToken = null
}

/** 原 bundle: `F(e)` */
export async function setToken(token: string | null): Promise<void> {
  sessionToken = token
}

/** 原 bundle: `M(e)` */
export async function requestVerifyCode(username: string): Promise<boolean> {
  const response = await invoke<HomaResponse<unknown>>('homa_request_verify_code', {
    username: encrypt(username),
  })
  if (response.retcode === 0) return true
  if (response.retcode === 544001) {
    await errorDialog({
      title: t('请求验证码失败'),
      message: t('邮箱 x 已被注册', username),
    })
  } else {
    await errorDialog({
      title: t('请求验证码失败'),
      message: response.message,
    })
  }
  return false
}

/** 原 bundle: `I(e, a, t, n)` */
export async function register(
  username: string,
  password: string,
  verifyCode: string,
  redeemCode: string,
): Promise<boolean> {
  const registerReq: RegisterReq = {
    UserName: encrypt(username),
    Password: encrypt(password),
    VerifyCode: encrypt(verifyCode),
  }
  const response = await invoke<HomaResponse<string>>('homa_register', { registerReq })
  if (response.retcode !== 0) {
    await errorDialog({
      title: t('注册失败'),
      message: response.message,
    })
    return false
  }
  sessionToken = response.data ?? null
  const redeemResponse = await useRedeemCode(sessionToken, redeemCode)
  if (redeemResponse.retcode === 0) return true
  await errorDialog({
    title: t('兑换码使用失败'),
    message: t('注册成功，但是x', redeemResponse.message),
  })
  return false
}

/** 原 bundle: `x(e, a)` */
export async function login(username: string, password: string): Promise<boolean> {
  const loginReq: LoginReq = {
    UserName: encrypt(username),
    Password: encrypt(password),
  }
  const response = await invoke<HomaResponse<string>>('homa_login', { loginReq })
  if (response.retcode === 0) {
    sessionToken = response.data ?? null
    return true
  }
  await errorDialog({
    title: t('登录失败'),
    message: response.message,
  })
  return false
}

/** 原 bundle: `homa_use_redeem_code` 调用（`token` 是明文 token，`code` 不加密）。 */
export function useRedeemCode(token: string | null, code: string): Promise<HomaResponse<unknown>> {
  return invoke<HomaResponse<unknown>>('homa_use_redeem_code', { token, code })
}

/** 原 bundle: `G()` */
export function fetchUserInfo(token: string | null = sessionToken): Promise<UserInfo> {
  return invoke<UserInfo>('homa_fetch_userinfo', { token })
}

/** 原 bundle: `K()` */
export async function checkCdnPermission(): Promise<boolean> {
  if (!sessionToken) return false
  const userInfo = await fetchUserInfo(sessionToken)
  return (
    userInfo.IsLicensedDeveloper ||
    userInfo.IsMaintainer ||
    new Date(userInfo.CdnExpireAt ?? 0) > new Date()
  )
}

/**
 * 原 bundle: `X(e)` —— 只传 filename，token 取模块内保存的登录态；
 * 这里把 token 作为可选第二个参数暴露出来，默认行为与 bundle 相同。
 */
export async function fetchCdn(
  filename: string,
  token: string | null = sessionToken,
): Promise<string> {
  if (!token) throw Error('Not logged in')
  return invoke<string>('homa_fetch_cdn', { token, filename })
}

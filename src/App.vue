<script lang="ts">
// 原 App.vue 带有 `<style scoped>`，编译后的 CSS（src/styles/index.css）里每一
// 条规则都带 `[data-v-a7f2caca]`。Rsbuild 会按文件路径/内容重新计算哈希，得到
// 的 scope id 必然与原产物不同，所以在这里直接固定成原来的值：
// 运行时 `setCurrentRenderingInstance()` 读取 `instance.type.__scopeId`，并给该
// 组件渲染出的每个元素打上属性，效果与原始构建完全一致。
export default {
  __scopeId: 'data-v-a7f2caca',
}
</script>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import type { Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Checkbox from './components/Checkbox.vue'
import CheckIcon from './components/CheckIcon.vue'
import Markdown from './components/Markdown.vue'
import * as api from './api'
import * as homa from './api/homa'
import { getCurrentWindow } from './api/tauri'
import { formatBytes } from './utils/format'
import { uuidv4 } from './utils/uuid'
import { Version } from './utils/version'

const { t } = useI18n()

/* ---------------------------------------------------------------- *
 * 状态（变量注释里标出 bundle 中的原始变量名）
 * ---------------------------------------------------------------- */

const ready = ref(false) // t
const selfUpdating = ref(false) // o
const selfUpdateFailed = ref(false) // c
const selfUpdateChoice = ref<boolean | null>(null) // d
const selfUpdateError = ref<unknown>(null) // p

/** 1 开始 / 2 登录 / 3 选镜像 / 4 进度 / 5 完成 / 6 已是最新 / 7 注册 */
const mode = ref(1) // m
const stepIndex = ref(0) // k
const agreeTos = ref(true) // _
const createShortcut = ref(true) // h
const busy = ref(false) // w
const updateInfo = ref('') // b
const changelog = ref('') // S

/** 步骤文案在 setup 时翻译一次，渲染时再 `t()` 一次（与原 bundle 相同）。 */
const steps = [t('准备安装包'), t('准备运行环境'), t('部署文件')] // g

const email = ref('') // T
const password = ref('') // eY
const loggingIn = ref(false) // e0
const requestingCode = ref(false) // ae
const countdownActive = ref(false) // aa
const countdown = ref(0) // at
const registering = ref(false) // an
const busyMirrorLogin = ref(false) // e5

const mirrors = ref<api.Mirror[]>([]) // e1
const selectedMirror = ref<api.Mirror | null>(null) // e2
const currentStatus = ref('') // e4（v-html）
const progress = ref(0) // e3
const slowDownload = ref(false) // e6

const verifyCode = ref('') // e8
const redeemCode = ref('') // e9

/* bundle 中是普通 `let`，不参与响应式 */
let hasCdn = false // y
let oversea = false // R
let patchVersion = '' // L
let sha256 = '' // e7
let offlinePackage = false // ao
let downloadTimer = 0 // al
let countdownTimer = 0 // ai

const config = reactive<api.Config>({
  version: '0.0.0',
  is_update: false,
  need_migration: false,
  skip_self_update: false,
  is_offline_mode: false,
  embedded_version: null,
  curr_version: null,
  token: null,
}) // as

const emailRegex = /^[\w-]+(\.[\w-]+)*@[\w-]+(\.[\w-]+)+$/ // ar

/* ---------------------------------------------------------------- *
 * 打开外部链接
 * ---------------------------------------------------------------- */

async function openTos() {
  await api.openBrowser('https://hut.ao/statements/tos.html')
}

async function openSponsor() {
  await api.openBrowser('https://afdian.com/item/274f5a7cbe9911efab6552540025c377')
}

async function openQuark() {
  await api.openBrowser('https://pan.quark.cn/s/d73ceb415ad9#/list/share/e4be2335e57d4328b8caeb54aaff08e6')
}

async function openMirrorInBrowser() {
  await api.openBrowser(selectedMirror.value?.url ?? '')
}

/* ---------------------------------------------------------------- *
 * 开始
 * ---------------------------------------------------------------- */

async function start() {
  busy.value = true
  if (config.is_offline_mode) {
    if (offlinePackage) {
      await install()
      busy.value = false
      return
    }
    if (
      await api.confirmDialog({
        title: t('提示'),
        message: t('此离线安装包不是最新版本，是否继续安装？取消以在线安装最新版本'),
      })
    ) {
      offlinePackage = true
      await install()
      busy.value = false
      return
    }
  }
  if (oversea) {
    selectedMirror.value = mirrors.value[0]
    await install()
    busy.value = false
    return
  }
  if (hasCdn || (await homa.checkCdnPermission())) {
    await install()
    busy.value = false
    return
  }
  if (config.token) {
    await homa.setToken(config.token)
    if (await homa.checkCdnPermission()) {
      hasCdn = true
      await install()
      busy.value = false
      return
    }
  }
  mode.value = 3
  busy.value = false
}

/* ---------------------------------------------------------------- *
 * 账号
 * ---------------------------------------------------------------- */

async function loginFromMirror() {
  busyMirrorLogin.value = true
  if (await homa.isLoggedIn()) {
    if (await homa.checkCdnPermission()) {
      hasCdn = true
      await install()
    } else {
      const userInfo = await homa.fetchUserInfo()
      const result = await api.threeBtnCustomDialog({
        title: t('无 CDN 权限'),
        message: t('当前登录账号x未检测到有效 CDN 权限', userInfo.UserName),
        yes: t('前往赞助页面'),
        no: t('退出当前账号'),
        cancel: t('取消'),
      })
      if (result[0]) {
        await openSponsor()
      } else if (result[1]) {
        hasCdn = false
        await homa.logout()
        mode.value = 2
      }
    }
  } else {
    mode.value = 2
  }
  busyMirrorLogin.value = false
}

async function toLogin() {
  mode.value = 2
}

async function login() {
  loggingIn.value = true
  if (!(await homa.login(email.value, password.value))) {
    loggingIn.value = false
    password.value = ''
    return
  }
  if (await homa.checkCdnPermission()) {
    hasCdn = true
    await install()
  } else {
    if (
      await api.twoBtnCustomDialog({
        title: t('无 CDN 权限'),
        message: t('未检测到有效 CDN 权限，请选择一个镜像源进行下载安装包，或前往赞助页面获取 CDN 权限'),
        ok: t('前往赞助页面'),
        cancel: t('选择镜像源'),
      })
    ) {
      await openSponsor()
      loggingIn.value = false
      return
    }
    mode.value = 3
  }
  loggingIn.value = false
  email.value = ''
  password.value = ''
}

async function registerAccount() {
  registering.value = true
  if (
    !(await homa.register(email.value, password.value, verifyCode.value, redeemCode.value))
  ) {
    registering.value = false
    return
  }
  if (await homa.checkCdnPermission()) {
    hasCdn = true
    await install()
  } else {
    if (
      await api.twoBtnCustomDialog({
        title: t('无 CDN 权限'),
        message: t(
          '当前兑换码为抽卡记录兑换码，未检测到有效 CDN 权限，请选择一个镜像源进行下载安装包，或前往赞助页面获取 CDN 权限',
        ),
        ok: t('前往赞助页面'),
        cancel: t('选择镜像源'),
      })
    ) {
      await openSponsor()
      registering.value = false
      verifyCode.value = ''
      redeemCode.value = ''
      await toLogin()
      return
    }
    mode.value = 3
  }
  registering.value = false
  email.value = ''
  password.value = ''
  verifyCode.value = ''
  redeemCode.value = ''
}

async function requestVerifyCode() {
  if (email.value.length === 0) {
    await api.errorDialog({ title: t('错误'), message: t('请输入邮箱') })
    return
  }
  if (!emailRegex.test(email.value)) {
    await api.errorDialog({ title: t('错误'), message: t('请输入正确的邮箱地址') })
    return
  }
  requestingCode.value = true
  if (!(await homa.requestVerifyCode(email.value))) {
    requestingCode.value = false
    return
  }
  countdownActive.value = true
  requestingCode.value = false
  countdown.value = 60
  countdownTimer = window.setInterval(() => {
    if (countdown.value > 0) {
      countdown.value -= 1
    } else {
      clearInterval(countdownTimer)
      countdownActive.value = false
    }
  }, 1000)
}

async function backToMirrors() {
  email.value = ''
  password.value = ''
  verifyCode.value = ''
  redeemCode.value = ''
  mode.value = 3
}

async function toRegister() {
  countdownActive.value = false
  countdown.value = 0
  clearInterval(countdownTimer)
  mode.value = 7
}

/* ---------------------------------------------------------------- *
 * 安装流程
 * ---------------------------------------------------------------- */

async function install() {
  mode.value = 4
  progress.value = 0

  /* 准备安装包 */
  if (offlinePackage) {
    currentStatus.value = t('准备中……')
    try {
      await api.extractPackage()
    } catch (e: any) {
      await api.errorDialog({
        title: t('错误'),
        message: t('提取安装包失败，请重试') + '\n\n' + e,
      })
      mode.value = 1
      return
    }
  } else {
    currentStatus.value = t('准备下载……')
    if (!(await api.checkTempPackageValid(sha256))) {
      let downloadUrl: string | null = null
      const directMirror = mirrors.value.find((m) => m.mirror_type === 'direct')
      if (hasCdn) {
        // 账号加速通道失败时回退到 direct 镜像，而不是直接报错
        try {
          downloadUrl = await homa.fetchCdn(`Snap.Hutao.Remastered-${patchVersion}.msix`)
        } catch {
          downloadUrl = null
        }
      }
      if (!downloadUrl) {
        if (selectedMirror.value?.mirror_type === 'direct') {
          downloadUrl = selectedMirror.value.url
        } else if (directMirror) {
          // 选中的是 browser 类型（发布页/网盘页），退回第一个 direct 镜像
          downloadUrl = directMirror.url
        }
      }
      if (!downloadUrl) {
        await api.errorDialog({
          title: t('错误'),
          message: t('未获取到可用的镜像源，请重试'),
        })
        mode.value = 1
        return
      }

      let received = 0
      let total = 0
      const stats = { speedLastSize: 0, lastTime: performance.now(), speed: 0, lowSpeedCount: 0 }

      downloadTimer = window.setInterval(() => {
        if (total === 0) {
          currentStatus.value = t('正在连接……')
          return
        }
        const now = performance.now()
        const elapsed = now - stats.lastTime
        if (elapsed > 500) {
          const size = received
          stats.speed = (size - stats.speedLastSize) / elapsed
          stats.speedLastSize = size
          stats.lastTime = now
          if (stats.speed * 1000 < 800000) stats.lowSpeedCount += 1
          if (!oversea && stats.lowSpeedCount > 30) slowDownload.value = true
        }
        const speedText = formatBytes(stats.speed * 1000)
        const receivedText = formatBytes(received)
        const totalText = formatBytes(total)
        currentStatus.value = `<span class="d-single-stat">${receivedText} / ${totalText} (${speedText}/s)</span>`
        progress.value = (received / total) * 40
      }, 30)

      const id = uuidv4()
      const unlisten = await api.listen<[number, number]>(id, ({ payload }) => {
        received = payload[0]
        total = payload[1]
      })
      try {
        await api.downloadPackage(downloadUrl, id)
      } catch (e: any) {
        await api.errorDialog({
          title: t('错误'),
          message: t('下载安装包失败，请重试') + '\n\n' + e,
        })
        mode.value = 1
        return
      } finally {
        unlisten()
        clearInterval(downloadTimer)
      }
    }
  }

  /* 准备运行环境 */
  progress.value = 40
  stepIndex.value = 1
  currentStatus.value = t('正在检查 MSVC 运行库……')
  if (!(await api.checkVcrt())) {
    currentStatus.value = t('正在安装 MSVC 运行库……')
    const id = uuidv4()
    const unlisten = await api.listen<[number, number]>(id, ({ payload }) => {
      const currentText = formatBytes(payload[0])
      const totalText = payload[1] ? formatBytes(payload[1]) : ''
      if (payload[0] >= payload[1] - 1) {
        currentStatus.value = t('安装 MSVC 运行库……')
      } else {
        currentStatus.value = t('下载 MSVC 运行库 ……x', [
          `<br>${currentText}${totalText ? ` / ${totalText}` : ''}`,
        ])
      }
    })
    try {
      await api.installVcrt(id)
    } catch (e: any) {
      await api.errorDialog({
        title: t('错误'),
        message: t('安装 MSVC 运行库失败，请重试') + '\n\n' + e,
      })
      mode.value = 1
      return
    } finally {
      unlisten()
    }
  }

  progress.value = 45
  currentStatus.value = t('正在检查 SnapHutaoRemasteringProject 根证书……')
  try {
    await api.checkCertificates()
  } catch (e: any) {
    await api.errorDialog({
      title: t('错误'),
      message: t('检查 SnapHutaoRemasteringProject 根证书失败，请重试') + '\n\n' + e,
    })
    mode.value = 1
    return
  }

  progress.value = 50
  const running = await api.isHutaoRunning()
  if (running[0]) {
    if (
      await api.confirmDialog({
        title: t('提示'),
        message: t('检测到 Snap Hutao Remastered 正在运行，是否结束进程继续部署？'),
      })
    ) {
      try {
        await api.killProcess(running[1])
      } catch (e: any) {
        await api.messageDialog({
          title: t('提示'),
          message: t('结束进程失败，请手动结束进程后再尝试部署') + '\n\n' + e,
        })
        mode.value = 1
        stepIndex.value = 0
        return
      }
    } else {
      await api.messageDialog({
        title: t('提示'),
        message: t('请手动结束进程后再尝试部署'),
      })
      mode.value = 1
      stepIndex.value = 0
      return
    }
  }

  currentStatus.value = t('正在检查 Segoe Fluent Icons 字体……')
  if (!(await api.checkSegoeFluentIconsFont())) {
    currentStatus.value = t('正在安装 Segoe Fluent Icons 字体……')
    try {
      await api.installSegoeFluentIconsFont()
    } catch (e: any) {
      await api.errorDialog({
        title: t('错误'),
        message: t('安装 Segoe Fluent Icons 字体失败，请重试') + '\n\n' + e,
      })
      mode.value = 1
      return
    }
  }

  progress.value = 55
  currentStatus.value = t('正在检查 Win32 长路径支持……')
  try {
    await api.checkWin32LongPathSupport()
  } catch (e: any) {
    await api.errorDialog({
      title: t('错误'),
      message: t('检查 Win32 长路径支持失败，请重试') + '\n\n' + e,
    })
    mode.value = 1
    return
  }

  /* 部署文件 */
  progress.value = 60
  stepIndex.value = 2
  currentStatus.value = t('正在部署包……')
  if (config.need_migration) {
    if (
      await api.confirmDialog({
        title: t('提示'),
        message: t(
          '检测到不兼容的旧版本，安装程序将先卸载旧版本，数据不受影响，部分设置可能会丢失，是否继续？',
        ),
      })
    ) {
      try {
        currentStatus.value = t('正在卸载不兼容的旧版本……')
        await api.removeOutdatedPackage()
        currentStatus.value = t('正在部署包……')
      } catch (e: any) {
        await api.errorDialog({
          title: t('错误'),
          message: t('旧版本卸载失败，请重试') + '\n\n' + e,
        })
        mode.value = 1
        stepIndex.value = 0
        return
      }
    } else {
      await api.messageDialog({
        title: t('提示'),
        message: t('请先手动卸载旧版本后再重新部署'),
      })
      mode.value = 1
      stepIndex.value = 0
      return
    }
  }

  const id = uuidv4()
  const unlisten = await api.listen<number>(id, ({ payload }) => {
    currentStatus.value = `
      <span class="d-single-stat">${t('部署进度')}: ${payload} %</span>
    `
    progress.value = 60 + 0.39 * payload
  })
  try {
    if (!(await api.installPackage(sha256, id, offlinePackage))) {
      mode.value = 1
      stepIndex.value = 0
      return
    }
  } catch (e: any) {
    await api.errorDialog({
      title: t('错误'),
      message: t('部署包失败，请重试') + '\n\n' + e,
    })
    mode.value = 1
    stepIndex.value = 0
    return
  } finally {
    unlisten()
  }

  progress.value = 99
  currentStatus.value = t('很快就好……')
  if (createShortcut.value && !config.is_update) {
    try {
      await api.createDesktopLnk()
    } catch (e: any) {
      await api.errorDialog({
        title: t('错误'),
        message: t('创建桌面快捷方式失败') + '\n\n' + e,
      })
    }
  }
  currentStatus.value = t('安装完成')
  mode.value = 5
  progress.value = 100
}

/* ---------------------------------------------------------------- *
 * 其它动作
 * ---------------------------------------------------------------- */

async function reinstall() {
  const reset: Partial<api.Config> = {
    is_update: false,
    curr_version: null,
    token: config.token,
  }
  Object.assign(config, reset)
  speedTestAll().catch((e) => alert(e))
  mode.value = 1
}

async function launchAndExit() {
  await api.launchAndExit()
}

// direct 镜像永远排在 browser（发布页/网盘页）之前，再按测速结果降序
function compareMirrors(a: api.Mirror, b: api.Mirror): number {
  const rank = (m: api.Mirror) => (m.mirror_type === 'direct' ? 0 : 1)
  return rank(a) - rank(b) || (b.speed ?? -1) - (a.speed ?? -1)
}

async function testMirrorSpeed(mirror: api.Mirror, event?: Event) {
  event?.stopPropagation()
  mirror.speed = null
  await api.speedtest5mb(mirror.url).then((speed) => (mirror.speed = speed))
  mirrors.value = mirrors.value.sort(compareMirrors)
}

async function speedTestAll() {
  const tasks: Promise<void>[] = []
  for (const mirror of mirrors.value) {
    if (mirror.mirror_type == 'direct') {
      mirror.speed = null
      tasks.push(
        api.speedtest5mb(mirror.url).then((speed) => {
          mirror.speed = speed
        }),
      )
    }
  }
  await Promise.all(tasks)
  mirrors.value = mirrors.value.sort(compareMirrors)
  selectedMirror.value = mirrors.value[0]
}

async function onChangelogClick(event: MouseEvent) {
  const anchor = (event.target as HTMLElement).closest('a')
  if (!anchor) return
  event.preventDefault()
  const href = anchor.getAttribute('href')
  if (href) await api.openBrowser(href)
}

async function waitForChoice(target: Ref<boolean | null>): Promise<boolean | null> {
  return new Promise((resolve) => {
    const timer = window.setInterval(() => {
      if (target.value !== null) {
        clearInterval(timer)
        resolve(target.value)
      }
    }, 100)
  })
}

function changelogLang(): string {
  let language = navigator.language || 'en'
  if (language.includes('-')) language = language.split('-')[0]
  switch (language) {
    case 'zh':
      return 'zh'
    case 'id':
      return 'id'
    case 'ru':
      return 'ru'
    case 'ja':
      return 'jp'
    default:
      return 'en'
  }
}

/* ---------------------------------------------------------------- *
 * 启动
 * ---------------------------------------------------------------- */

onMounted(async () => {
  const currentWindow = getCurrentWindow()
  await currentWindow.setTitle('Snap Hutao Remastered Deployment')
  await currentWindow.show()

  const configData = await api.getConfig()
  Object.assign(config, configData)

  let patch: api.Patch
  try {
    patch = await api.getPatch()
    oversea = await api.isOversea()
  } catch (e: any) {
    await api.errorDialog({
      title: t('错误'),
      message: t('无法连接到胡桃 API，请检查网络后重启安装器') + '\n\n' + e,
    })
    await api.exit()
    return
  }

  mirrors.value = patch.mirrors
  sha256 = patch.sha256
  patchVersion = Version.parse(patch.version).toString()

  if (!configData.skip_self_update && (await api.needSelfUpdate())) {
    for (;;) {
      selfUpdating.value = true
      selfUpdateFailed.value = false
      selfUpdateChoice.value = null
      try {
        await api.selfUpdate()
      } catch (e: any) {
        selfUpdating.value = false
        selfUpdateFailed.value = true
        selfUpdateError.value = e
        await waitForChoice(selfUpdateChoice)
        if (selfUpdateChoice.value === false) break
      }
    }
  }

  if (configData.is_offline_mode) {
    if (!configData.embedded_version) throw Error('Never happen')
    const embeddedVersion = Version.parse(configData.embedded_version)
    if (0 >= Version.parse(patch.version).compare(embeddedVersion)) offlinePackage = true
  }

  if (!oversea) {
    mirrors.value.push({
      url: 'https://pan.quark.cn/s/d73ceb415ad9#/list/share/e4be2335e57d4328b8caeb54aaff08e6',
      mirror_name: t('夸克网盘'),
      mirror_type: 'browser',
      speed: 0,
    })
  }

  if (configData.is_update && configData.curr_version) {
    const currentVersion = Version.parse(configData.curr_version)
    const nextVersion = Version.parse(patch.version)
    if (0 >= nextVersion.compare(currentVersion)) {
      mode.value = 6
      ready.value = true
      return
    }
    updateInfo.value = `${currentVersion.toString()} -> ${nextVersion.toString()}`
    changelog.value = await api.getChangelog(changelogLang(), currentVersion.toString())
  }

  speedTestAll().catch((e) => alert(e))
  ready.value = true
})
</script>

<template>
  <div class="main">
    <div class="init-loading" v-show="!ready">
      <span class="fui-Spinner__spinner"><span class="fui-Spinner__spinnerTail"></span></span>
      <div class="init-self-updating" v-show="selfUpdating">{{ t("正在更新安装器……") }}</div>
      <div class="init-self-updating" v-show="selfUpdateFailed">
        {{ t("更新安装器失败，是否重试") }}
      </div>
      <div class="init-self-updating" v-show="selfUpdateFailed">{{ selfUpdateError }}</div>
      <div class="init-self-update-failed" v-show="selfUpdateFailed">
        <button class="btn btn-update-failed" @click="selfUpdateChoice = true">
          <span>{{ t("重试") }}</span>
        </button>
        <button class="btn btn-update-failed" @click="selfUpdateChoice = false">
          <span>{{ t("跳过") }}</span>
        </button>
      </div>
    </div>

    <div class="content" v-show="ready">
      <div class="image"><img src="/hutao.png" alt="logo" /></div>
      <div class="right">
        <div class="title"><span>Snap Hutao Remastered</span></div>
        <div class="desc">{{ t("实用的开源多功能原神工具箱 🧰") }}</div>

        <div class="actions" v-if="mode === 1">
          <div class="sub-container">
            <div class="lnk" v-if="!config.is_update">
              <Checkbox v-model="createShortcut" />
              <span>{{ t("创建桌面快捷方式") }}</span>
            </div>
            <div class="read" v-if="!config.is_update">
              <Checkbox v-model="agreeTos" />
              <span>{{ t("我已阅读并同意") }} <a @click="openTos">{{ t("用户协议") }}</a></span>
            </div>
            <div class="update-info" v-if="config.is_update">
              <span>{{ t("更新信息: x", [updateInfo]) }}</span>
              <Markdown :source="changelog" class="changelog" @click="onChangelogClick" />
            </div>
          </div>
          <div class="new-btn-container">
            <button
              :disabled="(!config.is_update && !agreeTos) || busy"
              class="btn new-btn"
              @click="start"
            >
              <span class="fui-Spinner__spinner" v-if="busy">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span v-else>{{ t("开始") }}</span>
            </button>
          </div>
        </div>

        <div class="login" v-if="mode === 2">
          <div class="sub-container">
            <div class="desc">
              <span>{{ t("登录") }} / <a @click="toRegister">{{ t("注册") }}</a> {{ t("以使用") }} <a @click="openSponsor">{{ t("胡桃云 CDN 服务") }}</a> {{ t("获取更好的下载体验") }}</span>
            </div>
            <input
              v-model="email"
              :placeholder="t('邮箱')"
              aria-autocomplete="none"
              autocomplete="off"
              class="account-input"
              type="email"
            />
            <input
              v-model="password"
              :placeholder="t('密码')"
              aria-autocomplete="none"
              autocomplete="off"
              class="account-input textarea-password"
              type="password"
            />
          </div>
          <div class="new-btn-container">
            <button class="btn new-btn" @click="backToMirrors">{{ t("返回") }}</button>
            <button
              :disabled="!emailRegex.test(email) || password.length === 0 || loggingIn"
              class="btn new-btn"
              @click="login"
            >
              <span class="fui-Spinner__spinner" v-if="loggingIn">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span v-else>{{ t("登录") }}</span>
            </button>
          </div>
        </div>

        <div class="register" v-if="mode === 7">
          <div class="sub-container">
            <div class="desc">
              <span><a @click="toLogin">{{ t("登录") }}</a> / {{ t("注册") }} {{ t("以使用") }} <a @click="openSponsor">{{ t("胡桃云 CDN 服务") }}</a> {{ t("获取更好的下载体验") }}</span>
            </div>
            <input
              v-model="email"
              :placeholder="t('邮箱')"
              autocomplete="off"
              class="account-input"
              aria-autocomplete="none"
              type="email"
            />
            <div class="verify-code-container">
              <input
                v-model="verifyCode"
                :placeholder="t('验证码')"
                aria-autocomplete="none"
                autocomplete="off"
                class="account-input verify-code-input"
                type="text"
              />
              <button
                :disabled="requestingCode || countdownActive || !emailRegex.test(email)"
                class="btn btn-req-verify-code"
                @click="requestVerifyCode"
              >
                <span class="fui-Spinner__spinner" v-if="requestingCode">
                  <span class="fui-Spinner__spinnerTail"></span>
                </span>
                <span v-else-if="countdownActive">{{ t("获取: x", [countdown]) }}</span>
                <span v-else>{{ t("获取") }}</span>
              </button>
            </div>
            <input
              v-model="password"
              :placeholder="t('密码')"
              aria-autocomplete="none"
              autocomplete="off"
              class="account-input textarea-password"
              type="password"
            />
            <input
              v-model="redeemCode"
              :placeholder="t('胡桃云兑换码')"
              autocomplete="off"
              class="account-input"
              aria-autocomplete="none"
              type="text"
            />
          </div>
          <div class="new-btn-container">
            <button class="btn new-btn" @click="backToMirrors">{{ t("返回") }}</button>
            <button
              :disabled="!emailRegex.test(email) || verifyCode.length !== 8 || password.length === 0 || redeemCode.length !== 18 || registering"
              class="btn new-btn"
              @click="registerAccount"
            >
              <span class="fui-Spinner__spinner" v-if="registering">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span v-else>{{ t("注册") }}</span>
            </button>
          </div>
        </div>

        <div class="choose-mirror" v-if="mode === 3">
          <div class="choose-mirror-desc">
            <div class="desc">
              {{ t("选择一个镜像源") }} <a @click="loginFromMirror">{{ t("已购买胡桃云 CDN？") }}</a>
            </div>
            <div class="listview">
              <div
                v-for="(mirror, index) in mirrors"
                :key="index"
                class="listview-item"
                :class="{ selected: selectedMirror === mirror }"
                @click="selectedMirror = mirror"
              >
                <div class="left-indicator"></div>
                <div class="mirror-item">
                  <span>{{ mirror.mirror_name }}</span>
                  <span v-if="mirror.mirror_type !== 'browser'">
                    <button
                      v-if="mirror.speed != null"
                      :title="t('点击重新测速')"
                      class="speed-result-btn"
                      @click="testMirrorSpeed(mirror, $event)"
                    >
                      <span class="speed-text">{{ mirror.speed === -1 ? 'timeout' : `${mirror.speed?.toFixed(2)} MB/s` }}</span>
                      <!-- 原产物里这段静态 vnode 由编译器 stringify，scope id 直接被写进
                           生成的 HTML；本项目没有 `<style scoped>`，编译器不会补，所以手写。 -->
                      <span class="refresh-icon" data-v-a7f2caca><svg fill="none" height="12" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" viewBox="0 0 24 24" width="12" data-v-a7f2caca><path d="M23 4v6h-6" data-v-a7f2caca></path><path d="M1 20v-6h6" data-v-a7f2caca></path><path d="m3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15" data-v-a7f2caca></path></svg></span>
                    </button>
                    <span v-else>{{ t("测速中") }}</span>
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div class="new-btn-container">
            <button
              v-if="selectedMirror?.mirror_type === 'browser'"
              :disabled="!selectedMirror || busyMirrorLogin"
              class="btn new-btn"
              @click="openMirrorInBrowser"
            >
              <span class="fui-Spinner__spinner" v-if="busyMirrorLogin">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span v-else>{{ t("跳转到浏览器") }}</span>
            </button>
            <button
              v-else
              :disabled="!selectedMirror || busyMirrorLogin"
              class="btn new-btn"
              @click="install"
            >
              <span class="fui-Spinner__spinner" v-if="busyMirrorLogin">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span v-else>{{ config.is_update ? t("更新") : t("安装") }}</span>
            </button>
          </div>
        </div>

        <div class="progress" v-if="mode === 4">
          <div class="step-desc">
            <div
              v-for="(step, index) in steps"
              :key="step"
              class="substep"
              :class="{ done: index < stepIndex }"
              v-show="index <= stepIndex"
            >
              <span class="fui-Spinner__spinner" v-if="index === stepIndex">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span class="substep-done" v-else><CheckIcon /></span>
              <div>{{ t(step) }}</div>
              <a v-if="slowDownload && stepIndex === 0" @click="openQuark">{{ t("下载很慢？试试离线包") }}</a>
            </div>
          </div>
          <div class="current-status" v-html="currentStatus"></div>
          <div class="progress-bar" :style="{ width: `${progress}%` }"></div>
        </div>

        <div class="finish" v-if="mode === 5">
          <div class="finish-text">
            <CheckIcon />
            <span>{{ config.is_update ? t("更新完成") : t("安装完成") }}</span>
          </div>
          <div class="new-btn-container">
            <button class="btn new-btn" @click="launchAndExit">{{ t("启动") }}</button>
          </div>
        </div>

        <div class="finish" v-if="mode === 6">
          <div class="finish-text">
            <CheckIcon />
            <span>{{ t("您已安装最新版本") }}</span>
          </div>
          <div class="new-btn-container">
            <button class="btn new-btn" @click="reinstall">{{ t("重新安装") }}</button>
            <button class="btn new-btn" @click="launchAndExit">{{ t("启动") }}</button>
          </div>
        </div>
      </div>
    </div>

    <div class="version" v-show="ready">
      {{ config.version }}{{ config.embedded_version ? `/${config.embedded_version}` : "" }}
    </div>
  </div>
</template>


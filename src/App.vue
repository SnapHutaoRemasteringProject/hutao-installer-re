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
import { computed, onMounted, reactive, ref } from 'vue'
import type { Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Checkbox from './components/Checkbox.vue'
import CheckIcon from './components/CheckIcon.vue'
import Markdown from './components/Markdown.vue'
import * as api from './api'
import { getCurrentWindow } from './api/tauri'
import { formatBytes } from './utils/format'
import { uuidv4 } from './utils/uuid'
import { Version, compareVersions, normalizeVersion } from './utils/version'

const { t, locale } = useI18n()

/* ---------------------------------------------------------------- *
 * 安装包类型 / 下载源（本次新增的安装逻辑）
 * ---------------------------------------------------------------- */

/** 选择界面里的一行下载源。 */
interface DownloadSourceEntry {
  key: string
  name: string
  type: 'direct' | 'mirrorchyan' | 'browser'
  url: string
  speed?: number | null
}

/** 点击“安装/更新”后解析出来的实际安装计划。 */
interface InstallPlan {
  kind: api.InstallKind
  source: 'direct' | 'mirrorchyan' | 'offline'
  url: string
  version: string
  sha256: string
  isUpdate: boolean
}

const MIRROR_CHYAN_CDK_KEY = 'mirrorchyan.cdk'
const MIRROR_CHYAN_PROJECT_URL = 'https://mirrorchyan.com/zh/projects?rid='
/** Mirror酱 上两种安装包分别是两个资源（与 Snap.Hutao.Remastered.Deployment 一致）。 */
const MIRROR_CHYAN_RES_ID: Record<api.InstallKind, string> = {
  msix: 'SnapHutaoRemastered_msix',
  installer: 'SnapHutaoRemastered',
}
const QUARK_URL = 'https://pan.quark.cn/s/d73ceb415ad9#/list/share/e4be2335e57d4328b8caeb54aaff08e6'

function loadStoredCdk(): string {
  try {
    return localStorage.getItem(MIRROR_CHYAN_CDK_KEY) ?? ''
  } catch {
    return ''
  }
}

/* ---------------------------------------------------------------- *
 * 状态（变量注释里标出 bundle 中的原始变量名）
 * ---------------------------------------------------------------- */

const ready = ref(false) // t
const selfUpdating = ref(false) // o
const selfUpdateFailed = ref(false) // c
const selfUpdateChoice = ref<boolean | null>(null) // d
const selfUpdateError = ref<unknown>(null) // p

/** 1 开始 / 3 选择安装包与下载源 / 4 进度 / 5 完成 / 6 已是最新 */
const mode = ref(1) // m
const stepIndex = ref(0) // k
const agreeTos = ref(true) // _
const createShortcut = ref(true) // h
const busy = ref(false) // w
const updateInfo = ref('') // b
const changelog = ref('') // S

/** 步骤文案在 setup 时翻译一次，渲染时再 `t()` 一次（与原 bundle 相同）。 */
const steps = [t('准备安装包'), t('准备运行环境'), t('部署文件')] // g

/** 当前选中的安装包类型及其补丁（镜像 / 校验值）。 */
const installKind = ref<api.InstallKind>('msix')
const kindPatch = ref<api.Patch | null>(null)
/** 两种安装包各自的已安装版本（用于提示与“已是最新”判断）。 */
const installedVersions = reactive<Record<api.InstallKind, string | null>>({
  msix: null,
  installer: null,
})
const chooserLoading = ref(false)
const chooserError = ref('')
const checkingCdk = ref(false)
/** 测速的兜底超时：Rust 侧 8 秒预算，这里多留一点 IPC 余量。 */
const SPEEDTEST_TIMEOUT_MS = 12000
const cdk = ref(loadStoredCdk())
const sourceKey = ref('')
const sources = ref<DownloadSourceEntry[]>([])

const currentStatus = ref('') // e4（v-html）
const progress = ref(0) // e3
const slowDownload = ref(false) // e6

/** 本次安装计划（类型 + 下载源 + 版本 / 校验值）。 */
const plan = ref<InstallPlan | null>(null)
/** 完成后“启动”按钮要启动的安装包类型。 */
const launchKind = ref<api.InstallKind>('msix')

/* bundle 中是普通 `let`，不参与响应式 */
let oversea = false // R
let patchVersion = '' // L
let offlinePackage = false // ao
let downloadTimer = 0 // al

const config = reactive<api.Config>({
  version: '0.0.0',
  is_update: false,
  need_migration: false,
  skip_self_update: false,
  is_offline_mode: false,
  embedded_version: null,
  curr_version: null,
  token: null,
  installed_kind: null,
}) // as


/* 选择界面用到的派生状态 */
const kindOptions = computed(() => [
  { value: 'msix' as const, name: t('MSIX 安装包'), hint: installedHint('msix') },
  { value: 'installer' as const, name: t('Installer 安装包'), hint: installedHint('installer') },
])

const selectedSource = computed(
  () => sources.value.find((source) => source.key === sourceKey.value) ?? null,
)

/** 仅当该类型已安装、且远端版本更高时才算“更新”（未安装时按钮是“安装”）。 */
const kindIsUpdate = computed(() => {
  const target = kindPatch.value?.version
  const installed = installedVersions[installKind.value]
  if (!target || !installed) return false
  return compareVersions(target, installed) > 0
})

const beginInstallLabel = computed(() => (kindIsUpdate.value ? t('更新') : t('安装')))

function installedHint(kind: api.InstallKind): string {
  const version = installedVersions[kind]
  return version ? t('已安装 x', [version]) : t('未安装')
}

/* ---------------------------------------------------------------- *
 * 打开外部链接
 * ---------------------------------------------------------------- */

/** snaphutaorp.org 的文档站按语言分路径（VitePress，无 `.html` 后缀）。 */
function tosUrl(): string {
  const language = locale.value === 'chs' ? 'zh' : locale.value === 'cht' ? 'tw' : 'en'
  return `https://snaphutaorp.org/${language}/statements/tos`
}

async function openTos() {
  await api.openBrowser(tosUrl())
}

async function openQuark() {
  await api.openBrowser(QUARK_URL)
}

async function openMirrorChyan() {
  await api.openBrowser(`${MIRROR_CHYAN_PROJECT_URL}${MIRROR_CHYAN_RES_ID[installKind.value]}`)
}

/* ---------------------------------------------------------------- *
 * 开始
 * ---------------------------------------------------------------- */

async function start() {
  busy.value = true
  try {
    // 离线包内嵌的固定是 MSIX，直接安装（不再让用户选下载源）
    if (config.is_offline_mode && offlinePackage) {
      plan.value = {
        kind: 'msix',
        source: 'offline',
        url: '',
        version: config.embedded_version ?? patchVersion,
        sha256: '',
        isUpdate: false,
      }
      await install()
      return
    }
    if (config.is_offline_mode) {
      if (
        await api.confirmDialog({
          title: t('提示'),
          message: t('此离线安装包不是最新版本，是否继续安装？取消以在线安装最新版本'),
        })
      ) {
        offlinePackage = true
        plan.value = {
          kind: 'msix',
          source: 'offline',
          url: '',
          version: config.embedded_version ?? patchVersion,
          sha256: '',
          isUpdate: false,
        }
        await install()
        return
      }
    }
    await openChooser()
  } finally {
    busy.value = false
  }
}

/* ---------------------------------------------------------------- *
 * 选择安装包类型 / 下载源
 * ---------------------------------------------------------------- */

async function openChooser() {
  installKind.value = config.installed_kind ?? 'msix'
  mode.value = 3
  await refreshInstalledVersions()
  await loadKind()
}

async function refreshInstalledVersions() {
  try {
    const [msix, installer] = await Promise.all([
      api.getInstalledVersion('msix'),
      api.getInstalledVersion('installer'),
    ])
    installedVersions.msix = msix
    installedVersions.installer = installer
  } catch {
    // 读取失败按未安装处理，不阻塞选择界面
  }
}

async function loadKind() {
  chooserLoading.value = true
  chooserError.value = ''
  try {
    const patch = await api.getPatch(installKind.value)
    kindPatch.value = patch
    patchVersion = Version.parse(normalizeVersion(patch.version)).toString()
    buildSources()
    // 测速放到后台：R2 等镜像的 5 MiB 测速可能要几十秒甚至卡住，
    // 不能因此挡住“安装 / 更新”按钮；测速期间行内显示“测速中”，完成后自动更新。
    void speedTestSources()
  } catch (e: any) {
    kindPatch.value = null
    sources.value = []
    chooserError.value = String(e)
  } finally {
    chooserLoading.value = false
  }
}

async function selectKind(kind: api.InstallKind) {
  if (installKind.value === kind || chooserLoading.value) return
  installKind.value = kind
  await loadKind()
}

function selectSource(source: DownloadSourceEntry) {
  sourceKey.value = source.key
}

/** 由当前类型的补丁组装下载源：官方直链 → Mirror酱 → 浏览器 / 网盘。 */
function buildSources() {
  const list: DownloadSourceEntry[] = []
  const mirrors = kindPatch.value?.mirrors ?? []
  for (const mirror of mirrors) {
    if (mirror.mirror_type === 'direct') {
      list.push({
        key: `direct|${mirror.url}`,
        name: mirror.mirror_name || 'Direct',
        type: 'direct',
        url: mirror.url,
        speed: mirror.speed ?? null,
      })
    }
  }
  list.push({ key: 'mirrorchyan', name: 'Mirror酱', type: 'mirrorchyan', url: '' })
  for (const mirror of mirrors) {
    if (mirror.mirror_type !== 'direct') {
      list.push({
        key: `browser|${mirror.url}`,
        name: mirror.mirror_name || t('浏览器'),
        type: 'browser',
        url: mirror.url,
      })
    }
  }
  if (!oversea) {
    list.push({
      key: `browser|${QUARK_URL}`,
      name: t('夸克网盘'),
      type: 'browser',
      url: QUARK_URL,
    })
  }
  sortSources(list)
}

function sourceRank(source: DownloadSourceEntry): number {
  switch (source.type) {
    case 'direct':
      return 0
    case 'mirrorchyan':
      return 1
    default:
      return 2
  }
}

// direct 按测速结果降序，其它类型保持固定顺序
function sortSources(list: DownloadSourceEntry[]) {
  const sorted = [...list].sort(
    (a, b) => sourceRank(a) - sourceRank(b) || (b.speed ?? -1) - (a.speed ?? -1),
  )
  sources.value = sorted
  if (!sorted.some((source) => source.key === sourceKey.value)) {
    sourceKey.value = sorted[0]?.key ?? ''
  }
}

async function speedTestSources() {
  const list = sources.value
  const direct = list.filter((source) => source.type === 'direct')
  await Promise.all(
    direct.map(async (source) => {
      source.speed = await measureSpeed(source.url)
    }),
  )
  // 期间若切换了安装包类型，列表已经换掉，不能再按旧结果排序
  if (sources.value === list) sortSources(list)
}

async function retestSource(source: DownloadSourceEntry, event?: Event) {
  event?.stopPropagation()
  source.speed = null
  source.speed = await measureSpeed(source.url)
  if (sources.value.includes(source)) sortSources(sources.value)
}

/** 测速失败 / 超时统一按 -1 处理（行内显示 timeout），避免永远停在“测速中”。 */
async function measureSpeed(url: string): Promise<number> {
  try {
    return await withTimeout(api.speedtest5mb(url), SPEEDTEST_TIMEOUT_MS)
  } catch {
    return -1
  }
}

function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = window.setTimeout(() => reject(new Error('speedtest timeout')), ms)
    promise.then(
      (value) => {
        clearTimeout(timer)
        resolve(value)
      },
      (error) => {
        clearTimeout(timer)
        reject(error)
      },
    )
  })
}

function backFromChooser() {
  mode.value = 1
}

function saveCdk() {
  try {
    localStorage.setItem(MIRROR_CHYAN_CDK_KEY, cdk.value.trim())
  } catch {
    // localStorage 不可用时忽略
  }
}

/** 把所选下载源解析成安装计划，并开始安装。 */
async function beginInstall() {
  const source = selectedSource.value
  if (!source || chooserLoading.value) return

  if (source.type === 'browser') {
    await api.openBrowser(source.url)
    return
  }

  const installed = installedVersions[installKind.value]
  const patch = kindPatch.value
  let next: InstallPlan | null = null

  if (source.type === 'mirrorchyan') {
    checkingCdk.value = true
    try {
      const info = await api.mirrorchyanLatest(installKind.value, cdk.value)
      saveCdk()
      if (!info.url) {
        await api.errorDialog({
          title: t('错误'),
          message: t('Mirror酱未返回下载地址，请填写有效的 CDK，或改用官方镜像下载'),
        })
        return
      }
      next = {
        kind: installKind.value,
        source: 'mirrorchyan',
        url: info.url,
        version: info.version,
        sha256: info.sha256 ?? '',
        isUpdate: false,
      }
    } catch (e: any) {
      await api.errorDialog({
        title: t('错误'),
        message: t('Mirror酱请求失败') + '\n\n' + e,
      })
      return
    } finally {
      checkingCdk.value = false
    }
  } else {
    if (!patch) {
      await api.errorDialog({ title: t('错误'), message: t('无法获取安装包信息，请重试') })
      return
    }
    next = {
      kind: installKind.value,
      source: 'direct',
      url: source.url,
      version: patch.version,
      sha256: patch.sha256,
      isUpdate: false,
    }
  }

  if (!next) return
  if (installed && compareVersions(next.version, installed) <= 0) {
    launchKind.value = next.kind
    mode.value = 6
    return
  }
  next.isUpdate = Boolean(installed)
  plan.value = next
  await install()
}

/* ---------------------------------------------------------------- *
 * 安装流程
 * ---------------------------------------------------------------- */

async function install() {
  const current = plan.value
  if (!current) return

  mode.value = 4
  progress.value = 0
  stepIndex.value = 0
  launchKind.value = current.kind

  /* 准备安装包 */
  if (current.source === 'offline') {
    currentStatus.value = t('准备中……')
    try {
      await api.extractPackage()
    } catch (e: any) {
      await failInstall(t('提取安装包失败，请重试'), e)
      return
    }
  } else {
    currentStatus.value = t('准备下载……')
    let valid = false
    try {
      valid = await api.checkTempPackageValid(current.sha256, current.kind)
    } catch {
      valid = false
    }
    if (!valid) {
      let downloadUrl = current.url
      if (current.source === 'mirrorchyan') {
        // Mirror酱 的下载地址有时效，下载前重新获取一次
        try {
          const info = await api.mirrorchyanLatest(current.kind, cdk.value)
          if (info.url) {
            current.url = info.url
            current.sha256 = info.sha256 ?? current.sha256
            downloadUrl = info.url
          }
        } catch (e: any) {
          await failInstall(t('Mirror酱获取下载地址失败，请重试'), e)
          return
        }
      }
      if (!downloadUrl) {
        await failInstall(t('未获取到可用的镜像源，请重试'), '')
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
        // 官方直链走分片多线程；Mirror酱 只允许单连接下载
        await api.downloadPackage(
          downloadUrl,
          id,
          current.kind,
          current.source === 'direct',
        )
      } catch (e: any) {
        await failInstall(t('下载安装包失败，请重试'), e)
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
      await failInstall(t('安装 MSVC 运行库失败，请重试'), e)
      return
    } finally {
      unlisten()
    }
  }

  progress.value = 45
  if (current.kind === 'msix') {
    currentStatus.value = t('正在检查 SnapHutaoRemasteringProject 根证书……')
    try {
      await api.checkCertificates()
    } catch (e: any) {
      await failInstall(t('检查 SnapHutaoRemasteringProject 根证书失败，请重试'), e)
      return
    }
  } else {
    // Installer 由 Inno Setup 自己处理证书与运行库，这里不需要预置根证书
    currentStatus.value = t('准备运行安装程序……')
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
        mode.value = 3
        stepIndex.value = 0
        return
      }
    } else {
      await api.messageDialog({
        title: t('提示'),
        message: t('请手动结束进程后再尝试部署'),
      })
      mode.value = 3
      stepIndex.value = 0
      return
    }
  }

  if (current.kind === 'msix') {
    currentStatus.value = t('正在检查 Segoe Fluent Icons 字体……')
    if (!(await api.checkSegoeFluentIconsFont())) {
      currentStatus.value = t('正在安装 Segoe Fluent Icons 字体……')
      try {
        await api.installSegoeFluentIconsFont()
      } catch (e: any) {
        await failInstall(t('安装 Segoe Fluent Icons 字体失败，请重试'), e)
        return
      }
    }
  }

  progress.value = 55
  currentStatus.value = t('正在检查 Win32 长路径支持……')
  try {
    await api.checkWin32LongPathSupport()
  } catch (e: any) {
    await failInstall(t('检查 Win32 长路径支持失败，请重试'), e)
    return
  }

  /* 部署文件 */
  progress.value = 60
  stepIndex.value = 2
  currentStatus.value = t('正在部署包……')
  if (current.kind === 'msix' && config.need_migration) {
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
        await failInstall(t('旧版本卸载失败，请重试'), e)
        return
      }
    } else {
      await api.messageDialog({
        title: t('提示'),
        message: t('请先手动卸载旧版本后再重新部署'),
      })
      mode.value = 3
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
    const installed = await api.installPackage(
      current.sha256,
      id,
      current.source === 'offline',
      current.kind,
      current.isUpdate,
      createShortcut.value,
    )
    if (!installed) {
      await failInstall(t('部署包失败，请重试'), '')
      return
    }
  } catch (e: any) {
    await failInstall(t('部署包失败，请重试'), e)
    return
  } finally {
    unlisten()
  }

  progress.value = 99
  currentStatus.value = t('很快就好……')
  if (createShortcut.value && current.kind === 'msix' && !current.isUpdate) {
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

/** 安装流程中的失败：弹窗后回到选择界面（离线包回到开始界面）。 */
async function failInstall(message: string, error: unknown) {
  const detail = error ? `\n\n${error}` : ''
  await api.errorDialog({
    title: t('错误'),
    message: `${message}${detail}`,
  })
  stepIndex.value = 0
  mode.value = plan.value?.source === 'offline' ? 1 : 3
  if (mode.value === 1) progress.value = 0
}

/* ---------------------------------------------------------------- *
 * 其它动作
 * ---------------------------------------------------------------- */

async function reinstall() {
  mode.value = 3
  await refreshInstalledVersions()
  await loadKind()
}

async function launchAndExit() {
  await api.launchAndExit(launchKind.value)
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
  if (config.installed_kind) installKind.value = config.installed_kind

  let patch: api.Patch
  try {
    patch = await api.getPatch('msix')
    oversea = await api.isOversea()
  } catch (e: any) {
    await api.errorDialog({
      title: t('错误'),
      message: t('无法连接到胡桃 API，请检查网络后重启安装器') + '\n\n' + e,
    })
    await api.exit()
    return
  }

  patchVersion = Version.parse(normalizeVersion(patch.version)).toString()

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
    const embeddedVersion = Version.parse(normalizeVersion(configData.embedded_version))
    if (0 >= Version.parse(normalizeVersion(patch.version)).compare(embeddedVersion)) {
      offlinePackage = true
    }
  }

  // 检测到已安装且落后时才展示更新日志；是否“已是最新”留到用户选定
  // 安装包类型后再判断（两种安装包的版本互相独立）。
  if (configData.is_update && configData.curr_version) {
    const currentVersion = Version.parse(normalizeVersion(configData.curr_version))
    const nextVersion = Version.parse(normalizeVersion(patch.version))
    if (nextVersion.compare(currentVersion) > 0) {
      updateInfo.value = `${currentVersion.toString()} -> ${nextVersion.toString()}`
      changelog.value = await api.getChangelog(changelogLang(), currentVersion.toString())
    }
  }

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

        <div class="choose-mirror" v-if="mode === 3">
          <div class="choose-mirror-desc">
            <div class="desc">
              <span>{{ t("选择安装包类型") }}</span>
            </div>
            <div class="kind-row">
              <div
                v-for="kind in kindOptions"
                :key="kind.value"
                class="kind-item"
                :class="{ selected: installKind === kind.value }"
                @click="selectKind(kind.value)"
              >
                <span class="kind-name">{{ kind.name }}</span>
                <span class="kind-hint">{{ kind.hint }}</span>
              </div>
            </div>
            <div class="desc"><span>{{ t("选择下载源") }}</span></div>
            <div class="listview">
              <div v-if="chooserLoading" class="chooser-note">{{ t("正在获取下载源……") }}</div>
              <div v-else-if="chooserError" class="chooser-note">
                <span>{{ chooserError }}</span>
                <a @click="loadKind">{{ t("重试") }}</a>
              </div>
              <div
                v-for="source in sources"
                :key="source.key"
                class="listview-item"
                :class="{ selected: sourceKey === source.key }"
                @click="selectSource(source)"
              >
                <div class="left-indicator"></div>
                <div class="mirror-item">
                  <span>{{ source.name }}</span>
                  <span v-if="source.type === 'direct'">
                    <button
                      v-if="source.speed != null"
                      :title="t('点击重新测速')"
                      class="speed-result-btn"
                      @click="retestSource(source, $event)"
                    >
                      <span class="speed-text">{{ source.speed === -1 ? 'timeout' : `${source.speed?.toFixed(2)} MB/s` }}</span>
                      <!-- 原产物里这段静态 vnode 由编译器 stringify，scope id 直接被写进
                           生成的 HTML；本项目没有 `<style scoped>`，编译器不会补，所以手写。 -->
                      <span class="refresh-icon" data-v-a7f2caca><svg fill="none" height="12" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" viewBox="0 0 24 24" width="12" data-v-a7f2caca><path d="M23 4v6h-6" data-v-a7f2caca></path><path d="M1 20v-6h6" data-v-a7f2caca></path><path d="m3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15" data-v-a7f2caca></path></svg></span>
                    </button>
                    <span v-else>{{ t("测速中") }}</span>
                  </span>
                  <span v-else-if="source.type === 'browser'">{{ t("浏览器") }}</span>
                  <span v-else-if="source.type === 'mirrorchyan'">{{ t("需 CDK") }}</span>
                </div>
              </div>
            </div>
            <input
              v-if="selectedSource?.type === 'mirrorchyan'"
              v-model="cdk"
              :placeholder="t('Mirror酱 CDK（必填）')"
              aria-autocomplete="none"
              autocomplete="off"
              class="account-input cdk-input"
              type="password"
            />
            <div v-if="selectedSource?.type === 'mirrorchyan'" class="mirrorchyan-hint">
              <span>{{ t("填写 CDK 以从 Mirror酱 加速下载") }}</span>
              <a @click="openMirrorChyan">{{ t("获取 CDK") }}</a>
            </div>
          </div>
          <div class="new-btn-container">
            <button class="btn new-btn" @click="backFromChooser">{{ t("返回") }}</button>
            <button
              v-if="selectedSource?.type === 'browser'"
              class="btn new-btn"
              @click="beginInstall"
            >
              <span>{{ t("跳转到浏览器") }}</span>
            </button>
            <button
              v-else
              :disabled="!selectedSource || chooserLoading || checkingCdk"
              class="btn new-btn"
              @click="beginInstall"
            >
              <span class="fui-Spinner__spinner" v-if="checkingCdk">
                <span class="fui-Spinner__spinnerTail"></span>
              </span>
              <span v-else>{{ beginInstallLabel }}</span>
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
            <span>{{ plan?.isUpdate ? t("更新完成") : t("安装完成") }}</span>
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


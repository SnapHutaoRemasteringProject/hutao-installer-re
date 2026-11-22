/**
 * 原 bundle 中的 `class aI`。
 *
 *   toString() -> `${major}.${minor}.${build}`
 *   parse()    -> 按 "." 切分并 Number 化，最多 4 段
 *   compare()  -> 依次比较 major / minor / build / revision，返回差值
 */
export class Version {
  major: number
  minor: number
  build: number
  revision: number

  constructor(major: number, minor: number, build?: number, revision?: number) {
    this.major = major
    this.minor = minor
    this.build = build ?? 0
    this.revision = revision ?? 0
  }

  toString(): string {
    return `${this.major}.${this.minor}.${this.build}`
  }

  static parse(version: string): Version {
    const [major, minor, build, revision] = version.split('.').map(Number)
    return new Version(major, minor, build, revision)
  }

  compare(other: Version): number {
    return this.major !== other.major
      ? this.major - other.major
      : this.minor !== other.minor
        ? this.minor - other.minor
        : this.build !== other.build
          ? this.build - other.build
          : this.revision - other.revision
  }
}

/**
 * 把各来源的版本号统一成 `major.minor.build`：
 * 去掉 `v` 前缀与 `-hotfix` / `+build` 后缀，并去掉第 4 段末尾的 `.0`
 * （patch API 返回 `2.0.2.0`，MSIX / 注册表返回 `2.0.2` 或 `2.0.2.0`）。
 */
export function normalizeVersion(input: string): string {
  let value = (input ?? '').trim()
  value = value.split('+')[0].split('-')[0]
  if (value.startsWith('v') || value.startsWith('V')) value = value.slice(1)
  const parts = value.split('.').filter((part) => part.length > 0)
  while (parts.length > 3 && Number(parts[parts.length - 1]) === 0) parts.pop()
  return parts.join('.')
}

/** 比较两个版本号，返回值语义与 `Version.compare` 一致（负数表示 a < b）。 */
export function compareVersions(a: string, b: string): number {
  return Version.parse(normalizeVersion(a)).compare(Version.parse(normalizeVersion(b)))
}

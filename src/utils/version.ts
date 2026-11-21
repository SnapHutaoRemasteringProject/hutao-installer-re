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

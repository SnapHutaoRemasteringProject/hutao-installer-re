/**
 * 原 bundle 用 `uuid` 包的 v4 生成进度事件名：
 *
 *   let i = (0, C.A)(), o = await r(i, ({ payload }) => { ... })
 *   await s("download_package", { mirrorUrl: e, id: i })
 *
 * 这里内联同一算法（uuid v4: crypto.randomUUID 优先，否则 getRandomValues），
 * 避免为了一个 36 字符的 id 再引入一个依赖。
 */
export function uuidv4(): string {
  const cryptoObject = typeof crypto !== 'undefined' ? crypto : undefined
  if (cryptoObject?.randomUUID) return cryptoObject.randomUUID()

  const bytes = new Uint8Array(16)
  cryptoObject!.getRandomValues(bytes)
  // version 4 / variant 10
  bytes[6] = (bytes[6] & 0x0f) | 0x40
  bytes[8] = (bytes[8] & 0x3f) | 0x80

  const hex: string[] = []
  for (let index = 0; index < 256; ++index) {
    hex.push((index + 256).toString(16).slice(1))
  }
  return (
    hex[bytes[0]] +
    hex[bytes[1]] +
    hex[bytes[2]] +
    hex[bytes[3]] +
    '-' +
    hex[bytes[4]] +
    hex[bytes[5]] +
    '-' +
    hex[bytes[6]] +
    hex[bytes[7]] +
    '-' +
    hex[bytes[8]] +
    hex[bytes[9]] +
    '-' +
    hex[bytes[10]] +
    hex[bytes[11]] +
    hex[bytes[12]] +
    hex[bytes[13]] +
    hex[bytes[14]] +
    hex[bytes[15]]
  ).toLowerCase()
}

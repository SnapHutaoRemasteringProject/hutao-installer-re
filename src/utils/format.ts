/**
 * 原 bundle 的 `aM()`：按 1024 / 1048576 分档，保留两位小数。
 * 用于下载速度、已下载字节、MSVC 运行库进度等所有展示。
 */
export function formatBytes(bytes: number): string {
  return bytes < 1024
    ? `${bytes.toFixed(2)} B`
    : bytes < 1048576
      ? `${(bytes / 1024).toFixed(2)} KB`
      : `${(bytes / 1024 / 1024).toFixed(2)} MB`
}

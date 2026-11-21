use anyhow::{anyhow, Context, Result};
use reqwest::header::RANGE;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 每个分片的重试次数。
const MAX_RETRIES: u32 = 3;
/// 分片大小（与 Remastered 的 `HttpShardCopyWorker` 一致：16 MiB）。
pub const SHARD_SIZE: u64 = 16 * 1024 * 1024;
/// 并发分片数。
pub const MAX_CONCURRENCY: usize = 8;

/// 普通 API 请求用（有总超时）。
pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!(
            "Snap.Hutao.Remastered.Deployment/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(15))
        .build()?)
}

/// 大文件下载用：只限制连接超时，避免 1GB+ 的分片被总超时中断。
fn download_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!(
            "Snap.Hutao.Remastered.Deployment/",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30 * 60))
        .build()?)
}

/// 取得远端文件长度（HEAD，失败时回退到 Range: bytes=0-0）。
pub async fn content_length(url: &str) -> Result<u64> {
    let client = download_client()?;
    if let Ok(resp) = client.head(url).send().await {
        if resp.status().is_success() {
            if let Some(len) = resp.content_length() {
                return Ok(len);
            }
        }
    }
    let resp = client
        .get(url)
        .header(RANGE, "bytes=0-0")
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send request: {e}"))?;
    if let Some(total) = resp
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit('/').next())
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Ok(total);
    }
    resp.content_length()
        .ok_or_else(|| anyhow!("Failed to get content length"))
}

/// 下载整个文件到内存。
pub async fn download_bytes(url: &str) -> Result<Vec<u8>> {
    let client = client()?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send http request: {e}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Failed to download: URL {url} returned {}",
            resp.status()
        ));
    }
    Ok(resp.bytes().await?.to_vec())
}

/// 单连接下载到文件，按已写字节数回调进度 `(written, total)`。
pub async fn download_file<F>(url: &str, path: &Path, progress: F) -> Result<()>
where
    F: Fn(u64, u64) + Send + Sync,
{
    let client = download_client()?;
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send http request: {e}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Failed to download: URL {url} returned {}",
            resp.status()
        ));
    }
    let total = resp.content_length().unwrap_or(0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let mut file =
        std::fs::File::create(path).map_err(|e| anyhow!("Failed to create target file: {e}"))?;
    let mut written: u64 = 0;
    progress(0, total);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| anyhow!("Failed to read from decoder: {e}"))?
    {
        file.write_all(&chunk)
            .map_err(|e| anyhow!("Failed to write to target file: {e}"))?;
        written += chunk.len() as u64;
        progress(written, total);
    }
    file.flush()
        .map_err(|e| anyhow!("Failed to flush target file: {e}"))?;
    Ok(())
}

/// 多连接分片下载（Range）。
///
/// 按 16 MiB 分片、最多 8 个并发，与 Remastered 的 `HttpShardCopyWorker` 行为一致；
/// 这是下载 1.6 GB 级 MSIX 的必要条件（单连接在部分网络下只有 ~0.1 MB/s）。
pub async fn download_chunked<F>(url: &str, path: &Path, progress: F) -> Result<()>
where
    F: Fn(u64, u64) + Send + Sync + Clone + 'static,
{
    // 先探测服务端是否真的支持 Range（部分镜像会忽略 Range 直接回 200 全量）
    let total = match probe_range(url).await? {
        Some(total) => total,
        None => return download_file(url, path, progress).await,
    };
    if total == 0 {
        return download_file(url, path, progress).await;
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::File::create(path)?;

    let written = Arc::new(AtomicU64::new(0));
    let semaphore = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENCY));
    let mut tasks = tokio::task::JoinSet::new();

    progress(0, total);
    let shard_count = total.div_ceil(SHARD_SIZE);
    for index in 0..shard_count {
        let start = index * SHARD_SIZE;
        let end = std::cmp::min(start + SHARD_SIZE, total);
        let permit = semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| anyhow!("Failed to acquire download slot: {e}"))?;

        let url = url.to_string();
        let path = path.to_path_buf();
        let written = Arc::clone(&written);
        let progress = progress.clone();
        tasks.spawn(async move {
            let _permit = permit;
            let mut attempt = 0u32;
            loop {
                match download_shard(&url, &path, start, end, &written, total, &progress).await {
                    Ok(()) => return Ok(()),
                    Err(error) => {
                        attempt += 1;
                        if attempt > MAX_RETRIES {
                            return Err(anyhow!(
                                "Failed to download shard {index} retries: {MAX_RETRIES}, last error: {error}"
                            ));
                        }
                        tokio::time::sleep(Duration::from_millis(300 * attempt as u64)).await;
                    }
                }
            }
        });
    }

    while let Some(joined) = tasks.join_next().await {
        joined.map_err(|e| anyhow!("Failed to join download task: {e}"))??;
    }

    // 校正文件长度并做完整性检查
    let file = std::fs::OpenOptions::new().write(true).open(path)?;
    file.set_len(total)?;
    let actual = std::fs::metadata(path)?.len();
    if actual != total {
        return Err(anyhow!(
            "Failed to download: size mismatch, expected {total}, got {actual}"
        ));
    }
    progress(total, total);
    Ok(())
}

async fn download_shard<F>(
    url: &str,
    path: &Path,
    start: u64,
    end: u64,
    written: &Arc<AtomicU64>,
    total: u64,
    progress: &F,
) -> Result<()>
where
    F: Fn(u64, u64) + Send + Sync,
{
    let client = download_client()?;
    let mut resp = client
        .get(url)
        .header(RANGE, format!("bytes={start}-{}", end.saturating_sub(1)))
        .send()
        .await
        .map_err(|e| anyhow!("Failed to create HTTP stream for chunk: {e}"))?;
    if !resp.status().is_success() && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(anyhow!("chunk returned {}", resp.status()));
    }

    let mut file = std::fs::OpenOptions::new().write(true).open(path)?;
    file.seek(SeekFrom::Start(start))?;

    let mut pos = start;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| anyhow!("Failed to read chunk: {e}"))?
    {
        let remain = (end - pos) as usize;
        if remain == 0 {
            break;
        }
        let data = if chunk.len() > remain {
            &chunk[..remain]
        } else {
            &chunk[..]
        };
        file.write_all(data)?;
        pos += data.len() as u64;
        let current = written.fetch_add(data.len() as u64, Ordering::SeqCst) + data.len() as u64;
        progress(current, total);
    }
    if pos != end {
        return Err(anyhow!(
            "chunk incomplete: expected {} bytes, got {}",
            end - start,
            pos - start
        ));
    }
    Ok(())
}

/// 探测 Range 支持：返回 `Some(total)` 表示支持（且给出总长度），`None` 表示需退回单流下载。
async fn probe_range(url: &str) -> Result<Option<u64>> {
    let client = download_client()?;
    let resp = client
        .get(url)
        .header(RANGE, "bytes=0-0")
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send request: {e}"))?;
    if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return Ok(None);
    }
    let total = resp
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit('/').next())
        .and_then(|v| v.parse::<u64>().ok());
    Ok(total)
}

/// 5MB 测速，返回 MB/s（失败返回 -1，前端显示 timeout）。
pub async fn speedtest(url: &str) -> f64 {
    let client = match download_client() {
        Ok(c) => c,
        Err(_) => return -1.0,
    };
    let started = Instant::now();
    let resp = match client.get(url).header(RANGE, "bytes=0-5242879").send().await {
        Ok(r) => r,
        Err(_) => return -1.0,
    };
    if !resp.status().is_success() && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return -1.0;
    }
    let mut bytes: u64 = 0;
    let mut resp = resp;
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                bytes += chunk.len() as u64;
                if bytes >= 5 * 1024 * 1024 {
                    break;
                }
            }
            Ok(None) => break,
            Err(_) => break,
        }
    }
    let elapsed = started.elapsed().as_secs_f64();
    if elapsed <= 0.0 || bytes == 0 {
        return -1.0;
    }
    bytes as f64 / 1024.0 / 1024.0 / elapsed
}

/// MSIX 是 ZIP 容器；用它判断下载到的到底是安装包还是错误页。
pub fn is_package_file(path: &Path) -> Result<bool> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).with_context(|| "Failed to open file")?;
    let mut head = [0u8; 4];
    if file.read(&mut head)? < 4 {
        return Ok(false);
    }
    Ok(&head == b"PK\x03\x04" || &head == b"PK\x05\x06")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// 最小 HTTP/1.1 Range 服务器，用于验证分片下载的偏移与并发写入。
    fn spawn_range_server(data: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = match stream {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let mut start = 0usize;
                let mut end = data.len().saturating_sub(1);
                let mut partial = false;
                for line in request.lines() {
                    let lower = line.to_ascii_lowercase();
                    if let Some(spec) = lower.strip_prefix("range: bytes=") {
                        let spec = spec.trim().to_string();
                        let (s, e) = spec.split_once('-').unwrap_or((&spec, ""));
                        start = s.parse().unwrap_or(0);
                        if !e.is_empty() {
                            end = e.parse().unwrap_or(end);
                        }
                        partial = true;
                    }
                }
                end = end.min(data.len().saturating_sub(1));
                if start > end {
                    let _ = stream.write_all(b"HTTP/1.1 416 Range Not Satisfiable\r\nConnection: close\r\n\r\n");
                    continue;
                }
                let body = &data[start..=end];
                let header = if partial {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                        body.len(), start, end, data.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                };
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/file.bin")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn chunked_download_reassembles_shards() {
        // 3.5 个分片，用非零模式以便发现偏移错误
        let len = (SHARD_SIZE * 3 + SHARD_SIZE / 2) as usize;
        let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let url = spawn_range_server(data.clone());

        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chunked.bin");

        let last_total = Arc::new(AtomicU64::new(0));
        let seen = Arc::clone(&last_total);
        download_chunked(&url, &path, move |_, total| {
            seen.store(total, Ordering::SeqCst);
        })
        .await
        .unwrap();

        let downloaded = std::fs::read(&path).unwrap();
        assert_eq!(downloaded.len(), data.len(), "size mismatch");
        assert!(downloaded == data, "content mismatch");
        assert_eq!(last_total.load(Ordering::SeqCst), data.len() as u64);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn package_magic_detection() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp");
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("pkg.zip");
        std::fs::write(&zip, b"PK\x03\x04rest").unwrap();
        assert!(is_package_file(&zip).unwrap());
        let html = dir.join("page.html");
        std::fs::write(&html, b"<!DOCTYPE html>").unwrap();
        assert!(!is_package_file(&html).unwrap());
        let _ = std::fs::remove_file(&zip);
        let _ = std::fs::remove_file(&html);
    }
}
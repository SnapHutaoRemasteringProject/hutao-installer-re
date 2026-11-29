# 一键构建：前端 dist + release 二进制
#
#   pwsh -File scripts/build.ps1            # 构建
#   pwsh -File scripts/build.ps1 -Clean     # 清理后构建
#
# 产物: src-tauri/target/release/hutao-installer.exe
#       dist/Snap.Hutao.Remastered.Deployment.exe
#
# 说明:
#   * `custom-protocol` feature 必须启用，否则 Tauri 以 dev 模式运行、前端资源不内嵌。
#   * cargo 不在 PATH 时会自动尝试 %USERPROFILE%\.cargo\bin 与 rustup 安装位置。
param(
    [switch]$Clean
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

function Resolve-Cargo {
    $cmd = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $candidates = @(
        (Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Rust\bin\cargo.exe'),
        'C:\Program Files\Rust stable MSVC 1.77\bin\cargo.exe'
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) { return $candidate }
    }

    $rustup = Get-Command rustup -ErrorAction SilentlyContinue
    if (-not $rustup) {
        $fallback = Join-Path $env:USERPROFILE '.cargo\bin\rustup.exe'
        if (Test-Path $fallback) { $rustup = Get-Item $fallback }
    }
    if ($rustup) {
        $line = & $rustup.Source which cargo 2>$null
        if ($LASTEXITCODE -eq 0 -and $line) { return $line.Trim() }
    }
    throw 'cargo not found. Install Rust (https://rustup.rs) or add %USERPROFILE%\.cargo\bin to PATH.'
}

$cargo = Resolve-Cargo
Write-Host "==> cargo: $cargo"
& $cargo --version

Push-Location $root
try {
    if ($Clean) {
        Remove-Item -Recurse -Force "$root\dist" -ErrorAction SilentlyContinue
        Push-Location "$root\src-tauri"
        & $cargo clean
        Pop-Location
    }

    Write-Host '==> npm install'
    npm install --no-audit --no-fund

    # dist/ 会作为前端资源被内嵌进二进制；先删掉上一次构建复制过来的 exe，
    # 否则它会被打进下一个二进制，导致体积逐次膨胀。
    Remove-Item "$root\dist\Snap.Hutao.Remastered.Deployment.exe" -Force -ErrorAction SilentlyContinue

    Write-Host '==> npm run build'
    npm run build

    Write-Host '==> cargo build --release --features custom-protocol'
    Push-Location "$root\src-tauri"
    & $cargo build --release --features custom-protocol
    Pop-Location

    $exe = "$root\src-tauri\target\release\hutao-installer.exe"
    if (-not (Test-Path $exe)) { throw "build output not found: $exe" }
    $dist = "$root\dist\Snap.Hutao.Remastered.Deployment.exe"
    Copy-Item $exe $dist -Force
    Write-Host "==> 完成: $dist"
} finally {
    Pop-Location
}

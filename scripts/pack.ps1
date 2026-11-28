# NuGet 打包：把构建产物（Snap.Hutao.Remastered.Deployment.exe）打进
# Snap.Hutao.Remastered.Deployment.Runtime 包。
#
#   pwsh -File scripts/pack.ps1                 # 使用 dist/ 里已有的 exe
#   pwsh -File scripts/pack.ps1 -Build          # 先执行 scripts/build.ps1 再打包
#   pwsh -File scripts/pack.ps1 -Version 2.0.3  # 覆盖版本号
#
# 产物: packaging/Snap.Hutao.Remastered.Deployment.Runtime/bin/Release/*.nupkg
param(
    [string]$Version,
    [switch]$Build,
    [string]$Configuration = 'Release'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

$projectDir = Join-Path $root 'packaging\Snap.Hutao.Remastered.Deployment.Runtime'
$project = Join-Path $projectDir 'Snap.Hutao.Remastered.Deployment.Runtime.csproj'
$exeName = 'Snap.Hutao.Remastered.Deployment.exe'
$exe = Join-Path $root "dist\$exeName"

if (-not $Version) {
    $tauriConf = Get-Content -Raw (Join-Path $root 'src-tauri\tauri.conf.json') | ConvertFrom-Json
    $Version = $tauriConf.version
}
if (-not $Version) { throw '无法确定版本号：请通过 -Version 指定，或检查 src-tauri/tauri.conf.json。' }

if ($Build -or -not (Test-Path $exe)) {
    Write-Host '==> 未找到构建产物，先执行 scripts/build.ps1'
    & (Join-Path $PSScriptRoot 'build.ps1')
}
if (-not (Test-Path $exe)) { throw "构建产物不存在: $exe" }

Write-Host "==> 复制 $exeName 到打包项目"
Copy-Item $exe (Join-Path $projectDir $exeName) -Force

$commit = ''
try {
    $commit = (git -C $root rev-parse HEAD 2>$null).Trim()
} catch {
    # 非 git 工作区时忽略，commit 留空
}

Write-Host "==> dotnet pack $Version"
$outDir = Join-Path $projectDir "bin\$Configuration"
& dotnet pack $project `
    --configuration $Configuration `
    --output $outDir `
    "-p:DeploymentVersion=$Version" `
    "-p:SourceRevisionId=$commit"
if ($LASTEXITCODE -ne 0) { throw "dotnet pack 失败（退出码 $LASTEXITCODE）" }

$nupkg = Get-ChildItem $outDir -Filter '*.nupkg' |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
Write-Host "==> 完成: $($nupkg.FullName)"

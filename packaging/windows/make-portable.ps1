# 便携版 zip（Windows）：把已验证的 release bundle 打成确定性压缩包。
#
# 确定性口径（与 tools/package-linux.sh 的 SOURCE_DATE_EPOCH 同源）：
#   * 条目顺序固定（按相对路径 ordinal 排序），不随文件系统枚举顺序漂移；
#   * 每个条目的时间戳钉到 -SourceDateEpoch（默认取 git 提交时间）；
#   * 只读输入，绝不改写 bundle 内的 exe / sidecar / release-record.json。
# 同一批输入字节 + 同一 epoch 重复打包，zip 的 SHA-256 完全相同。
#
# 用法：
#   pwsh -NoProfile -File packaging/windows/make-portable.ps1 `
#     -Version 3.1.5 -BundleRoot release-bundle -OutputDirectory release-bundle `
#     -SourceDateEpoch 1766000000 [-AllowUnsignedBeta]

[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$BundleRoot = 'release-bundle',
  [string]$OutputDirectory = '',
  [string]$SourceDateEpoch = '',
  [switch]$AllowUnsignedBeta
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$RepoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RepoRoot
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Write-OK($msg)   { Write-Host "  OK  $msg" -ForegroundColor Green }
function Write-Warn($msg) { Write-Host "  WARN $msg" -ForegroundColor Yellow }
function Fail([string]$msg) {
  Write-Host "  FAIL $msg" -ForegroundColor Red
  exit 1
}

$BundleRoot = [System.IO.Path]::GetFullPath($BundleRoot)
if (-not $OutputDirectory) { $OutputDirectory = $BundleRoot }
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
$BundleDir = Join-Path $BundleRoot "veil-v$Version"

foreach ($required in @('veil.exe', 'veil.exe.sha256', 'release-record.json')) {
  if (-not (Test-Path -LiteralPath (Join-Path $BundleDir $required) -PathType Leaf)) {
    Fail "required bundle file is missing: veil-v$Version/$required"
  }
}
$ExePath = Join-Path $BundleDir 'veil.exe'
$ExeHash = (Get-FileHash -LiteralPath $ExePath -Algorithm SHA256).Hash.ToLowerInvariant()
$SidecarHash = ((Get-Content -LiteralPath (Join-Path $BundleDir 'veil.exe.sha256') -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
if ($ExeHash -ne $SidecarHash) { Fail "veil.exe SHA-256 mismatch (exe=$ExeHash sidecar=$SidecarHash)" }

$Record = Get-Content -LiteralPath (Join-Path $BundleDir 'release-record.json') -Raw | ConvertFrom-Json
if ([string]$Record.version -cne $Version) { Fail "release record version '$($Record.version)' != '$Version'" }
if (-not $AllowUnsignedBeta -and [string]$Record.artifact_class -ne 'signed') {
  Fail "release record artifact_class='$($Record.artifact_class)'；便携版需要 signed record（或显式 -AllowUnsignedBeta）"
}

if (-not $SourceDateEpoch) {
  $epoch = (& git log -1 --format=%ct 2>$null | Out-String).Trim()
  if ($LASTEXITCODE -ne 0 -or -not $epoch) {
    Fail 'SourceDateEpoch 未提供且无法从 git 取得提交时间（拒绝用当前时间，否则不可复现）'
  }
  $SourceDateEpoch = $epoch
}
$EpochSeconds = [int64]$SourceDateEpoch
# ZIP 的 DOS 时间戳下限是 1980-01-01：低于它会被截断成无效值。
if ($EpochSeconds -lt 315532800) { Fail "SourceDateEpoch 早于 1980-01-01：$EpochSeconds" }
# ZipArchiveEntry.LastWriteTime 会按本地时区换算后再写入 DOS 时间戳；时区不同则
# 同一 epoch 会得到不同的 zip 字节。因此本脚本要求运行环境为 UTC（fail-closed）。
$tzOffset = [DateTimeOffset]::Now.Offset
if ($tzOffset -ne [TimeSpan]::Zero) {
  Fail "timezone-offset=$($tzOffset)（ZIP 条目时间戳依赖本地时区，必须在 TZ=UTC 下打包才能复现）"
}
$EntryTime = [DateTimeOffset]::FromUnixTimeSeconds($EpochSeconds)

$Suffix = if ($AllowUnsignedBeta) { '-UNSIGNED-BETA' } else { '' }
$ZipPath = Join-Path $OutputDirectory "veil-$Version-windows-x64-portable$Suffix.zip"
$ZipChecksumPath = "$ZipPath.sha256"
foreach ($stale in @($ZipPath, $ZipChecksumPath)) {
  if (Test-Path -LiteralPath $stale) { Remove-Item -LiteralPath $stale -Force }
}

# 便携版内容 = 可执行文件 + 合规文档 + 图标；不含 PDB、不含安装器。
$Payload = [ordered]@{
  'veil.exe'              = $ExePath
  'LICENSE'               = Join-Path $RepoRoot 'LICENSE'
  'THIRD-PARTY-LICENSES.md' = Join-Path $RepoRoot 'THIRD-PARTY-LICENSES.md'
  'PRIVACY.md'            = Join-Path $RepoRoot 'PRIVACY.md'
  'SECURITY.md'           = Join-Path $RepoRoot 'SECURITY.md'
  'SUPPORT.md'            = Join-Path $RepoRoot 'SUPPORT.md'
  'CHANGELOG.md'          = Join-Path $RepoRoot 'CHANGELOG.md'
  'README.md'             = Join-Path $RepoRoot 'README.md'
  'icons/veil.ico'        = Join-Path $RepoRoot 'icons\veil.ico'
}
foreach ($entry in $Payload.GetEnumerator()) {
  if (-not (Test-Path -LiteralPath $entry.Value -PathType Leaf)) {
    Fail "portable payload missing: $($entry.Value)"
  }
}

New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
Write-Host "portable zip: $ZipPath"
Write-Host "epoch=$EpochSeconds entries=$($Payload.Count)"

$entries = [System.Collections.Generic.List[string]]::new()
foreach ($name in $Payload.Keys) { $entries.Add($name) }
$entries.Sort([System.StringComparer]::Ordinal)

$stream = [System.IO.File]::Open($ZipPath, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write)
try {
  $archive = [System.IO.Compression.ZipArchive]::new($stream, [System.IO.Compression.ZipArchiveMode]::Create, $false)
  try {
    foreach ($name in $entries) {
      $entry = $archive.CreateEntry($name, [System.IO.Compression.CompressionLevel]::Optimal)
      # 固定时间戳：否则 zip 头里的“打包时刻”会让两次打包哈希不同。
      $entry.LastWriteTime = $EntryTime
      $target = $entry.Open()
      try {
        $source = [System.IO.File]::OpenRead($Payload[$name])
        try { $source.CopyTo($target) } finally { $source.Dispose() }
      } finally { $target.Dispose() }
    }
  } finally { $archive.Dispose() }
} finally { $stream.Dispose() }

$ZipHash = (Get-FileHash -LiteralPath $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath $ZipChecksumPath -Value "$ZipHash  $(Split-Path -Leaf $ZipPath)" -Encoding ascii
Write-OK "$(Split-Path -Leaf $ZipPath) $([math]::Round((Get-Item -LiteralPath $ZipPath).Length / 1MB, 2)) MiB"
Write-OK "sha256=$ZipHash"
Write-Host "PORTABLE-ZIP VERDICT=PASS path=$ZipPath"
exit 0

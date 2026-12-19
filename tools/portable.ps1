# 从已验证的 release bundle 生成免安装便携 zip（veil-portable-<version>.zip）。
#
# 便携包不替代签名发布资产：它只打包同一个 veil.exe 与合规文档，并放入
# `veil.portable` 标记；程序启动时看到该标记就把配置/会话/快照/日志写到 exe
# 同目录（见 crates/veil/src/lib.rs 的 apply_portable_home），不写 %APPDATA%\Veil。
#
# 输入必须是 release.ps1 产出的 release-bundle（veil.exe + .sha256 +
# release-record.json）。脚本逐项核对版本与 SHA-256，任一不符即失败，不产出
# 半成品 zip。
#
# 用法：
#   pwsh -NoProfile -File tools/portable.ps1
#   pwsh -NoProfile -File tools/portable.ps1 -Version 3.1.5 -OutputDirectory release-bundle

param(
  [string]$Version,
  [string]$BundleRoot,
  [string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
# 原生命令统一由 $LASTEXITCODE 判定；不让 PowerShell 的 ErrorActionPreference 改写其失败语义。
$PSNativeCommandUseErrorActionPreference = $false
$RepoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RepoRoot

function Write-Step($n, $desc) { Write-Host ''; Write-Host "== Step $n ($desc) ==" -ForegroundColor Cyan }
function Write-OK($msg)     { Write-Host "  OK  $msg" -ForegroundColor Green }

$RequiredDocs = @(
  'LICENSE',
  'THIRD-PARTY-LICENSES.md',
  'PRIVACY.md',
  'SECURITY.md',
  'SUPPORT.md',
  'README.md',
  'CHANGELOG.md'
)

if (-not $Version) {
  $VersionMatch = Select-String -Path (Join-Path $RepoRoot 'Cargo.toml') -Pattern '^version = "([^"]+)"' | Select-Object -First 1
  if (-not $VersionMatch) { Write-Host '  FAIL could not read the workspace version from Cargo.toml' -ForegroundColor Red; exit 1 }
  $Version = $VersionMatch.Matches.Groups[1].Value
}
if (-not $BundleRoot) { $BundleRoot = Join-Path $RepoRoot 'release-bundle' }
if (-not $OutputDirectory) { $OutputDirectory = $BundleRoot }
$BundleRoot = [System.IO.Path]::GetFullPath($BundleRoot)
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)

$BundleDir = Join-Path $BundleRoot "veil-v$Version"
$ExePath = Join-Path $BundleDir 'veil.exe'
$ChecksumPath = Join-Path $BundleDir 'veil.exe.sha256'
$RecordPath = Join-Path $BundleDir 'release-record.json'
$ZipPath = Join-Path $OutputDirectory "veil-portable-$Version.zip"
$ZipChecksumPath = "$ZipPath.sha256"
$PortableRecordPath = Join-Path $OutputDirectory "veil-portable-$Version.json"
$StageRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("veil-portable-" + [guid]::NewGuid().ToString('N'))
$StageDir = Join-Path $StageRoot "veil-$Version"

function Remove-PortableArtifacts {
  foreach ($Path in @($ZipPath, $ZipChecksumPath, $PortableRecordPath)) {
    if ($Path -and (Test-Path -LiteralPath $Path -PathType Leaf)) {
      Remove-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    }
  }
}

function Write-Fail($msg) {
  Remove-PortableArtifacts
  if (Test-Path -LiteralPath $StageRoot) {
    Remove-Item -LiteralPath $StageRoot -Recurse -Force -ErrorAction SilentlyContinue
  }
  Write-Host "  FAIL $msg" -ForegroundColor Red
  exit 1
}

Write-Host "Veil Portable v$Version" -ForegroundColor Magenta
Write-Host "Bundle: $BundleDir"
Write-Host "Output: $OutputDirectory"

Write-Step 1 'validate verified release bundle'
foreach ($Required in @('veil.exe', 'veil.exe.sha256', 'release-record.json')) {
  if (-not (Test-Path -LiteralPath (Join-Path $BundleDir $Required) -PathType Leaf)) {
    Write-Fail "required bundle file is missing: $Required"
  }
}
foreach ($RelativePath in $RequiredDocs) {
  if (-not (Test-Path -LiteralPath (Join-Path $RepoRoot $RelativePath) -PathType Leaf)) {
    Write-Fail "required portable file is missing: $RelativePath"
  }
}
# bundle 内有同名合规文档时，必须与仓库逐字节一致，避免把漂移文档打进便携包。
foreach ($RelativePath in $RequiredDocs) {
  $BundleDoc = Join-Path $BundleDir $RelativePath
  if (-not (Test-Path -LiteralPath $BundleDoc -PathType Leaf)) { continue }
  $RepoHash = (Get-FileHash -LiteralPath (Join-Path $RepoRoot $RelativePath) -Algorithm SHA256).Hash
  $BundleHash = (Get-FileHash -LiteralPath $BundleDoc -Algorithm SHA256).Hash
  if ($RepoHash -cne $BundleHash) {
    Write-Fail "compliance document differs from verified bundle: $RelativePath"
  }
}

$Exe = Get-Item -LiteralPath $ExePath -ErrorAction Stop
$ProductVersion = ([string]$Exe.VersionInfo.ProductVersion).Trim()
if ($ProductVersion -cne $Version) {
  Write-Fail "veil.exe ProductVersion '$ProductVersion' does not match expected '$Version'"
}

$SidecarMatch = [regex]::Match((Get-Content -LiteralPath $ChecksumPath -Raw).Trim(), '^([0-9A-Fa-f]{64})\s+veil\.exe$')
if (-not $SidecarMatch.Success) {
  Write-Fail 'veil.exe.sha256 must contain one SHA-256 hash followed by veil.exe'
}
$SidecarHash = $SidecarMatch.Groups[1].Value.ToLowerInvariant()
$ActualHash = (Get-FileHash -LiteralPath $ExePath -Algorithm SHA256).Hash.ToLowerInvariant()
$Record = Get-Content -LiteralPath $RecordPath -Raw | ConvertFrom-Json
$RecordHash = ([string]$Record.sha256).ToLowerInvariant()
if ([string]$Record.version -cne $Version) {
  Write-Fail "release record version '$($Record.version)' does not match expected '$Version'"
}
if ($RecordHash -notmatch '^[0-9a-f]{64}$') {
  Write-Fail 'release record sha256 is missing or invalid'
}
if ($ActualHash -cne $SidecarHash -or $ActualHash -cne $RecordHash) {
  Write-Fail "SHA-256 mismatch: exe=$ActualHash, sidecar=$SidecarHash, record=$RecordHash"
}
Write-OK "verified veil.exe SHA-256: $ActualHash ($($Exe.Length) bytes)"

Write-Step 2 'stage portable edition'
if (Test-Path -LiteralPath $StageRoot) { Remove-Item -LiteralPath $StageRoot -Recurse -Force }
New-Item -ItemType Directory -Path (Join-Path $StageDir 'icons') -Force | Out-Null
Copy-Item -LiteralPath $ExePath -Destination $StageDir -Force
Copy-Item -LiteralPath $ChecksumPath -Destination $StageDir -Force
foreach ($RelativePath in $RequiredDocs) {
  Copy-Item -LiteralPath (Join-Path $RepoRoot $RelativePath) -Destination $StageDir -Force
}
Copy-Item -LiteralPath (Join-Path $RepoRoot 'icons\veil.ico') -Destination (Join-Path $StageDir 'icons') -Force

# 标记内容只用于人读；程序只判断「exe 同目录存在这个普通文件」。
Set-Content -LiteralPath (Join-Path $StageDir 'veil.portable') -Encoding utf8 -Value @(
  'Veil portable edition.',
  'Config, session, snapshots and logs stay in this folder (VEIL_HOME = this folder).',
  'Delete this file to return to %APPDATA%\Veil.'
)
Set-Content -LiteralPath (Join-Path $StageDir 'PORTABLE.txt') -Encoding utf8 -Value @(
  "Veil $Version portable edition",
  '',
  '运行 veil.exe 即可，无需安装。配置、会话、版本历史与崩溃日志都写在当前目录。',
  '把整个文件夹放在你有写权限的位置（不要在 Program Files 或只读介质中运行）。',
  '文件关联不会自动创建：需要时在命令行运行 veil.exe /register；撤销用 veil.exe /unregister。',
  '卸载：关闭程序后直接删除整个文件夹（用户数据也在其中）。'
)

Write-Step 3 'compress and hash'
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
Remove-PortableArtifacts
Compress-Archive -Path $StageDir -DestinationPath $ZipPath -CompressionLevel Optimal
if (-not (Test-Path -LiteralPath $ZipPath -PathType Leaf)) {
  Write-Fail 'Compress-Archive did not create the portable zip'
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$Archive = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
try {
  $EntryNames = @($Archive.Entries | ForEach-Object { $_.FullName -replace '\\', '/' })
} finally {
  $Archive.Dispose()
}
foreach ($RequiredEntry in @("veil-$Version/veil.exe", "veil-$Version/veil.portable")) {
  if (-not ($EntryNames -contains $RequiredEntry)) {
    Write-Fail "portable zip is missing entry: $RequiredEntry"
  }
}

$Zip = Get-Item -LiteralPath $ZipPath -ErrorAction Stop
$ZipHash = (Get-FileHash -LiteralPath $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$ChecksumLine = "$ZipHash  veil-portable-$Version.zip"
Set-Content -LiteralPath $ZipChecksumPath -Value $ChecksumLine -Encoding ascii

$PortableRecord = [ordered]@{
  schema_version = 1
  version = $Version
  file = Split-Path -Leaf $ZipPath
  bytes = [int64]$Zip.Length
  sha256 = $ZipHash
  source = [ordered]@{
    file = 'veil.exe'
    bytes = [int64]$Exe.Length
    sha256 = $ActualHash
    artifact_class = [string]$Record.artifact_class
  }
  portable_marker = 'veil.portable'
  data_directory = 'unpacked folder (VEIL_HOME = exe directory)'
  file_association = 'not automatic; run veil.exe /register'
  signing = 'not_applicable'
  created_at = [DateTimeOffset]::UtcNow.ToString('o')
}
Set-Content -LiteralPath $PortableRecordPath -Value ($PortableRecord | ConvertTo-Json -Depth 5) -Encoding utf8

Remove-Item -LiteralPath $StageRoot -Recurse -Force
Write-OK "portable zip: $ZipPath ($($Zip.Length) bytes)"
Write-OK "SHA-256: $ChecksumLine"
Write-OK "record: $PortableRecordPath"
exit 0

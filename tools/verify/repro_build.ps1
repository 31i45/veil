# Windows 可复现构建门禁：同一源码、两次独立构建、逐字节比较。
#
# 为什么需要两次构建：单次构建只能证明"能产出"，不能证明"可复现"。发布链要求
# 任意一台同规格机器能重建出同一份 veil.exe；这一条只有用第二个 target 目录重新
# 编译并对最终字节做 SHA-256 比较，才算判定过。
#
# 前置条件（由 release.yml 注入，缺一即 FAIL，不做"缺就跳过"）：
#   * RUSTFLAGS 携带 +crt-static（PE 契约要求静态 CRT）
#   * RUSTFLAGS 携带 -C link-arg=/Brepro（去掉 PE 时间戳）
#   * RUSTFLAGS 携带 --remap-path-prefix（抹掉 runner 绝对路径）
#   * VEIL_COMMIT_OVERRIDE 固定为同一提交（crates/veil-ui/build.rs 会把它编进二进制）
#
# 用法：
#   pwsh -NoProfile -File tools/verify/repro_build.ps1 `
#     -Version 3.1.5 -CommitSha <short-sha> `
#     -PrimaryDir target -SecondaryDir target-repro `
#     -EvidenceOut target/repro/repro-build.json
#
# 判定：两个目标目录产出的 veil.exe 必须字节相同；否则 exit 1 并打印两边哈希。
# 本脚本不改动源码、不联网、不签名。

[CmdletBinding()]
param(
  [string]$Version = '',
  [string]$CommitSha = '',
  [string]$PrimaryDir = 'target',
  [string]$SecondaryDir = 'target-repro',
  [string]$Bin = 'veil',
  [string]$EvidenceOut = 'target/repro/repro-build.json'
)

$ErrorActionPreference = 'Stop'
# 原生命令统一由 $LASTEXITCODE 判定，避免 PowerShell 改写其失败语义。
$PSNativeCommandUseErrorActionPreference = $false

$RepoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RepoRoot

$RequiredFlags = @(
  @{ Needle = 'target-feature=+crt-static'; Why = 'Windows 发布件必须静态链接 CRT（pe_contract.ps1 会判导入表）' },
  @{ Needle = 'link-arg=/Brepro'; Why = 'PE 时间戳必须由 /Brepro 改为内容哈希，否则两次构建必不同' },
  @{ Needle = 'remap-path-prefix'; Why = 'runner 绝对路径会被编进二进制，必须重映射到稳定前缀' }
)

function Fail([string]$Message) {
  Write-Host "REPRO-BUILD VERDICT=FAIL reason=$Message" -ForegroundColor Red
  if ($EvidenceOut) {
    $dir = Split-Path -Parent (Join-Path $RepoRoot $EvidenceOut)
    if ($dir) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $record = [ordered]@{
      schema_version = 1
      bin = $Bin
      version = $Version
      commit = $CommitSha
      rustc = $script:RustcVersion
      rustflags = $env:RUSTFLAGS
      primary_dir = $PrimaryDir
      secondary_dir = $SecondaryDir
      identical = $false
      reason = $Message
      verdict = 'FAIL'
    }
    $json = ($record | ConvertTo-Json -Depth 6) -replace "`r`n", "`n"
    [System.IO.File]::WriteAllText((Join-Path $RepoRoot $EvidenceOut), $json + "`n", [System.Text.UTF8Encoding]::new($false))
  }
  exit 1
}

$script:RustcVersion = (& rustc --version 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0) { Fail 'rustc-unavailable' }

Write-Host "== PRE-FLIGHT: 确定性构建参数 =="
Write-Host "RUSTFLAGS=$($env:RUSTFLAGS)"
foreach ($flag in $RequiredFlags) {
  if ($env:RUSTFLAGS -notlike "*$($flag.Needle)*") {
    Fail "rustflags-missing:$($flag.Needle)（$($flag.Why)）"
  }
  Write-Host "  OK  $($flag.Needle)"
}
if ([string]::IsNullOrWhiteSpace($env:VEIL_COMMIT_OVERRIDE)) {
  Fail 'commit-override-missing（两次构建必须钉住同一提交身份，否则比较无意义）'
}
if ($CommitSha -and $env:VEIL_COMMIT_OVERRIDE -ne $CommitSha) {
  Fail "commit-override-mismatch（VEIL_COMMIT_OVERRIDE=$($env:VEIL_COMMIT_OVERRIDE) != $CommitSha）"
}

$PrimaryExe = Join-Path $RepoRoot (Join-Path $PrimaryDir "release\$Bin.exe")
if (-not (Test-Path -LiteralPath $PrimaryExe -PathType Leaf)) {
  Fail "primary-missing:$PrimaryExe（先执行一次 cargo build --release --locked）"
}

Write-Host ''
Write-Host "== STEP 1: 第二次独立构建（target 目录 $SecondaryDir）=="
if (Test-Path -LiteralPath (Join-Path $RepoRoot $SecondaryDir)) {
  Remove-Item -LiteralPath (Join-Path $RepoRoot $SecondaryDir) -Recurse -Force
}
cargo build --release --locked --bin $Bin --target-dir $SecondaryDir | Select-Object -Last 3
if ($LASTEXITCODE -ne 0) { Fail 'secondary-build-failed' }

$SecondaryExe = Join-Path $RepoRoot (Join-Path $SecondaryDir "release\$Bin.exe")
if (-not (Test-Path -LiteralPath $SecondaryExe -PathType Leaf)) {
  Fail "secondary-missing:$SecondaryExe"
}

Write-Host ''
Write-Host "== STEP 2: 逐字节比较 =="
$PrimaryHash = (Get-FileHash -LiteralPath $PrimaryExe -Algorithm SHA256).Hash.ToLowerInvariant()
$SecondaryHash = (Get-FileHash -LiteralPath $SecondaryExe -Algorithm SHA256).Hash.ToLowerInvariant()
$PrimaryBytes = (Get-Item -LiteralPath $PrimaryExe).Length
$SecondaryBytes = (Get-Item -LiteralPath $SecondaryExe).Length
Write-Host "  primary  : $PrimaryHash ($PrimaryBytes bytes)"
Write-Host "  secondary: $SecondaryHash ($SecondaryBytes bytes)"
if ($PrimaryBytes -ne $SecondaryBytes) {
  Fail "size-mismatch（$PrimaryBytes != $SecondaryBytes）"
}
if ($PrimaryHash -ne $SecondaryHash) { Fail 'hash-mismatch（同一源码两次构建产出了不同字节）' }

Write-Host ''
Write-Host "== STEP 3: 产物确实内嵌本次提交 =="
if ($CommitSha) {
  $text = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($PrimaryExe))
  if (-not $text.Contains($CommitSha)) {
    Fail "commit-not-embedded（veil.exe 内不含 $CommitSha：可能是复用旧产物）"
  }
  Write-Host "  OK  veil.exe embeds commit $CommitSha"
}

$dir = Split-Path -Parent (Join-Path $RepoRoot $EvidenceOut)
if ($dir) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
$record = [ordered]@{
  schema_version = 1
  bin = $Bin
  version = $Version
  commit = $CommitSha
  rustc = $script:RustcVersion
  cargo = (& cargo --version 2>&1 | Out-String).Trim()
  rustflags = $env:RUSTFLAGS
  primary_dir = $PrimaryDir
  secondary_dir = $SecondaryDir
  primary = [ordered]@{ path = "$PrimaryDir/release/$Bin.exe"; bytes = $PrimaryBytes; sha256 = $PrimaryHash }
  secondary = [ordered]@{ path = "$SecondaryDir/release/$Bin.exe"; bytes = $SecondaryBytes; sha256 = $SecondaryHash }
  identical = $true
  method = 'two independent cargo builds in separate target dirs; SHA-256 of the final PE'
  verdict = 'PASS'
}
$json = ($record | ConvertTo-Json -Depth 6) -replace "`r`n", "`n"
[System.IO.File]::WriteAllText((Join-Path $RepoRoot $EvidenceOut), $json + "`n", [System.Text.UTF8Encoding]::new($false))
Write-Host "evidence: $EvidenceOut"
Write-Host "REPRO-BUILD VERDICT=PASS sha256=$PrimaryHash"
exit 0

# PE 发布契约断言：静态 CRT 导入 + Windows 版本资源完整性。
#
# 用途：对 target\release\veil.exe 做不依赖 dumpbin/link.exe 的自包含检查，
# 防止“构建成功但动态 CRT / 无图标无版本资源”的静默降级产物进入发布链。
#
# 检查项：
#   1. PE32+ / AMD64；
#   2. 导入表不含 vcruntime/msvcp/msvcr/api-ms-win-crt/ucrtbase；
#   3. 资源目录非空，且包含 RT_ICON(3) 与 RT_VERSION(16)；
#   4. Windows 上额外断言 VersionInfo 的 ProductVersion/FileVersion/ProductName。
#
# 用法：
#   pwsh -NoProfile -File tools/verify/pe_contract.ps1 `
#     -Path target\release\veil.exe -ExpectedVersion 3.1.5
#
# 只读取产物，不修改任何文件。

[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$Path,
  [string]$ExpectedVersion,
  [string[]]$ForbiddenImportPatterns = @('vcruntime', 'msvcp', 'msvcr', 'api-ms-win-crt', 'ucrtbase')
)

$ErrorActionPreference = 'Stop'

function Fail([string]$Message) {
  Write-Host "FAIL: $Message" -ForegroundColor Red
  exit 1
}

$Artifact = (Resolve-Path -LiteralPath $Path -ErrorAction Stop).Path
$Bytes = [System.IO.File]::ReadAllBytes($Artifact)
$BytesLength = $Bytes.Length

function Read-U16([int]$Offset) {
  if ($Offset -lt 0 -or ($Offset + 2) -gt $BytesLength) { Fail "PE 读取越界（u16 @ $Offset）" }
  return [uint16][BitConverter]::ToUInt16($Bytes, $Offset)
}

function Read-U32([int]$Offset) {
  if ($Offset -lt 0 -or ($Offset + 4) -gt $BytesLength) { Fail "PE 读取越界（u32 @ $Offset）" }
  return [uint32][BitConverter]::ToUInt32($Bytes, $Offset)
}

function Read-AsciiZ([int]$Offset) {
  if ($Offset -lt 0 -or $Offset -ge $BytesLength) { Fail "PE 字符串偏移越界（@ $Offset）" }
  $end = $Offset
  while ($end -lt $BytesLength -and $Bytes[$end] -ne 0) { $end++ }
  if ($end -eq $BytesLength) { Fail "PE 导入表字符串未以 NUL 结束（@ $Offset）" }
  return [System.Text.Encoding]::ASCII.GetString($Bytes, $Offset, $end - $Offset)
}

if ($BytesLength -lt 0x40 -or $Bytes[0] -ne 0x4D -or $Bytes[1] -ne 0x5A) {
  Fail "不是 PE 文件（缺少 MZ 头）：$Artifact"
}
$PeOffset = [int](Read-U32 0x3C)
if (($PeOffset + 0x18) -gt $BytesLength) { Fail "e_lfanew 越界：$PeOffset" }
if ($Bytes[$PeOffset] -ne 0x50 -or $Bytes[$PeOffset + 1] -ne 0x45 -or
    $Bytes[$PeOffset + 2] -ne 0x00 -or $Bytes[$PeOffset + 3] -ne 0x00) {
  Fail "缺少 PE\0\0 签名"
}

$Machine = Read-U16 ($PeOffset + 4)
$SectionCount = [int](Read-U16 ($PeOffset + 6))
$OptionalSize = [int](Read-U16 ($PeOffset + 20))
$OptionalOffset = $PeOffset + 24
if ($OptionalSize -lt 2) { Fail "Optional Header 尺寸异常：$OptionalSize" }
$Magic = Read-U16 $OptionalOffset
$IsPe32Plus = $Magic -eq 0x20B
if (-not $IsPe32Plus -and $Magic -ne 0x10B) { Fail ("未知 Optional Header magic：0x{0:X4}" -f $Magic) }
if ($Machine -ne 0x8664) { Fail ("PE machine 不是 AMD64：0x{0:X4}" -f $Machine) }

if ($IsPe32Plus) {
  $DataDirectoryOffset = $OptionalOffset + 112
  $NumberOfRvaAndSizes = [int](Read-U32 ($OptionalOffset + 108))
} else {
  $DataDirectoryOffset = $OptionalOffset + 96
  $NumberOfRvaAndSizes = [int](Read-U32 ($OptionalOffset + 92))
}

$SectionTableOffset = $OptionalOffset + $OptionalSize
$Sections = @()
for ($i = 0; $i -lt $SectionCount; $i++) {
  $entry = $SectionTableOffset + ($i * 40)
  if (($entry + 40) -gt $BytesLength) { Fail "Section Table 越界" }
  $nameBytes = $Bytes[$entry..($entry + 7)]
  $name = [System.Text.Encoding]::ASCII.GetString($nameBytes).TrimEnd([char]0)
  $Sections += [pscustomobject]@{
    Name           = $name
    VirtualSize    = [uint32](Read-U32 ($entry + 8))
    VirtualAddress = [uint32](Read-U32 ($entry + 12))
    RawSize        = [uint32](Read-U32 ($entry + 16))
    RawPointer     = [uint32](Read-U32 ($entry + 20))
  }
}

function Convert-RvaToOffset([uint32]$Rva) {
  foreach ($section in $Sections) {
    $span = [uint64]$section.VirtualSize
    if ([uint64]$section.RawSize -gt $span) { $span = [uint64]$section.RawSize }
    if ([uint64]$Rva -ge [uint64]$section.VirtualAddress -and
        [uint64]$Rva -lt ([uint64]$section.VirtualAddress + $span)) {
      $delta = [uint64]$Rva - [uint64]$section.VirtualAddress
      if ($delta -ge [uint64]$section.RawSize) { return -1 }
      return [int]([uint64]$section.RawPointer + $delta)
    }
  }
  return -1
}

function Get-DataDirectory([int]$Index) {
  if ($Index -ge $NumberOfRvaAndSizes) {
    return [pscustomobject]@{ Rva = [uint32]0; Size = [uint32]0 }
  }
  $entry = $DataDirectoryOffset + ($Index * 8)
  return [pscustomobject]@{
    Rva  = [uint32](Read-U32 $entry)
    Size = [uint32](Read-U32 ($entry + 4))
  }
}

$Imports = New-Object System.Collections.Generic.List[string]
$ImportDirectory = Get-DataDirectory 1
if ($ImportDirectory.Rva -ne 0 -and $ImportDirectory.Size -ne 0) {
  $importOffset = Convert-RvaToOffset $ImportDirectory.Rva
  if ($importOffset -lt 0) { Fail "导入表 RVA 无法映射到文件偏移：0x$('{0:X}' -f $ImportDirectory.Rva)" }
  for ($i = 0; $i -lt 512; $i++) {
    $descriptor = $importOffset + ($i * 20)
    if (($descriptor + 20) -gt $BytesLength) { Fail "导入描述符越界" }
    $nameRva = Read-U32 ($descriptor + 12)
    $firstThunk = Read-U32 ($descriptor + 16)
    if ($nameRva -eq 0 -and $firstThunk -eq 0) { break }
    if ($nameRva -eq 0) { continue }
    $nameOffset = Convert-RvaToOffset $nameRva
    if ($nameOffset -lt 0) { Fail "导入 DLL 名称 RVA 无法映射：0x$('{0:X}' -f $nameRva)" }
    $name = Read-AsciiZ $nameOffset
    if (-not [string]::IsNullOrWhiteSpace($name)) { [void]$Imports.Add($name) }
  }
}

# 延迟导入同样可能暴露动态 CRT；Attributes bit0=1 时字段为 RVA。
$DelayDirectory = Get-DataDirectory 13
if ($DelayDirectory.Rva -ne 0 -and $DelayDirectory.Size -ne 0) {
  $delayOffset = Convert-RvaToOffset $DelayDirectory.Rva
  if ($delayOffset -ge 0) {
    for ($i = 0; $i -lt 256; $i++) {
      $descriptor = $delayOffset + ($i * 32)
      if (($descriptor + 32) -gt $BytesLength) { Fail "延迟导入描述符越界" }
      $attributes = Read-U32 $descriptor
      $nameField = Read-U32 ($descriptor + 4)
      if ($attributes -eq 0 -and $nameField -eq 0) { break }
      if (($attributes -band 1) -eq 0) { continue }
      $nameOffset = Convert-RvaToOffset $nameField
      if ($nameOffset -lt 0) { continue }
      $name = Read-AsciiZ $nameOffset
      if (-not [string]::IsNullOrWhiteSpace($name)) { [void]$Imports.Add("$name (delay)") }
    }
  }
}

$ImportList = @($Imports | Sort-Object -Unique)
if ($ImportList.Count -eq 0) { Fail "未解析到任何导入 DLL；拒绝在导入表未知的情况下放行" }

$Violations = @()
foreach ($name in $ImportList) {
  $lower = $name.ToLowerInvariant()
  foreach ($pattern in $ForbiddenImportPatterns) {
    if ($lower.Contains($pattern.ToLowerInvariant())) { $Violations += $name; break }
  }
}
if ($Violations.Count -gt 0) {
  Fail ("产物仍依赖动态 VC/UCRT 运行库：{0}。请使用 +crt-static 重新构建。" -f (($Violations | Sort-Object -Unique) -join ', '))
}

$ResourceDirectory = Get-DataDirectory 2
if ($ResourceDirectory.Rva -eq 0 -or $ResourceDirectory.Size -eq 0) {
  Fail "PE 资源目录为空：产物缺少图标与 VERSIONINFO（检查 rc.exe 是否真正参与链接）"
}
$resourceOffset = Convert-RvaToOffset $ResourceDirectory.Rva
if ($resourceOffset -lt 0) { Fail "资源目录 RVA 无法映射到文件偏移" }
if (($resourceOffset + 16) -gt $BytesLength) { Fail "资源目录头越界" }
$namedEntries = [int](Read-U16 ($resourceOffset + 12))
$idEntries = [int](Read-U16 ($resourceOffset + 14))
$typeIds = @()
for ($i = 0; $i -lt ($namedEntries + $idEntries); $i++) {
  $entry = $resourceOffset + 16 + ($i * 8)
  if (($entry + 8) -gt $BytesLength) { Fail "资源目录项越界" }
  $nameOrId = Read-U32 $entry
  $idValue = [int64]$nameOrId
  if ($idValue -lt 0) { $idValue += 0x100000000 }
  if ($idValue -lt 2147483648) {
    $typeIds += [int]$idValue
  }
}
$typeIds = @($typeIds | Sort-Object -Unique)
if (-not ($typeIds -contains 3)) { Fail "资源目录缺少 RT_ICON(3)：产物无图标" }
if (-not ($typeIds -contains 16)) { Fail "资源目录缺少 RT_VERSION(16)：产物无文件属性版本" }

$VersionInfoChecked = $false
if (-not [string]::IsNullOrWhiteSpace($ExpectedVersion)) {
  if ($env:OS -eq 'Windows_NT') {
    $info = (Get-Item -LiteralPath $Artifact).VersionInfo
    $productVersion = ([string]$info.ProductVersion).Trim()
    $fileVersion = ([string]$info.FileVersion).Trim()
    $matchesExpected = {
      param([string]$Value)
      return $Value -eq $ExpectedVersion -or $Value -eq "$ExpectedVersion.0"
    }
    if (-not (& $matchesExpected $productVersion)) {
      Fail "ProductVersion '$productVersion' 与期望 '$ExpectedVersion' 不一致"
    }
    if (-not (& $matchesExpected $fileVersion)) {
      Fail "FileVersion '$fileVersion' 与期望 '$ExpectedVersion' 不一致"
    }
    if ([string]::IsNullOrWhiteSpace([string]$info.ProductName)) {
      Fail "VERSIONINFO 缺少 ProductName"
    }
    if ([string]::IsNullOrWhiteSpace([string]$info.FileDescription)) {
      Fail "VERSIONINFO 缺少 FileDescription"
    }
    $VersionInfoChecked = $true
  } else {
    Write-Host "  SKIP Windows VersionInfo 字段校验（非 Windows 主机；资源目录已断言）"
  }
}

Write-Host "PASS: PE contract ok ($Artifact)" -ForegroundColor Green
Write-Host ("  machine: AMD64, format: {0}, sections: {1}" -f $(if ($IsPe32Plus) { 'PE32+' } else { 'PE32' }), $SectionCount)
Write-Host ("  imports ({0}): {1}" -f $ImportList.Count, ($ImportList -join ', '))
Write-Host ("  resource types: {0} (RT_ICON=3, RT_VERSION=16)" -f ($typeIds -join ', '))
if ($ExpectedVersion) {
  Write-Host ("  expected version: {0}; VersionInfo fields checked: {1}" -f $ExpectedVersion, $VersionInfoChecked)
}
exit 0

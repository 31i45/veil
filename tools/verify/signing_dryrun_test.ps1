# Executable dry-run tests for the fail-closed signing contract.
#
# Requires PowerShell 7 only: no certificate, signtool.exe, Rust or Inno Setup.
# Run: pwsh -NoProfile -File tools/verify/signing_dryrun_test.ps1
#
# Covered:
#   1. no certificate and no override -> non-zero exit, no signing record;
#   2. -AllowUnsignedBeta -DryRun -> zero exit, unsigned-beta record, artifact untouched;
#   3. ALLOW_UNSIGNED_BETA=1 (environment) -> explicit override also works;
#   4. -CertificatePassword without -CertificatePath -> rejected.

[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$Helper = Join-Path $RepoRoot 'tools\sign_artifact.ps1'
$PwshName = if ($env:OS -eq 'Windows_NT') { 'pwsh.exe' } else { 'pwsh' }
$PwshExe = Join-Path $PSHOME $PwshName
if (-not (Test-Path -LiteralPath $PwshExe -PathType Leaf)) { throw "pwsh executable not found at $PwshExe" }
if (-not (Test-Path -LiteralPath $Helper -PathType Leaf)) { throw "sign_artifact.ps1 not found at $Helper" }

$TempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("veil-signing-test-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $TempRoot | Out-Null
$Artifact = Join-Path $TempRoot 'fake-veil.exe'
$OriginalAllowUnsigned = $env:ALLOW_UNSIGNED_BETA

function Assert-True {
  param([bool]$Condition, [string]$Message)
  if (-not $Condition) { throw "ASSERT FAILED: $Message" }
  Write-Host "  PASS $Message" -ForegroundColor Green
}

function Invoke-Helper {
  param([string[]]$Arguments, [string]$OutputFile)

  $output = & $PwshExe -NoProfile -File $Helper @Arguments 2>&1 | Out-String
  $exitCode = $LASTEXITCODE
  if ($OutputFile) { Set-Content -LiteralPath $OutputFile -Value $output -Encoding utf8 }
  [pscustomobject]@{ ExitCode = $exitCode; Output = $output }
}

function New-FakePe {
  param([string]$Path)

  $bytes = New-Object byte[] 1024
  $bytes[0] = 0x4D
  $bytes[1] = 0x5A
  [BitConverter]::GetBytes([int]0x80).CopyTo($bytes, 0x3C)
  $bytes[0x80] = 0x50
  $bytes[0x81] = 0x45
  $bytes[0x82] = 0x00
  $bytes[0x83] = 0x00
  [BitConverter]::GetBytes([UInt16]0x8664).CopyTo($bytes, 0x84)
  [BitConverter]::GetBytes([UInt16]0x20B).CopyTo($bytes, 0x98)
  [System.IO.File]::WriteAllBytes($Path, $bytes)
}

try {
  New-FakePe -Path $Artifact
  $hashBefore = (Get-FileHash -LiteralPath $Artifact -Algorithm SHA256).Hash.ToLowerInvariant()
  Write-Host "Signing dry-run tests" -ForegroundColor Magenta
  Write-Host "  artifact: $Artifact"

  Write-Host ''
  Write-Host '== 1. missing certificate fails closed ==' -ForegroundColor Cyan
  $env:ALLOW_UNSIGNED_BETA = $null
  $record1 = Join-Path $TempRoot 'missing-cert.json'
  $result1 = Invoke-Helper -Arguments @('-Path', $Artifact, '-DryRun', '-RecordPath', $record1)
  Assert-True ($result1.ExitCode -ne 0) 'missing certificate exits non-zero'
  Assert-True ($result1.Output -match 'SIGNING REQUIRED') 'failure explains the signing requirement'
  Assert-True (-not (Test-Path -LiteralPath $record1)) 'no signing record is produced without approval'

  Write-Host ''
  Write-Host '== 2. explicit unsigned beta dry-run ==' -ForegroundColor Cyan
  $record2 = Join-Path $TempRoot 'unsigned-beta.json'
  $result2 = Invoke-Helper -Arguments @('-Path', $Artifact, '-AllowUnsignedBeta', '-DryRun', '-RecordPath', $record2)
  Assert-True ($result2.ExitCode -eq 0) 'explicit unsigned beta dry-run exits zero'
  Assert-True (Test-Path -LiteralPath $record2) 'unsigned beta signing record was written'
  $signing2 = Get-Content -LiteralPath $record2 -Raw | ConvertFrom-Json
  Assert-True ($signing2.mode -eq 'unsigned-beta') 'record mode is unsigned-beta'
  Assert-True ($signing2.artifact_class -eq 'unsigned-beta') 'record artifact_class is unsigned-beta'
  Assert-True ($signing2.status -eq 'dry-run') 'record status is dry-run'
  Assert-True ($signing2.timestamp_verified -eq $false) 'record does not claim a verified timestamp'
  Assert-True ($signing2.warning -match 'UNSIGNED BETA') 'record carries the UNSIGNED BETA warning'
  Assert-True ($signing2.sha256_after -eq $hashBefore) 'dry-run did not modify the artifact'

  Write-Host ''
  Write-Host '== 3. environment override ALLOW_UNSIGNED_BETA=1 ==' -ForegroundColor Cyan
  $env:ALLOW_UNSIGNED_BETA = '1'
  $record3 = Join-Path $TempRoot 'unsigned-beta-env.json'
  $result3 = Invoke-Helper -Arguments @('-Path', $Artifact, '-DryRun', '-RecordPath', $record3)
  Assert-True ($result3.ExitCode -eq 0) 'environment override is accepted'
  $signing3 = Get-Content -LiteralPath $record3 -Raw | ConvertFrom-Json
  Assert-True ($signing3.allow_unsigned_beta -eq $true) 'record marks allow_unsigned_beta=true'
  $env:ALLOW_UNSIGNED_BETA = $null

  Write-Host ''
  Write-Host '== 4. password without certificate path is rejected ==' -ForegroundColor Cyan
  $record4 = Join-Path $TempRoot 'password-without-path.json'
  $result4 = Invoke-Helper -Arguments @('-Path', $Artifact, '-CertificatePassword', 'not-a-real-secret', '-DryRun', '-RecordPath', $record4)
  Assert-True ($result4.ExitCode -ne 0) 'password without PFX exits non-zero'
  Assert-True (-not (Test-Path -LiteralPath $record4)) 'no record is written for an invalid signing request'

  Write-Host ''
  Write-Host 'All signing dry-run tests passed.' -ForegroundColor Green
  exit 0
} finally {
  $env:ALLOW_UNSIGNED_BETA = $OriginalAllowUnsigned
  if (Test-Path -LiteralPath $TempRoot) {
    Remove-Item -LiteralPath $TempRoot -Recurse -Force -ErrorAction SilentlyContinue
  }
}

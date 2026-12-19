# Shared Authenticode signing helpers for Veil release tooling.
# Dot-source this file; it never prints or persists certificate passwords.
#
# Trust model:
#   - A release artifact must be Authenticode-signed and RFC3161-timestamped.
#   - Missing signing material is a hard failure unless the caller explicitly
#     opts into an unsigned beta build via -AllowUnsignedBeta / ALLOW_UNSIGNED_BETA=1.
#   - PFX files are imported into Cert:\CurrentUser\My only for the duration of
#     the operation; the private key never reaches a command line or log.

function Test-VeilUnsignedBetaAllowed {
  param([switch]$AllowUnsignedBeta)

  if ($AllowUnsignedBeta) { return $true }
  return ($env:ALLOW_UNSIGNED_BETA -match '^(1|true|yes)$')
}

function Resolve-VeilSignTool {
  param([switch]$Optional)

  $command = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($command) { return $command.Source }

  $sdkRoot = ${env:ProgramFiles(x86)}
  if (-not [string]::IsNullOrWhiteSpace($sdkRoot)) {
    $sdkBin = Join-Path $sdkRoot 'Windows Kits\10\bin'
    if (Test-Path -LiteralPath $sdkBin) {
      $candidate = Get-ChildItem -LiteralPath $sdkBin -Filter signtool.exe -File -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\' } |
        Sort-Object FullName -Descending |
        Select-Object -First 1
      if ($candidate) { return $candidate.FullName }
    }
  }

  if ($Optional) { return $null }
  throw 'signtool.exe was not found. Install the Windows SDK or run on a Windows runner with signing support.'
}

function Get-VeilCodeSigningEkuOid {
  return '1.3.6.1.5.5.7.3.3'
}

function Test-VeilCertificateUsable {
  param(
    [Parameter(Mandatory)] $Certificate,
    [string]$Description = 'signing certificate'
  )

  if (-not $Certificate.HasPrivateKey) {
    throw "$Description has no private key in the current user certificate store."
  }
  $notAfter = $Certificate.NotAfter.ToUniversalTime()
  if ($notAfter -le [DateTime]::UtcNow) {
    throw "$Description expired at $($notAfter.ToString('o'))."
  }
  $ekuOid = Get-VeilCodeSigningEkuOid
  $eku = @($Certificate.EnhancedKeyUsageList | ForEach-Object { $_.ObjectId.Value })
  if ($eku.Count -gt 0 -and $eku -notcontains $ekuOid) {
    throw "$Description does not carry the Code Signing EKU ($ekuOid)."
  }
}

function New-VeilCertificateRecord {
  param([Parameter(Mandatory)] $Certificate)

  return [pscustomobject]@{
    Thumbprint = $Certificate.Thumbprint
    Subject    = $Certificate.Subject
    Issuer     = $Certificate.Issuer
    NotAfter   = $Certificate.NotAfter.ToUniversalTime().ToString('o')
    Imported   = $false
  }
}

function Get-VeilSigningCertificate {
  param([Parameter(Mandatory)][string]$Thumbprint)

  $normalized = ($Thumbprint -replace '\s', '').ToUpperInvariant()
  if ($normalized -notmatch '^[0-9A-F]{40}$') {
    throw 'CertificateThumbprint must be a 40-character SHA-1 hex thumbprint.'
  }
  if (-not (Get-Command Get-Item -ErrorAction SilentlyContinue)) {
    throw 'certificate store access is unavailable in this environment.'
  }
  $storePath = "Cert:\CurrentUser\My\$normalized"
  $certificate = Get-Item -LiteralPath $storePath -ErrorAction SilentlyContinue
  if (-not $certificate) {
    $certificate = Get-ChildItem -Path 'Cert:\CurrentUser\My' -ErrorAction SilentlyContinue |
      Where-Object { $_.Thumbprint -eq $normalized } |
      Select-Object -First 1
  }
  if (-not $certificate) {
    throw "No certificate with thumbprint $normalized was found in Cert:\CurrentUser\My."
  }
  Test-VeilCertificateUsable -Certificate $certificate
  return New-VeilCertificateRecord -Certificate $certificate
}

function Import-VeilSigningCertificate {
  param(
    [Parameter(Mandatory)][string]$Path,
    [string]$Password
  )

  if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    throw "signing certificate PFX was not found: $Path"
  }
  if (-not (Get-Command Import-PfxCertificate -ErrorAction SilentlyContinue)) {
    throw 'Import-PfxCertificate is unavailable; PFX signing requires Windows PowerShell 7 on Windows.'
  }

  $importParameters = @{
    FilePath           = (Resolve-Path -LiteralPath $Path -ErrorAction Stop).Path
    CertStoreLocation  = 'Cert:\CurrentUser\My'
    ErrorAction        = 'Stop'
  }
  if (-not [string]::IsNullOrEmpty($Password)) {
    $importParameters.Password = ConvertTo-SecureString -String $Password -AsPlainText -Force
  }

  $imported = @(Import-PfxCertificate @importParameters)
  $ekuOid = Get-VeilCodeSigningEkuOid
  $usable = @($imported | Where-Object {
    $_.HasPrivateKey -and
    @($_.EnhancedKeyUsageList | ForEach-Object { $_.ObjectId.Value }) -contains $ekuOid
  } | Sort-Object NotAfter -Descending)

  if ($usable.Count -eq 0) {
    Remove-VeilSigningCertificate -Thumbprint @($imported | ForEach-Object { $_.Thumbprint })
    throw 'the PFX contains no unexpired code-signing certificate with a private key.'
  }
  try {
    Test-VeilCertificateUsable -Certificate $usable[0]
  } catch {
    Remove-VeilSigningCertificate -Thumbprint @($imported | ForEach-Object { $_.Thumbprint })
    throw
  }

  $record = New-VeilCertificateRecord -Certificate $usable[0]
  $record.Imported = $true
  return [pscustomobject]@{
    Certificate            = $record
    ImportedThumbprints    = @($imported | ForEach-Object { $_.Thumbprint })
  }
}

function Remove-VeilSigningCertificate {
  param([string[]]$Thumbprint)

  foreach ($item in @($Thumbprint)) {
    if ([string]::IsNullOrWhiteSpace($item)) { continue }
    $normalized = ($item -replace '\s', '').ToUpperInvariant()
    Remove-Item -LiteralPath "Cert:\CurrentUser\My\$normalized" -Force -ErrorAction SilentlyContinue
  }
}

function Get-VeilFileSha256 {
  param([Parameter(Mandatory)][string]$Path)

  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-VeilPeInfo {
  param([Parameter(Mandatory)][string]$Path)

  $resolved = (Resolve-Path -LiteralPath $Path -ErrorAction Stop).Path
  $bytes = [System.IO.File]::ReadAllBytes($resolved)
  if ($bytes.Length -lt 0x40 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
    throw "artifact is not a PE file: missing MZ header ($resolved)"
  }
  $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
  if ($peOffset -lt 0 -or ($peOffset + 6) -gt $bytes.Length) {
    throw "artifact is not a PE file: invalid e_lfanew ($resolved)"
  }
  if ($bytes[$peOffset] -ne 0x50 -or $bytes[$peOffset + 1] -ne 0x45 -or
      $bytes[$peOffset + 2] -ne 0x00 -or $bytes[$peOffset + 3] -ne 0x00) {
    throw "artifact is not a PE file: missing PE signature ($resolved)"
  }
  $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
  $machineName = switch ($machine) {
    0x8664 { 'AMD64' }
    0x014C { 'I386' }
    0xAA64 { 'ARM64' }
    0x01C0 { 'ARM' }
    default { ('0x{0:X4}' -f $machine) }
  }
  $format = 'unknown'
  if (($peOffset + 26) -le $bytes.Length) {
    $magic = [BitConverter]::ToUInt16($bytes, $peOffset + 24)
    $format = switch ($magic) {
      0x010B { 'PE32' }
      0x020B { 'PE32+' }
      default { 'unknown' }
    }
  }
  return [pscustomobject]@{
    Machine = $machineName
    Format  = $format
  }
}

function Invoke-VeilAuthenticodeSign {
  param(
    [Parameter(Mandatory)][string]$Path,
    [Parameter(Mandatory)][string]$Thumbprint,
    [Parameter(Mandatory)][string]$SignToolExe,
    [Parameter(Mandatory)][string]$TimestampUrl
  )

  # Thumbprint-based signing keeps the private key and password out of argv.
  & $SignToolExe sign /sha1 $Thumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 /v $Path | Out-Host
  if ($LASTEXITCODE -ne 0) {
    throw "signtool sign failed with exit $LASTEXITCODE"
  }
}

function Assert-VeilAuthenticodeSignature {
  param(
    [Parameter(Mandatory)][string]$Path,
    [Parameter(Mandatory)][string]$SignToolExe,
    [Parameter(Mandatory)][string]$TimestampUrl,
    [string]$ExpectedThumbprint
  )

  if (-not (Get-Command Get-AuthenticodeSignature -ErrorAction SilentlyContinue)) {
    throw 'Get-AuthenticodeSignature is unavailable; signature verification requires Windows.'
  }

  $verifyOutput = @(& $SignToolExe verify /pa /all /v $Path 2>&1)
  $verifyExit = $LASTEXITCODE
  $verifyOutput | Out-Host
  if ($verifyExit -ne 0) {
    throw "signtool verify failed with exit $verifyExit"
  }
  $verifyText = $verifyOutput -join "`n"
  if ($verifyText -notmatch '(?i)The signature is timestamped:' -or
      $verifyText -notmatch '(?i)Timestamp Verified by:') {
    throw 'RFC3161 timestamp evidence is missing or was not verified by signtool.'
  }

  $signature = Get-AuthenticodeSignature -LiteralPath $Path
  if (-not $signature -or $signature.Status -ne 'Valid') {
    $status = if ($signature) { $signature.Status } else { 'missing' }
    throw "Authenticode status is $status after signing; expected Valid."
  }
  $signer = $signature.SignerCertificate
  if (-not $signer) {
    throw 'signature verified but no signer certificate is available.'
  }
  if (-not [string]::IsNullOrWhiteSpace($ExpectedThumbprint)) {
    $expected = ($ExpectedThumbprint -replace '\s', '').ToUpperInvariant()
    $actual = ($signer.Thumbprint -replace '\s', '').ToUpperInvariant()
    if ($actual -ne $expected) {
      throw "signer thumbprint $actual does not match the configured certificate $expected."
    }
  }

  return [pscustomobject]@{
    Status            = [string]$signature.Status
    SignerSubject     = $signer.Subject
    SignerIssuer      = $signer.Issuer
    SignerThumbprint  = $signer.Thumbprint
    CertNotAfter      = $signer.NotAfter.ToUniversalTime().ToString('o')
    TimestampVerified = $true
    TimestampUrl      = $TimestampUrl
    SignToolExe       = $SignToolExe
    Verification      = 'signtool verify /pa /all + Get-AuthenticodeSignature'
  }
}

function Write-VeilJsonFile {
  param(
    [Parameter(Mandatory)][string]$Path,
    [Parameter(Mandatory)] $Object
  )

  $parent = Split-Path -Parent $Path
  if (-not [string]::IsNullOrWhiteSpace($parent)) {
    New-Item -ItemType Directory -Force -Path $parent -ErrorAction Stop | Out-Null
  }
  $json = ($Object | ConvertTo-Json -Depth 10) -replace "`r`n", "`n"
  [System.IO.File]::WriteAllText($Path, $json + "`n", [System.Text.UTF8Encoding]::new($false))
}

# Signs a single release artifact and emits a machine-readable signing record.
#
# Default behaviour is fail-closed: without a certificate (PFX or certificate-store
# thumbprint) this script exits non-zero. An unsigned beta build is possible only
# when explicitly requested with -AllowUnsignedBeta or ALLOW_UNSIGNED_BETA=1.
#
# Usage:
#   pwsh -NoProfile -File tools/sign_artifact.ps1 -Path target/release/veil.exe `
#     -CertificatePath $env:RUNNER_TEMP\veil-signing.pfx -CertificatePassword $env:VEIL_SIGNING_CERTIFICATE_PASSWORD
#
#   # No certificate required: validates configuration and prints the record without signing.
#   pwsh -NoProfile -File tools/sign_artifact.ps1 -Path target/release/veil.exe -DryRun
#
# The record never contains certificate passwords or private key material.

[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$Path,
  [string]$CertificatePath,
  [string]$CertificatePassword,
  [string]$CertificateThumbprint,
  [string]$TimestampUrl = 'http://timestamp.digicert.com',
  [switch]$AllowUnsignedBeta,
  [string]$RecordPath,
  [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. (Join-Path $PSScriptRoot 'signing.ps1')

function Write-Step($text) { Write-Host ''; Write-Host "== $text ==" -ForegroundColor Cyan }
function Write-OK($text)   { Write-Host "  OK  $text" -ForegroundColor Green }
function Write-Warn($text) { Write-Host "  WARN $text" -ForegroundColor Yellow }

$ArtifactPath = (Resolve-Path -LiteralPath $Path -ErrorAction Stop).Path
$HasPfx = -not [string]::IsNullOrWhiteSpace($CertificatePath)
$HasThumbprint = -not [string]::IsNullOrWhiteSpace($CertificateThumbprint)
$AllowUnsigned = Test-VeilUnsignedBetaAllowed -AllowUnsignedBeta:$AllowUnsignedBeta

# CI passes the PFX password through the environment so it never appears in argv.
if ($HasPfx -and -not $PSBoundParameters.ContainsKey('CertificatePassword') -and
    -not [string]::IsNullOrEmpty($env:VEIL_SIGNING_CERTIFICATE_PASSWORD)) {
  $CertificatePassword = $env:VEIL_SIGNING_CERTIFICATE_PASSWORD
}

if ($HasPfx -and $HasThumbprint) {
  throw 'Supply either CertificateThumbprint or CertificatePath, not both.'
}
if ($PSBoundParameters.ContainsKey('CertificatePassword') -and -not $HasPfx) {
  throw 'CertificatePassword requires CertificatePath.'
}
if ([string]::IsNullOrWhiteSpace($TimestampUrl)) {
  throw 'TimestampUrl must not be empty when signing.'
}

$Mode = if ($HasPfx -or $HasThumbprint) {
  'signed'
} elseif ($AllowUnsigned) {
  'unsigned-beta'
} else {
  throw 'SIGNING REQUIRED: no signing certificate was supplied. Set ALLOW_UNSIGNED_BETA=1 (or pass -AllowUnsignedBeta) to build an explicitly unsigned beta artifact.'
}

if ([string]::IsNullOrWhiteSpace($RecordPath)) {
  $RecordPath = "$ArtifactPath.signing.json"
} elseif (-not [System.IO.Path]::IsPathRooted($RecordPath)) {
  $RecordPath = [System.IO.Path]::GetFullPath((Join-Path (Get-Location).Path $RecordPath))
}

$Artifact = Get-Item -LiteralPath $ArtifactPath -ErrorAction Stop
$Sha256Before = Get-VeilFileSha256 -Path $ArtifactPath
$PeBefore = Get-VeilPeInfo -Path $ArtifactPath

$Record = [ordered]@{
  schema_version          = 1
  artifact                = $ArtifactPath
  artifact_name           = $Artifact.Name
  mode                    = $Mode
  status                  = 'pending'
  artifact_class          = $Mode
  signing_required        = $true
  allow_unsigned_beta     = $AllowUnsigned
  certificate_source      = if ($HasThumbprint) { 'certificate-store' } elseif ($HasPfx) { 'pfx' } else { 'none' }
  sign_tool               = $null
  signer_subject          = $null
  signer_issuer           = $null
  signer_thumbprint       = $null
  cert_not_after          = $null
  timestamp_url           = $TimestampUrl
  timestamp_verified      = $false
  signature_status        = 'not_performed'
  signature_validation    = 'not_performed'
  verification_method     = 'none'
  pe_machine              = $PeBefore.Machine
  pe_format               = $PeBefore.Format
  size_bytes              = $Artifact.Length
  sha256_before           = $Sha256Before
  sha256_after            = $null
  dry_run                 = [bool]$DryRun
  warning                 = $null
  recorded_at             = [DateTimeOffset]::UtcNow.ToString('o')
}

Write-Host "Sign artifact: $ArtifactPath" -ForegroundColor Magenta
Write-Host "  mode: $Mode; PE: $($PeBefore.Machine)/$($PeBefore.Format); SHA-256: $Sha256Before"

if ($Mode -eq 'signed') {
  Write-Step 'resolve signing material'
  $ImportedThumbprints = @()
  try {
    if ($HasThumbprint) {
      $Certificate = Get-VeilSigningCertificate -Thumbprint $CertificateThumbprint
    } else {
      $Import = Import-VeilSigningCertificate -Path $CertificatePath -Password $CertificatePassword
      $Certificate = $Import.Certificate
      $ImportedThumbprints = @($Import.ImportedThumbprints)
    }
    $SignToolExe = Resolve-VeilSignTool -Optional:$DryRun
    if (-not $DryRun -and -not $SignToolExe) {
      throw 'signtool.exe was not found; cannot sign a release artifact.'
    }
    $Record.sign_tool = $SignToolExe
    $Record.signer_subject = $Certificate.Subject
    $Record.signer_issuer = $Certificate.Issuer
    $Record.signer_thumbprint = $Certificate.Thumbprint
    $Record.cert_not_after = $Certificate.NotAfter
    Write-OK "certificate: $($Certificate.Subject)"
    Write-OK "thumbprint: $($Certificate.Thumbprint); expires $($Certificate.NotAfter)"
    if ($SignToolExe) { Write-OK "signtool: $SignToolExe" } else { Write-Warn 'signtool not found (dry-run only)' }

    if ($DryRun) {
      $Record.status = 'dry-run'
      $Record.signature_validation = 'planned'
      $Record.verification_method = 'dry-run: certificate and signtool resolved; no signature applied'
      Write-OK 'dry-run: signing plan validated; artifact was not modified'
    } else {
      Write-Step 'sign + verify'
      Invoke-VeilAuthenticodeSign -Path $ArtifactPath -Thumbprint $Certificate.Thumbprint -SignToolExe $SignToolExe -TimestampUrl $TimestampUrl
      $Verification = Assert-VeilAuthenticodeSignature -Path $ArtifactPath -SignToolExe $SignToolExe -TimestampUrl $TimestampUrl -ExpectedThumbprint $Certificate.Thumbprint
      $PeAfter = Get-VeilPeInfo -Path $ArtifactPath
      if ($PeAfter.Machine -ne $PeBefore.Machine -or $PeAfter.Format -ne $PeBefore.Format) {
        throw "PE identity changed while signing: $($PeBefore.Machine)/$($PeBefore.Format) -> $($PeAfter.Machine)/$($PeAfter.Format)"
      }
      $Record.status = 'signed'
      $Record.signature_status = $Verification.Status
      $Record.signature_validation = 'passed'
      $Record.timestamp_verified = $Verification.TimestampVerified
      $Record.verification_method = $Verification.Verification
      $Record.sha256_after = Get-VeilFileSha256 -Path $ArtifactPath
      $Record.size_bytes = (Get-Item -LiteralPath $ArtifactPath).Length
      Write-OK "signature status: $($Verification.Status); timestamp verified: $($Verification.TimestampVerified)"
      Write-OK "post-sign SHA-256: $($Record.sha256_after)"
    }
  } finally {
    if ($ImportedThumbprints.Count -gt 0) {
      Remove-VeilSigningCertificate -Thumbprint $ImportedThumbprints
    }
  }
} else {
  Write-Step 'unsigned beta'
  $Record.status = if ($DryRun) { 'dry-run' } else { 'unsigned-beta' }
  $Record.signature_status = 'NotSigned'
  $Record.timestamp_url = $null
  $Record.signature_validation = if ($DryRun) { 'planned' } else { 'not_signed' }
  $Record.verification_method = 'none (unsigned beta override)'
  $Record.sha256_after = $Sha256Before
  $Record.warning = 'UNSIGNED BETA: this artifact has no Authenticode signature and must not be published as a release.'
  Write-Warn 'ALLOW_UNSIGNED_BETA is active: producing an explicitly UNSIGNED beta artifact.'
  Write-Warn 'Derived artifact names and release notes must carry UNSIGNED-BETA; publishing is blocked.'
  if ($DryRun) { Write-OK 'dry-run: unsigned beta plan validated; artifact was not modified' }
}

Write-VeilJsonFile -Path $RecordPath -Object $Record
Write-Host ''
Write-Host "signing record: $RecordPath" -ForegroundColor Green
Write-Host "  status: $($Record.status); artifact_class: $($Record.artifact_class); sha256: $($Record.sha256_after)"
exit 0

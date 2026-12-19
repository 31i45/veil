# Builds veil-setup-<version>.exe from a verified release bundle.
#
# Authenticode is mandatory by default: pass -CertificatePath/-CertificatePassword
# or -CertificateThumbprint. The sign tool is configured on the ISCC command line
# so Inno Setup signs the setup, the uninstaller and temporary setup copies during
# compilation (SignTool + SignedUninstaller). Without a certificate the build
# fails unless -AllowUnsignedBeta (or ALLOW_UNSIGNED_BETA=1) is set; the setup is
# then named ...-UNSIGNED-BETA.exe and recorded as not publishable.
#
# A self-signed certificate is trusted only by machines that explicitly trust it
# and is not a production trust anchor.

param(
  [string]$Version,
  [string]$BundleRoot,
  [string]$OutputDirectory,
  [string]$ISCCPath = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
  [string]$CertificatePath,
  [string]$CertificatePassword,
  [string]$CertificateThumbprint,
  [string]$TimestampUrl = 'http://timestamp.digicert.com',
  [switch]$AllowUnsignedBeta
)

$ErrorActionPreference = 'Stop'
# 原生命令统一由 $LASTEXITCODE 判定；不让 PowerShell 的 ErrorActionPreference 改写其失败语义。
$PSNativeCommandUseErrorActionPreference = $false
$RepoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $RepoRoot
. (Join-Path $PSScriptRoot 'signing.ps1')

$script:ImportedSigningThumbprints = @()
$HasCertificatePath = -not [string]::IsNullOrWhiteSpace($CertificatePath)
$HasCertificateThumbprint = -not [string]::IsNullOrWhiteSpace($CertificateThumbprint)
# CI passes the PFX password through the environment so it never appears in argv.
if ($HasCertificatePath -and -not $PSBoundParameters.ContainsKey('CertificatePassword') -and
    -not [string]::IsNullOrEmpty($env:VEIL_SIGNING_CERTIFICATE_PASSWORD)) {
  $CertificatePassword = $env:VEIL_SIGNING_CERTIFICATE_PASSWORD
}
$SigningRequested = $HasCertificatePath -or $HasCertificateThumbprint
$AllowUnsigned = Test-VeilUnsignedBetaAllowed -AllowUnsignedBeta:$AllowUnsignedBeta
$ArtifactSuffix = if ($SigningRequested) { '' } else { '-UNSIGNED-BETA' }
$VersionDescription = if ($SigningRequested) { 'Veil Setup' } else { 'Veil Setup (UNSIGNED BETA)' }

if (-not $Version) {
  $VersionMatch = Select-String -Path (Join-Path $RepoRoot 'Cargo.toml') -Pattern '^version = "([^"]+)"' | Select-Object -First 1
  if (-not $VersionMatch) { throw 'Could not read the workspace version from Cargo.toml' }
  $Version = $VersionMatch.Matches.Groups[1].Value
}
if (-not $BundleRoot) { $BundleRoot = Join-Path $RepoRoot 'release-bundle' }
if (-not $OutputDirectory) { $OutputDirectory = $BundleRoot }
$BundleRoot = [System.IO.Path]::GetFullPath($BundleRoot)
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
$SetupPath = Join-Path $OutputDirectory "veil-setup-$Version$ArtifactSuffix.exe"
$SetupChecksumPath = "$SetupPath.sha256"

function Write-Step($n, $desc) { Write-Host ''; Write-Host "== Step $n ($desc) ==" -ForegroundColor Cyan }
function Write-OK($msg)     { Write-Host "  OK  $msg" -ForegroundColor Green }
function Write-Warn($msg)   { Write-Host "  WARN $msg" -ForegroundColor Yellow }

function Remove-TargetArtifacts {
  foreach ($Path in @($SetupPath, $SetupChecksumPath)) {
    if ($Path -and (Test-Path -LiteralPath $Path -PathType Leaf)) {
      Remove-Item -LiteralPath $Path -Force -ErrorAction Stop
    }
  }
}

function Remove-ImportedSigningCertificates {
  if ($script:ImportedSigningThumbprints -and $script:ImportedSigningThumbprints.Count -gt 0) {
    Remove-VeilSigningCertificate -Thumbprint $script:ImportedSigningThumbprints
    $script:ImportedSigningThumbprints = @()
  }
}

function Write-Fail($msg) {
  try { Remove-TargetArtifacts } catch { Write-Warn "could not clean setup artifacts: $($_.Exception.Message)" }
  try { Remove-ImportedSigningCertificates } catch { Write-Warn "could not remove imported signing certificate: $($_.Exception.Message)" }
  Write-Host "  FAIL $msg" -ForegroundColor Red
  exit 1
}

trap {
  Write-Fail $_.Exception.Message
}

if ($HasCertificatePath -and $HasCertificateThumbprint) {
  Write-Fail 'Supply either CertificateThumbprint or CertificatePath, not both'
}
if ($PSBoundParameters.ContainsKey('CertificatePassword') -and -not $HasCertificatePath) {
  Write-Fail 'CertificatePassword requires CertificatePath'
}
if (-not $SigningRequested -and -not $AllowUnsigned) {
  Write-Fail 'SIGNING REQUIRED: no signing certificate supplied. Pass -CertificatePath/-CertificateThumbprint, or set ALLOW_UNSIGNED_BETA=1 for an explicitly unsigned beta setup.'
}
if ([string]::IsNullOrWhiteSpace($TimestampUrl) -and $SigningRequested) {
  Write-Fail 'TimestampUrl must not be empty when signing'
}

# 清理本次目标的陈旧产物；输入 bundle 内的 exe、sidecar 和发布记录绝不改写。
Remove-TargetArtifacts
if ($Version -notmatch '^\d+(?:\.\d+){0,3}$') {
  Write-Fail "Version must contain one to four numeric components for Inno Setup: '$Version'"
}

$BundleDir = Join-Path $BundleRoot "veil-v$Version"
$ExePath = Join-Path $BundleDir 'veil.exe'
$ChecksumPath = Join-Path $BundleDir 'veil.exe.sha256'
$RecordPath = Join-Path $BundleDir 'release-record.json'
$ScriptPath = Join-Path $RepoRoot 'installer\veil.iss'

Write-Host "Veil Installer v$Version" -ForegroundColor Magenta
Write-Host "Bundle: $BundleDir"
Write-Host "Output: $OutputDirectory"
if ($SigningRequested) {
  Write-Host "Signing: Authenticode + RFC3161 (setup + uninstaller)"
} else {
  Write-Warn 'UNSIGNED BETA: ALLOW_UNSIGNED_BETA is active; output will carry the UNSIGNED-BETA suffix'
}

Write-Step 1 'validate verified release bundle'
$RequiredBundleFiles = @('veil.exe', 'veil.exe.sha256', 'release-record.json')
foreach ($RelativePath in $RequiredBundleFiles) {
  if (-not (Test-Path -LiteralPath (Join-Path $BundleDir $RelativePath) -PathType Leaf)) {
    Write-Fail "required bundle file is missing: $RelativePath"
  }
}
$RequiredSourceFiles = @(
  'LICENSE',
  'THIRD-PARTY-LICENSES.md',
  'PRIVACY.md',
  'SECURITY.md',
  'SUPPORT.md',
  'icons\veil.ico'
)
foreach ($RelativePath in $RequiredSourceFiles) {
  if (-not (Test-Path -LiteralPath (Join-Path $RepoRoot $RelativePath) -PathType Leaf)) {
    Write-Fail "required installer source file is missing: $RelativePath"
  }
}
# 合规文档随包取自仓库根目录；bundle 中已有同名副本时必须逐字节一致，
# 避免仓库文档与已验证发布产物漂移后被静默打进安装包。
foreach ($RelativePath in @('LICENSE', 'THIRD-PARTY-LICENSES.md', 'PRIVACY.md', 'SECURITY.md', 'SUPPORT.md')) {
  $BundleDoc = Join-Path $BundleDir $RelativePath
  if (-not (Test-Path -LiteralPath $BundleDoc -PathType Leaf)) { continue }
  $RepoHash = (Get-FileHash -LiteralPath (Join-Path $RepoRoot $RelativePath) -Algorithm SHA256).Hash
  $BundleHash = (Get-FileHash -LiteralPath $BundleDoc -Algorithm SHA256).Hash
  if ($RepoHash -cne $BundleHash) {
    Write-Fail "compliance document differs from verified bundle: $RelativePath"
  }
}

$ReleaseRecord = Get-Content -LiteralPath $RecordPath -Raw | ConvertFrom-Json
$RecordArtifactClass = [string]$ReleaseRecord.artifact_class
$RecordSigningStatus = [string]$ReleaseRecord.signing.status
if ([string]$ReleaseRecord.version -cne $Version) {
  Write-Fail "release record version '$($ReleaseRecord.version)' does not match expected '$Version'"
}
if ($SigningRequested) {
  if ($RecordArtifactClass -ne 'signed' -or $RecordSigningStatus -ne 'signed') {
    Write-Fail "release record does not describe a signed artifact: artifact_class='$RecordArtifactClass', signing.status='$RecordSigningStatus'"
  }
  if ($ReleaseRecord.status -ne 'passed' -or $ReleaseRecord.release_ready -ne $true) {
    Write-Fail "release record is not ready: status=$($ReleaseRecord.status), release_ready=$($ReleaseRecord.release_ready)"
  }
} else {
  if ($RecordArtifactClass -ne 'unsigned-beta' -or $RecordSigningStatus -ne 'unsigned-beta') {
    Write-Fail "unsigned beta build requires an unsigned-beta release record: artifact_class='$RecordArtifactClass', signing.status='$RecordSigningStatus'"
  }
  if ($ReleaseRecord.status -ne 'passed') {
    Write-Fail "release record did not pass build gates: status=$($ReleaseRecord.status)"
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
$RecordHash = ([string]$ReleaseRecord.sha256).ToLowerInvariant()
if ($RecordHash -notmatch '^[0-9a-f]{64}$') {
  Write-Fail 'release record sha256 is missing or invalid'
}
if ($ActualHash -cne $SidecarHash -or $ActualHash -cne $RecordHash) {
  Write-Fail "SHA-256 mismatch: exe=$ActualHash, sidecar=$SidecarHash, record=$RecordHash"
}
Write-OK "release record matches mode '$RecordArtifactClass'; version/ProductVersion=$Version"
Write-OK "verified veil.exe SHA-256: $ActualHash"

Write-Step 2 'prepare payload signature evidence and compile installer'
if ($SigningRequested) {
  if ($HasCertificateThumbprint) {
    $Signing = Get-VeilSigningCertificate -Thumbprint $CertificateThumbprint
  } else {
    $Import = Import-VeilSigningCertificate -Path $CertificatePath -Password $CertificatePassword
    $Signing = $Import.Certificate
    $script:ImportedSigningThumbprints = @($Import.ImportedThumbprints)
  }
  $SignToolExe = Resolve-VeilSignTool
  Write-OK "certificate: $($Signing.Subject)"
  Write-OK "thumbprint: $($Signing.Thumbprint); expires $($Signing.NotAfter)"
  Write-OK "signtool: $SignToolExe"

  $PayloadSignature = Get-AuthenticodeSignature -LiteralPath $ExePath
  if ($PayloadSignature.Status -ne 'Valid') {
    Write-Fail "bundle payload veil.exe is not validly Authenticode-signed (status=$($PayloadSignature.Status)); refusing to wrap an unsigned payload in a signed setup"
  }
  $PayloadThumbprint = if ($PayloadSignature.SignerCertificate) { $PayloadSignature.SignerCertificate.Thumbprint } else { '' }
  if ($PayloadThumbprint -ne $Signing.Thumbprint) {
    Write-Fail "payload veil.exe signer ($PayloadThumbprint) does not match the configured certificate ($($Signing.Thumbprint))"
  }
  Write-OK "payload veil.exe signature valid and matches the configured certificate"
} else {
  $PayloadSignature = Get-AuthenticodeSignature -LiteralPath $ExePath
  if ($PayloadSignature.Status -ne 'NotSigned') {
    Write-Fail "unsigned beta payload is unexpectedly signed (status=$($PayloadSignature.Status)); refusing to mislabel a signed artifact as UNSIGNED-BETA"
  }
  Write-Warn 'payload veil.exe is unsigned (UNSIGNED BETA)'
}

if (-not (Test-Path -LiteralPath $ScriptPath -PathType Leaf)) {
  Write-Fail "installer script is missing: $ScriptPath"
}
if (-not (Test-Path -LiteralPath $ISCCPath -PathType Leaf)) {
  Write-Fail "ISCC was not found: $ISCCPath"
}
$ISCCPath = (Resolve-Path -LiteralPath $ISCCPath -ErrorAction Stop).Path
New-Item -ItemType Directory -Force -Path $OutputDirectory -ErrorAction Stop | Out-Null
$IsccArguments = @('/Qp', '--no-ide-signtools')
if ($SigningRequested) {
  # $f is an Inno Setup placeholder and must stay literal for ISCC.
  # $q becomes a quote so the SDK path survives spaces in "Program Files (x86)".
  $SignToolCommand = ('$q{0}$q sign /sha1 {1} /fd SHA256 /tr {2} /td SHA256 $f' -f $SignToolExe, $Signing.Thumbprint, $TimestampUrl)
  $IsccArguments += @("--signtool=veil=$SignToolCommand", '/DSigningToolName=veil', '/DSignUninstaller=yes')
} else {
  $IsccArguments += @('--no-signing')
}
$IsccArguments += @(
  "/DAppVersion=$Version",
  "/DVersionDescription=$VersionDescription",
  "/DBundleDir=$BundleDir",
  "/DRepoRoot=$RepoRoot",
  "/DOutputDirectory=$OutputDirectory"
)
if (-not [string]::IsNullOrEmpty($ArtifactSuffix)) {
  $IsccArguments += "/DArtifactSuffix=$ArtifactSuffix"
}
$IsccArguments += $ScriptPath
$IsccOutput = @(& $ISCCPath @IsccArguments 2>&1)
$IsccExit = $LASTEXITCODE
$IsccOutput | Out-Host
if ($IsccExit -ne 0) {
  Write-Fail "ISCC failed with exit $IsccExit"
}
if (-not (Test-Path -LiteralPath $SetupPath -PathType Leaf)) {
  Write-Fail "ISCC succeeded but did not create $SetupPath"
}

$Setup = Get-Item -LiteralPath $SetupPath -ErrorAction Stop
$SetupProductVersion = ([string]$Setup.VersionInfo.ProductVersion).Trim()
if ($SetupProductVersion -cne $Version) {
  Write-Fail "setup ProductVersion '$SetupProductVersion' does not match expected '$Version'"
}
Write-OK "setup compiled with ProductVersion $SetupProductVersion ($($Setup.Length) bytes)"

Write-Step 3 'verify setup Authenticode, timestamp and PE identity'
if ($SigningRequested) {
  $SetupSignature = Assert-VeilAuthenticodeSignature -Path $SetupPath -SignToolExe $SignToolExe -TimestampUrl $TimestampUrl -ExpectedThumbprint $Signing.Thumbprint
  $SetupPe = Get-VeilPeInfo -Path $SetupPath
  if ($SetupPe.Machine -ne 'AMD64') {
    Write-Fail "setup PE machine is $($SetupPe.Machine); expected AMD64"
  }
  Write-OK "setup Authenticode status: $($SetupSignature.Status)"
  Write-OK "signer subject: $($SetupSignature.SignerSubject)"
  Write-OK "signer thumbprint: $($SetupSignature.SignerThumbprint)"
  Write-OK "timestamp verified: $($SetupSignature.TimestampVerified)"
  Write-OK "setup PE: $($SetupPe.Machine)/$($SetupPe.Format)"
  $UninstallerEvidence = 'signed-during-compile (SignTool + SignedUninstaller=yes)'
  Write-OK 'uninstaller signed during compilation by Inno Setup using the same SignTool'
  Write-Warn 'Signed setup is trusted only when the certificate chains to a trusted root; a self-signed certificate is not a production trust anchor'
} else {
  $SetupSignature = Get-AuthenticodeSignature -LiteralPath $SetupPath
  if ($SetupSignature.Status -ne 'NotSigned') {
    Write-Fail "unsigned beta setup is unexpectedly signed (status=$($SetupSignature.Status))"
  }
  $SetupPe = Get-VeilPeInfo -Path $SetupPath
  Write-Warn "setup is unsigned (status=$($SetupSignature.Status)); artifact is UNSIGNED BETA and must not be published as a release"
  $UninstallerEvidence = 'not_signed'
}

Write-Step 4 'generate setup SHA-256 and write installer evidence'
$Setup = Get-Item -LiteralPath $SetupPath -ErrorAction Stop
$SetupHash = (Get-FileHash -LiteralPath $SetupPath -Algorithm SHA256).Hash.ToLowerInvariant()
$ChecksumLine = "$SetupHash  veil-setup-$Version$ArtifactSuffix.exe"
Set-Content -LiteralPath $SetupChecksumPath -Value $ChecksumLine -Encoding ascii
$Expected = ((Get-Content -LiteralPath $SetupChecksumPath -Raw).Trim() -split '\s+')[0]
$Actual = (Get-FileHash -LiteralPath $SetupPath -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Expected -cne $SetupHash -or $Actual -cne $Expected) {
  Write-Fail 'setup SHA-256 sidecar validation failed'
}
Write-OK "veil-setup-$Version$ArtifactSuffix.exe.sha256 = $ChecksumLine"

$InstallerArtifactClass = if ($SigningRequested) { 'signed' } else { 'unsigned-beta' }
$InstallerRecord = [ordered]@{
  file = Split-Path -Leaf $SetupPath
  bytes = [int64]$Setup.Length
  sha256 = $SetupHash
  product_version = $SetupProductVersion
  artifact_class = $InstallerArtifactClass
  unsigned_beta = (-not $SigningRequested)
  uninstaller_signature = $UninstallerEvidence
  signing = [ordered]@{
    status = if ($SigningRequested) { 'signed' } else { 'unsigned-beta' }
    signature_status = [string]$SetupSignature.Status
    signature_validation = if ($SigningRequested) { 'passed' } else { 'not_signed' }
    timestamp_verified = [bool]$SigningRequested
    timestamp_url = if ($SigningRequested) { $TimestampUrl } else { $null }
    signer_subject = if ($SigningRequested) { $SetupSignature.SignerSubject } else { $null }
    signer_issuer = if ($SigningRequested) { $SetupSignature.SignerIssuer } else { $null }
    signer_thumbprint = if ($SigningRequested) { $SetupSignature.SignerThumbprint } else { $null }
    cert_not_after = if ($SigningRequested) { $SetupSignature.CertNotAfter } else { $null }
    verification_method = if ($SigningRequested) { $SetupSignature.Verification } else { 'none' }
  }
}
$ReleaseRecord | Add-Member -NotePropertyName installer -NotePropertyValue $InstallerRecord -Force
Write-VeilJsonFile -Path $RecordPath -Object $ReleaseRecord
Write-OK "installer signing evidence recorded in $RecordPath"

Remove-ImportedSigningCertificates
Write-Host ''
if ($SigningRequested) {
  Write-OK "Installer ready (Authenticode signed + timestamped): $SetupPath"
} else {
  Write-Warn "Installer ready (UNSIGNED BETA, not publishable): $SetupPath"
}
exit 0

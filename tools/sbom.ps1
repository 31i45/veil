[CmdletBinding()]
param(
  [string]$OutFile,
  [string]$ArtifactPath
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$RepoRoot = Split-Path -Parent $PSScriptRoot
$LockPath = Join-Path $RepoRoot 'Cargo.lock'
$ManifestPath = Join-Path $RepoRoot 'Cargo.toml'

if (-not (Test-Path -LiteralPath $LockPath)) { throw "Cargo.lock not found at $LockPath" }

# Workspace version, used for the default output name and metadata.component.
$Version = $null
$versionMatch = Select-String -Path $ManifestPath -Pattern '^version = "([^"]+)"' | Select-Object -First 1
if ($versionMatch) { $Version = $versionMatch.Matches.Groups[1].Value }
if ([string]::IsNullOrWhiteSpace($Version)) { throw 'could not determine workspace version from Cargo.toml' }

if ([string]::IsNullOrWhiteSpace($OutFile)) {
  $OutFile = Join-Path $RepoRoot "target\release\veil-v$Version.cdx.json"
} elseif (-not [System.IO.Path]::IsPathRooted($OutFile)) {
  $OutFile = Join-Path $RepoRoot $OutFile
}

function Sort-Ordinal {
  param([string[]]$Items)

  $sorted = [string[]]@($Items)
  [Array]::Sort($sorted, [System.StringComparer]::Ordinal)
  return $sorted
}

function Read-LockPackages {
  param([string]$Path)

  $packages = New-Object System.Collections.Generic.List[object]
  $current = $null

  foreach ($line in [System.IO.File]::ReadLines($Path)) {
    if ($line -match '^\[\[package\]\]\s*$') {
      if ($current) { $packages.Add($current) }
      $current = [ordered]@{ name = $null; version = $null; source = $null; checksum = $null }
      continue
    }
    if ($line -match '^\[') {
      if ($current) { $packages.Add($current) }
      $current = $null
      continue
    }
    if ($current -and $line -match '^([A-Za-z0-9_-]+) = "(.*)"\s*$') {
      $key = $Matches[1]
      if ($current.Contains($key)) { $current[$key] = $Matches[2] }
    }
  }
  if ($current) { $packages.Add($current) }

  return $packages
}

function Get-CargoMetadata {
  $raw = & cargo metadata --locked --format-version 1 --manifest-path $ManifestPath 2>$null | Out-String
  if ($LASTEXITCODE -ne 0) { throw "cargo metadata --locked failed with exit $LASTEXITCODE" }
  return ($raw | ConvertFrom-Json)
}

function New-LicenseEntries {
  param([string]$Expression, [bool]$IsWorkspaceMember)

  if ([string]::IsNullOrWhiteSpace($Expression)) {
    if ($IsWorkspaceMember) {
      return @([ordered]@{ license = [ordered]@{ id = 'MIT' } })
    }
    return @([ordered]@{ license = [ordered]@{ name = 'UNSPECIFIED' } })
  }

  if ($Expression -match '^[A-Za-z0-9][A-Za-z0-9.+-]*$') {
    return @([ordered]@{ license = [ordered]@{ id = $Expression } })
  }

  return @([ordered]@{ license = [ordered]@{ name = $Expression } })
}

$lockPackages = Read-LockPackages -Path $LockPath
$cargoMetadata = Get-CargoMetadata

$licenseByKey = @{}
$idToPurl = @{}
$workspaceKeys = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($package in $cargoMetadata.packages) {
  $key = "$($package.name)@$($package.version)"
  $licenseByKey[$key] = $package.license
  $idToPurl[[string]$package.id] = "pkg:cargo/$($package.name)@$($package.version)"
  if ($cargoMetadata.workspace_members -contains $package.id) {
    [void]$workspaceKeys.Add($key)
  }
}

$rootId = [string]$cargoMetadata.resolve.root
if ([string]::IsNullOrWhiteSpace($rootId)) {
  $rootPackage = @($cargoMetadata.packages | Where-Object { $cargoMetadata.workspace_members -contains $_.id -and $_.name -eq 'veil' }) | Select-Object -First 1
  if (-not $rootPackage) {
    $rootPackage = @($cargoMetadata.packages | Where-Object { $cargoMetadata.workspace_members -contains $_.id }) | Select-Object -First 1
  }
  if (-not $rootPackage) { throw 'cargo metadata did not expose a workspace root package' }
  $rootId = [string]$rootPackage.id
}
$rootPurl = $idToPurl[$rootId]
if ([string]::IsNullOrWhiteSpace($rootPurl)) { throw "workspace root package id '$rootId' has no purl in cargo metadata" }

# Ordinal ordering keeps the SBOM byte-identical across machines.
$sortedPackages = @($lockPackages)
$comparison = [System.Comparison[object]] {
  param($Left, $Right)
  $result = [string]::CompareOrdinal($Left.name, $Right.name)
  if ($result -ne 0) { return $result }
  return [string]::CompareOrdinal($Left.version, $Right.version)
}
[Array]::Sort($sortedPackages, $comparison)

$components = New-Object System.Collections.Generic.List[object]
$allRefs = New-Object 'System.Collections.Generic.HashSet[string]'
[void]$allRefs.Add($rootPurl)
foreach ($package in $sortedPackages) {
  $key = "$($package.name)@$($package.version)"
  $purl = "pkg:cargo/$($package.name)@$($package.version)"
  $checksum = [string]$package.checksum
  if (-not [string]::IsNullOrWhiteSpace($checksum) -and $checksum -notmatch '^[0-9a-fA-F]{64}$') {
    throw "Cargo.lock checksum for $key is not a SHA-256 value: '$checksum'"
  }

  $component = [ordered]@{
    type = 'library'
    'bom-ref' = $purl
    name = $package.name
    version = $package.version
    purl = $purl
    licenses = @(New-LicenseEntries -Expression $licenseByKey[$key] -IsWorkspaceMember $workspaceKeys.Contains($key))
  }
  if (-not [string]::IsNullOrWhiteSpace($checksum)) {
    # Cargo.lock checksums are SHA-256 over the published .crate archive.
    $component.hashes = @([ordered]@{ alg = 'SHA-256'; content = $checksum.ToLowerInvariant() })
  }
  $components.Add($component)
  [void]$allRefs.Add($purl)
}

# Dependency graph from cargo metadata's locked resolve graph. Every node and
# edge must map to a component purl, otherwise the SBOM would be incomplete.
$dependencies = New-Object System.Collections.Generic.List[object]
$nodeRefs = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($node in @($cargoMetadata.resolve.nodes)) {
  $ref = $idToPurl[[string]$node.id]
  if ([string]::IsNullOrWhiteSpace($ref)) {
    throw "cargo metadata resolve node '$($node.id)' has no package purl"
  }
  [void]$nodeRefs.Add($ref)
  $dependsOn = New-Object System.Collections.Generic.List[string]
  foreach ($dependencyId in @($node.dependencies)) {
    $dependencyRef = $idToPurl[[string]$dependencyId]
    if ([string]::IsNullOrWhiteSpace($dependencyRef)) {
      throw "cargo metadata dependency '$dependencyId' has no package purl"
    }
    if (-not $dependsOn.Contains($dependencyRef)) { $dependsOn.Add($dependencyRef) }
  }
  $dependencies.Add([ordered]@{
    ref = $ref
    dependsOn = @(Sort-Ordinal -Items $dependsOn.ToArray())
  })
}

# Components that cargo metadata did not expose as resolve nodes still need an
# entry so every purl referenced by the SBOM has a dependency record.
$missingRefs = @($allRefs | Where-Object { -not $nodeRefs.Contains($_) })
foreach ($ref in (Sort-Ordinal -Items $missingRefs)) {
  $dependencies.Add([ordered]@{ ref = $ref; dependsOn = @() })
}

$sortedDependencies = $dependencies.ToArray()
$refComparison = [System.Comparison[object]] {
  param($Left, $Right)
  return [string]::CompareOrdinal([string]$Left.ref, [string]$Right.ref)
}
[Array]::Sort($sortedDependencies, $refComparison)

$componentHashes = @()
if (-not [string]::IsNullOrWhiteSpace($ArtifactPath)) {
  if (-not [System.IO.Path]::IsPathRooted($ArtifactPath)) {
    $ArtifactPath = Join-Path $RepoRoot $ArtifactPath
  }
  if (-not (Test-Path -LiteralPath $ArtifactPath -PathType Leaf)) {
    throw "release artifact was not found for SBOM hashing: $ArtifactPath"
  }
  $artifactHash = (Get-FileHash -LiteralPath $ArtifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
  $componentHashes = @([ordered]@{ alg = 'SHA-256'; content = $artifactHash })
}

$document = [ordered]@{
  bomFormat = 'CycloneDX'
  specVersion = '1.5'
  version = 1
  metadata = [ordered]@{
    component = [ordered]@{
      type = 'application'
      'bom-ref' = $rootPurl
      name = 'Veil'
      version = $Version
      purl = $rootPurl
    }
  }
  components = $components.ToArray()
  dependencies = $sortedDependencies
}
if ($componentHashes.Count -gt 0) {
  $document.metadata.component.hashes = $componentHashes
}

$json = ($document | ConvertTo-Json -Depth 10) -replace "`r`n", "`n"
$json = $json.TrimEnd("`n") + "`n"

$parent = Split-Path -Parent $OutFile
if (-not [string]::IsNullOrWhiteSpace($parent)) {
  New-Item -ItemType Directory -Force -Path $parent | Out-Null
}
[System.IO.File]::WriteAllText($OutFile, $json, [System.Text.UTF8Encoding]::new($false))

# Self-check: the emitted file must parse and fully describe the locked graph.
$written = [System.IO.File]::ReadAllText($OutFile, [System.Text.Encoding]::UTF8)
$parsed = $written | ConvertFrom-Json
if ($parsed.bomFormat -ne 'CycloneDX' -or $parsed.specVersion -ne '1.5') {
  throw 'SBOM self-check failed: bomFormat/specVersion mismatch'
}
if ($null -eq $parsed.components -or $parsed.components.Count -ne $lockPackages.Count) {
  throw "SBOM self-check failed: component count $($parsed.components.Count) != Cargo.lock package count $($lockPackages.Count)"
}
$parsedRefs = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($component in @($parsed.components)) {
  if ([string]::IsNullOrWhiteSpace([string]$component.'bom-ref') -or [string]$component.'bom-ref' -ne [string]$component.purl) {
    throw "SBOM self-check failed: component '$($component.name)' has a missing or mismatched bom-ref"
  }
  if (-not $parsedRefs.Add([string]$component.'bom-ref')) {
    throw "SBOM self-check failed: duplicate bom-ref $($component.'bom-ref')"
  }
  if ($component.hashes) {
    foreach ($hash in @($component.hashes)) {
      if ($hash.alg -ne 'SHA-256' -or [string]$hash.content -notmatch '^[0-9a-f]{64}$') {
        throw "SBOM self-check failed: invalid hash for component '$($component.name)'"
      }
    }
  }
}
$rootRef = [string]$parsed.metadata.component.'bom-ref'
if ([string]::IsNullOrWhiteSpace($rootRef)) {
  throw 'SBOM self-check failed: metadata.component bom-ref is missing'
}
[void]$parsedRefs.Add($rootRef)
if ($null -eq $parsed.dependencies) {
  throw 'SBOM self-check failed: dependencies are missing'
}
$dependencyRefs = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($dependency in @($parsed.dependencies)) {
  $ref = [string]$dependency.ref
  if (-not $parsedRefs.Contains($ref)) {
    throw "SBOM self-check failed: dependency ref '$ref' has no component"
  }
  if (-not $dependencyRefs.Add($ref)) {
    throw "SBOM self-check failed: duplicate dependency entry '$ref'"
  }
  foreach ($target in @($dependency.dependsOn)) {
    if (-not $parsedRefs.Contains([string]$target)) {
      throw "SBOM self-check failed: dependency edge '$ref' -> '$target' has no component"
    }
  }
}
if (-not $dependencyRefs.Contains([string]$parsed.metadata.component.'bom-ref')) {
  throw 'SBOM self-check failed: workspace root is missing from the dependency graph'
}
if ($dependencyRefs.Count -ne $parsedRefs.Count) {
  throw "SBOM self-check failed: dependency entries $($dependencyRefs.Count) != components plus root $($parsedRefs.Count)"
}
if ($componentHashes.Count -gt 0) {
  $artifactHashActual = (Get-FileHash -LiteralPath $ArtifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
  $artifactHashSbom = [string]$parsed.metadata.component.hashes[0].content
  if ($artifactHashSbom -ne $artifactHashActual) {
    throw 'SBOM self-check failed: artifact SHA-256 does not match metadata.component.hashes'
  }
}

$hash = (Get-FileHash -LiteralPath $OutFile -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host "Wrote $OutFile" -ForegroundColor Green
Write-Host ("  components: {0} (Cargo.lock packages: {1})" -f $parsed.components.Count, $lockPackages.Count)
Write-Host ("  dependencies: {0} (hashes included: {1})" -f $parsed.dependencies.Count, @($parsed.components | Where-Object { $_.hashes }).Count)
if ($componentHashes.Count -gt 0) {
  Write-Host ("  artifact SHA-256: {0}" -f $componentHashes[0].content)
}
Write-Host ("  SHA-256: {0}" -f $hash)
exit 0

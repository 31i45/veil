#!/usr/bin/env python3
"""Static release-signing contract checks for Veil.

This test is intentionally dependency-free so it runs in any checkout, including
Linux sandboxes without PowerShell, certificates, signtool, Inno Setup or Rust.

It asserts the invariants introduced by the P1 release-signing work:
  * release.yml is fail-closed and never falls through to an unsigned release;
  * every GitHub Action is pinned by commit SHA and no @master ref remains;
  * cargo build/test/clippy use --locked;
  * installer/veil.iss signs setup + uninstaller when a certificate is supplied;
  * installer.ps1 and tools/sign_artifact.ps1 verify signatures/hashes and record
    signer fields into release-record.json;
  * SBOM generation carries hashes/dependencies and is published with the release;
  * secrets are never passed on a command line or printed.

Usage: python3 tools/verify/release_signing_contract.py
Exit code 0 = all checks pass, 1 = at least one contract violation.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FAILURES: list[str] = []
PASSES: list[str] = []


def read(rel: str) -> str:
    path = ROOT / rel
    if not path.is_file():
        FAILURES.append(f"{rel}: file is missing")
        return ""
    return path.read_text(encoding="utf-8")


def check(condition: bool, description: str) -> None:
    if condition:
        PASSES.append(description)
    else:
        FAILURES.append(description)


def main() -> int:
    workflow = read(".github/workflows/release.yml")
    iss = read("installer/veil.iss")
    installer = read("tools/installer.ps1")
    release = read("tools/release.ps1")
    sign_artifact = read("tools/sign_artifact.ps1")
    signing_lib = read("tools/signing.ps1")
    sbom = read("tools/sbom.ps1")
    cargo_config = read(".cargo/config.toml")
    build_rs = read("crates/veil/build.rs")

    uses_lines = re.findall(r"^\s*uses:\s*(\S+)(?:\s*#.*)?$", workflow, re.MULTILINE)
    check(len(uses_lines) > 0, "release.yml declares at least one action")
    check(
        all(re.search(r"@[0-9a-f]{40}$", ref) for ref in uses_lines),
        "release.yml pins every action to a 40-character commit SHA",
    )
    check(
        not re.search(r"^\s*uses:\s*\S+@master\b", workflow, re.MULTILINE),
        "release.yml has no @master action refs",
    )
    check("softprops/action-gh-release" not in workflow, "release publishing uses the preinstalled gh CLI, not softprops/action-gh-release")
    check("dtolnay/rust-toolchain" not in workflow and "Swatinem/rust-cache" not in workflow, "release.yml does not depend on floating third-party toolchain/cache actions")
    check("actions/upload-artifact@" in workflow, "release.yml uploads unsigned beta artifacts with a pinned action")

    check("UNSIGNED: no production signing certificate configured; continuing" not in workflow, "release.yml no longer prints UNSIGNED and exits 0")
    check("ALLOW_UNSIGNED_BETA" in workflow, "release.yml gates unsigned builds behind ALLOW_UNSIGNED_BETA")
    check(
        "Refusing to build a release that would be UNSIGNED" in workflow,
        "release.yml fails closed when a certificate is missing",
    )
    check(
        "Enforce signed release (fail-closed)" in workflow and "Refusing to finish green without a signed release" in workflow,
        "release.yml ends unsigned beta runs with a failure",
    )
    check(
        "steps.signing.outputs.mode == 'signed'" in workflow,
        "release.yml only creates a GitHub Release in signed mode",
    )
    check(
        "veil-v$version.cdx.json" in workflow and "veil-setup-$version.exe" in workflow,
        "release assets include SBOM and installer",
    )
    check("release-record.json" in workflow, "release assets include the signing release record")
    check("veil.exe.signing.json" in workflow, "release.yml consumes the sign_artifact record")
    check(
        "tools/sign_artifact.ps1" in workflow and "'-CertificatePath', (Join-Path $env:RUNNER_TEMP 'veil-signing.pfx')" in workflow,
        "release.yml passes the staged certificate to the signer",
    )
    check(
        "tools/installer.ps1" in workflow and "-CertificatePath" in workflow,
        "release.yml passes the certificate to the installer",
    )
    check(
        "cargo build --release --locked --bin veil" in workflow,
        "release build uses cargo build --release --locked",
    )
    check("cargo test --workspace --release --locked" in workflow, "release tests use cargo test --locked")
    check("cargo clippy --workspace --all-targets --locked" in workflow, "release clippy uses --locked")
    check("+crt-static" in cargo_config and "x86_64-pc-windows-msvc" in cargo_config, ".cargo/config.toml statically links the MSVC CRT")
    check('RUSTFLAGS: "-C target-feature=+crt-static"' in workflow, "release.yml explicitly sets +crt-static")
    check("Resolve Windows SDK rc.exe" in workflow and "RC_EXE=" in workflow, "release.yml resolves and exports RC_EXE")
    check("pe_contract.ps1" in workflow and "Gate static CRT and Windows version resources" in workflow, "release.yml gates static CRT and version resources")
    check("未找到 rc.exe" in build_rs and "panic!" in build_rs and "跳过版本资源" not in build_rs, "build.rs fails closed when rc.exe is unavailable")
    check("windows_artifact" in release and "pe_contract.ps1" in release, "release.ps1 carries the same PE contract gate")
    check("CARGO_DENY_VERSION" in workflow and "cargo install cargo-deny --locked --version" in workflow, "cargo-deny version is pinned")

    check("SignTool={#SigningToolName}" in iss, "veil.iss passes a SignTool to Inno Setup")
    check("SignedUninstaller=yes" in iss, "veil.iss signs the uninstaller during compilation")
    check("#ifdef SigningToolName" in iss and "#ifdef SignUninstaller" in iss, "signing directives are only emitted when configured")
    check("OutputBaseFilename=veil-setup-{#AppVersion}{#ArtifactSuffix}" in iss, "veil.iss supports the UNSIGNED-BETA filename suffix")
    check("#ifndef VersionDescription" in iss, "veil.iss carries the unsigned beta description flag")

    check("--signtool=veil=" in installer, "installer.ps1 configures ISCC SignTool")
    check("'/DSignUninstaller=yes'" in installer, "installer.ps1 requests SignedUninstaller")
    check("'--no-signing'" in installer, "unsigned beta installer builds disable signing explicitly")
    check(
        "SIGNING REQUIRED: no signing certificate supplied" in installer,
        "installer.ps1 fails closed without a certificate or explicit override",
    )
    check("RecordArtifactClass -ne 'signed'" in installer and "RecordArtifactClass -ne 'unsigned-beta'" in installer, "installer.ps1 refuses mismatched release-record artifact classes")
    check("Assert-VeilAuthenticodeSignature" in installer, "installer.ps1 verifies setup signature and timestamp")
    check("Get-VeilPeInfo" in installer, "installer.ps1 verifies the setup PE machine")
    check("uninstaller_signature" in installer and "SignTool + SignedUninstaller" in installer, "installer.ps1 records uninstaller signing evidence")
    check("Add-Member -NotePropertyName installer" in installer, "installer.ps1 writes installer fields into release-record.json")
    check("VEIL_SIGNING_CERTIFICATE_PASSWORD" in installer, "installer.ps1 accepts the PFX password through the environment")

    check("-DryRun" in sign_artifact, "sign_artifact.ps1 supports dry-run verification")
    check("SIGNING REQUIRED: no signing certificate was supplied" in sign_artifact, "sign_artifact.ps1 is fail-closed")
    check("ALLOW_UNSIGNED_BETA" in sign_artifact, "sign_artifact.ps1 names the explicit unsigned override")
    check("sha256_before" in sign_artifact and "sha256_after" in sign_artifact, "sign_artifact.ps1 records pre/post SHA-256")
    check("Assert-VeilAuthenticodeSignature" in sign_artifact, "sign_artifact.ps1 verifies the signature and timestamp")
    check("Get-VeilPeInfo" in sign_artifact, "sign_artifact.ps1 verifies PE identity after signing")

    check("Import-PfxCertificate" in signing_lib and "Remove-VeilSigningCertificate" in signing_lib, "PFX material is imported temporarily and removed")
    check("sign /sha1" in signing_lib, "signing uses a certificate thumbprint instead of a password on argv")
    check("Timestamp Verified by:" in signing_lib, "timestamp evidence is enforced")

    check("'bom-ref'" in sbom and "hashes" in sbom, "SBOM includes component bom-ref and hashes")
    check("dependencies" in sbom and "dependsOn" in sbom, "SBOM includes the dependency graph")
    check("ArtifactPath" in sbom and "metadata.component.hashes" in sbom, "SBOM binds the final artifact SHA-256")
    check("SBOM self-check failed" in sbom, "SBOM performs a self-check")

    check("SIGNING REQUIRED: no signing certificate supplied" in release, "release.ps1 is fail-closed")
    check("cargo build --release --locked" in release and "cargo test --workspace --release --locked" in release, "release.ps1 uses --locked")
    check("-ArtifactPath $ExePath" in release, "release.ps1 passes the signed artifact to the SBOM")

    secret_usage = [
        line
        for line in (workflow + "\n" + installer + "\n" + release + "\n" + sign_artifact).splitlines()
        if re.search(r"(Write-Host|Write-Output|echo|printf)", line, re.IGNORECASE)
        and re.search(r"\$(env:)?VEIL_SIGNING_CERTIFICATE_PASSWORD|\$CertificatePassword", line)
    ]
    check(not secret_usage, "signing password is never printed")
    check("-CertificatePassword" not in workflow, "release.yml does not pass the PFX password on a command line")

    tracked_certs = [
        p.name
        for p in ROOT.rglob("*")
        if p.is_file()
        and ".git" not in p.parts
        and p.suffix.lower() in {".pfx", ".p12", ".pem", ".key"}
    ]
    check(not tracked_certs, f"no certificate or private key material is stored in the repository ({tracked_certs})")

    for description in PASSES:
        print(f"PASS: {description}")
    for description in FAILURES:
        print(f"FAIL: {description}")
    print(f"\n{len(PASSES)} passed, {len(FAILURES)} failed")
    return 0 if not FAILURES else 1


if __name__ == "__main__":
    sys.exit(main())

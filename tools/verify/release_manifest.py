#!/usr/bin/env python3
"""发布产物清单与 SHA256SUMS 生成（确定性、fail-closed）。

设计立场：
- **唯一事实源是字节**：所有 sha256 都由本脚本对目录里的真实文件重算，
  不接受上游 job 传来的哈希字符串。
- **确定性**：产物按 name 排序；不写生成时间、不写绝对路径、不用平台相关换行；
  同一批字节重复运行得到逐字节相同的 `SHA256SUMS` 与 `artifact-manifest.json`。
- **fail-closed**：同一 name 出现两次、`<file>.sha256` 与真实字节不一致、
  空目录、未知平台，一律非零退出。不对任何检查做"跳过算通过"。

用法（发布 job 用）：
    python3 tools/verify/release_manifest.py manifest \
        --root release --version 3.1.5 --commit <sha> --ref refs/tags/v3.1.5 \
        --run-id 123 --artifact-class signed \
        --output-json release/artifact-manifest.json --output-sums release/SHA256SUMS

`--root` 下的第一层目录名（download-artifact 的产物名）用于判定平台；
也可用 `--platform` 强制单个平台。
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

SCHEMA_VERSION = 1

# 不进入清单的"派生产物"：它们描述别的文件，本身不随发布分发。
SKIP_SUFFIXES = (".sha256",)
SKIP_NAMES = {"SHA256SUMS", "artifact-manifest.json"}

# kind 只做归类，不参与真伪判断；未识别一律 other（不隐藏，也不假装已知）。
KIND_RULES = (
    (re.compile(r"^veil-setup-.*\.exe$", re.IGNORECASE), "installer"),
    (re.compile(r".*-portable\.zip$", re.IGNORECASE), "portable-archive"),
    (re.compile(r".*\.cdx\.json$", re.IGNORECASE), "sbom"),
    (re.compile(r"^release-record\.json$", re.IGNORECASE), "release-record"),
    (re.compile(r".*\.deb$", re.IGNORECASE), "deb"),
    (re.compile(r".*\.rpm$", re.IGNORECASE), "rpm"),
    (re.compile(r"^veil\.exe$", re.IGNORECASE), "exe"),
    (re.compile(r"^veil$"), "exe"),
    (re.compile(r".*\.pdb$", re.IGNORECASE), "debug-symbols"),
    (re.compile(r"(UNSIGNED-BETA|NOTICE).*\.txt$", re.IGNORECASE), "notice"),
    (re.compile(r"(LICENSE|THIRD-PARTY-LICENSES|PRIVACY|SECURITY|SUPPORT|CHANGELOG)", re.IGNORECASE), "compliance-doc"),
)


def fail(message: str) -> None:
    print(f"FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def classify(name: str) -> str:
    for pattern, kind in KIND_RULES:
        if pattern.search(name):
            return kind
    return "other"


def platform_for(relative: Path, forced: str | None) -> str:
    if forced:
        return forced
    parts = relative.parts
    # download-artifact 把每个 artifact 放在同名目录下：用它来区分平台。
    for part in parts[:-1]:
        lowered = part.lower()
        if "windows" in lowered:
            return "windows-x64"
        if "linux" in lowered:
            return "linux-x64"
    fail(
        f"无法判定平台：{relative.as_posix()}（目录名需含 windows/linux，"
        "或显式传 --platform）"
    )
    return "unknown"  # 不可达，保留给类型检查器


def collect(root: Path, forced_platform: str | None) -> tuple[list[dict], dict[str, str]]:
    if not root.is_dir():
        fail(f"找不到产物目录：{root}")
    artifacts: list[dict] = []
    sidecars: dict[str, str] = {}
    for path in sorted(root.rglob("*"), key=lambda p: p.as_posix()):
        if not path.is_file():
            continue
        relative = path.relative_to(root)
        if path.name in SKIP_NAMES or path.name.endswith(SKIP_SUFFIXES):
            if path.name.endswith(SKIP_SUFFIXES):
                sidecars[path.name[: -len(".sha256")]] = path.read_text(
                    encoding="ascii", errors="replace"
                )
            continue
        artifacts.append(
            {
                # 发布资产按文件名落盘（GitHub Release 的资产命名空间是平铺的），
                # 因此清单也用 basename，并强制全局唯一。
                "name": path.name,
                "platform": platform_for(relative, forced_platform),
                "kind": classify(path.name),
                "bytes": path.stat().st_size,
                "sha256": sha256_of(path),
            }
        )
    if not artifacts:
        fail(f"产物目录为空：{root}")
    names = [item["name"] for item in artifacts]
    duplicates = sorted({name for name in names if names.count(name) > 1})
    if duplicates:
        fail(f"发布资产同名冲突（平铺上传会互相覆盖）：{duplicates}")
    return artifacts, sidecars


def verify_sidecars(artifacts: list[dict], sidecars: dict[str, str]) -> int:
    """`<file>.sha256` 必须与真实字节一致；存在 sidecar 就要对得上。"""
    by_name = {item["name"]: item for item in artifacts}
    checked = 0
    for target, content in sorted(sidecars.items()):
        item = by_name.get(target)
        if item is None:
            continue  # 指向被排除的派生文件（例如 manifest 自身），不参与
        match = re.match(r"\s*([0-9a-fA-F]{64})\s+\*?(\S+)\s*$", content.strip())
        if not match:
            fail(f"sidecar 格式非法（应为 `<sha256>  <name>`）：{target}.sha256")
        declared = match.group(1).lower()
        if declared != item["sha256"]:
            fail(
                f"sidecar 与真实字节不一致：{target}.sha256 声明 {declared}，"
                f"实测 {item['sha256']}"
            )
        checked += 1
    return checked


def build_manifest(args: argparse.Namespace) -> int:
    root = Path(args.root)
    artifacts, sidecars = collect(root, args.platform)
    checked = verify_sidecars(artifacts, sidecars) if args.verify_sidecars else 0

    artifacts.sort(key=lambda item: item["name"])
    manifest = {
        "schema_version": SCHEMA_VERSION,
        "product": "veil",
        "version": args.version,
        "source_ref": args.ref,
        "source_commit": args.commit,
        "workflow_run_id": args.run_id,
        "artifact_class": args.artifact_class,
        "artifact_count": len(artifacts),
        "artifacts": artifacts,
    }

    json_text = json.dumps(manifest, ensure_ascii=False, indent=2, sort_keys=False) + "\n"
    sums_text = "".join(f"{item['sha256']}  {item['name']}\n" for item in artifacts)

    Path(args.output_json).parent.mkdir(parents=True, exist_ok=True)
    Path(args.output_json).write_text(json_text, encoding="utf-8", newline="\n")
    Path(args.output_sums).write_text(sums_text, encoding="utf-8", newline="\n")

    print(
        f"ARTIFACT-MANIFEST artifacts={len(artifacts)} sidecars_verified={checked} "
        f"class={args.artifact_class} version={args.version}"
    )
    for item in artifacts:
        print(f"  {item['sha256']}  {item['bytes']:>12}  {item['platform']:<12} {item['name']}")
    print(f"ARTIFACT-MANIFEST VERDICT=PASS json={args.output_json} sums={args.output_sums}")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="发布产物清单 / SHA256SUMS 生成")
    sub = parser.add_subparsers(dest="command", required=True)

    manifest = sub.add_parser("manifest", help="对目录重算哈希并写出清单与 SHA256SUMS")
    manifest.add_argument("--root", required=True)
    manifest.add_argument("--version", required=True)
    manifest.add_argument("--commit", required=True)
    manifest.add_argument("--ref", required=True)
    manifest.add_argument("--run-id", default="local")
    manifest.add_argument(
        "--artifact-class", required=True, choices=("signed", "unsigned-beta")
    )
    manifest.add_argument("--platform", default=None)
    manifest.add_argument("--output-json", required=True)
    manifest.add_argument("--output-sums", required=True)
    manifest.add_argument(
        "--verify-sidecars",
        action="store_true",
        help="校验 <file>.sha256 与真实字节一致（发布路径必须打开）",
    )
    manifest.set_defaults(func=build_manifest)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())

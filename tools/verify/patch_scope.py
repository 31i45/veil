#!/usr/bin/env python3
"""补丁范围检查：证明"本包没有越权改发布路径"。

背景（ST6 集成反馈）：`release.yml` 由 `release-signing` 独立维护且有合法修改权
（其 ST6 已 PASS，+322/−100，无证书时构建前 `exit 1`）。因此：

- **不能**在运行时 selftest 里冻结 `release.yml` 的 blob —— 那会让合并误红；
- "本包未越权"是 **patch 级事实**，在交接/接收时对本包的 patch 文件判定。

用法：
    python tools/verify/patch_scope.py --patch qa-gates.patch

注意：**没有** `--allow-release-yml` 之类的放行开关。`release.yml` 永久不属于本包范围，
任何出现都判 FAIL；若将来本包确需改发布路径，必须新建独立包并改这里的范围定义。
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

# 本包允许触碰的路径（CI / 验证脚本 / 测试 / 文档）。
# `tools/` **不**整目录放行：签名链文件（tools/release.ps1、tools/signing.ps1、
# tools/sign_artifact.ps1、tools/sbom.ps1、tools/installer.ps1、
# tools/verify/release_signing_contract.py、tools/verify/signing_dryrun_test.ps1）
# 归 release-signing，一旦用前缀放行，本包就能悄悄改签名/打包路径而不被 red。
ALLOWED_EXACT = {
    ".github/workflows/ci.yml",
    ".github/workflows/qa-interactive.yml",
    ".gitignore",
    "README.md",
    "README.zh-CN.md",
    "tools/smoke_launch.ps1",
    "tools/verify/env_guard.py",
    "tools/verify/patch_scope.py",
    "tools/verify/perf_gate.ps1",
    "tools/verify/probe-gate.ps1",
    "tools/verify/probe_gate.py",
    "tools/verify/qa-gates-selftest.ps1",
    "tools/verify/qa_gates_selftest.py",
    "tools/verify/qa_manifest.py",
    "tools/verify/rebuild-digest.ps1",
    "tools/verify/release_parity.py",
}
ALLOWED_PREFIXES = (
    "tests/qa/",
    "crates/veil/tests/",
    "crates/veil-core/tests/",
    "crates/veil-mermaid-offline/src/tests/",
    "crates/veil-ui/src/app_tests/",
    "docs/qa/",
)

# 发布路径：不属于本包职责（由 release-signing 负责）。
RELEASE_PATHS = {".github/workflows/release.yml"}

DIFF_GIT_RE = re.compile(r"^diff --git a/(\S+) b/(\S+)$")


def changed_paths(patch: Path) -> list[str]:
    paths: list[str] = []
    for line in patch.read_text(encoding="utf-8", errors="replace").splitlines():
        match = DIFF_GIT_RE.match(line)
        if match:
            paths.append(match.group(2))
    return paths


def in_scope(path: str) -> bool:
    if path in ALLOWED_EXACT:
        return True
    return any(path.startswith(prefix) for prefix in ALLOWED_PREFIXES)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="qa-gates 补丁范围检查")
    parser.add_argument("--patch", required=True, help="待检查的 patch 文件")
    args = parser.parse_args(argv)

    patch = Path(args.patch)
    if not patch.is_file():
        print(f"[FAIL] 找不到 patch：{patch}")
        print("PATCH-SCOPE VERDICT=FAIL")
        return 1

    paths = changed_paths(patch)
    if not paths:
        print("[FAIL] patch 中没有解析到任何文件（格式不支持？）")
        print("PATCH-SCOPE VERDICT=FAIL")
        return 1

    out_of_scope = [p for p in paths if not in_scope(p)]
    release_touched = [p for p in paths if p in RELEASE_PATHS]

    print(f"PATCH-SCOPE files={len(paths)}")
    for path in paths:
        print(f"  {path}")
    if release_touched:
        print(
            "[FAIL] 本包越权修改发布路径："
            + ", ".join(release_touched)
            + "（release.yml 由 release-signing 负责）"
        )
    if out_of_scope:
        print("[FAIL] 以下路径不在本包允许范围：" + ", ".join(sorted(out_of_scope)))

    failed = bool(release_touched or out_of_scope)
    print(f"PATCH-SCOPE VERDICT={'FAIL' if failed else 'PASS'} files={len(paths)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())

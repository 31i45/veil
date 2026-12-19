#!/usr/bin/env python3
"""审计 / 重建 `docs/qa/adjacency-digest.txt`（`rebuild-digest.ps1` 的跨平台等价物）。

## 为什么需要它

Windows 上的 `tools/verify/rebuild-digest.ps1` **本身不含哈希逻辑**：它只是
「CI 拒绝 + 审批号 + 设 `VEIL_QA_APPROVAL` / `UPDATE_GOLDEN` + 跑 cargo test」的守卫外壳，
真正的生成器是 `crates/veil/tests/syntax_matrix.rs`（`sha256_hex(html)`，`html` 是整篇文档，
含 `<head>` 的 CSS）。所以「无 pwsh 的 Linux」需要的不是翻译 PowerShell，而是两件事：

1. `--run`：同一套守卫 + 同一条 cargo 命令，纯 Python 实现，Linux/macOS/Windows 通用；
2. 默认审计（只读）/ `--apply-goldens`：**在没有 Rust 工具链的机器上也能做的那部分**。摘要表每行是
   「该用例整篇 HTML 的 SHA-256」；对**有全文金样**的用例，`docs/qa/golden/html/<CASE>.html`
   就是那篇 HTML 的逐字节副本（已在基线 `2890832` 上逐例复核：5/5 命中），
   因此这些行可以只靠 Python 重算与校验，不必编译产品。

## 不可离线重建的部分

只有被金样抽样到的用例才有全文副本，其余行（本次改动后是 1973 − 有金样行数）的正文
只能由 Rust 渲染器生成，必须 `--run`。`--apply-goldens` 会在结尾明确报出还剩多少行待
`--run`，避免出现「离线跑了一部分就宣称已重建」的假绿。

## 用法

```bash
python3 tools/verify/rebuild_digest.py                 # 只审计（只读，CI 可跑；有过期行则退出码 1）
python3 tools/verify/rebuild_digest.py --apply-goldens --approval ISSUE-1234
python3 tools/verify/rebuild_digest.py --run --approval ISSUE-1234 [--dry-run]
```

`--run` 额外要求「真的跑到了用例」：0 个用例（非 Windows 主机上 `syntax_matrix` 被 `#![cfg(windows)]` 掉）
一律 `VERDICT=FAIL reason=zero-tests`，绝不把空跑当已重建。

`--apply-goldens` / `--run` 都拒绝在 CI 中执行（`CI` 环境变量存在即退出 2），都必须给审批号：
摘要不得由门禁自己生成。
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIGEST = ROOT / "docs/qa/adjacency-digest.txt"
GOLDEN_DIR = ROOT / "docs/qa/golden/html"
CARGO_CMD = [
    "cargo",
    "test",
    "-p",
    "veil",
    "--locked",
    "--test",
    "syntax_matrix",
    "--",
    "--nocapture",
]


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read_digest(path: Path = DIGEST) -> dict[str, str]:
    """按 `syntax_matrix::digest_expected` 的同口径解析：`<id> <sha256>`，空行忽略。"""
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as exc:
        sys.exit(f"摘要文件不可读（{path}）：{exc}；缺失不得跳过比对")
    entries: dict[str, str] = {}
    for lineno, line in enumerate(text.splitlines(), 1):
        parts = line.split()
        if not parts:
            continue
        if len(parts) < 2:
            sys.exit(f"摘要行格式不合法（{path}:{lineno}）：`{line}` 缺少 SHA-256")
        entries[parts[0]] = parts[1]
    if not entries:
        sys.exit(f"摘要文件解析后为空（{path}）：空文件等于没有比对基准")
    return entries


def golden_hashes() -> dict[str, str]:
    """每份全文金样的 SHA-256（= 该用例整篇 HTML 的哈希）。"""
    return {p.stem: sha256_hex(p.read_bytes()) for p in sorted(GOLDEN_DIR.glob("*.html"))}


def refuse_in_ci(mode: str) -> None:
    if os.environ.get("CI"):
        print(f"REBUILD-DIGEST REFUSED reason=ci-environment mode={mode}")
        print("  摘要重建不得在 CI 中执行：那等于让门禁生成自己的判据。")
        sys.exit(2)


def require_approval(approval: str | None, mode: str) -> str:
    if not approval or not approval.strip():
        print(f"REBUILD-DIGEST REFUSED reason=approval-empty mode={mode}")
        sys.exit(2)
    return approval.strip()


def audit() -> int:
    entries = read_digest()
    goldens = golden_hashes()
    backed = [cid for cid in entries if cid in goldens]
    stale = [cid for cid in backed if entries[cid] != goldens[cid]]
    not_in_digest = [cid for cid in goldens if cid not in entries]
    runtime_only = len(entries) - len(backed)
    print(
        f"DIGEST-AUDIT 行数={len(entries)} 有金样={len(backed)} 一致={len(backed) - len(stale)} "
        f"过期={len(stale)} 只能由 Rust 重建={runtime_only}"
    )
    print(
        f"  - 金样总数={len(goldens)}；其中不在摘要表={len(not_in_digest)}"
        "（非相邻组成员，本就不进摘要，正常）"
    )
    for cid in stale[:8]:
        print(f"  STALE {cid} digest={entries[cid][:16]} golden={goldens[cid][:16]}")
    if len(stale) > 8:
        print(f"  …… 另 {len(stale) - 8} 行过期")
    if stale:
        print(
            "  建议：`--apply-goldens --approval <工单号>` 先修有金样的行，"
            "其余 `--run --approval <工单号>` 用 Rust 渲染器补齐。"
        )
    return 1 if stale else 0


def apply_goldens(approval: str) -> int:
    entries = read_digest()
    goldens = golden_hashes()
    updated = 0
    for cid, entries_hash in list(entries.items()):
        golden = goldens.get(cid)
        if golden is not None and golden != entries_hash:
            entries[cid] = golden
            updated += 1
    leftover = len(entries) - len([cid for cid in entries if cid in goldens])
    if updated == 0:
        print(f"DIGEST-APPLY-GOLDENS approval={approval} VERDICT=NOOP（有金样的行已一致）")
    else:
        # 与 `syntax_matrix::write_digest` 同格式：按 CASE id 升序，`<id> <hash>\n`。
        body = "".join(f"{cid} {entries[cid]}\n" for cid in sorted(entries))
        DIGEST.write_text(body, encoding="utf-8")
        print(f"DIGEST-APPLY-GOLDENS approval={approval} updated={updated} lines={len(entries)}")
        print(f"  after={sha256_hex(DIGEST.read_bytes())}")
    print(
        f"DIGEST-APPLY-GOLDENS VERDICT=PARTIAL leftover_runtime_only={leftover}"
        "（这些行没有全文金样，只能 `--run`；不要把 PARTIAL 当已重建）"
    )
    return 0


TEST_COUNT_RE = re.compile(r"^running (\d+) tests?$", re.MULTILINE)
PASSED_RE = re.compile(r"^test result: .*?(\d+) passed", re.MULTILINE)


def run_and_count(cmd: list[str], env: dict[str, str]) -> tuple[int, int]:
    """跑子进程、实时转发输出，并数出 libtest 实际执行的用例数。

    为什么要数：`crates/veil/tests/syntax_matrix.rs` 顶部是 `#![cfg(windows)]`，
    在 Linux/macOS 上整个文件被条件编译掉，cargo 会**成功**构建并运行一个空测试二进制
    （`running 0 tests`），`UPDATE_GOLDEN=1` 也不会写出任何摘要行。此时若只看退出码，
    就会得到 before==after 的 `VERDICT=REBUILT`——那是假绿。
    """
    proc = subprocess.Popen(
        cmd,
        cwd=ROOT,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        bufsize=1,
    )
    collected: list[str] = []
    assert proc.stdout is not None
    for line in proc.stdout:
        sys.stdout.write(line)
        collected.append(line)
    code = proc.wait()
    output = "".join(collected)
    ran = sum(int(n) for n in TEST_COUNT_RE.findall(output))
    if ran == 0:
        # 兜底：个别 libtest 版本只在 `test result:` 行给计数。
        ran = sum(int(n) for n in PASSED_RE.findall(output))
    return code, ran


def run_cargo(approval: str, dry_run: bool) -> int:
    before = sha256_hex(DIGEST.read_bytes()) if DIGEST.exists() else "<missing>"
    print(f"REBUILD-DIGEST approval={approval} digest={DIGEST.relative_to(ROOT)} before={before}")
    print(f"  将执行：{' '.join(CARGO_CMD)}（VEIL_QA_APPROVAL + UPDATE_GOLDEN=1）")
    print("  注意：该次运行结果不得作为门禁证据；请在提交说明中引用审批号。")
    if dry_run:
        print("REBUILD-DIGEST DRY_RUN=1（未执行）")
        return 0
    env = dict(os.environ)
    env["VEIL_QA_APPROVAL"] = approval
    env["UPDATE_GOLDEN"] = "1"
    try:
        code, tests_ran = run_and_count(CARGO_CMD, env)
    except FileNotFoundError:
        print("REBUILD-DIGEST FAIL reason=cargo-not-found")
        print(
            "  需要 Rust 工具链（rustc + 可用的 C 链接器）；"
            "无工具链时只能用默认审计 / --apply-goldens。"
        )
        return 1
    if code != 0:
        print(f"REBUILD-DIGEST FAIL reason=generator-failed exit={code} tests={tests_ran}")
        return code
    # 0 个用例 = 生成器根本没跑（典型原因：syntax_matrix 是 windows-only，
    # 在非 Windows 主机上被 cfg 掉）。退出码 0 不能当作「已重建」。
    if tests_ran == 0:
        print("REBUILD-DIGEST FAIL reason=zero-tests")
        print(
            "  syntax_matrix 执行了 0 个用例，摘要不可能被重写："
            "该测试文件是 `#![cfg(windows)]`，非 Windows 主机只能跑空二进制。"
        )
        print("  请改用 Windows 主机（或能跑该 target 的环境），不要用本次结果声明已重建。")
        return 1
    if not DIGEST.exists():
        print("REBUILD-DIGEST FAIL reason=digest-not-written")
        return 1
    after = sha256_hex(DIGEST.read_bytes())
    lines = len(DIGEST.read_text(encoding="utf-8").splitlines())
    print(f"REBUILD-DIGEST after={after} lines={lines} tests={tests_ran}")
    print("  人工审查：git diff --stat -- docs/qa/adjacency-digest.txt")
    subprocess.call(
        ["git", "--no-pager", "diff", "--stat", "--", str(DIGEST.relative_to(ROOT))], cwd=ROOT
    )
    if after == before:
        # 用例真跑了但摘要一字未变：多半本就最新。不算失败，但也**不许**报 REBUILT。
        print("REBUILD-DIGEST VERDICT=UNCHANGED（摘要未变；请人工确认本应无变化）")
        return 0
    print("REBUILD-DIGEST VERDICT=REBUILT（需人工 review 后提交）")
    return 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="审计/重建 docs/qa/adjacency-digest.txt")
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--apply-goldens", action="store_true", help="只用全文金样重算有金样的行")
    mode.add_argument("--run", action="store_true", help="调用 cargo test 全量重建（与 ps1 等价）")
    ap.add_argument("--approval", default=None, help="工单号/审批号（--apply-goldens/--run 必填）")
    ap.add_argument("--dry-run", action="store_true", help="只打印将要执行的命令")
    args = ap.parse_args(argv)

    if args.apply_goldens:
        refuse_in_ci("apply-goldens")
        return apply_goldens(require_approval(args.approval, "apply-goldens"))
    if args.run:
        refuse_in_ci("run")
        return run_cargo(require_approval(args.approval, "run"), args.dry_run)
    return audit()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
"""Veil ignored 探针门禁（清单驱动）。

与旧 `probe-gate.ps1` 的差别（对应 P0 审计 F-02 / P0-05 / P1-03）：

1. **清单驱动**：探针的 package / target / env / tier / 超时全部来自
   `tests/qa/probe-manifest.json`，脚本不再"一次性把所有 `#[ignore]` 全跑"。
2. **未选中显式 SKIP**：`tier=pr` 时 interactive 探针逐条打印 SKIP，并核对
   "选中数 == 清单声明数"。
3. **空跑即失败**：`test result` 里 `0 passed` 判 FAIL；`probe_pattern` 未命中
   判 FAIL。这正是"测试改名 / 提前 return / 漏配 env"三类假绿的封堵点。
4. **child 必须有 env**：清单校验阶段即要求 child 探针声明环境变量；
   运行阶段缺 env 的 child 会被测试自身 panic（见 `veil-mermaid-offline` 测试）。

用法：
    python3 tools/verify/probe_gate.py --tier pr
    python3 tools/verify/probe_gate.py --tier interactive --report target/probe-gate.json
    python3 tools/verify/probe_gate.py --list --tier all
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import qa_manifest  # noqa: E402  (同目录模块)

TEST_RESULT_RE = re.compile(
    r"^test result: (?P<verdict>\w+)\. (?P<passed>\d+) passed; (?P<failed>\d+) failed; "
    r"(?P<ignored>\d+) ignored",
    re.MULTILINE,
)
SKIP_LINE_RE = re.compile(r"^\s*SKIP(?::|\s)", re.MULTILINE)


def repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


def workspace_root_for(manifest_path: Path) -> Path:
    # tests/qa/probe-manifest.json 的上两级就是仓库根。
    return manifest_path.resolve().parents[2]


def log(message: str = "") -> None:
    print(message, flush=True)


# 只允许标准 cargo：`--cargo` 指向任意脚本等于把整条门禁换成假 cargo。
ALLOWED_CARGO_BASENAMES = {"cargo", "cargo.exe"}


def _cargo_exe_name() -> str:
    return "cargo.exe" if os.name == "nt" else "cargo"


def trusted_cargo_candidates() -> list[Path]:
    """可信 cargo 候选：`rustup which cargo` 与 `$CARGO_HOME/bin/cargo`。

    **PATH 不被采用**：把假 cargo 放到 PATH 前面就能整体伪造门禁（红队 ST6 BYPASS-2）。
    威胁模型：本地攻击者若能改 `CARGO_HOME` / 劫持 rustup，仍可伪造；CI 是信任边界，
    发布证据必须来自 CI 运行。此处的目标是"不默认信任 PATH"，而不是绝对防篡改。
    """
    candidates: list[Path] = []
    rustup = shutil.which("rustup")
    if rustup:
        try:
            proc = subprocess.run(
                [rustup, "which", "cargo"], capture_output=True, text=True, timeout=120
            )
            if proc.returncode == 0 and proc.stdout.strip():
                candidates.append(Path(proc.stdout.strip()))
        except OSError:
            pass
    cargo_home = os.environ.get("CARGO_HOME")
    if cargo_home:
        candidates.append(Path(cargo_home) / "bin" / _cargo_exe_name())
    candidates.append(Path.home() / ".cargo" / "bin" / _cargo_exe_name())
    return candidates


def _assert_cargo_identity(argv: list[str], repo_root: Path) -> None:
    def run_tool(tool_argv: list[str], *extra: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            tool_argv + list(extra),
            cwd=str(repo_root),
            capture_output=True,
            text=True,
            errors="replace",
            timeout=180,
        )

    version = run_tool(argv, "--version")
    if version.returncode != 0 or not re.match(
        r"^cargo \d+\.\d+\.\d+", (version.stdout or "").strip()
    ):
        raise SystemExit(
            "PROBE-GATE FAIL stage=cargo-identity "
            f"detail=`{argv[0]} --version` 输出不像 cargo："
            f"{(version.stdout or version.stderr).strip()[:200]!r}"
        )

    metadata = run_tool(argv, "metadata", "--no-deps", "--format-version", "1")
    try:
        names = {pkg["name"] for pkg in json.loads(metadata.stdout)["packages"]}
    except Exception:  # noqa: BLE001 - 任何解析失败都判身份不合法
        raise SystemExit(
            "PROBE-GATE FAIL stage=cargo-metadata "
            f"detail=`{argv[0]} metadata` 无法解析："
            f"{(metadata.stdout or metadata.stderr).strip()[:200]!r}"
        ) from None
    required = {"veil-core", "veil-ui", "veil"}
    if not required <= names:
        raise SystemExit(
            "PROBE-GATE FAIL stage=cargo-metadata "
            f"detail=该 cargo 描述的 workspace 缺少 {sorted(required - names)}；疑似假 cargo"
        )

    rustup = shutil.which("rustup")
    if rustup:
        which = run_tool([rustup], "which", "rustc")
        rustc_path = (which.stdout or "").strip()
        if which.returncode != 0 or not rustc_path:
            raise SystemExit("PROBE-GATE FAIL stage=rustc-unresolved detail=`rustup which rustc` 失败")
        rustc = run_tool([rustc_path], "--version")
        if rustc.returncode != 0 or not re.match(
            r"^rustc \d+\.\d+\.\d+", (rustc.stdout or "").strip()
        ):
            raise SystemExit(
                "PROBE-GATE FAIL stage=rustc-identity "
                f"detail=rustc 版本不可识别：{(rustc.stdout or rustc.stderr).strip()[:200]!r}"
            )
    else:
        log("PROBE-GATE WARNING rustup-missing：跳过 rustc 交叉校验（见威胁模型说明）")


def resolve_cargo(spec: str | None, allow_nonstandard: bool) -> list[str]:
    if spec is None:
        resolved = next((path for path in trusted_cargo_candidates() if path.is_file()), None)
        if resolved is None:
            raise SystemExit(
                "PROBE-GATE FAIL stage=cargo-unresolved "
                "detail=既没有 `rustup which cargo`，也没有 $CARGO_HOME/bin/cargo；"
                "PATH 上的 cargo 不被采用（可被伪造）。请显式 --cargo <可信路径>"
            )
        argv = [str(resolved)]
        log(f"PROBE-GATE cargo={resolved}（来源：rustup/CARGO_HOME）")
        _assert_cargo_identity(argv, Path(__file__).resolve().parents[2])
        return argv

    argv = shlex.split(spec)
    if not argv:
        raise SystemExit("PROBE-GATE FAIL stage=cargo-spec-empty detail=--cargo 为空")
    exe = argv[0]
    base = Path(exe).name.lower()
    if base not in ALLOWED_CARGO_BASENAMES:
        if not allow_nonstandard:
            raise SystemExit(
                "PROBE-GATE FAIL stage=cargo-not-allowed "
                f"detail=只允许 cargo/cargo.exe，收到 {exe!r}；"
                "该限制用于阻止用假 cargo 整体伪造门禁（自检请加 --allow-nonstandard-cargo）"
            )
        log(f"PROBE-GATE WARNING nonstandard-cargo={exe!r}（仅自检可用，结果不得作为门禁证据）")
        return argv

    if allow_nonstandard:
        return argv

    repo_root = Path(__file__).resolve().parents[2]
    resolved = Path(exe)
    if not resolved.is_file():
        raise SystemExit(
            f"PROBE-GATE FAIL stage=cargo-missing detail=找不到 {exe!r}；拒绝在无法确认工具来源时继续"
        )
    resolved = resolved.resolve()
    if repo_root in resolved.parents:
        raise SystemExit(
            f"PROBE-GATE FAIL stage=cargo-inside-repo detail={resolved} 位于仓库内"
        )
    trusted = {
        path.resolve() for path in trusted_cargo_candidates() if path.is_file()
    }
    if resolved not in trusted:
        raise SystemExit(
            "PROBE-GATE FAIL stage=cargo-untrusted-path "
            f"detail={resolved} 不在 rustup/CARGO_HOME 白名单内；PATH 上的 cargo 不被信任"
        )
    _assert_cargo_identity(argv, repo_root)
    return argv


def run_probe(
    probe: dict[str, Any],
    cargo_argv: list[str],
    workspace: Path,
    dry_run: bool,
) -> dict[str, Any]:
    argv = list(cargo_argv) + qa_manifest.cargo_argv(probe)
    env = os.environ.copy()
    env.update(probe.get("env") or {})
    # 性能探针必须串行；即便 cargo 侧已给 --test-threads=1，也用环境变量兜底。
    env["RUST_TEST_THREADS"] = "1"

    record: dict[str, Any] = {
        "id": probe["id"],
        "test": probe["test"],
        "package": probe["package"],
        "kind": probe["kind"],
        "category": probe["category"],
        "tier": probe["tier"],
        "profile": probe["profile"],
        "command": " ".join(shlex.quote(a) for a in argv),
        "env": probe.get("env") or {},
        "status": "NOT_RUN",
    }

    if dry_run:
        record["status"] = "NOT_RUN"
        record["detail"] = "dry-run：未执行"
        return record

    started = time.time()
    try:
        completed = subprocess.run(
            argv,
            cwd=str(workspace),
            env=env,
            capture_output=True,
            text=True,
            errors="replace",
            timeout=probe["timeout_s"],
        )
        rc = completed.returncode
        output = (completed.stdout or "") + (completed.stderr or "")
    except subprocess.TimeoutExpired as exc:
        record.update(
            status="FAIL",
            fail_kind="timeout",
            detail=f"超过 timeout_s={probe['timeout_s']}s",
            elapsed_s=round(time.time() - started, 2),
        )
        partial = (exc.stdout or "") if isinstance(exc.stdout, str) else ""
        record["output_tail"] = partial[-4000:]
        return record
    except FileNotFoundError:
        record.update(
            status="FAIL",
            fail_kind="cargo-missing",
            detail=f"找不到 cargo 可执行文件：{cargo_argv[0]!r}",
        )
        return record

    record["elapsed_s"] = round(time.time() - started, 2)
    record["exit_code"] = rc

    matches = list(TEST_RESULT_RE.finditer(output))
    passed = sum(int(m.group("passed")) for m in matches)
    failed = sum(int(m.group("failed")) for m in matches)
    ignored = sum(int(m.group("ignored")) for m in matches)
    record.update(test_result_lines=len(matches), passed=passed, failed=failed, ignored=ignored)

    probe_hit = None
    if probe.get("probe_pattern"):
        probe_hit = re.search(probe["probe_pattern"], output, re.MULTILINE) is not None
    record["probe_line"] = probe_hit

    tail = output[-4000:]
    record["output_tail"] = tail

    # 判定顺序：退出码 → 失败数 → 空跑 → 探针行 → SKIP 语义。
    if rc != 0:
        record.update(status="FAIL", fail_kind="exit", detail=f"cargo 退出码 {rc}")
        return record
    if failed > 0:
        record.update(status="FAIL", fail_kind="failed-tests", detail=f"{failed} 个断言失败")
        return record
    # 求和不设上限可伪造：过滤器只命中一个测试，就必须恰好 1 行 test result、passed==1。
    if len(matches) != 1:
        record.update(
            status="FAIL",
            fail_kind="test-result-lines",
            detail=(
                f"期望恰好 1 行 `test result`，实际 {len(matches)} 行："
                "多行累加可以被伪造，必须逐行核对"
            ),
        )
        return record
    if passed != 1:
        record.update(
            status="FAIL",
            fail_kind="zero-selected" if passed == 0 else "unexpected-pass-count",
            detail=(
                f"过滤器只应命中 1 个测试，实际 passed={passed}："
                + (
                    "0 passed 说明测试改名/被删除/清单过期，禁止记为通过"
                    if passed == 0
                    else "多于 1 个说明过滤器过宽或输出被伪造"
                )
            ),
        )
        return record
    if probe.get("probe_pattern") and not probe_hit:
        record.update(
            status="FAIL",
            fail_kind="probe-missing",
            detail=(
                f"未匹配到 PROBE 行 {probe['probe_pattern']!r}："
                "测试可能提前 return（缺 env）或未跑到结尾"
            ),
        )
        return record

    if SKIP_LINE_RE.search(output):
        # SKIP 一律不得折算通过：要么修好环境让探针真跑，要么按 NOT_RUN 记录并阻断。
        record.update(
            status="FAIL",
            fail_kind="skip-not-allowed",
            detail="输出含 SKIP 标记：SKIP 不得折算 PASS（清单已删除 allow_skip 逃生字段）",
        )
        return record

    record.update(status="PASS", detail="")
    return record


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Veil ignored 探针门禁（清单驱动）")
    parser.add_argument("--tier", default="pr", help="要执行的分层：pr | interactive | all")
    parser.add_argument("--manifest", default=None, help="探针清单路径（默认 tests/qa/probe-manifest.json）")
    parser.add_argument(
        "--cargo",
        default=None,
        help="显式指定 cargo（默认用 `rustup which cargo` 或 $CARGO_HOME/bin/cargo；PATH 不被信任）",
    )
    parser.add_argument("--repo-root", default=None, help="cargo 工作目录（默认仓库根）")
    parser.add_argument(
        "--source-scan",
        choices=("cargo", "off"),
        default="cargo",
        help="源码 ignored 集合来源：cargo（默认，唯一可信）| off（仅本地无工具链，记 NOT_RUN）",
    )
    parser.add_argument(
        "--allow-nonstandard-cargo",
        action="store_true",
        help="仅供门禁自检：允许使用非 cargo 可执行文件（会打印醒目横幅）",
    )
    parser.add_argument("--report", default=None, help="结果 JSON 输出路径")
    parser.add_argument("--list", action="store_true", help="只打印选中/未选中，不执行")
    parser.add_argument("--dry-run", action="store_true", help="构造命令但不执行")
    args = parser.parse_args(argv)

    try:
        manifest = qa_manifest.load(args.manifest)
    except qa_manifest.ManifestError as exc:
        log("PROBE-GATE FAIL stage=manifest")
        log(str(exc))
        return 2

    # cargo 身份先验证：源码 ignored 集合只能由真实 cargo 枚举（红队 ST6 G-1）。
    try:
        cargo_argv = resolve_cargo(args.cargo, args.allow_nonstandard_cargo)
    except SystemExit as exc:
        log(str(exc))
        return 2

    scan_cargo = cargo_argv if args.source_scan == "cargo" else None
    try:
        probes, source_status = qa_manifest.validate(
            manifest,
            args.repo_root,
            scan_cargo,
            allow_source_not_run=(scan_cargo is None),
        )
        chosen, rest = qa_manifest.select(probes, args.tier)
    except qa_manifest.ManifestError as exc:
        log("PROBE-GATE FAIL stage=manifest")
        log(str(exc))
        return 2

    expected = qa_manifest.expected_count(manifest, args.tier)
    manifest_path = Path(manifest["_path"])
    workspace = workspace_root_for(manifest_path)

    log(f"PROBE-GATE manifest={manifest_path}")
    log(f"PROBE-GATE sha256={manifest['_sha256']}")
    log(f"PROBE-GATE source_scan={source_status}")
    if source_status != "cargo":
        log(
            "PROBE-GATE NOT_RUN source_scan：未用 cargo 枚举 #[ignore]，"
            "清单与源码的一致性**未经证实**，本次结果不得作为门禁证据"
        )
    log(f"PROBE-GATE tier={args.tier} selected={len(chosen)} expected={expected} "
        f"counts={qa_manifest.describe_counts(probes)}")

    if source_status != "cargo" and not args.dry_run and not args.list:
        # 环境缺失（无链接器）时不再逐个跑探针：那是"假装跑过"，会掩盖真实原因。
        log("")
        log(
            f"PROBE-GATE VERDICT=NOT_RUN tier={args.tier} source_scan=not-run "
            f"selected={len(chosen)}"
        )
        log("PROBE-GATE NOT_RUN reason=source-scan-unavailable：结果不得作为门禁证据")
        return 3

    if args.list:
        for probe in chosen:
            log(f"  SELECT {probe['id']} ({probe['kind']}/{probe['category']}, {probe['profile']})")
        for probe in rest:
            log(f"  SKIP   {probe['id']} (tier={probe['tier']} 不在本次分层)")
        return 0

    # 未选中项必须显式 SKIP，避免"少跑却看起来全绿"。
    for probe in rest:
        log(f"PROBE SKIP id={probe['id']} tier={probe['tier']} reason=tier-not-selected")

    if expected >= 0 and len(chosen) != expected:
        log(
            f"PROBE-GATE FAIL stage=count "
            f"detail=选中 {len(chosen)} 条与清单声明 {expected} 条不符"
        )
        return 1

    records: list[dict[str, Any]] = []
    for probe in chosen:
        log(f"PROBE RUN id={probe['id']} kind={probe['kind']} tier={probe['tier']} "
            f"timeout_s={probe['timeout_s']}")
        record = run_probe(probe, cargo_argv, workspace, args.dry_run)
        records.append(record)
        log(f"PROBE {record['status']} id={record['id']} "
            f"passed={record.get('passed', 0)} failed={record.get('failed', 0)} "
            f"probe_line={record.get('probe_line')} "
            f"{('fail_kind=' + record['fail_kind']) if record.get('fail_kind') else ''} "
            f"elapsed_s={record.get('elapsed_s', 0)}")
        if record["status"] == "FAIL":
            log(f"  detail={record.get('detail', '')}")
            tail = (record.get("output_tail") or "").strip().splitlines()[-25:]
            for line in tail:
                log(f"  out| {line}")

    passed = sum(1 for r in records if r["status"] == "PASS")
    failed = sum(1 for r in records if r["status"] == "FAIL")
    skipped = sum(1 for r in records if r["status"] == "SKIP")
    not_run = sum(1 for r in records if r["status"] == "NOT_RUN")
    blocking_skip = sum(1 for r in records if r["status"] == "SKIP")
    total_passed = sum(int(r.get("passed", 0)) for r in records)

    # 通过数必须与"清单声明的选中数"逐一对齐：多一条少一条都失败。
    count_ok = total_passed == len(chosen)
    if not count_ok:
        log(
            f"PROBE-GATE FAIL stage=asserted-count "
            f"detail=实际通过测试数 {total_passed} 与选中数 {len(chosen)} 不符"
        )

    verdict = (
        "PASS"
        if (
            failed == 0
            and not_run == 0
            and skipped == 0
            and len(chosen) == len(records)
            and count_ok
            and source_status == "cargo"
        )
        else "FAIL"
    )
    if args.dry_run:
        verdict = "NOT_RUN"
    elif source_status != "cargo":
        # 源码一致性未经证实：只能是 NOT_RUN，绝不能是 PASS。
        verdict = "NOT_RUN"

    log("")
    log(f"PROBE-GATE VERDICT={verdict} tier={args.tier} source_scan={source_status} "
        f"selected={len(chosen)} passed={passed} failed={failed} skipped={skipped} "
        f"not_run={not_run} asserted={total_passed} blocking_skip={blocking_skip} "
        f"unselected={len(rest)}")

    if args.report:
        report = {
            "schema_version": 1,
            "gate": "probe-gate",
            "tier": args.tier,
            "source_scan": source_status,
            "manifest": str(manifest_path),
            "manifest_sha256": manifest["_sha256"],
            "selected": len(chosen),
            "expected": expected,
            "passed": passed,
            "failed": failed,
            "asserted": total_passed,
            "skipped": skipped,
            "not_run": not_run,
            "blocking_skip": blocking_skip,
            "unselected": [{"id": p["id"], "tier": p["tier"], "status": "SKIP(tier-not-selected)"} for p in rest],
            "verdict": verdict,
            "probes": records,
        }
        report_path = Path(args.report)
        if not report_path.is_absolute():
            report_path = workspace / report_path
        report_path.parent.mkdir(parents=True, exist_ok=True)
        report_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        log(f"PROBE-GATE report={report_path}")

    # 约定（ST6 D1）：环境缺失（无链接器）→ NOT_RUN / exit 3，既不算 PASS 也不算 FAIL；
    # 目标平台（Windows CI）上缺链接器必须 FAIL —— 见 qa_manifest 的 reason 判定。
    if verdict == "NOT_RUN" and not args.dry_run:
        log("PROBE-GATE NOT_RUN reason=source-scan-unavailable：结果不得作为门禁证据")
        return 3
    return 0 if verdict == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())

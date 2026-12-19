#!/usr/bin/env python3
"""Veil `#[ignore]` 探针清单的加载与校验（门禁唯一事实源）。

设计约束：
- 清单是**唯一事实源**：探针的 package / target / 环境变量 / 分层 / 超时只允许写在这里。
- 计数是硬断言：`expected_total` / `expected_unique_tests` / `expected_by_tier`
  任何一项与 `probes` 实际内容不符即判失败。新增或删除一行 `#[ignore]`
  测试而不同步本文件时，门禁必须变红，而不是静默少跑。

本模块不执行任何进程，只做解析与校验，便于被自检脚本单独调用。
"""

from __future__ import annotations

import hashlib
import json
import os
import re
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1

# 允许的分层：pr = 每个 PR/push 都跑；interactive = 交互桌面 + 固定规格机器。
VALID_TIERS = ("pr", "interactive")
VALID_KINDS = ("perf", "pathological", "fuzz", "diagnostic", "evidence", "child")
VALID_TARGET_KINDS = ("lib", "test")
VALID_PROFILES = ("debug", "release")

# child 探针由父测试以环境变量拉起；缺 env 时测试自身必须失败，这里也强制要求声明。
CHILD_REQUIRED_ENV = {
    "pathological_eval_child": ("VEIL_PATHOLOGICAL_EVAL",),
    "pathological_oom_child": ("VEIL_PATHOLOGICAL_OOM",),
}

# 源码侧的 ignored 集合**只由 cargo 产生**：`cargo test -- --ignored --list`。
# 任何文本正则都无法覆盖 `///` 文档注释、raw string、cfg_attr、include!、
# macro_rules! 生成的测试（红队 ST6 G-1 的 B1–B5），因此这里不做正则扫描。
HARNESS_LINE_SUFFIX = ": test"


class ManifestError(RuntimeError):
    """清单结构或计数不合法。消息直接进 CI 日志，必须可整改。"""


def default_manifest_path() -> Path:
    return Path(__file__).resolve().parents[2] / "tests" / "qa" / "probe-manifest.json"


def default_repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


ANSI_RE = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")

# 链接器缺失的特征串。真实 workspace 里 `linker `cc` not found` 出现在输出前部
# （第 7/14 行），所以必须扫**完整输出**，不能只看尾部若干行（ST6 D-1）。
LINKER_FAILURE_PATTERNS = (
    r"linker .*not found",
    r"linker .*not recognized",
    r"unable to find library -lc",
    r"cannot find -lc",
    r"link\.exe.*not found",
    r"LINK : fatal error",
    r"failed to find tool.*cc",
)


def looks_like_linker_failure(output: str) -> bool:
    """判断 cargo 失败是否源于"本机没有可用链接器"。

    去 ANSI 后扫完整输出；同时兼容 stderr/stdout 混排与中文镜像的乱序行。
    """
    text = ANSI_RE.sub("", output or "")
    return any(re.search(pattern, text, re.IGNORECASE) for pattern in LINKER_FAILURE_PATTERNS)


class SourceScanUnavailable(RuntimeError):
    """无法用 cargo 得到 ignored 集合（缺工具链、缺链接器、包名错、编译失败）。

    reason:
      - "linker-missing"：目标平台之外缺 C 链接器 → 记 NOT_RUN（D1），不算测试失败；
      - "build-failed" / "unknown"：真失败，判 FAIL。
    """

    def __init__(self, message: str, reason: str = "unknown") -> None:
        super().__init__(message)
        self.reason = reason


def collect_ignored_via_cargo(
    packages: list[str],
    cargo_argv: list[str],
    cwd: Path | str,
) -> dict[str, list[tuple[str, str]]]:
    """逐包执行 `cargo test --locked -p <pkg> -- --ignored --list`。

    返回 `{测试名: [(包名, 完整路径), ...]}`。保留完整路径 `mod::sub::name`，
    因为不同模块下的同名 ignored 测试必须能被区分（红队 ST6 BYPASS-1）：
    只取最后一段会让"新增一个同名不同模块的 ignored 测试"完全隐身。
    """
    import subprocess

    found: dict[str, list[tuple[str, str]]] = {}
    for package in packages:
        argv = list(cargo_argv) + [
            "test",
            "--locked",
            "--package",
            package,
            "--",
            "--ignored",
            "--list",
        ]
        try:
            proc = subprocess.run(
                argv,
                cwd=str(cwd),
                capture_output=True,
                text=True,
                errors="replace",
                timeout=1800,
            )
        except OSError as exc:
            raise SourceScanUnavailable(f"无法执行 {argv[0]!r}：{exc}") from exc
        if proc.returncode != 0:
            full = (proc.stdout or "") + (proc.stderr or "")
            tail = " / ".join(full.strip().splitlines()[-5:])
            raise SourceScanUnavailable(
                f"`{' '.join(argv)}` 退出码 {proc.returncode}：{tail}",
                reason="linker-missing" if looks_like_linker_failure(full) else "build-failed",
            )
        for line in proc.stdout.splitlines():
            line = line.strip()
            if not line.endswith(HARNESS_LINE_SUFFIX):
                continue
            full_path = line[: -len(HARNESS_LINE_SUFFIX)].strip()
            if not full_path:
                raise SourceScanUnavailable(
                    f"`{' '.join(argv)}` 输出了无法解析的测试行：{line!r}"
                )
            # 逐行解析：每一行都必须归到某个测试名，不允许"只取最后一条"。
            name = full_path.split("::")[-1]
            if not name:
                raise SourceScanUnavailable(
                    f"`{' '.join(argv)}` 的行缺少测试名：{line!r}"
                )
            entry = (package, full_path)
            bucket = found.setdefault(name, [])
            if entry not in bucket:  # 同一测试在多个 target 重复打印时去重
                bucket.append(entry)
    return found


def load(path: Path | str | None = None) -> dict[str, Any]:
    p = Path(path) if path else default_manifest_path()
    if not p.is_file():
        raise ManifestError(f"探针清单不存在：{p}")
    try:
        raw = p.read_text(encoding="utf-8")
    except OSError as exc:  # pragma: no cover - 权限/编码异常
        raise ManifestError(f"探针清单不可读：{p}（{exc}）") from exc
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise ManifestError(f"探针清单不是合法 JSON：{p}（{exc}）") from exc
    data["_path"] = str(p)
    data["_sha256"] = hashlib.sha256(raw.encode("utf-8")).hexdigest()
    return data


def validate(
    manifest: dict[str, Any],
    repo_root: Path | str | None = None,
    cargo_argv: list[str] | None = None,
    allow_source_not_run: bool = False,
) -> tuple[list[dict[str, Any]], str]:
    """校验并返回 (probes, source_status)。任何不合法都抛 ManifestError。

    source_status ∈ {"cargo", "not-run"}：`not-run` 表示没有工具链、
    ignored 集合**未经证实**，调用方不得把它当 PASS（红队 ST6 G-1）。
    """

    problems: list[str] = []

    if manifest.get("schema_version") != SCHEMA_VERSION:
        problems.append(
            f"schema_version 必须是 {SCHEMA_VERSION}，实际 {manifest.get('schema_version')!r}"
        )

    probes = manifest.get("probes")
    if not isinstance(probes, list) or not probes:
        raise ManifestError("探针清单缺少非空的 probes 数组")

    seen_ids: set[str] = set()
    for index, probe in enumerate(probes):
        where = f"probes[{index}]"
        if not isinstance(probe, dict):
            problems.append(f"{where} 必须是对象")
            continue

        pid = probe.get("id")
        if not isinstance(pid, str) or not pid.strip():
            problems.append(f"{where} 缺少 id")
            continue
        where = f"probes[{index}]({pid})"
        if pid in seen_ids:
            problems.append(f"{where} id 重复")
        seen_ids.add(pid)

        if not isinstance(probe.get("test"), str) or not probe["test"].strip():
            problems.append(f"{where} 缺少 test（Rust 测试函数名，用于 cargo 过滤器）")
        if not isinstance(probe.get("package"), str) or not probe["package"].strip():
            problems.append(f"{where} 缺少 package")

        target = probe.get("target")
        if not isinstance(target, dict) or target.get("kind") not in VALID_TARGET_KINDS:
            problems.append(f"{where} target.kind 必须是 {VALID_TARGET_KINDS} 之一")
        elif target["kind"] == "test" and not isinstance(target.get("name"), str):
            problems.append(f"{where} target.kind=test 时必须给 target.name（cargo --test 名）")

        if probe.get("kind") not in VALID_KINDS:
            problems.append(f"{where} kind 必须是 {VALID_KINDS} 之一")
        if probe.get("tier") not in VALID_TIERS:
            problems.append(f"{where} tier 必须是 {VALID_TIERS} 之一")
        if probe.get("profile") not in VALID_PROFILES:
            problems.append(f"{where} profile 必须是 {VALID_PROFILES} 之一")

        timeout = probe.get("timeout_s")
        if not isinstance(timeout, int) or timeout <= 0:
            problems.append(f"{where} timeout_s 必须是正整数秒")

        # allow_skip 已删除：任何 SKIP 都不得折算通过，探针要么真跑要么按 NOT_RUN 阻断。
        if "allow_skip" in probe:
            problems.append(
                f"{where} 不允许 allow_skip 字段：SKIP 不得折算 PASS，"
                "环境不满足请登记为 NOT_RUN 并阻断"
            )

        env = probe.get("env", {})
        if not isinstance(env, dict) or any(
            not isinstance(k, str) or not isinstance(v, str) for k, v in env.items()
        ):
            problems.append(f"{where} env 必须是字符串到字符串的对象")

        pattern = probe.get("probe_pattern", None)
        # 不允许 null：null 等于"这条探针不要求任何完成证据"，会把空跑合法化。
        if not isinstance(pattern, str) or not pattern.strip():
            problems.append(
                f"{where} probe_pattern 必须是精确正则（不允许 null）："
                "每条探针都必须输出可机器验证的 PROBE 行"
            )
        else:
            try:
                re.compile(pattern)
            except re.error as exc:
                problems.append(f"{where} probe_pattern 不是合法正则：{exc}")

        # child 探针：环境变量必须齐备，否则子进程会空跑。
        if probe.get("kind") == "child":
            for key in CHILD_REQUIRED_ENV.get(probe.get("test", ""), ()):
                if key not in env:
                    problems.append(f"{where} child 探针必须声明 env.{key}")

        if not probe.get("reason"):
            problems.append(f"{where} 缺少 reason（为什么 ignore、如何判定）")

    if problems:
        raise ManifestError("探针清单不合法：\n- " + "\n- ".join(problems))

    # ---- 计数硬断言：清单增删一行必须失败 ----
    total = len(probes)
    unique_tests = len({probe["test"] for probe in probes})
    by_tier = {tier: sum(1 for p in probes if p["tier"] == tier) for tier in VALID_TIERS}

    if manifest.get("expected_total") != total:
        problems.append(
            f"expected_total={manifest.get('expected_total')} 与实际行数 {total} 不符："
            "新增/删除探针必须同步更新清单的计数常量"
        )
    if manifest.get("expected_unique_tests") != unique_tests:
        problems.append(
            f"expected_unique_tests={manifest.get('expected_unique_tests')} 与实际唯一测试数 "
            f"{unique_tests} 不符"
        )
    declared_tiers = manifest.get("expected_by_tier") or {}
    for tier in VALID_TIERS:
        if declared_tiers.get(tier) != by_tier[tier]:
            problems.append(
                f"expected_by_tier.{tier}={declared_tiers.get(tier)} 与实际 {by_tier[tier]} 不符"
            )
    if set(declared_tiers) - set(VALID_TIERS):
        problems.append(f"expected_by_tier 出现未知分层：{sorted(set(declared_tiers) - set(VALID_TIERS))}")

    if problems:
        raise ManifestError("探针清单计数不一致：\n- " + "\n- ".join(problems))

    # ---- 与源码双向对账：缺失、多发、包归属都必须失败 ----
    # 事实源 = `cargo test -- --ignored --list`（编译器枚举），不是正则。
    source_status = "cargo"
    # 逐行对账：同名 test 允许多行（不同 module_path），因此不能按 test 建字典，
    # 否则第一行会被第二行覆盖，第一行的 module_path 写错也不会被发现（D2）。
    rows_by_name: dict[str, list[dict[str, Any]]] = {}
    for probe in probes:
        rows_by_name.setdefault(probe["test"], []).append(probe)
    packages = sorted({probe["package"] for probe in probes})
    if cargo_argv is None:
        if not allow_source_not_run:
            problems.append(
                "未能取得源码 ignored 集合：缺少 cargo 或未提供 cargo 命令。"
                "不允许以正则结果冒充源码事实，也不允许把未证实当通过。"
            )
        else:
            source_status = "not-run"
    else:
        try:
            source = collect_ignored_via_cargo(packages, cargo_argv, repo_root or default_repo_root())
        except SourceScanUnavailable as exc:
            # D1：目标平台是 Windows（CI 有 MSVC 链接器），缺链接器必须 FAIL；
            # 其它平台缺链接器属环境边界，记 NOT_RUN，不能当测试失败，也不能折算 PASS。
            if exc.reason == "linker-missing" and os.name != "nt":
                source_status = "not-run"
            else:
                problems.append(f"cargo --ignored --list 失败：{exc}")
        else:
            ambiguous = sorted(
                f"{name}@{pkg}（{len(paths)} 处：{', '.join(p for _, p in paths)}）"
                for name, paths in source.items()
                if len({p for _, p in paths}) > 1
                for pkg in {pkg for pkg, _ in paths}
            )
            if ambiguous:
                problems.append(
                    "同名 ignored 测试出现在多个模块，清单无法唯一定位（必须用 module_path 区分）："
                    + "; ".join(ambiguous)
                )
            unregistered = sorted(set(source) - set(rows_by_name))
            phantom = sorted(set(rows_by_name) - set(source))
            mismatched = []
            # 逐行比对：每一行都必须自己过 package / module_path 断言。
            for name, rows in rows_by_name.items():
                if name not in source:
                    continue
                pairs = source[name]
                src_packages = {pkg for pkg, _ in pairs}
                src_paths = {path for _, path in pairs}
                for row in rows:
                    if row["package"] not in src_packages:
                        mismatched.append(
                            f"{name}(清单 package={row['package']}, cargo={sorted(src_packages)})"
                        )
                    module = row.get("module_path")
                    if module is not None and module not in src_paths:
                        mismatched.append(
                            f"{name}(清单 module_path={module}, cargo={sorted(src_paths)})"
                        )
            if unregistered:
                problems.append(
                    "源码中有 #[ignore] 但清单未登记（新增探针必须进 tests/qa/probe-manifest.json 并同步计数）："
                    + ", ".join(unregistered)
                )
            if phantom:
                problems.append(
                    "清单登记了 cargo 列表里不存在的 ignored 测试（已删除/改名/去掉 #[ignore] 都必须同步清单）："
                    + ", ".join(phantom)
                )
            if mismatched:
                problems.append("清单与 cargo 归属不一致：" + ", ".join(sorted(mismatched)))

    # tier 变化无法单独识别时，至少保证"pr 集合"与声明计数严格一致；
    # 任何一条被改 tier 都会让下面的计数断言失败。
    pr_ids = sorted(p["id"] for p in probes if p["tier"] == "pr")
    declared_pr = manifest.get("expected_pr_ids")
    if isinstance(declared_pr, list) and sorted(declared_pr) != pr_ids:
        problems.append(
            "expected_pr_ids 与实际 pr 分层不一致（改 tier 必须显式更新该列表）："
            f"声明 {sorted(declared_pr)} vs 实际 {pr_ids}"
        )

    if problems:
        raise ManifestError("探针清单与源码不一致：\n- " + "\n- ".join(problems))

    return probes, source_status


def select(probes: list[dict[str, Any]], tier: str) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """按分层切分：返回 (选中, 未选中)。tier='all' 选中全部。"""
    if tier == "all":
        return list(probes), []
    if tier not in VALID_TIERS:
        raise ManifestError(f"未知分层 {tier!r}，只允许 {VALID_TIERS} 或 all")
    chosen = [p for p in probes if p["tier"] == tier]
    rest = [p for p in probes if p["tier"] != tier]
    return chosen, rest


def expected_count(manifest: dict[str, Any], tier: str) -> int:
    if tier == "all":
        return int(manifest.get("expected_total", 0))
    return int((manifest.get("expected_by_tier") or {}).get(tier, -1))


def cargo_argv(probe: dict[str, Any]) -> list[str]:
    """构造单条探针的 cargo test 命令（不含可执行文件本身）。"""
    argv = ["test", "--locked", "--package", probe["package"]]
    target = probe["target"]
    if target["kind"] == "lib":
        argv.append("--lib")
    else:
        argv.extend(["--test", target["name"]])
    if probe["profile"] == "release":
        argv.append("--release")
    argv.extend(["--", "--ignored", "--nocapture", "--test-threads=1", probe["test"]])
    return argv


def describe_counts(probes: list[dict[str, Any]]) -> str:
    by_tier = {tier: sum(1 for p in probes if p["tier"] == tier) for tier in VALID_TIERS}
    unique = len({p["test"] for p in probes})
    return f"rows={len(probes)} unique_tests={unique} " + " ".join(
        f"{tier}={by_tier[tier]}" for tier in VALID_TIERS
    )

#!/usr/bin/env python3
"""release.yml × ci.yml 门禁同构检查（P0 审计 §2.3 / §5.3，红队 ST6 第 3、5 项）。

只做 CI 侧静态自查是不够的：release/CI 的差异必须**让门禁变红**。
本脚本直接解析 `.github/workflows/release.yml` 的 job/step，与 ci.yml 对账，
逐条判定发布侧缺失的门禁。

设计立场（fail-closed）：
- 解析失败 = FAIL。
- 找不到 `release.yml` = FAIL。
- 判定依据是 release.yml 的**实际文本**，不是文档承诺。

用法：
    python tools/verify/release_parity.py
    python tools/verify/release_parity.py --verbose
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parents[2]
WORKFLOWS = REPO / ".github" / "workflows"

# GitHub 托管的 windows-* 标签都是非交互 Session 0，不能承载 tier-0 冒烟。
HOSTED_WINDOWS_LABEL = re.compile(r"^windows-(latest|\d{4})$", re.IGNORECASE)

# release.yml 中允许未加 --locked 的 cargo 子命令（不存在例外时保持空）。
LOCKED_EXEMPT = set()

CARGO_RUN_RE = re.compile(r"cargo\s+(build|test|clippy|check|run)\b[^\n]*", re.IGNORECASE)

SMOKE_SCRIPT = REPO / "tools" / "smoke_launch.ps1"

# `-Mode release` / `-Mode:release` 都算显式传参。
MODE_ARG_RE = re.compile(r"-Mode\s*:?\s*['\"]?([A-Za-z]+)")


def load_yaml(path: Path) -> dict[str, Any]:
    import yaml  # 缺 PyYAML 必须失败，不允许"跳过检查算通过"

    return yaml.safe_load(path.read_text(encoding="utf-8")) or {}


def iter_steps(workflow: dict[str, Any]):
    for job_name, job in (workflow.get("jobs") or {}).items():
        for index, step in enumerate(job.get("steps") or []):
            yield job_name, index, step or {}, job


def step_text(step: dict[str, Any]) -> str:
    parts = [str(step.get("run") or ""), str(step.get("with") or ""), str(step.get("name") or "")]
    return "\n".join(parts)


def workflow_run_text(workflow: dict[str, Any]) -> str:
    return "\n".join(step_text(step) for _, _, step, _ in iter_steps(workflow))


def workflow_run_only_text(workflow: dict[str, Any]) -> str:
    """只取 `run:` 的值：step 名字里出现 `cargo clippy …` 不能冒充真实命令。"""
    return "\n".join(str(step.get("run") or "") for _, _, step, _ in iter_steps(workflow))


def declared_components(workflow: dict[str, Any]) -> set[str]:
    """收集工具链组件声明，三种写法都要认（否则手写 rustup 永远判缺）：

    1. `uses: dtolnay/rust-toolchain` + `with.components: rustfmt, clippy`
    2. `rustup toolchain install 1.99.1 --component rustfmt,clippy`
    3. `rustup component add rustfmt clippy`
    """
    found: set[str] = set()
    for _, _, step, _ in iter_steps(workflow):
        with_ = step.get("with") or {}
        if "rust-toolchain" in str(step.get("uses") or ""):
            for part in re.split(r"[,\s]+", str(with_.get("components") or "")):
                if part:
                    found.add(part)
        run = str(step.get("run") or "")
        for line in run.splitlines():
            if "rustup" not in line:
                continue
            tokens = line.split()
            if "--component" in line or "--components" in line:
                take = False
                for token in tokens:
                    if token in ("--component", "--components"):
                        take = True
                        continue
                    if token.startswith("-"):
                        take = False
                        continue
                    if take:
                        found.update(p for p in re.split(r"[,\s]+", token) if p)
            if "component add" in line:
                after = line.split("component add", 1)[1].split("--")[0]
                for token in after.split():
                    if token and not token.startswith("-"):
                        found.update(p for p in re.split(r"[,\s]+", token) if p)
    return found


def smoke_default_mode(script: Path) -> str | None:
    """读取 smoke 脚本里 `$Mode` 的默认值。

    `tools/smoke_launch.ps1` 的 `$Mode = 'release'` 就是默认值本身：release.yml
    不写 `-Mode` 时 PowerShell 用的正是它，行为与显式 `-Mode release` 完全等价。
    因此判定必须按**行为**而不是按字面：只有默认值被改成 diagnostic（或解析不到）
    时，省略 `-Mode` 才算缺 release 模式。
    """
    try:
        text = script.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None
    match = re.search(r"\$Mode\s*=\s*['\"](release|diagnostic)['\"]", text)
    return match.group(1) if match else None


def smoke_mode_verdict(text: str, default_mode: str | None) -> tuple[bool, str]:
    """判断冒烟步骤是否等价于 release 模式（返回 (是否通过, 判定依据)）。"""
    explicit = MODE_ARG_RE.findall(text)
    if "diagnostic" in explicit:
        return False, f"显式 diagnostic={explicit}：零断言下通过等于伪造绿"
    if "release" in explicit:
        return True, "显式 -Mode release"
    if default_mode == "release":
        return True, "省略 -Mode；smoke_launch.ps1 默认 $Mode='release'，行为等价"
    return False, f"省略 -Mode 且脚本默认={default_mode or '无法解析'}，不构成 release 模式"


def smoke_degradation(script: Path) -> tuple[bool, str]:
    """校验降级态语义：`not-run-non-interactive` 必须存在且**不得**被判成通过。

    文本层只保留两条"这个名字必须在"的断言；真正决定绿/红的是结构判定
    `smoke_exit_and_status()`（exit 白名单 + `$status` 锁定，ST9 N11/N12）。
    """
    try:
        text = script.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return False, f"找不到冒烟脚本：{script}"

    problems: list[str] = []
    if "not-run-non-interactive" not in text:
        problems.append("未实现状态 not-run-non-interactive：降级态无法与 PASS 区分")
    if not re.search(
        r"\$statusLabel\s*=\s*if\s*\(\s*\$stage\s*-eq\s*'not-run-non-interactive'\s*\)\s*\{\s*'NOT_RUN'\s*\}",
        text,
    ):
        problems.append("降级态未映射为 NOT_RUN 标签")
    if "pass-degraded" in text:
        problems.append("脚本仍残留已废弃的 pass-degraded 状态名")
    structural, summary = smoke_exit_and_status(text)
    problems.extend(structural)
    return (not problems), ("；".join(problems) if problems else summary)


def mask_ps(text: str) -> str:
    """把注释与字符串**内容**替换成空格，**保持字符偏移不变**。

    这样可以用掩码做大括号/语句切分，同时用原始文本切片读取条件里的字符串常量
    （例如 `'diagnostic'`、`'not-run-non-interactive'`）。
    """
    out: list[str] = []
    i = 0
    n = len(text)
    state = "code"  # code | line_comment | block_comment | single | double
    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if state == "code":
            if ch == "<" and nxt == "#":
                state = "block_comment"
                out.append("  ")
                i += 2
                continue
            if ch == "#":
                state = "line_comment"
                out.append(" ")
                i += 1
                continue
            if ch == "'":
                state = "single"
                out.append(ch)
                i += 1
                continue
            if ch == '"':
                state = "double"
                out.append(ch)
                i += 1
                continue
            out.append(ch)
            i += 1
            continue
        if state == "line_comment":
            if ch == "\n":
                state = "code"
                out.append("\n")
            else:
                out.append(" ")
            i += 1
            continue
        if state == "block_comment":
            if ch == "#" and nxt == ">":
                state = "code"
                out.append("  ")
                i += 2
                continue
            out.append("\n" if ch == "\n" else " ")
            i += 1
            continue
        # 字符串内部：保留换行与引号边界，其余内容抹掉
        if state == "single" and ch == "'":
            state = "code"
            out.append(ch)
            i += 1
            continue
        if state == "double" and ch == '"':
            state = "code"
            out.append(ch)
            i += 1
            continue
        out.append("\n" if ch == "\n" else " ")
        i += 1
    return "".join(out)


def compact_ps(fragment: str) -> str:
    """归一化：折叠空白、统一引号、去括号旁空格，便于等价比较（ST8 N12）。"""
    text = re.sub(r"\s+", "", fragment)
    text = text.replace('"', "'")
    return text.lower()


def frame_header(masked: str, raw: str, open_index: int) -> tuple[str, str]:
    """返回 `{` 所在语句块的 (kind, condition)，kind ∈ function/if/else/block。"""
    start = max(masked.rfind("\n", 0, open_index), masked.rfind(";", 0, open_index),
                masked.rfind("{", 0, open_index), masked.rfind("}", 0, open_index))
    header_masked = masked[start + 1 : open_index]
    function = re.search(r"\bfunction\s+([\w-]+)", header_masked, re.IGNORECASE)
    if function:
        return "function", function.group(1)
    if re.search(r"\b(if|elseif)\s*\(", header_masked, re.IGNORECASE):
        open_paren = header_masked.rfind("(")
        depth = 0
        close_paren = -1
        for offset in range(start + 1 + open_paren, len(masked)):
            if masked[offset] == "(":
                depth += 1
            elif masked[offset] == ")":
                depth -= 1
                if depth == 0:
                    close_paren = offset
                    break
        if close_paren > 0:
            return "if", raw[start + 1 + open_paren + 1 : close_paren]
        return "if", ""
    if re.search(r"\belse\b", header_masked, re.IGNORECASE):
        return "else", ""
    return "block", ""


def analyze_ps(text: str) -> dict[str, Any]:
    """结构性解析：exit 语句、`$status` 赋值、以及它们所在的语句块链。"""
    masked = mask_ps(text)
    stack: list[int] = []
    frames: list[dict[str, Any]] = []
    for index, char in enumerate(masked):
        if char == "{":
            kind, condition = frame_header(masked, text, index)
            stack.append(len(frames))
            frames.append({"kind": kind, "condition": condition, "open": index, "close": None})
        elif char == "}" and stack:
            frames[stack.pop()]["close"] = index
    for frame in frames:
        if frame["close"] is None:
            frame["close"] = len(masked)

    def chain(offset: int) -> list[dict[str, Any]]:
        return sorted(
            (f for f in frames if f["open"] < offset < f["close"]),
            key=lambda f: f["open"],
        )

    exits: list[dict[str, Any]] = []
    for match in re.finditer(r"(?<![A-Za-z0-9_-])exit(?![A-Za-z0-9_-])\s*([^\s;}\)]*)", masked, re.IGNORECASE):
        code = match.group(1).strip()
        enclosing = chain(match.start())
        functions = [f["condition"] for f in enclosing if f["kind"] == "function"]
        guards = [compact_ps(f["condition"]) for f in enclosing if f["kind"] in ("if", "else")]
        exits.append(
            {
                "line": masked.count("\n", 0, match.start()) + 1,
                "code": code,
                "guards": guards,
                "function": functions[-1] if functions else None,
            }
        )

    assignments: list[dict[str, Any]] = []
    for match in re.finditer(
        r"\$(?:script:)?status(?![A-Za-z0-9_:])\s*([-+*/]{0,2}=)", masked, re.IGNORECASE
    ):
        line_end = text.find("\n", match.end())
        line_end = len(text) if line_end < 0 else line_end
        enclosing = chain(match.start())
        assignments.append(
            {
                "line": masked.count("\n", 0, match.start()) + 1,
                "operator": match.group(1),
                "value": text[match.end() : line_end],
                "guards": [compact_ps(f["condition"]) for f in enclosing if f["kind"] in ("if", "else")],
                "function": next(
                    (f["condition"] for f in enclosing if f["kind"] == "function"), None
                ),
            }
        )
    return {"exits": exits, "assignments": assignments, "masked": masked}


# 真实脚本的 exit 基线：3 条 FAIL 路径 `exit 1` + 1 条 diagnostic `exit 0` + 1 条成功收尾 `exit 0`。
EXPECTED_EXITS = 5
EXPECTED_EXIT_ONE = 3
EXPECTED_EXIT_ZERO = 2
STATUS_TERNARY_RE = re.compile(
    r"^if\((?P<cond>[^()]+)\)\{'(?P<then>[a-z]+)'\}else\{'(?P<else>[a-z]+)'\}$"
)
STATUS_CONDITIONS = {"$stage-eq'pass'", "'pass'-eq$stage"}


def smoke_exit_and_status(text: str) -> tuple[list[str], str]:
    """exit 白名单 + `$status` 锁定（ST9 N11/N12）。

    判定全部基于结构：枚举每条 exit、它的守卫链、它是否在函数体内；锁定 `$status`
    只有一处顶层初始化三元式。引号风格与 `-eq` 操作数顺序已归一化，合法重构保持绿。
    """
    analysis = analyze_ps(text)
    exits = analysis["exits"]
    assignments = analysis["assignments"]
    problems: list[str] = []

    if len(exits) != EXPECTED_EXITS:
        problems.append(
            f"exit 语句数={len(exits)}，基线 {EXPECTED_EXITS}：新增/删除退出点必须显式评审"
        )
    ones = [e for e in exits if e["code"] == "1"]
    zeros = [e for e in exits if e["code"] == "0"]
    indirect = [e for e in exits if e["code"] not in ("0", "1")]
    if indirect:
        problems.append(
            "非字面量退出口（禁止变量间接 exit）："
            + ", ".join(f"line {e['line']} `exit {e['code']}`" for e in indirect)
        )
    if len(ones) != EXPECTED_EXIT_ONE:
        problems.append(f"`exit 1` 条数={len(ones)}，基线 {EXPECTED_EXIT_ONE}")
    if len(zeros) != EXPECTED_EXIT_ZERO:
        problems.append(f"`exit 0` 条数={len(zeros)}，基线 {EXPECTED_EXIT_ZERO}")

    for exit_site in exits:
        if exit_site["function"]:
            problems.append(
                f"line {exit_site['line']}：exit 位于函数 `{exit_site['function']}` 内（函数包装退出）"
            )

    diagnostic_zero = [
        e
        for e in zeros
        if any("$mode-eq'diagnostic'" in g and "not-run-non-interactive" in g for g in e["guards"])
    ]
    unguarded_zero = [e for e in zeros if not e["guards"]]
    if len(diagnostic_zero) != 1:
        problems.append(
            f"diagnostic 分支内的 `exit 0` 应恰有 1 条，实际 {len(diagnostic_zero)}"
            "（唯一允许以 0 退出的降级态入口）"
        )
    if len(unguarded_zero) != 1:
        problems.append(
            f"唯一的成功收尾 `exit 0` 应无守卫且恰有 1 条，实际 {len(unguarded_zero)}"
        )
    if zeros and exits and zeros[-1] is not exits[-1]:
        problems.append("最后一条 exit 不是收尾 `exit 0`：其后仍有退出点，收尾语义不可证")
    fail_guard = [
        e for e in ones if e["guards"] and e["guards"][-1] == "$status-eq'fail'"
    ]
    if not fail_guard:
        problems.append("缺少 `if ($status -eq 'FAIL') { exit 1 }`：FAIL 态不再必然非零退出")
    elif unguarded_zero and fail_guard[0]["line"] > unguarded_zero[0]["line"]:
        problems.append("`$status -eq 'FAIL'` 的 exit 1 位于收尾 exit 0 之后：降级态会走到 exit 0")

    # ---- `$status` 锁定 ----
    if len(assignments) != 1:
        problems.append(
            "`$status` 赋值应恰有 1 处（初始化三元式），实际 "
            f"{len(assignments)} 处："
            + ", ".join(f"line {a['line']} `{a['operator']}`" for a in assignments)
        )
    else:
        assignment = assignments[0]
        if assignment["function"]:
            problems.append(f"`$status` 在函数 `{assignment['function']}` 内赋值（函数包装改写）")
        if assignment["guards"]:
            problems.append(
                f"`$status` 赋值位于条件块内（{assignment['guards'][:2]}）：只允许顶层初始化"
            )
        if assignment["operator"] != "=":
            problems.append(f"`$status` 使用 `{assignment['operator']}` 复合赋值")
        ternary = STATUS_TERNARY_RE.match(compact_ps(assignment["value"]))
        if not ternary:
            problems.append(
                "`$status` 不是 `if (<cond>) { 'PASS' } else { 'FAIL' }` 三元式："
                f"`{assignment['value'].strip()[:72]}`"
            )
        else:
            if ternary.group("cond") not in STATUS_CONDITIONS:
                problems.append(
                    f"`$status` 的 PASS 条件被放宽：`{ternary.group('cond')}`（只允许 stage 等于 pass）"
                )
            if ternary.group("then") != "pass" or ternary.group("else") != "fail":
                problems.append(
                    f"`$status` 的分支字面量异常：then={ternary.group('then')} else={ternary.group('else')}"
                )

    summary = (
        f"exit={len(exits)}(1×{len(ones)}/0×{len(zeros)}) status_assignments={len(assignments)}"
    )
    return problems, summary


def continue_on_error_sites(workflow: dict[str, Any]) -> list[str]:
    """返回所有 `continue-on-error` 位置（job 级与 step 级都要查）。

    `needs`/`if` 都无法让它在 GitHub 上"变回真失败"：一旦标记，
    该 step/job 失败不会影响整体结论，等于把门禁变成告警。
    """
    sites: list[str] = []
    for job_name, job in (workflow.get("jobs") or {}).items():
        job = job or {}
        if "continue-on-error" in job:
            sites.append(f"job:{job_name}")
        for index, step in enumerate(job.get("steps") or []):
            step = step or {}
            if "continue-on-error" in step:
                sites.append(f"job:{job_name}/step[{index}]={step.get('name') or step.get('uses') or 'run'}")
    return sites


results: list[tuple[str, str, str, str]] = []


def check(name: str, ok: bool, detail: str = "", category: str = "release") -> None:
    """category: `ci` = CI 侧门禁缺陷；`release` = release.yml 真实缺口。"""
    status = "PASS" if ok else "FAIL"
    results.append((name, status, detail, category))
    print(f"[{status}][{category}] {name}" + (f" — {detail}" if detail else ""), flush=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="release.yml × ci.yml 同构检查")
    parser.add_argument("--verbose", action="store_true")
    parser.add_argument("--release", default=None, help="release.yml 路径（自检注入变异用）")
    parser.add_argument("--ci", default=None, help="ci.yml 路径（自检注入变异用）")
    parser.add_argument("--smoke-script", default=None, help="smoke_launch.ps1 路径（自检注入变异用）")
    args = parser.parse_args(argv)

    release_path = Path(args.release) if args.release else WORKFLOWS / "release.yml"
    ci_path = Path(args.ci) if args.ci else WORKFLOWS / "ci.yml"
    smoke_path = Path(args.smoke_script) if args.smoke_script else SMOKE_SCRIPT

    try:
        import yaml  # noqa: F401
    except ImportError:
        print("[FAIL] 依赖 PyYAML 缺失：release/CI 差异无法解析，按 fail-closed 判失败")
        print("RELEASE-PARITY VERDICT=FAIL")
        return 1

    if not release_path.is_file():
        print(f"[FAIL] 找不到 {release_path}")
        print("RELEASE-PARITY VERDICT=FAIL")
        return 1

    try:
        release = load_yaml(release_path)
        ci = load_yaml(ci_path)
    except Exception as exc:  # noqa: BLE001 - 解析错误必须原样暴露
        print(f"[FAIL] workflow 解析失败：{exc}")
        print("RELEASE-PARITY VERDICT=FAIL")
        return 1
    check("release.yml 可解析", True, f"jobs={sorted((release.get('jobs') or {}))}")

    release_text = workflow_run_only_text(release)
    release_all_text = workflow_run_text(release)
    ci_text = workflow_run_only_text(ci)

    # ---- 0. continue-on-error：任何位置出现即 FAIL（红队 ST6 B-2）----
    for label, workflow in (("release.yml", release), ("ci.yml", ci)):
        sites = continue_on_error_sites(workflow)
        check(
            f"{label} 无 continue-on-error",
            not sites,
            f"出现在 {sites}；needs/if 无法恢复失败信号，等于把门禁降级成告警"
            if sites
            else "",
            category="ci" if label == "ci.yml" else "release",
        )

    # ---- 1. 格式门禁 ----
    components = sorted(declared_components(release))
    check(
        "release 安装 rustfmt 组件",
        "rustfmt" in components,
        f"检测到组件={components or 'none'}（识别 rust-toolchain with.components / "
        "rustup toolchain install --component / rustup component add）",
    )
    check(
        "release 执行 cargo fmt --check",
        "cargo fmt" in release_text,
        "缺失：格式门禁只在 CI 拦，tag 打包不拦",
    )
    check("CI 执行 cargo fmt --check", "cargo fmt" in ci_text)

    # ---- 2. clippy feature 面 ----
    clippy_lines = [m.group(0) for m in CARGO_RUN_RE.finditer(release_text) if m.group(1) == "clippy"]
    check(
        "release clippy 带 --all-features",
        any("--all-features" in line for line in clippy_lines),
        f"release clippy 行={clippy_lines or 'none'}",
    )

    # ---- 3. --locked ----
    unlocked = [
        m.group(0).strip()
        for m in CARGO_RUN_RE.finditer(release_text)
        if "--locked" not in m.group(0) and m.group(1) not in LOCKED_EXEMPT
    ]
    check(
        "release 所有 cargo 调用带 --locked",
        not unlocked,
        f"未加 --locked：{unlocked}" if unlocked else "",
    )

    # ---- 4. 逃逸变量守卫 ----
    check(
        "release 执行逃逸变量守卫",
        "env_guard.py" in release_text,
        "缺失：发布路径不检查 UPDATE_GOLDEN / QA_ALLOW_FAIL / VEIL_CARGO",
    )

    # ---- 5. ignored 探针 ----
    check(
        "release 执行 ignored 探针门禁",
        "probe_gate.py" in release_text or "probe-gate.ps1" in release_text,
        "缺失：23 条 #[ignore] 探针在发布路径上 0 执行",
    )

    # ---- 6. 性能预算 ----
    check(
        "release 执行四项性能预算",
        "perf_gate.ps1" in release_text and "-Tier interactive" in release_text,
        "缺失：首帧/击键/RSS/全量排版从未在发布路径判定",
    )

    # ---- 7. tier-0 冒烟：必须交互 runner + release 模式 ----
    default_mode = smoke_default_mode(smoke_path)
    smoke_steps = [
        (job_name, step, job)
        for job_name, _, step, job in iter_steps(release)
        if "smoke_launch.ps1" in str(step.get("run") or "")
    ]
    if not smoke_steps:
        check("release 有 tier-0 冒烟步骤", False, "未找到 smoke_launch.ps1")
    for job_name, step, job in smoke_steps:
        text = str(step.get("run") or "")
        runs_on = job.get("runs-on")
        labels = runs_on if isinstance(runs_on, list) else [runs_on]
        labels = [str(x) for x in labels if x]
        hosted = any(HOSTED_WINDOWS_LABEL.match(label) for label in labels)
        smoke_ok, smoke_why = smoke_mode_verdict(text, default_mode)
        check(
            f"RELEASE SMOKE 使用 -Mode release（job={job_name}）",
            smoke_ok,
            smoke_why,
        )
        check(
            f"RELEASE SMOKE 要求交互 runner（job={job_name}）",
            (not hosted) and ("self-hosted" in labels),
            f"runs-on={labels}；托管 windows-* 为 Session 0，必须 'RELEASE SMOKE NOT RUN' 并阻断",
        )

    # ---- 8. 降级态：必须存在且不得被折算成通过（ST8）----
    degradation_ok, degradation_detail = smoke_degradation(smoke_path)
    stale_problems: list[str] = []
    release_raw = release_path.read_text(encoding="utf-8", errors="replace")
    if "pass-degraded" in release_raw:
        stale_problems.append(
            "release.yml 仍残留已删除的 pass-degraded 状态名（第 110-112 行附近）；"
            "该状态已改名为 not-run-non-interactive，且必须阻断"
        )
    if not degradation_ok:
        stale_problems.append(f"冒烟脚本降级态不成立：{degradation_detail}")
    check(
        "release 冒烟降级态不得判通过（not-run-non-interactive）",
        not stale_problems,
        "；".join(stale_problems)
        if stale_problems
        else "状态名存在、映射 NOT_RUN、exit 白名单成立、`$status` 锁定、无 pass-degraded 残留",
    )

    # ---- 9. CI 侧必须保持完整（防止有人"删 CI 门禁让差异消失"）----
    # 性能与 ignored 探针已按分层迁到 qa-interactive.yml，故这两项在 CI 侧按"任意 workflow"判定；
    # 只解析 `run:` 值，step 名字里写 `probe_gate.py` 不能冒充真实命令。
    interactive_text = ""
    interactive_path = WORKFLOWS / "qa-interactive.yml"
    if interactive_path.is_file():
        try:
            interactive_text = workflow_run_only_text(load_yaml(interactive_path))
        except Exception:  # noqa: BLE001
            interactive_text = ""

    ci_checks = (
        ("cargo fmt", "fmt", ci_text),
        ("--all-features", "--all-features", ci_text),
        ("--locked", "--locked", ci_text),
        ("size-budget", "体积预算", ci_text),
        ("env_guard.py", "逃逸守卫", ci_text),
        ("probe_gate.py", "探针", ci_text + interactive_text),
        ("perf_gate.ps1", "性能", ci_text + interactive_text),
    )
    for needle, label, haystack in ci_checks:
        check(f"CI 侧保留 {label} 门禁", needle in haystack, category="ci")

    failed = [r for r in results if r[1] == "FAIL"]
    ci_failed = [r for r in failed if r[3] == "ci"]
    rel_failed = [r for r in failed if r[3] == "release"]
    print("")
    print(
        f"RELEASE-PARITY VERDICT={'FAIL' if failed else 'PASS'} "
        f"checks={len(results)} failed={len(failed)} "
        f"ci_defects={len(ci_failed)} release_gaps={len(rel_failed)}"
    )
    if rel_failed:
        print("release.yml 真实缺口（本分支不改该文件，发布前必须补齐）：")
        for name, _, detail, _ in rel_failed:
            print(f"  - {name}" + (f"：{detail}" if detail else ""))
    if ci_failed:
        print("CI 侧门禁缺陷（本分支修复）：")
        for name, _, detail, _ in ci_failed:
            print(f"  - {name}" + (f"：{detail}" if detail else ""))
    if failed:
        print("RELEASE SMOKE NOT RUN：门禁未同构，发布不得继续")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""逃逸变量守卫：`UPDATE_GOLDEN` / `QA_ALLOW_FAIL`。

背景（P0 审计 F-03 / F-04）：这两个变量能让"金样被自动改写""断言失败不 panic"，
因此它们是门禁里最危险的两个假绿开关。规则刻意做成不可绕过：

- **CI 中无条件失败**：只要存在即 FAIL，审批字符串也不能豁免。
- **本地必须显式审批**：必须同时给 `VEIL_QA_APPROVAL=<工单号或说明>`，否则 FAIL。
  审批字符串会原样打印进日志与证据，便于事后追责。
- Rust 测试侧有同样的守卫（`crates/veil-core/tests/ast_snapshot.rs`、
  `crates/veil/tests/syntax_matrix.rs`），所以"跳过本脚本"并不能绕过。

用法：
    python3 tools/verify/env_guard.py
    python3 tools/verify/env_guard.py --ci          # 强制按 CI 口径判定
    python3 tools/verify/env_guard.py --local       # 强制按本地口径判定
"""

from __future__ import annotations

import argparse
import os

# 能"改写门禁结论"的开关。新增同类开关必须先登记到这里。
# VEIL_CARGO 也被列入：它能让探针门禁整体改用任意可执行文件（等于伪造全部结果）。
ESCAPE_HATCHES = ("UPDATE_GOLDEN", "QA_ALLOW_FAIL", "VEIL_CARGO")

APPROVAL_VAR = "VEIL_QA_APPROVAL"
MIN_APPROVAL_LEN = 6

# 已知的 VEIL_* 运行参数（仅用于提示；未知项只警告，避免把正常调试参数误判成逃逸）。
KNOWN_VEIL_VARS = {
    "VEIL_QA_APPROVAL",
    "VEIL_PATHOLOGICAL_EVAL",
    "VEIL_PATHOLOGICAL_OOM",
    "VEIL_MINDMAP_DUMP",
    "VEIL_RESIDUAL_DUMP",
    "VEIL_TYPOGRAPHY_CAPTURE",
    "VEIL_TYPOGRAPHY_CORPUS",
    "VEIL_MERMAID_EVIDENCE_DIR",
    "VEIL_PERF_PROBE",
    "VEIL_PERF_TRACE",
    "VEIL_UI_LANG",
    "VEIL_HOME",
    "VEIL_SOURCE_PLAIN",
    "VEIL_BREAK_PROBE",
    "VEIL_COMMIT_OVERRIDE",
    "VEIL_SIGNING_CERTIFICATE_BASE64",
    "VEIL_SIGNING_CERTIFICATE_PASSWORD",
    "VEIL_SIGNING_TIMESTAMP_URL",
    "VEIL_INTERACTIVE_READY",
}


def is_ci_environment() -> bool:
    return any(os.environ.get(name) for name in ("GITHUB_ACTIONS", "CI", "TF_BUILD", "BUILD_BUILDID"))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="逃逸变量守卫")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--ci", action="store_true", help="强制按 CI 口径：存在即失败")
    mode.add_argument("--local", action="store_true", help="强制按本地口径：必须显式审批")
    args = parser.parse_args(argv)

    ci = True if args.ci else False if args.local else is_ci_environment()
    approval = (os.environ.get(APPROVAL_VAR) or "").strip()
    present = [name for name in ESCAPE_HATCHES if name in os.environ]

    print(f"ENV-GUARD mode={'ci' if ci else 'local'} escape_hatches={present or 'none'}")

    failures: list[str] = []
    if present:
        if ci:
            failures.append(
                "CI 环境检测到逃逸变量 "
                + ", ".join(present)
                + "：这两个变量只能在本地显式取证时使用，CI 中无条件失败。"
                " 请从 job env / repository variable / 调用命令行中移除。"
            )
        elif len(approval) < MIN_APPROVAL_LEN:
            failures.append(
                "本地检测到逃逸变量 "
                + ", ".join(present)
                + f"：必须同时设置 {APPROVAL_VAR}=<工单号或说明>（≥{MIN_APPROVAL_LEN} 字符），"
                "并在提交说明中引用该审批。"
            )
        else:
            print(f"ENV-GUARD approval={approval!r}（已记录，将写入证据）")

    unknown = sorted(
        name
        for name in os.environ
        if name.startswith("VEIL_") and name not in KNOWN_VEIL_VARS
    )
    if unknown:
        print(f"ENV-GUARD warn=unknown-veil-vars {unknown}")

    if failures:
        for failure in failures:
            print(f"ENV-GUARD FAIL {failure}")
        print("ENV-GUARD VERDICT=FAIL")
        return 1

    print("ENV-GUARD VERDICT=PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

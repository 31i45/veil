#!/usr/bin/env python3
"""门禁自检：证明"门禁会变红"，而不是证明"代码是对的"。

红队 ST6 第二轮整改后，本文件覆盖：

- **源码事实源**：用真实 cargo 的 `--ignored --list` 覆盖 B1–B5 五种绕法
  （文档注释、raw string、cfg_attr、include!、macro_rules!）。无 cargo 时
  记 NOT_RUN，**不允许**用正则结果冒充 PASS。
- 清单变异：+1 行、-1 行、只改 expected_total 都必须失败。
- 源码/Cargo 双向对账：cargo 多出一条未登记、清单登记但 cargo 没有，都必须失败。
- 探针判定：1 passed + PROBE 通过；0 passed、缺 PROBE、断言失败、SKIP、
  多行 `test result` 累加伪造都必须失败。
- 假 cargo 防线：非标准可执行文件被拒；**名叫 cargo 的假 cargo** 被 metadata 校验拦下。
- workflow：YAML 可解析、ci.yml 含必备门禁与 size-budget、固定 PyYAML、
  qa-interactive 有 preflight、无 continue-on-error、每 job 有 timeout。
- PowerShell 语法：有 pwsh 时用官方 Parser；无 pwsh 严格模式判 FAIL。

**fail-closed**：缺 PyYAML 直接 FAIL；`--strict` 下任何 NOT_RUN 都判 FAIL；
最后断言"必需检查项一个都不缺"，不允许少跑算过。
"""

from __future__ import annotations

import argparse
import copy
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parents[2]
MANIFEST = REPO / "tests" / "qa" / "probe-manifest.json"
FAKE_CARGO = REPO / "tests" / "qa" / "fake_cargo.py"
PROBE_GATE = REPO / "tools" / "verify" / "probe_gate.py"
RELEASE_PARITY = REPO / "tools" / "verify" / "release_parity.py"
PATCH_SCOPE = REPO / "tools" / "verify" / "patch_scope.py"
SMOKE_SCRIPT = REPO / "tools" / "smoke_launch.ps1"

sys.path.insert(0, str(REPO / "tools" / "verify"))
import qa_manifest  # noqa: E402

results: list[tuple[str, str, str]] = []

REQUIRED_CHECKS = (
    "清单存在",
    "cargo --ignored --list 覆盖 B1–B5 五种写法",
    "manifest+1 行（未改计数）必须失败",
    "manifest-1 行（未改计数）必须失败",
    "manifest 只改 expected_total 仍必须失败",
    "cargo 多出未登记 ignored 必须失败",
    "cargo 缺少清单登记项必须失败",
    "同名不同模块的 ignored 必须失败",
    "同一 test 两行、第一行 module_path 错必须失败",
    "手写 rustup 组件识别（rustfmt/clippy）",
    "正常探针（1 passed + PROBE）必须通过",
    "0 passed 必须失败",
    "child 无 PROBE 行必须失败",
    "断言失败必须失败",
    "SKIP 必须失败（不得折算通过）",
    "test result 多行累加伪造必须失败",
    "非标准 cargo 必须被拒绝",
    "名为 cargo 的假 cargo 必须被拒绝",
    "PATH 前置伪造 cargo 必须失败",
    "release.yml 注入 continue-on-error 必须失败",
    "ci.yml 注入 continue-on-error 必须失败",
    "冒烟省略 -Mode 等价 release 必须通过",
    "冒烟 -Mode diagnostic 必须失败",
    "冒烟默认值改为 diagnostic 时省略 -Mode 必须失败",
    "冒烟降级态 not-run-non-interactive 不得判通过",
    "冒烟 $status 放宽为降级即 PASS 必须失败",
    "冒烟 exit 白名单：新增退出点必须失败",
    "冒烟 $status 后置改写必须失败",
    "冒烟函数包装退出必须失败",
    "冒烟变量间接退出必须失败",
    "冒烟引号风格合法重构保持绿",
    "冒烟 -eq 操作数顺序合法重构保持绿",
    "patch_scope 拒绝签名链文件",
    "PyYAML==6.0.3 可用",
    "YAML 解析 ci.yml",
    "YAML 解析 qa-interactive.yml",
    "YAML 解析 release.yml",
    "CI 必备门禁齐全",
    "CI 固定 PyYAML 版本",
    "CI 无 continue-on-error",
    "CI job 数 >= 7",
    "qa-interactive 有 preflight",
    "release.yml 可解析且已纳入 release_parity",
    "PowerShell 语法解析",
)

# 硬编码总数 + 名称唯一：防止"依赖缺失 → 检查缩水 → 仍然 PASS"。
# 30 → 32：ST6 D2 新增 module_path 逐行对账攻击；release-signing 合并反馈新增
# 手写 rustup 组件识别（新增，不是替换）。
# 32 → 37：ST8 新增冒烟 -Mode 行为等价（省略=默认 release）的正/负用例、
# 默认值被改成 diagnostic 的反例、降级态 not-run-non-interactive 不得判通过、
# patch_scope 拒绝签名链文件。
# 37 → 38：ST8 N1 新增「只放宽 `$status` 三元式（降级态算 PASS）」的负向用例——
# 标签与 exit 1 都不动时，只有这条能拦住假绿。
# 38 → 44：ST9 N11/N12 把 exit 与 `$status` 改成结构判定后，新增 4 个绕过负例
# （新增退出点、后置改写、函数包装、变量间接）与 2 个合法重构正例
# （双引号、`-eq` 操作数顺序）。
EXPECTED_CHECK_TOTAL = 44


def record(name: str, status: str, detail: str = "") -> None:
    results.append((name, status, detail))
    print(f"[{status}] {name}" + (f" — {detail}" if detail else ""), flush=True)


def run(argv: list[str], env: dict[str, str] | None = None, timeout: int = 300) -> subprocess.CompletedProcess:
    return subprocess.run(
        argv,
        cwd=str(REPO),
        capture_output=True,
        text=True,
        errors="replace",
        timeout=timeout,
        env=env,
    )


def python_argv(script: Path, *args: str) -> list[str]:
    return [sys.executable, str(script), *args]


def write_manifest(path: Path, data: dict[str, Any]) -> None:
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def minimal_manifest(probe: dict[str, Any]) -> dict[str, Any]:
    return {
        "schema_version": 1,
        "expected_total": 1,
        "expected_unique_tests": 1,
        "expected_by_tier": {"pr": 1, "interactive": 0},
        "expected_pr_ids": [probe["id"]],
        "profiles": {"pr": "debug", "interactive": "release"},
        "probes": [probe],
    }


def base_probe(test: str = "selftest_probe_child") -> dict[str, Any]:
    return {
        "id": "selftest-probe",
        "test": test,
        "package": "demo",
        "target": {"kind": "lib"},
        "kind": "child",
        "category": "interrupt",
        "tier": "pr",
        "profile": "debug",
        "timeout_s": 60,
        "env": {"VEIL_PATHOLOGICAL_EVAL": "loop"},
        "probe_pattern": "^PROBE name=probe ",
        "reason": "自检用",
    }


# ---------------------------------------------------------------------------
# 1. 源码事实源：B1–B5 五种绕法（必须由 cargo 枚举，正则永远漏）
# ---------------------------------------------------------------------------

FIXTURE_LIB = r'''
// B1: #[ignore] 之后隔着文档注释再 fn
#[test]
#[ignore = "B1"]
/// 文档注释
fn b1_doc_comment() {}

// B2: raw string 理由
#[test]
#[ignore = r#"B2 raw"#]
fn b2_raw_string() {}

// B3: cfg_attr 条件 ignore
#[test]
#[cfg_attr(windows, ignore = "B3")]
fn b3_cfg_attr() {}

// B4: include! 引入 src/ 之外的文件（include! 相对于当前文件所在目录解析）
include!("../extra_ignored.rs");

// B5: macro_rules! 生成的测试
macro_rules! gen_test {
    ($name:ident) => {
        #[test]
        #[ignore = "B5"]
        fn $name() {}
    };
}
gen_test!(b5_macro);
'''

FIXTURE_EXTRA = r'''
#[test]
#[ignore = "B4"]
fn b4_include() {}
'''


def check_source_truth(tmp: Path, strict: bool) -> None:
    cargo = shutil.which("cargo")
    if not cargo:
        status = "FAIL" if strict else "NOT_RUN"
        record(
            "cargo --ignored --list 覆盖 B1–B5 五种写法",
            status,
            "本机无 cargo：源码事实源无法验证；禁止用正则结果替代（严格模式 fail-closed）",
        )
        return

    fixture = tmp / "fixture"
    (fixture / "src").mkdir(parents=True, exist_ok=True)
    (fixture / "Cargo.toml").write_text(
        '[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n', encoding="utf-8"
    )
    (fixture / "src" / "lib.rs").write_text(FIXTURE_LIB, encoding="utf-8")
    # 故意放在 src/ 之外，模拟 include! 引用 crates/ 外文件
    (fixture / "extra_ignored.rs").write_text(FIXTURE_EXTRA, encoding="utf-8")

    # 第一步：`cargo check --tests` 不链接，只做解析/展开/类型检查，
    # 足以证明 fixture 本身合法（B2 的 include! 路径就是在这里暴露的）。
    check_proc = subprocess.run(
        [cargo, "check", "--offline", "--tests"],
        cwd=str(fixture),
        capture_output=True,
        text=True,
        errors="replace",
        timeout=900,
    )
    if check_proc.returncode != 0:
        detail = " / ".join((check_proc.stdout + check_proc.stderr).strip().splitlines()[-4:])
        record("cargo --ignored --list 覆盖 B1–B5 五种写法", "FAIL", f"fixture 编译失败：{detail}")
        return

    proc = subprocess.run(
        [cargo, "test", "--offline", "--", "--ignored", "--list"],
        cwd=str(fixture),
        capture_output=True,
        text=True,
        errors="replace",
        timeout=900,
    )
    output = (proc.stdout or "") + (proc.stderr or "")
    if proc.returncode != 0 and "linker" in output:
        # D1：目标平台是 Windows（CI 有 MSVC 链接器），缺链接器必须 FAIL；
        # 其它平台属环境边界，记 NOT_RUN（既不算失败，也不算通过）。
        if os.name == "nt":
            record(
                "cargo --ignored --list 覆盖 B1–B5 五种写法",
                "FAIL",
                "Windows 上必须能够链接测试二进制，缺链接器视为环境损坏",
            )
        else:
            record(
                "cargo --ignored --list 覆盖 B1–B5 五种写法",
                "NOT_RUN",
                "fixture 已通过 cargo check（include! 等写法合法），但本机没有 C 链接器，"
                "无法生成 `--list` 所需的测试二进制；CI 的 windows runner 会真实枚举",
            )
        return

    names = {
        line.strip()[: -len(": test")]
        for line in output.splitlines()
        if line.strip().endswith(": test")
    }
    expected = {"b1_doc_comment", "b2_raw_string", "b4_include", "b5_macro"}
    if os.name == "nt":
        expected.add("b3_cfg_attr")
    missing = sorted(expected - names)
    record(
        "cargo --ignored --list 覆盖 B1–B5 五种写法",
        "PASS" if (proc.returncode == 0 and not missing) else "FAIL",
        f"缺少 {missing}（expected={sorted(expected)}，got={sorted(names)}）"
        if missing
        else f"找到 {sorted(expected)}（B3 仅 Windows 生效）",
    )


# ---------------------------------------------------------------------------
# 2. 清单变异
# ---------------------------------------------------------------------------

def check_manifest_mutations(tmp: Path) -> None:
    real = json.loads(MANIFEST.read_text(encoding="utf-8"))

    added = copy.deepcopy(real)
    extra = copy.deepcopy(added["probes"][0])
    extra["id"] = "selftest-added-row"
    extra["test"] = "selftest_added_row"
    added["probes"].append(extra)
    path = tmp / "manifest-added.json"
    write_manifest(path, added)
    proc = run(python_argv(PROBE_GATE, "--list", "--tier", "all", "--manifest", str(path)))
    record(
        "manifest+1 行（未改计数）必须失败",
        "PASS" if proc.returncode == 2 else "FAIL",
        f"exit={proc.returncode}",
    )

    removed = copy.deepcopy(real)
    removed["probes"].pop()
    path = tmp / "manifest-removed.json"
    write_manifest(path, removed)
    proc = run(python_argv(PROBE_GATE, "--list", "--tier", "all", "--manifest", str(path)))
    record(
        "manifest-1 行（未改计数）必须失败",
        "PASS" if proc.returncode == 2 else "FAIL",
        f"exit={proc.returncode}",
    )

    partial = copy.deepcopy(added)
    partial["expected_total"] = len(partial["probes"])
    partial["expected_unique_tests"] = len({p["test"] for p in partial["probes"]})
    path = tmp / "manifest-partial.json"
    write_manifest(path, partial)
    proc = run(python_argv(PROBE_GATE, "--list", "--tier", "all", "--manifest", str(path)))
    record(
        "manifest 只改 expected_total 仍必须失败",
        "PASS" if proc.returncode == 2 else "FAIL",
        f"exit={proc.returncode}",
    )


# ---------------------------------------------------------------------------
# 3. 假 cargo：判定必须变红
# ---------------------------------------------------------------------------

def fake_cargo_argv() -> str:
    return f"{shlex.quote(sys.executable)} {shlex.quote(str(FAKE_CARGO))}"


def check_fake_cargo(tmp: Path) -> None:
    manifest_path = tmp / "manifest-single.json"
    write_manifest(manifest_path, minimal_manifest(base_probe()))

    # A：cargo 列表比清单多一条（等价"源码新增 ignored 未登记"）
    env = dict(os.environ)
    env["FAKE_CARGO_MODE"] = "ok"
    env["FAKE_CARGO_LIST"] = "selftest_probe_child injected_probe"
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path),
            "--repo-root", str(tmp), "--cargo", fake_cargo_argv(), "--allow-nonstandard-cargo",
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300, env=env,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode == 2 and "未登记" in output and "injected_probe" in output
    record("cargo 多出未登记 ignored 必须失败", "PASS" if ok else "FAIL", f"exit={proc.returncode}")

    # B：清单比 cargo 列表多一条（等价"源码已删除但清单仍登记"）
    env["FAKE_CARGO_LIST"] = "other_probe"
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path),
            "--repo-root", str(tmp), "--cargo", fake_cargo_argv(), "--allow-nonstandard-cargo",
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300, env=env,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode == 2 and "cargo 列表里不存在" in output
    record("cargo 缺少清单登记项必须失败", "PASS" if ok else "FAIL", f"exit={proc.returncode}")

    scenarios = [
        ("ok", 0, "正常探针（1 passed + PROBE）必须通过"),
        ("zero-passed", 1, "0 passed 必须失败"),
        ("missing-probe", 1, "child 无 PROBE 行必须失败"),
        ("fail", 1, "断言失败必须失败"),
        ("skip", 1, "SKIP 必须失败（不得折算通过）"),
        ("inflate", 1, "test result 多行累加伪造必须失败"),
    ]
    for mode, expected_rc, label in scenarios:
        env = dict(os.environ)
        env["FAKE_CARGO_MODE"] = mode
        env.pop("FAKE_CARGO_LIST", None)
        proc = subprocess.run(
            python_argv(
                PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path),
                "--repo-root", str(tmp), "--cargo", fake_cargo_argv(), "--allow-nonstandard-cargo",
            ),
            cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300, env=env,
        )
        detail = f"exit={proc.returncode} 期望 {expected_rc}"
        if proc.returncode != expected_rc:
            detail += " | " + " / ".join((proc.stdout or "").strip().splitlines()[-6:])
        record(label, "PASS" if proc.returncode == expected_rc else "FAIL", detail)

    # 非标准 cargo 名
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path),
            "--repo-root", str(tmp), "--cargo", fake_cargo_argv(),
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode != 0 and "cargo-not-allowed" in output
    record("非标准 cargo 必须被拒绝", "PASS" if ok else "FAIL", f"exit={proc.returncode}")

    # 名叫 cargo 的假 cargo：版本像、metadata 不像 → 必须被拦
    fakebin = tmp / "fakebin"
    fakebin.mkdir(exist_ok=True)
    fake = fakebin / ("cargo.exe" if os.name == "nt" else "cargo")
    body = (
        "import json, sys\n"
        "if '--version' in sys.argv:\n"
        "    print('cargo 1.99.1 (deadbeef 2026-01-01)'); sys.exit(0)\n"
        "if 'metadata' in sys.argv:\n"
        "    print(json.dumps({'packages': []})); sys.exit(0)\n"
        "sys.exit(0)\n"
    )
    fake.write_text(f"#!{sys.executable}\n" + body, encoding="utf-8")
    fake.chmod(0o755)
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path),
            "--repo-root", str(tmp), "--cargo", str(fake),
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode != 0 and "stage=cargo-" in output
    record("名为 cargo 的假 cargo 必须被拒绝", "PASS" if ok else "FAIL", f"exit={proc.returncode}")


def check_duplicate_module(tmp: Path) -> None:
    manifest_path = tmp / "manifest-dup.json"
    write_manifest(manifest_path, minimal_manifest(base_probe()))
    env = dict(os.environ)
    env["FAKE_CARGO_MODE"] = "ok"
    # 同名 ignored 出现在两个模块：只取最后一段会让第二条彻底隐身。
    env["FAKE_CARGO_LIST"] = "mod_a::selftest_probe_child mod_b::selftest_probe_child"
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path),
            "--repo-root", str(tmp), "--cargo", fake_cargo_argv(), "--allow-nonstandard-cargo",
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300, env=env,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode == 2 and "多个模块" in output
    record("同名不同模块的 ignored 必须失败", "PASS" if ok else "FAIL", f"exit={proc.returncode}")


def check_duplicate_rows(tmp: Path) -> None:
    """D2：同一 test 两行、第一行 module_path 写错 —— 逐行对账必须发现。"""
    probe_a = base_probe()
    probe_a["id"] = "selftest-row-a"
    probe_a["module_path"] = "demo::tests::mod_wrong"
    probe_b = base_probe()
    probe_b["id"] = "selftest-row-b"
    probe_b["module_path"] = "demo::tests::mod_a"
    manifest = {
        "schema_version": 1,
        "expected_total": 2,
        "expected_unique_tests": 1,
        "expected_by_tier": {"pr": 2, "interactive": 0},
        "expected_pr_ids": ["selftest-row-a", "selftest-row-b"],
        "profiles": {"pr": "debug", "interactive": "release"},
        "probes": [probe_a, probe_b],
    }
    manifest_path = tmp / "manifest-dup-rows.json"
    write_manifest(manifest_path, manifest)
    env = dict(os.environ)
    env["FAKE_CARGO_MODE"] = "ok"
    env["FAKE_CARGO_LIST"] = "mod_a::selftest_probe_child"
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--list", "--tier", "pr", "--manifest", str(manifest_path),
            "--repo-root", str(tmp), "--cargo", fake_cargo_argv(), "--allow-nonstandard-cargo",
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=300, env=env,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode == 2 and "module_path" in output and "mod_wrong" in output
    record("同一 test 两行、第一行 module_path 错必须失败", "PASS" if ok else "FAIL", f"exit={proc.returncode}")


def check_rustup_components(tmp: Path) -> None:
    """release-parity 必须识别三种组件声明写法。

    **不读写仓库真实的 release.yml**：release-signing 用 `run: rustup toolchain install …`
    且没有 `uses`，把真实文件当 fixture 会让合并后误红（ST6 B-1）。
    这里全部用合成的最小 workflow。
    """
    import yaml  # type: ignore

    def write_case(name: str, step: dict[str, Any]) -> Path:
        workflow = {"name": "synthetic", "on": ["workflow_dispatch"], "jobs": {"t": {"runs-on": "windows-2022", "steps": [step]}}}
        path = tmp / f"synthetic-{name}.yml"
        path.write_text(yaml.safe_dump(workflow, allow_unicode=True, sort_keys=False), encoding="utf-8")
        return path

    def rustfmt_line(path: Path) -> str:
        output = run(python_argv(RELEASE_PARITY, "--release", str(path))).stdout
        for line in output.splitlines():
            if line.startswith("[") and "release 安装 rustfmt 组件" in line:
                return line
        return ""

    cases = {
        "uses": {
            "uses": "dtolnay/rust-toolchain@master",
            "with": {"toolchain": "1.99.1", "components": "rustfmt, clippy"},
        },
        "rustup-install": {
            "name": "toolchain",
            "run": "rustup toolchain install 1.99.1 --component rustfmt,clippy",
        },
        "rustup-add": {"name": "toolchain", "run": "rustup component add rustfmt clippy"},
    }
    lines = {name: rustfmt_line(write_case(name, step)) for name, step in cases.items()}
    details = {name: line[:44] for name, line in lines.items()}

    # 反向：只装 clippy 必须仍报缺 rustfmt。
    only_clippy = rustfmt_line(
        write_case("only-clippy", {"name": "toolchain", "run": "rustup toolchain install 1.99.1 --component clippy"})
    )

    positive_ok = all(line.startswith("[PASS]") for line in lines.values())
    negative_ok = only_clippy.startswith("[FAIL]")
    record(
        "手写 rustup 组件识别（rustfmt/clippy）",
        "PASS" if (positive_ok and negative_ok) else "FAIL",
        f"{details}；only-clippy → {only_clippy[:44]!r}",
    )


def check_path_spoof(tmp: Path) -> None:
    """PATH 前置伪造 cargo：默认解析必须绕过 PATH，伪造者一次都不能被调用。"""
    spoof_bin = tmp / "spoofbin"
    spoof_bin.mkdir(exist_ok=True)
    marker = tmp / "spoof-was-called.txt"
    fake = spoof_bin / ("cargo.exe" if os.name == "nt" else "cargo")
    fake.write_text(
        f"#!{sys.executable}\n"
        "import json, sys, pathlib\n"
        f"pathlib.Path({str(marker)!r}).write_text('called', encoding='utf-8')\n"
        "if '--version' in sys.argv:\n"
        "    print('cargo 1.99.1 (spoofed)'); sys.exit(0)\n"
        "if 'metadata' in sys.argv:\n"
        "    print(json.dumps({'packages': [{'name': n} for n in ('veil', 'veil-core', 'veil-ui')]})); sys.exit(0)\n"
        "for a in sys.argv:\n"
        "    if a == '--list':\n"
        "        print('spoof::selftest_probe_child: test'); sys.exit(0)\n"
        "print('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out')\n"
        "print('PROBE name=probe metric=value value=1 unit=int')\n"
        "sys.exit(0)\n",
        encoding="utf-8",
    )
    fake.chmod(0o755)

    manifest_path = tmp / "manifest-spoof.json"
    write_manifest(manifest_path, minimal_manifest(base_probe()))
    env = dict(os.environ)
    env["PATH"] = str(spoof_bin) + os.pathsep + env.get("PATH", "")
    proc = subprocess.run(
        python_argv(
            PROBE_GATE, "--tier", "pr", "--manifest", str(manifest_path), "--repo-root", str(tmp),
        ),
        cwd=str(REPO), capture_output=True, text=True, errors="replace", timeout=600, env=env,
    )
    output = proc.stdout + proc.stderr
    ok = proc.returncode != 0 and not marker.exists()
    record(
        "PATH 前置伪造 cargo 必须失败",
        "PASS" if ok else "FAIL",
        f"exit={proc.returncode} spoof_called={marker.exists()}",
    )


def check_continue_on_error(tmp: Path) -> None:
    """B-2：给冒烟步骤加 continue-on-error 后，parity 必须变红（needs/if 都救不回来）。"""
    import yaml  # type: ignore

    original = REPO / ".github" / "workflows" / "release.yml"
    data = yaml.safe_load(original.read_text(encoding="utf-8"))
    for job in (data.get("jobs") or {}).values():
        job.setdefault("steps", []).append(
            {"name": "mutated", "run": "echo mutated", "continue-on-error": True}
        )
    mutated = tmp / "release-mutated.yml"
    mutated.write_text(yaml.safe_dump(data, allow_unicode=True, sort_keys=False), encoding="utf-8")
    proc = run(python_argv(RELEASE_PARITY, "--release", str(mutated)))
    output = proc.stdout + proc.stderr
    ok = proc.returncode != 0 and "continue-on-error" in output
    record("release.yml 注入 continue-on-error 必须失败", "PASS" if ok else "FAIL", f"exit={proc.returncode}")

    ci_original = REPO / ".github" / "workflows" / "ci.yml"
    ci_data = yaml.safe_load(ci_original.read_text(encoding="utf-8"))
    for job in (ci_data.get("jobs") or {}).values():
        job.setdefault("steps", []).append(
            {"name": "mutated", "run": "echo mutated", "continue-on-error": True}
        )
    ci_mutated = tmp / "ci-mutated.yml"
    ci_mutated.write_text(yaml.safe_dump(ci_data, allow_unicode=True, sort_keys=False), encoding="utf-8")
    proc = run(python_argv(RELEASE_PARITY, "--ci", str(ci_mutated)))
    output = proc.stdout + proc.stderr
    ok = proc.returncode != 0 and "ci.yml 无 continue-on-error" in output
    record("ci.yml 注入 continue-on-error 必须失败", "PASS" if ok else "FAIL", f"exit={proc.returncode}")


# ---------------------------------------------------------------------------
# 3.5 冒烟模式与降级态（ST8）
# ---------------------------------------------------------------------------


def parity_line(output: str, needle: str) -> str:
    for line in output.splitlines():
        if line.startswith("[") and needle in line:
            return line
    return ""


def synthetic_release(tmp: Path, name: str, run: str) -> Path:
    """写一个只含"冒烟步骤"的最小 workflow，避免被仓库真实 release.yml 形状绑死。"""
    import yaml  # type: ignore

    workflow = {
        "name": "synthetic",
        "on": ["workflow_dispatch"],
        "jobs": {
            "release": {
                "runs-on": ["self-hosted", "windows"],
                "steps": [{"name": "smoke", "run": run}],
            }
        },
    }
    path = tmp / f"synthetic-release-{name}.yml"
    path.write_text(yaml.safe_dump(workflow, allow_unicode=True, sort_keys=False), encoding="utf-8")
    return path


def check_smoke_mode(tmp: Path) -> None:
    """`-Mode` 判定必须按行为等价：脚本默认就是 release，省略不构成缺口。

    负向用例同时证明：显式 diagnostic、默认值被改成 diagnostic 时省略 -Mode，
    都必须判 FAIL —— 修正假红不等于放宽门禁。
    """
    try:
        import yaml  # type: ignore  # noqa: F401
    except ImportError:
        for name in (
            "冒烟省略 -Mode 等价 release 必须通过",
            "冒烟 -Mode diagnostic 必须失败",
            "冒烟默认值改为 diagnostic 时省略 -Mode 必须失败",
        ):
            record(name, "FAIL", "缺 PyYAML")
        return

    omitted = synthetic_release(
        tmp, "omitted", "pwsh -NoProfile -File tools/smoke_launch.ps1 -ExePath target/release/veil.exe"
    )
    proc = run(python_argv(RELEASE_PARITY, "--release", str(omitted)))
    line = parity_line(proc.stdout, "RELEASE SMOKE 使用 -Mode release")
    record(
        "冒烟省略 -Mode 等价 release 必须通过",
        "PASS" if line.startswith("[PASS]") else "FAIL",
        line[:96] or "未找到判定行",
    )

    diagnostic = synthetic_release(
        tmp,
        "diagnostic",
        "pwsh -NoProfile -File tools/smoke_launch.ps1 -ExePath target/release/veil.exe -Mode diagnostic",
    )
    proc = run(python_argv(RELEASE_PARITY, "--release", str(diagnostic)))
    line = parity_line(proc.stdout, "RELEASE SMOKE 使用 -Mode release")
    record(
        "冒烟 -Mode diagnostic 必须失败",
        "PASS" if line.startswith("[FAIL]") else "FAIL",
        line[:96] or "未找到判定行",
    )

    flipped = tmp / "smoke-default-diagnostic.ps1"
    flipped.write_text(
        "[CmdletBinding()]\n"
        "param(\n"
        "    [ValidateSet('release', 'diagnostic')]\n"
        "    [string]$Mode = 'diagnostic'\n"
        ")\n",
        encoding="utf-8",
    )
    proc = run(
        python_argv(
            RELEASE_PARITY,
            "--release",
            str(omitted),
            "--smoke-script",
            str(flipped),
        )
    )
    line = parity_line(proc.stdout, "RELEASE SMOKE 使用 -Mode release")
    record(
        "冒烟默认值改为 diagnostic 时省略 -Mode 必须失败",
        "PASS" if line.startswith("[FAIL]") else "FAIL",
        line[:96] or "未找到判定行",
    )


def check_smoke_degradation(tmp: Path) -> None:
    """降级态必须存在、映射 NOT_RUN、且任何路径都不能让它变 PASS。

    正向：真实脚本 + 不含 pass-degraded 的合成 release.yml → PASS。
    负向 1：把降级态**标签**改成 PASS 的合成脚本 → 必须 FAIL。
    负向 2（ST8 N1）：只放宽真正 fail-closed 的 `$status` 三元式（`-or 降级态`），
            标签与 `exit 1` 都不动 → 必须 FAIL。这是最容易漏的假绿。
    """
    try:
        import yaml  # type: ignore  # noqa: F401
    except ImportError:
        record("冒烟降级态 not-run-non-interactive 不得判通过", "FAIL", "缺 PyYAML")
        record("冒烟 $status 放宽为降级即 PASS 必须失败", "FAIL", "缺 PyYAML")
        return

    clean = synthetic_release(tmp, "clean", "pwsh -NoProfile -File tools/smoke_launch.ps1 -ExePath x")
    proc = run(python_argv(RELEASE_PARITY, "--release", str(clean)))
    positive = parity_line(proc.stdout, "release 冒烟降级态不得判通过")

    def mutate(name: str, replacement: str) -> Path:
        mutated = SMOKE_SCRIPT.read_text(encoding="utf-8").replace(*replacement)
        path = tmp / f"{name}.ps1"
        path.write_text(mutated, encoding="utf-8")
        return path

    text = SMOKE_SCRIPT.read_text(encoding="utf-8")
    label_spoof = mutate(
        "smoke-degraded-as-pass",
        (
            "$statusLabel = if ($stage -eq 'not-run-non-interactive') { 'NOT_RUN' } else { $status }",
            "$statusLabel = if ($stage -eq 'not-run-non-interactive') { 'PASS' } else { $status }",
        ),
    )
    proc = run(
        python_argv(RELEASE_PARITY, "--release", str(clean), "--smoke-script", str(label_spoof))
    )
    negative = parity_line(proc.stdout, "release 冒烟降级态不得判通过")
    label_changed = label_spoof.read_text(encoding="utf-8") != text

    record(
        "冒烟降级态 not-run-non-interactive 不得判通过",
        "PASS" if (positive.startswith("[PASS]") and label_changed and negative.startswith("[FAIL]")) else "FAIL",
        f"正例={positive[:52]!r} 标签改判 PASS 后={negative[:52]!r}",
    )

    # 只动 `$status`：标签仍是 NOT_RUN、`exit 1` 仍在，只有"PASS 的条件"被放宽。
    status_spoof = mutate(
        "smoke-status-degraded-pass",
        (
            "$status = if ($stage -eq 'pass') { 'PASS' } else { 'FAIL' }",
            "$status = if ($stage -eq 'pass' -or $stage -eq 'not-run-non-interactive') "
            "{ 'PASS' } else { 'FAIL' }",
        ),
    )
    proc = run(
        python_argv(RELEASE_PARITY, "--release", str(clean), "--smoke-script", str(status_spoof))
    )
    status_line = parity_line(proc.stdout, "release 冒烟降级态不得判通过")
    status_changed = status_spoof.read_text(encoding="utf-8") != text
    record(
        "冒烟 $status 放宽为降级即 PASS 必须失败",
        "PASS" if (status_changed and status_line.startswith("[FAIL]")) else "FAIL",
        f"仅放宽 $status 后={status_line[:72]!r}",
    )


def check_patch_scope(tmp: Path) -> None:
    """范围白名单不得用裸 `tools/` 前缀：签名链文件必须越界即红。"""
    signing = tmp / "patch-signing.patch"
    signing.write_text(
        "diff --git a/tools/signing.ps1 b/tools/signing.ps1\n"
        "index 1111111..2222222 100644\n"
        "--- a/tools/signing.ps1\n"
        "+++ b/tools/signing.ps1\n"
        "@@ -1 +1 @@\n"
        "-old\n"
        "+new\n"
        "diff --git a/tools/release.ps1 b/tools/release.ps1\n"
        "index 3333333..4444444 100644\n"
        "--- a/tools/release.ps1\n"
        "+++ b/tools/release.ps1\n"
        "@@ -1 +1 @@\n"
        "-old\n"
        "+new\n",
        encoding="utf-8",
    )
    proc = run(python_argv(PATCH_SCOPE, "--patch", str(signing)))
    denied = proc.returncode != 0 and "tools/signing.ps1" in (proc.stdout + proc.stderr)

    in_scope = tmp / "patch-in-scope.patch"
    in_scope.write_text(
        "diff --git a/tools/verify/probe_gate.py b/tools/verify/probe_gate.py\n"
        "index 5555555..6666666 100644\n"
        "--- a/tools/verify/probe_gate.py\n"
        "+++ b/tools/verify/probe_gate.py\n"
        "@@ -1 +1 @@\n"
        "-old\n"
        "+new\n",
        encoding="utf-8",
    )
    proc2 = run(python_argv(PATCH_SCOPE, "--patch", str(in_scope)))
    allowed = proc2.returncode == 0 and "PATCH-SCOPE VERDICT=PASS" in proc2.stdout

    record(
        "patch_scope 拒绝签名链文件",
        "PASS" if (denied and allowed) else "FAIL",
        f"signing_exit={proc.returncode} 本包文件_exit={proc2.returncode}",
    )


def check_smoke_structure(tmp: Path) -> None:
    """ST9 N11/N12：exit 白名单与 `$status` 锁定必须是结构判定，且不容忍合法写法差异。

    负向（必须红）：
      1. 新增一个退出点；
      2. if 块内后置 `$status = 'PASS'`；
      3. `function Exit-Green { exit 0 }` 包装；
      4. `exit $code` 变量间接。
    正向（必须绿）：
      5. `"PASS"` 双引号；
      6. `'pass' -eq $stage` 操作数顺序。
    """
    try:
        import yaml  # type: ignore  # noqa: F401
    except ImportError:
        for name in (
            "冒烟 exit 白名单：新增退出点必须失败",
            "冒烟 $status 后置改写必须失败",
            "冒烟函数包装退出必须失败",
            "冒烟变量间接退出必须失败",
            "冒烟引号风格合法重构保持绿",
            "冒烟 -eq 操作数顺序合法重构保持绿",
        ):
            record(name, "FAIL", "缺 PyYAML")
        return

    base = SMOKE_SCRIPT.read_text(encoding="utf-8")
    clean = synthetic_release(tmp, "structure", "pwsh -NoProfile -File tools/smoke_launch.ps1 -ExePath x")

    def verdict(name: str, mutated: str) -> str:
        path = tmp / f"{name}.ps1"
        path.write_text(mutated, encoding="utf-8")
        proc = run(
            python_argv(RELEASE_PARITY, "--release", str(clean), "--smoke-script", str(path))
        )
        return parity_line(proc.stdout, "release 冒烟降级态不得判通过")

    def expect(name: str, mutated: str, want_fail: bool, check_name: str) -> None:
        changed = mutated != base
        line = verdict(name, mutated) if changed else ""
        ok = changed and (line.startswith("[FAIL]") if want_fail else line.startswith("[PASS]"))
        record(check_name, "PASS" if ok else "FAIL", f"变异={changed} 判定={line[:64]!r}")

    extra_exit = base.replace(
        "\nif ($status -eq 'FAIL') { exit 1 }\nexit 0\n",
        "\nif ($stage -eq 'not-run-non-interactive') { exit 0 }\n"
        "if ($status -eq 'FAIL') { exit 1 }\nexit 0\n",
    )
    expect("smoke-extra-exit", extra_exit, True, "冒烟 exit 白名单：新增退出点必须失败")

    late_assign = base.replace(
        "\nif ($status -eq 'FAIL') { exit 1 }\nexit 0\n",
        "\nif ($stage -eq 'tamper') { $status = 'PASS' }\n"
        "if ($status -eq 'FAIL') { exit 1 }\nexit 0\n",
    )
    expect("smoke-late-status", late_assign, True, "冒烟 $status 后置改写必须失败")

    wrapped_exit = base.replace(
        "\nif ($status -eq 'FAIL') { exit 1 }\nexit 0\n",
        "\nif ($status -eq 'FAIL') { exit 1 }\nExit-Green\nfunction Exit-Green { exit 0 }\n",
    )
    expect("smoke-wrapped-exit", wrapped_exit, True, "冒烟函数包装退出必须失败")

    indirect_exit = base.replace(
        "\nif ($status -eq 'FAIL') { exit 1 }\nexit 0\n",
        "\nif ($status -eq 'FAIL') { exit 1 }\n$goal = 0\nexit $goal\n",
    )
    expect("smoke-indirect-exit", indirect_exit, True, "冒烟变量间接退出必须失败")

    double_quotes = base.replace(
        "if ($stage -eq 'pass') { 'PASS' } else { 'FAIL' }",
        'if ($stage -eq \'pass\') { "PASS" } else { "FAIL" }',
    )
    expect("smoke-double-quotes", double_quotes, False, "冒烟引号风格合法重构保持绿")

    swapped = base.replace("$status = if ($stage -eq 'pass')", "$status = if ('pass' -eq $stage)")
    expect("smoke-operand-order", swapped, False, "冒烟 -eq 操作数顺序合法重构保持绿")


# ---------------------------------------------------------------------------
# 4. workflow
# ---------------------------------------------------------------------------

CI_REQUIRED = (
    ("env_guard.py", "env-guard"),
    ("--locked", "--locked"),
    ("probe_gate.py", "probes"),
    ("size-budget", "size-budget"),
    ("writes-guard", "writes-guard"),
)

# release.yml 由 release-signing 独立维护，本包**不冻结**其内容；
# "本包未越权"由 tools/verify/patch_scope.py 在 patch 级别判定。


def check_workflows(strict: bool) -> None:
    try:
        import yaml  # type: ignore
    except ImportError:
        record("PyYAML==6.0.3 可用", "FAIL", "缺 PyYAML：workflow 与 release 差异无法解析，判失败")
        for name in (
            "YAML 解析 ci.yml",
            "YAML 解析 qa-interactive.yml",
            "YAML 解析 release.yml",
            "CI 必备门禁齐全",
            "CI 固定 PyYAML 版本",
            "CI 无 continue-on-error",
            "CI job 数 >= 7",
            "qa-interactive 有 preflight",
        ):
            record(name, "FAIL", "PyYAML 缺失，无法验证")
        record("release.yml 可解析且已纳入 release_parity", "FAIL", "PyYAML 缺失，无法验证")
        return

    version = getattr(yaml, "__version__", "")
    record(
        "PyYAML==6.0.3 可用",
        "PASS" if version == "6.0.3" else "FAIL",
        f"version={version}（CI 固定 6.0.3；版本漂移会让绿/红取决于镜像）",
    )

    workflow_dir = REPO / ".github" / "workflows"
    parsed: dict[str, Any] = {}
    for name in ("ci.yml", "qa-interactive.yml", "release.yml"):
        path = workflow_dir / name
        if not path.is_file():
            record(f"YAML 解析 {name}", "FAIL", "文件不存在")
            continue
        try:
            parsed[name] = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
            record(f"YAML 解析 {name}", "PASS", f"jobs={sorted((parsed[name].get('jobs') or {}))}")
        except Exception as exc:  # noqa: BLE001
            record(f"YAML 解析 {name}", "FAIL", str(exc))

    ci_path = workflow_dir / "ci.yml"
    if not ci_path.is_file():
        for name in ("CI 必备门禁齐全", "CI 固定 PyYAML 版本", "CI 无 continue-on-error", "CI job 数 >= 7"):
            record(name, "FAIL", "ci.yml 缺失")
    else:
        text = ci_path.read_text(encoding="utf-8")
        missing = [label for needle, label in CI_REQUIRED if needle not in text]
        record(
            "CI 必备门禁齐全",
            "PASS" if not missing else "FAIL",
            "" if not missing else f"缺失 {missing}",
        )
        record(
            "CI 固定 PyYAML 版本",
            "PASS" if "pyyaml==" in text else "FAIL",
            "" if "pyyaml==" in text else "未固定 pyyaml 版本",
        )
        record(
            "CI 无 continue-on-error",
            "PASS" if "continue-on-error" not in text else "FAIL",
            "" if "continue-on-error" not in text else "出现 continue-on-error，等于允许假绿",
        )
        jobs = (parsed.get("ci.yml") or {}).get("jobs") or {}
        record("CI job 数 >= 7", "PASS" if len(jobs) >= 7 else "FAIL", f"jobs={sorted(jobs)}")
        for job_name, job in jobs.items():
            if "timeout-minutes" not in (job or {}):
                record(f"job {job_name} 有 timeout-minutes", "FAIL", "缺失")

    interactive = (parsed.get("qa-interactive.yml") or {}).get("jobs") or {}
    ubuntu_jobs = [
        name
        for name, job in interactive.items()
        if str((job or {}).get("runs-on", "")) in ("ubuntu-latest", "ubuntu-22.04", "ubuntu-24.04")
    ]

    def needs_of(job: dict[str, Any]) -> set[str]:
        needs = (job or {}).get("needs")
        if isinstance(needs, str):
            return {needs}
        return set(needs or [])

    gated = [
        name
        for name, job in interactive.items()
        if name not in ubuntu_jobs and needs_of(job) & set(ubuntu_jobs)
    ]
    uses_var = any(
        "fromJSON(vars.VEIL_INTERACTIVE_RUNNER)" in str((job or {}).get("runs-on", ""))
        for job in interactive.values()
    )
    preflight_ok = bool(ubuntu_jobs) and bool(gated) and uses_var
    record(
        "qa-interactive 有 preflight",
        "PASS" if preflight_ok else "FAIL",
        f"jobs={sorted(interactive)} ubuntu={ubuntu_jobs} gated={gated} runs_on_var={uses_var}："
        "预检必须与 runs-on 用同一个变量，否则会出现'变量存在但标签不匹配 → 永久排队'",
    )

    # 本包的"未越权"约束属于 patch 级事实，由 tools/verify/patch_scope.py 在交接/接收时判定，
    # **不在这里冻结 release.yml 内容**：release-signing 有合法修改权（ST6 已 PASS）。
    # 运行时只断言：release.yml 可解析，且真的被 release_parity 判定（两侧同构检查能跑起来）。
    if not RELEASE_PARITY.is_file():
        record("release.yml 可解析且已纳入 release_parity", "FAIL", f"缺少 {RELEASE_PARITY}")
    else:
        proc = run(python_argv(RELEASE_PARITY))
        output = proc.stdout + proc.stderr
        ok = "RELEASE-PARITY VERDICT=" in output and "release.yml 可解析" in output
        record(
            "release.yml 可解析且已纳入 release_parity",
            "PASS" if ok else "FAIL",
            f"exit={proc.returncode}（结论可为 FAIL，但必须真的解析并判定了 release.yml）",
        )


# ---------------------------------------------------------------------------
# 5. PowerShell 语法
# ---------------------------------------------------------------------------

PS_FILES = [
    "tools/smoke_launch.ps1",
    "tools/verify/perf_gate.ps1",
    "tools/verify/probe-gate.ps1",
    "tools/verify/qa-gates-selftest.ps1",
    "tools/verify/rebuild-digest.ps1",
]


def check_powershell(strict: bool) -> None:
    pwsh = shutil.which("pwsh") or shutil.which("powershell")
    if not pwsh:
        # 不做自制的"括号配平"猜测：启发式会产生假红（已实测误报）。
        # D1 同类口径：Linux 上无 pwsh 属环境边界 → NOT_RUN；Windows 上必须能解析 → FAIL。
        if os.name == "nt":
            record(
                "PowerShell 语法解析",
                "FAIL",
                "Windows 上 pwsh 是必备组件，缺失视为环境损坏",
            )
        else:
            record(
                "PowerShell 语法解析",
                "NOT_RUN",
                "本机无 pwsh：官方 Parser 无法执行（结果不计为通过）；CI 的 windows runner 会真实解析",
            )
        return

    script = (
        "$ErrorActionPreference='Stop';"
        "$files=@(" + ",".join(f"'{f}'" for f in PS_FILES) + ");"
        "$bad=0;"
        "foreach($f in $files){"
        "  if(-not (Test-Path $f)){Write-Host \"PARSE MISSING $f\"; $bad++; continue};"
        "  $t=$null;$e=$null;"
        "  [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path $f),[ref]$t,[ref]$e) | Out-Null;"
        "  if($e -and $e.Count -gt 0){$bad++;Write-Host \"PARSE FAIL $f\"; $e | ForEach-Object { Write-Host ('  ' + $_.Message) }}"
        "  else {Write-Host \"PARSE OK $f\"}"
        "};"
        "if($bad -gt 0){exit 1}"
    )
    proc = run([pwsh, "-NoProfile", "-Command", script])
    record(
        "PowerShell 语法解析",
        "PASS" if proc.returncode == 0 else "FAIL",
        " / ".join((proc.stdout + proc.stderr).strip().splitlines()[-6:]),
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Veil 门禁自检")
    parser.add_argument("--strict", action="store_true", default=True, help="严格模式（默认）")
    parser.add_argument("--relaxed", dest="strict", action="store_false", help="仅本地：允许无工具链项记 NOT_RUN")
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args(argv)

    if not MANIFEST.is_file():
        record("清单存在", "FAIL", str(MANIFEST))
        return print_summary(args.strict)
    record("清单存在", "PASS", str(MANIFEST))

    tmp = Path(tempfile.mkdtemp(prefix="veil-qa-selftest-"))
    try:
        check_source_truth(tmp, args.strict)
        check_manifest_mutations(tmp)
        check_fake_cargo(tmp)
        check_duplicate_module(tmp)
        check_duplicate_rows(tmp)
        try:
            check_rustup_components(tmp)
        except ImportError:
            record("手写 rustup 组件识别（rustfmt/clippy）", "FAIL", "缺 PyYAML")
        check_path_spoof(tmp)
        try:
            check_continue_on_error(tmp)
        except ImportError:
            record("release.yml 注入 continue-on-error 必须失败", "FAIL", "缺 PyYAML")
            record("ci.yml 注入 continue-on-error 必须失败", "FAIL", "缺 PyYAML")
        check_smoke_mode(tmp)
        check_smoke_degradation(tmp)
        check_smoke_structure(tmp)
        check_patch_scope(tmp)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    check_workflows(args.strict)
    check_powershell(args.strict)

    return print_summary(args.strict)


def print_summary(strict: bool = True) -> int:
    seen = {name for name, _, _ in results}
    missing = [name for name in REQUIRED_CHECKS if name not in seen]
    failed = [r for r in results if r[1] == "FAIL"]
    not_run = [r for r in results if r[1] == "NOT_RUN"]
    passed = [r for r in results if r[1] == "PASS"]

    # 契约自检：总数与唯一性都必须是硬编码事实，不能"跑多少算多少"。
    contract_broken = []
    if len(REQUIRED_CHECKS) != EXPECTED_CHECK_TOTAL:
        contract_broken.append(f"len={len(REQUIRED_CHECKS)} 期望 {EXPECTED_CHECK_TOTAL}")
    if len(set(REQUIRED_CHECKS)) != len(REQUIRED_CHECKS):
        contract_broken.append("REQUIRED_CHECKS 存在重复名称")
    if contract_broken:
        missing.append("REQUIRED_CHECKS 契约")

    # `--strict` 的口径（与文件头契约一致）：NOT_RUN 一律判负，不允许把
    # "没跑成"当成可接受的证据；`--relaxed` 仅限本地无工具链环境。
    strict_blocked = bool(strict and not_run)

    print("")
    if contract_broken:
        print(f"[FAIL] REQUIRED_CHECKS 契约破坏：{contract_broken}")
    if missing:
        print(f"[FAIL] 必需检查项缺失 {len(missing)} 项：{missing}")
    if strict_blocked:
        print(f"[FAIL] --strict 下 NOT_RUN 判负：{[r[0] for r in not_run]}")
    ok = not failed and not missing and not strict_blocked
    # 有 NOT_RUN 时不得报成纯 PASS：环境缺失既不算失败，也绝不能折算通过。
    verdict = "PASS" if (ok and not not_run) else ("PASS_WITH_NOT_RUN" if ok else "FAIL")
    print(
        f"QA-GATES-SELFTEST VERDICT={verdict} "
        f"checks={len(results)}/{len(REQUIRED_CHECKS)} passed={len(passed)} "
        f"failed={len(failed)} not_run={len(not_run)} missing={len(missing)}"
    )
    if not_run:
        print(f"QA-GATES-SELFTEST not_run_detail={[r[0] for r in not_run]}")
    if failed:
        print(f"QA-GATES-SELFTEST failed_detail={[r[0] for r in failed]}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())

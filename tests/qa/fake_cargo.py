#!/usr/bin/env python3
"""假的 cargo：只用于 `tools/verify/qa_gates_selftest.py` 验证门禁会变红。

它不是测试替身，也不参与任何真实门禁运行。`FAKE_CARGO_MODE` 决定输出的
`test result` 与 PROBE 行，用来复现四种会让门禁失真的历史故障：

    ok            1 passed + PROBE 行              → 门禁应 PASS
    zero-passed   test result: ok. 0 passed        → 门禁应 FAIL（测试改名/漏跑）
    missing-probe 1 passed 但没有 PROBE 行          → 门禁应 FAIL（提前 return）
    fail          1 failed                         → 门禁应 FAIL（断言失败）
    skip          1 passed + SKIP 行（未允许跳过）  → 门禁应 FAIL（SKIP 不得折算 PASS）
"""

from __future__ import annotations

import os
import sys


def main() -> int:
    argv = sys.argv[1:]
    mode = os.environ.get("FAKE_CARGO_MODE", "ok")

    if "--list" in argv:
        # 模拟 `cargo test -- --ignored --list`：源码 ignored 集合的唯一事实源。
        names = os.environ.get("FAKE_CARGO_LIST", "selftest_probe_child").split()
        if os.environ.get("FAKE_CARGO_LIST_FAIL") == "1":
            print("error: could not compile `demo`", file=sys.stderr)
            return 101
        for name in names:
            print(f"demo::tests::{name}: test")
        print("")
        print(f"{len(names)} tests, 0 benchmarks")
        return 0

    filter_name = "unknown"
    if "--" in argv:
        tail = argv[argv.index("--") + 1 :]
        if tail:
            filter_name = tail[-1]

    print(f"fake-cargo: mode={mode} filter={filter_name}")
    print(f"running 1 test")
    print(f"test {filter_name} ... ok")

    if mode == "ok":
        print("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 200 filtered out; finished in 0.01s")
        print("PROBE name=probe metric=value value=1 unit=int")
        return 0

    if mode == "zero-passed":
        print("test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 201 filtered out; finished in 0.00s")
        return 0

    if mode == "missing-probe":
        print("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 200 filtered out; finished in 0.01s")
        return 0

    if mode == "fail":
        print("test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 200 filtered out; finished in 0.01s")
        print("thread 'main' panicked at assertion failed")
        return 101

    if mode == "skip":
        print("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 200 filtered out; finished in 0.01s")
        print("SKIP: no system CJK font available")
        return 0

    if mode == "inflate":
        # 攻击：多行 test result 累加，把"跑了 1 个测试"伪造成"跑了 10 个"。
        print("test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 200 filtered out; finished in 0.01s")
        print("test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 200 filtered out; finished in 0.01s")
        print("PROBE name=probe metric=value value=10 unit=int")
        return 0

    print(f"fake-cargo: unknown mode {mode!r}", file=sys.stderr)
    return 64


if __name__ == "__main__":
    raise SystemExit(main())

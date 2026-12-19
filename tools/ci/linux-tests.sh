#!/usr/bin/env bash
# Linux 测试门（LW-02）：失败集必须与基线逐条相等，禁止「新红」与「基线过期」
#
# 基线文件 packaging/linux/expected-failures.txt：每行一个「已知失败」测试全名。
# 规则：
#   * 出现基线外的失败   → 新红，失败（不得加白名单糊过去）
#   * 基线条目实际通过   → 基线过期，失败（必须更新基线，而不是留着当护身符）
#   * 基线条目不存在     → 基线过期（测试被删/改名），失败
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
BASE="packaging/linux/expected-failures.txt"
OUT="${1:-dist/ci}"
mkdir -p "$OUT"
[ -f "$BASE" ] || { echo "FATAL: 缺基线文件 $BASE" >&2; exit 1; }

echo "== cargo test（core + ui + veil；允许基线内失败）=="
set +e
cargo test --locked -p veil-core -p veil-ui -p veil --no-fail-fast > "$OUT/test.log" 2>&1
set -e

grep -E '^test .* \.\.\. FAILED$' "$OUT/test.log" | sed 's/^test //; s/ \.\.\. FAILED$//' | sort -u > "$OUT/failed.txt"
grep -E '^test .* \.\.\. ok$' "$OUT/test.log" | sed 's/^test //; s/ \.\.\. ok$//' | sort -u > "$OUT/passed.txt"
grep -vE '^\s*$|^#' "$BASE" | sort -u > "$OUT/baseline.txt"

NEW="$(comm -23 "$OUT/failed.txt" "$OUT/baseline.txt" || true)"
GONE="$(comm -13 "$OUT/failed.txt" "$OUT/baseline.txt" || true)"
FIXED="$(comm -12 "$OUT/baseline.txt" "$OUT/passed.txt" || true)"

echo "failed=$(wc -l < "$OUT/failed.txt") baseline=$(wc -l < "$OUT/baseline.txt")"

RC=0
if [ -n "$NEW" ]; then
  echo "FAIL: 基线外新红："; echo "$NEW" | sed 's/^/  - /'; RC=1
fi
if [ -n "$GONE" ]; then
  echo "FAIL: 基线条目未出现在失败集（测试改名/删除？）："; echo "$GONE" | sed 's/^/  - /'; RC=1
fi
if [ -n "$FIXED" ]; then
  echo "FAIL: 基线条目实际已通过，基线过期，请更新 $BASE："; echo "$FIXED" | sed 's/^/  - /'; RC=1
fi
[ "$RC" = 0 ] && echo "PASS: 失败集与基线完全一致（无新红、无过期条目）"

grep -E '^test result:' "$OUT/test.log" || true
exit "$RC"

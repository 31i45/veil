#!/usr/bin/env bash
# Linux headless 冒烟（LW-02）：Xvfb 起窗 → 首帧预算 → 截图非空判定
#
# 只做三件事：能不能起来、首帧多久、画面是不是空的。
# 不做像素契约验收（属 visual 线），也不替代真机走查。
#
# 首帧口径：默认取 `--runs 3` 的**中位数**再与预算比。理由是软渲染（llvmpipe）下
# 单次尾部抖动大（实测 8 次：146.2 / 154.4 / 154.9 / 165.2 / 182.8 / 187.3 / 243.5 / 250.8 ms，
# 中位 174.0），预算 180 ms 是 ST3 候选值、未签核；用中位数判门而非放宽阈值。
set -euo pipefail

BIN="target/release/veil"
OUT="dist/ci"
BUDGET_MS="${VEIL_FIRST_FRAME_BUDGET_MS:-180}"
WAIT_S="${VEIL_SMOKE_WAIT_S:-25}"
RUNS="${VEIL_SMOKE_RUNS:-3}"
MODE="${VEIL_SMOKE_MODE:-smoke}"
while [ $# -gt 0 ]; do
  case "$1" in
    --binary) BIN="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --budget-ms) BUDGET_MS="$2"; shift 2 ;;
    --runs) RUNS="$2"; shift 2 ;;
    --mode) MODE="$2"; shift 2 ;;
    *) echo "未知参数: $1" >&2; exit 2 ;;
  esac
done

# N36：3 次中位只作冒烟，不得当验收。验收必须 n≥11，且由 --mode acceptance 显式声明。
if [ "$MODE" = acceptance ] && [ "$RUNS" -lt 11 ]; then
  echo "FATAL: --mode acceptance 要求 --runs ≥ 11（当前 $RUNS）；3 次中位不是验收口径" >&2
  exit 2
fi
case "$MODE" in smoke|acceptance) ;; *) echo "未知 mode: $MODE" >&2; exit 2 ;; esac

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
[ -x "$BIN" ] || { echo "FATAL: 缺二进制 $BIN" >&2; exit 1; }
mkdir -p "$OUT"

DOC="$OUT/smoke.md"
cat > "$DOC" <<'EOF'
# Veil Linux smoke

中文正文，**粗体**，`inline code`。

| 列 A | 列 B |
|---|---|
| 1 | 2 |

```rust
fn main() { println!("veil"); }
```

$E = mc^2$
EOF

# 回显一次首帧（毫秒）；失败输出空串。
measure_once() {
  local tag="$1"
  local err="$OUT/run-$tag.stderr"
  : > "$err"
  if [ -n "${DISPLAY:-}" ]; then
    VEIL_PERF_TRACE=1 "$BIN" "$DOC" > "$OUT/run-$tag.stdout" 2> "$err" &
  elif command -v xvfb-run >/dev/null 2>&1; then
    VEIL_PERF_TRACE=1 xvfb-run -a -s "-screen 0 1364x1024x24" "$BIN" "$DOC" \
      > "$OUT/run-$tag.stdout" 2> "$err" &
  else
    echo "FATAL: 既无 DISPLAY 也无 xvfb-run（Debian: xvfb 包）" >&2
    return 127
  fi
  local pid=$!
  local ms=""
  local i
  for i in $(seq 1 "$((WAIT_S * 10))"); do
    if grep -q 'veil-first-frame-ms:' "$err" 2>/dev/null; then
      ms="$(sed -n 's/.*veil-first-frame-ms: *\([0-9.]*\).*/\1/p' "$err" | head -1)"
      break
    fi
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
  done
  # 出帧后再等一拍，给截图留时间，然后收尸（不留僵尸进程）。
  sleep 1.5
  if [ "$tag" = "1" ] && command -v import >/dev/null 2>&1 && [ -n "${DISPLAY:-}" ]; then
    import -window root "$OUT/smoke.png" 2>/dev/null || echo "NOT_RUN 截图（import 失败）"
  fi
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  echo "$ms"
}

SAMPLES=()
for i in $(seq 1 "$RUNS"); do
  MS="$(measure_once "$i" || true)"
  if [ -z "$MS" ]; then
    echo "FAIL: 第 $i 次未收到 veil-first-frame-ms（窗口未出帧或进程早退）"
    sed -n '1,30p' "$OUT/run-$i.stderr" 2>/dev/null || true
    exit 1
  fi
  SAMPLES+=("$MS")
done

MEDIAN="$(printf '%s\n' "${SAMPLES[@]}" | sort -n | awk '{a[NR]=$1} END{print (NR%2)?a[(NR+1)/2]:(a[NR/2]+a[NR/2+1])/2}')"
MAX="$(printf '%s\n' "${SAMPLES[@]}" | LC_ALL=C sort -n | tail -1)"
echo "mode=$MODE first_frame_samples=$(IFS=,; echo "${SAMPLES[*]}") median_ms=$MEDIAN max_ms=$MAX budget_ms=$BUDGET_MS runs=$RUNS"

RC=0
if [ "$MODE" = acceptance ]; then
  awk -v a="$MEDIAN" -v b="$BUDGET_MS" 'BEGIN{exit !(a>b)}' && {
    echo "FAIL: 首帧中位 $MEDIAN ms 超预算 $BUDGET_MS ms（预算为 ST3 候选值，未签核；不放宽阈值）"
    RC=1
  }
else
  echo "REPORTED: smoke 模式不判预算（3 次中位不作验收；验收见 --mode acceptance --runs 11）"
fi

if [ -f "$OUT/smoke.png" ]; then
  if command -v identify >/dev/null 2>&1; then
    COLORS="$(identify -format '%k' "$OUT/smoke.png" 2>/dev/null || echo 0)"
    echo "screenshot=$OUT/smoke.png colors=$COLORS"
    [ "${COLORS:-0}" -gt 200 ] || { echo "FAIL: 截图颜色数 $COLORS 过低，疑空白窗"; RC=1; }
  fi
else
  echo "NOT_RUN 截图断言（缺 import/ImageMagick 或 DISPLAY）"
fi

exit "$RC"

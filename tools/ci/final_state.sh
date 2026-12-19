#!/usr/bin/env bash
# 冻结树号打印器：文档引用本脚本输出，不再手写 40 位哈希（R9 复核 B1/冻结项）。
#
# 用法：
#   tools/ci/final_state.sh [BASE] [REV]
#   默认 BASE=7ca5f82（v3.1.5 基线），REV=HEAD
#
# 输出（可直接粘进文档，桩字段仍由人写含义）：
#   base:       7ca5f824dc7f62829a9e8332b724ba79eb3f0a91
#   rev:        HEAD
#   tree:       <40 位树哈希>
#   tree_short: <8 位>
#   files:      N
#   diffstat:   +A / -D
#
# 设计约束：
#   * 只读 git，不写文件、不联网、不改索引；
#   * 无 git 或非仓库时以非零退出，避免文档里出现「猜出来的数字」；
#   * 文档中允许出现的 40 位哈希必须同时登记在 docs/qa/known-hashes.txt，
#     由 crates/veil/tests/docs_policy.rs 的第 13 条断言校验。
set -euo pipefail

BASE="${1:-7ca5f82}"
REV="${2:-HEAD}"

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

command -v git >/dev/null 2>&1 || { echo "FATAL: 找不到 git" >&2; exit 1; }
git rev-parse --git-dir >/dev/null 2>&1 || { echo "FATAL: 当前目录不是 git 仓库" >&2; exit 1; }

BASE_FULL="$(git rev-parse "$BASE^{commit}")"
TREE="$(git rev-parse "$REV^{tree}")"
SHORT="$(git rev-parse --short=8 "$TREE")"
# 轮次标识（R19）：不再是手写的「revision | R14」，而是 HEAD 的短提交号；
# 需要钉住某次时用 VEIL_REVISION 覆盖，保证 revision 与 tree/files/diffstat/deb 同源。
REVISION="${VEIL_REVISION:-$(git rev-parse --short HEAD)}"

# --shortstat 形如：427 files changed, 21786 insertions(+), 4440 deletions(-)
# 注意：`insertions(+)` 在原文里带尾随逗号（`insertions(+),`），
# 用 `==` 精确匹配会取不到值（R14 曾因此打印 +0）；这里按前缀正则匹配。
STAT="$(git diff --shortstat "$BASE_FULL" "$TREE")"
[ -n "$STAT" ] || { echo "FATAL: $BASE_FULL..$TREE 无差异" >&2; exit 1; }
FILES="$(awk '{print $1}' <<<"$STAT")"
INS="$(awk '{for(i=1;i<=NF;i++) if($i ~ /^insertions\(\+\)/) print $(i-1)}' <<<"$STAT")"
DEL="$(awk '{for(i=1;i<=NF;i++) if($i ~ /^deletions\(-\)/) print $(i-1)}' <<<"$STAT")"
INS="${INS:-0}"
DEL="${DEL:-0}"
# `files` 是「相对基线有差异的文件数」，不是树内文件总数；两者都打印，避免再次混用。
TREE_FILES="$(git ls-tree -r --name-only "$TREE" | wc -l | tr -d ' ')"

printf 'base:       %s\n' "$BASE_FULL"
printf 'revision:   %s\n' "$REVISION"
printf 'rev:        %s\n' "$REV"
printf 'tree:       %s\n' "$TREE"
printf 'tree_short: %s\n' "$SHORT"
printf 'files:      %s\n' "$FILES"
printf 'tree_files: %s\n' "$TREE_FILES"
printf 'diffstat:   +%s / -%s\n' "$INS" "$DEL"

# 交付包口径：deb 存在时打印实测 SHA256 / 字节数 / `dpkg-deb -c` 条目数，
# 文档只粘贴本段输出，不再手写包大小（R17 E2：手写数字曾把 5,265,716 写成 5,267,716）。
DEB="${VEIL_DEB:-dist/veil_3.1.5_amd64.deb}"
if [ -f "$DEB" ]; then
  printf 'deb:        %s\n' "$DEB"
  printf 'deb_bytes:  %s\n' "$(wc -c <"$DEB" | tr -d ' ')"
  if command -v sha256sum >/dev/null 2>&1; then
    printf 'deb_sha256: %s\n' "$(sha256sum "$DEB" | cut -d' ' -f1)"
  elif command -v shasum >/dev/null 2>&1; then
    printf 'deb_sha256: %s\n' "$(shasum -a 256 "$DEB" | cut -d' ' -f1)"
  else
    printf 'deb_sha256: NOT_RUN（无 sha256sum/shasum）\n'
  fi
  if command -v dpkg-deb >/dev/null 2>&1; then
    printf 'deb_entries:%s\n' "$(dpkg-deb -c "$DEB" | wc -l | tr -d ' ')"
  else
    printf 'deb_entries:NOT_RUN（无 dpkg-deb）\n'
  fi
else
  printf 'deb:        NOT_FOUND（%s；可用 VEIL_DEB 指定）\n' "$DEB"
fi

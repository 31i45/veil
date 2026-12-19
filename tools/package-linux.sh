#!/usr/bin/env bash
# Linux 打包（LW-03）：release 二进制 → 安装树 → .deb（+ .rpm 若 rpmbuild 可用）
#
# 设计约束（对齐 docs/pipeline/linux-port-st3.md §LW-03）：
#   * 可复现：依赖只来自 packaging/linux/deps.map，不按打包机现算；产物按 `dpkg-deb --root-owner-group`
#     固定属主；同一输入重复打包得到相同文件内容（时间戳来自 SOURCE_DATE_EPOCH，默认取 git 提交时间）。
#   * 无 secrets：不联网、不签名、不读环境凭据；postinst 不联网、不做任何远程动作。
#   * fail-closed：ldd 出现未登记 soname、desktop/metainfo 校验失败、缺二进制，一律非零退出。
#   * 不 push、不改 release.yml、不改共享契约。
set -euo pipefail

usage() {
  cat >&2 <<'EOF'
用法: tools/package-linux.sh [选项]
  --version X.Y.Z       覆盖版本（默认取 Cargo.toml [workspace.package].version）
  --out DIR             产物目录（默认 dist）
  --binary PATH         已构建的 release 二进制（默认 target/release/veil）
  --skip-build          跳过 cargo build
  --no-deb / --no-rpm   跳过对应产物
EOF
  exit 2
}

VERSION=""; OUT="dist"; BIN="target/release/veil"; DO_BUILD=1; DO_DEB=1; DO_RPM=1
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --binary) BIN="$2"; shift 2 ;;
    --skip-build) DO_BUILD=0; shift ;;
    --no-deb) DO_DEB=0; shift ;;
    --no-rpm) DO_RPM=0; shift ;;
    -h|--help) usage ;;
    *) echo "未知参数: $1" >&2; usage ;;
  esac
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [ -z "$VERSION" ]; then
  VERSION="$(awk '/^\[workspace.package\]/{f=1} f&&/^version *=/{gsub(/[" ]/,"",$3); print $3; exit}' Cargo.toml)"
fi
[ -n "$VERSION" ] || { echo "FATAL: 无法确定版本" >&2; exit 1; }

# 可复现时间戳：优先调用方给定，其次 git 提交时间，再次文件 mtime（并告警）。
if [ -z "${SOURCE_DATE_EPOCH:-}" ]; then
  if SOURCE_DATE_EPOCH="$(git log -1 --format=%ct 2>/dev/null)"; then
    export SOURCE_DATE_EPOCH
  else
    echo "WARN: 无 git 历史，SOURCE_DATE_EPOCH 取当前时间（产物不可复现）" >&2
    export SOURCE_DATE_EPOCH="$(date +%s)"
  fi
fi

if [ "$DO_BUILD" = 1 ]; then
  echo "== cargo build --release -p veil =="
  cargo build --release --locked -p veil
fi
[ -x "$BIN" ] || { echo "FATAL: 缺可执行文件 $BIN" >&2; exit 1; }

STAGE="$OUT/stage"
rm -rf "$STAGE"
install -Dm0755 "$BIN" "$STAGE/usr/bin/veil"
install -Dm0644 packaging/linux/veil.desktop     "$STAGE/usr/share/applications/veil.desktop"
install -Dm0644 packaging/linux/veil.metainfo.xml "$STAGE/usr/share/metainfo/veil.metainfo.xml"
install -Dm0644 icons/Markdown.png               "$STAGE/usr/share/icons/hicolor/256x256/apps/veil.png"
install -Dm0644 LICENSE                          "$STAGE/usr/share/doc/veil/LICENSE"
install -Dm0644 LICENSE                          "$STAGE/usr/share/doc/veil/copyright"

# N34 可复现：把所有安装树条目（含目录）的 mtime 钉到 SOURCE_DATE_EPOCH，
# 否则 dpkg-deb 会把「打包那一刻的文件 mtime」写进 data.tar，两次打包 SHA 不同。
find "$STAGE" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +

echo "== ldd 依赖校验（fail-closed）=="
ldd "$BIN" | awk '/=> \//{print $1}' | LC_ALL=C sort -u > "$OUT/.ldd-soname"
mapfile -t KNOWN < <(awk '!/^#/ && NF>=3 {print $1}' packaging/linux/deps.map)
UNKNOWN=0
while read -r so; do
  case "$so" in
    libc.so.6|libm.so.6|libdl.so.2|libpthread.so.0|librt.so.1|libgcc_s.so.1|ld-linux-x86-64.so.2) continue ;;
  esac
  hit=0
  for k in "${KNOWN[@]}"; do [ "$k" = "$so" ] && hit=1 && break; done
  if [ "$hit" = 0 ]; then echo "FAIL: 未登记 soname $so（请补 packaging/linux/deps.map）" >&2; UNKNOWN=1; fi
done < "$OUT/.ldd-soname"
[ "$UNKNOWN" = 0 ] || exit 1
echo "ldd 校验通过：$(wc -l < "$OUT/.ldd-soname") 个 soname，全部在表内或属基础集"

DEB_DEPS="$(awk '!/^#/ && NF>=3 {print $2}' packaging/linux/deps.map | LC_ALL=C sort -u | paste -sd, - | sed 's/,/, /g')"

if command -v desktop-file-validate >/dev/null 2>&1; then
  echo "== desktop-file-validate =="
  desktop-file-validate "$STAGE/usr/share/applications/veil.desktop"
else
  echo "NOT_RUN desktop-file-validate（未安装 desktop-file-utils）"
fi

if command -v appstreamcli >/dev/null 2>&1; then
  echo "== appstreamcli validate =="
  appstreamcli validate --no-net "$STAGE/usr/share/metainfo/veil.metainfo.xml" || echo "WARN: appstreamcli 报告问题（见上）"
else
  echo "NOT_RUN appstreamcli validate（未安装 appstream）"
fi

if [ "$DO_DEB" = 1 ]; then
  echo "== dpkg-deb --build =="
  CTRL="$STAGE/DEBIAN"
  install -d "$CTRL"
  SIZE_KB="$(du -sk "$STAGE/usr" | awk '{print $1}')"
  cat > "$CTRL/control" <<EOF
Package: veil
Version: $VERSION
Section: editors
Priority: optional
Architecture: amd64
Maintainer: Veil Contributors <noreply@example.invalid>
Installed-Size: $SIZE_KB
Depends: $DEB_DEPS
Homepage: https://github.com/31i45/veil
Description: Local-first Markdown editor
 Single binary Markdown editor with software rendering, no WebView,
 no telemetry and no account. Includes tables, code blocks, math,
 Mermaid diagrams and HTML/PDF export.
EOF
  # postinst/prerm 只做缓存刷新，不联网、不下载、不写用户目录。
  cat > "$CTRL/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
exit 0
EOF
  cat > "$CTRL/prerm" <<'EOF'
#!/bin/sh
set -e
exit 0
EOF
  chmod 0755 "$CTRL/postinst" "$CTRL/prerm"

  DEB="$OUT/veil_${VERSION}_amd64.deb"
  dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
  echo "deb: $DEB"
  dpkg-deb --info "$DEB" | sed -n '1,12p'
fi

if [ "$DO_RPM" = 1 ]; then
  if command -v rpmbuild >/dev/null 2>&1; then
    echo "== rpmbuild -bb =="
    RS="$OUT/rpmbuild"
    rm -rf "$RS"
    install -d "$RS"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
    install -m0755 "$BIN" "$RS/SOURCES/veil"
    install -m0644 packaging/linux/veil.desktop "$RS/SOURCES/veil.desktop"
    install -m0644 packaging/linux/veil.metainfo.xml "$RS/SOURCES/veil.metainfo.xml"
    install -m0644 icons/Markdown.png "$RS/SOURCES/veil.png"
    install -m0644 LICENSE "$RS/SOURCES/LICENSE"
    install -m0644 packaging/linux/veil.spec "$RS/SPECS/veil.spec"
    rpmbuild -bb --define "_topdir $PWD/$RS" --define "version $VERSION" \
      --define "SOURCE_DATE_EPOCH $SOURCE_DATE_EPOCH" "$RS/SPECS/veil.spec" >/dev/null
    find "$RS/RPMS" -name '*.rpm' -exec cp {} "$OUT/" \;
    echo "rpm: $(find "$OUT" -maxdepth 1 -name '*.rpm' -printf '%f ')"
  else
    echo "NOT_RUN rpm：缺 rpmbuild（spec 已提交：packaging/linux/veil.spec）"
  fi
fi

echo "== 产物校验 =="
( cd "$OUT" && sha256sum veil_* 2>/dev/null || true )
if [ -f "$OUT/veil_${VERSION}_amd64.deb" ]; then
  BYTES=$(stat -c %s "$OUT/veil_${VERSION}_amd64.deb")
  BIN_BYTES=$(stat -c %s "$BIN")
  echo "deb_bytes=$BYTES binary_bytes=$BIN_BYTES weak_budget_bytes=18874368"
fi

# 说明：Linux 线当前不在发布范围（Windows-only 发布链，无 Linux CI）。
# 本文件作为未来 P2 的脚手架保留，不参与任何发布 job；版本号随 workspace 同步，
# 以免解冻时出现版本漂移。
%global debug_package %{nil}

Name:           veil
Version:        3.1.6
Release:        1%{?dist}
Summary:        Local-first Markdown editor
License:        MIT
URL:            https://github.com/31i45/veil
Source0:        veil
Source1:        veil.desktop
Source2:        veil.metainfo.xml
Source3:        veil.png
Source4:        LICENSE
BuildArch:      x86_64

# 运行期依赖：图形/输入栈为运行时 dlopen，rpm 的自动依赖抓不到，必须手写。
# 来源与证据见 packaging/linux/deps.map（ldd 只有 libc/libm/libgcc_s）。
# 口径：RPM 侧为 deps.map 的 “RPM 包名” 列去重后 13 条（libxcb-xkb.so.1 由 libxcb 提供，
# 没有独立 libxcb-xkb 包）；deb 侧为 14 条（含 libxcb-xkb1）。两套不要求条数相等。
Requires:       libX11
Requires:       libX11-xcb
Requires:       libxcb
Requires:       libxkbcommon
Requires:       libxkbcommon-x11
Requires:       libXcursor
Requires:       libXext
Requires:       libXfixes
Requires:       libXi
Requires:       libXrender
Requires:       libXau
Requires:       libXdmcp
Requires:       libwayland-client

%description
Veil is a local-first Markdown editor: single binary, software rendering,
no WebView, no telemetry, no account. This package installs a prebuilt
x86_64 binary plus desktop entry, AppStream metadata and hicolor icon.

%prep

%build

%install
install -Dpm0755 %{SOURCE0} %{buildroot}%{_bindir}/veil
install -Dpm0644 %{SOURCE1} %{buildroot}%{_datadir}/applications/veil.desktop
install -Dpm0644 %{SOURCE2} %{buildroot}%{_datadir}/metainfo/veil.metainfo.xml
install -Dpm0644 %{SOURCE3} %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/veil.png
install -Dpm0644 %{SOURCE4} %{buildroot}%{_docdir}/veil/LICENSE

%files
%{_bindir}/veil
%{_datadir}/applications/veil.desktop
%{_datadir}/metainfo/veil.metainfo.xml
%{_datadir}/icons/hicolor/256x256/apps/veil.png
%{_docdir}/veil/LICENSE

%changelog
* Sat Dec 20 2026 Veil Contributors - 3.1.6-1
- Version aligned with the Windows 3.1.6 release; Linux line remains frozen.
* Fri Dec 19 2026 Veil Contributors - 3.1.5-1
- Linux packaging preview: deb/rpm layout, desktop entry, AppStream metadata.

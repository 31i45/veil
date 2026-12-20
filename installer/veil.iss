; Veil Windows 安装脚本（Inno Setup 6.3+）。
;
; 两种安装模式共用同一 AppId，保证覆盖升级与卸载识别稳定：
;   - 默认（PrivilegesRequired=lowest）：当前用户安装到 {autopf}\Veil，
;     文件关联由 veil.exe /register 写入 HKCU（只填空位，可精确撤销）。
;   - 管理员（PrivilegesRequiredOverridesAllowed=dialog commandline）：机器级安装到
;     {commonpf}\Veil，文件关联由本脚本写入 HKLM，卸载时由 Inno 按记录删除。
;
; 文件关联不抢默认应用：只写 ProgID、DefaultIcon、shell\open\command 与
; `.md\OpenWithProgids` 候选值，从不写 UserChoice，也不覆盖他人已有值。
; 单实例由程序自身保证（Local\ 命名互斥 + 命名管道，按登录会话隔离）；
; CloseApplications 让覆盖升级先关闭正在运行的 veil.exe，避免文件占用。

#ifndef AppVersion
  #error "AppVersion must be supplied by tools/installer.ps1"
#endif
#ifndef BundleDir
  #error "BundleDir must be supplied by tools/installer.ps1"
#endif
#ifndef RepoRoot
  #error "RepoRoot must be supplied by tools/installer.ps1"
#endif
#ifndef OutputDirectory
  #error "OutputDirectory must be supplied by tools/installer.ps1"
#endif
#ifndef VersionDescription
  #define VersionDescription "Veil Setup"
#endif

[Setup]
; AppId 是升级/卸载身份，发布后不得更改。
AppId={{00420A86-79F1-4485-ABB5-40BB8C2868E9}
AppName=Veil
AppVersion={#AppVersion}
AppVerName=Veil {#AppVersion}
AppPublisher=Veil
AppPublisherURL=https://github.com/31i45/veil
VersionInfoCompany=Veil
VersionInfoDescription={#VersionDescription}
VersionInfoProductName=Veil
VersionInfoVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
VersionInfoProductVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoOriginalFileName=veil-setup-{#AppVersion}.exe
; {autopf} 在普通用户模式映射到 {localappdata}\Programs，在管理员模式映射到
; {commonpf}（Program Files）。UsePreviousAppDir 保证覆盖升级沿用旧目录。
DefaultDirName={autopf}\Veil
DefaultGroupName=Veil
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
; 仅 x64（含 Windows 11 ARM64 的 x64 仿真）；64 位模式让 HKLM\Software\Classes
; 与 {autopf} 落在 64 位视图，资源管理器才能正确读取机器级关联。
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile={#RepoRoot}\LICENSE
OutputDir={#OutputDirectory}
OutputBaseFilename=veil-setup-{#AppVersion}
SetupIconFile={#RepoRoot}\icons\veil.ico
UninstallDisplayIcon={app}\veil.exe
UninstallDisplayName=Veil {#AppVersion}
Uninstallable=yes
CreateUninstallRegKey=yes
UsePreviousAppDir=yes
; 覆盖升级时先关闭正在运行的 veil.exe（Restart Manager），安装后不自动重启。
CloseApplications=yes
RestartApplications=no
; 关联变更后通知资源管理器刷新图标与「打开方式」。
ChangesAssociations=yes
; 安装日志留在 %TEMP%，用于诊断安装/卸载失败；不含用户文档内容。
SetupLogging=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Signing is configured by tools/installer.ps1 via ISCC --signtool and only
; emitted when a certificate is supplied. SignTool also signs the uninstaller
; and Setup's temporary self-copies; SignedUninstaller makes that explicit.
#ifdef SigningToolName
SignTool={#SigningToolName}
#endif
#ifdef SignUninstaller
SignedUninstaller=yes
#endif

[CustomMessages]
AssociateMarkdown=Associate .md files with Veil (fills only empty associations)

[Files]
Source: "{#BundleDir}\veil.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\THIRD-PARTY-LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\SECURITY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\SUPPORT.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\icons\veil.ico"; DestDir: "{app}\icons"; Flags: ignoreversion

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associate"; Description: "{cm:AssociateMarkdown}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce

[Icons]
Name: "{group}\Veil"; Filename: "{app}\veil.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Veil"; Filename: "{app}\veil.exe"; WorkingDir: "{app}"; Tasks: desktopicon

; 机器级关联（仅管理员模式 + 用户勾选关联任务）。
; 无 UserChoice、无 `.md` 默认值：只登记 ProgID 与「打开方式」候选，默认应用仍由用户决定。
[Registry]
Root: HKLM; Subkey: "Software\Classes\Veil.Markdown"; ValueType: string; ValueName: ""; ValueData: "Veil Markdown Document"; Flags: uninsdeletekey; Check: IsAdminInstallMode and TaskSelected('associate')
Root: HKLM; Subkey: "Software\Classes\Veil.Markdown\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\veil.exe"",-2"; Check: IsAdminInstallMode and TaskSelected('associate')
Root: HKLM; Subkey: "Software\Classes\Veil.Markdown\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\veil.exe"" ""%1"""; Check: IsAdminInstallMode and TaskSelected('associate')
Root: HKLM; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Veil.Markdown"; ValueData: ""; Flags: uninsdeletevalue; Check: IsAdminInstallMode and TaskSelected('associate')
Root: HKLM; Subkey: "Software\Classes\Applications\veil.exe"; ValueType: string; ValueName: ""; ValueData: "Veil"; Flags: uninsdeletekey; Check: IsAdminInstallMode and TaskSelected('associate')
Root: HKLM; Subkey: "Software\Classes\Applications\veil.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\veil.exe"",-2"; Check: IsAdminInstallMode and TaskSelected('associate')
Root: HKLM; Subkey: "Software\Classes\Applications\veil.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\veil.exe"" ""%1"""; Check: IsAdminInstallMode and TaskSelected('associate')

[Run]
; 当前用户模式：交给程序自己的 /register 写 HKCU（含所有权记录，/unregister 可精确撤销）。
Filename: "{app}\veil.exe"; Parameters: "/register /quiet"; WorkingDir: "{app}"; Flags: runhidden waituntilterminated; Check: (not IsAdminInstallMode) and TaskSelected('associate')
Filename: "{app}\veil.exe"; Description: "{cm:LaunchProgram,Veil}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; 只撤销当前用户的 HKCU 关联；机器级 HKLM 项由上面的 uninsdelete* 按安装记录删除。
; 程序不在时 skipifdoesntexist 保证卸载不因缺少 exe 失败。
Filename: "{app}\veil.exe"; Parameters: "/unregister /quiet"; WorkingDir: "{app}"; RunOnceId: "VeilUnregister"; Flags: skipifdoesntexist

[Code]
// [Registry]/[Run] 的 Check 条件里用到 TaskSelected，Inno Setup 没有同名内置函数，
// 必须在这里显式定义（Pascal Script 里注释用 //，不能用 Inno 脚本段的 ;）。
function TaskSelected(const TaskName: String): Boolean;
begin
  Result := WizardIsTaskSelected(TaskName);
end;


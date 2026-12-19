# Veil ignored 探针门禁（清单驱动）—— PowerShell 入口。
#
# 判定逻辑在 `tools/xtask`（Rust）：`cargo run -p xtask --locked -- probe ...`。
# 本脚本只负责透传分层与报告路径、并原样传回退出码。
# 这样做的原因见 docs/qa/qa-gates-handoff.md：旧版把所有 #[ignore] 一次性跑完，
# 无法区分"没跑"和"跑了但空过"，也无法在 PR 上只跑便宜子集。
#
# 分层：
#   -Tier pr           每个 PR/push：清单里 tier=pr 的确定性探针
#   -Tier interactive  交互桌面 + 固定规格机器：含时序/内存/窗口/真实字体
#   -Tier all（默认）   全部（本地取证用，等价于旧版"全跑"）
#
# 用法：
#   pwsh -NoProfile -File tools/verify/probe-gate.ps1 -Tier pr
#   pwsh -NoProfile -File tools/verify/probe-gate.ps1 -Tier interactive -Report target\probe-gate.json

[CmdletBinding()]
param(
    [ValidateSet('pr', 'interactive', 'all')]
    [string]$Tier = 'all',

    [string]$Report
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$xtaskArgs = @('run', '-p', 'xtask', '--locked', '--', 'probe', '--tier', $Tier)
if (-not [string]::IsNullOrWhiteSpace($Report)) { $xtaskArgs += @('--report', $Report) }

Push-Location $repoRoot
try {
    & cargo @xtaskArgs
    exit $LASTEXITCODE
}
finally {
    Pop-Location
}

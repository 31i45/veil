# 门禁自检入口：证明"门禁会变红"。
#
# 判定逻辑在 tools/verify/qa_gates_selftest.py（含假 cargo 与清单变异），
# 本脚本只做 python 发现与退出码透传，便于 CI 用一条命令调用。
#
# 覆盖：清单 +1/-1 行必须失败、0 passed 必须失败、child 无 PROBE 必须失败、
#      未允许的 SKIP 必须失败、YAML 可解析且含必备门禁、.ps1 语法可解析。

[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { $python = Get-Command python3 -ErrorAction SilentlyContinue }
if (-not $python) {
    Write-Host 'QA-GATES-SELFTEST FAIL stage=python-missing'
    exit 2
}

$runner = Join-Path $PSScriptRoot 'qa_gates_selftest.py'
if (-not (Test-Path -LiteralPath $runner)) {
    Write-Host "QA-GATES-SELFTEST FAIL stage=runner-missing detail=$runner"
    exit 2
}

& $python.Source $runner
exit $LASTEXITCODE

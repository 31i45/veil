<#
.SYNOPSIS
    独立重建 docs/qa/adjacency-digest.txt（摘要表）。

.DESCRIPTION
    摘要表是 CommonMark/GFM 相邻用例的 HTML SHA-256 基准。它**只能**由本工具重建：
    测试自身在摘要缺失/为空/少行时一律 panic，不允许"缺了就自动生成"
    （红队 ST6 第 8 项：panic 文案指向的重建路径必须真实可达，且不能复用
    digest_expected() 的读取路径）。

    本工具做三件事：
      1. 拒绝在 CI 中运行（$env:CI 存在即退出）；
      2. 要求显式 -Approval（工单号），并把审批号写进输出；
      3. 只在拿到审批后设置 VEIL_QA_APPROVAL + UPDATE_GOLDEN，再调用生成用例，
         结束后打印 git diff 与文件 SHA-256，供人工审查与证据归档。

.PARAMETER Approval
    工单号/审批号，必填。

.PARAMETER DryRun
    只打印将要执行的命令，不真正重建。

.EXAMPLE
    pwsh -NoProfile -File tools/verify/rebuild-digest.ps1 -Approval ISSUE-1234
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Approval,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Push-Location $repo
try {
    if ($env:CI) {
        Write-Host 'REBUILD-DIGEST REFUSED reason=ci-environment'
        Write-Host '  摘要重建不得在 CI 中执行：那等于让门禁生成自己的判据。'
        exit 2
    }
    if ([string]::IsNullOrWhiteSpace($Approval)) {
        Write-Host 'REBUILD-DIGEST REFUSED reason=approval-empty'
        exit 2
    }

    $digest = 'docs/qa/adjacency-digest.txt'
    $before = if (Test-Path $digest) { (Get-FileHash $digest -Algorithm SHA256).Hash } else { '<missing>' }
    Write-Host "REBUILD-DIGEST approval=$Approval digest=$digest before=$before"
    Write-Host '  将执行：cargo test -p veil --test syntax_matrix（VEIL_QA_APPROVAL + UPDATE_GOLDEN=1）'
    Write-Host '  注意：该次运行结果不得作为门禁证据；请在提交说明中引用审批号。'

    if ($DryRun) {
        Write-Host 'REBUILD-DIGEST DRY_RUN=1（未执行）'
        exit 0
    }

    $env:VEIL_QA_APPROVAL = $Approval
    $env:UPDATE_GOLDEN = '1'
    try {
        cargo test -p veil --locked --test syntax_matrix -- --nocapture
        $code = $LASTEXITCODE
    }
    finally {
        Remove-Item Env:VEIL_QA_APPROVAL -ErrorAction SilentlyContinue
        Remove-Item Env:UPDATE_GOLDEN -ErrorAction SilentlyContinue
    }
    if ($code -ne 0) {
        Write-Host "REBUILD-DIGEST FAIL reason=generator-failed exit=$code"
        exit $code
    }

    if (-not (Test-Path $digest)) {
        Write-Host 'REBUILD-DIGEST FAIL reason=digest-not-written'
        exit 1
    }
    $after = (Get-FileHash $digest -Algorithm SHA256).Hash
    $lines = (Get-Content $digest | Measure-Object -Line).Lines
    Write-Host "REBUILD-DIGEST after=$after lines=$lines"
    Write-Host '  人工审查：git diff --stat -- docs/qa/adjacency-digest.txt'
    git --no-pager diff --stat -- $digest
    Write-Host 'REBUILD-DIGEST VERDICT=REBUILT（需人工 review 后提交）'
    exit 0
}
finally {
    Pop-Location
}

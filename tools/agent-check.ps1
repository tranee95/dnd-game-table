$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

if ($args.Count -eq 0) {
    Write-Output 'Usage: pwsh -NoProfile -File tools/agent-check.ps1 <command> [arguments...]'
    exit 2
}

$command = $args[0]
$commandArgs = @($args | Select-Object -Skip 1)
$repoRoot = Split-Path -Parent $PSScriptRoot
$logDirectory = Join-Path $repoRoot 'target/agent-checks'
$null = New-Item -ItemType Directory -Path $logDirectory -Force
$logPath = Join-Path $logDirectory "$([DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss'))-$PID.log"
$timer = [Diagnostics.Stopwatch]::StartNew()

Push-Location -LiteralPath $repoRoot
try {
    $application = Get-Command -Name $command -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $application) {
        "Command unavailable: $command" | Set-Content -LiteralPath $logPath
        $exitCode = 127
    } else {
        & $application.Source @commandArgs 2>&1 | Out-File -LiteralPath $logPath -Encoding utf8
        $exitCode = $LASTEXITCODE
    }
} finally {
    Pop-Location
}

$elapsed = [Math]::Round($timer.Elapsed.TotalSeconds, 1)
if ($exitCode -eq 0) {
    Write-Output "PASS (${elapsed}s) log=$logPath"
} else {
    Write-Output "FAIL (exit $exitCode, ${elapsed}s) log=$logPath"
    Get-Content -LiteralPath $logPath -Tail 16 | ForEach-Object {
        if ($_.Length -gt 240) { $_.Substring(0, 240) + '...' } else { $_ }
    }
}
exit $exitCode

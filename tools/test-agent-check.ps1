$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$pwsh = (Get-Process -Id $PID).Path
$runner = Join-Path $PSScriptRoot 'agent-check.ps1'

function Assert-Check($ChildCommand, $ExpectedExit, $ExpectedStatus) {
    $summary = @(& $pwsh -NoProfile -File $runner $pwsh -NoProfile -Command $ChildCommand 2>&1)
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne $ExpectedExit -or $summary[0] -notmatch "^$ExpectedStatus .* log=(.+)$") {
        throw "Expected $ExpectedStatus with exit $ExpectedExit, got exit ${exitCode}: $summary"
    }

    $log = Get-Content -LiteralPath $Matches[1] -Raw
    if ($log -notmatch 'stdout-marker' -or $log -notmatch 'stderr-marker') {
        throw 'The log must keep both output streams.'
    }

    if ($ExpectedExit -eq 0 -and $summary.Count -ne 1) {
        throw 'Success must print one summary line.'
    }
    if ($ExpectedExit -ne 0 -and ($summary.Count -gt 17 -or $summary[-1] -ne 'last-line' -or $log -notmatch 'line-1\r?\n')) {
        throw 'Failure must show a bounded log tail and keep the earlier lines on disk.'
    }
}

$markers = '[Console]::WriteLine("stdout-marker"); [Console]::Error.WriteLine("stderr-marker");'
Assert-Check "$markers exit 0" 0 PASS
Assert-Check "$markers 1..100 | ForEach-Object { 'line-' + `$_ }; 'last-line'; exit 7" 7 FAIL
Write-Output 'Agent check runner tests passed.'
exit 0

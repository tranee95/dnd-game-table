$ErrorActionPreference = 'Stop'

$prepare = Join-Path $PSScriptRoot 'prepare-test-profile.ps1'
$runs = Join-Path (Split-Path -Parent $PSScriptRoot) 'target/profile-tests'
$run = [IO.Directory]::CreateDirectory((Join-Path $runs ([guid]::NewGuid().ToString())))
$relativeProfile = 'Clean profile [1]'
$profilePath = Join-Path $run.FullName $relativeProfile
$documents = Join-Path $profilePath 'Documents'
$local = Join-Path (Join-Path $profilePath 'AppData') 'Local'
$originalProfile = $env:USERPROFILE
$originalLocal = $env:LOCALAPPDATA

Push-Location -LiteralPath $run.FullName
try {
    $childEnv = & $prepare -ProfilePath $relativeProfile
    if ($childEnv.USERPROFILE -ne $profilePath -or $childEnv.LOCALAPPDATA -ne $local) {
        throw 'The child process environment must point to the prepared profile and its Local folder.'
    }
    foreach ($directory in $documents, $local) {
        if (-not [IO.Directory]::Exists($directory)) { throw "Missing directory: $directory" }
    }

    $existingFile = Join-Path $documents 'existing.txt'
    [IO.File]::WriteAllText($existingFile, 'preserve this file')
    $again = & $prepare -ProfilePath $profilePath
    if ($again.USERPROFILE -ne $profilePath -or $again.LOCALAPPDATA -ne $local -or
        [IO.File]::ReadAllText($existingFile) -ne 'preserve this file') {
        throw 'Preparing the same profile again must preserve its paths and existing files.'
    }
    if ($env:USERPROFILE -cne $originalProfile -or $env:LOCALAPPDATA -cne $originalLocal) {
        throw 'Preparing a profile must preserve the calling process environment.'
    }
} finally {
    Pop-Location
    if ($run.Parent.FullName -eq [IO.Path]::GetFullPath($runs)) {
        Remove-Item -LiteralPath $run.FullName -Recurse -Force
    }
}
Write-Output 'Clean profile preparation passed.'

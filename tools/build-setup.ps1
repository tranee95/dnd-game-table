#Requires -Version 7.0

param(
    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string]$Version,
    [Parameter(Mandatory)]
    [string]$Archive
)

$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Build the installer on x64 Windows.'
}

$package = (Resolve-Path -LiteralPath $Archive).Path
$zip = [IO.Compression.ZipFile]::OpenRead($package)
try {
    foreach ($entry in @('dnd-table.exe', 'USER_GUIDE.md', "versions/$Version/dnd-table.exe", "versions/$Version/assets/packs/dndavid/pack.ron")) {
        if ($null -eq $zip.GetEntry($entry)) { throw "The archive is missing $entry." }
    }
} finally {
    $zip.Dispose()
}

$update = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'release-update.ps1') -Raw
$setup = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'release-setup.ps1') -Raw
$script = @"
. {
$update
}
$setup
Start-WindowsSetup `$env:DND_SETUP_PACKAGE `$env:DND_SETUP_VERSION
"@
$destination = Join-Path (Split-Path -Parent $package) 'dnd-table-setup-windows-x64.exe'
$staging = Join-Path (Split-Path -Parent $package) ('setup-stage-' + [guid]::NewGuid() + '.exe')

$env:DND_SETUP_ARCHIVE = $package
$env:DND_BUNDLED_VERSION = $Version
$env:DND_SETUP_COMMAND = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script))
try {
    $source = Join-Path $PSScriptRoot 'windows-setup.rs'
    $icon = Join-Path (Split-Path -Parent $PSScriptRoot) 'assets/branding/app-icon.res'
    rustc --edition 2024 --target x86_64-pc-windows-msvc -C opt-level=s -C strip=symbols -C "link-arg=$icon" $source -o $staging
    if ($LASTEXITCODE -ne 0) { throw 'The Windows setup build failed.' }
    [IO.File]::Move($staging, $destination, $true)
    Write-Host "Windows setup: $destination"
} finally {
    Remove-Item Env:DND_SETUP_ARCHIVE, Env:DND_SETUP_COMMAND, Env:DND_BUNDLED_VERSION -ErrorAction SilentlyContinue
    [IO.File]::Delete($staging)
    [IO.File]::Delete([IO.Path]::ChangeExtension($staging, '.pdb'))
}

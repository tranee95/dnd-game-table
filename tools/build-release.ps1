#Requires -Version 7.0

param(
    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string]$Version
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$target = Join-Path $repo 'target'
$release = Join-Path $target 'github-release'
if (-not $IsWindows -or [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Build the portable release on x64 Windows.'
}

Push-Location -LiteralPath $repo
try {
    # The same version is used by Cargo, the ZIP payload and the GitHub tag.
    $metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed.' }
    $app = $metadata.packages | Where-Object name -CEQ 'table-app'
    if ($app.version -cne $Version) { throw "Cargo version $($app.version) does not match $Version." }

    cargo build --locked --release --target-dir $target -p table-app
    if ($LASTEXITCODE -ne 0) { throw 'The release build failed.' }

    $stage = Join-Path $target ('release-stage-' + [guid]::NewGuid())
    try {
        $payload = Join-Path $stage "versions/$Version"
        $null = New-Item -ItemType Directory -Path $payload -Force
        Copy-Item -LiteralPath (Join-Path $target 'release/dnd-table.exe') -Destination $payload
        Copy-Item -LiteralPath (Join-Path $repo 'assets') -Destination $payload -Recurse
        Copy-Item -LiteralPath (Join-Path $repo 'docs/USER_GUIDE.md') -Destination $stage

        $update = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'release-update.ps1') -Raw
        $env:DND_UPDATE_COMMAND = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($update))
        $env:DND_BUNDLED_VERSION = $Version
        try {
            $launcher = Join-Path $PSScriptRoot 'windows-launcher.rs'
            $icon = Join-Path $repo 'assets/branding/app-icon.res'
            rustc --edition 2024 --target x86_64-pc-windows-msvc -C opt-level=s -C strip=symbols -C "link-arg=$icon" $launcher -o (Join-Path $stage 'dnd-table.exe')
            if ($LASTEXITCODE -ne 0) { throw 'The launcher build failed.' }
            [IO.File]::Delete((Join-Path $stage 'dnd-table.pdb'))
        } finally {
            Remove-Item Env:DND_UPDATE_COMMAND, Env:DND_BUNDLED_VERSION -ErrorAction SilentlyContinue
        }

        $null = New-Item -ItemType Directory -Path $release -Force
        $archive = Join-Path $release 'dnd-table-windows-x64.zip'
        $draftArchive = Join-Path $target ('release-archive-' + [guid]::NewGuid() + '.zip')
        try {
            [IO.Compression.ZipFile]::CreateFromDirectory($stage, $draftArchive)
            [IO.File]::Move($draftArchive, $archive, $true)
        } finally {
            if ([IO.File]::Exists($draftArchive)) { [IO.File]::Delete($draftArchive) }
        }
        Write-Host "Portable release: $archive"
    } finally {
        if ([IO.Directory]::Exists($stage)) { [IO.Directory]::Delete($stage, $true) }
    }
} finally {
    Pop-Location
}

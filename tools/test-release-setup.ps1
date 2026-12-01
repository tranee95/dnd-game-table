#Requires -Version 5.1

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/release-setup.ps1"

function Assert-Content([string]$Path, [string]$Expected) {
    $actual = Get-Content -LiteralPath $Path
    if ($actual -cne $Expected) { throw "Expected [$Expected] at $Path, got [$actual]." }
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('dnd-setup-test-' + [guid]::NewGuid())
Add-Type -AssemblyName System.IO.Compression.FileSystem
try {
    $install = Join-Path $root 'install'
    foreach ($tag in @('7.0.0', '7.10.0')) {
        $package = Join-Path $root $tag
        $payload = Join-Path $package "versions/$tag"
        $assets = Join-Path $payload 'assets/packs/dndavid'
        $null = New-Item -ItemType Directory -Force -Path $assets
        Set-Content -LiteralPath (Join-Path $package 'dnd-table.exe') -Value "launcher $tag"
        Set-Content -LiteralPath (Join-Path $payload 'dnd-table.exe') -Value "game $tag"
        Set-Content -LiteralPath (Join-Path $payload 'table-launcher.exe') -Value 'native'
        Set-Content -LiteralPath (Join-Path $assets 'pack.ron') -Value 'test'
        Set-Content -LiteralPath (Join-Path $package 'USER_GUIDE.md') -Value "guide $tag"
        $archive = Join-Path $root "$tag.zip"
        [IO.Compression.ZipFile]::CreateFromDirectory($package, $archive)
        Install-SetupPackage $archive $install $tag
        Assert-Content (Join-Path $install 'dnd-table.exe') "launcher $tag"
        Assert-Content (Join-Path $install "versions/$tag/dnd-table.exe") "game $tag"
        Assert-Content (Join-Path $install 'USER_GUIDE.md') "guide $tag"
    }

    Install-SetupPackage (Join-Path $root '7.0.0.zip') $install '7.0.0'
    Assert-Content (Join-Path $install 'dnd-table.exe') 'launcher 7.10.0'
    Assert-Content (Join-Path $install 'versions/7.10.0/dnd-table.exe') 'game 7.10.0'

    [IO.File]::Delete((Join-Path $install 'versions/7.10.0/table-launcher.exe'))
    $repack = Join-Path $root '7.10.0'
    Set-Content -LiteralPath (Join-Path $repack 'versions/7.10.0/table-launcher.exe') -Value 'native'
    Set-Content -LiteralPath (Join-Path $repack 'versions/7.10.0/dnd-table.exe') -Value 'repacked game'
    $replacement = Join-Path $root 'replacement.zip'
    [IO.Compression.ZipFile]::CreateFromDirectory($repack, $replacement)
    Install-SetupPackage $replacement $install '7.10.0'
    Assert-Content (Join-Path $install 'versions/7.10.0/dnd-table.exe') 'repacked game'
    Assert-Content (Join-Path $install 'versions/7.10.0/table-launcher.exe') 'native'

    $failed = $false
    try {
        Install-SetupPackage (Join-Path $root '7.0.0.zip') $install '7.11.0'
    } catch {
        if ($_.Exception.Message -notmatch 'payload') { throw }
        $failed = $true
    }
    if (-not $failed) { throw 'A package for the wrong version was installed.' }
    Assert-Content (Join-Path $install 'dnd-table.exe') 'launcher 7.10.0'
} finally {
    if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
}

Write-Host 'Windows setup tests passed.'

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
    $legacy = Join-Path $install 'versions/7.0.2'
    $null = New-Item -ItemType Directory -Force (Join-Path $legacy 'assets/packs/dndavid')
    [IO.File]::WriteAllText((Join-Path $legacy 'assets/packs/dndavid/pack.ron'),'legacy')
    [IO.File]::WriteAllText((Join-Path $legacy 'dnd-table.exe'),'old game')
    [IO.File]::WriteAllText((Join-Path $legacy 'custom.txt'),'keep')
    $orphan = Join-Path $install 'resources/8.0.0/assets/packs/dndavid'
    $null = New-Item -ItemType Directory -Force $orphan
    [IO.File]::WriteAllText((Join-Path $orphan 'pack.ron'),'staged')
    foreach ($tag in @('7.0.0a', '7.10.0', '8.0.0a')) {
        $package = Join-Path $root $tag
        $payload = Join-Path $package "resources/$tag"
        $assets = Join-Path $payload 'assets/packs/dndavid'
        $null = New-Item -ItemType Directory -Force -Path $assets
        Set-Content -LiteralPath (Join-Path $package 'dnd-table.exe') -Value "game $tag"
        Set-Content -LiteralPath (Join-Path $assets 'pack.ron') -Value 'test'
        Set-Content -LiteralPath (Join-Path $package 'USER_GUIDE.md') -Value "guide $tag"
        $archive = Join-Path $root "$tag.zip"
        [IO.Compression.ZipFile]::CreateFromDirectory($package, $archive)
        Install-SetupPackage $archive $install $tag
        Assert-Content (Join-Path $install 'dnd-table.exe') "game $tag"
        Assert-Content (Join-Path $install "resources/$tag/assets/packs/dndavid/pack.ron") "test"
        Assert-Content (Join-Path $install 'USER_GUIDE.md') "guide $tag"
    }

    Install-SetupPackage (Join-Path $root '7.0.0a.zip') $install '7.0.0a'
    Assert-Content (Join-Path $install 'dnd-table.exe') 'game 8.0.0a'
    if (@(Get-ChildItem -LiteralPath $install -Filter "*.exe" -Recurse).Count -ne 1) {throw "Expected one game executable."}
    Assert-Content (Join-Path $legacy "custom.txt") "keep"
    $failed = $false
    try {
        Install-SetupPackage (Join-Path $root '7.0.0a.zip') $install '7.11.0'
    } catch {
        if ($_.Exception.Message -notmatch 'payload') { throw }
        $failed = $true
    }
    if (-not $failed) { throw 'A package for the wrong version was installed.' }
    Assert-Content (Join-Path $install 'dnd-table.exe') 'game 8.0.0a'
} finally {
    if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
}

Write-Host 'Windows setup tests passed.'

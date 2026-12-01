#Requires -Version 5.1

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/release-update.ps1"

function Assert-Equal($Actual, $Expected) {
    if ($Actual -cne $Expected) {
        throw "Expected [$Expected], got [$Actual]."
    }
}

$asset = [pscustomobject]@{
    name = 'dnd-table-windows-x64.zip'
    state = 'uploaded'
    size = 123
    digest = 'sha256:' + ('a' * 64)
}
$release = [pscustomobject]@{
    tag_name = '7.10.0'
    draft = $false
    prerelease = $false
    assets = @($asset)
}
Assert-Equal (Get-ReleaseUpdate $release ([version]'7.9.9')).Tag '7.10.0'
Assert-Equal (Get-ReleaseUpdate $release ([version]'7.10.0')) $null
Assert-Equal (Get-ReleaseUpdate $release ([version]'8.0.0')) $null
$release.prerelease = $true
Assert-Equal (Get-ReleaseUpdate $release ([version]'7.0.0')) $null
$release.prerelease = $false
$release.draft = $true
Assert-Equal (Get-ReleaseUpdate $release ([version]'7.0.0')) $null
$release.draft = $false
$release.tag_name = '7.10.0-rc.1'
Assert-Equal (Get-ReleaseUpdate $release ([version]'7.0.0')) $null
$release.tag_name = '7.10.0'
$asset.digest = $null
Assert-Equal (Get-ReleaseUpdate $release ([version]'7.0.0')) $null

function New-TestPayload([string]$Path) {
    $null = New-Item -ItemType Directory -Path (Join-Path $Path 'assets/packs/dndavid') -Force
    Set-Content -LiteralPath (Join-Path $Path 'dnd-table.exe') -Value 'test'
    Set-Content -LiteralPath (Join-Path $Path 'assets/packs/dndavid/pack.ron') -Value 'test'
}

$root = Join-Path ([System.IO.Path]::GetTempPath()) ('dnd-update-test-' + [guid]::NewGuid())
$versions = Join-Path $root 'install/versions'
try {
    New-TestPayload (Join-Path $versions '7.0.0')
    $null = New-Item -ItemType Directory -Path (Join-Path $versions '99.0.0')
    Assert-Equal (Get-InstalledVersions $versions | Select-Object -First 1).Name '7.0.0'

    $download = Join-Path $root 'download'
    New-TestPayload (Join-Path $download 'versions/7.10.0')
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = Join-Path $root 'update.zip'
    [IO.Compression.ZipFile]::CreateFromDirectory($download, $archive)
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash

    $failed = $false
    try {
        Install-Release $versions $archive '7.10.0' ('0' * 64)
    } catch {
        if ($_.Exception.Message -notmatch 'SHA-256') { throw }
        $failed = $true
    }
    Assert-Equal $failed $true
    Assert-Equal (Get-InstalledVersions $versions | Select-Object -First 1).Name '7.0.0'
    Install-Release $versions $archive '7.10.0' $hash
    Assert-Equal (Get-InstalledVersions $versions | Select-Object -First 1).Name '7.10.0'
    Assert-Equal (Test-Path -LiteralPath (Join-Path $versions '7.0.0/dnd-table.exe')) $true

    $failed = $false
    try {
        Install-Release $versions $archive '7.11.0' $hash
    } catch {
        if ($_.Exception.Message -notmatch 'payload') { throw }
        $failed = $true
    }
    Assert-Equal $failed $true
    Assert-Equal (Get-InstalledVersions $versions | Select-Object -First 1).Name '7.10.0'

    function Invoke-RestMethod { throw 'Simulated offline launch.' }
    function Write-UpdateLog($Message) { $script:updateError = $Message }
    function Start-Process($FilePath, $WorkingDirectory) {
        Assert-Equal $FilePath (Join-Path $WorkingDirectory 'dnd-table.exe')
        $script:launched = Split-Path -Leaf $WorkingDirectory
    }

    Start-InstalledGame (Split-Path -Parent $versions)
    Assert-Equal $launched '7.10.0'
    Assert-Equal $updateError 'Simulated offline launch.'

    $freshInstall = Join-Path $root 'fresh-install'
    New-TestPayload (Join-Path $freshInstall 'versions/7.0.0')
    $asset.digest = 'sha256:' + $hash.ToLowerInvariant()
    $asset.size = (Get-Item -LiteralPath $archive).Length
    $script:packagePath = $archive
    function Invoke-RestMethod { $release }
    function Show-UpdateResult($Tag, $Installed) {
        $script:updateResult = "$Tag/$Installed"
    }
    function Save-ReleaseArchive($Uri, $Archive) { throw 'Simulated interrupted download.' }

    Start-InstalledGame $freshInstall
    Assert-Equal $updateResult '7.10.0/False'
    Assert-Equal $updateError 'Update 7.10.0: Simulated interrupted download.'
    Assert-Equal $launched '7.0.0'

    function Save-ReleaseArchive($Uri, $Archive) {
        Copy-Item -LiteralPath $script:packagePath -Destination $Archive
    }
    Start-InstalledGame $freshInstall
    Assert-Equal $updateResult '7.10.0/True'
    Assert-Equal $launched '7.10.0'
    $script:updateResult = $null
    Start-InstalledGame $freshInstall
    Assert-Equal $updateResult $null
    Assert-Equal $launched '7.10.0'
    . "$PSScriptRoot/release-update.ps1"

    $previousSystemRoot = $env:SystemRoot
    try {
        $env:SystemRoot = $root
        $testUrl = 'https://github.com/example/releases/download/7.10.0/update.zip'
        $downloaded = Join-Path $root 'downloaded.zip'
        function Invoke-WebRequest($Uri, $UserAgent, [switch]$UseBasicParsing, $TimeoutSec, $OutFile) {
            Assert-Equal $Uri $testUrl
            Assert-Equal $TimeoutSec 60
            Set-Content -LiteralPath $OutFile -Value 'fallback download'
        }
        Save-ReleaseArchive $testUrl $downloaded
        Assert-Equal (Get-Content -LiteralPath $downloaded) 'fallback download'
    } finally {
        $env:SystemRoot = $previousSystemRoot
    }
} finally {
    if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
}

Write-Host 'Release update tests passed.'

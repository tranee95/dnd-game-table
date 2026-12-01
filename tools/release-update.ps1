# Embedded in the Windows launcher by build-release.ps1.
$ErrorActionPreference = 'Stop'
$repository = 'tranee95/dnd-game-table'
$archiveName = 'dnd-table-windows-x64.zip'

function ConvertTo-ReleaseVersion([string]$Tag) {
    if ($Tag -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') { return }
    $parsed = $null
    if ([version]::TryParse($Tag, [ref]$parsed)) { $parsed }
}

function Get-ReleaseUpdate($Release, [version]$Installed) {
    $version = ConvertTo-ReleaseVersion $Release.tag_name
    if ($null -eq $version -or $version -le $Installed -or $Release.draft -or $Release.prerelease) {
        return
    }

    $asset = $Release.assets | Where-Object { $_.name -ceq $archiveName -and $_.state -ceq 'uploaded' }
    if ($asset.size -gt 0 -and $asset.size -le 256MB -and $asset.digest -cmatch '^sha256:[0-9a-f]{64}$') {
        [pscustomobject]@{
            Tag = $Release.tag_name
            Size = $asset.size
            Hash = $asset.digest.Substring(7)
        }
    }
}

function Test-Payload([string]$Path) {
    [IO.File]::Exists((Join-Path $Path 'dnd-table.exe')) -and
        [IO.File]::Exists((Join-Path $Path 'assets/packs/dndavid/pack.ron'))
}

function Get-InstalledVersions([string]$Versions) {
    Get-ChildItem -LiteralPath $Versions -Directory |
        Where-Object { (ConvertTo-ReleaseVersion $_.Name) -and (Test-Payload $_.FullName) } |
        Sort-Object -Property { [version]$_.Name } -Descending
}

function Publish-ReleasePayload([string]$Versions, [string]$Payload, [string]$Tag) {
    $destination = Join-Path $Versions $Tag
    if ([IO.Directory]::Exists($destination) -and -not (Test-Payload $destination)) {
        [IO.Directory]::Move($destination, (Join-Path $Versions ('.incomplete-' + [guid]::NewGuid())))
    }
    [IO.Directory]::Move($Payload, $destination)
}

function Install-Release([string]$Versions, [string]$Archive, [string]$Tag, [string]$Hash) {
    if (-not (ConvertTo-ReleaseVersion $Tag)) { throw 'Invalid release tag.' }
    if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne $Hash) {
        throw 'Release SHA-256 verification failed.'
    }

    # Stage on the installation volume, then make the complete version visible in one rename.
    $stage = Join-Path $Versions ('.stage-' + [guid]::NewGuid())
    try {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($Archive, $stage)
        $payload = Join-Path $stage "versions/$Tag"
        if (-not (Test-Payload $payload)) { throw 'The archive is missing the release payload.' }
        Publish-ReleasePayload $Versions $payload $Tag
    } finally {
        if ([IO.Directory]::Exists($stage)) { [IO.Directory]::Delete($stage, $true) }
    }
}

function Save-ReleaseArchive([string]$Uri, [string]$Archive) {
    $curl = Join-Path $env:SystemRoot 'System32/curl.exe'
    if ([IO.File]::Exists($curl)) {
        $options = @(
            '-q', '--fail', '--silent', '--show-error', '--location',
            '--proto', '=https', '--proto-redir', '=https', '--max-time', '60',
            '--output', $Archive, $Uri
        )
        & $curl @options
        if ($LASTEXITCODE -ne 0) { throw "Release download failed (curl exit code $LASTEXITCODE)." }
        return
    }

    Invoke-WebRequest -Uri $Uri -UserAgent 'DnD-Table-Updater' -UseBasicParsing -TimeoutSec 60 -OutFile $Archive
}

function Write-UpdateLog([string]$Message) {
    try {
        $logs = Join-Path $env:LOCALAPPDATA 'DnD Table/logs'
        $null = [IO.Directory]::CreateDirectory($logs)
        Add-Content -LiteralPath (Join-Path $logs 'updater.log') -Encoding UTF8 -Value "$([DateTime]::UtcNow.ToString('o')) $Message"
    } catch {
        Write-Verbose $_.Exception.Message
    }
}

function Show-UpdateResult([string]$Tag, [bool]$Installed) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $message, $icon = if ($Installed) {
            "Версия $Tag установлена. Нажмите OK, чтобы запустить игру.", 'Information'
        } else {
            "Не удалось установить версию $Tag. Будет запущена установленная сборка. Сведения об ошибке записаны в updater.log.", 'Warning'
        }
        $null = [Windows.Forms.MessageBox]::Show($message, 'D&D Game Table', 'OK', $icon)
    } catch {
        Write-UpdateLog $_.Exception.Message
    }
}

function Update-Installation([string]$Versions) {
    # Two launcher processes can share an installation without writing to it concurrently.
    $lock = [IO.File]::Open((Join-Path $Versions '.update.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    $tag = $null
    $updated = $false
    try {
        $installed = Get-InstalledVersions $Versions | Select-Object -First 1
        $current = if ($null -eq $installed) { [version]'0.0.0' } else { [version]$installed.Name }
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $request = @{
            Uri = "https://api.github.com/repos/$repository/releases/latest"
            Headers = @{ Accept = 'application/vnd.github+json' }
            UserAgent = 'DnD-Table-Updater'
            UseBasicParsing = $true
            TimeoutSec = 5
        }
        $release = Invoke-RestMethod @request
        $update = Get-ReleaseUpdate $release $current
        if ($null -eq $update) { return }

        $tag = $update.Tag
        $archive = Join-Path $Versions ('.download-' + [guid]::NewGuid() + '.zip')
        try {
            Save-ReleaseArchive "https://github.com/$repository/releases/download/$tag/$archiveName" $archive
            if ((Get-Item -LiteralPath $archive).Length -ne $update.Size) {
                throw 'The release download size does not match GitHub metadata.'
            }
            Install-Release $Versions $archive $tag $update.Hash
            $updated = $true
        } finally {
            if ([IO.File]::Exists($archive)) { [IO.File]::Delete($archive) }
        }
    } catch {
        if ($null -eq $tag) { throw }
        Write-UpdateLog ("Update {0}: {1}" -f $tag, $_.Exception.Message)
    } finally {
        $lock.Dispose()
        if ($null -ne $tag) { Show-UpdateResult $tag $updated }
    }
}

function Start-InstalledGame([string]$Root) {
    $env:DND_LAUNCHER_SHOWS_UPDATES = '1'
    $versions = Join-Path $Root 'versions'
    try {
        Update-Installation $versions
    } catch {
        # An offline launch, a read-only folder or a failed update can still play.
        Write-UpdateLog $_.Exception.Message
    }

    foreach ($candidate in (Get-InstalledVersions $versions)) {
        try {
            $application = Join-Path $candidate.FullName 'dnd-table.exe'
            Start-Process -FilePath $application -WorkingDirectory $candidate.FullName
            return
        } catch {
            Write-UpdateLog $_.Exception.Message
        }
    }
    throw 'No installed version of D&D Game Table could be started.'
}

if ($MyInvocation.InvocationName -ne '.') {
    Start-InstalledGame $env:DND_INSTALL_ROOT
}

# Embedded in the Windows setup executable by build-setup.ps1.
$ErrorActionPreference = 'Stop'

function ConvertTo-ReleaseVersion([string]$Tag) {
    if ($Tag -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)a?$') { return }
    $parsed = $null
    if ([version]::TryParse($Tag.TrimEnd('a'), [ref]$parsed)) {
        $revision = if ($Tag.EndsWith('a')) { 0 } else { 1 }
        [version]::new($parsed.Major, $parsed.Minor, $parsed.Build, $revision)
    }
}

function Test-Resources([string]$Path) {
    [IO.File]::Exists((Join-Path $Path 'assets/packs/dndavid/pack.ron'))
}
function Remove-LegacyGameExecutables([string]$Install) {
    $legacy = Join-Path $Install 'versions'
    if (-not [IO.Directory]::Exists($legacy)) { return }
    if ((Get-Item -LiteralPath $legacy).Attributes -band [IO.FileAttributes]::ReparsePoint) { return }
    foreach ($dir in (Get-ChildItem -LiteralPath $legacy -Directory)) {
        if (($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $dir.Name -notin @('7.0.0','7.0.1','7.0.2') -or -not (Test-Resources $dir.FullName)) { continue }
        $oldGame = Join-Path $dir.FullName 'dnd-table.exe'
        if ([IO.File]::Exists($oldGame)) { [IO.File]::Delete($oldGame) }
    }
}

function Install-SetupPackage([string]$Archive, [string]$Install, [string]$Tag) {
    $version = ConvertTo-ReleaseVersion $Tag
    if ($null -eq $version) { throw 'Invalid release tag.' }

    $versions = Join-Path $Install 'resources'
    $null = [IO.Directory]::CreateDirectory($versions)
    $lock = [IO.File]::Open((Join-Path $versions '.update.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    try {
        $stage = Join-Path $Install ('.setup-' + [guid]::NewGuid())
        try {
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            [IO.Compression.ZipFile]::ExtractToDirectory($Archive, $stage)
            $payload = Join-Path $stage "resources/$Tag"
            if (-not (Test-Resources $payload)) { throw 'The archive is missing the release payload.' }

            $launcher = Join-Path $Install 'dnd-table.exe'
            $activeFile = Join-Path $versions '.active-version'
            $active = if ([IO.File]::Exists($activeFile)) { ConvertTo-ReleaseVersion ([IO.File]::ReadAllText($activeFile).Trim()) }
            $updateGame = $null -eq $active -or $active -le $version -or -not [IO.File]::Exists($launcher)
            foreach ($name in @('USER_GUIDE.md', 'dnd-table.exe')) {
                if (-not [IO.File]::Exists((Join-Path $stage $name))) {
                    throw "The archive is missing $name."
                }
            }

            $destination = Join-Path $versions $Tag
            if (-not (Test-Resources $destination)) {
                if ([IO.Directory]::Exists($destination)) {
                    [IO.Directory]::Move($destination, (Join-Path $versions ('.incomplete-' + [guid]::NewGuid())))
                }
                [IO.Directory]::Move($payload, $destination)
            }
            if ($updateGame) {
                foreach ($name in @('USER_GUIDE.md', 'dnd-table.exe')) {
                    $source = Join-Path $stage $name
                    $file = Join-Path $Install $name
                    if ([IO.File]::Exists($file)) {
                        [IO.File]::Replace($source, $file, [NullString]::Value)
                    } else {
                        [IO.File]::Move($source, $file)
                    }
                }
            }
            if ($updateGame) {
                $marker = Join-Path $stage 'active-version'
                [IO.File]::WriteAllText($marker, $Tag)
                if ([IO.File]::Exists($activeFile)) { [IO.File]::Replace($marker, $activeFile, [NullString]::Value) }
                else { [IO.File]::Move($marker, $activeFile) }
                Remove-LegacyGameExecutables $Install
            }
        } finally {
            if ([IO.Directory]::Exists($stage)) { [IO.Directory]::Delete($stage, $true) }
        }
    } finally {
        $lock.Dispose()
    }
}

function Start-WindowsSetup([string]$Archive, [string]$Tag) {
    Add-Type -AssemblyName System.Windows.Forms
    $title = 'D&D Game Table Setup'
    try {
        $install = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs/DnD Game Table'
        $choice = [Windows.Forms.MessageBox]::Show("Install D&D Game Table $Tag for this Windows user?$([Environment]::NewLine)$install", $title, 'OKCancel', 'Question')
        if ($choice -ne 'OK') { return }

        Install-SetupPackage $Archive $install $Tag

        $launcher = Join-Path $install 'dnd-table.exe'
        $description = "You can open the game from $launcher."
        try {
            $programs = [Environment]::GetFolderPath('Programs')
            $shell = New-Object -ComObject WScript.Shell
            $shortcut = $shell.CreateShortcut((Join-Path $programs 'D&D Game Table.lnk'))
            $shortcut.TargetPath = $launcher
            $shortcut.WorkingDirectory = $install
            $shortcut.Save()
            $description = 'Open D&D Game Table from the Start menu.'
        } catch {
            Write-Verbose $_.Exception.Message
        }
        $null = [Windows.Forms.MessageBox]::Show($description, $title, 'OK', 'Information')
    } catch {
        $null = [Windows.Forms.MessageBox]::Show($_.Exception.Message, $title, 'OK', 'Error')
        exit 1
    }
}

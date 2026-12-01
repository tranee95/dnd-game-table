# Embedded in the Windows setup executable by build-setup.ps1.
$ErrorActionPreference = 'Stop'

function Install-SetupPackage([string]$Archive, [string]$Install, [string]$Tag) {
    $version = ConvertTo-ReleaseVersion $Tag
    if ($null -eq $version) { throw 'Invalid release tag.' }

    $versions = Join-Path $Install 'versions'
    $null = [IO.Directory]::CreateDirectory($versions)
    $lock = [IO.File]::Open((Join-Path $versions '.update.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    try {
        $stage = Join-Path $Install ('.setup-' + [guid]::NewGuid())
        try {
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            [IO.Compression.ZipFile]::ExtractToDirectory($Archive, $stage)
            $payload = Join-Path $stage "versions/$Tag"
            if (-not (Test-Payload $payload)) { throw 'The archive is missing the release payload.' }

            $launcher = Join-Path $Install 'dnd-table.exe'
            $current = Get-InstalledVersions $versions | Select-Object -First 1
            $updateLauncher = $null -eq $current -or [version]$current.Name -le $version -or
                -not [IO.File]::Exists($launcher)
            foreach ($name in @('USER_GUIDE.md', 'dnd-table.exe')) {
                if (-not [IO.File]::Exists((Join-Path $stage $name))) {
                    throw "The archive is missing $name."
                }
            }

            $destination = Join-Path $versions $Tag
            if (-not (Test-Payload $destination)) {
                Publish-ReleasePayload $versions $payload $Tag
            }

            if ($updateLauncher) {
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

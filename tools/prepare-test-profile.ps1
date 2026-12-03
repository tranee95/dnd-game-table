param(
    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string]$ProfilePath
)

$ErrorActionPreference = 'Stop'
$profileRoot = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($ProfilePath)
$local = Join-Path (Join-Path $profileRoot 'AppData') 'Local'
[void][IO.Directory]::CreateDirectory((Join-Path $profileRoot 'Documents'))
[void][IO.Directory]::CreateDirectory($local)

@{ USERPROFILE = $profileRoot; LOCALAPPDATA = $local }

param([string[]]$Paths)

# Match the push paths in .github/workflows/ci.yml.
$inputDirectories = '^(crates|assets|tools|\.cargo|\.github/workflows)/'
$inputFiles = @(
    'Cargo.toml', 'Cargo.lock', 'rust-toolchain', 'rust-toolchain.toml',
    'rustfmt.toml', '.rustfmt.toml', 'clippy.toml', '.clippy.toml',
    'deny.toml', '_typos.toml', 'hk.pkl', 'mise.toml'
)

foreach ($path in $Paths) {
    $isBuildInput = $path -cmatch $inputDirectories -or [array]::IndexOf($inputFiles, $path) -ge 0
    if ($isBuildInput -and $path -cnotlike '*.md') {
        return $true
    }
}

return $false

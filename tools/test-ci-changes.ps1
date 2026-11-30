$ErrorActionPreference = 'Stop'

$classifier = Join-Path $PSScriptRoot 'ci-changes.ps1'

function Assert-CiChanges([string[]]$Paths, [bool]$Expected) {
    $result = & $classifier -Paths $Paths
    if ($result -ne $Expected) {
        throw "Expected CI to be $Expected for [$($Paths -join ', ')], got $result."
    }
}

Assert-CiChanges @() $false
Assert-CiChanges @('README.md', 'docs/ARCHITECTURE.md', 'AGENTS.md', 'CLAUDE.md') $false
Assert-CiChanges @('.codex/config.toml', '.agents/skills/local/SKILL.md') $false
Assert-CiChanges @('crates/table-core/README.md', 'assets/branding/CREDITS.md', 'tools/README.md') $false
Assert-CiChanges @('README.md', 'crates/table-core/src/lib.rs') $true
Assert-CiChanges @('crates/table-core/tests/fixtures/scene.ron') $true
Assert-CiChanges @('assets/packs/dndavid/pack.ron') $true
Assert-CiChanges @('tools/check.ps1') $true
Assert-CiChanges @('.github/workflows/ci.yml') $true
Assert-CiChanges @('.cargo/config.toml') $true

foreach ($file in @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'rustfmt.toml',
    'clippy.toml', 'deny.toml', '_typos.toml', 'hk.pkl', 'mise.toml')) {
    Assert-CiChanges @($file) $true
}

Write-Output 'CI change filter tests passed.'

# Classification: SHARED_ENGINEERING
#
# Local development entry point for the harmonyCare Core slice (PDR-0003).
#
# Runs cargo inside the WSL Ubuntu distribution against the local PostgreSQL
# container. The database password is read from the container's environment
# at run time and passed to the child process only. It is never printed,
# never written to disk, and never stored in this repository.
#
# Usage (from the repository root, in Windows PowerShell 5.1 or later):
#   powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 check
#   powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 test
#   powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 serve
#   powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 verify-journal
#   powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 rebuild-projections
#
# Why WSL: Windows Smart App Control, when enforced, blocks the unsigned
# build-script executables that cargo compiles, so native Windows builds fail
# with OS error 4551. The Linux toolchain in WSL is not affected, and Linux is
# the production target family. See core/README.md.
#
# This file must stay ASCII-only (PDR-0001).

[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateSet('check', 'test', 'serve', 'verify-journal', 'rebuild-projections')]
    [string] $Task = 'test',

    [string] $Distribution = 'Ubuntu',
    [string] $Container = 'harmonycare-postgres',
    [string] $DatabaseHost = '127.0.0.1',
    [int] $DatabasePort = 5432,
    [string] $InstitutionId = 'synthetic-hospital.example.org'
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path

function Get-ContainerSetting {
    param([string[]] $Lines, [string] $Name)
    $prefix = $Name + '='
    foreach ($line in $Lines) {
        if ($line.StartsWith($prefix)) { return $line.Substring($prefix.Length) }
    }
    return $null
}

$envLines = & podman inspect $Container --format '{{range .Config.Env}}{{println .}}{{end}}'
if ($LASTEXITCODE -ne 0) {
    Write-Error "Cannot inspect container '$Container'. Start it with: podman start $Container"
    exit 2
}
$user = Get-ContainerSetting $envLines 'POSTGRES_USER'
$password = Get-ContainerSetting $envLines 'POSTGRES_PASSWORD'
$database = Get-ContainerSetting $envLines 'POSTGRES_DB'
if (-not $user) { $user = 'postgres' }
if (-not $database) { $database = $user }
if (-not $password) {
    Write-Error "Container '$Container' defines no POSTGRES_PASSWORD; set HARMONYCARE_DATABASE_URL by hand."
    exit 2
}

$credentials = [uri]::EscapeDataString($user) + ':' + [uri]::EscapeDataString($password)
$server = 'postgres://' + $credentials + '@' + $DatabaseHost + ':' + $DatabasePort
$password = $null
$credentials = $null

# Process-scoped variables, forwarded into WSL through WSLENV only.
$env:HARMONYCARE_ENV = 'development'
$env:HARMONYCARE_INSTITUTION_ID = $InstitutionId
$env:HARMONYCARE_DATABASE_URL = $server + '/' + $database
# Tests create and drop their own harmonycare_test_* databases on this server.
$env:HARMONYCARE_TEST_DATABASE_URL = $server + '/' + $database
$server = $null
$forward = @('HARMONYCARE_ENV/u', 'HARMONYCARE_INSTITUTION_ID/u', 'HARMONYCARE_DATABASE_URL/u', 'HARMONYCARE_TEST_DATABASE_URL/u')
foreach ($optional in @('HARMONYCARE_BIND', 'HARMONYCARE_LOG', 'HARMONYCARE_LOG_FORMAT')) {
    if (Test-Path ('env:' + $optional)) { $forward += ($optional + '/u') }
}
$env:WSLENV = ($forward -join ':')

switch ($Task) {
    'check' { $cargo = 'cargo fmt --all --check && cargo clippy --locked --workspace --all-targets -- -D warnings' }
    'test' { $cargo = 'cargo test --locked --workspace' }
    default { $cargo = 'cargo run --locked --quiet -p harmonycare-node --bin harmonycare-node -- ' + $Task }
}

# The target directory lives on the Linux file system: faster than /mnt/c,
# and outside the repository so that boundary checks do not scan it.
$bash = 'export CARGO_TARGET_DIR=$HOME/.cache/harmonycare/target; ' + $cargo

try {
    & wsl.exe -d $Distribution --cd $RepoRoot -- bash -lc $bash
    $code = $LASTEXITCODE
}
finally {
    Remove-Item Env:HARMONYCARE_DATABASE_URL, Env:HARMONYCARE_TEST_DATABASE_URL -ErrorAction SilentlyContinue
}
exit $code

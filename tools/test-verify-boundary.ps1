# Classification: SHARED_ENGINEERING
<#
.SYNOPSIS
    Tests for tools/verify-boundary.ps1 and the hooks in tools/git-hooks.

.DESCRIPTION
    Creates temporary Git repositories under the system temporary directory,
    seeds them with synthetic violations that are assembled at run time (so
    this file contains none of the patterns under test), runs the boundary
    check, and compares exit codes and reported rule IDs with expectations.
    Temporary repositories are deleted afterwards.

    All data is synthetic. Nothing is sent over a network; the push test uses
    a local bare repository.

.NOTES
    Exit code 0 when every case passes, 1 when any case fails.
    Runs on Windows PowerShell 5.1 and PowerShell 7 or later. Needs git.
    Keep this file ASCII-only.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$Checker = Join-Path $PSScriptRoot 'verify-boundary.ps1'
$HookSource = Join-Path $PSScriptRoot 'git-hooks'
$Shell = (Get-Process -Id $PID).Path
$OnWindows = [System.Environment]::OSVersion.Platform -eq [System.PlatformID]::Win32NT
$Utf8 = New-Object System.Text.UTF8Encoding($false)
$TempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ('harmonycare-boundary-tests-' + [guid]::NewGuid().ToString('N').Substring(0, 12))
$Results = New-Object System.Collections.Generic.List[object]

# Git exports these to hooks; the tests must address their own repositories.
foreach ($name in @('GIT_DIR', 'GIT_INDEX_FILE', 'GIT_WORK_TREE', 'GIT_OBJECT_DIRECTORY', 'GIT_PREFIX')) {
    Remove-Item -Path ('Env:' + $name) -ErrorAction SilentlyContinue
}

# Synthetic trigger values, assembled so that this file does not contain them.
$Synthetic = @{
    RestrictedDeclaration = 'Classification: ' + 'FOUNDER' + '_' + 'ONLY'
    UnknownDeclaration    = '| Classification | **' + 'SYNTHETIC' + '_' + 'SECRET** |'
    RestrictedMarkerCsv   = '"synthetic.md","' + 'TEAM' + '_' + 'RESTRICTED"'
    PrivateKeyHeader      = '-----BEGIN ' + 'OPENSSH PRIVATE KEY-----'
    GitHubToken           = 'gh' + 'p_' + ('Z9' * 18)
    AwsKeyId              = 'AK' + 'IA' + ('Q' * 16)
    DoubleEncoded         = 'TPS ' + [char]0x00C2 + [char]0x00A7 + '1.1'
    BidiOverride          = 'abc' + [char]0x202E + 'def'
    StatusClaim           = 'This synthetic component ' + 'is' + ' validated.'
    NonAsciiPowerShell    = "Write-Output 'caf" + [char]0x00E9 + "'"
}

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

function Invoke-Native {
    # Runs a native command, capturing stdout and stderr as strings.
    param([string]$FilePath, [string[]]$Arguments)
    $saved = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $output = @(& $FilePath @Arguments 2>&1 | ForEach-Object { [string]$_ })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $saved
    }
    return [pscustomobject]@{ ExitCode = $code; Output = $output }
}

function Invoke-TestGit {
    param([string]$Repository, [string[]]$Arguments)
    return Invoke-Native -FilePath 'git' -Arguments (@('-C', $Repository) + $Arguments)
}

function Invoke-RequiredGit {
    param([string]$Repository, [string[]]$Arguments)
    $result = Invoke-TestGit -Repository $Repository -Arguments $Arguments
    if ($result.ExitCode -ne 0) {
        throw ('setup failed: git {0}: {1}' -f ($Arguments -join ' '), ($result.Output -join ' '))
    }
}

function Write-TestFile {
    param([string]$Repository, [string]$Path, $Content)
    $full = Join-Path $Repository $Path
    $directory = Split-Path -Parent $full
    if (-not (Test-Path -LiteralPath $directory)) { [void](New-Item -ItemType Directory -Path $directory -Force) }
    if ($Content -is [byte[]]) {
        [System.IO.File]::WriteAllBytes($full, $Content)
    } else {
        [System.IO.File]::WriteAllText($full, [string]$Content, $Utf8)
    }
}

function New-TestRepository {
    param([string]$Name)
    $path = Join-Path $TempRoot $Name
    [void](New-Item -ItemType Directory -Path $path -Force)
    Invoke-RequiredGit $path @('-c', 'init.defaultBranch=main', 'init', '-q')
    Invoke-RequiredGit $path @('config', 'user.name', 'Synthetic Test')
    Invoke-RequiredGit $path @('config', 'user.email', 'synthetic@example.invalid')
    Invoke-RequiredGit $path @('config', 'core.autocrlf', 'false')
    Write-TestFile $path 'README.md' ("# Synthetic repository`n`nClassification: SHARED_ENGINEERING`n")
    Invoke-RequiredGit $path @('add', '-A')
    Invoke-RequiredGit $path @('commit', '-q', '-m', 'Synthetic baseline')
    return $path
}

function Install-Tools {
    # Copies the check and hooks into a test repository, as a clone would have them.
    param([string]$Repository)
    $hooks = Join-Path $Repository 'tools/git-hooks'
    [void](New-Item -ItemType Directory -Path $hooks -Force)
    Copy-Item -LiteralPath $Checker -Destination (Join-Path $Repository 'tools')
    Copy-Item -Path (Join-Path $HookSource '*') -Destination $hooks
    if (-not $OnWindows) { & chmod +x (Join-Path $hooks 'pre-commit') (Join-Path $hooks 'pre-push') }
}

function Invoke-Checker {
    param([string]$Repository, [switch]$History)
    $arguments = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', $Checker, '-Root', $Repository)
    if ($History) { $arguments += '-History' }
    return Invoke-Native -FilePath $Shell -Arguments $arguments
}

function Get-ReportedRules {
    param([string[]]$Output, [string]$Level)
    return @($Output | Where-Object { $_ -match ('^' + $Level + ' [A-Z0-9-]+ ') } |
        ForEach-Object { ($_ -split ' ')[1] } | Sort-Object -Unique)
}

function Add-Result {
    param([string]$Name, [System.Collections.Generic.List[string]]$Problems, [string[]]$Output)
    $Results.Add([pscustomobject]@{ Name = $Name; Passed = ($Problems.Count -eq 0) })
    if ($Problems.Count -eq 0) {
        Write-Output ('PASS  ' + $Name)
    } else {
        Write-Output ('FAIL  {0}: {1}' -f $Name, ($Problems -join '; '))
        foreach ($line in $Output) { Write-Output ('        ' + $line) }
    }
}

function Test-Case {
    param(
        [string]$Name,
        [scriptblock]$Arrange,
        [int]$ExpectedExit,
        [string[]]$ExpectedRules = @(),
        [string[]]$ExpectedAdvisories = @(),
        [string[]]$OutputMustContain = @(),
        [string[]]$MustNotPrint = @(),
        [switch]$History,
        [switch]$NoRepository
    )
    $problems = New-Object System.Collections.Generic.List[string]
    $output = @()
    try {
        if ($NoRepository) {
            $target = Join-Path $TempRoot ('plain-' + ($Results.Count + 1))
            [void](New-Item -ItemType Directory -Path $target -Force)
        } else {
            $target = New-TestRepository ('case-' + ($Results.Count + 1))
        }
        if ($null -ne $Arrange) { & $Arrange $target }
        $result = Invoke-Checker -Repository $target -History:$History
        $output = $result.Output
        if ($result.ExitCode -ne $ExpectedExit) {
            $problems.Add(('exit code {0}, expected {1}' -f $result.ExitCode, $ExpectedExit))
        }
        $failed = Get-ReportedRules -Output $output -Level 'FAIL'
        $advised = Get-ReportedRules -Output $output -Level 'ADVISORY'
        foreach ($rule in $ExpectedRules) { if ($failed -notcontains $rule) { $problems.Add('missing FAIL ' + $rule) } }
        foreach ($rule in $failed) { if ($ExpectedRules -notcontains $rule) { $problems.Add('unexpected FAIL ' + $rule) } }
        foreach ($rule in $ExpectedAdvisories) { if ($advised -notcontains $rule) { $problems.Add('missing ADVISORY ' + $rule) } }
        foreach ($rule in $advised) { if ($ExpectedAdvisories -notcontains $rule) { $problems.Add('unexpected ADVISORY ' + $rule) } }
        $joined = $output -join "`n"
        foreach ($text in $OutputMustContain) { if (-not $joined.Contains($text)) { $problems.Add('output lacks "' + $text + '"') } }
        foreach ($text in $MustNotPrint) { if ($joined.Contains($text)) { $problems.Add('output repeats matched content') } }
    } catch {
        $problems.Add('error: ' + $_.Exception.Message)
    }
    Add-Result -Name $Name -Problems $problems -Output $output
}

# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------

try {
    [void](New-Item -ItemType Directory -Path $TempRoot -Force)
    Write-Output ('verify-boundary tests: ' + $Checker)

    Test-Case -Name 'clean repository passes' -ExpectedExit 0 -Arrange {
        param($r) Write-TestFile $r 'docs/note.md' "Synthetic note.`n"
    }
    Test-Case -Name 'batch file with CRLF passes' -ExpectedExit 0 -Arrange {
        param($r) Write-TestFile $r 'tools/run.cmd' "@echo off`r`necho synthetic`r`n"
    }
    Test-Case -Name 'shared engineering classification passes' -ExpectedExit 0 -Arrange {
        param($r) Write-TestFile $r 'docs/table.md' "| Classification | **SHARED_ENGINEERING** |`n"
    }
    Test-Case -Name 'environment example file passes' -ExpectedExit 0 -Arrange {
        param($r) Write-TestFile $r '.env.example' "SYNTHETIC_SETTING=`n"
    }
    Test-Case -Name 'canonical file name is found even when ignored' -ExpectedExit 1 -ExpectedRules 'NAME-CANONICAL' -Arrange {
        param($r)
        Write-TestFile $r '.gitignore' "harmonycare_TPS.md`n"
        Write-TestFile $r 'harmonycare_TPS.md' "Synthetic placeholder.`n"
    }
    Test-Case -Name 'vault path is found even when ignored' -ExpectedExit 1 -ExpectedRules 'PATH-VAULT' -Arrange {
        param($r)
        Write-TestFile $r '.gitignore' "founder-vault/`n"
        Write-TestFile $r 'founder-vault/notes.txt' "Synthetic placeholder.`n"
    }
    Test-Case -Name 'key and environment files' -ExpectedExit 1 -ExpectedRules 'FILE-CREDENTIAL' -Arrange {
        param($r)
        Write-TestFile $r 'config/service.pem' "synthetic`n"
        Write-TestFile $r '.env' "SYNTHETIC_SETTING=1`n"
    }
    Test-Case -Name 'restricted classification declaration' -ExpectedExit 1 -ExpectedRules 'CLASSIFICATION' -Arrange {
        param($r) Write-TestFile $r 'docs/a.md' ($Synthetic.RestrictedDeclaration + "`n")
    }
    Test-Case -Name 'restricted marker inside CSV' -ExpectedExit 1 -ExpectedRules 'CLASSIFICATION' -Arrange {
        param($r) Write-TestFile $r 'data/files.csv' ('"path","classification"' + "`n" + $Synthetic.RestrictedMarkerCsv + "`n")
    }
    Test-Case -Name 'unknown classification declaration' -ExpectedExit 1 -ExpectedRules 'CLASSIFICATION' -Arrange {
        param($r) Write-TestFile $r 'docs/b.md' ($Synthetic.UnknownDeclaration + "`n")
    }
    Test-Case -Name 'private-key block' -ExpectedExit 1 -ExpectedRules 'SECRET-PRIVATE-KEY' -Arrange {
        param($r) Write-TestFile $r 'docs/key.txt' ($Synthetic.PrivateKeyHeader + "`n")
    }
    Test-Case -Name 'credential tokens are reported without echoing them' -ExpectedExit 1 -ExpectedRules 'SECRET-TOKEN' `
        -MustNotPrint @($Synthetic.GitHubToken, $Synthetic.AwsKeyId) -Arrange {
        param($r) Write-TestFile $r 'config/settings.txt' ("token=" + $Synthetic.GitHubToken + "`nkey=" + $Synthetic.AwsKeyId + "`n")
    }
    Test-Case -Name 'double-encoded text' -ExpectedExit 1 -ExpectedRules 'TEXT-MOJIBAKE' -Arrange {
        param($r) Write-TestFile $r 'docs/ref.md' ($Synthetic.DoubleEncoded + "`n")
    }
    Test-Case -Name 'bidirectional override character' -ExpectedExit 1 -ExpectedRules 'TEXT-CONTROL' -Arrange {
        param($r) Write-TestFile $r 'docs/bidi.md' ($Synthetic.BidiOverride + "`n")
    }
    Test-Case -Name 'byte-order mark' -ExpectedExit 1 -ExpectedRules 'TEXT-BOM' -Arrange {
        param($r) Write-TestFile $r 'docs/bom.md' ([byte[]](0xEF, 0xBB, 0xBF, 0x61, 0x0A))
    }
    Test-Case -Name 'invalid UTF-8' -ExpectedExit 1 -ExpectedRules 'TEXT-UTF8' -Arrange {
        param($r) Write-TestFile $r 'docs/latin1.md' ([byte[]](0x63, 0x61, 0x66, 0xE9, 0x0A))
    }
    Test-Case -Name 'CRLF document' -ExpectedExit 1 -ExpectedRules 'TEXT-EOL' -Arrange {
        param($r) Write-TestFile $r 'docs/windows.md' "first`r`nsecond`r`n"
    }
    Test-Case -Name 'mixed line endings' -ExpectedExit 1 -ExpectedRules 'TEXT-EOL' -Arrange {
        param($r) Write-TestFile $r 'docs/mixed.md' "first`r`nsecond`n"
    }
    Test-Case -Name 'batch file with LF' -ExpectedExit 1 -ExpectedRules 'TEXT-EOL' -Arrange {
        param($r) Write-TestFile $r 'tools/run.cmd' "@echo off`necho synthetic`n"
    }
    Test-Case -Name 'CRLF in a script with a #! line' -ExpectedExit 1 -ExpectedRules 'TEXT-EOL' -Arrange {
        param($r) Write-TestFile $r 'tools/run' "#!/bin/sh`r`necho synthetic`r`n"
    }
    Test-Case -Name 'non-ASCII PowerShell file' -ExpectedExit 1 -ExpectedRules 'TEXT-PS-ASCII' -Arrange {
        param($r) Write-TestFile $r 'tools/x.ps1' ($Synthetic.NonAsciiPowerShell + "`n")
    }
    Test-Case -Name 'status wording is advisory only' -ExpectedExit 0 -ExpectedAdvisories 'STATUS-LANGUAGE' -Arrange {
        param($r) Write-TestFile $r 'docs/status.md' ($Synthetic.StatusClaim + "`n")
    }
    Test-Case -Name 'staged content removed from the working tree' -ExpectedExit 1 -ExpectedRules 'SECRET-PRIVATE-KEY' `
        -OutputMustContain 'index:docs/staged.md' -Arrange {
        param($r)
        Write-TestFile $r 'docs/staged.md' ($Synthetic.PrivateKeyHeader + "`n")
        Invoke-RequiredGit $r @('add', 'docs/staged.md')
        Remove-Item -LiteralPath (Join-Path $r 'docs/staged.md')
    }

    $commitThenRemove = {
        param($r)
        Write-TestFile $r 'docs/old.md' ('token=' + $Synthetic.GitHubToken + "`n")
        Invoke-RequiredGit $r @('add', '-A')
        Invoke-RequiredGit $r @('commit', '-q', '-m', 'Synthetic violation')
        Invoke-RequiredGit $r @('rm', '-q', 'docs/old.md')
        Invoke-RequiredGit $r @('commit', '-q', '-m', 'Synthetic removal')
    }
    Test-Case -Name 'history-only content passes without -History' -ExpectedExit 0 -Arrange $commitThenRemove
    Test-Case -Name 'history-only content fails with -History' -ExpectedExit 1 -ExpectedRules 'SECRET-TOKEN' `
        -MustNotPrint $Synthetic.GitHubToken -OutputMustContain 'history:docs/old.md@' -History -Arrange $commitThenRemove
    Test-Case -Name 'history-only vault path fails with -History' -ExpectedExit 1 -ExpectedRules 'PATH-VAULT' -History -Arrange {
        param($r)
        Write-TestFile $r 'founder-vault/x.txt' "Synthetic placeholder.`n"
        Invoke-RequiredGit $r @('add', '-A')
        Invoke-RequiredGit $r @('commit', '-q', '-m', 'Synthetic vault path')
        Invoke-RequiredGit $r @('rm', '-q', '-r', 'founder-vault')
        Invoke-RequiredGit $r @('commit', '-q', '-m', 'Synthetic removal')
    }
    Test-Case -Name 'unreachable object fails with -History' -ExpectedExit 1 -ExpectedRules 'SECRET-PRIVATE-KEY' `
        -OutputMustContain '(unreachable blob)@' -History -Arrange {
        param($r)
        # Store a blob that no commit, index entry, or working-tree file references.
        $file = Join-Path $TempRoot ('loose-' + [guid]::NewGuid().ToString('N') + '.txt')
        [System.IO.File]::WriteAllText($file, ($Synthetic.PrivateKeyHeader + "`n"), $Utf8)
        Invoke-RequiredGit $r @('hash-object', '-w', $file)
        Remove-Item -LiteralPath $file
    }
    Test-Case -Name 'directory outside a repository cannot be checked' -ExpectedExit 2 -NoRepository

    # -----------------------------------------------------------------------
    # Hooks
    # -----------------------------------------------------------------------

    $problems = New-Object System.Collections.Generic.List[string]
    $output = @()
    try {
        $repository = New-TestRepository 'hook-commit'
        Install-Tools $repository
        Invoke-RequiredGit $repository @('add', '-A')
        Invoke-RequiredGit $repository @('commit', '-q', '-m', 'Synthetic copy of tools')
        Invoke-RequiredGit $repository @('config', 'core.hooksPath', 'tools/git-hooks')

        Write-TestFile $repository 'docs/clean.md' "Synthetic.`n"
        Invoke-RequiredGit $repository @('add', '-A')
        $clean = Invoke-TestGit $repository @('commit', '-q', '-m', 'Synthetic clean change')
        if ($clean.ExitCode -ne 0) { $problems.Add('pre-commit rejected a clean commit'); $output += $clean.Output }

        Write-TestFile $repository 'docs/key.md' ($Synthetic.PrivateKeyHeader + "`n")
        Invoke-RequiredGit $repository @('add', '-A')
        $blocked = Invoke-TestGit $repository @('commit', '-q', '-m', 'Synthetic violation')
        $output += $blocked.Output
        if ($blocked.ExitCode -eq 0) { $problems.Add('pre-commit allowed a violation') }
        if (-not ($blocked.Output -match '^FAIL SECRET-PRIVATE-KEY ')) { $problems.Add('pre-commit output lacks the rule') }
    } catch {
        $problems.Add('error: ' + $_.Exception.Message)
    }
    Add-Result -Name 'pre-commit hook blocks violations and allows clean commits' -Problems $problems -Output $output

    $problems = New-Object System.Collections.Generic.List[string]
    $output = @()
    try {
        $remote = Join-Path $TempRoot 'remote.git'
        Invoke-RequiredGit $TempRoot @('init', '--bare', '-q', $remote)

        $repository = New-TestRepository 'hook-push-clean'
        Install-Tools $repository
        Invoke-RequiredGit $repository @('add', '-A')
        Invoke-RequiredGit $repository @('commit', '-q', '-m', 'Synthetic copy of tools')
        Invoke-RequiredGit $repository @('config', 'core.hooksPath', 'tools/git-hooks')
        Invoke-RequiredGit $repository @('remote', 'add', 'origin', $remote)
        $clean = Invoke-TestGit $repository @('push', '-q', 'origin', 'main')
        if ($clean.ExitCode -ne 0) { $problems.Add('pre-push rejected clean history'); $output += $clean.Output }

        # A violation committed before the hooks were enabled, then deleted.
        $repository = New-TestRepository 'hook-push-dirty'
        & $commitThenRemove $repository
        Install-Tools $repository
        Invoke-RequiredGit $repository @('add', '-A')
        Invoke-RequiredGit $repository @('commit', '-q', '-m', 'Synthetic copy of tools')
        Invoke-RequiredGit $repository @('config', 'core.hooksPath', 'tools/git-hooks')
        Invoke-RequiredGit $repository @('remote', 'add', 'origin', $remote)
        $blocked = Invoke-TestGit $repository @('push', '-q', 'origin', 'main:dirty')
        $output += $blocked.Output
        if ($blocked.ExitCode -eq 0) { $problems.Add('pre-push allowed history with a violation') }
        if (-not ($blocked.Output -match '^FAIL SECRET-TOKEN history:')) { $problems.Add('pre-push output lacks the history finding') }
        if (($blocked.Output -join "`n").Contains($Synthetic.GitHubToken)) { $problems.Add('output repeats matched content') }
        $refs = Invoke-TestGit $remote @('for-each-ref', '--format=%(refname)', 'refs/heads/dirty')
        if (($refs.Output -join '').Trim().Length -gt 0) { $problems.Add('remote received the blocked branch') }
    } catch {
        $problems.Add('error: ' + $_.Exception.Message)
    }
    Add-Result -Name 'pre-push hook blocks history violations and allows clean history' -Problems $problems -Output $output
} finally {
    if (Test-Path -LiteralPath $TempRoot) {
        Remove-Item -LiteralPath $TempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$failedCount = @($Results | Where-Object { -not $_.Passed }).Count
Write-Output ('{0} of {1} case(s) passed.' -f ($Results.Count - $failedCount), $Results.Count)
if (Test-Path -LiteralPath $TempRoot) { Write-Output ('Note: could not remove ' + $TempRoot) }
if ($failedCount -gt 0) { exit 1 }
exit 0

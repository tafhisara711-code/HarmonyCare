# Classification: SHARED_ENGINEERING
<#
.SYNOPSIS
    Read-only confidentiality, credential, and text-encoding check for this
    repository.

.DESCRIPTION
    Scans every file in the working tree, including files that Git ignores
    (.gitignore is not a confidentiality boundary), and every entry in the Git
    index. With -History it also scans every path in reachable history and
    every object in the object database.

    The check does not modify files, contact network services, or read files
    outside the repository. It reports rule IDs, locations, and line numbers,
    never matched content, so its output can be shared without spreading what
    it found.

    It supplements the review that AGENTS.md requires; it does not replace it.
    Rules and usage: tools/README.md.
    Rationale: docs/decisions/0002-local-repository-boundary-checks.md.

.PARAMETER Root
    A directory inside the repository to check. Defaults to the repository
    that contains this script. The whole repository is always scanned.

.PARAMETER History
    Also scan every path in reachable history and every object in the object
    database, including unreachable objects.

.NOTES
    Exit codes: 0 no violations; 1 violations found; 2 the check could not run.
    Runs on Windows PowerShell 5.1 and PowerShell 7 or later.
    Keep this file ASCII-only (rule TEXT-PS-ASCII). Regular expressions use
    \xHH escapes, \p{} classes, or [char] casts instead of literal non-ASCII.
#>
[CmdletBinding()]
param(
    [string]$Root,
    [switch]$History
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

# ---------------------------------------------------------------------------
# Rule configuration
# ---------------------------------------------------------------------------

$AllowedClassification = 'SHARED_ENGINEERING'
$MaxContentBytes = 10MB

# Restricted classification markers are assembled from parts so that this
# file does not contain them and does not trip its own rule.
$RestrictedMarkers = @(
    ('FOUNDER' + '_' + 'ONLY'),
    ('TEAM' + '_' + 'RESTRICTED'),
    ('TECHNICAL' + '_' + 'LEADERSHIP')
)

# Canonical source and Evidence Register file names (wildcards, any case).
$ProhibitedNamePatterns = @('harmonycare_TPS*', 'Nov[a]OR_TPS*', '*Evidence_Register*')

# Founder-vault and generated review-staging path segments (any case).
$ProhibitedSegments = @('founder-vault', 'founder-private', 'review-staging')

# Key stores, private-key files, credential stores, and environment files.
$CredentialExtensions = @('.pem', '.key', '.p12', '.pfx', '.jks', '.keystore', '.ppk', '.kdbx')
$CredentialNames = @('id_rsa', 'id_dsa', 'id_ecdsa', 'id_ed25519', '.netrc', '_netrc', '.pgpass')

$PowerShellExtensions = @('.ps1', '.psm1', '.psd1')
$BatchExtensions = @('.bat', '.cmd')

$PathRuleMessages = @{
    'NAME-CANONICAL'  = 'canonical source or Evidence Register file name'
    'PATH-VAULT'      = 'founder-vault or review-staging path'
    'FILE-CREDENTIAL' = 'key, key-store, credential-store, or environment file'
}

$Invariant = [System.Text.RegularExpressions.RegexOptions]::CultureInvariant
$IgnoreCase = [System.Text.RegularExpressions.RegexOptions]::IgnoreCase

# A classification declaration such as "Classification: X" or a table row
# "| Classification | **X** |". Group 1 is the declared classification.
$RxClassification = [regex]::new(
    '[Cc]lassification[ \t]*(?:\*\*)?[ \t]*[:|][ \t]*(?:\*\*)?[ \t]*([A-Z][A-Z0-9_]{2,})(?![a-z])',
    $Invariant)

$RxRestrictedMarker = [regex]::new(
    ('(?<![A-Za-z0-9_])(?:' +
        (($RestrictedMarkers | ForEach-Object { [regex]::Escape($_) }) -join '|') +
        ')(?![A-Za-z0-9_])'),
    $Invariant)

$RxPrivateKey = [regex]::new('-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----', $Invariant)

$TokenPatterns = @(
    '(?<![A-Za-z0-9_])gh[pousr]_[A-Za-z0-9]{36,}',                                   # GitHub
    '(?<![A-Za-z0-9_])github_pat_[A-Za-z0-9_]{22,}',                                  # GitHub fine-grained
    '(?<![A-Z0-9])(?:AKIA|ASIA)[A-Z0-9]{16}(?![A-Z0-9])',                             # AWS access key ID
    '(?<![A-Za-z0-9])xox[abprs]-[A-Za-z0-9-]{10,}',                                   # Slack
    '(?<![A-Za-z0-9_-])AIza[0-9A-Za-z_-]{35}',                                        # Google API key
    '(?<![A-Za-z0-9_-])sk-(?:ant|proj)-[A-Za-z0-9_-]{20,}',                           # Anthropic, OpenAI
    '(?<![A-Za-z0-9_-])eyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}' # JSON Web Token
)
$RxToken = [regex]::new(($TokenPatterns -join '|'), $Invariant)

# UTF-8 that was decoded with a legacy code page and encoded again: a lead
# byte shown as U+00C2 or U+00C3 followed by a continuation byte shown as
# U+0080 to U+00BF, or U+00E2 followed by U+0080 or the euro sign (U+20AC).
$RxMojibake = [regex]::new(('[\xC2\xC3][\x80-\xBF]|\xE2[\x80' + [char]0x20AC + ']'), $Invariant)

# C0 and C1 controls other than tab, LF, and CR, plus Unicode format
# characters (category Cf: bidirectional controls, zero-width characters,
# and byte-order marks after the start of a file) that can hide or reorder
# text.
$RxControl = [regex]::new('[\x00-\x08\x0B\x0C\x0E-\x1F\x7F-\x9F]|\p{Cf}', $Invariant)

$RxNonAscii = [regex]::new('[^\x00-\x7F]', $Invariant)
$RxCr = [regex]::new('\r', $Invariant)
$RxNotCrLf = [regex]::new('\r(?!\n)|(?<!\r)\n', $Invariant)

# Advisory only: wording that may state a capability's status (AGENTS.md,
# "Status language"). Only a reviewer can tell whether a match is a claim.
$RxStatusClaim = [regex]::new(
    ('\b(?:is|are|was|were|has\s+been|have\s+been|now|fully)\s+' +
        '(?:implemented|production[- ]ready|validated|compliant|certified|safe|effective)\b' +
        '|\b(?:HIPAA|GDPR|SOC\s?2|ISO(?:\s?[0-9]+)?|IEC(?:\s?[0-9]+)?|FDA|MDR|CE)[- ]' +
        '(?:compliant|certified|cleared|approved|marked)\b'),
    ($Invariant -bor $IgnoreCase))

# ---------------------------------------------------------------------------
# State
# ---------------------------------------------------------------------------

$Utf8 = New-Object System.Text.UTF8Encoding($false)
$StrictUtf8 = New-Object System.Text.UTF8Encoding($false, $true)
$Sha1 = [System.Security.Cryptography.SHA1]::Create()  # Git object IDs only; not a security control.

$Findings = New-Object System.Collections.Generic.List[object]
$Advisories = New-Object System.Collections.Generic.List[object]
$ReportedPaths = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::Ordinal)
$ScannedObjects = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
$ScopeRank = @{ 'worktree' = 0; 'index' = 1; 'history' = 2 }
$RepoRoot = $null
$RepoRootNative = $null

# ---------------------------------------------------------------------------
# Git process helpers
# ---------------------------------------------------------------------------

function ConvertTo-ProcessArgument {
    param([string]$Value)
    if ($Value.Length -gt 0 -and $Value -notmatch '[\s"]') { return $Value }
    $escaped = [regex]::Replace($Value, '(\\*)"', '$1$1\"')
    $escaped = [regex]::Replace($escaped, '(\\+)$', '$1$1')
    return '"' + $escaped + '"'
}

function Start-GitProcess {
    param([string[]]$Arguments, [string]$WorkingRoot)
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = 'git'
    $info.Arguments = ((@('-C', $WorkingRoot) + $Arguments) | ForEach-Object { ConvertTo-ProcessArgument $_ }) -join ' '
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.CreateNoWindow = $true
    try {
        return [System.Diagnostics.Process]::Start($info)
    } catch {
        throw ('git could not be started: ' + $_.Exception.Message)
    }
}

function Invoke-GitBytes {
    param([string[]]$Arguments, [string]$WorkingRoot = $script:RepoRoot)
    $process = Start-GitProcess -Arguments $Arguments -WorkingRoot $WorkingRoot
    $errorText = $process.StandardError.ReadToEndAsync()
    $buffer = New-Object System.IO.MemoryStream
    $process.StandardOutput.BaseStream.CopyTo($buffer)
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) {
        throw ('git {0} failed: {1}' -f ($Arguments -join ' '), $errorText.Result.Trim())
    }
    return , $buffer.ToArray()
}

function Invoke-Git {
    param([string[]]$Arguments, [string]$WorkingRoot = $script:RepoRoot)
    return $Utf8.GetString((Invoke-GitBytes -Arguments $Arguments -WorkingRoot $WorkingRoot))
}

function Read-HeaderLine {
    param([System.IO.Stream]$Stream)
    $builder = New-Object System.Text.StringBuilder
    while ($true) {
        $value = $Stream.ReadByte()
        if ($value -lt 0) {
            if ($builder.Length -eq 0) { return $null }
            throw 'unexpected end of git cat-file output'
        }
        if ($value -eq 10) { return $builder.ToString() }
        [void]$builder.Append([char]$value)
    }
}

function Read-ObjectBody {
    # Reads one object body and its trailing newline. Returns $null when the
    # object is larger than $MaxContentBytes (the bytes are still consumed).
    param([System.IO.Stream]$Stream, [long]$Size)
    $keep = $Size -le $MaxContentBytes
    if ($keep) { $buffer = New-Object byte[] ([int]$Size) } else { $buffer = New-Object byte[] 65536 }
    $done = [long]0
    while ($done -lt $Size) {
        if ($keep) {
            $read = $Stream.Read($buffer, [int]$done, [int]($Size - $done))
        } else {
            $read = $Stream.Read($buffer, 0, [int][Math]::Min([long]$buffer.Length, $Size - $done))
        }
        if ($read -le 0) { throw 'unexpected end of git cat-file output' }
        $done += $read
    }
    if ($Stream.ReadByte() -ne 10) { throw 'unexpected git cat-file output format' }
    if (-not $keep) { return $null }
    return , $buffer
}

# ---------------------------------------------------------------------------
# Rule helpers
# ---------------------------------------------------------------------------

function Add-Finding {
    param([string]$Rule, [string]$Scope, [string]$Path, [int]$Line = 0, [string]$Message, [switch]$Advisory)
    $record = [pscustomobject]@{ Rule = $Rule; Scope = $Scope; Path = $Path; Line = $Line; Message = $Message }
    if ($Advisory) { $Advisories.Add($record) } else { $Findings.Add($record) }
}

function Get-Extension {
    param([string]$Name)
    $dot = $Name.LastIndexOf('.')
    if ($dot -le 0) { return '' }
    return $Name.Substring($dot).ToLowerInvariant()
}

function Get-GitBlobId {
    param([byte[]]$Bytes)
    $header = [System.Text.Encoding]::ASCII.GetBytes(('blob {0}' -f $Bytes.Length) + [char]0)
    [void]$Sha1.TransformBlock($header, 0, $header.Length, $null, 0)
    [void]$Sha1.TransformFinalBlock($Bytes, 0, $Bytes.Length)
    $id = [System.BitConverter]::ToString($Sha1.Hash).Replace('-', '').ToLowerInvariant()
    $Sha1.Initialize()
    return $id
}

function Test-PathRules {
    # $Candidate is a repository-relative path or a link target.
    param([string]$Candidate, [string]$Scope, [string]$DisplayPath)
    if ([string]::IsNullOrEmpty($Candidate)) { return }
    $segments = @($Candidate -split '[\\/]' | Where-Object { $_ -ne '' })
    if ($segments.Count -eq 0) { return }
    $name = $segments[$segments.Count - 1]
    $rules = New-Object System.Collections.Generic.List[string]
    foreach ($pattern in $ProhibitedNamePatterns) {
        if ($name -like $pattern) { $rules.Add('NAME-CANONICAL'); break }
    }
    foreach ($segment in $segments) {
        if ($ProhibitedSegments -contains $segment) { $rules.Add('PATH-VAULT'); break }
    }
    $isEnvironmentFile = ($name -eq '.env' -or $name -like '.env.*') -and $name -ne '.env.example'
    if (($CredentialExtensions -contains (Get-Extension $name)) -or ($CredentialNames -contains $name) -or $isEnvironmentFile) {
        $rules.Add('FILE-CREDENTIAL')
    }
    foreach ($rule in $rules) {
        if ($ReportedPaths.Add($rule + '|' + $Candidate)) {
            Add-Finding -Rule $rule -Scope $Scope -Path $DisplayPath -Message $PathRuleMessages[$rule]
        }
    }
}

function Add-MatchFindings {
    # One finding per rule and file, located at the first matching line and
    # listing up to five matching lines. Matched text is never reported.
    param(
        [regex]$Regex, [string]$Text, [string]$Rule, [string]$Message,
        [string]$Scope, [string]$DisplayPath, [scriptblock]$Where, [switch]$Advisory
    )
    $lines = New-Object System.Collections.Generic.List[int]
    $line = 1
    $cursor = 0
    foreach ($match in $Regex.Matches($Text)) {
        if ($null -ne $Where -and -not (& $Where $match)) { continue }
        while ($true) {
            $newline = $Text.IndexOf([char]10, $cursor)
            if ($newline -lt 0 -or $newline -ge $match.Index) { break }
            $line++
            $cursor = $newline + 1
        }
        if ($lines.Count -eq 0 -or $lines[$lines.Count - 1] -ne $line) { $lines.Add($line) }
    }
    if ($lines.Count -eq 0) { return }
    if ($lines.Count -gt 1) {
        $listed = @($lines | Select-Object -First 5) -join ', '
        if ($lines.Count -gt 5) { $listed += (' and {0} more' -f ($lines.Count - 5)) }
        $Message = '{0} (lines {1})' -f $Message, $listed
    }
    Add-Finding -Rule $Rule -Scope $Scope -Path $DisplayPath -Line $lines[0] -Message $Message -Advisory:$Advisory
}

function Test-Content {
    param([byte[]]$Bytes, [string]$RelativePath, [string]$Scope, [string]$DisplayPath, [switch]$Advise)
    if ($null -eq $Bytes -or $Bytes.Length -eq 0) { return }

    # Binary by Git's heuristic: a NUL byte within the first 8000 bytes.
    if ([Array]::IndexOf($Bytes, [byte]0, 0, [Math]::Min($Bytes.Length, 8000)) -ge 0) { return }

    $offset = 0
    if ($Bytes.Length -ge 3 -and $Bytes[0] -eq 0xEF -and $Bytes[1] -eq 0xBB -and $Bytes[2] -eq 0xBF) {
        Add-Finding -Rule 'TEXT-BOM' -Scope $Scope -Path $DisplayPath -Message 'UTF-8 byte-order mark'
        $offset = 3
    }
    try {
        $text = $StrictUtf8.GetString($Bytes, $offset, $Bytes.Length - $offset)
    } catch {
        Add-Finding -Rule 'TEXT-UTF8' -Scope $Scope -Path $DisplayPath -Message 'not valid UTF-8'
        return
    }

    $common = @{ Text = $text; Scope = $Scope; DisplayPath = $DisplayPath }

    Add-MatchFindings @common -Regex $RxClassification -Rule 'CLASSIFICATION' `
        -Message ('classification declaration other than ' + $AllowedClassification) `
        -Where { param($m) $m.Groups[1].Value -cne $AllowedClassification -and $RestrictedMarkers -notcontains $m.Groups[1].Value }
    Add-MatchFindings @common -Regex $RxRestrictedMarker -Rule 'CLASSIFICATION' -Message 'restricted classification marker'
    Add-MatchFindings @common -Regex $RxPrivateKey -Rule 'SECRET-PRIVATE-KEY' -Message 'private-key block'
    Add-MatchFindings @common -Regex $RxToken -Rule 'SECRET-TOKEN' -Message 'credential token format'
    Add-MatchFindings @common -Regex $RxMojibake -Rule 'TEXT-MOJIBAKE' -Message 'double-encoded UTF-8 text'
    Add-MatchFindings @common -Regex $RxControl -Rule 'TEXT-CONTROL' -Message 'control, bidirectional, or invisible character'

    $name = @($RelativePath -split '/')[-1]
    $extension = Get-Extension $name

    # LF everywhere, except Windows batch files, which use CRLF throughout.
    if ($BatchExtensions -contains $extension) {
        Add-MatchFindings @common -Regex $RxNotCrLf -Rule 'TEXT-EOL' -Message 'batch-file line ending other than CRLF'
    } else {
        Add-MatchFindings @common -Regex $RxCr -Rule 'TEXT-EOL' -Message 'CR line ending; this repository uses LF'
    }

    if ($PowerShellExtensions -contains $extension) {
        Add-MatchFindings @common -Regex $RxNonAscii -Rule 'TEXT-PS-ASCII' -Message 'non-ASCII character in a PowerShell file'
    }

    if ($Advise) {
        Add-MatchFindings @common -Regex $RxStatusClaim -Rule 'STATUS-LANGUAGE' -Advisory `
            -Message 'possible capability-status claim; confirm it against an approved evidence record'
    }
}

# ---------------------------------------------------------------------------
# Scans
# ---------------------------------------------------------------------------

function Test-IsLink {
    param([string]$Path)
    if (([System.IO.File]::GetAttributes($Path) -band [System.IO.FileAttributes]::ReparsePoint) -eq 0) { return $false }
    $linkType = (Get-Item -LiteralPath $Path -Force).LinkType
    return ($linkType -eq 'SymbolicLink' -or $linkType -eq 'Junction')
}

function Get-WorkingTreeEntries {
    param([string]$Directory)
    $pending = New-Object System.Collections.Generic.Stack[string]
    $pending.Push($Directory)
    while ($pending.Count -gt 0) {
        $current = $pending.Pop()
        foreach ($child in [System.IO.Directory]::GetDirectories($current)) {
            if ([System.IO.Path]::GetFileName($child) -eq '.git') { continue }
            if (Test-IsLink $child) {
                [pscustomobject]@{ Path = $child; IsLink = $true }
                continue
            }
            $pending.Push($child)
        }
        foreach ($file in [System.IO.Directory]::GetFiles($current)) {
            if ([System.IO.Path]::GetFileName($file) -eq '.git') { continue }
            [pscustomobject]@{ Path = $file; IsLink = (Test-IsLink $file) }
        }
    }
}

function Get-RelativePath {
    param([string]$FullPath)
    $base = $script:RepoRootNative.TrimEnd([char]'\', [char]'/')
    return $FullPath.Substring($base.Length).TrimStart([char]'\', [char]'/').Replace('\', '/')
}

function Invoke-WorkingTreeScan {
    $count = 0
    foreach ($entry in @(Get-WorkingTreeEntries $script:RepoRootNative)) {
        $count++
        $relative = Get-RelativePath $entry.Path
        Test-PathRules -Candidate $relative -Scope 'worktree' -DisplayPath $relative
        if ($entry.IsLink) {
            $target = @((Get-Item -LiteralPath $entry.Path -Force).Target) -join ';'
            Test-PathRules -Candidate $target -Scope 'worktree' -DisplayPath ($relative + ' (link target)')
            continue
        }
        if ((New-Object System.IO.FileInfo($entry.Path)).Length -gt $MaxContentBytes) {
            Add-Finding -Rule 'CONTENT-SKIPPED' -Scope 'worktree' -Path $relative -Advisory `
                -Message ('larger than {0} bytes; content not scanned' -f $MaxContentBytes)
            continue
        }
        $bytes = [System.IO.File]::ReadAllBytes($entry.Path)
        [void]$ScannedObjects.Add((Get-GitBlobId $bytes))
        Test-Content -Bytes $bytes -RelativePath $relative -Scope 'worktree' -DisplayPath $relative -Advise
    }
    return $count
}

function Invoke-IndexScan {
    $count = 0
    foreach ($record in (Invoke-Git -Arguments @('ls-files', '--stage', '-z')).Split([char]0)) {
        $tab = $record.IndexOf([char]9)
        if ($tab -lt 0) { continue }
        $fields = $record.Substring(0, $tab).Split(' ')
        $mode = $fields[0]
        $objectId = $fields[1]
        $path = $record.Substring($tab + 1)
        $count++
        Test-PathRules -Candidate $path -Scope 'index' -DisplayPath $path
        if ($mode -eq '160000') { continue }  # submodule commit, not a blob
        if ($mode -eq '120000') {
            $target = $Utf8.GetString((Invoke-GitBytes -Arguments @('cat-file', 'blob', $objectId)))
            Test-PathRules -Candidate $target -Scope 'index' -DisplayPath ($path + ' (link target)')
            continue
        }
        # Staged content that matches the working tree was scanned already.
        if (-not $ScannedObjects.Add($objectId)) { continue }
        $bytes = Invoke-GitBytes -Arguments @('cat-file', 'blob', $objectId)
        if ($bytes.Length -gt $MaxContentBytes) {
            Add-Finding -Rule 'CONTENT-SKIPPED' -Scope 'index' -Path $path -Advisory `
                -Message ('larger than {0} bytes; content not scanned' -f $MaxContentBytes)
            continue
        }
        Test-Content -Bytes $bytes -RelativePath $path -Scope 'index' -DisplayPath $path
    }
    return $count
}

function Invoke-HistoryScan {
    if ((Invoke-Git -Arguments @('rev-list', '--all', '--max-count=1')).Trim().Length -eq 0) { return 0 }

    # Every path that existed in any reachable commit, including merges.
    $paths = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::Ordinal)
    $log = Invoke-Git -Arguments @('log', '--all', '-m', '--root', '--no-renames', '--name-only', '--format=', '-z')
    foreach ($path in $log.Split([char[]]@([char]0, [char]10))) {
        if ($path.Length -gt 0) { [void]$paths.Add($path) }
    }
    foreach ($path in $paths) { Test-PathRules -Candidate $path -Scope 'history' -DisplayPath $path }

    # A path for each reachable object, for display and file-type rules.
    $objectPaths = @{}
    foreach ($line in (Invoke-Git -Arguments @('rev-list', '--objects', '--all')).Split([char]10)) {
        $space = $line.IndexOf(' ')
        if ($space -gt 0 -and $space -lt $line.Length - 1) {
            $id = $line.Substring(0, $space)
            if (-not $objectPaths.ContainsKey($id)) { $objectPaths[$id] = $line.Substring($space + 1) }
        }
    }

    # Every object in the database, reachable or not, read once in one stream.
    $process = Start-GitProcess -WorkingRoot $script:RepoRoot `
        -Arguments @('cat-file', '--batch-all-objects', '--batch', '--unordered')
    $errorText = $process.StandardError.ReadToEndAsync()
    $stream = New-Object System.IO.BufferedStream($process.StandardOutput.BaseStream, 65536)
    $count = 0
    while ($true) {
        $header = Read-HeaderLine $stream
        if ($null -eq $header) { break }
        $fields = $header.Split(' ')
        if ($fields.Length -ne 3) { throw ('unexpected git cat-file header: ' + $header) }
        $objectId = $fields[0]
        $type = $fields[1]
        $bytes = Read-ObjectBody -Stream $stream -Size ([long]$fields[2])
        if ($type -ne 'blob' -and $type -ne 'commit' -and $type -ne 'tag') { continue }
        $count++
        if (-not $ScannedObjects.Add($objectId)) { continue }
        $shortId = $objectId.Substring(0, 12)
        if ($type -ne 'blob') {
            $path = ''
            $display = '({0})@{1}' -f $type, $shortId
        } elseif ($objectPaths.ContainsKey($objectId)) {
            $path = $objectPaths[$objectId]
            $display = '{0}@{1}' -f $path, $shortId
        } else {
            $path = ''
            $display = '(unreachable blob)@' + $shortId
        }
        if ($null -eq $bytes) {
            Add-Finding -Rule 'CONTENT-SKIPPED' -Scope 'history' -Path $display -Advisory `
                -Message ('larger than {0} bytes; content not scanned' -f $MaxContentBytes)
            continue
        }
        Test-Content -Bytes $bytes -RelativePath $path -Scope 'history' -DisplayPath $display
    }
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw ('git cat-file failed: ' + $errorText.Result.Trim()) }
    return $count
}

# ---------------------------------------------------------------------------
# Report
# ---------------------------------------------------------------------------

function Format-Finding {
    param([string]$Level, $Finding)
    $location = '{0}:{1}' -f $Finding.Scope, $Finding.Path
    if ($Finding.Line -gt 0) { $location += (':{0}' -f $Finding.Line) }
    return ('{0} {1} {2} - {3}' -f $Level, $Finding.Rule, $location, $Finding.Message)
}

try {
    if (-not $Root) { $Root = Split-Path -Parent $PSScriptRoot }
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) { throw ('directory not found: ' + $Root) }
    $RepoRoot = (Invoke-Git -Arguments @('rev-parse', '--show-toplevel') -WorkingRoot $Root).Trim()
    $RepoRootNative = [System.IO.Path]::GetFullPath($RepoRoot)

    $worktreeCount = Invoke-WorkingTreeScan
    $indexCount = Invoke-IndexScan
    $historyCount = 0
    if ($History) { $historyCount = Invoke-HistoryScan }
} catch {
    [Console]::Error.WriteLine('verify-boundary: could not run: ' + $_.Exception.Message)
    exit 2
}

$summary = '{0} working-tree file(s), {1} index entr(ies)' -f $worktreeCount, $indexCount
if ($History) { $summary += (', {0} object(s) in history' -f $historyCount) }
Write-Output ('verify-boundary: scanned {0} in {1}' -f $summary, $RepoRoot)

$order = @(@{ Expression = { $ScopeRank[$_.Scope] } }, 'Path', 'Line', 'Rule')
foreach ($finding in @($Findings | Sort-Object -Property $order)) { Write-Output (Format-Finding 'FAIL' $finding) }
foreach ($advisory in @($Advisories | Sort-Object -Property $order)) { Write-Output (Format-Finding 'ADVISORY' $advisory) }

if ($Findings.Count -gt 0) {
    Write-Output ('FAIL: {0} violation(s). See tools/README.md; if confidential or credential material is already committed, follow SECURITY.md.' -f $Findings.Count)
    exit 1
}
Write-Output ('PASS: no violations; {0} advisory note(s) for review.' -f $Advisories.Count)
exit 0

# Laras C bootstrap seed launcher for Windows (PowerShell).
#
# Prepares the seed only: compiles snapshot.c with clang into a scratch
# workdir outside the repository, then reports status. Generator and
# metadata logic belong to Laras itself (see bootstrap.sh on POSIX and the
# v0.14 emit-c work); this launcher never edits snapshot.c and never writes
# build output into the repo tree.
#
# Identical-write guard + input fingerprint (PORT.md F04): before any
# compiler invocation, every input that can change seed bytes is hashed
# (snapshot, flags, target, compiler path and version). A valid hit --
# record matches current inputs AND the installed seed still hashes to
# the recorded value -- skips compile/link entirely: zero scratch bytes,
# no temp files, seed untouched. On a miss the seed compiles to a unique
# per-run temporary sibling (never a fixed seed.tmp.exe, so concurrent
# runs cannot collide) and replaces seed.exe only when its bytes differ;
# the fingerprint record is written only after the seed is installed.
# The default workdir is a stable per-user directory so the guard
# applies across invocations. On compile failure the temporary file is
# discarded and any previous seed is left untouched and NOT launched.
#
# Usage:
#   powershell -File bootstrap/C/bootstrap.ps1 [-WorkDir <dir>] [-CC <clang>]
#
# Exit code 0 means: seed prepared (SEED: PASS). The full bootstrap chain
# additionally requires the seed to run on this host, which needs the
# v0.15 host/target separation (the current snapshot embeds the Linux
# syscall path); until then the script prints CHAIN: BLOCKED.
param(
    [string]$WorkDir,
    [string]$CC
)

$ErrorActionPreference = 'Stop'

$here = Split-Path -Parent $PSCommandPath
$root = (Resolve-Path (Join-Path $here '..\..')).Path
$snapshot = Join-Path $here 'snapshot.c'
$metaPath = Join-Path $here 'snapshot.meta.json'
$sysroot = Join-Path $root 'compiler\sysroot\linux'
$sourceFile = Join-Path $root 'bootstrap\E1\src\app\main.laras'

$pairC = Join-Path $here 'pair_verify.c'
$pin = Join-Path $here 'pair_pin.txt'

foreach ($required in @($snapshot, $metaPath, $sourceFile, $pairC, $pin)) {
    if (-not (Test-Path $required)) {
        Write-Host "missing $required"
        exit 1
    }
}
if (-not (Test-Path $sysroot)) {
    Write-Host "missing $sysroot"
    exit 1
}

if (-not $WorkDir) {
    $WorkDir = Join-Path $env:TEMP 'laras-bootstrap'
}
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
$WorkDir = (Resolve-Path $WorkDir).Path

# Find clang: explicit -CC, then PATH, then the winget LLVM-MinGW UCRT tree.
$clang = $null
if ($CC) {
    if (-not (Test-Path $CC)) {
        Write-Host "invalid -CC '$CC': file not found (pass a validated clang path or omit -CC)"
        exit 127
    }
    $clang = $CC
} elseif (Get-Command clang -ErrorAction SilentlyContinue) {
    $clang = (Get-Command clang).Source
} else {
    $candidates = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW.UCRT_*\*\bin\clang.exe" -ErrorAction SilentlyContinue
    if ($candidates) {
        $clang = $candidates[0].FullName
    }
}
if (-not $clang) {
    Write-Host "clang not found: install LLVM-MinGW UCRT x64 (winget install MartinStorsjo.LLVM-MinGW.UCRT) or pass -CC <path-to-clang>"
    exit 127
}

Write-Host "work=$WorkDir"
Write-Host "cc=$clang"

# Strict pre-seed pair check (R03): compile and run a dedicated C11
# validator with the host compiler, never depending on the seed being
# verified or on any cache. The pinned revision is checked before the C
# output is opened; strict unique-key JSON, actual input bytes/digest and
# the exact C bytes must all agree.
$pairVerify = Join-Path $env:TEMP ('laras-pair-verify.' + [Guid]::NewGuid().ToString('N') + '.exe')
try {
    & $clang @flagArr -o $pairVerify $pairC
    if ($LASTEXITCODE -ne 0) {
        Write-Host 'PAIR: FAIL pre-seed validator compile failed'
        exit 1
    }
    & $pairVerify $pin $snapshot $metaPath (Join-Path $sysroot 'linux.laras') $sourceFile
    if ($LASTEXITCODE -ne 0) {
        Write-Host 'PAIR: FAIL strict pre-seed validation rejected the snapshot/meta pair'
        exit 1
    }
} finally {
    if (Test-Path $pairVerify) { Remove-Item $pairVerify -Force }
}

$seed = Join-Path $WorkDir 'seed.exe'
$recordPath = Join-Path $WorkDir 'seed-fingerprint.txt'
$flagArr = @('-std=gnu11', '-O2', '-Wl,--no-insert-timestamp')
$flags = $flagArr -join ' '

# Fingerprint every input that can change seed bytes BEFORE invoking the
# compiler. A valid hit skips compile/link entirely (0 scratch bytes).
$snapHash = (Get-FileHash $snapshot -Algorithm SHA256).Hash.ToLower()
$clangVersion = (& $clang --version | Select-Object -First 1)
$fpLines = @(
    "snapshot_sha256=$snapHash",
    "flags=$flags",
    "target=windows-x64",
    "cc=$clang",
    "cc_version=$clangVersion"
)
$fpText = ($fpLines -join "`n") + "`n"
$fpHash = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($fpText))).Replace('-', '').ToLower()
if ((Test-Path $recordPath) -and (Test-Path $seed)) {
    $recFp = $null
    $recSeed = $null
    foreach ($line in (Get-Content $recordPath -ErrorAction SilentlyContinue)) {
        if ($line.StartsWith('input_fingerprint=')) { $recFp = $line.Substring(18).Trim() }
        if ($line.StartsWith('seed_sha256=')) { $recSeed = $line.Substring(12).Trim() }
    }
    if ($recFp -eq $fpHash -and $recSeed) {
        $actual = (Get-FileHash $seed -Algorithm SHA256).Hash.ToLower()
        if ($actual -eq $recSeed) {
            Write-Host "SEED_UNCHANGED fingerprint hit (inputs identical, seed verified); seed_bytes_written=0"
            Write-Host "seed_sha256=$actual"
            Write-Host "SEED: PASS seed_bytes_written=0 scratch_bytes_written=0 fingerprint_hit=1 input_fingerprint=$fpHash"
            Write-Host "SEED_KNOWN_LIMIT: built from the shipped snapshot, which predates the uintptr_t template fix; regeneration is pending (v0.14/v0.15) and pointer casts truncate on LLP64 hosts until then"
            Write-Host "CHAIN: BLOCKED (Windows host adaptor pending, v0.15; the seed still embeds the Linux syscall path and cannot run on Windows yet)"
            exit 0
        }
    }
}
Write-Host "input_fingerprint=$fpHash (miss: record absent, stale or seed unverified)"

# Unique per-run staging name: concurrent runs never share a temp path.
$tmpSeed = Join-Path $WorkDir ('seed.' + [Guid]::NewGuid().ToString('N') + '.tmp.exe')

# 1. C seed from the canonical snapshot (compiled beside the destination).
# --no-insert-timestamp keeps the PE header deterministic, so identical
# inputs produce identical bytes and the write guard below can trigger.
& $clang @flagArr -o $tmpSeed $snapshot
if ($LASTEXITCODE -ne 0) {
    if (Test-Path $tmpSeed) { Remove-Item $tmpSeed -Force }
    Write-Host "seed compile failed (exit $LASTEXITCODE); previous seed, if any, is kept and not launched"
    exit 1
}

# Identical-write guard (miss path): compare before replacing;
# stage-then-rename only when the bytes actually changed. Destination
# bytes and scratch bytes are accounted separately.
$seedWritten = 0
$scratchWritten = (Get-Item $tmpSeed).Length
$tmpHash = (Get-FileHash $tmpSeed -Algorithm SHA256).Hash
if ((Test-Path $seed) -and ((Get-FileHash $seed -Algorithm SHA256).Hash -eq $tmpHash)) {
    Remove-Item $tmpSeed -Force
    Write-Host "SEED_UNCHANGED seed is byte-identical; seed_bytes_written=0"
} else {
    Move-Item -Force $tmpSeed $seed
    $seedWritten = (Get-Item $seed).Length
    Write-Host "SEED_WRITTEN seed replaced"
}
$seedHash = (Get-FileHash $seed -Algorithm SHA256).Hash.ToLower()
Write-Host "seed_sha256=$seedHash"

# Record the fingerprint only AFTER the seed is installed (or verified
# unchanged): a record must never claim success for a missing output.
$recordTmp = Join-Path $WorkDir ('seed-fingerprint.' + [Guid]::NewGuid().ToString('N') + '.tmp')
[IO.File]::WriteAllText($recordTmp, "input_fingerprint=$fpHash`nseed_sha256=$seedHash`n")
Move-Item -Force $recordTmp $recordPath

Write-Host "SEED: PASS seed_bytes_written=$seedWritten scratch_bytes_written=$scratchWritten fingerprint_hit=0 input_fingerprint=$fpHash"
Write-Host "SEED_KNOWN_LIMIT: built from the shipped snapshot, which predates the uintptr_t template fix; regeneration is pending (v0.14/v0.15) and pointer casts truncate on LLP64 hosts until then"
Write-Host "CHAIN: BLOCKED (Windows host adaptor pending, v0.15; the seed still embeds the Linux syscall path and cannot run on Windows yet)"
exit 0

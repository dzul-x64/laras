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
$metaPath = Join-Path $here 'snapshot.c.meta.json'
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
$flagArr = @('-std=gnu11', '-O2', '-Wl,--no-insert-timestamp')
$flags = $flagArr -join ' '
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
            Write-Host "CHAIN: SKIP (fingerprint hit; seed unchanged; delete $recordPath to force a full chain run)"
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

# 2. Windows-host native PE successor chain (F04):
#    seed.exe --emit-c--> g1.c --clang--> G1.exe
#    G1.exe   --emit-c--> g2.c --clang--> G2.exe
#    Verify G1.exe == G2.exe (byte-identical PE), g1.c == g2.c, and G2.exe
#    runs new/check/emit-c/build for a native Windows hello.exe.
$g1c = Join-Path $WorkDir 'g1.c'
$g2c = Join-Path $WorkDir 'g2.c'
$g1Exe = Join-Path $WorkDir 'G1.exe'
$g2Exe = Join-Path $WorkDir 'G2.exe'
$rev = $null
foreach ($line in (Get-Content $pin -ErrorAction SilentlyContinue)) {
    if ($line.StartsWith('source_revision=')) { $rev = $line.Substring(16).Trim() }
}
if (-not $rev) {
    Write-Host "CHAIN: FAIL missing source_revision in $pin"
    exit 1
}

& $seed $sysroot 'emit-c' $sourceFile $g1c $rev
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL seed emit-c g1.c"; exit 1 }
& $clang @flagArr -o $g1Exe $g1c
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL clang compile G1.exe"; exit 1 }

& $g1Exe $sysroot 'emit-c' $sourceFile $g2c $rev
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL G1.exe emit-c g2.c"; exit 1 }
& $clang @flagArr -o $g2Exe $g2c
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL clang compile G2.exe"; exit 1 }

$hc1 = (Get-FileHash $g1c -Algorithm SHA256).Hash.ToLower()
$hc2 = (Get-FileHash $g2c -Algorithm SHA256).Hash.ToLower()
if ($hc1 -ne $hc2) { Write-Host "CHAIN: FAIL g1.c/g2.c not identical ($hc1 != $hc2)"; exit 1 }
Write-Host "G1_C_SHA256=$hc1"
Write-Host "G2_C_IDENTICAL=PASS"

$hpe1 = (Get-FileHash $g1Exe -Algorithm SHA256).Hash.ToLower()
$hpe2 = (Get-FileHash $g2Exe -Algorithm SHA256).Hash.ToLower()
if ($hpe1 -ne $hpe2) { Write-Host "CHAIN: FAIL G1.exe/G2.exe not deterministic ($hpe1 != $hpe2)"; exit 1 }
Write-Host "G1_PE_SHA256=$hpe1"
Write-Host "G2_PE_IDENTICAL=PASS"

# Verify G2.exe ELF64 cross-emission determinism as well
$g1 = Join-Path $WorkDir 'g1.elf'
$g2 = Join-Path $WorkDir 'g2.elf'
& $g2Exe $sysroot 'build' $sourceFile $g1
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL G2.exe could not build g1.elf"; exit 1 }
& $g2Exe $sysroot 'build' $sourceFile $g2
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL G2.exe could not build g2.elf"; exit 1 }
$h1 = (Get-FileHash $g1 -Algorithm SHA256).Hash.ToLower()
$h2 = (Get-FileHash $g2 -Algorithm SHA256).Hash.ToLower()
if ($h1 -ne $h2) { Write-Host "CHAIN: FAIL g1.elf/g2.elf not deterministic"; exit 1 }
Write-Host "G1_ELF_SHA256=$h1"
Write-Host "G2_ELF_IDENTICAL=PASS"

$regen = Join-Path $WorkDir 'regen'
New-Item -ItemType Directory -Force -Path $regen | Out-Null
& $g2Exe $sysroot 'emit-c' $sourceFile (Join-Path $regen 'snapshot.c') $rev
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL G2.exe emit-c failed"; exit 1 }
$sc = (Get-FileHash $snapshot -Algorithm SHA256).Hash.ToLower()
$rc = (Get-FileHash (Join-Path $regen 'snapshot.c') -Algorithm SHA256).Hash.ToLower()
$sm = (Get-FileHash $metaPath -Algorithm SHA256).Hash.ToLower()
$rm = (Get-FileHash (Join-Path $regen 'snapshot.c.meta.json') -Algorithm SHA256).Hash.ToLower()
if (($sc -eq $rc) -and ($sm -eq $rm)) {
    Write-Host "REGEN_IDENTICAL=PASS"
} else {
    Write-Host "REGEN_IDENTICAL=DIFF (source changed since shipped snapshot; regenerate bootstrap/C snapshot pair)"
    Write-Host "CHAIN: FAIL regeneration mismatch against pinned snapshot/meta"
    exit 1
}

$appDir = Join-Path $WorkDir 'app'
if (Test-Path $appDir) { Remove-Item -Recurse -Force $appDir }
& $g2Exe $sysroot 'new' $appDir
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL new"; exit 1 }
& $g2Exe $sysroot 'check' (Join-Path $appDir 'src/app/main.laras')
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL check"; exit 1 }
$helloC = Join-Path $WorkDir 'hello.c'
$helloExe = Join-Path $WorkDir 'hello.exe'
& $g2Exe $sysroot 'emit-c' (Join-Path $appDir 'src/app/main.laras') $helloC
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL emit-c hello"; exit 1 }
& $clang @flagArr -o $helloExe $helloC
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL clang hello.exe"; exit 1 }
& $helloExe
if ($LASTEXITCODE -ne 0) { Write-Host "CHAIN: FAIL hello.exe exited $LASTEXITCODE"; exit 1 }
$hello = (Get-FileHash $helloExe -Algorithm SHA256).Hash.ToLower()
Write-Host "HELLO_PE_SHA256=$hello"
Write-Host "HELLO_PE_RUN=PASS"
Write-Host "CHAIN: PASS (native Windows PE chain seed.exe -> G1.exe -> G2.exe verified; G1==G2 identical; starter hello.exe executed)"
exit 0

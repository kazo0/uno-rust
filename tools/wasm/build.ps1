#!/usr/bin/env pwsh
# Phase 10 browser build (ADR 0002 path A: Rust-owned Emscripten module linked by .NET's pinned emcc).
#
#   -Mode Pins   Resolve and validate the pinned SDK, workload set and Emscripten pack. Read-only:
#                it writes only its own evidence under target/wasm/pins. 10-07 consumes it as is.
#   -Mode Adapter  Verify the Skia archive (and reject a mutated copy), link the standalone
#                adapter_smoke binary for Node, check the link and EH evidence and run it once.
#   -Mode Release / Diagnostic  Link the catalog for the browser and stage a fresh, allow-listed
#                package (target/wasm/release or target/wasm/diagnostic) with manifest and notices.
#   -Mode Touch  The Release package with the page "Touch" for a check with a finger (13-10), in
#                target/wasm/touch. tools/wasm/serve-lan.mjs gives it to a phone.
#   -Mode Digest  Print the source digest (HEAD plus working edits) a package manifest records.
#
# -TimeoutSec is one deadline for the whole script: every external process gets the time that is left,
# and its exit code is checked before logging.
param(
    [Parameter(Mandatory)][ValidateSet('Pins', 'Adapter', 'Release', 'Diagnostic', 'Touch', 'Digest')][string]$Mode,
    [ValidateRange(1, 7200)][int]$TimeoutSec = 1200
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$WasmOut = Join-Path $Repo 'target/wasm'
# So this script's own tree kill fires before a caller's limit on the script does. check-dotnet.ps1
# defines the same two names for the functions it loads from here.
$Deadline = (Get-Date).AddSeconds($TimeoutSec)
function Get-Remaining { [math]::Max(1, [int](($Deadline - (Get-Date)).TotalSeconds)) }

# The pins (10-VALIDATION "Build and runner contract" item 1; TOOLCHAIN.md).
$Pin = [ordered]@{
    Sdk             = '11.0.101'
    WorkloadSet     = '11.0.100'
    ManifestVersion = '11.0.100'
    PackVersion     = '11.0.0'
    Revision        = '6ea9c28c38cdd40c1032fa04400c9d16230ee180'
    Nightly         = 'nightly-2026-11-07'
    Target          = 'wasm32-unknown-emscripten'
}

function Write-Log { process { Write-Host $_ } }

# Runs one process with a wall-clock limit; kills the whole tree on timeout. Returns stdout lines.
function Invoke-Bounded {
    param([string]$File, [string[]]$Arguments, [int]$Seconds = (Get-Remaining), [string]$WorkDir = $Repo,
          [hashtable]$Environment = @{}, [string]$LogPath)
    $psi = [Diagnostics.ProcessStartInfo]::new($File)
    foreach ($a in $Arguments) { $psi.ArgumentList.Add($a) }
    $psi.WorkingDirectory = $WorkDir
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    foreach ($k in $Environment.Keys) { $psi.Environment[$k] = [string]$Environment[$k] }
    $p = [Diagnostics.Process]::Start($psi)
    $out = $p.StandardOutput.ReadToEndAsync()
    $err = $p.StandardError.ReadToEndAsync()
    if (-not $p.WaitForExit($Seconds * 1000)) {
        $p.Kill($true)
        throw "TIMEOUT after ${Seconds}s: $File $($Arguments -join ' ')"
    }
    $p.WaitForExit()
    $code = $p.ExitCode
    if ($LogPath) {
        "== $File $($Arguments -join ' ') (exit $code)" | Add-Content -LiteralPath $LogPath
        $out.Result | Add-Content -LiteralPath $LogPath
        $err.Result | Add-Content -LiteralPath $LogPath
    }
    [pscustomobject]@{ ExitCode = $code; Stdout = $out.Result; Stderr = $err.Result }
}

function Invoke-Checked {
    param([string]$File, [string[]]$Arguments, [string]$LogPath, [hashtable]$Environment = @{})
    $r = Invoke-Bounded -File $File -Arguments $Arguments -LogPath $LogPath -Environment $Environment
    if ($r.ExitCode -ne 0) { throw "FAILED (exit $($r.ExitCode)): $File $($Arguments -join ' ')`n$($r.Stderr)" }
    $r.Stdout
}

# ---------------------------------------------------------------------------------------------
# Pins
# ---------------------------------------------------------------------------------------------

# Collects the facts the pins are checked against. Nothing here writes outside target/wasm/pins.
function Get-PinMetadata {
    $dotnet = (Get-Command dotnet -CommandType Application | Select-Object -First 1).Source
    $dotnetRoot = Split-Path -Parent ([IO.Path]::GetFullPath((Get-Item $dotnet).ResolvedTarget ?? $dotnet))
    $sdk = (Invoke-Checked $dotnet @('--version')).Trim()
    $workload = (Invoke-Checked $dotnet @('workload', '--version')).Trim()
    $info = Invoke-Checked $dotnet @('--info')
    $rid = ([regex]::Match($info, '(?m)^\s*RID:\s*(\S+)')).Groups[1].Value
    if (-not $rid) { throw 'PINS: dotnet --info reported no RID' }
    $band = ($sdk -replace '^(\d+\.\d+\.\d)\d\d.*$', '${1}00')

    $manifests = Join-Path $dotnetRoot "sdk-manifests/$band"
    $setFile = Get-ChildItem -LiteralPath (Join-Path $manifests "workloadsets/$workload") -Filter '*.json' |
        Select-Object -First 1
    if (-not $setFile) { throw "PINS: no workload set $workload under $manifests" }
    $set = Get-Content -LiteralPath $setFile.FullName -Raw | ConvertFrom-Json -AsHashtable
    $entry = $set['Microsoft.NET.Workload.Emscripten.Current']
    if (-not $entry) { throw "PINS: workload set $workload has no Emscripten.Current entry" }
    $manifestVersion = ($entry -split '/')[0]
    $manifestPath = Join-Path $manifests "microsoft.net.workload.emscripten.current/$manifestVersion/WorkloadManifest.json"
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json -AsHashtable

    $packs = [ordered]@{}
    foreach ($kind in 'Sdk', 'Python', 'Node', 'Cache') {
        $def = $manifest.packs["Microsoft.NET.Runtime.Emscripten.$kind.net11"]
        $alias = if ($def -and $def['alias-to']) { $def['alias-to'][$rid] } else { $null }
        $packs[$kind] = if ($alias) {
            [ordered]@{ Id = $alias; Version = $def.version
                        Dir = [IO.Path]::GetFullPath((Join-Path $dotnetRoot "packs/$alias/$($def.version)")) }
        } else { $null }
    }
    $sdkPack = $packs.Sdk
    $revFile = if ($sdkPack) { Join-Path $sdkPack.Dir 'tools/emscripten/emscripten-revision.txt' } else { $null }
    $revision = if ($revFile -and (Test-Path -LiteralPath $revFile)) { (Get-Content -LiteralPath $revFile -Raw).Trim() } else { $null }

    [ordered]@{
        Sdk = $sdk; WorkloadSet = $workload; Rid = $rid; FeatureBand = $band
        DotnetRoot = $dotnetRoot; WorkloadSetFile = $setFile.FullName
        ManifestVersion = $manifestVersion; ManifestPath = $manifestPath
        PackId = $sdkPack.Id; PackVersion = $sdkPack.Version; PackDir = $sdkPack.Dir
        Revision = $revision; Packs = $packs
    }
}

# Returns the list of violated pins (empty = accepted). Reason codes are stable for negative controls.
function Test-PinMetadata($Meta) {
    $bad = [Collections.Generic.List[string]]::new()
    if ($Meta.Sdk -ne $Pin.Sdk) { $bad.Add("SDK_VERSION_MISMATCH: $($Meta.Sdk) != $($Pin.Sdk)") }
    if ($Meta.WorkloadSet -ne $Pin.WorkloadSet) { $bad.Add("WORKLOAD_SET_MISMATCH: $($Meta.WorkloadSet) != $($Pin.WorkloadSet)") }
    if ($Meta.ManifestVersion -ne $Pin.ManifestVersion) { $bad.Add("MANIFEST_VERSION_MISMATCH: $($Meta.ManifestVersion) != $($Pin.ManifestVersion)") }
    $expectedId = "Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.$($Meta.Rid)"
    if ($Meta.PackId -ne $expectedId) { $bad.Add("PACK_ID_MISMATCH: $($Meta.PackId) != $expectedId") }
    # Exact match: 11.0.1 carries the same revision file and must still be rejected.
    if ($Meta.PackVersion -cne $Pin.PackVersion) { $bad.Add("PACK_VERSION_MISMATCH: $($Meta.PackVersion) != $($Pin.PackVersion)") }
    if (-not $Meta.PackDir -or -not (Test-Path -LiteralPath $Meta.PackDir)) { $bad.Add("PACK_MISSING: $($Meta.PackDir)") }
    elseif ((Split-Path -Leaf $Meta.PackDir) -cne $Pin.PackVersion) { $bad.Add("PACK_VERSION_MISMATCH: directory $($Meta.PackDir)") }
    if ($Meta.Revision -ne $Pin.Revision) { $bad.Add("REVISION_MISMATCH: $($Meta.Revision) != $($Pin.Revision)") }
    , $bad
}

# The canonical tools under the verified pack (the driver rustc's linker launcher calls).
function Get-PinTools($Meta) {
    $exe = if ($IsWindows) { '.exe' } else { '' }
    $tools = Join-Path $Meta.PackDir 'tools'
    $python = if ($Meta.Packs.Python) { Join-Path $Meta.Packs.Python.Dir "tools/python$exe" }
              else { (Get-Command python3 -CommandType Application | Select-Object -First 1).Source }
    $node = if ($Meta.Packs.Node) { Join-Path $Meta.Packs.Node.Dir "tools/bin/node$exe" }
            else { (Get-Command node -CommandType Application | Select-Object -First 1).Source }
    [ordered]@{
        Driver   = Join-Path $tools 'emscripten/em++.py'
        Emcc     = Join-Path $tools 'emscripten/emcc.py'
        Python   = $python
        Node     = $node
        LlvmRoot = Join-Path $tools 'bin'
        Binaryen = $tools
        Objdump  = Join-Path $tools "bin/llvm-objdump$exe"
        Nm       = Join-Path $tools "bin/llvm-nm$exe"
        PackCache = Join-Path $Meta.Packs.Cache.Dir 'tools/emscripten/cache'
    }
}

function Invoke-Pins {
    $dir = Join-Path $WasmOut 'pins'
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $log = Join-Path $dir 'pins.log'
    "== Pins $(Get-Date -Format o) ==" | Set-Content -LiteralPath $log

    $meta = Get-PinMetadata

    # Negative control first: the same resolved metadata with only the pack patch version changed
    # (11.0.1, whose revision file is identical) must fail on the pack version and nothing else.
    # Its pack directory is synthetic, recreated under target/wasm/pins/control every run: clean runners have no 11.0.1 pack,
    # and pointing at the installed tree made the control fail there with PACK_MISSING (10-VERIFICATION gap 2).
    $controlDir = Join-Path $dir "control/$($meta.PackId)/11.0.1"
    $controlRoot = Join-Path $dir 'control'
    if (Test-Path -LiteralPath $controlRoot) { Remove-Item -LiteralPath $controlRoot -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $controlDir | Out-Null
    $drift = [ordered]@{}
    foreach ($k in $meta.Keys) { $drift[$k] = $meta[$k] }
    $drift.PackVersion = '11.0.1'
    $drift.PackDir = [IO.Path]::GetFullPath($controlDir)
    $driftBad = Test-PinMetadata $drift
    $driftOk = $driftBad.Count -gt 0 -and @($driftBad | Where-Object { $_ -notlike 'PACK_VERSION_MISMATCH:*' }).Count -eq 0
    "PINS_CONTROL pack=11.0.1 rejected=$($driftBad.Count -gt 0) reasons=[$($driftBad -join '; ')]" | Tee-Object -FilePath $log -Append | Write-Log
    if (-not $driftOk) { throw 'PINS_CONTROL_FAILED: pack 11.0.1 was not rejected for PACK_VERSION_MISMATCH alone' }

    $bad = Test-PinMetadata $meta
    if ($bad.Count -gt 0) {
        $bad | ForEach-Object { "PINS_REJECTED $_" } | Tee-Object -FilePath $log -Append | Write-Log
        throw "PINS_REJECTED: $($bad -join '; ')"
    }
    $tools = Get-PinTools $meta
    foreach ($k in 'Driver', 'Emcc', 'Python', 'Node', 'Objdump', 'Nm', 'PackCache') {
        if (-not (Test-Path -LiteralPath $tools[$k])) { throw "PINS_TOOL_MISSING: $k = $($tools[$k])" }
    }
    $result = [ordered]@{
        schema = 1
        sdk = $meta.Sdk; workload_set = $meta.WorkloadSet; rid = $meta.Rid
        dotnet_root = $meta.DotnetRoot; workload_set_file = $meta.WorkloadSetFile
        manifest_version = $meta.ManifestVersion; manifest = $meta.ManifestPath
        pack = [ordered]@{ id = $meta.PackId; version = $meta.PackVersion; dir = $meta.PackDir; revision = $meta.Revision }
        packs = $meta.Packs
        tools = $tools
        nightly = $Pin.Nightly; target = $Pin.Target
        rustflags = '-Cpanic=abort'
        build_std = 'std,panic_abort'
        control = [ordered]@{ pack = '11.0.1'; reasons = @($driftBad) }
    }
    $json = $result | ConvertTo-Json -Depth 6
    $json | Set-Content -LiteralPath (Join-Path $dir 'pins.json')
    "PINS_OK sdk=$($meta.Sdk) workload=$($meta.WorkloadSet) pack=$($meta.PackId)/$($meta.PackVersion) revision=$($meta.Revision)" |
        Tee-Object -FilePath $log -Append | Write-Log
    $result
}

# ---------------------------------------------------------------------------------------------
# The one Skia archive (T-10-01): signature before extraction, digest on every use.
# ---------------------------------------------------------------------------------------------

$Skia = [ordered]@{
    Id      = 'skiasharp.nativeassets.webassembly'
    Version = '4.159.0'
    Entry   = 'buildTransitive/netstandard1.0/libSkiaSharp.a/6.0.2/st,simd/libSkiaSharp.a'
    Sha256  = 'f2d3ca6c9b60e2646c159ee67ab2838d2671ab3fc0719e8455c0b0f81a56e124'
}

# $null when $Path is the pinned archive, else the stable rejection reason.
function Test-SkiaArchive([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return "ARCHIVE_MISSING: $Path" }
    $hash = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($hash -ne $Skia.Sha256) { return "ARCHIVE_DIGEST_MISMATCH: $hash != $($Skia.Sha256)" }
    $null
}

function Get-SkiaArchive([string]$LogPath) {
    $cache = Join-Path $Repo '.cache/nuget'
    New-Item -ItemType Directory -Force -Path $cache | Out-Null
    $name = "$($Skia.Id).$($Skia.Version).nupkg"
    $nupkg = Join-Path $cache $name
    if (-not (Test-Path -LiteralPath $nupkg)) {
        $partial = "$nupkg.partial"
        Invoke-WebRequest -Uri "https://api.nuget.org/v3-flatcontainer/$($Skia.Id)/$($Skia.Version)/$name" `
            -OutFile $partial -TimeoutSec (Get-Remaining)
        Move-Item -LiteralPath $partial -Destination $nupkg -Force
    }
    $dotnet = (Get-Command dotnet -CommandType Application | Select-Object -First 1).Source
    $verify = Invoke-Bounded -File $dotnet -Arguments @('nuget', 'verify', '--all', $nupkg) -LogPath $LogPath
    if ($verify.ExitCode -ne 0) { throw "NUPKG_SIGNATURE_REJECTED: $nupkg (exit $($verify.ExitCode))" }
    $archive = [IO.Path]::GetFullPath((Join-Path $cache "skia-wasm-$($Skia.Version)/$($Skia.Entry)"))
    if (-not (Test-Path -LiteralPath $archive)) {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($nupkg)
        try {
            $entry = $zip.Entries | Where-Object { [Uri]::UnescapeDataString($_.FullName) -eq $Skia.Entry } |
                Select-Object -First 1
            if (-not $entry) { throw "ARCHIVE_MISSING: $($Skia.Entry) not in $name" }
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $archive) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $archive, $true)
        } finally { $zip.Dispose() }
    }
    $bad = Test-SkiaArchive $archive
    if ($bad) { throw $bad }
    "SKIA_ARCHIVE_OK $archive sha256=$($Skia.Sha256)" | Add-Content -LiteralPath $LogPath
    $archive
}

# Negative control, in isolation and before the real link: a copy of the verified archive with
# one byte flipped must be rejected by the digest check (not by a later link failure).
function Test-MutatedArchiveControl([string]$Archive, [string]$Dir, [string]$LogPath) {
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $copy = Join-Path $Dir 'libSkiaSharp.a'
    Copy-Item -LiteralPath $Archive -Destination $copy -Force
    $stream = [IO.File]::Open($copy, 'Open', 'ReadWrite')
    try {
        $stream.Position = [long]($stream.Length / 2)
        $b = $stream.ReadByte()
        $stream.Position = [long]($stream.Length / 2)
        $stream.WriteByte(($b -bxor 0xFF))
    } finally { $stream.Dispose() }
    $reason = Test-SkiaArchive $copy
    Remove-Item -LiteralPath $copy -Force
    "ARCHIVE_CONTROL mutated-copy reason=[$reason]" | Tee-Object -FilePath $LogPath -Append | Write-Log
    if ($reason -notlike 'ARCHIVE_DIGEST_MISMATCH:*') { throw "ARCHIVE_CONTROL_FAILED: mutated archive was not rejected ($reason)" }
}

# ---------------------------------------------------------------------------------------------
# Linker launcher, writable cache and flags
# ---------------------------------------------------------------------------------------------

# Final-link flags for the Rust host (10-VALIDATION item 2). Never used for the Mono staticlib.
$HostLinkFlags = @(
    '-fwasm-exceptions', '-sWASM_LEGACY_EXCEPTIONS=0',
    '-sALLOW_MEMORY_GROWTH=1', '-sSTACK_SIZE=5MB',
    '-sSUPPORT_LONGJMP=wasm', '-sMAX_WEBGL_VERSION=2'
)
# The frozen browser export contract v1 (crates/uno-host-wasm `browser` module).
$BrowserExports = @(
    '_main', '_uno_host_abi_version', '_uno_frame', '_uno_drain', '_uno_signals', '_uno_visibility',
    '_uno_resize', '_uno_pixels_ptr', '_uno_pixels_len', '_uno_frame_width', '_uno_frame_height',
    '_uno_teardown'
)
# 15-06: what is due next, without running it, and a start after an end (apps/catalog/src/browser.rs).
$BrowserExports += @('_uno_next', '_uno_start')
# 10-02 presentation exports (surface.js): backend selection, loss/restore, capture and GL facts.
$BrowserExports += @(
    '_uno_surface_set_backend', '_uno_surface_backend', '_uno_surface_generation', '_uno_surface_lost',
    '_uno_surface_restored', '_uno_surface_capture', '_uno_surface_gl_info'
)
# 10-04 DOM input (input.js): validated pointer/wheel/key/window packets, capture and cursor.
$BrowserExports += @(
    '_uno_input_pointer', '_uno_input_key', '_uno_input_window', '_uno_input_take_capture', '_uno_input_cursor',
    '_uno_input_stat', '_uno_input_text_buffer', '_uno_input_text', '_uno_clipboard_command', '_uno_clipboard_result_ptr',
    '_uno_clipboard_result_len', '_uno_clipboard_clear', '_uno_ime_state'
)
# Diagnostic packages only: the catalog's pump probe (apps/catalog/src/main.rs `probe`, 10-03)
# and the test scene state and root identity (tools/wasm/scenarios/surface.mjs, 10-02).
$DiagnosticExports = @('_uno_diagnostic_build', '_uno_probe_post', '_uno_probe_timer', '_uno_probe_stop', '_uno_probe_take',
    '_uno_diag_root', '_uno_diag_set_state', '_uno_diag_state', '_uno_diag_clicks', '_uno_diag_focus', '_uno_diag_scroll',
    '_uno_diag_text_len', '_uno_diag_text_hash', '_uno_diag_selection',
    '_uno_diag_metrics', '_uno_diag_metrics_ptr',
    # 10-05 live shell identities (apps/catalog/src/browser.rs `shell_probe`).
    '_uno_shell_point', '_uno_shell_page', '_uno_shell_selected', '_uno_shell_settings', '_uno_shell_focus', '_uno_shell_text_len',
    # 10-05-2 deterministic golden cases (apps/catalog/src/browser.rs `cases`).
    '_uno_case_status', '_uno_case_backend', '_uno_case_width', '_uno_case_height', '_uno_case_ptr', '_uno_case_len',
    # 12.1-05 time of one frame of an animated image (apps/catalog/src/browser.rs `animation`).
    '_uno_diag_animation_buffer', '_uno_diag_animation_open', '_uno_diag_animation_step',
    # 14-02 the XAML parts of the platform (apps/catalog/src/browser.rs).
    '_uno_diag_platform', '_uno_diag_nesting')

# A job-local writable copy of the pack's Emscripten cache (SDK files stay untouched).
function Get-EmCache($Tools) {
    $dir = Join-Path $WasmOut "emcache-$($Pin.Revision.Substring(0, 12))"
    $stamp = Join-Path $dir '.uno-cache-source'
    if (-not (Test-Path -LiteralPath $stamp)) {
        if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        Copy-Item -Path (Join-Path $Tools.PackCache '*') -Destination $dir -Recurse -Force
        $Tools.PackCache | Set-Content -LiteralPath $stamp
    }
    $dir
}

# Writes the linker launcher rustc calls: a Python script run by the pack's Python (handles
# spaces and response files on every OS) plus a .cmd/.sh shim. It records the exact argv,
# expanded response files and the extra flags, then runs the pinned em++.py with those flags.
function New-Launcher($Tools, [string]$Dir, [string[]]$ExtraArgs, [string]$EmCache) {
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $config = [ordered]@{
        driver = $Tools.Driver
        extra  = $ExtraArgs
        log    = (Join-Path $Dir 'link-args.jsonl')
        env    = [ordered]@{
            DOTNET_EMSCRIPTEN_LLVM_ROOT     = $Tools.LlvmRoot
            DOTNET_EMSCRIPTEN_BINARYEN_ROOT = $Tools.Binaryen
            DOTNET_EMSCRIPTEN_NODE_JS       = $Tools.Node
            EM_CACHE                        = $EmCache
        }
    }
    $configPath = Join-Path $Dir 'launcher.json'
    $config | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $configPath
    if (Test-Path -LiteralPath $config.log) { Remove-Item -LiteralPath $config.log -Force }
    $py = @"
import json, os, subprocess, sys
CONFIG = $(ConvertTo-Json $configPath)
with open(CONFIG, encoding='utf-8') as f:
    cfg = json.load(f)
args = sys.argv[1:]
expanded = []
for a in args:
    if a.startswith('@') and os.path.isfile(a[1:]):
        with open(a[1:], encoding='utf-8', errors='replace') as rsp:
            expanded.extend(rsp.read().splitlines())
    else:
        expanded.append(a)
with open(cfg['log'], 'a', encoding='utf-8') as f:
    f.write(json.dumps({'argv': args, 'expanded': expanded, 'extra': cfg['extra'], 'driver': cfg['driver'], 'python': sys.executable}) + '\n')
env = dict(os.environ)
env.update(cfg['env'])
sys.exit(subprocess.call([sys.executable, cfg['driver'], *args, *cfg['extra']], env=env))
"@
    $pyPath = Join-Path $Dir 'em-link.py'
    Set-Content -LiteralPath $pyPath -Value $py -Encoding utf8NoBOM
    if ($IsWindows) {
        $shim = Join-Path $Dir 'em-link.cmd'
        Set-Content -LiteralPath $shim -Encoding ascii -Value @(
            '@echo off', "`"$($Tools.Python)`" `"$pyPath`" %*", 'exit /b %ERRORLEVEL%')
    } else {
        $shim = Join-Path $Dir 'em-link.sh'
        Set-Content -LiteralPath $shim -Encoding utf8NoBOM -Value @(
            '#!/bin/sh', "exec '$($Tools.Python)' '$pyPath' `"`$@`"")
        & chmod +x $shim
    }
    $shim
}

# ---------------------------------------------------------------------------------------------
# Instruction scanner (SPIKE-02's corrected form) and module checks
# ---------------------------------------------------------------------------------------------

$ScanPattern = [regex]::new(
    '(?m)^\s*[0-9a-f]+:\s+(?:[0-9a-f]{2}\s+)+\s*(try_table|throw_ref|catch_all|catch|delegate|rethrow|throw|try|call)\b',
    'Compiled')

# Disassembles each file to a temporary text file and counts mnemonics in 32 MiB chunks.
function Get-InstructionCounts([string]$Objdump, [string[]]$Files, [string]$Dir) {
    $counts = [ordered]@{ call = 0; try_table = 0; throw_ref = 0; try = 0; catch = 0; catch_all = 0; delegate = 0; rethrow = 0; throw = 0 }
    $scanned = 0; $failed = @()
    $text = Join-Path $Dir 'disasm.tmp'
    foreach ($file in $Files) {
        $psi = [Diagnostics.ProcessStartInfo]::new($Objdump)
        $psi.ArgumentList.Add('-d'); $psi.ArgumentList.Add($file)
        $psi.UseShellExecute = $false; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
        $p = [Diagnostics.Process]::Start($psi)
        $errTask = $p.StandardError.ReadToEndAsync()
        $out = [IO.File]::Create($text)
        try { $copy = $p.StandardOutput.BaseStream.CopyToAsync($out)
              if (-not $p.WaitForExit((Get-Remaining) * 1000)) { $p.Kill($true); throw "TIMEOUT disassembling $file" }
              $copy.Wait() } finally { $out.Dispose() }
        $p.WaitForExit()
        if ($p.ExitCode -ne 0) { throw "OBJDUMP_FAILED: $file exit $($p.ExitCode): $($errTask.Result)" }
        if ((Get-Item -LiteralPath $text).Length -eq 0) { $failed += (Split-Path -Leaf $file); continue }
        $scanned++
        $reader = [IO.StreamReader]::new($text)
        try {
            $buffer = [char[]]::new(32MB); $carry = ''
            while (($n = $reader.ReadBlock($buffer, 0, $buffer.Length)) -gt 0) {
                $chunk = $carry + [string]::new($buffer, 0, $n)
                $cut = $chunk.LastIndexOf("`n")
                if ($n -eq $buffer.Length -and $cut -ge 0) { $carry = $chunk.Substring($cut + 1); $chunk = $chunk.Substring(0, $cut) }
                else { $carry = '' }
                foreach ($m in $ScanPattern.Matches($chunk)) { $counts[$m.Groups[1].Value]++ }
            }
            if ($carry) { foreach ($m in $ScanPattern.Matches($carry)) { $counts[$m.Groups[1].Value]++ } }
        } finally { $reader.Dispose() }
    }
    if (Test-Path -LiteralPath $text) { Remove-Item -LiteralPath $text -Force }
    [ordered]@{ counts = $counts; scanned = $scanned; failed = $failed }
}

# Reads the memories a Wasm module defines or imports: [{ shared; memory64; min }].
function Get-WasmMemories([string]$Path) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    $script:pos = 8
    function Read-Leb { $result = [uint64]0; $shift = 0
        while ($true) { $b = $bytes[$script:pos]; $script:pos++
            $result = $result -bor ([uint64]($b -band 0x7F) -shl $shift); $shift += 7
            if (($b -band 0x80) -eq 0) { return $result } } }
    function Read-Limits { $flags = $bytes[$script:pos]; $script:pos++
        $min = Read-Leb; if ($flags -band 1) { [void](Read-Leb) }
        [pscustomobject]@{ shared = [bool]($flags -band 2); memory64 = [bool]($flags -band 4); min = $min } }
    $memories = @()
    while ($script:pos -lt $bytes.Length) {
        $id = $bytes[$script:pos]; $script:pos++
        $size = [int](Read-Leb); $end = $script:pos + $size
        if ($id -eq 2) {
            $count = Read-Leb
            for ($i = 0; $i -lt $count; $i++) {
                foreach ($s in 1..2) { $len = [int](Read-Leb); $script:pos += $len }
                $kind = $bytes[$script:pos]; $script:pos++
                switch ($kind) {
                    0 { [void](Read-Leb) }
                    1 { $script:pos++; [void](Read-Limits) }
                    2 { $memories += Read-Limits }
                    3 { $script:pos += 2 }
                    4 { $script:pos++; [void](Read-Leb) }
                    default { throw "WASM_PARSE: import kind $kind" }
                }
            }
        } elseif ($id -eq 5) {
            $count = Read-Leb
            for ($i = 0; $i -lt $count; $i++) { $memories += Read-Limits }
        }
        $script:pos = $end
    }
    , $memories
}

# The checks every final module passes: one pinned Skia archive in the link inputs and map,
# no thread or shared-memory flags, one nonshared memory, zero Rust EH and zero final legacy EH
# with nonzero call counts on both sides (the scanner's positive control).
function Test-FinalLink($Tools, [string]$LinkDir, [string]$Archive, [string]$Wasm, [string[]]$RustLibs,
                        [string]$EvidenceDir, [string]$LogPath) {
    $records = @(Get-Content -LiteralPath (Join-Path $LinkDir 'link-args.jsonl') | ForEach-Object { $_ | ConvertFrom-Json })
    if ($records.Count -ne 1) { throw "LINK_EVIDENCE: expected one final link invocation, found $($records.Count)" }
    $inputs = @($records[0].expanded) + @($records[0].extra)
    $skiaInputs = @($inputs | ForEach-Object { $_.Trim('"') } | Where-Object { $_ -match 'libSkiaSharp' } | Sort-Object -Unique)
    if ($skiaInputs.Count -ne 1 -or [IO.Path]::GetFullPath($skiaInputs[0]) -ne $Archive) {
        throw "LINK_INPUTS: expected exactly the verified archive, found [$($skiaInputs -join ', ')]"
    }
    $threads = @($inputs | Where-Object { $_ -match '^-pthread$|USE_PTHREADS|SHARED_MEMORY|PROXY_TO_PTHREAD|WASM_WORKERS' })
    if ($threads.Count -gt 0) { throw "LINK_FLAGS: thread or shared-memory flags present: $($threads -join ' ')" }
    if ($records[0].driver -ne $Tools.Driver) { throw "LINK_DRIVER: $($records[0].driver) != $($Tools.Driver)" }
    $map = Join-Path $LinkDir 'link.map'
    $mapArchives = @(Select-String -LiteralPath $map -Pattern '([^\s]*libSkiaSharp\.a)\(' -AllMatches |
        ForEach-Object { $_.Matches } | ForEach-Object { [IO.Path]::GetFullPath($_.Groups[1].Value) } | Sort-Object -Unique)
    if ($mapArchives.Count -ne 1 -or $mapArchives[0] -ne $Archive) {
        throw "LINK_MAP: expected members from exactly the verified archive, found [$($mapArchives -join ', ')]"
    }
    $memories = Get-WasmMemories $Wasm
    if ($memories.Count -ne 1 -or $memories[0].shared -or $memories[0].memory64) {
        throw "WASM_MEMORY: expected one nonshared 32-bit memory, found $($memories | ConvertTo-Json -Compress)"
    }
    # Control: a file the disassembler cannot read stops the scan instead of counting as scanned.
    $garbage = Join-Path $EvidenceDir 'objdump-control.bin'
    Set-Content -LiteralPath $garbage -Value 'not an object file'
    $refusal = try { [void](Get-InstructionCounts $Tools.Objdump @($garbage) $EvidenceDir); 'accepted' } catch { $_.Exception.Message }
    Remove-Item -LiteralPath $garbage
    if ($refusal -notlike 'OBJDUMP_FAILED*') { throw "OBJDUMP_CONTROL: $refusal" }
    $rust = Get-InstructionCounts $Tools.Objdump $RustLibs $EvidenceDir
    $final = Get-InstructionCounts $Tools.Objdump @($Wasm) $EvidenceDir
    $rustEh = 0; foreach ($k in $rust.counts.Keys) { if ($k -ne 'call') { $rustEh += $rust.counts[$k] } }
    $legacy = $final.counts.try + $final.counts.catch + $final.counts.catch_all + $final.counts.delegate + $final.counts.rethrow
    $exnref = $final.counts.try_table + $final.counts.throw_ref
    $line = "RUST_EH_COUNT=$rustEh (scanned=$($rust.scanned) failed=$($rust.failed.Count) control call=$($rust.counts.call)) " +
            "FINAL_LEGACY_EH=$legacy FINAL_EXNREF=$exnref (try_table=$($final.counts.try_table) throw_ref=$($final.counts.throw_ref) throw=$($final.counts.throw) control call=$($final.counts.call)) " +
            "MEMORY=nonshared min_pages=$($memories[0].min) MAP_ARCHIVE=$($mapArchives[0])"
    $line | Tee-Object -FilePath $LogPath -Append | Write-Log
    $empty = @($rust.failed) + @($final.failed)
    if ($empty.Count) { throw "EH_SCANNER_EMPTY: no disassembly for $($empty -join ', ')" }
    if ($rust.counts.call -eq 0 -or $final.counts.call -eq 0) { throw 'EH_SCANNER_MISS: no call instructions matched; refusing a 0 count' }
    if ($rust.scanned -eq 0) { throw 'EH_SCANNER_MISS: no Rust library disassembled' }
    if ($rustEh -ne 0) { throw "RUST_EH: $rustEh EH instructions in Rust objects" }
    if ($legacy -ne 0) { throw "FINAL_LEGACY_EH: $legacy legacy EH instructions in the final module" }
    [ordered]@{ rust = $rust; final = $final; rust_eh = $rustEh; final_legacy_eh = $legacy; final_exnref = $exnref
                memory = $memories[0]; map_archive = $mapArchives[0]; link_inputs = $inputs.Count }
}

# ---------------------------------------------------------------------------------------------
# Cargo build through the launcher
# ---------------------------------------------------------------------------------------------

function Invoke-WasmCargo([string[]]$CargoArgs, [string]$Launcher, [string]$BuildId, [string]$LogPath) {
    $cargo = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
    $all = @("+$($Pin.Nightly)", 'build', '--locked', '--release', '--target', $Pin.Target,
             '-Zbuild-std=std,panic_abort', '--message-format=json-render-diagnostics') + $CargoArgs
    $envVars = @{
        CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS = '-Cpanic=abort'
        CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER    = $Launcher
        UNO_WASM_BUILD_ID                                = $BuildId
    }
    $r = Invoke-Bounded -File $cargo -Arguments $all -Environment $envVars
    "== cargo $($all -join ' ') (exit $($r.ExitCode))" | Add-Content -LiteralPath $LogPath
    $r.Stderr | Add-Content -LiteralPath $LogPath
    if ($r.ExitCode -ne 0) { throw "CARGO_BUILD_FAILED (exit $($r.ExitCode)); see $LogPath" }
    @($r.Stdout -split "`n" | Where-Object { $_.StartsWith('{') } | ForEach-Object { $_ | ConvertFrom-Json })
}

# Exactly one current executable for $BinName and its companion Wasm, from this build's messages.
function Get-BinArtifact($Messages, [string]$BinName) {
    $hits = @($Messages | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq $BinName -and $_.executable })
    if ($hits.Count -ne 1) { throw "ARTIFACT: expected one $BinName executable, found $($hits.Count)" }
    $js = [IO.Path]::GetFullPath($hits[0].executable)
    $wasm = @($hits[0].filenames | Where-Object { $_ -like '*.wasm' })
    $wasm = if ($wasm.Count -eq 1) { [IO.Path]::GetFullPath($wasm[0]) } else { [IO.Path]::ChangeExtension($js, '.wasm') }
    foreach ($f in $js, $wasm) { if (-not (Test-Path -LiteralPath $f)) { throw "ARTIFACT_MISSING: $f" } }
    if (-not (Select-String -LiteralPath $js -SimpleMatch (Split-Path -Leaf $wasm) -Quiet)) {
        throw "ARTIFACT_STALE: $js does not reference $(Split-Path -Leaf $wasm)"
    }
    $libs = @($Messages | Where-Object { $_.reason -eq 'compiler-artifact' } | ForEach-Object { $_.filenames } |
        Where-Object { $_ -like '*.rlib' } | Sort-Object -Unique)
    [ordered]@{ Js = $js; Wasm = $wasm; RustLibs = $libs }
}

function Get-PinnedToolchain([string]$LogPath) {
    $pins = Invoke-Pins
    $tools = $pins.tools
    $archive = Get-SkiaArchive $LogPath
    [ordered]@{ Pins = $pins; Tools = $tools; Archive = $archive }
}

# ---------------------------------------------------------------------------------------------
# Adapter: the standalone Node smoke (10-01-2)
# ---------------------------------------------------------------------------------------------

$AdapterGroups = @('draw', 'glyphs', 'png', 'jpeg', 'invalid')

function Invoke-Adapter {
    $dir = Join-Path $WasmOut 'adapter'
    $evidence = Join-Path $WasmOut 'evidence/adapter'
    New-Item -ItemType Directory -Force -Path $dir, $evidence | Out-Null
    $log = Join-Path $evidence 'adapter.log'
    "== Adapter $(Get-Date -Format o) ==" | Set-Content -LiteralPath $log
    $started = Get-Date

    $tc = Get-PinnedToolchain $log
    Test-MutatedArchiveControl $tc.Archive (Join-Path $dir 'control') $log

    $linkDir = Join-Path $dir 'link'
    $map = Join-Path $linkDir 'link.map'
    $flags = $HostLinkFlags + @('-sENVIRONMENT=node', '-sEXIT_RUNTIME=1', "-Wl,-Map=$map", $tc.Archive)
    $launcher = New-Launcher $tc.Tools $linkDir $flags (Get-EmCache $tc.Tools)
    $buildId = [guid]::NewGuid().ToString('n')
    $messages = Invoke-WasmCargo @('-p', 'uno-host-wasm', '--bin', 'adapter_smoke', '--features', 'adapter-smoke') `
        $launcher $buildId $log
    $art = Get-BinArtifact $messages 'adapter_smoke'
    $link = Test-FinalLink $tc.Tools $linkDir $tc.Archive $art.Wasm $art.RustLibs $evidence $log

    # One Node process, 60 s cap, explicit records.
    $run = Invoke-Bounded -File $tc.Tools.Node -Arguments @($art.Js) -Seconds 60 -WorkDir (Split-Path -Parent $art.Js)
    $stdout = @($run.Stdout -split "`r?`n" | Where-Object { $_ -ne '' })
    "== node $($art.Js) (exit $($run.ExitCode))" | Add-Content -LiteralPath $log
    $run.Stdout | Add-Content -LiteralPath $log
    $run.Stderr | Add-Content -LiteralPath $log
    $problems = @()
    if ($run.ExitCode -ne 0) { $problems += "exit $($run.ExitCode)" }
    if ($run.Stderr -match 'RuntimeError|Aborted|unreachable|panicked') { $problems += 'trap or abort on stderr' }
    if (@($stdout | Where-Object { $_ -like 'ADAPTER_FAIL*' }).Count -gt 0) { $problems += 'ADAPTER_FAIL record' }
    if (@($stdout | Where-Object { $_ -eq "ADAPTER_BUILD $buildId" }).Count -ne 1) { $problems += "stale module (no ADAPTER_BUILD $buildId)" }
    foreach ($g in $AdapterGroups) {
        $n = @($stdout | Where-Object { $_ -like "ADAPTER_PASS $g *" -or $_ -eq "ADAPTER_PASS $g" }).Count
        if ($n -ne 1) { $problems += "group $g has $n pass records" }
    }
    $okLines = @($stdout | Where-Object { $_ -like 'ADAPTER_OK*' })
    if ($okLines.Count -ne 1 -or $stdout[-1] -ne "ADAPTER_OK $($AdapterGroups.Count)") { $problems += 'missing or non-final ADAPTER_OK 5' }
    if ($problems.Count -gt 0) { throw "ADAPTER_SMOKE_FAILED: $($problems -join '; '); see $log" }

    $manifest = [ordered]@{
        mode = 'Adapter'; build_id = $buildId; revision = (git -C $Repo rev-parse HEAD)
        elapsed_s = [math]::Round(((Get-Date) - $started).TotalSeconds, 1)
        pins = [ordered]@{ sdk = $tc.Pins.sdk; workload_set = $tc.Pins.workload_set; pack = $tc.Pins.pack }
        skia = [ordered]@{ archive = $tc.Archive; sha256 = $Skia.Sha256; package = "$($Skia.Id) $($Skia.Version)" }
        rustflags = '-Cpanic=abort'; build_std = 'std,panic_abort'; link_flags = $flags
        js = [ordered]@{ path = $art.Js; bytes = (Get-Item $art.Js).Length; sha256 = (Get-FileHash $art.Js -Algorithm SHA256).Hash.ToLowerInvariant() }
        wasm = [ordered]@{ path = $art.Wasm; bytes = (Get-Item $art.Wasm).Length; sha256 = (Get-FileHash $art.Wasm -Algorithm SHA256).Hash.ToLowerInvariant() }
        link = $link
        records = $stdout
    }
    $manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $evidence 'manifest.json')
    "ADAPTER_SMOKE_OK groups=$($AdapterGroups.Count) build=$buildId wasm_bytes=$($manifest.wasm.bytes)" | Tee-Object -FilePath $log -Append | Write-Log
}

# ---------------------------------------------------------------------------------------------
# Release / Diagnostic: the catalog browser package (10-01-3)
# ---------------------------------------------------------------------------------------------

# The web scripts, staged in this order before the generated glue:
# surface.js (10-02 presentation), pump.js (10-03 scheduling), input.js (10-04 DOM input).
$WebScripts = @('surface.js', 'pump.js', 'input.js')
$ScriptsMarker = '<!-- uno:optional-scripts -->'
$GlueTag = '<script src="catalog.js"></script>'

# The committed package files (10-04-3), read from crates/uno-host-wasm/src/assets.rs so the host's
# runtime check and this staging share one list: the eight committed faces with their SHA-256 and
# the package images. Each face must be nonempty, materialized (not a git-lfs pointer) and match
# its committed hash before anything links; all are preloaded under /package in the module.
function Get-PackageFiles {
    $assets = Get-Content -LiteralPath (Join-Path $Repo 'crates/uno-host-wasm/src/assets.rs') -Raw
    $symbols = ([regex]::Match($assets, 'pub const SYMBOLS_PATH: &str = "([^"]+)"')).Groups[1].Value
    $files = [Collections.Generic.List[object]]::new()
    foreach ($m in [regex]::Matches($assets, 'path: (?:"([^"]+)"|SYMBOLS_PATH),\s*source: "([^"]+)",\s*sha256: "([0-9a-f]{64})"')) {
        $path = if ($m.Groups[1].Success) { $m.Groups[1].Value } else { $symbols }
        $files.Add([ordered]@{ path = $path; source = $m.Groups[2].Value; pinned = $m.Groups[3].Value; font = $true })
    }
    foreach ($m in [regex]::Matches($assets, '\("(Assets/[^"]+)", "(tests/[^"]+)"\)')) {
        $files.Add([ordered]@{ path = $m.Groups[1].Value; source = $m.Groups[2].Value; pinned = $null; font = $false })
    }
    if (@($files | Where-Object { $_.font }).Count -ne 8) { throw "PACKAGE_FONTS: expected 8 committed faces in assets.rs, found $(@($files | Where-Object { $_.font }).Count)" }
    if (@($files | Where-Object { -not $_.font }).Count -eq 0) { throw 'PACKAGE_IMAGES: no image entry in assets.rs matched' }
    foreach ($f in $files) {
        $full = [IO.Path]::GetFullPath((Join-Path $Repo $f.source))
        if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { throw "PACKAGE_SOURCE_MISSING: $($f.source)" }
        $item = Get-Item -LiteralPath $full
        $head = [IO.File]::ReadAllBytes($full)[0..([Math]::Min(40, $item.Length) - 1)]
        if ($item.Length -eq 0 -or [Text.Encoding]::ASCII.GetString($head).StartsWith('version https://git-lfs')) {
            throw "PACKAGE_SOURCE_NOT_MATERIALIZED: $($f.source) (run git lfs pull)"
        }
        $f.full = $full
        $f.bytes = $item.Length
        $f.sha256 = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($f.font -and $f.sha256 -ne $f.pinned) { throw "PACKAGE_FONT_HASH_MISMATCH: $($f.path) $($f.sha256) != $($f.pinned)" }
    }
    , $files
}

# HEAD plus working edits. PowerShell does not stop on a failing native command, and an empty diff
# from a failed git call would read as a clean tree, so every call is checked.
function Get-SourceDigest {
    function Read-Git([string[]]$GitArgs) {
        $lines = git -C $Repo @GitArgs
        if ($LASTEXITCODE -ne 0) { throw "SOURCE_DIGEST_GIT_FAILED: git $($GitArgs -join ' ') exited $LASTEXITCODE" }
        $lines
    }
    $sha = [Security.Cryptography.SHA256]::Create()
    $parts = [Collections.Generic.List[byte[]]]::new()
    $parts.Add([Text.Encoding]::UTF8.GetBytes((Read-Git 'rev-parse', 'HEAD')))
    $parts.Add([Text.Encoding]::UTF8.GetBytes(((Read-Git 'diff', 'HEAD', '--binary') -join "`n")))
    foreach ($f in @(Read-Git 'ls-files', '--others', '--exclude-standard' | Sort-Object)) {
        $parts.Add([Text.Encoding]::UTF8.GetBytes($f))
        $parts.Add([IO.File]::ReadAllBytes((Join-Path $Repo $f)))
    }
    foreach ($p in $parts) { [void]$sha.TransformBlock($p, 0, $p.Length, $null, 0) }
    [void]$sha.TransformFinalBlock([byte[]]::new(0), 0, 0)
    ([BitConverter]::ToString($sha.Hash) -replace '-', '').ToLowerInvariant()
}

# Notices for everything the package ships: this project, Skia/SkiaSharp, the bundled Open Sans
# face, and the Rust crates linked into the module (name, version, license from Cargo metadata).
function New-Notices([string]$Path, [string]$LogPath) {
    $nupkg = Join-Path $Repo ".cache/nuget/$($Skia.Id).$($Skia.Version).nupkg"
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($nupkg)
    try {
        $read = { param($n) $e = $zip.GetEntry($n); $r = [IO.StreamReader]::new($e.Open()); try { $r.ReadToEnd() } finally { $r.Dispose() } }
        $skiaLicense = & $read 'LICENSE.txt'
        $skiaNotices = & $read 'THIRD-PARTY-NOTICES.txt'
    } finally { $zip.Dispose() }
    $cargo = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
    # Not --offline: metadata reads every package in the workspace resolve, and a clean runner has
    # fetched only what the wasm build compiled. --locked still forbids any lockfile change.
    $meta = Invoke-Checked $cargo @("+$($Pin.Nightly)", 'metadata', '--locked', '--format-version', '1',
        '--filter-platform', $Pin.Target) -LogPath $LogPath | ConvertFrom-Json
    $crates = $meta.packages | Sort-Object name, version | ForEach-Object {
        "  $($_.name) $($_.version)  $(if ($_.license) { $_.license } else { 'see repository LICENSE' })" }
    $ofl = Get-Content -LiteralPath (Join-Path $Repo 'spikes/s05-text/fonts/OFL-NotoColorEmoji.txt') -Raw
    $noto = foreach ($name in 'NotoSans', 'NotoSansArabic', 'NotoSansDevanagari', 'NotoSansSC', 'NotoSansThai', 'NotoColorEmoji') {
        "-- $name --"; Get-Content -LiteralPath (Join-Path $Repo "spikes/s05-text/fonts/OFL-$name.txt") -Raw }
    @(
        '== uno-rust ==', (Get-Content -LiteralPath (Join-Path $Repo 'NOTICE') -Raw),
        (Get-Content -LiteralPath (Join-Path $Repo 'LICENSE') -Raw),
        "== SkiaSharp.NativeAssets.WebAssembly $($Skia.Version) (libSkiaSharp.a) ==", $skiaLicense, $skiaNotices,
        '== Open Sans Regular (bundled font) ==',
        'Copyright 2020 The Open Sans Project Authors (https://github.com/googlefonts/opensans)',
        'Licensed under the SIL Open Font License, Version 1.1. License text:', $ofl,
        '== Noto fonts (bundled: Noto Sans, Arabic, Devanagari, SC, Thai, Color Emoji; spikes/s05-text/fonts/FONTS.md) ==', ($noto -join "`n"),
        '== Uno.Fonts.Fluent 2.9.4 (bundled: Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf) ==',
        'Licensed under the Apache License, Version 2.0 (https://github.com/unoplatform/uno.fonts).',
        '== Rust crates in the workspace graph (cargo metadata, wasm32-unknown-emscripten) ==', ($crates -join "`n")
    ) -join "`n`n" | Set-Content -LiteralPath $Path -Encoding utf8NoBOM
}

function Invoke-Package([ValidateSet('Release', 'Diagnostic', 'Touch')][string]$Kind) {
    $name = $Kind.ToLowerInvariant()
    $out = Join-Path $WasmOut $name
    $work = Join-Path $WasmOut "build-$name"
    $evidence = Join-Path $WasmOut "evidence/$name"
    New-Item -ItemType Directory -Force -Path $work, $evidence | Out-Null
    $log = Join-Path $evidence "$name.log"
    "== $Kind $(Get-Date -Format o) ==" | Set-Content -LiteralPath $log
    $started = Get-Date
    # Taken before anything is read or compiled; compared again before the manifest is written.
    $sourceDigest = Get-SourceDigest
    $revision = git -C $Repo rev-parse HEAD

    $tc = Get-PinnedToolchain $log
    Test-MutatedArchiveControl $tc.Archive (Join-Path $work 'control') $log

    $exports = $BrowserExports + $(if ($Kind -eq 'Diagnostic') { $DiagnosticExports } else { @() })
    $linkDir = Join-Path $work 'link'
    $map = Join-Path $linkDir 'link.map'
    $packageFiles = Get-PackageFiles
    $web = Join-Path $Repo 'apps/catalog/web'
    foreach ($s in $WebScripts) { if (-not (Test-Path -LiteralPath (Join-Path $web $s) -PathType Leaf)) { throw "PACKAGE_SCRIPT_MISSING: $s" } }
    $preload = @($packageFiles | ForEach-Object { '--preload-file'; "$($_.full -replace '\\', '/')@/package/$($_.path)" })
    $flags = $HostLinkFlags + @('-sENVIRONMENT=web', '-sEXIT_RUNTIME=0', '-sMODULARIZE=0',
        "-sEXPORTED_FUNCTIONS=$($exports -join ',')", '-sEXPORTED_RUNTIME_METHODS=HEAPU8') + $preload + @(
        "-Wl,-Map=$map", $tc.Archive)
    $launcher = New-Launcher $tc.Tools $linkDir $flags (Get-EmCache $tc.Tools)
    $buildId = [guid]::NewGuid().ToString('n')
    $cargoArgs = @('-p', 'catalog', '--bin', 'catalog')
    if ($Kind -eq 'Diagnostic') { $cargoArgs += @('--features', 'browser-diagnostic') }
    if ($Kind -eq 'Touch') { $cargoArgs += @('--features', 'touch-page') }
    $messages = Invoke-WasmCargo $cargoArgs $launcher $buildId $log
    $art = Get-BinArtifact $messages 'catalog'
    $link = Test-FinalLink $tc.Tools $linkDir $tc.Archive $art.Wasm $art.RustLibs $evidence $log

    # The glue must carry every contract export; a public package must not carry diagnostics.
    $glue = Get-Content -LiteralPath $art.Js -Raw
    foreach ($e in $exports) { if (-not $glue.Contains("'$e'") -and -not $glue.Contains("`"$e`"") -and -not $glue.Contains("$e =")) { throw "EXPORT_MISSING: $e" } }
    if ($Kind -eq 'Release' -and ($glue.Contains('uno_diagnostic_build') -or $glue.Contains('uno_probe_') -or $glue.Contains('uno_diag_') -or $glue.Contains('uno_shell_') -or $glue.Contains('uno_case_'))) { throw 'PUBLIC_PACKAGE_HAS_DIAGNOSTICS' }
    if ($Kind -eq 'Touch' -and $glue -cmatch 'uno_(diagnostic_build|probe_|diag_|shell_|case_)') { throw 'PUBLIC_PACKAGE_HAS_DIAGNOSTICS' }

    # Stage a fresh package from an explicit allow-list (never by copying an output tree).
    if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    $html = Get-Content -LiteralPath (Join-Path $web 'index.html') -Raw
    if (([regex]::Matches($html, [regex]::Escape($ScriptsMarker))).Count -ne 1) { throw "INDEX_HTML: expected one $ScriptsMarker" }
    if (([regex]::Matches($html, [regex]::Escape($GlueTag))).Count -ne 1 -or $html.IndexOf($GlueTag) -lt $html.IndexOf($ScriptsMarker)) {
        throw "INDEX_HTML: expected one $GlueTag after $ScriptsMarker"
    }
    foreach ($s in $WebScripts) { Copy-Item -LiteralPath (Join-Path $web $s) -Destination (Join-Path $out $s) }
    $tags = ($WebScripts | ForEach-Object { "<script src=`"$_`"></script>" }) -join "`n"
    Set-Content -LiteralPath (Join-Path $out 'index.html') -Value $html.Replace($ScriptsMarker, $tags) -NoNewline -Encoding utf8NoBOM
    Copy-Item -LiteralPath $art.Js -Destination (Join-Path $out 'catalog.js')
    Copy-Item -LiteralPath $art.Wasm -Destination (Join-Path $out 'catalog.wasm')
    # The preloaded package (fonts and images) the linker wrote next to its output.
    $linkRecord = Get-Content -LiteralPath (Join-Path $linkDir 'link-args.jsonl') | Select-Object -First 1 | ConvertFrom-Json
    $outIndex = [array]::IndexOf([string[]]$linkRecord.expanded, '-o')
    $data = if ($outIndex -ge 0) { [IO.Path]::ChangeExtension($linkRecord.expanded[$outIndex + 1].Trim('"'), '.data') } else { $null }
    if (-not $data -or -not (Test-Path -LiteralPath $data)) { throw "PACKAGE_DATA_MISSING: $data" }
    if (-not (Select-String -LiteralPath $art.Js -SimpleMatch 'catalog.data' -Quiet)) { throw 'PACKAGE_DATA_UNREFERENCED: catalog.js does not load catalog.data' }
    $expectedData = [long]0
    foreach ($f in $packageFiles) { $expectedData += $f.bytes }
    if ((Get-Item -LiteralPath $data).Length -ne $expectedData) { throw "PACKAGE_DATA_SIZE: $((Get-Item -LiteralPath $data).Length) != $expectedData" }
    Copy-Item -LiteralPath $data -Destination (Join-Path $out 'catalog.data')
    New-Notices (Join-Path $out 'NOTICES.txt') $log

    $files = Get-ChildItem -LiteralPath $out -File | Sort-Object Name | ForEach-Object {
        [ordered]@{ path = $_.Name; bytes = $_.Length; sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() } }
    # What was compiled is known only if the tree did not move since the digest was taken.
    if ((Get-SourceDigest) -ne $sourceDigest) { throw 'SOURCE_CHANGED_DURING_BUILD: the tree changed while it was being built; rebuild from a settled tree' }
    $manifest = [ordered]@{
        schema = 1; kind = $Kind; build_id = $buildId
        revision = $revision; source_digest = $sourceDigest
        abi = 1; exports = $exports; optional_scripts = $WebScripts; data_files = @('catalog.data')
        package_files = @($packageFiles | ForEach-Object { [ordered]@{ path = $_.path; source = $_.source; bytes = $_.bytes; sha256 = $_.sha256; font = $_.font } })
        rustflags = '-Cpanic=abort'; build_std = 'std,panic_abort'; nightly = $Pin.Nightly
        link_flags = @($flags | ForEach-Object { if ($_ -eq $tc.Archive) { 'libSkiaSharp.a' } elseif ($_ -like '-Wl,-Map=*') { '-Wl,-Map=<evidence>' } else { $_ } })
        pins = [ordered]@{ sdk = $tc.Pins.sdk; workload_set = $tc.Pins.workload_set; pack = "$($tc.Pins.pack.id)/$($tc.Pins.pack.version)"; revision = $tc.Pins.pack.revision }
        skia = [ordered]@{ package = "$($Skia.Id) $($Skia.Version)"; sha256 = $Skia.Sha256 }
        files = $files
    }
    $manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $out 'manifest.json') -Encoding utf8NoBOM
    # Evidence (link inputs, map, EH counts) stays outside the package.
    [ordered]@{ manifest = $manifest; link = $link; elapsed_s = [math]::Round(((Get-Date) - $started).TotalSeconds, 1) } |
        ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $evidence 'evidence.json')
    Copy-Item -LiteralPath (Join-Path $linkDir 'link-args.jsonl'), $map -Destination $evidence -Force
    "PACKAGE_OK kind=$Kind build=$buildId files=$($files.Count) wasm_bytes=$((Get-Item (Join-Path $out 'catalog.wasm')).Length) out=$out" |
        Tee-Object -FilePath $log -Append | Write-Log
}

switch ($Mode) {
    'Pins' { Invoke-Pins | ConvertTo-Json -Depth 6 }
    'Adapter' { Invoke-Adapter }
    'Release' { Invoke-Package 'Release' }
    'Diagnostic' { Invoke-Package 'Diagnostic' }
    'Touch' { Invoke-Package 'Touch' }
    'Digest' { Get-SourceDigest }
}

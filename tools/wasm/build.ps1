#!/usr/bin/env pwsh
# Phase 10 browser build (ADR 0002 path A: Rust-owned Emscripten module linked by .NET's pinned emcc).
#
#   -Mode Pins   Resolve and validate the pinned SDK, workload set and Emscripten pack. Read-only:
#                it writes only its own evidence under target/wasm/pins. 10-07 consumes it as is.
#
# Every external process is bounded by -TimeoutSec and its exit code is checked before logging.
param(
    [Parameter(Mandatory)][ValidateSet('Pins')][string]$Mode,
    [ValidateRange(1, 7200)][int]$TimeoutSec = 1200
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$WasmOut = Join-Path $Repo 'target/wasm'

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
    param([string]$File, [string[]]$Arguments, [int]$Seconds = $TimeoutSec, [string]$WorkDir = $Repo,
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
    $drift = [ordered]@{}
    foreach ($k in $meta.Keys) { $drift[$k] = $meta[$k] }
    $drift.PackVersion = '11.0.1'
    $drift.PackDir = Join-Path (Split-Path -Parent $meta.PackDir) '11.0.1'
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

switch ($Mode) {
    'Pins' { Invoke-Pins | ConvertTo-Json -Depth 6 }
}

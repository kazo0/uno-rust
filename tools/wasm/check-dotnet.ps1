#!/usr/bin/env pwsh
# 10-07: keep the production uno-capi staticlib linked into a fresh net11.0 browser-wasm Mono module.
#
#   -Case PinsEvidence  Offline (no build, download or browser): replay a matching SDK, workload,
#                       pack and link-time driver record through the production validators, then
#                       reject pack 11.0.1 (same revision), a wrong workload set, an alternate
#                       driver path and missing driver evidence, each for its own reason.
#   -Case Fingerprint   Fresh pinned Rust staticlib -> fresh Mono relink with one pinned Skia ->
#                       Chromium: uno_api_fingerprint equals UNO_API_FINGERPRINT from uno.h, a real
#                       Skia call draws, and a forced wrong expected value fails with its own marker.
#
# The pins come from tools/wasm/build.ps1 (10-01): its -Mode Pins runs as a child process and its
# validators (Test-PinMetadata, Get-PinMetadata, Test-SkiaArchive, the instruction scanner) are
# loaded from that file unchanged, so there is one definition of each pin. Every external process
# is bounded by the remaining -TimeoutSec budget. Outputs live under target/wasm-dotnet/<case>.
param(
    [Parameter(Mandatory)][ValidateSet('PinsEvidence', 'LinkEvidence', 'ReportEvidence', 'Fingerprint', 'Contract', 'All', 'Spike')][string]$Case,
    [ValidateRange(1, 7200)][int]$TimeoutSec = 1800
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$WasmOut = Join-Path $Repo 'target/wasm'
$BuildScript = Join-Path $PSScriptRoot 'build.ps1'
$Fixture = Join-Path $PSScriptRoot 'dotnet'
$Deadline = (Get-Date).AddSeconds($TimeoutSec)
$Started = Get-Date

# Load the 10-01 definitions (functions and the pin tables) from build.ps1 without running it.
$parseErrors = $null
$buildAst = [Management.Automation.Language.Parser]::ParseFile($BuildScript, [ref]$null, [ref]$parseErrors)
if ($parseErrors) { throw "BUILD_SCRIPT_PARSE: $($parseErrors -join '; ')" }
$imports = @('Invoke-Bounded', 'Invoke-Checked', 'Get-PinMetadata', 'Test-PinMetadata', 'Test-SkiaArchive', 'Get-InstructionCounts')
foreach ($s in $buildAst.EndBlock.Statements) {
    $take = ($s -is [Management.Automation.Language.FunctionDefinitionAst] -and $imports -contains $s.Name) -or
            ($s -is [Management.Automation.Language.AssignmentStatementAst] -and
             $s.Left.Extent.Text -in '$Pin', '$Skia', '$ScanPattern')
    if ($take) { . ([scriptblock]::Create($s.Extent.Text)) }
}
foreach ($f in $imports) { if (-not (Get-Command $f -ErrorAction SilentlyContinue)) { throw "BUILD_SCRIPT_IMPORT: $f not found in $BuildScript" } }

# The production DllImport stem and the exports the fixture consumes.
$Stem = 'libuno_capi'
$ConsumedExports = @('uno_api_fingerprint', 'uno_init', 'uno_create', 'uno_release', 'uno_post_release', 'uno_post', 'uno_pump', 'uno_next_wake')

function Get-Remaining { [math]::Max(1, [int](($Deadline - (Get-Date)).TotalSeconds)) }

function Invoke-Step([string]$File, [string[]]$Arguments, [string]$LogPath, [hashtable]$Environment = @{},
                     [string]$WorkDir = $Repo) {
    $r = Invoke-Bounded -File $File -Arguments $Arguments -Seconds (Get-Remaining) -WorkDir $WorkDir `
        -Environment $Environment -LogPath $LogPath
    $r
}

function Write-Evidence([string]$Path, $Object) { $Object | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $Path -Encoding utf8NoBOM }

function Get-Sha256([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }

function Get-FullPath([string]$Path) { [IO.Path]::GetFullPath($Path.Trim().Trim('"').Trim("'")) }

function Test-SamePath([string]$A, [string]$B) {
    $cmp = if ($IsWindows) { [StringComparison]::OrdinalIgnoreCase } else { [StringComparison]::Ordinal }
    [string]::Equals((Get-FullPath $A).TrimEnd('\', '/'), (Get-FullPath $B).TrimEnd('\', '/'), $cmp)
}

# ---------------------------------------------------------------------------------------------
# Validators (shared by the offline cases and the real runs)
# ---------------------------------------------------------------------------------------------

# Mono toolchain record -> reasons (empty = accepted). $Record carries the Get-PinMetadata fields
# plus EmccTrace: the lines the link-time hook resolved for `emcc` in the link's environment.
# $Pins is the 10-01 pins.json object.
function Test-MonoToolchain($Record, $Pins) {
    $bad = [Collections.Generic.List[string]]::new()
    foreach ($r in (Test-PinMetadata $Record)) { $bad.Add($r) }
    if ($Record.PackDir -and -not (Test-SamePath $Record.PackDir $Pins.pack.dir)) { $bad.Add("PACK_DIR_MISMATCH: $($Record.PackDir) != $($Pins.pack.dir)") }
    if (-not (Test-SamePath $Record.DotnetRoot $Pins.dotnet_root)) { $bad.Add("SDK_ROOT_MISMATCH: $($Record.DotnetRoot) != $($Pins.dotnet_root)") }
    $trace = @($Record.EmccTrace | Where-Object { $_ -and $_.Trim() })
    if ($trace.Count -eq 0) { $bad.Add('DRIVER_EVIDENCE_MISSING: no link-time emcc resolution recorded'); return , $bad }
    # Windows `where` lists every match in PATH order (the first wins); Linux records command -v
    # then readlink -f (the last line is the canonical file).
    $driver = if ($IsWindows) { $trace[0] } else { $trace[-1] }
    $expectedDir = Join-Path $Pins.pack.dir 'tools/emscripten'
    $leaf = Split-Path -Leaf $driver
    if (-not (Test-SamePath (Split-Path -Parent (Get-FullPath $driver)) $expectedDir) -or $leaf -notin 'emcc', 'emcc.bat', 'emcc.py') {
        $bad.Add("DRIVER_PATH_MISMATCH: $driver is not $expectedDir/emcc")
    } else {
        $rev = Join-Path (Split-Path -Parent (Get-FullPath $driver)) 'emscripten-revision.txt'
        $actual = if (Test-Path -LiteralPath $rev) { (Get-Content -LiteralPath $rev -Raw).Trim() } else { '<missing>' }
        if ($actual -ne $Pin.Revision) { $bad.Add("DRIVER_REVISION_MISMATCH: $actual != $($Pin.Revision)") }
    }
    , $bad
}

# ---------------------------------------------------------------------------------------------
# Offline: PinsEvidence
# ---------------------------------------------------------------------------------------------

function Invoke-PinsEvidence {
    $dir = Join-Path $Repo 'target/wasm-dotnet/offline/pins'
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    $rid = 'linux-x64'
    $root = Join-Path $dir 'dotnet'
    $packRoot = Join-Path $root "packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.$rid"
    foreach ($v in '11.0.0', '11.0.1') {
        $em = Join-Path $packRoot "$v/tools/emscripten"
        New-Item -ItemType Directory -Force -Path $em | Out-Null
        Set-Content -LiteralPath (Join-Path $em 'emscripten-revision.txt') -Value $Pin.Revision
        Set-Content -LiteralPath (Join-Path $em 'emcc') -Value '#!/bin/sh'
    }
    $alt = Join-Path $dir 'emsdk/upstream/emscripten'
    New-Item -ItemType Directory -Force -Path $alt | Out-Null
    Set-Content -LiteralPath (Join-Path $alt 'emscripten-revision.txt') -Value $Pin.Revision
    $goodPack = Join-Path $packRoot '11.0.0'
    $driver = Join-Path $goodPack 'tools/emscripten/emcc'
    $pins = [pscustomobject]@{ dotnet_root = $root; pack = [pscustomobject]@{ dir = $goodPack; version = '11.0.0'; revision = $Pin.Revision } }
    $good = [ordered]@{
        Sdk = $Pin.Sdk; WorkloadSet = $Pin.WorkloadSet; ManifestVersion = $Pin.ManifestVersion; Rid = $rid
        DotnetRoot = $root; PackId = "Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.$rid"; PackVersion = '11.0.0'
        PackDir = $goodPack; Revision = $Pin.Revision; EmccTrace = @($driver, $driver)
    }
    function Copy-Record($r) { $c = [ordered]@{}; foreach ($k in $r.Keys) { $c[$k] = $r[$k] }; $c }

    $controls = @(
        @{ Name = 'pack-11.0.1-same-revision'; Want = 'PACK_VERSION_MISMATCH'; Edit = {
            param($r) $r.PackVersion = '11.0.1'; $r.PackDir = Join-Path $packRoot '11.0.1'
            $d = Join-Path $packRoot '11.0.1/tools/emscripten/emcc'; $r.EmccTrace = @($d, $d) } }
        @{ Name = 'wrong-workload-set'; Want = 'WORKLOAD_SET_MISMATCH'; Only = $true; Edit = { param($r) $r.WorkloadSet = '11.0.101' } }
        @{ Name = 'alternate-driver'; Want = 'DRIVER_PATH_MISMATCH'; Only = $true; Edit = {
            param($r) $d = Join-Path $alt 'emcc'; $r.EmccTrace = @($d, $d) } }
        @{ Name = 'missing-driver-evidence'; Want = 'DRIVER_EVIDENCE_MISSING'; Only = $true; Edit = { param($r) $r.EmccTrace = @() } }
    )
    $assertions = 0
    $accepted = Test-MonoToolchain $good $pins
    if ($accepted.Count -ne 0) { throw "PINS_EVIDENCE: matching record rejected: $($accepted -join '; ')" }
    Write-Host 'PINS_EVIDENCE control=matching accepted'
    $assertions++
    foreach ($c in $controls) {
        $r = Copy-Record $good
        & $c.Edit $r
        $reasons = [string[]](Test-MonoToolchain $r $pins)
        $hit = @($reasons | Where-Object { $_ -like "$($c.Want):*" }).Count -gt 0
        $other = @($reasons | Where-Object { $_ -notlike "$($c.Want):*" })
        Write-Host "PINS_EVIDENCE control=$($c.Name) reasons=[$($reasons -join '; ')]"
        if (-not $hit) { throw "PINS_EVIDENCE: $($c.Name) not rejected for $($c.Want)" }
        if ($c['Only'] -and $other.Count -gt 0) { throw "PINS_EVIDENCE: $($c.Name) rejected for extra reasons: $($other -join '; ')" }
        if ($c.Name -like 'pack-11.0.1*' -and @($reasons | Where-Object { $_ -like 'REVISION_MISMATCH:*' -or $_ -like 'DRIVER_REVISION_MISMATCH:*' }).Count) {
            throw 'PINS_EVIDENCE: pack 11.0.1 must carry the same revision; the control is not isolating the version'
        }
        $assertions++
    }
    Remove-Item -LiteralPath $dir -Recurse -Force
    Write-Host "PINS_EVIDENCE_OK assertions=$assertions"
}

# ---------------------------------------------------------------------------------------------
# Real build: pins, staticlib, Mono relink, browser
# ---------------------------------------------------------------------------------------------

function Get-Chrome {
    if ($env:CHROME) { return $env:CHROME }
    $win = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
    if ($IsWindows -and (Test-Path -LiteralPath $win)) { return $win }
    $c = Get-Command google-chrome, google-chrome-stable, chromium -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $c) { throw 'CHROME_NOT_FOUND (set $env:CHROME)' }
    $c.Source
}

# 10-01 Pins mode as is, then the facts and tools it resolved.
function Get-Pins([string]$Log) {
    $pwsh = (Get-Process -Id $PID).Path
    $r = Invoke-Step $pwsh @('-NoProfile', '-File', $BuildScript, '-Mode', 'Pins', '-TimeoutSec', [string](Get-Remaining)) $Log
    if ($r.ExitCode -ne 0) { throw "PINS_FAILED (exit $($r.ExitCode)); see $Log" }
    $file = Join-Path $WasmOut 'pins/pins.json'
    if ((Get-Item -LiteralPath $file).LastWriteTime -lt $Started) { throw "PINS_STALE: $file was not written by this run" }
    Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
}

# Fresh target directory; cargo rustc emits exactly one uno_capi staticlib whose exports are checked.
function Build-Staticlib([string]$Dir, $Pins, [string]$Log) {
    $target = Join-Path $Dir 'cargo'
    $cargo = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
    $cargoArgs = @("+$($Pin.Nightly)", 'rustc', '--locked', '-Zbuild-std=std,panic_abort', '--target', $Pin.Target,
              '--release', '-p', 'uno-capi', '--lib', '--crate-type', 'staticlib', '--message-format=json')
    $r = Invoke-Step $cargo $cargoArgs $null @{
        CARGO_TARGET_DIR = $target
        CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS = '-Cpanic=abort'
    }
    Set-Content -LiteralPath (Join-Path $Dir 'cargo-messages.json') -Value $r.Stdout -Encoding utf8NoBOM
    "== cargo $($cargoArgs -join ' ') (exit $($r.ExitCode))" | Add-Content -LiteralPath $Log
    $r.Stderr | Add-Content -LiteralPath $Log
    if ($r.ExitCode -ne 0) { throw "CARGO_FAILED (exit $($r.ExitCode)); see $Log" }
    $msgs = @($r.Stdout -split "`n" | Where-Object { $_.StartsWith('{') } | ForEach-Object { $_ | ConvertFrom-Json })
    $hits = @($msgs | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'uno_capi' })
    $archives = @($hits | ForEach-Object { $_.filenames } | Where-Object { $_ -like '*.a' })
    if ($hits.Count -ne 1 -or $archives.Count -ne 1) { throw "ARCHIVE_ARTIFACT: expected one uno_capi staticlib, found $($archives.Count) in $($hits.Count) artifacts" }
    if ($hits[0].fresh) { throw 'ARCHIVE_STALE: cargo reported the uno_capi artifact as fresh in a new target directory' }
    $archive = Get-FullPath $archives[0]
    if (-not (Test-Path -LiteralPath $archive) -or (Split-Path -Leaf $archive) -cne "$Stem.a") { throw "ARCHIVE_MISSING: $archive" }
    $nm = Invoke-Step $Pins.tools.Nm @('--defined-only', '-g', $archive) $null
    if ($nm.ExitCode -ne 0) { throw "NM_FAILED: $archive" }
    $defined = @($nm.Stdout -split "`r?`n" | ForEach-Object { if ($_ -match '\s+T\s+(uno_\w+)$') { $Matches[1] } } | Sort-Object -Unique)
    $missing = @($ConsumedExports | Where-Object { $defined -notcontains $_ })
    if ($missing.Count) { throw "ARCHIVE_EXPORTS_MISSING: $($missing -join ', ')" }
    [ordered]@{ path = $archive; sha256 = Get-Sha256 $archive; bytes = (Get-Item $archive).Length
                uno_exports = $defined.Count; consumed = $ConsumedExports }
}

# Link-time hook (10-VALIDATION "Link evidence"): resolves emcc with the link's own environment.
function New-TraceHook([string]$Dir) {
    $hook = Join-Path $Dir 'uno-trace.targets'
    Set-Content -LiteralPath $hook -Encoding utf8NoBOM -Value @'
<Project>
  <Target Name="UnoTraceEmcc" BeforeTargets="_BrowserWasmLinkDotNet" Condition="'$(UnoEmccTraceFile)' != ''">
    <Exec Condition="'$(OS)' == 'Windows_NT'" Command="where emcc" EnvironmentVariables="@(EmscriptenEnvVars)" ConsoleToMSBuild="true" StandardOutputImportance="low">
      <Output TaskParameter="ConsoleOutput" ItemName="_UnoEmccTrace" />
    </Exec>
    <Exec Condition="'$(OS)' != 'Windows_NT'" Command="p=%24(command -v emcc) &amp;&amp; echo &quot;%24p&quot; &amp;&amp; readlink -f &quot;%24p&quot;" EnvironmentVariables="@(EmscriptenEnvVars)" ConsoleToMSBuild="true" StandardOutputImportance="low">
      <Output TaskParameter="ConsoleOutput" ItemName="_UnoEmccTrace" />
    </Exec>
    <WriteLinesToFile File="$(UnoEmccTraceFile)" Lines="@(_UnoEmccTrace)" Overwrite="true" />
  </Target>
</Project>
'@
    $hook
}

# Copies the fixture into a fresh directory and publishes it against $Archive.
function Publish-Fixture([string]$Dir, [string]$Archive, [string]$Hook, [string]$Log) {
    if (Test-Path -LiteralPath $Dir) { Remove-Item -LiteralPath $Dir -Recurse -Force }
    $project = Join-Path $Dir 'project'
    New-Item -ItemType Directory -Force -Path $project | Out-Null
    Copy-Item -Path (Join-Path $Fixture '*') -Destination $project -Recurse
    foreach ($d in 'bin', 'obj') { if (Test-Path -LiteralPath (Join-Path $project $d)) { throw "FIXTURE_DIRTY: $d copied from $Fixture" } }
    $trace = Join-Path $Dir 'emcc-trace.txt'
    $out = Join-Path $Dir 'publish'
    $dotnet = (Get-Command dotnet -CommandType Application | Select-Object -First 1).Source
    $r = Invoke-Step $dotnet @('publish', (Join-Path $project 'Host.csproj'), '-c', 'Release', '-o', $out, '-v:n', '-nologo',
        "-p:UnoCapiArchive=$Archive", "-p:UnoHeader=$(Join-Path $Repo 'bindings/c/uno.h')",
        "-p:CustomAfterMicrosoftCommonTargets=$Hook", "-p:UnoEmccTraceFile=$trace") $null @{ DOTNET_CLI_TELEMETRY_OPTOUT = '1'; DOTNET_NOLOGO = '1' }
    $text = $r.Stdout + "`n" + $r.Stderr
    Set-Content -LiteralPath $Log -Value $text -Encoding utf8NoBOM
    $wasmDir = Join-Path $project 'obj/Release/net11.0/wasm/for-publish'
    # Keep the link inputs and the generated table next to the publish log as evidence.
    foreach ($e in 'emcc-link.rsp', 'pinvoke-table.h') {
        if (Test-Path -LiteralPath (Join-Path $wasmDir $e)) { Copy-Item -LiteralPath (Join-Path $wasmDir $e) -Destination $Dir }
    }
    [ordered]@{
        ExitCode = $r.ExitCode; Log = $text; Out = $out; WasmDir = $wasmDir
        Rsp = Join-Path $wasmDir 'emcc-link.rsp'; Table = Join-Path $wasmDir 'pinvoke-table.h'
        Trace = if (Test-Path -LiteralPath $trace) { @(Get-Content -LiteralPath $trace) } else { @() }
    }
}

# Positive relink facts: fresh link ran, inputs hold this archive and exactly one pinned Skia,
# the generated table carries the production entries, the final module is the one dotnet.js boots.
function Test-PositiveLink($Pub, [string]$Archive) {
    if ($Pub.ExitCode -ne 0) { throw "PUBLISH_FAILED (exit $($Pub.ExitCode))" }
    if ($Pub.Log -notmatch '(?m)^\s*_BrowserWasmLinkDotNet:' -or $Pub.Log -notmatch 'Linking with emcc' -or
        $Pub.Log -match 'Skipping target "_BrowserWasmLinkDotNet"') { throw 'RELINK_MISSING: _BrowserWasmLinkDotNet did not run fresh' }
    foreach ($f in $Pub.Rsp, $Pub.Table) { if (-not (Test-Path -LiteralPath $f)) { throw "LINK_EVIDENCE_MISSING: $f" } }
    $inputs = @(Get-Content -LiteralPath $Pub.Rsp | ForEach-Object { $_.Trim().Trim('"') } | Where-Object { $_ -like '*.a' })
    $ours = @($inputs | Where-Object { (Split-Path -Leaf $_) -ceq "$Stem.a" })
    if ($ours.Count -ne 1 -or -not (Test-SamePath $ours[0] $Archive)) { throw "LINK_INPUTS: expected exactly $Archive, found [$($ours -join ', ')]" }
    $skiaInputs = @($inputs | Where-Object { $_ -match 'libSkiaSharp' })
    if ($skiaInputs.Count -ne 1) { throw "LINK_INPUTS: expected one libSkiaSharp archive, found [$($skiaInputs -join ', ')]" }
    $skiaBad = Test-SkiaArchive (Get-FullPath $skiaInputs[0])
    if ($skiaBad) { throw "LINK_SKIA: $skiaBad" }
    $table = Get-Content -LiteralPath $Pub.Table -Raw
    $entries = Get-TableEntries $table $Stem
    $missing = @($ConsumedExports | Where-Object { $entries -notcontains $_ })
    if ($missing.Count) { throw "PINVOKE_TABLE: $Stem entries missing: $($missing -join ', ')" }
    $boot = Join-Path $Pub.Out 'wwwroot/_framework/dotnet.js'
    $names = @([regex]::Matches((Get-Content -LiteralPath $boot -Raw), 'dotnet\.native\.[a-z0-9]+\.wasm') | ForEach-Object Value | Sort-Object -Unique)
    if ($names.Count -ne 1) { throw "NATIVE_MODULE: dotnet.js names [$($names -join ', ')]" }
    $native = Join-Path $Pub.Out "wwwroot/_framework/$($names[0])"
    if (-not (Test-Path -LiteralPath $native)) { throw "NATIVE_MODULE_MISSING: $native" }
    [ordered]@{ archive = $ours[0]; skia = (Get-FullPath $skiaInputs[0]); skia_sha256 = $Skia.Sha256; native_inputs = $inputs.Count
                relink_ran = $true; table_entries = $entries; native = $native; native_sha256 = Get-Sha256 $native; native_bytes = (Get-Item $native).Length }
}

# Names in the `<stem>_imports` block of a generated pinvoke-table.h.
function Get-TableEntries([string]$Table, [string]$Module) {
    $m = [regex]::Match($Table, "(?s)static PinvokeImport ${Module}_imports \[\] = \{(.*?)\};")
    if (-not $m.Success) { return @() }
    @([regex]::Matches($m.Groups[1].Value, '\{"(\w+)",') | ForEach-Object { $_.Groups[1].Value })
}

# Drives one page load through the spike's loopback CDP driver; returns the #result text.
function Invoke-Page([string]$Root, [string]$Query, [string]$Log) {
    # The pinned Emscripten Node pack (built-in WebSocket) drives Chrome, not whatever node is on PATH.
    $node = $script:PinnedNode
    $port = Get-Random -Minimum 20000 -Maximum 40000
    $driver = Join-Path $Repo 'spikes/s02-dotnet-wasm/serve.mjs'
    $r = Invoke-Step $node @($driver, $Root, [string]$port, '--chrome', (Get-Chrome), '--page', "/?$Query") $Log -WorkDir $Repo
    if ($r.ExitCode -ne 0) { throw "BROWSER_DRIVER_FAILED (exit $($r.ExitCode)); see $Log" }
    $chrome = ([regex]::Match($r.Stdout, '(?m)^CHROME=(.+)$')).Groups[1].Value.Trim()
    $text = ([regex]::Match($r.Stdout, '(?m)^RESULT: (.*)$')).Groups[1].Value
    [ordered]@{ query = $Query; chrome = $chrome; result = $text.Trim(); markers = @($text -split '\s+' | Where-Object { $_ }) }
}

function Assert-Markers($Page, [string[]]$Want, [string[]]$Forbid) {
    $missing = @($Want | Where-Object { $Page.markers -notcontains $_ })
    $present = @($Forbid | Where-Object { $f = $_; @($Page.markers | Where-Object { $_ -like $f }).Count -gt 0 })
    if ($missing.Count -or $present.Count) {
        throw "BROWSER_MARKERS[$($Page.query)]: missing [$($missing -join ', ')] unexpected [$($present -join ', ')] in '$($Page.result)'"
    }
}

$Max = [UInt64]::MaxValue.ToString()

# The contract trace Program.cs prints: one wake for one post, work only on pump, the queued handle
# stale after that pump, and two idle observations with unchanged counts.
function Test-ContractMarkers($Page) {
    Assert-Markers $Page @('CONTRACT_OK') @('CONTRACT_FAIL=*')
    $num = { param($label, $key) $m = [regex]::Match($Page.result, "$label\b[^A-Z]*?\b$key=(-?\d+)"); if (-not $m.Success) { throw "CONTRACT_MARKER_MISSING: $label $key" }; $m.Groups[1].Value }
    $c = [ordered]@{
        post_wakes = & $num 'POSTED' 'wakes'; work_before_pump = & $num 'POSTED' 'work'; next_wake_pending = & $num 'POSTED' 'next_wake'
        work_after_pump = & $num 'PUMPED' 'work'; release_after_pump = & $num 'PUMPED' 'release_after_pump'; pump_next = & $num 'PUMPED' 'pump_next'
        idle_pump_next = & $num 'IDLE' 'pump_next'; idle_next_wake = & $num 'IDLE' 'next_wake'; idle_work = & $num 'IDLE' 'work'
    }
    $want = [ordered]@{ post_wakes = '1'; work_before_pump = '0'; next_wake_pending = '0'; work_after_pump = '1'; release_after_pump = '-5'
                        pump_next = $Max; idle_pump_next = $Max; idle_next_wake = $Max; idle_work = '1' }
    $bad = @($want.Keys | Where-Object { $c[$_] -ne $want[$_] } | ForEach-Object { "$_=$($c[$_]) (want $($want[$_]))" })
    if ($bad.Count) { throw "CONTRACT: $($bad -join '; ')" }
    $c
}

# SPIKE-02's corrected scanner (build.ps1) over the Rust archive and the final module: positive call
# counts on both, no empty disassembly, zero Rust EH and zero final legacy EH (final exnref allowed).
function Test-EhScan($Pins, [string]$Archive, [string]$Native, [string]$Dir) {
    $rust = Get-InstructionCounts $Pins.tools.Objdump @($Archive) $Dir
    $final = Get-InstructionCounts $Pins.tools.Objdump @($Native) $Dir
    foreach ($s in @(@('archive', $rust), @('final', $final))) {
        if ($s[1].scanned -ne 1 -or $s[1].failed.Count) { throw "EH_SCANNER_EMPTY: $($s[0]) disassembly empty" }
        if ($s[1].counts.call -le 0) { throw "EH_SCANNER_MISS: $($s[0]) has no call instructions; refusing a 0 count" }
    }
    $rustEh = 0; foreach ($k in $rust.counts.Keys) { if ($k -ne 'call') { $rustEh += $rust.counts[$k] } }
    $legacy = $final.counts.try + $final.counts.catch + $final.counts.catch_all + $final.counts.delegate + $final.counts.rethrow
    if ($rustEh -ne 0) { throw "RUST_EH: $rustEh EH instructions in $Archive" }
    if ($legacy -ne 0) { throw "FINAL_LEGACY_EH: $legacy legacy EH instructions in $Native" }
    [ordered]@{ archive_calls = $rust.counts.call; rust_eh = $rustEh; final_calls = $final.counts.call; final_legacy_eh = $legacy
                final_exnref = $final.counts.try_table + $final.counts.throw_ref; final_counts = $final.counts }
}

# Negative-link record -> reasons (empty = accepted as the intended failure). $Neg carries the
# publish exit code and log, the link rsp lines, the regenerated table text, the emcc trace and the
# two archive paths; $Expected the production table entries from the positive build.
function Test-NegativeLink($Neg, [string[]]$Expected) {
    $bad = [Collections.Generic.List[string]]::new()
    if ($Neg.ExitCode -eq 0) { $bad.Add('NEG_RELINK_SUCCEEDED: the empty-archive build linked') }
    if ($Neg.Log -notmatch '(?m)^\s*_BrowserWasmLinkDotNet:' -or $Neg.Log -notmatch 'Linking with emcc' -or
        @($Neg.Trace | Where-Object { $_ }).Count -eq 0) { $bad.Add('NEG_NO_RELINK: _BrowserWasmLinkDotNet did not invoke emcc') }
    $inputs = @($Neg.RspLines | ForEach-Object { $_.Trim().Trim('"') } | Where-Object { $_ -like '*.a' })
    if (-not (Test-Path -LiteralPath $Neg.EmptyArchive) -or @($inputs | Where-Object { Test-SamePath $_ $Neg.EmptyArchive }).Count -ne 1) {
        $bad.Add("NEG_INPUT_MISSING: $($Neg.EmptyArchive) is not a link input")
    }
    if (@($inputs | Where-Object { Test-SamePath $_ $Neg.RealArchive }).Count) { $bad.Add("NEG_REAL_ARCHIVE_LINKED: $($Neg.RealArchive)") }
    $entries = @(Get-TableEntries $Neg.TableText $Stem)
    $missing = @($Expected | Where-Object { $entries -notcontains $_ })
    if ($entries.Count -eq 0 -or $missing.Count) { $bad.Add("NEG_IMPORTS_ABSENT: $Stem table lacks [$($missing -join ', ')]") }
    $undefined = @([regex]::Matches($Neg.Log, 'wasm-ld\s*:\s*error\s*:[^\r\n]*?undefined symbol:\s*(\w+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
    $production = @($undefined | Where-Object { $Expected -contains $_ -and $entries -contains $_ })
    if ($production.Count -eq 0) { $bad.Add("NEG_NO_PRODUCTION_UNDEFINED: undefined [$($undefined -join ', ')]") }
    , $bad
}

# Same-stem empty-archive control: a fresh copy of the fixture whose only change is the Rust
# archive path, pointing at a valid zero-member archive with the same basename.
function Invoke-NegativeLink([string]$Dir, $Archive, $Link, $Pins, [string]$Hook) {
    $negDir = Join-Path $Dir 'negative'
    $emptyDir = Join-Path $Dir 'negative-archive'
    if (Test-Path -LiteralPath $emptyDir) { Remove-Item -LiteralPath $emptyDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $emptyDir | Out-Null
    $empty = Join-Path $emptyDir "$Stem.a"
    $ar = Join-Path $Pins.tools.LlvmRoot $(if ($IsWindows) { 'llvm-ar.exe' } else { 'llvm-ar' })
    $mk = Invoke-Step $ar @('rcs', $empty) $null
    if ($mk.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $empty)) { throw "NEG_ARCHIVE_CREATE_FAILED (exit $($mk.ExitCode))" }
    $list = Invoke-Step $ar @('t', $empty) $null
    $members = @($list.Stdout -split "`r?`n" | Where-Object { $_.Trim() })
    if ($list.ExitCode -ne 0 -or $members.Count -ne 0) { throw "NEG_ARCHIVE_NOT_EMPTY: exit $($list.ExitCode), $($members.Count) members" }
    $emptySha = Get-Sha256 $empty
    if ($emptySha -eq (Get-Sha256 $Archive.path)) { throw 'NEG_ARCHIVE_SAME_DIGEST' }
    $pub = Publish-Fixture $negDir $empty $Hook (Join-Path $Dir 'negative-publish.log')
    $neg = [ordered]@{
        ExitCode = $pub.ExitCode; Log = $pub.Log; Trace = $pub.Trace; EmptyArchive = $empty; RealArchive = $Archive.path
        RspLines = if (Test-Path -LiteralPath $pub.Rsp) { @(Get-Content -LiteralPath $pub.Rsp) } else { @() }
        TableText = if (Test-Path -LiteralPath $pub.Table) { Get-Content -LiteralPath $pub.Table -Raw } else { '' }
    }
    $bad = Test-NegativeLink $neg $Link.table_entries
    if ($bad.Count) { throw "NEGATIVE_LINK: $($bad -join '; ')" }
    $meta = Get-PinMetadata
    $meta.EmccTrace = $pub.Trace
    $toolBad = Test-MonoToolchain $meta $Pins
    if ($toolBad.Count) { throw "NEGATIVE_LINK_TOOLCHAIN: $($toolBad -join '; ')" }
    $symbol = ([regex]::Match($pub.Log, 'wasm-ld\s*:\s*error\s*:[^\r\n]*?undefined symbol:\s*(uno_\w+)')).Groups[1].Value
    $diag = @($pub.Log -split "`r?`n" | Where-Object { $_ -match 'wasm-ld\s*:\s*error\s*:.*undefined symbol' } | ForEach-Object { $_.Trim() } | Sort-Object -Unique)
    [ordered]@{ exit_code = $pub.ExitCode; symbol = $symbol; empty_sha256 = $emptySha; members = 0; emcc = @($pub.Trace)
                table_entries = @(Get-TableEntries $neg.TableText $Stem); diagnostics = $diag }
}

# ---------------------------------------------------------------------------------------------
# Offline: LinkEvidence
# ---------------------------------------------------------------------------------------------

function Invoke-LinkEvidence {
    $dir = Join-Path $Repo 'target/wasm-dotnet/offline/link'
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $empty = Join-Path $dir "negative/$Stem.a"
    $real = Join-Path $dir "cargo/$Stem.a"
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $empty), (Split-Path -Parent $real) | Out-Null
    [IO.File]::WriteAllText($empty, "!<arch>`n")
    [IO.File]::WriteAllText($real, "!<arch>`nreal")
    $entries = @('uno_api_fingerprint', 'uno_init', 'uno_post')
    $table = "static PinvokeImport ${Stem}_imports [] = {`n" + (($entries | ForEach-Object { "    {`"$_`", $_}, // Host" }) -join "`n") + "`n    {NULL, NULL}`n};`n"
    $good = [ordered]@{
        ExitCode = 1; Trace = @('/sdk/packs/x/11.0.0/tools/emscripten/emcc')
        Log = "  _BrowserWasmLinkDotNet:`n    Linking with emcc with -O2. This may take a while ...`n" +
              "wasm-ld: error: pinvoke-table.o: undefined symbol: uno_api_fingerprint`nemcc: error: '/sdk/wasm-ld' failed (returned 1)`n"
        RspLines = @("`"$empty`"", '"/sdk/libSkiaSharp.a"'); TableText = $table; EmptyArchive = $empty; RealArchive = $real
    }
    function Copy-Record($r) { $c = [ordered]@{}; foreach ($k in $r.Keys) { $c[$k] = $r[$k] }; $c }
    $controls = @(
        @{ Name = 'absent-imports'; Want = 'NEG_IMPORTS_ABSENT'; Edit = { param($r) $r.TableText = 'static PinvokeImport libSkiaSharp_imports [] = { {NULL, NULL} };' } }
        @{ Name = 'missing-file'; Want = 'NEG_INPUT_MISSING'; Only = $true; Edit = { param($r) $r.EmptyArchive = Join-Path $dir "gone/$Stem.a"; $r.RspLines = @("`"$($r.EmptyArchive)`"") } }
        @{ Name = 'unrelated-undefined'; Want = 'NEG_NO_PRODUCTION_UNDEFINED'; Only = $true; Edit = {
            param($r) $r.Log = $r.Log.Replace('undefined symbol: uno_api_fingerprint', 'undefined symbol: emwgpuDelete') } }
        @{ Name = 'successful-relink'; Want = 'NEG_RELINK_SUCCEEDED'; Edit = {
            param($r) $r.ExitCode = 0; $r.Log = "  _BrowserWasmLinkDotNet:`n    Linking with emcc with -O2.`n" } }
        @{ Name = 'real-archive-linked'; Want = 'NEG_REAL_ARCHIVE_LINKED'; Only = $true; Edit = { param($r) $r.RspLines = @($r.RspLines) + "`"$real`"" } }
    )
    $assertions = 0
    $accepted = Test-NegativeLink $good $entries
    if ($accepted.Count) { throw "LINK_EVIDENCE: valid control trace rejected: $($accepted -join '; ')" }
    Write-Host 'LINK_EVIDENCE control=valid-trace accepted'
    $assertions++
    foreach ($c in $controls) {
        $r = Copy-Record $good
        & $c.Edit $r
        $reasons = [string[]](Test-NegativeLink $r $entries)
        $hit = @($reasons | Where-Object { $_ -like "$($c.Want):*" }).Count -gt 0
        $other = @($reasons | Where-Object { $_ -notlike "$($c.Want):*" })
        Write-Host "LINK_EVIDENCE control=$($c.Name) reasons=[$($reasons -join '; ')]"
        if (-not $hit) { throw "LINK_EVIDENCE: $($c.Name) not rejected for $($c.Want)" }
        if ($c['Only'] -and $other.Count) { throw "LINK_EVIDENCE: $($c.Name) rejected for extra reasons: $($other -join '; ')" }
        $assertions++
    }
    # Table parser control: entries come only from the stem's own block.
    $parsed = @(Get-TableEntries ($table + 'static PinvokeImport libSkiaSharp_imports [] = { {"sk_x", sk_x}, };') $Stem)
    if (($parsed -join ',') -ne ($entries -join ',')) { throw "LINK_EVIDENCE: table parser read [$($parsed -join ',')]" }
    $assertions++
    Remove-Item -LiteralPath $dir -Recurse -Force
    Write-Host "LINK_EVIDENCE_OK assertions=$assertions"
}

function Invoke-Real {
    $dir = Join-Path $Repo "target/wasm-dotnet/$($Case.ToLowerInvariant())"
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $log = Join-Path $dir 'check.log'
    "== check-dotnet $Case $(Get-Date -Format o) ==" | Set-Content -LiteralPath $log
    $revision = (git -C $Repo rev-parse HEAD).Trim()
    $dirty = [bool](git -C $Repo status --porcelain --untracked-files=no)

    $pins = Get-Pins $log
    $script:PinnedNode = $pins.tools.Node
    $archive = Build-Staticlib $dir $pins $log
    "ARCHIVE $($archive.path) sha256=$($archive.sha256) uno_exports=$($archive.uno_exports)" | Tee-Object -FilePath $log -Append | Write-Host

    $hook = New-TraceHook $dir
    $pub = Publish-Fixture (Join-Path $dir 'positive') $archive.path $hook (Join-Path $dir 'positive-publish.log')
    $link = Test-PositiveLink $pub $archive.path
    # Provenance of the restored package that supplied the linked archive (T-10-SC).
    $pkgDir = $link.skia
    while ($pkgDir -and (Split-Path -Leaf $pkgDir) -ne $Skia.Version) { $pkgDir = Split-Path -Parent $pkgDir }
    $nupkg = if ($pkgDir) { Join-Path $pkgDir "$($Skia.Id).$($Skia.Version).nupkg" } else { $null }
    if (-not $nupkg -or -not (Test-Path -LiteralPath $nupkg)) { throw "SKIA_NUPKG_MISSING: no nupkg above $($link.skia)" }
    $dotnet = (Get-Command dotnet -CommandType Application | Select-Object -First 1).Source
    $verify = Invoke-Step $dotnet @('nuget', 'verify', '--all', $nupkg) $log
    if ($verify.ExitCode -ne 0) { throw "NUPKG_SIGNATURE_REJECTED: $nupkg (exit $($verify.ExitCode))" }
    $meta = Get-PinMetadata
    $meta.EmccTrace = $pub.Trace
    $toolBad = Test-MonoToolchain $meta $pins
    if ($toolBad.Count) { throw "MONO_TOOLCHAIN: $($toolBad -join '; ')" }
    "RELINK_OK native=$(Split-Path -Leaf $link.native) bytes=$($link.native_bytes) emcc=$($pub.Trace[0]) table=[$($link.table_entries -join ',')]" |
        Tee-Object -FilePath $log -Append | Write-Host

    $root = Join-Path $pub.Out 'wwwroot'
    $positive = Invoke-Page $root 'run=positive' (Join-Path $dir 'browser-positive.log')
    Assert-Markers $positive @('FINGERPRINT_OK', 'SKIA_OK', 'EXIT=0', 'DONE') @('FINGERPRINT_MISMATCH', 'ERROR=*', 'EXPECT_OVERRIDE', 'SKIA_FAIL*')
    $fp = ([regex]::Match($positive.result, 'FINGERPRINT=(0x[0-9a-f]{16})')).Groups[1].Value
    $headerFp = ([regex]::Match((Get-Content -LiteralPath (Join-Path $Repo 'bindings/c/uno.h') -Raw), '#define UNO_API_FINGERPRINT (0x[0-9a-fA-F]{16})ULL')).Groups[1].Value.ToLowerInvariant()
    if (-not $fp -or $fp -ne $headerFp) { throw "FINGERPRINT: page reported '$fp', uno.h has '$headerFp'" }
    # Wrong-value control: same module, expected value forced to differ in one bit.
    $wrong = '{0:x16}' -f ([Convert]::ToUInt64($headerFp.Substring(2), 16) -bxor 1)
    $mismatch = Invoke-Page $root "run=mismatch&expect=$wrong" (Join-Path $dir 'browser-mismatch.log')
    Assert-Markers $mismatch @('EXPECT_OVERRIDE', 'FINGERPRINT_MISMATCH', 'EXIT=3', 'DONE') @('FINGERPRINT_OK', 'EXIT=0', 'ERROR=*')
    "BROWSER_OK fingerprint=$fp chrome=$($positive.chrome) mismatch_control=rejected" | Tee-Object -FilePath $log -Append | Write-Host

    $contract = $null; $scan = $null; $negative = $null
    if ($Case -ne 'Fingerprint') {
        $contract = Test-ContractMarkers $positive
        "CONTRACT_OK $($contract | ConvertTo-Json -Compress)" | Tee-Object -FilePath $log -Append | Write-Host
        $scan = Test-EhScan $pins $archive.path $link.native $dir
        "EH_SCAN_OK $($scan | ConvertTo-Json -Compress -Depth 4)" | Tee-Object -FilePath $log -Append | Write-Host
        $negative = Invoke-NegativeLink $dir $archive $link $pins $hook
        "NEGATIVE_LINK_OK symbol=$($negative.symbol) empty_sha256=$($negative.empty_sha256)" | Tee-Object -FilePath $log -Append | Write-Host
    }

    $report = [ordered]@{
        schema = 1; case = $Case; revision = $revision; dirty = $dirty
        elapsed_s = [math]::Round(((Get-Date) - $Started).TotalSeconds, 1)
        tools = [ordered]@{ sdk = $meta.Sdk; workload_set = $meta.WorkloadSet; pack = "$($meta.PackId)/$($meta.PackVersion)"
                            revision = $meta.Revision; emcc = @($pub.Trace); nightly = $Pin.Nightly; chrome = $positive.chrome
                            node = (& $script:PinnedNode --version) }
        archive = $archive; relink = $link; fingerprint = $fp
        browser = [ordered]@{ positive = $positive; mismatch = $mismatch }
        contract = $contract; eh_scan = $scan; negative_link = $negative
    }
    $reportPath = Join-Path $dir 'report.json'
    Write-Evidence $reportPath $report
    if ($Case -eq 'All') {
        # The same validator ReportEvidence exercises, applied to this run's report as written.
        $bad = Test-Report (Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json -AsHashtable) $revision
        if ($bad.Count) { throw "REPORT_REJECTED: $($bad -join '; ')" }
        "REPORT_OK $reportPath" | Tee-Object -FilePath $log -Append | Write-Host
    }
    "CHECK_DOTNET_OK case=$Case revision=$revision elapsed_s=$($report.elapsed_s) report=$reportPath" |
        Tee-Object -FilePath $log -Append | Write-Host
}

# ---------------------------------------------------------------------------------------------
# Report validation (ReportEvidence offline, then the real -Case All report)
# ---------------------------------------------------------------------------------------------

# Production report (hashtable) -> reasons (empty = complete). Every SC4 record must be present.
function Test-Report($Report, [string]$Revision) {
    $bad = [Collections.Generic.List[string]]::new()
    $get = { param($path) $o = $Report; foreach ($k in $path -split '\.') { if ($o -is [Collections.IDictionary] -and $o.Contains($k)) { $o = $o[$k] } else { return $null } }; $o }
    if ((& $get 'revision') -ne $Revision) { $bad.Add("REPORT_REVISION_MISMATCH: $(& $get 'revision') != $Revision") }
    if ((& $get 'relink.relink_ran') -ne $true -or -not (& $get 'relink.native_sha256') -or @(& $get 'tools.emcc' | Where-Object { $_ }).Count -eq 0) {
        $bad.Add('REPORT_RELINK_MISSING: no fresh relink record')
    }
    if (-not (& $get 'archive.sha256') -or -not (& $get 'relink.skia_sha256')) { $bad.Add('REPORT_ARCHIVE_MISSING: archive or Skia identity absent') }
    $positive = @(& $get 'browser.positive.markers'); $mismatch = @(& $get 'browser.mismatch.markers')
    if ($positive -notcontains 'FINGERPRINT_OK' -or $mismatch -notcontains 'FINGERPRINT_MISMATCH') { $bad.Add('REPORT_BROWSER_MISSING: fingerprint markers absent') }
    if ((& $get 'contract.post_wakes') -ne '1' -or (& $get 'contract.work_after_pump') -ne '1' -or (& $get 'contract.release_after_pump') -ne '-5') {
        $bad.Add('REPORT_CALLBACK_MISSING: wake, work or stale-handle record absent')
    }
    foreach ($k in 'archive_calls', 'final_calls') { if (-not ((& $get "eh_scan.$k") -gt 0)) { $bad.Add("REPORT_SCANNER_MISSING: eh_scan.$k") } }
    if ((& $get 'eh_scan.rust_eh') -ne 0 -or (& $get 'eh_scan.final_legacy_eh') -ne 0) { $bad.Add('REPORT_SCANNER_MISSING: EH counts absent or nonzero') }
    $symbol = & $get 'negative_link.symbol'
    if (-not $symbol -or $symbol -notmatch '^uno_\w+$' -or (& $get 'negative_link.exit_code') -eq 0 -or -not (& $get 'negative_link.empty_sha256')) {
        $bad.Add('REPORT_NEGATIVE_LINK_MISSING: no unresolved production symbol record')
    }
    , $bad
}

function Invoke-ReportEvidence {
    $rev = 'a' * 40
    $good = @{
        revision = $rev
        tools = @{ emcc = @('/sdk/packs/x/11.0.0/tools/emscripten/emcc') }
        archive = @{ sha256 = 'b' * 64 }
        relink = @{ relink_ran = $true; native_sha256 = 'c' * 64; skia_sha256 = $Skia.Sha256 }
        browser = @{ positive = @{ markers = @('FINGERPRINT_OK', 'CONTRACT_OK', 'EXIT=0', 'DONE') }
                     mismatch = @{ markers = @('FINGERPRINT_MISMATCH', 'EXIT=3', 'DONE') } }
        contract = @{ post_wakes = '1'; work_after_pump = '1'; release_after_pump = '-5' }
        eh_scan = @{ archive_calls = 100; final_calls = 200; rust_eh = 0; final_legacy_eh = 0; final_exnref = 3 }
        negative_link = @{ symbol = 'uno_api_fingerprint'; exit_code = 1; empty_sha256 = 'd' * 64 }
    }
    $clone = { param($o) $o | ConvertTo-Json -Depth 10 | ConvertFrom-Json -AsHashtable }
    $controls = @(
        @{ Name = 'missing-relink-marker'; Want = 'REPORT_RELINK_MISSING'; Edit = { param($r) $r.relink.Remove('relink_ran') } }
        @{ Name = 'missing-callback'; Want = 'REPORT_CALLBACK_MISSING'; Edit = { param($r) $r.contract.Remove('work_after_pump') } }
        @{ Name = 'missing-scanner-count'; Want = 'REPORT_SCANNER_MISSING'; Edit = { param($r) $r.eh_scan.Remove('final_calls') } }
        @{ Name = 'missing-negative-link'; Want = 'REPORT_NEGATIVE_LINK_MISSING'; Edit = { param($r) $r.Remove('negative_link') } }
        @{ Name = 'mismatched-revision'; Want = 'REPORT_REVISION_MISMATCH'; Edit = { param($r) $r.revision = 'e' * 40 } }
    )
    $assertions = 0
    $accepted = Test-Report (& $clone $good) $rev
    if ($accepted.Count) { throw "REPORT_EVIDENCE: complete report rejected: $($accepted -join '; ')" }
    Write-Host 'REPORT_EVIDENCE control=complete accepted'
    $assertions++
    foreach ($c in $controls) {
        $r = & $clone $good
        & $c.Edit $r
        $reasons = [string[]](Test-Report $r $rev)
        Write-Host "REPORT_EVIDENCE control=$($c.Name) reasons=[$($reasons -join '; ')]"
        if ($reasons.Count -ne 1 -or $reasons[0] -notlike "$($c.Want):*") { throw "REPORT_EVIDENCE: $($c.Name) not rejected for $($c.Want) alone" }
        $assertions++
    }
    Write-Host "REPORT_EVIDENCE_OK assertions=$assertions"
}

# ---------------------------------------------------------------------------------------------
# Spike: SPIKE-02 unchanged in a disposable checkout, with the same pin and link-time driver checks
# ---------------------------------------------------------------------------------------------

function Invoke-Spike {
    $dir = Join-Path $Repo 'target/wasm-dotnet/spike'
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $log = Join-Path $dir 'check.log'
    "== check-dotnet Spike $(Get-Date -Format o) ==" | Set-Content -LiteralPath $log
    $revision = (git -C $Repo rev-parse HEAD).Trim()
    $pins = Get-Pins $log
    $hook = New-TraceHook $dir
    $trace = Join-Path $dir 'emcc-trace.txt'
    $spike = Join-Path $Repo 'spikes/s02-dotnet-wasm'
    $pwsh = (Get-Process -Id $PID).Path
    # MSBuild reads environment variables as properties, so the hook reaches the spike's own
    # `dotnet publish` without editing it. The pinned Node pack goes first on PATH for serve.mjs.
    $sep = [IO.Path]::PathSeparator
    $r = Invoke-Step $pwsh @('-NoProfile', '-File', (Join-Path $spike 'run.ps1')) (Join-Path $dir 'run-stdout.log') @{
        CustomAfterMicrosoftCommonTargets = $hook; UnoEmccTraceFile = $trace
        PATH = "$(Split-Path -Parent $pins.tools.Node)$sep$env:PATH"
    } -WorkDir $spike
    $runLog = Join-Path $spike 'evidence/run.log'
    if (-not (Test-Path -LiteralPath $runLog) -or (Get-Item -LiteralPath $runLog).LastWriteTime -lt $Started) { throw "SPIKE_LOG_STALE: $runLog" }
    Copy-Item -LiteralPath $runLog -Destination $dir
    $text = Get-Content -LiteralPath $runLog -Raw
    $need = @('RELINK_RAN=yes', 'LINK_HAS_LIBUNO_SPIKE=yes', 'RUST_EH_COUNT=0 ', 'legacy(try+catch+delegate+rethrow)=0',
              '[mono] DONE', '[mono-panic] PANIC_CALL', '[mono-panic] PANIC_TRAPPED=', 'RESULT=PASS')
    $missing = @($need | Where-Object { -not $text.Contains($_) })
    if ($r.ExitCode -ne 0 -or $missing.Count) { throw "SPIKE_FAILED (exit $($r.ExitCode)) missing [$($missing -join ', ')]; see $runLog" }
    $meta = Get-PinMetadata
    $meta.EmccTrace = if (Test-Path -LiteralPath $trace) { @(Get-Content -LiteralPath $trace) } else { @() }
    $toolBad = Test-MonoToolchain $meta $pins
    if ($toolBad.Count) { throw "SPIKE_TOOLCHAIN: $($toolBad -join '; ')" }
    $coreclr = ([regex]::Match($text, '(?m)^CoreCLR RESULT=.*$')).Value
    Write-Evidence (Join-Path $dir 'report.json') ([ordered]@{
        schema = 1; case = 'Spike'; revision = $revision; emcc = $meta.EmccTrace; pack = "$($meta.PackId)/$($meta.PackVersion)"
        revision_pack = $meta.Revision; panic = ([regex]::Match($text, '(?m)^\[mono-panic\] PANIC_TRAPPED=.*$')).Value
        coreclr_diagnostic = $coreclr; elapsed_s = [math]::Round(((Get-Date) - $Started).TotalSeconds, 1) })
    "SPIKE_OK revision=$revision emcc=$($meta.EmccTrace[0]) panic=trapped $coreclr" | Tee-Object -FilePath $log -Append | Write-Host
}

switch ($Case) {
    'PinsEvidence' { Invoke-PinsEvidence }
    'LinkEvidence' { Invoke-LinkEvidence }
    'ReportEvidence' { Invoke-ReportEvidence }
    'Fingerprint' { Invoke-Real }
    'Contract' { Invoke-Real }
    'All' {
        # Offline controls first (no build, download or browser), then one shared fresh build.
        Invoke-PinsEvidence
        Invoke-LinkEvidence
        Invoke-ReportEvidence
        Invoke-Real
    }
    'Spike' { Invoke-Spike }
}

#!/usr/bin/env pwsh
# SPIKE-02: build the Rust staticlib, relink it with libSkiaSharp.a into a net11.0 browser-wasm app
# (dotnet publish), record the relink/wasm-opt and EH facts, and run the page in headless Chrome.
# Runs on Windows and Linux (CI). Every Program Files path below is a tool being invoked, never an
# output target; all outputs go under target/ and evidence/.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$evidence = Join-Path $PSScriptRoot 'evidence'
New-Item -ItemType Directory -Force -Path $evidence | Out-Null
$log = Join-Path $evidence 'run.log'
"== s02-dotnet-wasm $(Get-Date -Format o) on $([System.Runtime.InteropServices.RuntimeInformation]::OSDescription) ==" | Set-Content $log
function Log($m) { foreach ($l in @($m)) { Add-Content -Path $log -Value $l; Write-Host $l } }
$env:CARGO_TERM_COLOR = 'never'
function Fail($m) { Log $m; Log 'RESULT=FAIL'; exit 1 }

$work = Join-Path $PSScriptRoot 'target'
$exe = if ($IsWindows) { '.exe' } else { '' }

# Tools: Chrome from $env:CHROME, the Windows install, or PATH (ubuntu runners ship google-chrome).
$chrome = $env:CHROME
if (-not $chrome) {
    $win = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
    if ($IsWindows -and (Test-Path $win)) { $chrome = $win }
    else { $chrome = (Get-Command google-chrome, google-chrome-stable, chromium -ErrorAction SilentlyContinue | Select-Object -First 1).Source }
}
if (-not $chrome) { Fail 'CHROME NOT FOUND (set $env:CHROME)' }

Log '== toolchain =='
Log "rustc: $(& rustc --version)"
Log "dotnet: $(& dotnet --version)"
& dotnet workload list 2>&1 | Select-String 'wasm' | ForEach-Object { Log "workload: $($_.Line.Trim())" }
Log "node: $(& node --version)"

Log '== cargo build --release (staticlib, -Zbuild-std, panic=abort) =='
Log (& cargo build --release 2>&1 | ForEach-Object { "$_" })
if ($LASTEXITCODE -ne 0) { Fail 'CARGO BUILD FAILED' }
$staticlib = Join-Path $work 'wasm32-unknown-emscripten/release/libuno_spike.a'
if (-not (Test-Path $staticlib)) { Fail "MISSING $staticlib" }

# Publish once per runtime. Returns the wwwroot path; the full MSBuild log stays in target/.
function Publish($name, [string[]] $extra) {
    $out = Join-Path $work "publish-$name"
    $plog = Join-Path $work "publish-$name.log"
    # Clean host/obj and host/bin (generated) so the native relink always runs and is logged.
    Remove-Item (Join-Path $PSScriptRoot 'host/obj'), (Join-Path $PSScriptRoot 'host/bin'), $out -Recurse -Force -ErrorAction SilentlyContinue
    & dotnet publish host -c Release -o $out -v:n @extra *> $plog
    $code = $LASTEXITCODE
    Log "PUBLISH_EXIT[$name]=$code (full log: target/publish-$name.log)"
    $text = Get-Content $plog -Raw
    if ($code -ne 0) {
        Select-String -Path $plog -Pattern 'error (MSB|CS)\d+|: error :' | Select-Object -ExpandProperty Line -Unique -First 6 |
            ForEach-Object { $l = $_.Trim(); Log $(if ($l.Length -gt 600) { $l.Substring(0, 600) + ' ...' } else { $l }) }
    }
    return @{ Code = $code; Root = (Join-Path $out 'wwwroot'); Log = $text }
}

# Drive one page load; returns the driver output.
function RunPage($root, $page, $port) {
    $out = & node serve.mjs $root $port --chrome $chrome --page $page 2>&1
    $out | ForEach-Object { Log "  $_" }
    return ($out -join "`n")
}

# Markers each page must (and must not) show.
$required = 'ADD=5', 'INIT=0', 'CALLBACK=OK', 'ALLOC_SUM=2016', 'FREE=0', 'ALLOC_LIVE=0', 'DOUBLE_FREE=-1', 'SKIA=1', 'DONE'
function Check($label, $text, [string[]] $want, [string[]] $forbid) {
    $res = ([regex]::Match($text, '(?m)^RESULT: (.*)$')).Groups[1].Value
    $missing = @($want | Where-Object { -not $res.Contains($_) })
    $present = @($forbid | Where-Object { $res.Contains($_) })
    foreach ($w in $want) { if ($res.Contains($w)) { Log "[$label] $w" } }
    if ($missing) { Log "[$label] MISSING: $($missing -join ', ')" }
    if ($present) { Log "[$label] UNEXPECTED: $($present -join ', ')" }
    return (-not $missing) -and (-not $present)
}

Log '== dotnet publish (Mono, default runtime) =='
$mono = Publish 'mono' @()
if ($mono.Code -ne 0) { Fail 'MONO PUBLISH FAILED' }

# Relink facts (dotnet/runtime #132858): did the native relink and wasm-opt run, and with what.
# The pack is located from the SDK's own compile line, so Windows and Linux (CI) resolve the same way.
$m = [regex]::Match($mono.Log, 'Compiling native assets with (.+?)[\\/]Sdk[\\/]\.\.[\\/]tools[\\/]emscripten[\\/]emcc')
if (-not $m.Success) { Fail 'COULD NOT LOCATE the Emscripten pack in the publish log' }
$packBin = Join-Path $m.Groups[1].Value 'tools/bin'
$emDir = Join-Path $packBin '../emscripten'
Log '== relink and toolchain facts =='
Log "EMSCRIPTEN_PACK_BIN=$packBin"
Log "emscripten-version.txt=$((Get-Content (Join-Path $emDir 'emscripten-version.txt') -Raw).Trim())"
Log "emscripten-revision.txt=$((Get-Content (Join-Path $emDir 'emscripten-revision.txt') -Raw).Trim())"
Log "clang: $(& (Join-Path $packBin "clang$exe") --version | Select-Object -First 1)"
$wasmOptVersion = (& (Join-Path $packBin "wasm-opt$exe") --version).Trim()
$relinkRan = $mono.Log -match '_BrowserWasmLinkDotNet:'
$emccOpt = ([regex]::Matches($mono.Log, 'wasm-opt["'']? --strip-target-features')).Count
$postOpt = $mono.Log -match '_RunWasmOptPostLink:'
Log "RELINK_RAN=$(if ($relinkRan) { 'yes' } else { 'no' }) (_BrowserWasmLinkDotNet)"
Log "WASM_OPT=$wasmOptVersion; emcc post-link invocations=$emccOpt; SDK _RunWasmOptPostLink=$(if ($postOpt) { 'yes' } else { 'no' }); relink exit status=$($mono.Code) (#132858 --enable-bulk-memory-opt: $(if ($mono.Log -match 'enable-bulk-memory-opt') { 'passed to wasm-opt, accepted' } else { 'not passed' }))"
$linkLine = ($mono.Log -split "`n" | Where-Object { $_ -match 'wasm-ld' } | Select-Object -First 1)
Log "LINK_HAS_LIBUNO_SPIKE=$(if ($linkLine -match 'libuno_spike\.a') { 'yes' } else { 'no' }) LINK_HAS_LIBSKIASHARP=$(if ($linkLine -match '([^ ''"]+libSkiaSharp\.a)') { $Matches[1] } else { 'no' })"
if (-not $relinkRan) { Fail 'RELINK DID NOT RUN' }

# EH instructions: over the Rust staticlib, and over the final dotnet.native.wasm.
$objdump = Join-Path $packBin "llvm-objdump$exe"
# Returns @{ Eh = <ordered op counts>; Calls = <call count> }. Calls is the scanner's control: if the
# objdump format ever stops matching, Calls drops to 0 and the run fails instead of reporting a false 0.
function EhCounts($file) {
    $dis = Join-Path $work 'objdump.txt'
    & $objdump -d $file 2>$null | Set-Content $dis
    $text = [IO.File]::ReadAllText($dis)
    # llvm-objdump prints "<addr>: <bytes> <TAB><mnemonic>"; match the mnemonic after the tab.
    $count = { param($op) [regex]::Matches($text, "\t$op(?=\s|$)").Count }
    $eh = [ordered]@{}
    foreach ($op in 'try_table', 'throw_ref', 'try', 'catch', 'catch_all', 'delegate', 'rethrow', 'throw') { $eh[$op] = & $count $op }
    return @{ Eh = $eh; Calls = (& $count 'call') }
}
function Fmt($c) { ($c.Eh.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' ' }
$rust = EhCounts $staticlib
if ($rust.Calls -eq 0) { Fail "EH SCANNER CONTROL FAILED: 0 call instructions found in $staticlib" }
Log "RUST_EH_COUNT=$(($rust.Eh.Values | Measure-Object -Sum).Sum) ($(Fmt $rust); control call=$($rust.Calls))"
$native = Get-ChildItem (Join-Path $mono.Root '_framework') -Filter 'dotnet.native*.wasm' | Select-Object -First 1
$fin = EhCounts $native.FullName
$legacy = $fin.Eh['try'] + $fin.Eh['catch'] + $fin.Eh['delegate'] + $fin.Eh['rethrow']
$exnref = $fin.Eh['try_table'] + $fin.Eh['throw_ref']
Log "FINAL_WASM=$($native.Name) bytes=$($native.Length)"
Log "FINAL_EH=($(Fmt $fin); control call=$($fin.Calls)) exnref(try_table+throw_ref)=$exnref legacy(try+catch+delegate+rethrow)=$legacy"

Log '== headless Chrome: normal page (Mono) =='
$ok = Check 'mono' (RunPage $mono.Root '/' 8138) $required @('ERROR=')
Log '== headless Chrome: ?panic=1 (Mono) =='
$panicOk = Check 'mono-panic' (RunPage $mono.Root '/?panic=1' 8139) @('ADD=5', 'PANIC_CALL', 'PANIC_TRAPPED=') @('PANIC_RETURNED', 'DONE', 'ERROR=')
$ok = $ok -and $panicOk

# CoreCLR second: recorded, not blocking.
Log '== CoreCLR (-p:UseMonoRuntime=false), recorded only =='
$core = Publish 'coreclr' @('-p:UseMonoRuntime=false')
if ($core.Code -eq 0) {
    $coreOk = Check 'coreclr' (RunPage $core.Root '/' 8140) $required @('ERROR=')
    $corePanic = Check 'coreclr-panic' (RunPage $core.Root '/?panic=1' 8141) @('PANIC_TRAPPED=') @('PANIC_RETURNED', 'DONE')
    Log "CoreCLR RESULT=$(if ($coreOk -and $corePanic) { 'PASS' } else { 'FAIL' }) (not blocking)"
} else {
    Log 'CoreCLR RESULT=PUBLISH FAILED (not blocking)'
}

Log "RESULT=$(if ($ok) { 'PASS' } else { 'FAIL' })"
exit ([int](-not $ok))

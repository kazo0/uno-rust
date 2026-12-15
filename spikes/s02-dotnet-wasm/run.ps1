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
        Select-String -Path $plog -Pattern 'error' | Select-Object -First 20 | ForEach-Object { Log $_.Line.Trim() }
    }
    return @{ Code = $code; Root = (Join-Path $out 'wwwroot'); Log = $text }
}

# Drive one page load; returns the driver output.
function RunPage($root, $page, $port) {
    $out = & node serve.mjs $root $port --chrome $chrome --page $page 2>&1
    $out | ForEach-Object { Log "  $_" }
    return ($out -join "`n")
}

Log '== dotnet publish (Mono, default runtime) =='
$mono = Publish 'mono' @()
if ($mono.Code -ne 0) { Fail 'MONO PUBLISH FAILED' }

$page = RunPage $mono.Root '/' 8138
$ok = $page -match 'RESULT: .*ADD=5'
Log $(if ($page -match 'ADD=5') { 'ADD=5' } else { 'ADD MISSING' })

# EH instructions: over the Rust staticlib, and over the final dotnet.native.wasm.
$m = [regex]::Match($mono.Log, '"([^"]+[\\/]tools[\\/]bin[\\/])wasm-opt"')
if (-not $m.Success) { Fail 'COULD NOT LOCATE the Emscripten pack bin dir in the publish log' }
$packBin = $m.Groups[1].Value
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

Log "RESULT=$(if ($ok) { 'PASS' } else { 'FAIL' })"
exit ([int](-not $ok))

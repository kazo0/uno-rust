#!/usr/bin/env pwsh
# SPIKE-03: build the Rust emscripten module, count EH instructions in the Rust objects,
# serve it on loopback and drive it from requestAnimationFrame in headless Chrome.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$evidence = Join-Path $PSScriptRoot 'evidence'
New-Item -ItemType Directory -Force -Path $evidence | Out-Null
$log = Join-Path $evidence 'run.log'
"== s03-rust-wasm $(Get-Date -Format o) ==" | Set-Content $log

function Log($m) { $m | Tee-Object -FilePath $log -Append }

$pack = 'C:\Program Files\dotnet\packs'
$sdk = Join-Path $pack 'Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64\11.0.0\tools'
$objdump = Join-Path $sdk 'bin\llvm-objdump.exe'
$node = 'C:\Program Files\nodejs\node.exe'
$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$port = 8137
$releaseDir = Join-Path $PSScriptRoot 'target\wasm32-unknown-emscripten\release'
$wasm = Join-Path $releaseDir 's03_rust_wasm.wasm'

Log '== toolchain =='
Log (& rustc --version)
Log "emscripten-revision=$(Get-Content (Join-Path $sdk 'emscripten\emscripten-revision.txt') -Raw)"
Log (& (Join-Path $sdk 'bin\clang.exe') --version | Select-Object -First 1)

Log '== cargo build --release =='
& cargo build --release 2>&1 | Tee-Object -FilePath $log -Append
if ($LASTEXITCODE -ne 0) { Log 'BUILD FAILED'; exit 1 }

# EH instructions in the Rust objects (this crate + the build-std std/panic_abort rlibs).
# The crate's own object is not kept by the link step, so emit it explicitly.
$crateObj = Join-Path $PSScriptRoot 'target\s03-crate.o'
& cargo rustc --release -- --emit=obj=$crateObj 2>&1 | Tee-Object -FilePath $log -Append
if ($LASTEXITCODE -ne 0) { Log 'OBJECT EMIT FAILED'; exit 1 }

$eh = 0
$scanned = 0
$failed = @()
$objects = @(Get-Item $crateObj) + @(Get-ChildItem -Path $releaseDir -Recurse -File | Where-Object { $_.Extension -in '.o', '.rlib' })
foreach ($f in $objects) {
    $out = & $objdump -d $f.FullName 2>$null
    if ($LASTEXITCODE -ne 0 -or $null -eq $out) { $failed += $f.Name; continue }
    $scanned++
    $eh += [regex]::Matches(($out -join "`n"), '(?m)\|\s*(try_table|catch_all|throw_ref|rethrow|delegate|try)\b').Count
}
Log "RUST_EH_COUNT=$eh"
Log "EH_SCANNED_OBJECTS=$scanned EH_SCAN_FAILED=$($failed.Count)"

# Serve and drive from headless Chrome. `--dump-dom --virtual-time-budget` does not drive
# requestAnimationFrame in headless Chrome, so serve.mjs drives the page over the DevTools
# protocol in real time (see its header comment).
Log '== headless chrome run =='
$driverOut = & $node 'serve.mjs' "$port" --chrome $chrome --screenshots $evidence 2>&1 | Tee-Object -FilePath $log -Append
$text = ($driverOut -join "`n")
$m = [regex]::Match($text, 'FRAMES=(\d+)(?:\s+DISTINCT=(\d+))?')
$frames = if ($m.Success) { [int]$m.Groups[1].Value } else { -1 }
Log "FRAMES=$frames"
if (-not $m.Success) { Log "PAGE RESULT: $text" }

$ok = ($frames -ge 60) -and ($eh -eq 0) -and ($scanned -gt 0) -and (Test-Path $wasm)

Log "RESULT=$(if ($ok) { 'PASS' } else { 'FAIL' })"
exit ([int](-not $ok))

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

# libSkiaSharp.a: fetch and verify the nupkg into .cache/ when absent (T-01-06: verified, never executed).
$pkgUrl = 'https://api.nuget.org/v3-flatcontainer/skiasharp.nativeassets.webassembly/4.159.0/skiasharp.nativeassets.webassembly.4.159.0.nupkg'
$nugetDir = Join-Path $PSScriptRoot '.cache\nuget'
$nupkg = Join-Path $nugetDir 'skiasharp.nativeassets.webassembly.4.159.0.nupkg'
$skiaA = Join-Path $nugetDir 'skia-wasm-4.159.0\buildTransitive\netstandard1.0\libSkiaSharp.a\6.0.2\st,simd\libSkiaSharp.a'
if (-not (Test-Path $skiaA)) {
    New-Item -ItemType Directory -Force -Path $nugetDir | Out-Null
    Log '== download + verify SkiaSharp.NativeAssets.WebAssembly 4.159.0 =='
    Invoke-WebRequest $pkgUrl -OutFile $nupkg
    & dotnet nuget verify --all $nupkg 2>&1 | Tee-Object -FilePath $log -Append
    if ($LASTEXITCODE -ne 0) { Log 'NUPKG VERIFICATION FAILED'; exit 1 }
    $zip = "$nupkg.zip"
    Copy-Item $nupkg $zip -Force
    Expand-Archive $zip -DestinationPath (Join-Path $nugetDir 'skia-wasm-4.159.0') -Force
    Remove-Item $zip
}
if (-not (Test-Path $skiaA)) { Log "MISSING $skiaA"; exit 1 }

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
$calls = 0
$scanned = 0
$failed = @()
$objects = @(Get-Item $crateObj) + @(Get-ChildItem -Path $releaseDir -Recurse -File | Where-Object { $_.Extension -in '.o', '.rlib' })
foreach ($f in $objects) {
    $out = & $objdump -d $f.FullName 2>$null
    if ($LASTEXITCODE -ne 0 -or $null -eq $out) { $failed += $f.Name; continue }
    $scanned++
    # llvm-objdump prints "<addr>: <bytes>  <mnemonic> ..." — the mnemonic follows the
    # byte column, not a '|'. The original '(?m)\|\s*...' pattern never matched, so the
    # count was always 0 (found by SPIKE-02, which uses the same fixed form).
    $eh += [regex]::Matches(($out -join "`n"), '(?m)^\s*[0-9a-f]+:\s+(?:[0-9a-f]{2}\s+)+\s*(try_table|catch_all|throw_ref|rethrow|delegate|try)\b').Count
    $calls += [regex]::Matches(($out -join "`n"), '(?m)^\s*[0-9a-f]+:\s+(?:[0-9a-f]{2}\s+)+\s*call\b').Count
}
Log "RUST_EH_COUNT=$eh"
Log "EH_SCANNED_OBJECTS=$scanned EH_SCAN_FAILED=$($failed.Count) CALL_INSTRUCTIONS=$calls"
# Positive control: a scanner that sees no instructions at all proves nothing.
if ($calls -eq 0) { Log 'EH SCANNER MISS — no call instructions matched; refusing a 0 count'; exit 1 }

# Serve and drive from headless Chrome. `--dump-dom --virtual-time-budget` does not drive
# requestAnimationFrame in headless Chrome, so serve.mjs drives the page over the DevTools
# protocol in real time (see its header comment).
Log '== headless chrome run =='
$driverOut = & $node 'serve.mjs' "$port" --chrome $chrome --screenshots $evidence 2>&1 | Tee-Object -FilePath $log -Append
$text = ($driverOut -join "`n")
$m = [regex]::Match($text, 'FRAMES=(\d+)(?:\s+DISTINCT=(\d+))?')
$frames = if ($m.Success) { [int]$m.Groups[1].Value } else { -1 }
$distinct = if ($m.Success -and $m.Groups[2].Success) { [int]$m.Groups[2].Value } else { -1 }
Log "FRAMES=$frames"
Log "DISTINCT=$distinct"
if (-not $m.Success) { Log "PAGE RESULT: $text" }

# Module size, raw and gzip.
$raw = if (Test-Path $wasm) { (Get-Item $wasm).Length } else { 0 }
$gzip = 0
if ($raw -gt 0) {
    $gzip = [int](& $node -e "const z=require('zlib'),fs=require('fs');process.stdout.write(String(z.gzipSync(fs.readFileSync(process.argv[1]),{level:9}).length))" $wasm)
}
Log "WASM_BYTES=$raw"
Log "WASM_GZIP_BYTES=$gzip"

$shot1 = Join-Path $evidence 'screenshot-1.png'
$shot2 = Join-Path $evidence 'screenshot-2.png'
$shotsDiffer = (Test-Path $shot1) -and (Test-Path $shot2) -and
    ((Get-FileHash $shot1).Hash -ne (Get-FileHash $shot2).Hash)
Log "SCREENSHOTS_DIFFER=$(if ($shotsDiffer) { 'yes' } else { 'no' })"

$ok = ($frames -ge 60) -and ($distinct -ge 30) -and ($eh -eq 0) -and ($scanned -gt 0) -and
    ($raw -gt 0) -and ($gzip -gt 0) -and $shotsDiffer

Log "RESULT=$(if ($ok) { 'PASS' } else { 'FAIL' })"
exit ([int](-not $ok))

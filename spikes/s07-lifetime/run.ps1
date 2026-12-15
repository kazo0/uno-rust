# SPIKE-07: build the cdylib and the C# GC host, run every mode, record the log.
#   pwsh -File spikes/s07-lifetime/run.ps1
$ErrorActionPreference = 'Stop'
$spike = $PSScriptRoot
$root = (Resolve-Path "$spike/../..").Path
$proj = "$root/tools/oracles/gc-host"
$out = "$proj/bin/run"
$log = "$spike/evidence/gc-host.log"
New-Item -ItemType Directory -Force "$spike/evidence" | Out-Null

cargo build --release --manifest-path "$spike/Cargo.toml"
if ($LASTEXITCODE) { throw "cargo build failed" }
dotnet build $proj -c Release -o $out --nologo -v q
if ($LASTEXITCODE) { throw "dotnet build failed" }
Copy-Item "$spike/target/release/s07_lifetime.dll" $out -Force

$failed = 0
$lines = @("# SPIKE-07 gc-host evidence", "rustc: $(rustc -V)", "dotnet: $(dotnet --version)", "")
foreach ($mode in @('', '--no-hook', '--live-tree')) {
    $name = if ($mode) { $mode } else { 'positive' }
    $lines += "== $name =="
    $lines += & "$out/GcHost.exe" $mode 2>&1 | ForEach-Object { "$_" }
    $lines += "exit=$LASTEXITCODE"
    $lines += ""
    if ($LASTEXITCODE) { $failed++ }
}

if (Test-Path "$spike/tests") {
    $lines += "== cargo test =="
    $lines += & cargo test --manifest-path "$spike/Cargo.toml" 2>&1 | ForEach-Object { "$_" } |
        Where-Object { $_ -match '^(test |running|test result)' }
    $lines += "exit=$LASTEXITCODE"
    if ($LASTEXITCODE) { $failed++ }
}

$lines | Set-Content -Encoding utf8NoBOM $log
$lines | Write-Output
if ($failed) { Write-Error "$failed run(s) failed"; exit 1 }

# SPIKE-05: regenerate the oracle and diff the Rust harness against it.
#
#   pwsh -File spikes/s05-text/run.ps1
#
# Run from anywhere; paths are resolved from this script's location.

$ErrorActionPreference = 'Stop'

# Local toolchain gap (see TOOLCHAIN.md): this machine's VS 18 has only the
# onecore CRT libraries, so links need LIB pointing at them. Harmless when a
# normal LIB is already set or the path does not exist.
if (-not $env:LIB) {
    $onecore = 'C:\Program Files\Microsoft Visual Studio\18\Professional\VC\Tools\MSVC\14.51.36231\lib\onecore\x64'
    if (Test-Path $onecore) { $env:LIB = $onecore }
}

$spike = $PSScriptRoot
$root = Split-Path -Parent (Split-Path -Parent $spike)
Push-Location $root
try {
    Write-Host '== text oracle =='
    dotnet run --project tools/oracles/text-oracle -- spikes/s05-text/corpus spikes/s05-text/evidence/oracle.json
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host '== cargo test =='
    cargo test --manifest-path spikes/s05-text/Cargo.toml
    exit $LASTEXITCODE
}
finally {
    Pop-Location
}

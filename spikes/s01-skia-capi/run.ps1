# SPIKE-01 reproduction: fetch libSkiaSharp 4.159.0 (win-x64, or linux-x64 on Linux), verify the package signature,
# then draw the scene through the C API.
#   pwsh -File spikes/s01-skia-capi/run.ps1 [-Out PATH] [-Backend capi|skia-safe]
param(
    [string]$Out = "$PSScriptRoot/evidence/scene.png",
    [ValidateSet('capi', 'skia-safe')][string]$Backend = 'capi',
    [string]$Version = '4.159.0'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../..").Path
. (Join-Path $repo 'tools/fetch-skia.ps1') -Version $Version

$Out = [IO.Path]::GetFullPath($Out, (Get-Location).Path)
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$features = if ($Backend -eq 'skia-safe') { @('--features', 'skia-safe') } else { @() }
cargo run --release --manifest-path "$PSScriptRoot/Cargo.toml" @features -- --out $Out --backend $Backend
if ($LASTEXITCODE -ne 0) { throw "s01-skia-capi failed ($LASTEXITCODE)" }
if ((Split-Path $Out -Leaf) -ne 'tracer.png') {
    # Decode the output with sk_codec and require 1024x1024.
    cargo run -q --release --manifest-path "$PSScriptRoot/Cargo.toml" @features -- --check $Out
    if ($LASTEXITCODE -ne 0) { throw "size check failed for $Out" }
}

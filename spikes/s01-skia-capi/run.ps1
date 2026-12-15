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
$cache = Join-Path $repo '.cache/nuget'
New-Item -ItemType Directory -Force $cache | Out-Null

# Windows: win-x64 libSkiaSharp.dll. Linux (informational image-diff CI): linux-x64 libSkiaSharp.so.
if ($IsLinux) {
    $id = 'skiasharp.nativeassets.linux'; $entryPath = 'runtimes/linux-x64/native/libSkiaSharp.so'
} else {
    $id = 'skiasharp.nativeassets.win32'; $entryPath = 'runtimes/win-x64/native/libSkiaSharp.dll'
}
$nupkg = Join-Path $cache "$id.$Version.nupkg"
if (-not (Test-Path $nupkg)) {
    Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$id/$Version/$id.$Version.nupkg" -OutFile $nupkg
}
dotnet nuget verify --all $nupkg | Out-Null
if ($LASTEXITCODE -ne 0) { throw "signature check failed for $nupkg" }

$dll = Join-Path $cache "$id.$Version/$(Split-Path $entryPath -Leaf)"
if (-not (Test-Path $dll)) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    New-Item -ItemType Directory -Force (Split-Path $dll) | Out-Null
    $zip = [IO.Compression.ZipFile]::OpenRead($nupkg)
    try {
        $entry = $zip.GetEntry($entryPath)
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dll, $true)
    } finally { $zip.Dispose() }
}
$env:UNO_SKIA_LIB = $dll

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

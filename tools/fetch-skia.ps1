# Fetch and verify libSkiaSharp (win-x64, or linux-x64 on Linux) into .cache/nuget,
# print its absolute path and set UNO_SKIA_LIB. Shared by CI, tests and spikes/s01-skia-capi.
param(
    [string]$Version = '4.159.0'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/..").Path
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
$dll = [IO.Path]::GetFullPath($dll)
$env:UNO_SKIA_LIB = $dll
if ($env:GITHUB_ENV) { "UNO_SKIA_LIB=$dll" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8 }
Write-Output $dll

# Fetch and verify libSkiaSharp (win-x64, linux-x64, linux-arm64 or macOS) into .cache/nuget,
# print its absolute path and set UNO_SKIA_LIB. Shared by CI, tests and spikes/s01-skia-capi.
param(
    [string]$Version = '4.159.0'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/..").Path
$cache = Join-Path $repo '.cache/nuget'
New-Item -ItemType Directory -Force $cache | Out-Null

# `dotnet nuget verify` does not support macOS: there the SHA-256 of the package is compared.
$macSha256 = @{ '4.159.0' = '2d726cd3b7745f0d53ac7abd5c9013bac43292d7fde26b3683102b08c2006e8f' }

# Windows PowerShell 5 has neither $IsMacOS nor $IsLinux: unset means Windows.
$system = if ($IsMacOS) { 'macOS' } elseif ($IsLinux) { 'Linux' } else { 'Windows' }
$processor = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture
# The file goes to the path that `locate_library` in crates/uno-skia-sys/src/lib.rs reads.
switch ("$system $processor") {
    # The x64 library also on Arm64: it runs there with an x64 toolchain.
    { $_ -in 'Windows X64', 'Windows Arm64' } { $id = 'skiasharp.nativeassets.win32'; $entryPath = 'runtimes/win-x64/native/libSkiaSharp.dll' }
    'Linux X64' { $id = 'skiasharp.nativeassets.linux'; $entryPath = 'runtimes/linux-x64/native/libSkiaSharp.so' }
    'Linux Arm64' { $id = 'skiasharp.nativeassets.linux'; $entryPath = 'runtimes/linux-arm64/native/libSkiaSharp.so' }
    # One library for both processors.
    { $_ -in 'macOS X64', 'macOS Arm64' } { $id = 'skiasharp.nativeassets.macos'; $entryPath = 'runtimes/osx/native/libSkiaSharp.dylib' }
    default { throw "no libSkiaSharp is known for $system on $processor" }
}
if ($system -eq 'macOS' -and -not $macSha256[$Version]) {
    throw "no pinned SHA-256 for $id $Version; add it to `$macSha256 in $PSCommandPath"
}
$nupkg = Join-Path $cache "$id.$Version.nupkg"
if (-not (Test-Path $nupkg)) {
    Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$id/$Version/$id.$Version.nupkg" -OutFile $nupkg
}
if ($system -eq 'macOS') {
    $actual = (Get-FileHash -Algorithm SHA256 $nupkg).Hash
    if ($actual -ne $macSha256[$Version]) {
        Remove-Item $nupkg
        throw "SHA-256 of $nupkg is $actual, expected $($macSha256[$Version]); the package was deleted"
    }
} else {
    dotnet nuget verify --all $nupkg | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "signature check failed for $nupkg" }
}

$dll = Join-Path $cache "$id.$Version/$(Split-Path $entryPath -Leaf)"
Add-Type -AssemblyName System.IO.Compression.FileSystem
New-Item -ItemType Directory -Force (Split-Path $dll) | Out-Null
$zip = [IO.Compression.ZipFile]::OpenRead($nupkg)
try {
    $entry = $zip.GetEntry($entryPath)
    # x64 and arm64 Linux share this path, so a file that is there can be for the other processor.
    # The same file is not written again: Windows locks a library that is in use.
    if (-not (Test-Path $dll) -or (Get-FileHash $dll).Hash -ne (Get-FileHash -InputStream $entry.Open()).Hash) {
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dll, $true)
    }
} finally { $zip.Dispose() }
$dll = [IO.Path]::GetFullPath($dll)
$env:UNO_SKIA_LIB = $dll
if ($env:GITHUB_ENV) { "UNO_SKIA_LIB=$dll" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8 }
Write-Output $dll

#!/usr/bin/env pwsh
# Exports the pinned WinUI XamlOM sources (never the working tree, Pitfall 1), builds the
# extractor and writes api/sources/xamlom.json. The output is generated; never hand-edit it (D-02).
param(
    [string]$WinUI = $(if ($env:WINUI_REPO) { $env:WINUI_REPO } else { 'X:/src/microsoft-ui-xaml' }),
    [string]$Commit = '14364e6c',
    [string]$Out = 'api/sources/xamlom.json'
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
if (-not [System.IO.Path]::IsPathRooted($Out)) { $Out = Join-Path $root $Out }

function Fail($m) { Write-Error $m; exit 1 }

# 1. The commit must exist in the WinUI clone (T-02-15).
$kind = & git -C $WinUI cat-file -t $Commit 2>$null
if ($LASTEXITCODE -ne 0 -or $kind -ne 'commit') {
    Fail "WinUI commit $Commit not found in $WinUI (git cat-file -t said '$kind')"
}

# 2. Export the pinned tree into a clean .cache dir. The clone's working tree is 1.8-stable
#    and must never be read while citing 14364e6c.
$export = Join-Path $root ".cache/xamlom-$Commit"
if (Test-Path $export) { Remove-Item $export -Recurse -Force }
New-Item -ItemType Directory -Force -Path $export | Out-Null
$archive = Join-Path $root ".cache/xamlom-$Commit.zip"
if (Test-Path $archive) { Remove-Item $archive -Force }
& git -C $WinUI archive --format=zip "--output=$archive" $Commit src/dxaml/xcp/tools/XCPTypesAutoGen src/dxaml/xcp/dxaml/idl/winrt
if ($LASTEXITCODE -ne 0) { Fail "git archive $Commit failed" }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::ExtractToDirectory($archive, $export)
Remove-Item $archive -Force

$xamlomRoot = Join-Path $export 'src/dxaml/xcp/tools/XCPTypesAutoGen'
$idlDir = Join-Path $export 'src/dxaml/xcp/dxaml/idl/winrt'

# 3. Build the extractor against the exported sources.
$csproj = Join-Path $PSScriptRoot 'XamlomExtract.csproj'
& dotnet build $csproj -nologo "-p:XamlOMRoot=$xamlomRoot"
if ($LASTEXITCODE -ne 0) { Fail 'dotnet build of XamlomExtract failed' }

# 4. Run it.
$dll = Join-Path $PSScriptRoot 'bin/Debug/net11.0/XamlomExtract.dll'
if (-not (Test-Path $dll)) { Fail "extractor assembly not found at $dll" }
& dotnet $dll --winui-commit $Commit --out $Out --idl-dir $idlDir
if ($LASTEXITCODE -ne 0) { Fail 'xamlom-extract failed' }
exit 0

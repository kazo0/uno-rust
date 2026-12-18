# Regenerate the committed gesture oracle JSON from Uno's GestureRecognizer at the pin (D-13).
#   pwsh -NoProfile -File tools/oracles/gesture-oracle/run.ps1 [-Script <name>] [-All]
param(
    [string]$Script,
    [switch]$All,
    [string]$Repo = "$PSScriptRoot/../../..",
    [string]$Uno = 'X:\src\uno'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path $Repo).Path
$out = Join-Path $repo 'tests/oracle/gesture'
New-Item -ItemType Directory -Force $out | Out-Null

if (-not $Script -and -not $All) { $All = $true }
$target = if ($All) { @('--all') } else { @('--script', $Script) }

& dotnet run --project "$PSScriptRoot/GestureOracle.csproj" -c Release -- @target --out 'tests/oracle/gesture' --repo $repo --uno $Uno
if ($LASTEXITCODE -ne 0) {
    throw "gesture-oracle failed (exit $LASTEXITCODE)"
}

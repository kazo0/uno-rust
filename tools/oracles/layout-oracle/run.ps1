# Regenerate the committed layout oracle JSON for a scene at the four Phase 3 scales (D-03).
#   pwsh -NoProfile -File tools/oracles/layout-oracle/run.ps1 -Scene <name> [-Scales 1.00,1.25,1.50,1.75]
param(
    [Parameter(Mandatory = $true)][string]$Scene,
    [string[]]$Scales = @('1.00', '1.25', '1.50', '1.75'),
    [string]$Repo = "$PSScriptRoot/../../..",
    [string]$Uno = 'X:\src\uno'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path $Repo).Path
$out = Join-Path $repo 'tests/oracle/layout'
New-Item -ItemType Directory -Force $out | Out-Null

foreach ($scale in $Scales) {
    & dotnet run --project "$PSScriptRoot/LayoutOracle.csproj" -c Release -- `
        --scene $Scene --scale $scale --out 'tests/oracle/layout' --repo $repo --uno $Uno
    if ($LASTEXITCODE -ne 0) {
        throw "layout-oracle failed for scene '$Scene' at scale $scale (exit $LASTEXITCODE)"
    }
}

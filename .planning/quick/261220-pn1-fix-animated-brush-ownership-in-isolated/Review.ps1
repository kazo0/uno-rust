#requires -Version 7.3
param(
	[string] $Uno = 'X:/src/uno',
	[ValidatePattern('^[a-zA-Z0-9_-]+$')] [string] $Name = 'pn1-review',
	[switch] $CheckOnly
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:DOTNET_PROCESSOR_COUNT = '2'
$pin = '2644c82a6f5ab02a9693c756fb7183c38c9b3217'
$blobs = @{
	'src/Uno.UI/DataBinding/BindingPath.cs' = 'd3b52cc6c8d3e13569445ede1f420f971a4a7f28','69fa3c6d36c12e8f2050340b050dd1191ef9cf02'
	'src/Uno.UI/UI/Xaml/Setter.cs' = '7d0caa9d5644b1e98a39d1e68e8b0b62856d6436','17b3bc5f015f291660d5e5fc5b6fd4736590a838'
}
$patch = "$PSScriptRoot/ownership.patch"
$sha = (Get-FileHash $patch).Hash
if ($sha -ne 'AED37B94EB673601DFE9E5C673AFD83D2F130D030858C16C1403577F42D69AD5') { throw 'Unexpected patch' }
$dir = "target/$Name"
$src = "$dir/uno"
$tool = 'tools/oracles/uno-capture'
$capture = "$dir/capture"
$out = "$capture/bin/Release/net10.0/win-x64"
$renderer = "$src/src/Uno.UI/bin/Uno.UI/Release/net10.0/Uno.UI.dll"

function Build-Capture([string] $variant) {
	dotnet build $capture -c Release -m:1 -p:UnoSrc="$PWD/$src/src" -p:RestoreDisableParallel=true -p:NuGetAudit=false -p:UseSharedCompilation=false -p:RunAnalyzers=false |
		Tee-Object "$dir/$variant-build.log"
	if ((Get-FileHash "$out/Uno.UI.dll").Hash -ne (Get-FileHash $renderer).Hash) { throw 'Wrong renderer' }
	Copy-Item $renderer "$dir/$variant.dll"
}

if (!(Test-Path "$tool/UnoCapture.csproj")) { throw 'Run from uno-rust root' }
git check-ignore -q "$dir/uno/src/Uno.UI/DataBinding/BindingPath.cs"
if (Test-Path $dir) { throw "Choose a fresh -Name. $dir already exists." }
New-Item -ItemType Directory $src | Out-Null
$paths = if ($CheckOnly) { @('--') + @($blobs.Keys) } else { @() }
git -C $Uno archive --format=tar --output="$PWD/$dir/base.tar" $pin @paths
tar -xf "$dir/base.tar" -C $src
foreach ($file in $blobs.Keys) {
	if ((git -C $Uno rev-parse "${pin}:$file") -ne $blobs[$file][0] -or
		(git hash-object "$src/$file") -ne $blobs[$file][0]) { throw "Unexpected source $file" }
}
git apply --check --unidiff-zero --directory=$src $patch
if (!$CheckOnly) {
	New-Item -ItemType Directory "$capture/Scenes" | Out-Null
	Copy-Item "$tool/*.cs","$tool/*.csproj" $capture
	Copy-Item "$tool/Scenes/*.cs" "$capture/Scenes"
	Build-Capture baseline
}

git apply --unidiff-zero --directory=$src $patch
foreach ($file in $blobs.Keys) {
	if ((git hash-object "$src/$file") -ne $blobs[$file][1]) { throw "Unexpected result $file" }
	Write-Host "$file $($blobs[$file] -join ' -> ')"
}
Write-Host "$pin patch SHA-256 $sha"
if ($CheckOnly) { return }

# Keep the scene intact. Add post-encoding assertions and identify the archive explicitly.
function Replace-InCopy($file, $old, $new) {
	$body = Get-Content -Raw $file
	if (!$body.Contains($old)) { throw "Unexpected capture source $file" }
	Set-Content -LiteralPath $file -Value $body.Replace($old, $new) -NoNewline
}
Copy-Item "$PSScriptRoot/BrushProbe.cs" "$capture/Scenes"
Replace-InCopy "$capture/Scenes/CatalogScene.cs" 'sealed class CatalogScene' 'sealed partial class CatalogScene'
$base = "$capture/Scenes/ElementSceneBase.cs"
Replace-InCopy $base '["uno_sha"] = Git(ctx.UnoRoot, "rev-parse HEAD"),' @'
["diagnostic_base"] = Environment.GetEnvironmentVariable("PN1_BASE")!,
			["diagnostic_patch"] = Environment.GetEnvironmentVariable("PN1_PATCH")!,
			["diagnostic_dll"] = Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(Application).Assembly.Location))),
'@
$write = 'WriteSidecar(ctx, Path.Combine(goldenDir, stem + ".json"));'
Replace-InCopy $base $write ($write + ' ((CatalogScene)this).VerifyBrushes(Environment.GetEnvironmentVariable("PN1_PATCH") != "none");')
Build-Capture patched

$env:PN1_BASE = $pin
$cases = Get-ChildItem tests/golden/catalog-rangeprogress-*.json
if ($cases.Count -ne 7) { throw 'Expected seven RangeProgress references' }
$repo = "$dir/review"
New-Item -ItemType Directory "$repo/apps/catalog/pages" | Out-Null
Copy-Item apps/catalog/pages/RangeProgress.xaml "$repo/apps/catalog/pages"
foreach ($font in (Get-Content -Raw $cases[0] | ConvertFrom-Json).fonts) {
	if ((Get-FileHash $font.file).Hash -ne $font.sha256) { throw "Check LFS for $($font.file)" }
	New-Item -ItemType Directory -Force "$repo/$(Split-Path $font.file)" | Out-Null
	Copy-Item $font.file "$repo/$($font.file)"
}

foreach ($variant in 'baseline','patched') {
	$env:PN1_PATCH = if ($variant -eq 'baseline') { 'none' } else { $sha }
	Copy-Item "$dir/$variant.dll" "$out/Uno.UI.dll" -Force
	$hash = (Get-FileHash "$dir/$variant.dll").Hash
	Write-Host "$variant Uno.UI.dll $hash"
	foreach ($run in 1,2) {
		foreach ($case in $cases) {
			$meta = Get-Content -Raw $case | ConvertFrom-Json
			dotnet "$out/UnoCapture.dll" --scene catalog --page RangeProgress --uno "$PWD/$src" --repo $repo --theme $meta.theme --text-scale $meta.text_scale --state $meta.state |
				Tee-Object "$dir/$variant-$run.log" -Append
			$actual = Get-Content -Raw "$repo/tests/golden/$($case.Name)" | ConvertFrom-Json
			if ($actual.diagnostic_dll -ne $hash) { throw 'Unexpected loaded Uno.UI.dll' }
		}
		New-Item -ItemType Directory "$dir/$variant-$run" | Out-Null
		foreach ($output in Get-ChildItem "$repo/tests/golden" -File) {
			Move-Item -LiteralPath $output.FullName -Destination "$dir/$variant-$run"
		}
	}
}
python "$PSScriptRoot/compare.py" $dir $sha

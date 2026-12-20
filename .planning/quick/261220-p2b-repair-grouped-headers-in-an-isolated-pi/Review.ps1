#requires -Version 7.3
param(
	[string] $Uno = 'X:/src/uno',
	[ValidatePattern('^[a-zA-Z0-9_-]+$')] [string] $Name = 'p2b-review',
	[switch] $CheckOnly,
	[switch] $ReuseExport
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$pin = '2644c82a6f5ab02a9693c756fb7183c38c9b3217'
$rel = 'src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs'
$baseBlob = 'd872628c2695ab2a791886b20e84685ee3d360c0'
$resultBlob = '2c7cd63632a0f7053bdd7ea3bd3eaf566b4fdd1b'
$dir = "target/$Name"
$src = "$dir/uno"
$patch = Join-Path $PSScriptRoot 'group-headers.patch'
if (!(Test-Path tools/oracles/uno-capture/UnoCapture.csproj)) { throw 'Run from uno-rust root' }
git check-ignore -q "$dir/uno/$rel"
if ((git -C $Uno rev-parse "${pin}:$rel") -ne $baseBlob) { throw 'Unexpected source blob' }

if (!$ReuseExport) {
	if (Test-Path $dir) { throw "Choose a fresh -Name. $dir already exists." }
	New-Item -ItemType Directory $src | Out-Null
	$onlyFile = if ($CheckOnly) { @('--', $rel) } else { @() }
	git -C $Uno archive --format=tar --output="$PWD/$dir/base.tar" $pin @onlyFile
	tar -xf "$dir/base.tar" -C $src
	if ((git hash-object "$src/$rel") -ne $baseBlob) { throw 'Archive differs from pin' }
	git apply --check --unidiff-zero --directory=$src $patch
	git apply --unidiff-zero --directory=$src $patch
}
if ((git hash-object "$src/$rel") -ne $resultBlob) { throw 'Unexpected patched blob' }
Write-Host "Verified $pin $baseBlob -> $resultBlob"
if ($CheckOnly) { return }

# In a disposable harness copy, replace only the metadata write with assertions.
# Git in an archive subdirectory could otherwise report the enclosing repo's HEAD.
$tool = 'tools/oracles/uno-capture'
$capture = "$dir/capture"
New-Item -ItemType Directory -Force "$capture/Scenes" | Out-Null
Copy-Item "$tool/*.cs","$tool/*.csproj" $capture
Copy-Item "$tool/Scenes/*.cs","$PSScriptRoot/HeaderProbe.cs" "$capture/Scenes"
$file = "$capture/Scenes/ElementSceneBase.cs"
$body = Get-Content -Raw $file
$call = 'WriteSidecar(ctx, Path.Combine(goldenDir, stem + ".json"));'
if (!$body.Contains($call)) { throw 'Unexpected capture tool version' }
$body = $body.Replace($call, 'HeaderProbe.Verify(root, pixels, rtb.PixelWidth, rtb.PixelHeight);').Replace(' and {stem}.json', '')
Set-Content -LiteralPath $file -Value $body

foreach ($folder in 'spikes/s01-skia-capi/assets','spikes/s05-text/fonts','apps/catalog/pages') {
	New-Item -ItemType Directory -Force "$dir/review/$folder" | Out-Null
	if ($folder -like 'apps*') {
		Copy-Item "$folder/Lists.xaml" "$dir/review/$folder"
	} else {
		foreach ($font in Get-ChildItem "$folder/*.ttf") {
			if ($font.Length -lt 1024) { throw "Check LFS content for $font" }
			Copy-Item $font.FullName "$dir/review/$folder"
		}
	}
}

$env:DOTNET_PROCESSOR_COUNT = '3'
dotnet build $capture -c Release -m:1 -p:UnoSrc="$PWD/$src/src" -p:RestoreDisableParallel=true -p:NuGetAudit=false -p:UseSharedCompilation=false -p:RunAnalyzers=false |
	Tee-Object "$dir/review-build.log"
$out = "$capture/bin/Release/net10.0/win-x64"
$renderer = "$src/src/Uno.UI/bin/Uno.UI/Release/net10.0/Uno.UI.dll"
if ((Get-FileHash "$out/Uno.UI.dll").Hash -ne (Get-FileHash $renderer).Hash) { throw 'Wrong renderer' }
foreach ($scene in 'headers','catalog') {
	dotnet "$out/UnoCapture.dll" --scene $scene --page Lists --repo "$dir/review" --uno "$PWD/$src" |
		Tee-Object "$dir/$scene.log"
}

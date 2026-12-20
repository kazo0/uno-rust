#requires -Version 7.3
param(
	[string] $Uno = 'X:/src/uno',
	[ValidatePattern('^[a-zA-Z0-9_-]+$')] [string] $Name = 'pn6-review',
	[switch] $CheckOnly,
	[string] $Pfs
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$pin = '2644c82a6f5ab02a9693c756fb7183c38c9b3217'
$rel = 'src/Uno.UI/UI/Xaml/Setter.cs'
$baseBlob = '7d0caa9d5644b1e98a39d1e68e8b0b62856d6436'
$dir = "target/$Name"
$src = "$dir/uno"
$tool = 'tools/oracles/uno-capture'
$capture = "$dir/capture"
if (!(Test-Path "$tool/UnoCapture.csproj")) { throw 'Run from uno-rust root' }
git check-ignore -q "$src/$rel"
if (Test-Path $dir) { throw "Choose a fresh -Name. $dir already exists." }
if ((git -C $Uno rev-parse "${pin}:$rel") -ne $baseBlob) { throw 'Unexpected source blob' }
New-Item -ItemType Directory $src | Out-Null
$onlyFile = if ($CheckOnly) { @('--', $rel) } else { @() }
git -C $Uno archive --format=tar --output="$PWD/$dir/base.tar" $pin @onlyFile
tar -xf "$dir/base.tar" -C $src
if ((git hash-object "$src/$rel") -ne $baseBlob) { throw 'Archive differs from pin' }

$patch = Join-Path $PSScriptRoot 'bound-setter.patch'
function Install-SetterPatch {
	if ((git hash-object "$src/$rel") -ne $baseBlob) { throw 'Original changed before application' }
	git apply --check --unidiff-zero --directory=$src $patch
	git apply --unidiff-zero --directory=$src $patch
	$result = git hash-object "$src/$rel"
	if ($result -ne '371af4876b4874148381c16f997db7d708378ddc') { throw 'Unexpected patched blob' }
	Write-Host "Verified $pin $baseBlob -> $result"
	Get-FileHash $patch, "$src/$rel" | Format-List
}

if ($CheckOnly) {
	Install-SetterPatch
	return
}

New-Item -ItemType Directory -Force "$capture/Scenes" | Out-Null
Copy-Item "$tool/*.cs","$tool/*.csproj" $capture
Copy-Item "$tool/Scenes/*.cs" "$capture/Scenes"
Copy-Item "$PSScriptRoot/SetterProbe.cs" "$capture/Scenes"
# Avoid attributing an archive build to the enclosing repository's HEAD.
$file = "$capture/Scenes/ElementSceneBase.cs"
$body = Get-Content -Raw $file
$call = 'WriteSidecar(ctx, Path.Combine(goldenDir, stem + ".json"));'
if (!$body.Contains($call)) { throw 'Unexpected capture tool version' }
Set-Content -LiteralPath $file -Value $body.Replace($call, 'SetterProbe.Verify((FrameworkElement)root);').Replace(' and {stem}.json', '')

$review = "$dir/review"
$page = 'apps/catalog/pages/NavigationView.xaml'
New-Item -ItemType Directory -Force (Split-Path "$review/$page") | Out-Null
Copy-Item $page "$review/$page"
if ((Get-FileHash $page).Hash -ne (Get-FileHash "$review/$page").Hash) { throw 'Page mismatch' }
$frames = @(Get-ChildItem tests/golden/catalog-navigationview-*.json)
if ($frames.Count -ne 4) { throw 'Expected four NavigationView references' }
foreach ($frame in $frames) {
	$meta = Get-Content -Raw $frame.FullName | ConvertFrom-Json
	if ($meta.uno_sha -ne $pin -or $meta.exclude.Count -or $meta.state -ne 'normal') { throw "Unexpected $frame" }
	foreach ($font in $meta.fonts) {
		$copy = "$review/$($font.file)"
		if (!(Test-Path $copy)) {
			New-Item -ItemType Directory -Force (Split-Path $copy) | Out-Null
			Copy-Item $font.file $copy
		}
		if ((Get-FileHash $copy).Hash -ne $font.sha256) { throw "Font mismatch $copy" }
	}
}

$out = "$capture/bin/Release/net10.0/win-x64"
$env:DOTNET_PROCESSOR_COUNT = '2'
foreach ($variant in 'original','patched') {
	if ($variant -eq 'patched') { Install-SetterPatch }
	dotnet build $capture -c Release -m:1 -p:UnoSrc="$PWD/$src/src" -p:RestoreDisableParallel=true -p:NuGetAudit=false -p:UseSharedCompilation=false -p:RunAnalyzers=false -p:RestoreSources="$HOME/.nuget/packages" |
		Tee-Object "$dir/$variant-build.log" | Select-Object -Last 15
	$renderer = "$src/src/Uno.UI/bin/Uno.UI/Release/net10.0/Uno.UI.dll"
	if ((Get-FileHash "$out/Uno.UI.dll").Hash -ne (Get-FileHash $renderer).Hash) { throw 'Wrong renderer' }
	Copy-Item $renderer "$dir/$variant.dll"
}

# Hold the probe and every support DLL constant across variants.
if ((Get-FileHash "$dir/original.dll").Hash -eq (Get-FileHash "$dir/patched.dll").Hash) {
	throw 'Patched renderer did not rebuild'
}
foreach ($variant in 'original','patched') {
	Copy-Item $out "$dir/$variant" -Recurse
	Copy-Item "$dir/$variant.dll" "$dir/$variant/Uno.UI.dll"
	Get-FileHash "$dir/$variant/Uno.UI.dll","$dir/$variant/UnoCapture.dll" | Format-List
	$env:SETTER_VARIANT = $variant
	foreach ($pass in 1,2) {
		$dest = "$dir/$variant-$pass"
		New-Item -ItemType Directory $dest | Out-Null
		foreach ($frame in $frames) {
			$meta = Get-Content -Raw $frame.FullName | ConvertFrom-Json
			$stem = $frame.BaseName
			$scale = $meta.text_scale.ToString([CultureInfo]::InvariantCulture)
			dotnet "$dir/$variant/UnoCapture.dll" --scene catalog --page NavigationView --theme $meta.theme --text-scale $scale --repo $review --uno "$PWD/$src" |
				Tee-Object "$dest/$stem.log" | Select-Object -First 3 -Wait
			Copy-Item "$review/tests/golden/$stem.png" "$dest/$stem.png"
			if (!(Select-String -Quiet -Path "$dest/$stem.log" -Pattern '^Setter controls passed')) { throw "Incomplete $stem" }
		}
	}
}

# Optional pfs controls and candidate pixels are read only after all rendering.
$compareArgs = @($dir)
if ($Pfs) { $compareArgs += $Pfs }
python "$PSScriptRoot/Compare.py" @compareArgs | Tee-Object "$dir/comparison.log"

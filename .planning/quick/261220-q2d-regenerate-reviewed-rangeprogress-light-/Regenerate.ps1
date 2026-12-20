#requires -Version 7.6
# Run in a new pwsh process at the uno-rust root. Every invocation builds a fresh export.
param(
	[ValidatePattern('^[a-zA-Z0-9_-]+$')] [string] $Name = 'q2d',
	[switch] $Install
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:DOTNET_PROCESSOR_COUNT = '2'
$uno = 'X:/src/uno'
$pin = '2644c82a6f5ab02a9693c756fb7183c38c9b3217'
$review = 'c241b7702959d892000fc419eedbe611d734b746'
$patch = '.planning/quick/261220-pn1-fix-animated-brush-ownership-in-isolated/ownership.patch'
$digest = 'aed37b94eb673601dfe9e5c673afd83d2f130d030858c16c1403577f42d69ad5'
$baseline = '99a0f3ccbca67c55f0cbc4c50bd56980117a4adc'
$dir = "target/$Name"
$src = "$dir/uno"
$original = "$dir/original"
$tool = 'tools/oracles/uno-capture'
$golden = 'tests/golden'
$blobs = @{
	'src/Uno.UI/DataBinding/BindingPath.cs' = 'd3b52cc6c8d3e13569445ede1f420f971a4a7f28','69fa3c6d36c12e8f2050340b050dd1191ef9cf02'
	'src/Uno.UI/UI/Xaml/Setter.cs' = '7d0caa9d5644b1e98a39d1e68e8b0b62856d6436','17b3bc5f015f291660d5e5fc5b6fd4736590a838'
}

function Get-Digest($path) {
	(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
}

if (Test-Path $dir) { throw "Choose a fresh -Name. $dir already exists." }
git check-ignore -q "$src/src/Uno.UI/DataBinding/BindingPath.cs"
if ((git -C $uno rev-parse HEAD) -cne $pin) { throw 'Unexpected Uno HEAD' }
if ((Get-Digest $patch) -cne $digest -or (git hash-object $patch) -cne (git rev-parse "$($baseline):$patch")) {
	throw 'Patch differs from the approved review'
}
if ((git hash-object apps/catalog/tests/golden_sidecars.rs) -cne '03b17e9fc9d51b382e170bf8874c96b9bac63254' -or
	(git hash-object image-diff-policy.toml) -cne '663dfb1856b64574c904801eece7142a701f7989') {
	throw 'Sidecar guard or policy changed'
}

New-Item -ItemType Directory $src,$original | Out-Null
git -C $uno archive --format=tar --output="$PWD/$dir/base.tar" $pin
tar -xf "$dir/base.tar" -C $src
foreach ($file in $blobs.Keys) {
	if ((git -C $Uno rev-parse "${pin}:$file") -ne $blobs[$file][0] -or
		(git hash-object "$src/$file") -ne $blobs[$file][0]) { throw "Unexpected source $file" }
}
git apply --check --unidiff-zero --directory=$src $patch
git apply --unidiff-zero --directory=$src $patch
foreach ($file in $blobs.Keys) {
	if ((git hash-object "$src/$file") -ne $blobs[$file][1]) { throw "Unexpected result $file" }
	Write-Host "$file $($blobs[$file] -join ' -> ')"
}
Write-Host "$pin patch SHA-256 $digest"

# Archive the unmodified harness with its relative package assets and pre-change references.
git archive --format=tar --output="$dir/inputs.tar" $baseline -- $tool tests/assets/package apps/catalog/pages/RangeProgress.xaml @(
	'spikes/s01-skia-capi/assets/OpenSans-Regular.ttf', 'spikes/s05-text/fonts/*.ttf', 'tests/golden/catalog-rangeprogress-*'
)
tar -xf "$dir/inputs.tar" -C $original
$fonts = (Get-Content -Raw "$original/$golden/catalog-rangeprogress-light-ts100-100.json" | ConvertFrom-Json).fonts
foreach ($font in $fonts) {
	if ((Get-Digest "$original/$($font.file)") -cne $font.sha256) { throw "Check LFS font $($font.file)" }
}
$build = @('-c','Release','-m:1',"-p:UnoSrc=$PWD/$src/src",'-p:RestoreDisableParallel=true',
	'-p:NuGetAudit=false','-p:UseSharedCompilation=false','-p:RunAnalyzers=false')
dotnet build "$original/$tool" @build | Tee-Object "$dir/build.log"
$out = (Resolve-Path "$original/$tool/bin/Release/net10.0/win-x64").Path
$renderer = Get-Digest "$src/src/Uno.UI/bin/Uno.UI/Release/net10.0/Uno.UI.dll"
if ((Get-Digest "$out/Uno.UI.dll") -cne $renderer) { throw 'Renderer copy mismatch' }
Write-Host "Built Uno.UI.dll $renderer"

# Observe the actual assembly load without editing the capture tool. pwsh 7.6 targets .NET 10.
$hook = [IO.Path]::GetFullPath("$PWD/$dir/Observe.dll")
Add-Type -OutputAssembly $hook -TypeDefinition @'
using System;
using System.IO;
using System.Security.Cryptography;
public static class StartupHook
{
	public static void Initialize()
	{
		AppDomain.CurrentDomain.AssemblyLoad += (_, e) =>
		{
			if (e.LoadedAssembly.GetName().Name != "Uno.UI") return;
			var path = e.LoadedAssembly.Location;
			using var stream = File.OpenRead(path);
			Console.WriteLine($"Uno.UI {Convert.ToHexStringLower(SHA256.HashData(stream))} {path}");
		};
	}
}
'@

# Full PNG hashes from the independently reviewed pn1 captures. High Contrast
# runs in temporary storage only and must also match the original reference.
$approved = [ordered]@{
	'dark-ts100' = '80a164783a9aef7c4947c1a6a2f51c24710942c10b03e6b0ea3dd547f219c984'
	'dark-ts100-pointerover' = '9afef390fcf2593798374a3f3ee14cf6d6c46b4e5a742ea91206c4904e08fa13'
	'light-ts100' = 'c4ee4c13631da3930bcb76a77e947b008f845943a565945e8cfe946e5dd7f28e'
	'light-ts100-pointerover' = '76c4230812a49eb15ac990dde71dac144e5eb4fa2c999903fdc3ff4949f0ac16'
	'light-ts150' = '66809052ef3117120a01c2eb7c1a13ebb710f9ab549618c157bb3ea17bbc6549'
}
$controls = @{
	'highcontrast-ts100' = '1aa006b9a10c3ead3da93c570d5a299ac4dcc04fb47e332fd65708494858b911'
	'highcontrast-ts100-pointerover' = '982b3c8144b2e7a77654b6cb0140552c83e4a8254291e10d74d7febbc0730d78'
}
$cases = $approved + $controls
$rawHashes = @{}
foreach ($run in 'first','second') {
	$repo = "$dir/$run"
	New-Item -ItemType Directory $repo | Out-Null
	tar -xf "$dir/inputs.tar" -C $repo apps/catalog/pages/RangeProgress.xaml spikes
	foreach ($case in $cases.Keys) {
		$stem = "catalog-rangeprogress-$case-100"
		$old = Get-Content -Raw "$original/$golden/$stem.json"
		$meta = $old | ConvertFrom-Json
		$env:DOTNET_STARTUP_HOOKS = $hook
		try {
			$log = dotnet "$out/UnoCapture.dll" --scene catalog --page RangeProgress --uno $uno --repo $repo --theme $meta.theme --text-scale $meta.text_scale --state $meta.state |
				Tee-Object "$repo/$stem.log"
		} finally {
			Remove-Item Env:DOTNET_STARTUP_HOOKS
		}
		if (($log -cmatch '^Uno\.UI ' -join '') -cne "Uno.UI $renderer $out\Uno.UI.dll") { throw "Wrong runtime $run/$stem" }
		$png = Get-Digest "$repo/$golden/$stem.png"
		if ($png -cne $cases[$case]) { throw "PNG differs from review at $run/$stem" }
		$json = "$repo/$golden/$stem.json"
		# Compare all original fields, including diagnostics and both ring exclusions.
		$raw = (Get-Content -Raw $json).Replace("`r`n","`n")
		if ($meta.uno_sha -cne $pin -or $meta.exclude.Count -ne 2 -or $raw -cne $old) { throw "Unexpected metadata in $json" }
		if ($run -eq 'second' -and (Get-Digest $json) -cne $rawHashes[$stem]) { throw "Unstable raw $json" }
		$rawHashes[$stem] = Get-Digest $json
		if ($controls.ContainsKey($case)) {
			if ($png -cne (Get-Digest "$original/$golden/$stem.png")) { throw "Changed control $stem" }
			continue
		}

		# Extend the verified oracle output while retaining its field order and formatting.
		$metadata = $raw | ConvertFrom-Json -AsHashtable
		$metadata.uno_renderer = [ordered]@{
			base_sha = $meta.uno_sha
			patch_commit = $review
			patch_sha256 = $digest
			uno_ui_dll_sha256 = $renderer
		}
		$extended = ($metadata | ConvertTo-Json -Depth 10).Replace("`r`n","`n") + "`n"
		if (!$extended.StartsWith($raw.Substring(0,$raw.Length - 3) + ',')) { throw "Serialization changed $json" }
		Set-Content -LiteralPath $json -Value $extended -Encoding utf8NoBOM -NoNewline
	}
}

foreach ($case in $cases.Keys) {
	foreach ($ext in 'png','json') {
		$file = "catalog-rangeprogress-$case-100.$ext"
		$hash = Get-Digest "$dir/first/$golden/$file"
		if ($hash -cne (Get-Digest "$dir/second/$golden/$file")) { throw "Unstable $file" }
		Write-Host "$hash $file"
	}
}
if ($Install) {
	$files = foreach ($case in $approved.Keys) {
		"catalog-rangeprogress-$case-100.png"
		"catalog-rangeprogress-$case-100.json"
	}
	git diff --quiet HEAD -- 'tests/golden/catalog-rangeprogress-*'
	foreach ($file in $files) {
		Copy-Item -LiteralPath "$dir/first/$golden/$file" -Destination "$golden/$file"
		if ((Get-Digest "$golden/$file") -cne (Get-Digest "$dir/first/$golden/$file")) { throw "Wrong copy $file" }
	}
}

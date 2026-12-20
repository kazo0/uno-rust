#requires -Version 7.6
# Run in a new pwsh process at the uno-rust root. Every invocation builds a fresh export.
param(
	[ValidatePattern('^[a-zA-Z0-9_-]+$')] [string] $Name = 'q5k',
	[switch] $Install
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:DOTNET_PROCESSOR_COUNT = '2'
$uno = 'X:/src/uno'
$pin = '2644c82a6f5ab02a9693c756fb7183c38c9b3217'
$review = '28a0ff7a9eb5db38f9199a1db7b71a27d4556a87'
$patch = '.planning/quick/261220-pn6-fix-bound-setter-application-in-isolated/bound-setter.patch'
$digest = '515abfec38e1920f99c12cd5554f1d7b460e5101780f159ff408be54e64323ce'
$baseline = '5e0f8c05d67ee2c84224068277a922d8d8baeb82'
$dir = "target/$Name"
$src = "$dir/uno"
$original = "$dir/original"
$tool = 'tools/oracles/uno-capture'
$golden = 'tests/golden'
$setter = 'src/Uno.UI/UI/Xaml/Setter.cs'

function Get-Digest($path) {
	(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
}

if (Test-Path $dir) { throw "Choose a fresh -Name. $dir already exists." }
git check-ignore -q "$src/$setter"
if ((git -C $uno rev-parse HEAD) -cne $pin) { throw 'Unexpected Uno HEAD' }
if ((Get-Digest $patch) -cne $digest -or (git hash-object $patch) -cne (git rev-parse "$($review):$patch")) {
	throw 'Patch differs from the approved review'
}
if ((git hash-object apps/catalog/tests/golden_sidecars.rs) -cne '03b17e9fc9d51b382e170bf8874c96b9bac63254' -or
	(git hash-object image-diff-policy.toml) -cne '663dfb1856b64574c904801eece7142a701f7989') {
	throw 'Sidecar guard or policy changed'
}

New-Item -ItemType Directory $src,$original | Out-Null
git -C $uno archive --format=tar --output="$PWD/$dir/base.tar" $pin
tar -xf "$dir/base.tar" -C $src
if ((git hash-object "$src/$setter") -cne '7d0caa9d5644b1e98a39d1e68e8b0b62856d6436') { throw 'Wrong base blob' }
git apply --check --unidiff-zero --directory=$src $patch
git apply --unidiff-zero --directory=$src $patch
if ((git hash-object "$src/$setter") -cne '371af4876b4874148381c16f997db7d708378ddc') { throw 'Wrong patched blob' }

# Archive the unmodified harness with its relative package assets and pre-change references.
git archive --format=tar --output="$dir/inputs.tar" $baseline -- $tool tests/assets/package apps/catalog/pages/NavigationView.xaml @(
	'spikes/s01-skia-capi/assets/OpenSans-Regular.ttf', 'spikes/s05-text/fonts/*.ttf', 'tests/golden/catalog-navigationview-*'
)
tar -xf "$dir/inputs.tar" -C $original
$fonts = (Get-Content -Raw "$original/$golden/catalog-navigationview-light-ts100-100.json" | ConvertFrom-Json).fonts
foreach ($font in $fonts) {
	if ((Get-Digest "$original/$($font.file)") -cne $font.sha256) { throw "Check LFS font $($font.file)" }
}
$build = @('-c','Release','-m:1',"-p:UnoSrc=$PWD/$src/src",'-p:RestoreDisableParallel=true',
	'-p:NuGetAudit=false','-p:UseSharedCompilation=false','-p:RunAnalyzers=false',
	"-p:RestoreSources=$HOME/.nuget/packages")
dotnet build "$original/$tool" @build | Tee-Object "$dir/build.log" | Select-Object -Last 12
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

# Check every pixel against the original, using pn6's inclusive bounds.
function Compare-Frame($before, $after, $large) {
	$top, $bottom = if ($large) { 109,174 } else { 102,164 }
	$a = [System.Drawing.Bitmap]::new((Resolve-Path $before).Path)
	$b = [System.Drawing.Bitmap]::new((Resolve-Path $after).Path)
	try {
		if ($a.Width -ne 1024 -or $a.Height -ne 720 -or $a.Size -ne $b.Size) { throw 'Invalid dimensions' }
		$count = 0
		for ($y = 0; $y -lt $a.Height; $y++) {
			for ($x = 0; $x -lt $a.Width; $x++) {
				if ($a.GetPixel($x,$y).ToArgb() -eq $b.GetPixel($x,$y).ToArgb()) { continue }
				if ($x -lt 64 -or $x -gt 71 -or $y -lt $top -or $y -gt $bottom) {
					throw "$after differs outside reviewed bounds at ($x,$y)"
				}
				$count++
			}
		}
		if (!$count) { throw "$after has no changed pixels" }
		Write-Host "$after changed $count pixels at x64-71 y$top-$bottom"
	} finally {
		$a.Dispose()
		$b.Dispose()
	}
}

$page = 'apps/catalog/pages/NavigationView.xaml'
$cases = [ordered]@{ 'dark-ts100' = '1.0'; 'highcontrast-ts100' = '1.0'; 'light-ts100' = '1.0'; 'light-ts150' = '1.5' }
$files = foreach ($case in $cases.Keys) { "catalog-navigationview-$case-100.png"; "catalog-navigationview-$case-100.json" }
$rawHashes = @{}
foreach ($run in 'first','second') {
	$repo = "$dir/$run"
	New-Item -ItemType Directory $repo | Out-Null
	tar -xf "$dir/inputs.tar" -C $repo $page spikes
	if ((git hash-object "$repo/$page") -cne '9a4bd0ad0605149ac031f43ee79c9329953a7650') { throw 'Wrong page' }
	foreach ($font in $fonts) {
		if ((Get-Digest "$repo/$($font.file)") -cne $font.sha256) { throw "Wrong font $($font.file)" }
	}
	foreach ($case in $cases.Keys) {
		$stem = "catalog-navigationview-$case-100"
		$theme = $case.Split('-')[0]
		$env:DOTNET_STARTUP_HOOKS = $hook
		try {
			$log = dotnet "$out/UnoCapture.dll" --scene catalog --page NavigationView --theme $theme --text-scale $cases[$case] --repo $repo --uno $uno |
				Tee-Object "$repo/$stem.log"
		} finally {
			Remove-Item Env:DOTNET_STARTUP_HOOKS
		}
		if (($log -cmatch '^Uno\.UI ' -join '') -cne "Uno.UI $renderer $out\Uno.UI.dll") { throw "Wrong runtime $run/$stem" }
		$json = "$repo/$golden/$stem.json"
		# Require the complete original sidecar, including diagnostics and exclusions, before adding provenance.
		$raw = (Get-Content -Raw $json).Replace("`r`n","`n")
		$data = $raw | ConvertFrom-Json
		if ($data.uno_sha -cne $pin -or $data.exclude.Count -or $raw -cne (Get-Content -Raw "$original/$golden/$stem.json")) {
			throw "Unexpected diagnostics or metadata in $json"
		}
		if ($run -eq 'second' -and (Get-Digest $json) -cne $rawHashes[$stem]) { throw "Unstable raw $json" }
		$rawHashes[$stem] = Get-Digest $json

		# Extend the verified oracle output while retaining its field order and formatting.
		$metadata = $raw | ConvertFrom-Json -AsHashtable
		$metadata.uno_renderer = [ordered]@{
			base_sha = $data.uno_sha
			patch_commit = $review
			patch_sha256 = $digest
			uno_ui_dll_sha256 = $renderer
		}
		$extended = ($metadata | ConvertTo-Json -Depth 10).Replace("`r`n","`n") + "`n"
		if (!$extended.StartsWith($raw.Substring(0,$raw.Length - 3) + ',')) { throw "Serialization changed $json" }
		Set-Content -LiteralPath $json -Value $extended -Encoding utf8NoBOM -NoNewline
	}
	if (Compare-Object $files (Get-ChildItem "$repo/$golden" -Force -Name) -CaseSensitive) { throw "Unexpected $run output" }
}
foreach ($file in $files) {
	$first = "$dir/first/$golden/$file"
	$hash = Get-Digest $first
	if ($hash -cne (Get-Digest "$dir/second/$golden/$file")) { throw "Unstable $file" }
	if ($file.EndsWith('.png')) {
		$pointer = git show "${baseline}:$golden/$file"
		if ($pointer[1] -cne "oid sha256:$(Get-Digest "$original/$golden/$file")") { throw "Wrong original $file" }
		Compare-Frame "$original/$golden/$file" $first $file.Contains('-ts150-')
	}
	Write-Host "$hash $file"
}
if ($Install) {
	$paths = foreach ($file in $files) { "$golden/$file" }
	git diff --quiet HEAD -- @paths
	foreach ($file in $files) {
		Copy-Item -LiteralPath "$dir/first/$golden/$file" -Destination "$golden/$file"
	}
}

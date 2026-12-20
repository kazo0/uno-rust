#requires -Version 7.6
# Run in a new pwsh process at the uno-rust root. Every invocation builds a fresh export.
param(
	[ValidatePattern('^[a-zA-Z0-9_-]+$')] [string] $Name = 'pn2',
	[switch] $Install
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:DOTNET_PROCESSOR_COUNT = '2'
$uno = 'X:/src/uno'
$pin = '2644c82a6f5ab02a9693c756fb7183c38c9b3217'
$review = '80b7effddce800f9b46924445c1ecf318cc04b94'
$patch = '.planning/quick/261220-p2b-repair-grouped-headers-in-an-isolated-pi/group-headers.patch'
$digest = '5d34ff0dd30c34fc31b3f3d48f35050b42314b8ca1491f3f21b916b847280b21'
$baseline = '5e0f8c05d67ee2c84224068277a922d8d8baeb82'
$dir = "target/$Name"
$src = "$dir/uno"
$original = "$dir/original"
$tool = 'tools/oracles/uno-capture'
$golden = 'tests/golden'
$layout = 'src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs'

function Get-Digest($path) {
	(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
}

if (Test-Path $dir) { throw "Choose a fresh -Name. $dir already exists." }
git check-ignore -q "$src/$layout"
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
if ((git hash-object "$src/$layout") -cne 'd872628c2695ab2a791886b20e84685ee3d360c0') { throw 'Wrong base blob' }
git apply --check --unidiff-zero --directory=$src $patch
git apply --unidiff-zero --directory=$src $patch
if ((git hash-object "$src/$layout") -cne '2c7cd63632a0f7053bdd7ea3bd3eaf566b4fdd1b') { throw 'Wrong patched blob' }

# Archive the unmodified harness with its relative package assets and pre-change references.
git archive --format=tar --output="$dir/inputs.tar" $baseline -- $tool tests/assets/package apps/catalog/pages/Lists.xaml @(
	'spikes/s01-skia-capi/assets/OpenSans-Regular.ttf', 'spikes/s05-text/fonts/*.ttf', 'tests/golden/catalog-lists-*'
)
tar -xf "$dir/inputs.tar" -C $original
$fonts = (Get-Content -Raw "$original/$golden/catalog-lists-light-ts100-100.json" | ConvertFrom-Json).fonts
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

# One separate, disposable copy reports the actual viewport via the catalog's own
# bounds helper. Never install its diagnostic output.
$probe = "$dir/probe"
New-Item -ItemType Directory $probe | Out-Null
tar -xf "$dir/inputs.tar" -C $probe $tool tests/assets/package
$scene = "$probe/$tool/Scenes/CatalogScene.cs"
$line = 'var grouped = Named<ListView>(page, "GroupedListView");'
$report = 'Console.WriteLine("Viewport " + System.Text.Json.JsonSerializer.Serialize(WindowPixelBounds(page, "GroupedListView", ctx.Scale)));'
$body = Get-Content -Raw $scene
if (!$body.Contains($line)) { throw 'Unexpected catalog source' }
$trace = @'
		void TraceGroup(VisualStateGroup group)
		{
			var element = Tree(root).OfType<FrameworkElement>()
				.Single(fe => VisualStateManager.GetVisualStateGroups(fe).Contains(group));
			var path = new List<string>();
			for (DependencyObject? node = element; node != null; node = VisualTreeHelper.GetParent(node))
				path.Add(node.GetType().Name + "/" + (node as FrameworkElement)?.Name);
			Console.WriteLine($"Settled {group.Name}/{group.CurrentState?.Name} {string.Join(" ", path)}");
		}
'@
$body = $body.Replace('foreach (var group in Tree(root)', $trace + "`nforeach (var group in Tree(root)").
	Replace('Settle(running);', 'TraceGroup(group); Settle(running);').
	Replace('Settle(storyboard);', 'TraceGroup(group); Settle(storyboard);')
Set-Content $scene $body.Replace($line, "$line $report")
dotnet build "$probe/$tool" @build --no-dependencies | Tee-Object "$dir/probe-build.log"
$probeOut = (Resolve-Path "$probe/$tool/bin/Release/net10.0/win-x64").Path

function Compare-Viewport($before, $after, $bounds) {
	if ($bounds.left -ne 408 -or $bounds.right -ne 828 -or $bounds.top -lt 225 -or
		$bounds.bottom -gt 720 -or $bounds.bottom - $bounds.top -ne 400) { throw 'Invalid viewport' }
	$a = [System.Drawing.Bitmap]::new((Resolve-Path $before).Path)
	$b = [System.Drawing.Bitmap]::new((Resolve-Path $after).Path)
	try {
		if ($a.Width -ne 1024 -or $a.Height -ne 720 -or $a.Size -ne $b.Size) { throw 'Invalid dimensions' }
		$count = 0
		for ($y = 0; $y -lt $a.Height; $y++) {
			for ($x = 0; $x -lt $a.Width; $x++) {
				if ($a.GetPixel($x,$y).ToArgb() -eq $b.GetPixel($x,$y).ToArgb()) { continue }
				if ($x -lt $bounds.left -or $x -ge $bounds.right -or $y -lt $bounds.top -or $y -ge $bounds.bottom) {
					throw "$after differs outside viewport at ($x,$y)"
				}
				$count++
			}
		}
		if (!$count) { throw "$after has no changed pixels" }
		Write-Host "$after changed $count pixels inside $bounds"
	} finally {
		$a.Dispose()
		$b.Dispose()
	}
}

$cases = [ordered]@{ 'dark-ts100' = '1.0'; 'dark-ts200' = '2.0'; 'highcontrast-ts100' = '1.0'
	'light-ts100' = '1.0'; 'light-ts150' = '1.5' }
$files = foreach ($case in $cases.Keys) { "catalog-lists-$case-100.png"; "catalog-lists-$case-100.json" }
$bounds = @{}
$rawHashes = @{}
foreach ($run in 'measure','first','second') {
	$repo = "$dir/$run"
	New-Item -ItemType Directory $repo | Out-Null
	tar -xf "$dir/inputs.tar" -C $repo apps/catalog/pages/Lists.xaml spikes
	$bin = if ($run -eq 'measure') { $probeOut } else { $out }
	foreach ($case in $cases.Keys) {
		$stem = "catalog-lists-$case-100"
		$theme = $case.Split('-')[0]
		$env:DOTNET_STARTUP_HOOKS = $hook
		try {
			$log = dotnet "$bin/UnoCapture.dll" --scene catalog --page Lists --theme $theme --text-scale $cases[$case] --repo $repo --uno $uno |
				Tee-Object "$repo/$stem.log"
		} finally {
			Remove-Item Env:DOTNET_STARTUP_HOOKS
		}
		if (($log -cmatch '^Uno\.UI ' -join '') -cne "Uno.UI $renderer $bin\Uno.UI.dll") { throw "Wrong runtime $run/$stem" }
		if ($run -eq 'measure') {
			$bounds[$stem] = ($log -cmatch '^Viewport ' -replace '^Viewport ', '') | ConvertFrom-Json
			# At larger scales the added headers make this list scroll. Identify the extra
			# settled storyboard by its state, template part and owning control.
			$extra = @($log -cmatch '^Settled ScrollingIndicatorStates/NoIndicator .*ScrollBar/VerticalScrollBar .*ListView/GroupedListView ')
			if ($extra.Count -ne [int]($cases[$case] -ne '1.0')) { throw "Unexpected scrollbar state $stem" }
			continue
		}
		$json = "$repo/$golden/$stem.json"
		# System.Text.Json uses platform newlines. The repository stores JSON with LF.
		$raw = (Get-Content -Raw $json).Replace("`r`n","`n")
		$data = $raw | ConvertFrom-Json
		$diag = $data.diagnostics
		$old = Get-Content -Raw "$original/$golden/$stem.json"
		$expected = $old.Replace('"GroupedListViewHeaders": 0', '"GroupedListViewHeaders": 3')
		if ($cases[$case] -ne '1.0') {
			$expected = $expected.Replace('"SettledStoryboards": 3', '"SettledStoryboards": 4')
		}
		if ($data.uno_sha -cne $pin -or $diag.GroupedListViewGroups -ne 3 -or $diag.GroupedListViewContainers -ne 6 -or
			$diag.GroupedListViewHeaders -ne 3 -or $data.exclude.Count -or $raw -cne $expected) {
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
		Compare-Viewport "$original/$golden/$file" $first $bounds[[IO.Path]::GetFileNameWithoutExtension($file)]
	}
	Write-Host "$hash $file"
}
if ($Install) {
	git diff --quiet HEAD -- $golden
	foreach ($file in $files) {
		Copy-Item -LiteralPath "$dir/first/$golden/$file" -Destination "$golden/$file"
	}
}

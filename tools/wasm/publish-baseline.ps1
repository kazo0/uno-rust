#Requires -Version 7
<#
.SYNOPSIS
  10-06 (APP-06/SC4): publish the pinned upstream Chefs and Uno.Gallery apps for
  net10.0-browserwasm in disposable isolated checkouts, and record one publish record per app.

.DESCRIPTION
  The pins are read from the recorded Phase 1 baseline (baseline/results.json) and checked
  against the expected literals. Each app gets a disposable isolated checkout of the fixed
  upstream URL with no credentials and no shared outputs, a fresh build ID and a fresh output
  directory; a mismatched checkout is rejected and an interrupted attempt is never merged. Every
  publish is bounded and its whole process tree is killed on timeout. A failed app is recorded
  with its logs and the other app still runs; this script exits 1 when any app failed, after
  both attempts and both records exist.

  Runs only in GitHub Actions. The apps' MSBuild targets and NuGet packages are third-party code
  that runs with the caller's whole environment, and a developer machine holds secrets there.
  Anywhere else the script stops with CI_ONLY before it creates a folder or starts a process.

.EXAMPLE
  # Only in CI (the wasm-upstream job):
  pwsh -NoProfile -File tools/wasm/publish-baseline.ps1
#>
param(
    [ValidateSet('chefs', 'gallery')][string[]]$Apps = @('chefs', 'gallery'),
    [string]$OutRoot,
    [double]$PublishTimeoutMinutes = 20,
    [int]$FetchTimeoutSec = 900,
    # Owner-approved measurement-only deviation (10-06, option 2): the apps' pinned wasm Sdk
    # (Microsoft.NET.Runtime.WebAssembly.Sdk 10.0.15 from workload set 11.0.100) fails IL stripping
    # after AOT because the AOT compiler writes no trimming-eligible-methods token file for
    # assemblies with no eligible methods (pure abstractions). Disabling the post-AOT IL strip is the
    # override that stays inside the validated toolchain. Applied on the publish command line of the
    # isolated checkouts only; never to the upstream sources or to this repository's build.
    [string[]]$MeasurementOverrides = @('-p:WasmStripILAfterAOT=false')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true') {
    Write-Host 'CI_ONLY: publish-baseline.ps1 runs only in GitHub Actions: it builds third-party apps, whose build code could read the secrets in this environment.'
    exit 1
}

$Repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
if (-not $OutRoot) { $OutRoot = Join-Path $Repo 'target/wasm/upstream' }
$Tfm = 'net10.0-browserwasm'

# The pins come from the recorded Phase 1 baseline, never from here.
$ExpectedSha = @{
    chefs   = 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211'
    gallery = 'e724bfda8d59ac72398d6bfb7865d0e298e21354'
}
$Upstream = @{
    chefs   = @{ Url = 'https://github.com/unoplatform/uno.chefs'; Project = 'Chefs/Chefs.csproj' }
    gallery = @{ Url = 'https://github.com/unoplatform/uno.gallery'; Project = 'Uno.Gallery/Uno.Gallery.csproj' }
}

$RecordsDir = Join-Path $OutRoot 'records'
$LogsDir = Join-Path $OutRoot 'logs'
$CheckoutsDir = Join-Path $OutRoot 'checkouts'
$PublishDir = Join-Path $OutRoot 'publish'
foreach ($d in $RecordsDir, $LogsDir, $CheckoutsDir, $PublishDir) { New-Item -ItemType Directory -Force -Path $d | Out-Null }

# The Phase 1 app_sha values must still be the pins this script enforces.
$results = Get-Content (Join-Path $Repo 'baseline/results.json') -Raw | ConvertFrom-Json -AsHashtable
foreach ($app in 'chefs', 'gallery') {
    $cell = if ($results.Contains("$app-default")) { "$app-default" } elseif ($results.Contains("$app-untrimmed")) { "$app-untrimmed" } else { $null }
    $recorded = if ($cell) { $results[$cell]['app_sha'] } else { $null }
    if ($recorded -ne $ExpectedSha[$app]) { throw "PIN_MISMATCH: baseline/results.json records app_sha $recorded for $app, expected $($ExpectedSha[$app])" }
}

function Invoke-Git {
    param([string]$Dir, [string[]]$Arguments, [int]$Seconds = $FetchTimeoutSec)
    $psi = [Diagnostics.ProcessStartInfo]::new('git')
    foreach ($a in $Arguments) { $psi.ArgumentList.Add($a) }
    $psi.WorkingDirectory = if ($Dir) { $Dir } else { $CheckoutsDir }
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    # Anonymous transport only: no credential helpers, no prompts, nothing persisted.
    $psi.Environment['GIT_TERMINAL_PROMPT'] = '0'
    $psi.Environment['GIT_ASKPASS'] = ''
    $psi.Environment['GCM_INTERACTIVE'] = 'never'
    $p = [Diagnostics.Process]::Start($psi)
    $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync()
    if (-not $p.WaitForExit($Seconds * 1000)) { $p.Kill($true); throw "GIT_TIMEOUT: git $($Arguments -join ' ') after ${Seconds}s" }
    if ($p.ExitCode -ne 0) { throw "GIT_FAILED (exit $($p.ExitCode)): git $($Arguments -join ' ')`n$($err.Result)" }
    $out.Result
}

function Publish-One {
    param([string]$App)
    $info = $Upstream[$App]
    $pin = $ExpectedSha[$App]
    $buildId = [guid]::NewGuid().ToString('n')
    $startedUtc = (Get-Date).ToUniversalTime()
    $logPath = Join-Path $LogsDir "$App-$buildId.log"
    "== publish-baseline $App $pin build $buildId ==" | Set-Content -LiteralPath $logPath
    $record = [ordered]@{
        schema = 1; app = $App; repo_url = $info.Url; project = $info.Project; app_sha = $pin; tfm = $Tfm
        build_id = $buildId; started_utc = $startedUtc.ToString('o')
        log = "logs/$App-$buildId.log"; status = 'failed'
    }
    $stage = 'checkout'
    try {
        # 1. Disposable isolated checkout of the fixed URL at the pinned SHA, no credentials.
        $src = Join-Path $CheckoutsDir "$App-$buildId"
        New-Item -ItemType Directory -Force -Path $src | Out-Null
        Invoke-Git -Dir $src -Arguments @('init', '-q')
        Invoke-Git -Dir $src -Arguments @('remote', 'add', 'origin', $info.Url)
        Invoke-Git -Dir $src -Arguments @('-c', 'credential.helper=', 'fetch', '--depth', '1', 'origin', $pin)
        Invoke-Git -Dir $src -Arguments @('checkout', '-q', '--detach', 'FETCH_HEAD')
        $head = (Invoke-Git -Dir $src -Arguments @('rev-parse', 'HEAD')).Trim()
        if ($head -ne $pin) { throw "CHECKOUT_MISMATCH: $head != $pin" }
        $record['checkout'] = "checkouts/$App-$buildId"

        $stage = 'prepare'
        # 2. A fresh output directory; a reused one is rejected by construction and by check.
        $outDir = Join-Path $PublishDir "$App-$buildId"
        if (Test-Path -LiteralPath $outDir) { throw "REUSED_OUTPUT: $outDir already exists" }
        $record['out_dir'] = "publish/$App-$buildId"

        # 3. Actual toolchain identity.
        $record['sdk'] = @(& dotnet --version | Where-Object { $_.Trim() } | ForEach-Object { $_.Trim() })[0]
        # First nonempty line only: the command also prints a trailing blank line.
        $record['workload_set'] = @(& dotnet workload --version | Where-Object { $_.Trim() } | ForEach-Object { $_.Trim() })[0]
        $wl = (& dotnet workload list | Out-String)
        $record['wasm_workload'] = if ($wl -match 'wasm-tools\s+(\S+)') { $Matches[1] } else { $null }

        $stage = 'publish'
        # 4. The bounded publish; the whole process tree is killed on timeout.
        $args = @('publish', $info.Project, '-c', 'Release', '-f', $Tfm, "-p:TargetFrameworkOverride=$Tfm", '-o', $outDir) + $MeasurementOverrides
        $record['measurement_overrides'] = @($MeasurementOverrides)
        $record['publish_command'] = "dotnet $($args -join ' ')"
        $psi = [Diagnostics.ProcessStartInfo]::new('dotnet')
        # Supervision only (same as baseline/run.ps1): no build servers and no MSBuild node reuse, so
        # a worker node left by an earlier publish (with another SkiaSharp loaded into Uno.Resizetizer's
        # in-process task) can never serve this one. Not part of the measured command.
        foreach ($a in @($args) + @('--disable-build-servers', '-nodeReuse:false')) { $psi.ArgumentList.Add($a) }
        $psi.Environment['MSBUILDDISABLENODEREUSE'] = '1'
        $psi.WorkingDirectory = $src
        $psi.UseShellExecute = $false
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.Environment['DOTNET_NOLOGO'] = 'true'
        $psi.Environment['DOTNET_CLI_TELEMETRY_OPTOUT'] = 'true'
        $p = [Diagnostics.Process]::Start($psi)
        $outTask = $p.StandardOutput.ReadToEndAsync(); $errTask = $p.StandardError.ReadToEndAsync()
        $finished = $p.WaitForExit([int]($PublishTimeoutMinutes * 60 * 1000))
        if (-not $finished) { $p.Kill($true) }
        # Logged before any throw: a timeout is when the output matters most. The wait is bounded, so a
        # process that outlived the kill cannot hold the log back.
        foreach ($t in $outTask, $errTask) {
            $(if ($t.Wait(30000)) { $t.Result } else { '(output still open after 30 s; not captured)' }) | Add-Content -LiteralPath $logPath
        }
        if (-not $finished) { throw "PUBLISH_TIMEOUT: $App after $PublishTimeoutMinutes minutes" }
        if ($p.ExitCode -ne 0) { throw "PUBLISH_FAILED: $App exit $($p.ExitCode)" }

        $stage = 'output'
        # 5. Discover the served entry (index.html) and the native module from the output.
        $entry = @(Get-ChildItem -LiteralPath $outDir -Recurse -Filter 'index.html' -File | Sort-Object FullName)
        if ($entry.Count -eq 0) { throw 'ENTRY_MISSING: no index.html in the publish output' }
        $entryRel = [IO.Path]::GetRelativePath($outDir, $entry[0].FullName) -replace '\\', '/'
        $record['entry'] = $entryRel
        $wasm = @(Get-ChildItem -LiteralPath $outDir -Recurse -File | Where-Object { $_.Extension -in '.wasm', '.a' } |
            ForEach-Object { [ordered]@{ path = ([IO.Path]::GetRelativePath($outDir, $_.FullName) -replace '\\', '/'); bytes = $_.Length
                sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() } } |
            Sort-Object { $_.path })
        if ($wasm.Count -eq 0) { throw 'NATIVE_MODULE_MISSING: no .wasm or .a in the publish output' }
        $record['wasm'] = $wasm
        $record['total_bytes'] = [long]((Get-ChildItem -LiteralPath $outDir -Recurse -File | Measure-Object Length -Sum).Sum)

        # 6. Actual configuration evidence: the trimming/AOT/bootstrap facts the output itself
        #    carries. Anything not detectable is recorded as null, never invented.
        $config = [ordered]@{}
        $boot = @($wasm | Where-Object { $_.path -match 'dotnet\.runtime|mono-config|bootstrapper' })
        $config['native_runtime_wasm'] = @($boot | ForEach-Object { $_.path })
        $runtimeConfig = @(Get-ChildItem -LiteralPath $outDir -Recurse -Filter '*.runtimeconfig.json' -File | Select-Object -First 1)
        if ($runtimeConfig) { $config['runtimeconfig'] = (Get-Content $runtimeConfig.FullName -Raw) }
        $aot = @($wasm | Where-Object { $_.path -match '\.aot\.|\.dll\.aot' })
        $config['aot_artifacts'] = @($aot | ForEach-Object { $_.path })
        $trimLines = @(Select-String -LiteralPath $logPath -Pattern 'Trimmed|trimming|illink|ILLink' -ErrorAction SilentlyContinue |
            ForEach-Object { $_.Line } | Select-Object -First 20)
        $config['trim_log_lines'] = @($trimLines)
        $config['bootstrap_refs'] = @(Select-String -LiteralPath $entry[0].FullName -Pattern '(?:src|href)="([^"]+)"' -AllMatches |
            ForEach-Object { $_.Matches } | ForEach-Object { $_.Groups[1].Value } | Select-Object -First 40)
        $record['config'] = $config
        $record['status'] = 'ok'
    }
    catch {
        $record['failure'] = [ordered]@{ reason = $_.Exception.Message; stage = $stage }
        $_.Exception.Message | Add-Content -LiteralPath $logPath
    }
    finally {
        $record['finished_utc'] = (Get-Date).ToUniversalTime().ToString('o')
        $record['wall_s'] = [math]::Round(((Get-Date).ToUniversalTime() - $startedUtc).TotalSeconds, 1)
        # Never merge an interrupted attempt: a failed publish's partial output is removed.
        if ($record['status'] -ne 'ok' -and $record.Contains('out_dir')) {
            $partial = Join-Path $OutRoot $record['out_dir']
            if (Test-Path -LiteralPath $partial) {
                try { Remove-Item -LiteralPath $partial -Recurse -Force }
                catch { "cleanup failed: $($_.Exception.Message)" | Add-Content -LiteralPath $logPath }
            }
        }
        $record | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $RecordsDir "$App.json") -Encoding utf8NoBOM
        # The summary is rewritten per app, so one unexpected crash still leaves both records readable.
        $allSoFar = @(Get-ChildItem -LiteralPath $RecordsDir -Filter '*.json' -File | Where-Object { $_.Name -ne 'publish-summary.json' } |
            ForEach-Object { Get-Content $_.FullName -Raw | ConvertFrom-Json -AsHashtable })
        $allSoFar | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $RecordsDir 'publish-summary.json') -Encoding utf8NoBOM
        "PUBLISH_RECORD app=$App status=$($record['status']) build=$buildId" | Add-Content -LiteralPath $logPath
    }
    return $record
}

$failed = @()
foreach ($app in $Apps) {
    # One failure never stops the other app; the record is already on disk from the finally block.
    # The last output is the record: the git calls before it also write to the pipeline.
    try {
        $rec = @(Publish-One $app)[-1]
        if ($rec.status -ne 'ok') { $failed += "${app}: $($rec.failure.reason)" }
    }
    catch {
        Write-Host "PUBLISH_ONE_UNEXPECTED ${app}: $_"
        $failed += "${app}: unexpected: $_"
    }
}
if ($failed.Count -gt 0) {
    Write-Host "PUBLISH_BASELINE_PARTIAL failed=$($failed.Count): $($failed -join '; ')"
    exit 1
}
Write-Host "PUBLISH_BASELINE_OK apps=$($Apps -join ',')"

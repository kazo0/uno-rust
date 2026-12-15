#Requires -Version 7
<#
.SYNOPSIS
  TOOL-04 Uno baseline: publish a pinned Chefs/Gallery for Skia Desktop (Windows x64),
  measure size, capture EventPipe startup/frame traces, analyse them into results.json.

.DESCRIPTION
  Idempotent and incremental. The first invocation for an app/config cell clones the
  pinned upstream SHA, publishes the size build and the traced build, and records runs
  1..N. Re-running with a larger -Runs appends only the missing runs; existing publishes
  are reused unless -Force is passed. Run state accumulates in baseline/results.json.

  -Sha defaults to the upstream HEAD resolved with `git ls-remote` on first use; later
  runs keep the already-checked-out SHA unless -Sha or -Force is given, so the pin does
  not move under an existing results.json.

.EXAMPLE
  pwsh -File baseline/run.ps1 -App chefs -Config default -Runs 5
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidateSet('chefs', 'gallery')][string]$App,
    [Parameter(Mandatory = $true)][ValidateSet('default', 'aggressive', 'untrimmed')][string]$Config,
    [int]$Runs = 1,
    [string]$Sha,
    [switch]$Force,
    # Caps for every dotnet publish this script starts; a capped publish is killed and recorded.
    [double]$PublishTimeoutMinutes = 120,
    [double]$PublishMaxWorkingSetGB = 32,
    [int]$SampleSeconds = 60,
    [string[]]$ExtraPublishArgs = @()
)

$ErrorActionPreference = 'Stop'

$BaselineDir = $PSScriptRoot
$Work = Join-Path $BaselineDir '.work'
$OutRoot = Join-Path $Work 'out'
$HookOut = Join-Path $Work 'hook'
$AttemptsDir = Join-Path $Work 'attempts'
$TracesDir = Join-Path $BaselineDir 'traces'
$ResultsPath = Join-Path $BaselineDir 'results.json'
$AnalyzePath = Join-Path $BaselineDir 'analyze.cs'
$HookProject = Join-Path $BaselineDir 'frame-hook'

$Apps = @{
    chefs   = @{ Url = 'https://github.com/unoplatform/uno.chefs'; Project = 'Chefs/Chefs.csproj' }
    gallery = @{ Url = 'https://github.com/unoplatform/uno.gallery'; Project = 'Uno.Gallery/Uno.Gallery.csproj' }
}
$appInfo = $Apps[$App]

function Invoke-Git {
    param([string]$Dir, [string[]]$Arguments)
    $out = & git -C $Dir @Arguments 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "git $($Arguments -join ' ') failed: $out"
    }
    return $out
}

function Get-PublishArgs {
    param([string]$OutDir, [switch]$Traced)
    $arguments = @(
        'publish', $appInfo.Project, '-c', 'Release', '-f', $tfm, "-p:TargetFrameworkOverride=$tfm",
        '-r', 'win-x64', '--self-contained',
        "-p:AfterTargetFrameworkInferenceTargets=$(Join-Path $HookProject 'BaselinePublish.props')"
    ) + $configFlags + @('-o', $OutDir)
    # Trimming disables both startup hooks and user EventSources by default.
    # Traced.targets roots the reference facades the external hook binds to (trimming sweeps them).
    if ($Traced) {
        $arguments += @('-p:StartupHookSupport=true', '-p:EventSourceSupport=true',
            "-p:CustomAfterMicrosoftCommonTargets=$(Join-Path $HookProject 'Traced.targets')")
    }
    return , $arguments
}

# The stamp sits next to the output directory, not inside it, so publish_bytes never counts it.
function Get-StampPath { param([string]$OutDir) return "$OutDir.stamp.json" }

function Read-Stamp {
    param([string]$OutDir)
    $p = Get-StampPath $OutDir
    if (-not (Test-Path $p)) { return $null }
    return Get-Content $p -Raw | ConvertFrom-Json -AsHashtable -DateKind String
}

# WR-09: a publish is reused only when it was built from this SHA, with this SDK and these arguments.
function Test-PublishCurrent {
    param([string]$OutDir, [string[]]$Arguments)
    $stamp = Read-Stamp $OutDir
    if (-not $stamp) { return $false }
    return $stamp['app_sha'] -eq $appSha -and $stamp['dotnet_sdk'] -eq $dotnetSdk -and
        $stamp['publish_args'] -eq ($Arguments -join ' ')
}

# Processes started by the publish (MSBuild nodes, ILLink): descendants of RootPid created after
# it started (guards against PID reuse), plus any ILLink whose command line names this app.
# ILLink is matched through the tree too because its arguments travel in a response file under
# %TEMP%, so its command line rarely names the project.
function Get-PublishProcesses {
    param([int]$RootPid, [datetime]$Since)
    $all = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($RootPid)
    do {
        $added = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and $p.CreationDate -ge $Since -and $ids.Add([int]$p.ProcessId)) { $added = $true }
        }
    } while ($added)
    $projObj = Join-Path (Split-Path (Join-Path $src $appInfo.Project) -Parent) 'obj'
    $tree = @($all | Where-Object { $_.ProcessId -ne $RootPid -and $ids.Contains([int]$_.ProcessId) })
    $illink = @($all | Where-Object {
            $_.CommandLine -and $_.CommandLine -like '*illink.dll*' -and ($ids.Contains([int]$_.ProcessId) -or
                $_.CommandLine.Contains($src, [StringComparison]::OrdinalIgnoreCase) -or
                $_.CommandLine.Contains($projObj, [StringComparison]::OrdinalIgnoreCase))
        })
    return [pscustomobject]@{ Tree = $tree; Illink = $illink }
}

# Last MSBuild file-log line naming the ILLink step or a target, else the last non-empty line.
function Get-PublishStage {
    param([string]$LogPath)
    if (-not (Test-Path $LogPath)) { return '' }
    try {
        $fs = [System.IO.File]::Open($LogPath, 'Open', 'Read', 'ReadWrite')
        try {
            $len = [int][Math]::Min($fs.Length, 65536)
            [void]$fs.Seek(-$len, 'End')
            $buf = [byte[]]::new($len)
            $read = $fs.Read($buf, 0, $len)
        }
        finally { $fs.Dispose() }
    }
    catch { return '' }
    $lines = @([System.Text.Encoding]::UTF8.GetString($buf, 0, $read) -split "`r?`n" | Where-Object { $_.Trim() })
    $hit = $lines | Where-Object { $_ -match 'Optimizing assemblies for size' -or $_ -match '^\s*[A-Za-z_][\w.]*:\s*$' } |
        Select-Object -Last 1
    if (-not $hit) { $hit = $lines | Select-Object -Last 1 }
    $s = "$hit".Trim()
    if ($s.Length -gt 200) { $s = $s.Substring(0, 200) }
    return $s
}

# Set by Publish-App when a publish is capped or fails; section 3 turns it into the cell's failure.
$script:publishAttempt = $null

function Publish-App {
    param([string]$OutDir, [string[]]$Arguments, [ValidateSet('size', 'traced')][string]$Kind)
    $arguments = $Arguments
    $stampPath = Get-StampPath $OutDir
    if (Test-Path $stampPath) { Remove-Item $stampPath -Force }
    if (Test-Path $OutDir) { Remove-Item $OutDir -Recurse -Force }

    # Feature switches (EventSourceSupport, StartupHookSupport, ...) are substituted into the
    # trimmed assemblies at ILLink time, and ILLink is incremental: a publish that only changes
    # those properties silently reuses the previous trim from obj/. Start every publish clean.
    $projDir = Split-Path (Join-Path $src $appInfo.Project) -Parent
    foreach ($d in 'bin', 'obj') {
        $p = Join-Path $projDir $d
        if (Test-Path $p) { Remove-Item $p -Recurse -Force }
    }

    # PublishTrimmed travels as an environment variable, not -p:, so the injected
    # BaselinePublish.props can turn it off for .NETStandard build-time references
    # (gallery's SourceGenerators) that reject trimming with NETSDK1124. A -p: value
    # is global and cannot be overridden per project.
    # 'untrimmed' is the fallback size ceiling (no trimming, no single-file, no R2R), used
    # where the trimmed publish did not complete; it is NOT the D-10 default-trimmed figure.
    if ($Config -ne 'untrimmed') { $env:PublishTrimmed = 'true' }
    Write-Host ("PublishTrimmed=$($Config -ne 'untrimmed') (env) dotnet " + ($arguments -join ' '))

    # The stamp keeps the measured argument list; the build-server switch and the file logger
    # only change how the publish is supervised, not what it produces.
    $startedUtc = (Get-Date).ToUniversalTime()
    $baseName = "$App-$Config-$Kind-$($startedUtc.ToString('yyyyMMddTHHmmssZ'))"
    $logPath = Join-Path $AttemptsDir "$baseName.msbuild.log"
    $samplesPath = Join-Path $AttemptsDir "$baseName.jsonl"
    $psi = [System.Diagnostics.ProcessStartInfo]::new('dotnet')
    foreach ($a in @($arguments) + @('--disable-build-servers', "-flp:LogFile=$logPath;Verbosity=normal")) {
        $psi.ArgumentList.Add($a)
    }
    $psi.UseShellExecute = $false
    $psi.WorkingDirectory = $src

    $samples = [System.Collections.Generic.List[object]]::new()
    $illinkCmd = $null
    $illinkVersion = $null
    $illinkCpu = $null
    $illinkPeak = $null
    $reason = $null
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        $proc = [System.Diagnostics.Process]::Start($psi)
        $since = $proc.StartTime
        while (-not $proc.WaitForExit($SampleSeconds * 1000)) {
            $sample = [ordered]@{
                utc       = (Get-Date).ToUniversalTime().ToString('o')
                elapsed_s = [Math]::Round($sw.Elapsed.TotalSeconds, 1)
                stage     = Get-PublishStage $logPath
            }
            $il = (Get-PublishProcesses -RootPid $proc.Id -Since $since).Illink | Select-Object -First 1
            $ilProc = if ($il) { Get-Process -Id $il.ProcessId -ErrorAction SilentlyContinue }
            if ($ilProc) {
                if (-not $illinkCmd) {
                    $illinkCmd = $il.CommandLine
                    if ($illinkCmd -match 'microsoft\.net\.illink\.tasks[\\/]([^\\/]+)') { $illinkVersion = $Matches[1] }
                }
                $sample.illink_pid = $il.ProcessId
                $sample.illink_cpu_s = [Math]::Round($ilProc.TotalProcessorTime.TotalSeconds, 1)
                $sample.illink_ws_gb = [Math]::Round($ilProc.WorkingSet64 / 1GB, 2)
                $sample.illink_peak_ws_gb = [Math]::Round($ilProc.PeakWorkingSet64 / 1GB, 2)
                $illinkCpu = $sample.illink_cpu_s
                $illinkPeak = [Math]::Max([double]$illinkPeak, $sample.illink_peak_ws_gb)
            }
            $samples.Add($sample)
            Add-Content -Path $samplesPath -Value ($sample | ConvertTo-Json -Compress) -Encoding utf8
            Write-Host ("[publish $Kind] {0,7:N0} s  ILLink cpu {1} s ws {2} GB  | {3}" -f $sample.elapsed_s,
                $sample.illink_cpu_s, $sample.illink_ws_gb, $sample.stage)

            if ($sw.Elapsed.TotalMinutes -gt $PublishTimeoutMinutes) { $reason = 'timeout' }
            elseif ($sample.illink_ws_gb -gt $PublishMaxWorkingSetGB) { $reason = 'memory_cap' }
            if ($reason) {
                Write-Host "[publish $Kind] $reason cap hit, killing the publish tree (pid $($proc.Id))"
                $pids = @((Get-PublishProcesses -RootPid $proc.Id -Since $since).Tree | ForEach-Object ProcessId)
                & taskkill /PID $proc.Id /T /F 2>&1 | Out-Null
                Start-Sleep -Seconds 2
                $left = Get-PublishProcesses -RootPid $proc.Id -Since $since
                @($pids) + @($left.Tree + $left.Illink | ForEach-Object ProcessId) | Sort-Object -Unique |
                    ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
                break
            }
        }
        if (-not $reason) {
            $proc.WaitForExit()
            if ($proc.ExitCode -ne 0) { $reason = "exit $($proc.ExitCode)" }
        }
    }
    finally {
        Remove-Item Env:PublishTrimmed -ErrorAction SilentlyContinue
    }
    $wallS = [Math]::Round($sw.Elapsed.TotalSeconds, 1)

    if ($reason) {
        $last = if ($samples.Count) { $samples[$samples.Count - 1] } else { @{} }
        $script:publishAttempt = [ordered]@{
            reason            = $reason
            publish_kind      = $Kind
            publish_pid       = $proc.Id
            stage             = if ($last.stage) { $last.stage } else { Get-PublishStage $logPath }
            started_utc       = $startedUtc.ToString('o')
            ended_utc         = (Get-Date).ToUniversalTime().ToString('o')
            wall_s            = $wallS
            illink_cpu_s      = $last.illink_cpu_s
            illink_ws_gb      = $last.illink_ws_gb
            illink_peak_ws_gb = $illinkPeak
            illink_version    = $illinkVersion
            illink_cmdline    = $illinkCmd
            timeout_minutes   = $PublishTimeoutMinutes
            max_ws_gb         = $PublishMaxWorkingSetGB
            sample_seconds    = $SampleSeconds
            samples           = @($samples)
            samples_file      = "baseline/.work/attempts/$baseName.jsonl"
        }
        throw "dotnet publish ($Kind) failed: $reason"
    }

    [ordered]@{
        app_sha      = $appSha
        dotnet_sdk   = $dotnetSdk
        config       = $Config
        publish_args = $arguments -join ' '
        finished_utc = (Get-Date).ToUniversalTime().ToString('o')
        stats        = [ordered]@{
            wall_s            = $wallS
            illink_cpu_s      = $illinkCpu
            illink_peak_ws_gb = $illinkPeak
            illink_version    = $illinkVersion
        }
    } | ConvertTo-Json | Set-Content -Path $stampPath -Encoding utf8
}

# Earlier failures of a cell survive every rewrite of it.
function Get-PreviousAttempts {
    param($Stored)
    $list = [System.Collections.Generic.List[object]]::new()
    if ($Stored) {
        foreach ($a in @($Stored['previous_attempts'])) { if ($a) { $list.Add($a) } }
        if ($Stored['failure']) { $list.Add($Stored['failure']) }
    }
    return , $list.ToArray()
}

function Read-Results {
    $r = [ordered]@{}
    if (Test-Path $ResultsPath) {
        $existing = Get-Content $ResultsPath -Raw | ConvertFrom-Json -AsHashtable
        foreach ($key in $existing.Keys) { $r[$key] = $existing[$key] }
    }
    return $r
}

function Get-Median {
    param($Values)
    $sorted = @($Values | Where-Object { $null -ne $_ } | Sort-Object)
    if ($sorted.Count -eq 0) { return $null }
    $mid = [int][Math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2 -eq 1) { return $sorted[$mid] }
    return ($sorted[$mid - 1] + $sorted[$mid]) / 2.0
}

New-Item -ItemType Directory -Force -Path $Work, $OutRoot, $HookOut, $TracesDir, $AttemptsDir | Out-Null

# --- 1. Source at a pinned SHA -------------------------------------------------
$src = Join-Path $Work $App
if (-not (Test-Path (Join-Path $src '.git'))) {
    New-Item -ItemType Directory -Force -Path $src | Out-Null
    Invoke-Git $src @('init', '-q') | Out-Null
    Invoke-Git $src @('remote', 'add', 'origin', $appInfo.Url) | Out-Null
}

# On an unborn branch `git rev-parse HEAD` still prints "HEAD" on stdout (exit 128),
# so use --verify, which prints nothing and fails cleanly.
$current = (& git -C $src rev-parse --verify --quiet HEAD)
if ($LASTEXITCODE -ne 0 -or -not $current) { $current = $null }
$target = if ($Sha) { $Sha }
          elseif ($current) { $current.Trim() }
          else { ((& git ls-remote $appInfo.Url HEAD) -split "`t")[0].Trim() }

if (-not $current -or $current.Trim() -ne $target -or $Force) {
    Write-Host "Fetching $App at $target"
    Invoke-Git $src @('fetch', '--depth', '1', 'origin', $target) | Out-Null
    Invoke-Git $src @('checkout', '-q', '--detach', 'FETCH_HEAD') | Out-Null
}
$appSha = (& git -C $src rev-parse --verify --quiet HEAD)
if ($LASTEXITCODE -ne 0 -or -not $appSha) { throw "no SHA checked out in $src" }
$appSha = $appSha.Trim()

# --- 2. Provenance -------------------------------------------------------------
$globalJsonPath = Join-Path $src 'global.json'
$unoSdk = ''
if (Test-Path $globalJsonPath) {
    $raw = Get-Content $globalJsonPath -Raw
    try { $unoSdk = ($raw | ConvertFrom-Json).'msbuild-sdks'.'Uno.Sdk' } catch { }
    if (-not $unoSdk) { $unoSdk = ([regex]::Match($raw, '"Uno\.Sdk"\s*:\s*"([^"]+)"')).Groups[1].Value }
}

$csprojPath = Join-Path $src $appInfo.Project
$tfm = ([regex]::Match((Get-Content $csprojPath -Raw), '(net\d+\.\d+-desktop)')).Groups[1].Value
if (-not $tfm) { throw "could not find a -desktop TFM in $csprojPath" }

Push-Location $src
try { $dotnetSdk = (& dotnet --version).Trim() } finally { Pop-Location }

$configFlags = @()  # PublishTrimmed is passed as an environment variable (see Publish-App)
if ($Config -eq 'untrimmed') {
    $configFlags += @('-p:PublishTrimmed=false', '-p:PublishSingleFile=false', '-p:PublishReadyToRun=false')
}
if ($Config -eq 'aggressive') {
    $configFlags += @('-p:PublishSingleFile=true', '-p:PublishReadyToRun=false')
}
$configFlags += @($ExtraPublishArgs | Where-Object { $_ })

$os = Get-CimInstance Win32_OperatingSystem
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$ramGb = [Math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
$cell = "$App-$Config"
$publishCommand = "PublishTrimmed=$($Config -ne 'untrimmed') (env) dotnet " + ((@('publish', $appInfo.Project, '-c', 'Release', '-f', $tfm, "-p:TargetFrameworkOverride=$tfm", '-r', 'win-x64', '--self-contained', '-p:AfterTargetFrameworkInferenceTargets=baseline/frame-hook/BaselinePublish.props') + $configFlags + @('-o', "baseline/.work/out/$App-$Config")) -join ' ')

Write-Host "App $App @ $appSha  Uno.Sdk $unoSdk  TFM $tfm  .NET SDK $dotnetSdk  config $Config"

# --- 3. Publish (size build, traced build) --------------------------------------
$outDir = Join-Path $OutRoot "$App-$Config"
$tracedDir = Join-Path $OutRoot "$App-$Config-traced"

$sizeArgs = Get-PublishArgs -OutDir $outDir
$tracedArgs = Get-PublishArgs -OutDir $tracedDir -Traced

$needSize = $Force -or -not (Test-Path $outDir) -or
    -not (Get-ChildItem $outDir -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1) -or
    -not (Test-PublishCurrent -OutDir $outDir -Arguments $sizeArgs)
$needTraced = $Force -or -not (Test-Path $tracedDir) -or
    -not (Get-ChildItem $tracedDir -Filter *.exe -File -ErrorAction SilentlyContinue | Select-Object -First 1) -or
    -not (Test-PublishCurrent -OutDir $tracedDir -Arguments $tracedArgs)
try {
    if ($needSize) { Publish-App -OutDir $outDir -Arguments $sizeArgs -Kind size }
    if ($needTraced) { Publish-App -OutDir $tracedDir -Arguments $tracedArgs -Kind traced }
}
catch {
    $attempt = $script:publishAttempt
    if (-not $attempt) { throw }
    # No local user name reaches the committed file.
    $json = $attempt | ConvertTo-Json -Depth 10
    $json = $json.Replace(($env:USERPROFILE | ConvertTo-Json).Trim('"'), '%USERPROFILE%')
    $attempt = $json | ConvertFrom-Json -AsHashtable -DateKind String

    $results = Read-Results
    $stored = if ($results.Contains($cell)) { $results[$cell] } else { $null }
    if ($stored -and @($stored['runs'] | Where-Object { $_ }).Count -gt 0) {
        Write-Host "publish failed ($($attempt['reason'])); $cell already holds measured runs, so results.json was not changed. Samples: $($attempt['samples_file'])"
        exit 1
    }
    $results[$cell] = [ordered]@{
        app                = $App
        config             = $Config
        repo_url           = $appInfo.Url
        app_sha            = $appSha
        uno_sdk            = $unoSdk
        tfm                = $tfm
        dotnet_sdk         = $dotnetSdk
        os                 = "$($os.Caption) $($os.Version)"
        cpu                = $cpu
        ram_gb             = $ramGb
        publish_flags      = @($configFlags)
        extra_publish_args = @($ExtraPublishArgs)
        publish_command    = $publishCommand
        status             = 'not_completed'
        failure            = $attempt
        previous_attempts  = Get-PreviousAttempts $stored
        runs               = @()
    }
    if (-not $results.Contains('_meta')) { $results['_meta'] = [ordered]@{} }
    $results['_meta']['generated_at'] = (Get-Date).ToUniversalTime().ToString('o')
    $results | ConvertTo-Json -Depth 20 | Set-Content -Path $ResultsPath -Encoding utf8
    Write-Host "publish failed ($($attempt['reason'])); recorded as not_completed in $cell. Samples: $($attempt['samples_file'])"
    exit 1
}
$tracedStamp = Read-Stamp $tracedDir
$publishStats = [ordered]@{ size = (Read-Stamp $outDir)['stats']; traced = $tracedStamp['stats'] }

# --- 4. Size measurement --------------------------------------------------------
$files = @(Get-ChildItem $outDir -Recurse -File)
$totalBytes = [long](($files | Measure-Object Length -Sum).Sum)
$largest = @($files | Sort-Object Length -Descending | Select-Object -First 20 | ForEach-Object {
        [ordered]@{
            path  = $_.FullName.Substring($outDir.Length + 1).Replace('\', '/')
            bytes = [long]$_.Length
        }
    })

$zipPath = Join-Path $Work "$App-$Config.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path (Join-Path $outDir '*') -DestinationPath $zipPath -CompressionLevel Optimal
$zipBytes = [long](Get-Item $zipPath).Length
Remove-Item $zipPath -Force

# Resolved native-graphics versions, from the publish's deps.json "libraries" keys.
function Get-DepsVersion {
    param([string]$Package)
    $deps = Get-ChildItem $outDir -Filter *.deps.json -File | Select-Object -First 1
    if (-not $deps) { return $null }
    $libs = (Get-Content $deps.FullName -Raw | ConvertFrom-Json -AsHashtable)['libraries']
    $key = $libs.Keys | Where-Object { $_ -like "$Package/*" } | Select-Object -First 1
    if ($key) { return $key.Split('/')[1] } else { return $null }
}
$skiaSharp = Get-DepsVersion 'SkiaSharp'
$harfBuzzSharp = Get-DepsVersion 'HarfBuzzSharp'
$unoWinUI = Get-DepsVersion 'Uno.WinUI'

# --- 5. Frame hook --------------------------------------------------------------
& dotnet build $HookProject -c Release -o $HookOut --nologo -v quiet
if ($LASTEXITCODE -ne 0) { throw 'frame-hook build failed' }
$hookDll = Join-Path $HookOut 'UnoBaselineFrameHook.dll'
if (-not (Test-Path $hookDll)) { throw "hook dll not found at $hookDll" }

# --- 6. Load accumulated results ------------------------------------------------
$results = Read-Results
$runList = [System.Collections.Generic.List[object]]::new()
$stored = if ($results.Contains($cell)) { $results[$cell] } else { $null }
$storedRuns = @(if ($stored -and $stored['runs']) { $stored['runs'] })

# WR-09: a cell holds runs from one build only. Discard stored runs when either publish was
# redone in this invocation (-Force, new SHA, new SDK or new arguments via the stamp) or the
# stored cell was measured at another SHA or SDK.
$resetReason = if ($needSize -or $needTraced) { 'publish redone' }
               elseif ($stored -and $stored['app_sha'] -ne $appSha) { "stored app_sha $($stored['app_sha']) differs" }
               elseif ($stored -and $stored['dotnet_sdk'] -ne $dotnetSdk) { "stored dotnet_sdk $($stored['dotnet_sdk']) differs" }
               else { $null }
if ($resetReason) {
    Write-Host "discarding $($storedRuns.Count) run(s): $resetReason"
    # Keep the trace directory in step with the cell.
    Get-ChildItem $TracesDir -File -ErrorAction SilentlyContinue | Where-Object {
        $_.Name -like "$App-$Config-*.nettrace" -or $_.Name -like "$App-$Config-*.speedscope.json"
    } | Remove-Item -Force
}
else {
    Write-Host "reusing $($storedRuns.Count) run(s)"
    foreach ($run in $storedRuns) { $runList.Add($run) }
}

# --- 7. Traced runs -------------------------------------------------------------
$exe = Get-ChildItem $tracedDir -Filter *.exe -File | Sort-Object Length -Descending | Select-Object -First 1
if (-not $exe) { throw "no executable in $tracedDir" }

for ($n = $runList.Count + 1; $n -le $Runs; $n++) {
    $traceName = "$App-$Config-$n.nettrace"
    $tracePath = Join-Path $TracesDir $traceName
    # dotnet-trace convert appends ".speedscope.json" to -o itself
    $speedscopePath = Join-Path $TracesDir "$App-$Config-$n"

    # Run 1 carries the CPU sampling profile (one per app/config, per the plan). dotnet-trace 10
    # renamed 'cpu-sampling' to 'dotnet-sampled-thread-time' for EventPipe collect on Windows;
    # runs 2..N use the runtime provider at Threading verbosity plus our EventSource,
    # so the startup-to-first-frame window is comparable across runs.
    $traceArgs = if ($n -eq 1) {
        @('--profile', 'dotnet-common,dotnet-sampled-thread-time', '--providers', 'Uno-Baseline')
    }
    else {
        @('--providers', 'Microsoft-Windows-DotNETRuntime:0x10000:Informational,Uno-Baseline')
    }

    Write-Host "Trace run $n/$Runs -> $traceName"
    $env:DOTNET_STARTUP_HOOKS = $hookDll
    try {
        Push-Location $tracedDir
        try {
            & dotnet-trace collect @traceArgs --duration 00:00:20 -o $tracePath -- $exe.FullName
            if ($LASTEXITCODE -ne 0) { throw "dotnet-trace failed (exit $LASTEXITCODE)" }
        }
        finally { Pop-Location }
    }
    finally {
        Remove-Item Env:DOTNET_STARTUP_HOOKS -ErrorAction SilentlyContinue
        Get-Process -Name $exe.BaseName -ErrorAction SilentlyContinue | Where-Object {
            try { $_.Path -and $_.Path.StartsWith($tracedDir, [StringComparison]::OrdinalIgnoreCase) } catch { $false }
        } | Stop-Process -Force -ErrorAction SilentlyContinue
    }

    & dotnet-trace convert --format Speedscope -o $speedscopePath $tracePath
    if ($LASTEXITCODE -ne 0) { Write-Warning "speedscope conversion failed for $traceName" }

    $partPath = Join-Path $Work 'analysis-part.json'
    Push-Location $BaselineDir
    try {
        & dotnet run $AnalyzePath -- $partPath $tracePath
        if ($LASTEXITCODE -ne 0) { throw "analyze.cs failed for $traceName" }
    }
    finally { Pop-Location }

    $analysis = @(Get-Content $partPath -Raw | ConvertFrom-Json)[0]
    $runList.Add([ordered]@{
            n                   = $n
            app_sha             = $appSha
            dotnet_sdk          = $dotnetSdk
            traced_publish_utc  = $tracedStamp['finished_utc']
            trace               = "traces/$traceName"
            speedscope          = "traces/$App-$Config-$n.speedscope.json"
            cpu_sampling        = ($n -eq 1)
            first_frame_ms      = $analysis.first_frame_ms
            frame_count         = $analysis.frame_count
            frame_p50_ms        = $analysis.frame_p50_ms
            frame_p95_ms        = $analysis.frame_p95_ms
            frame_max_ms        = $analysis.frame_max_ms
            hook_mode           = $analysis.hook_mode
            subscribe_path      = $analysis.subscribe_path
            subscribe_queued_ms = $analysis.subscribe_queued_ms
            subscribed_ms       = $analysis.subscribed_ms
            hook_errors         = @($analysis.hook_errors)
            first_event_provider = $analysis.first_event_provider
            first_event_name    = $analysis.first_event_name
            first_event_ms      = $analysis.first_event_ms
        })
}

# --- 8. Aggregate and persist ---------------------------------------------------
$tail = @($runList | Select-Object -Skip 1)
if ($tail.Count -eq 0) { $tail = @($runList) }
$tailFirstFrame = @($tail | ForEach-Object { $_['first_frame_ms'] } | Where-Object { $null -ne $_ })
$p50s = @($runList | ForEach-Object { $_['frame_p50_ms'] } | Where-Object { $null -ne $_ })
$p95s = @($runList | ForEach-Object { $_['frame_p95_ms'] } | Where-Object { $null -ne $_ })
$maxs = @($runList | ForEach-Object { $_['frame_max_ms'] } | Where-Object { $null -ne $_ })

$results[$cell] = [ordered]@{
    app                        = $App
    config                     = $Config
    repo_url                   = $appInfo.Url
    app_sha                    = $appSha
    uno_sdk                    = $unoSdk
    skiasharp                  = $skiaSharp
    harfbuzzsharp              = $harfBuzzSharp
    uno_winui                  = $unoWinUI
    tfm                        = $tfm
    dotnet_sdk                 = $dotnetSdk
    os                         = "$($os.Caption) $($os.Version)"
    cpu                        = $cpu
    ram_gb                     = $ramGb
    status                     = 'measured'
    previous_attempts          = Get-PreviousAttempts $stored
    publish_flags              = @($configFlags)
    extra_publish_args         = @($ExtraPublishArgs)
    publish_command            = $publishCommand
    publish_stats              = $publishStats
    traced_publish_note        = "Traced runs use the same publish flags plus -p:StartupHookSupport=true -p:EventSourceSupport=true -p:CustomAfterMicrosoftCommonTargets=baseline/frame-hook/Traced.targets (roots 4 reference facades the hook binds to), into baseline/.work/out/$App-$Config-traced."
    cold_label                 = 'warm'
    cold_label_method          = 'The machine was not rebooted and the standby list was not flushed; every run is warm. The first run after publish is reported separately.'
    publish_bytes              = $totalBytes
    zip_bytes                  = $zipBytes
    largest_files              = $largest
    traced_exe                 = $exe.Name
    runs                       = @($runList)
    first_run_after_publish    = @($runList)[0]
    first_frame_median_ms_runs_2_to_n = Get-Median $tailFirstFrame
    first_frame_min_ms_runs_2_to_n    = if ($tailFirstFrame.Count) { ($tailFirstFrame | Measure-Object -Minimum).Minimum } else { $null }
    first_frame_max_ms_runs_2_to_n    = if ($tailFirstFrame.Count) { ($tailFirstFrame | Measure-Object -Maximum).Maximum } else { $null }
    frame_p50_median_ms        = Get-Median $p50s
    frame_p95_median_ms        = Get-Median $p95s
    frame_max_ms               = if ($maxs.Count) { ($maxs | Measure-Object -Maximum).Maximum } else { $null }
}

$results['_meta'] = [ordered]@{
    generated_at              = (Get-Date).ToUniversalTime().ToString('o')
    tool                      = 'baseline/run.ps1 + baseline/analyze.cs (Microsoft.Diagnostics.Tracing.TraceEvent 4.0.2)'
    first_frame_definition    = 'Milliseconds from the earliest event the app process emitted in the trace to the first Uno-Baseline FirstFrame event. The EventPipe session is enabled before the process launches, so the earliest event is the first managed-runtime event of the process, not the OS process-creation instant.'
    frame_interval_definition = 'Nearest-rank percentiles of the deltas between consecutive Uno-Baseline Frame events over the 20 s window.'
    cold_label                = 'warm: no reboot and no standby-list flush before any run.'
    traced_build_difference   = 'Traced runs use the same publish flags plus -p:StartupHookSupport=true -p:EventSourceSupport=true and frame-hook/Traced.targets, which roots System.Runtime, System.Threading, System.Threading.Thread and System.Diagnostics.Tracing facades (trimming disables startup hooks and user EventSources by default and sweeps facades the hook binds to).'
    deviation_d09             = 'TOOL-04 covers Skia Desktop on Windows x64 only (D-09); the WASM baseline is deferred to Phase 10.'
}

$results | ConvertTo-Json -Depth 20 | Set-Content -Path $ResultsPath -Encoding utf8
Write-Host "Wrote $ResultsPath ($($runList.Count) run(s) for $cell)"

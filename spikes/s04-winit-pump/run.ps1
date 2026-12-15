# SPIKE-04: measure the pump during the Windows modal loops for each workaround.
# Local, interactive desktop only (SendInput drives the real cursor); never run in CI.
# Exit 0 when at least one workaround meets the bar; prints WINNER=<workaround>.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$secs = 3
$exe = Join-Path $here 'target/release/s04-winit-pump.exe'
$runs = Join-Path $here 'target/runs'          # raw per-pump CSVs (large, not committed)
$log = Join-Path $here 'evidence/pump.log'

cargo build --release --quiet --manifest-path (Join-Path $here 'Cargo.toml')
if ($LASTEXITCODE -ne 0) { exit 2 }
New-Item -ItemType Directory -Force $runs, (Split-Path $log) | Out-Null

$os = (Get-CimInstance Win32_OperatingSystem)
$out = @(
    "# SPIKE-04 pump log, $(Get-Date -Format o)",
    "# $($os.Caption) build $($os.BuildNumber); winit 0.30.13, softbuffer 0.4.8, windows-sys 0.101.0",
    "# Per interaction ($secs s each): pumps per 100 ms bucket inside the modal interval [M], excluding",
    "# 'wake' pumps (those exist only because the helper posts every 50 ms and would mask a stalled timer).",
    "# Bar: MODAL_PUMP_MIN_PER_100MS > 0, COUNTER_ADVANCE >= half the 16 ms timer's expected ticks,",
    "# POSTS_DELIVERED > 0, FRAMES_AT_NEW_SIZE > 0 (caption hold: frames rendered during the hold)."
)
$passing = @()
foreach ($w in 'none', 'paint', 'settimer') {
    $out += '', "== workaround=$w =="
    $res = & $exe --workaround $w --auto-resize $secs --auto-caption-hold $secs --log (Join-Path $runs "$w.csv")
    $code = $LASTEXITCODE
    $out += $res
    $out += "exit=$code"
    if ($code -eq 0) {
        $pumps = [int](($res | Select-String 'PUMPS=(\d+)').Matches[0].Groups[1].Value)
        $passing += [pscustomobject]@{ Name = $w; Pumps = $pumps }
    }
}

# First-passing in RESEARCH order would pick 'paint', which passes only by busy-painting.
# Choose the cheapest passing workaround (fewest total pumps over the same run length).
$out += ''
if ($passing.Count -gt 0) {
    $win = ($passing | Sort-Object Pumps | Select-Object -First 1).Name
    $out += "PASSING=$(($passing | ForEach-Object { "$($_.Name):$($_.Pumps)pumps" }) -join ',')"
    $out += "WINNER=$win"
} else {
    $out += 'WINNER=NONE_PASSED'
}
$out | Set-Content -Encoding utf8 $log
$out | Select-Object -Last 2 | Write-Output
if ($passing.Count -eq 0) { exit 1 }
exit 0

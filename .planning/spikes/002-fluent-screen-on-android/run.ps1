# Builds the spike APK (no Gradle: cargo-ndk, aapt2, jar, zipalign, apksigner) and, with -Install, runs it
# on the connected device or emulator. Build both ABIs with: -Abi x86_64,arm64-v8a
param([string[]]$Abi = @('x86_64'), [switch]$Install, [switch]$Cpu, [string]$Serial)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$sdk = $env:ANDROID_HOME; $here = $PSScriptRoot; $repo = (Resolve-Path "$here/../../..").Path
$env:ANDROID_NDK_HOME = "$sdk\ndk\28.2.13676358"
$bt = "$sdk\build-tools\36.0.0"; $out = "$here\out"
$skia = "$repo\.cache\nuget\skiasharp.nativeassets.android.4.159.0"
if (-not (Test-Path "$skia\runtimes")) {
    $id = 'skiasharp.nativeassets.android'; New-Item -ItemType Directory -Force $skia | Out-Null
    Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$id/4.159.0/$id.4.159.0.nupkg" -OutFile "$skia.nupkg"
    dotnet nuget verify --all "$skia.nupkg" | Out-Null
    & "$env:SystemRoot\System32\tar.exe" -xf "$skia.nupkg" -C $skia runtimes
}
$map = @{ 'x86_64' = @('x86_64-linux-android', 'android-x64'); 'arm64-v8a' = @('aarch64-linux-android', 'android-arm64') }
if (Test-Path "$out\stage") { Remove-Item -Recurse -Force "$out\stage" }
Push-Location $here
try {
    foreach ($a in $Abi) {
        # Stock Android std spends one of bionic's 128 pthread keys per `thread_local!`; the core has
        # about 240. This flag plus a rebuilt std puts them all behind one key (see 001/README.md).
        $env:RUSTFLAGS = '-Zhas-thread-local=yes'
        cargo +nightly-2026-11-07 ndk -t $a -P 26 build --release "-Zbuild-std=std,panic_abort" --target-dir "$here\target\$a"
        $lib = New-Item -ItemType Directory -Force "$out\stage\lib\$a"
        Copy-Item "$here\target\$a\$($map[$a][0])\release\libuno_android_spike.so" $lib
        Copy-Item "$skia\runtimes\$($map[$a][1])\native\libSkiaSharp.so" $lib
    }
} finally { Pop-Location }
$pkg = "$out\assets\package"
foreach ($d in 'Fonts', 'Assets\Formats', 'Uno.Fonts.Fluent\Fonts') { New-Item -ItemType Directory -Force "$pkg\$d" | Out-Null }
Copy-Item "$repo\spikes\s01-skia-capi\assets\OpenSans-Regular.ttf", "$repo\spikes\s05-text\fonts\Noto*.ttf" "$pkg\Fonts"
Copy-Item "$repo\tests\assets\package\Uno.Fonts.Fluent\Fonts\uno-fluentui-assets.ttf" "$pkg\Uno.Fonts.Fluent\Fonts"
Copy-Item "$repo\tests\assets\package\Assets\Formats\uno-overalls.jpg" "$pkg\Assets\Formats"
Copy-Item "$repo\tests\assets\package\Assets\uno-overalls.png", "$repo\tests\assets\package\Assets\uno-overalls.scale-150.png" "$pkg\Assets"
& "$bt\aapt2.exe" link -o "$out\base.apk" --manifest "$here\AndroidManifest.xml" -I "$sdk\platforms\android-36\android.jar"
& "$env:JAVA_HOME\bin\jar.exe" uf "$out\base.apk" -C "$out" assets -C "$out\stage" lib # jar writes forward slashes; aapt2 -A on Windows does not
& "$bt\zipalign.exe" -f -P 16 4 "$out\base.apk" "$out\uno-spike.apk"
# The standard Android debug key; it signs nothing but local debug builds.
& "$bt\apksigner.bat" sign --ks "$HOME\.android\debug.keystore" --ks-pass pass:android "$out\uno-spike.apk"
Get-Item "$out\uno-spike.apk" | ForEach-Object { "APK $($_.FullName) $([math]::Round($_.Length / 1MB, 1)) MB" }
if ($Install) {
    $adb = @(if ($Serial) { '-s', $Serial }); $exe = "$sdk\platform-tools\adb.exe"
    & $exe @adb install -r "$out\uno-spike.apk"
    & $exe @adb shell setprop debug.uno.cpu $(if ($Cpu) { 1 } else { 0 })
    & $exe @adb logcat -c
    & $exe @adb shell am start -S -W -n platform.uno.rustspike/android.app.NativeActivity
    Start-Sleep 4
    & $exe @adb logcat -d -s unospike:V AndroidRuntime:E DEBUG:V
}

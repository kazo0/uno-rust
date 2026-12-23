#!/bin/bash
# build.sh sim|device raster|metal WORK_DIR SKIA_NUPKG_DIR   -> WORK_DIR/<sim|device>-<mode>/UnoSpike.app (unsigned)
# raster builds against this checkout's untouched core; metal builds in a copy with the patch applied.
set -euo pipefail
target=$1 mode=$2 work=$3 skia=$4
app=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$app/../../../.." && pwd)
rel=${app#"$repo"/}
if [ "$target" = sim ]; then triple=aarch64-apple-ios-sim sdk=iphonesimulator clang_t=arm64-apple-ios16.0-simulator rid=iossimulator plat=iPhoneSimulator
else triple=aarch64-apple-ios sdk=iphoneos clang_t=arm64-apple-ios16.0 rid=ios plat=iPhoneOS; fi
out=$work/$target-$mode; src=$out/src; mkdir -p "$src"
rsync -a --delete --exclude target --exclude .cache "$repo/Cargo.toml" "$repo/Cargo.lock" "$repo/crates" "$repo/apps" "$repo/tests" "$repo/spikes" "$src/"
mkdir -p "$src/$rel"; rsync -a --exclude Cargo.lock "$app/" "$src/$rel/"
cp "$repo/Cargo.lock" "$src/$rel/Cargo.lock"
flags=(); defs=()
if [ "$mode" = metal ]; then patch -s -p1 -d "$src" < "$app/../uno-gfx-skia-metal.patch"; flags=(--features metal); defs=(-DSPIKE_METAL); fi
export IPHONEOS_DEPLOYMENT_TARGET=16.0
(cd "$src/$rel" && cargo build --release --target $triple --target-dir "$out/target" -j "${JOBS:-4}" ${flags[@]+"${flags[@]}"})
b=$out/UnoSpike.app; rm -rf "$b"; mkdir -p "$b/Frameworks" "$b/package"
xcrun --sdk $sdk clang -target $clang_t -fobjc-arc -O2 ${defs[@]+"${defs[@]}"} "$app/main.m" "$out/target/$triple/release/libunospike.a" \
  -framework UIKit -framework QuartzCore -framework Metal -framework CoreGraphics -framework Foundation -Wl,-dead_strip \
  -Wl,-rpath,@executable_path/Frameworks -o "$b/unospike"
cp -R "$skia/runtimes/$rid/native/libSkiaSharp.framework" "$b/Frameworks/"
cp "$app/Info.plist" "$b/Info.plist"
/usr/libexec/PlistBuddy -c "Add :CFBundleSupportedPlatforms array" -c "Add :CFBundleSupportedPlatforms:0 string $plat" "$b/Info.plist"
mkdir -p "$b/package/Fonts"
cp "$repo/spikes/s01-skia-capi/assets/OpenSans-Regular.ttf" "$repo"/spikes/s05-text/fonts/*.ttf "$b/package/Fonts/"
cp -R "$repo/tests/assets/package/Assets" "$repo/tests/assets/package/Uno.Fonts.Fluent" "$b/package/"
du -sh "$b" "$b/unospike" "$b/Frameworks" "$b/package"

#!/bin/bash
# run.sh SIMULATOR_UDID WORK_DIR: drives the already installed spike app; screenshots land in WORK_DIR/shots.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); w=$2; rm -rf "$w/r.xcresult" "$w/shots"; mkdir -p "$w"
xcodebuild test -project "$here/Tap.xcodeproj" -scheme Tap -destination "platform=iOS Simulator,id=$1" -derivedDataPath "$w/dd" -resultBundlePath "$w/r.xcresult" > "$w/test.log" 2>&1 || echo "xcodebuild exit $?"
grep -E "error:|Test Case|\*\* TEST" "$w/test.log" | tail -8
xcrun xcresulttool export attachments --path "$w/r.xcresult" --output-path "$w/shots" >/dev/null

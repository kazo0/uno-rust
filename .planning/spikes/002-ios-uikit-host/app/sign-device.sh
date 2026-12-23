#!/bin/bash
# sign-device.sh APP PROFILE IDENTITY_SHA1: manual signing with an existing profile and certificate.
# Never talks to the Apple account.
set -euo pipefail
app=$1 profile=$2 id=$3
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
security cms -D -i "$profile" -o "$tmp/p.plist"
team=$(/usr/libexec/PlistBuddy -c "Print :TeamIdentifier:0" "$tmp/p.plist")
bundle=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Info.plist")
cat > "$tmp/e.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>application-identifier</key><string>$team.$bundle</string>
<key>com.apple.developer.team-identifier</key><string>$team</string>
<key>get-task-allow</key><true/>
</dict></plist>
P
cp "$profile" "$app/embedded.mobileprovision"
codesign -f -s "$id" --generate-entitlement-der "$app/Frameworks/libSkiaSharp.framework"
codesign -f -s "$id" --generate-entitlement-der --entitlements "$tmp/e.plist" "$app"
codesign --verify --deep --strict "$app" && echo signed

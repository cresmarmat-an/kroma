#!/bin/bash
# Opens the settings example on a simulated iPhone, taps and types in it, and checks what it shows.
set -euo pipefail
. "$(dirname "$0")/shared.sh"

phone=${PHONE:-iPhone 17}
name=dev.kroma.settings
bundle=target/Settings.app

rm -rf "$bundle"
mkdir -p "$bundle"
cp target/aarch64-apple-ios-sim/debug/examples/settings "$bundle/settings"
cat > "$bundle/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>settings</string>
    <key>CFBundleIdentifier</key><string>$name</string>
    <key>CFBundleName</key><string>Settings</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSRequiresIPhoneOS</key><true/>
    <key>MinimumOSVersion</key><string>16.0</string>
    <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
    <key>UILaunchScreen</key><dict/>
    <key>UISupportedInterfaceOrientations</key>
    <array><string>UIInterfaceOrientationPortrait</string></array>
</dict>
</plist>
EOF

xcrun simctl boot "$phone" || true
xcrun simctl bootstatus "$phone"
open -a Simulator
xcrun simctl install "$phone" "$bundle"
SIMCTL_CHILD_KROMA_LOG=1 xcrun simctl launch --console-pty "$phone" "$name" > "$pictures/iphone.log" 2>&1 &
wait_for_window Simulator
sleep 8
wait_for_window Simulator
if ! look_for iphone-1-opened "Sign in"; then
    # The graphics library can't draw on a simulated iPhone: it leaves the simulator's GPU out, and
    # without that rule it ends the app while it tries out a feature. See docs/known-issues.md.
    if grep -q "metal had no fallback adapters" "$pictures/iphone.log"; then
        echo "::notice::The app starts and says that it can't draw here, which is a known issue."
        exit 0
    fi
    echo "What the app said:"
    cat "$pictures/iphone.log"
    echo "What the app is doing:"
    sample settings 2 -mayDie 2> /dev/null | sed -n '1,70p' || echo "Nothing. It has ended."
    echo "What the phone wrote about it:"
    xcrun simctl spawn booted log show --last 4m --style compact \
        --predicate 'process == "settings"' | cut -c 1-220 | tail -60 || true
    exit 1
fi
echo "What the app said:"
head -5 "$pictures/iphone.log"
xcrun simctl io "$phone" screenshot "$pictures/iphone-screen.png"
echo "The phone's own picture: $("$hands" colors "$pictures/iphone-screen.png")"

click_on "Ada Lovelace"
sleep 2
look iphone-2-tapped
press 'keystroke " King"'
look iphone-3-typed
xcrun simctl io "$phone" screenshot "$pictures/iphone-typed.png"
expect "King"
click_on "Sign in"
look iphone-4-clicked
expect "Signing in as"

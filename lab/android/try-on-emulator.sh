#!/bin/sh
# Installs the phone check on a running emulator, uses it, and saves what the screen shows.
set -eu

apk=$1
pictures=$2
app=dev.kroma.lab
mkdir -p "$pictures"

picture() {
    adb exec-out screencap -p >"$pictures/$1.png"
}

adb install -r "$apk"
adb logcat -c
adb shell am start -W -n "$app/.LabActivity"
sleep 15
picture opened
# The typing field is at the top of the screen.
size=$(adb shell wm size | sed 's/.*: //')
width=${size%x*}
height=${size#*x}
adb shell input tap $((width / 2)) $((height / 9))
sleep 5
picture keyboard
adb shell dumpsys input_method | grep -E 'mInputShown|mServedView|KeyboardView' >"$pictures/keyboard.txt" || true
# Letters on the middle row of the emulator's own keyboard.
for across in 2 4 6; do
    adb shell input tap $((width * across / 10)) $((height * 83 / 100))
    sleep 1
done
picture typed
adb logcat -d >"$pictures/log.txt"
if ! adb shell pidof "$app"; then
    grep -E 'RustStdoutStderr|AndroidRuntime|DEBUG' "$pictures/log.txt" | tail -n 60
    echo "the phone check closed by itself" >&2
    exit 1
fi

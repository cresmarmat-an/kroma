#!/bin/bash
# Opens the settings example on this Mac, clicks and types in it, and checks what it shows.
set -euo pipefail
. "$(dirname "$0")/shared.sh"

target/release/examples/settings &
app=$!
trap 'kill $app 2>/dev/null || true' EXIT

wait_for_window settings
sleep 1
look mac-1-opened
expect "Sign in"

click_on "Ada Lovelace"
press 'keystroke "a" using command down'
press 'keystroke "Grace Hopper"'
look mac-2-typed
expect "You are called Grace Hopper"

press 'keystroke "a" using command down'
press 'keystroke "c" using command down'
echo "the clipboard holds: $(pbpaste)"
[ "$(pbpaste)" = "Grace Hopper" ]
printf 'grace@example.com' | pbcopy
press 'key code 48'
press 'keystroke "v" using command down'
click_on "Sign in"
look mac-3-clicked
expect "Signing in as grace@example.com"

echo "What VoiceOver gets to read:"
osascript -e 'tell application "System Events" to tell process "settings"
    get {role, description, value} of entire contents of window 1
end tell' || echo "(this Mac does not let a script look)"

before=$(ps -o cputime= -p $app)
sleep 20
echo "Processor time before and after 20 seconds of rest: $before, $(ps -o cputime= -p $app)"

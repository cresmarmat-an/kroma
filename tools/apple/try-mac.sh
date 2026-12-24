#!/bin/bash
# Opens the settings example on this Mac, clicks and types in it, and checks what it shows.
set -euo pipefail
. "$(dirname "$0")/shared.sh"

KROMA_LOG=1 target/release/examples/settings 2> "$pictures/mac.log" &
app=$!
trap 'kill $app 2>/dev/null || true' EXIT

wait_for_window settings
look_for mac-1-opened "Sign in" || { cat "$pictures/mac.log"; exit 1; }
echo "What the app said:"
head -5 "$pictures/mac.log"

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

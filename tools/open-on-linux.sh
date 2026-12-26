#!/bin/bash
# Opens programs in a window on a screen that nobody sees, takes a picture of each, and checks that
# it shows its color, stays open and rests. Needs xvfb and imagemagick.
# Use: tools/open-on-linux.sh <folder of the programs> <folder for the pictures> name=RRGGBB ...
set -euo pipefail

programs=$1
pictures=$2
shift 2
least_pixels=2000
# In hundredths of a second, during five seconds of rest.
most_work=50
most_looks=40
mkdir -p "$pictures"

# How many pixels of a picture have exactly this color.
count() {
    convert "$1" -fill black +opaque "#$2" -fill white -opaque "#$2" -format '%[fx:int(mean*w*h)]' info:
}

Xvfb :77 -screen 0 1440x1000x24 >/dev/null 2>&1 &
screen=$!
trap 'kill $screen 2>/dev/null || true' EXIT
export DISPLAY=:77
unset WAYLAND_DISPLAY
sleep 1

for pair in "$@"; do
    name=${pair%%=*}
    color=${pair#*=}
    KROMA_LOG=1 "$programs/$name" 2>"$pictures/$name.txt" &
    app=$!
    found=0
    # A computer without a graphics card takes its time for the first picture.
    for _ in $(seq $most_looks); do
        sleep 1
        if ! kill -0 $app 2>/dev/null; then
            cat "$pictures/$name.txt"
            echo "$name closed by itself"
            exit 1
        fi
        import -window root "$pictures/$name.png"
        found=$(count "$pictures/$name.png" "$color")
        [ "$found" -lt $least_pixels ] || break
    done
    if [ "$found" -lt $least_pixels ]; then
        echo "$name shows #$color in only $found pixels"
        exit 1
    fi
    # What moves when a window opens has to come to an end.
    sleep 2
    work() { awk '{print $14 + $15}' "/proc/$app/stat"; }
    before=$(work)
    sleep 5
    busy=$(($(work) - before))
    echo "$name: drew its color in $found pixels, and worked $((busy * 10)) ms in 5 s of rest"
    # The water in one and the frog in the other never stop.
    if [ "$busy" -gt $most_work ] && [ "$name" != leadline ] && [ "$name" != hopper ]; then
        echo "$name doesn't rest"
        exit 1
    fi
    kill $app
    wait $app 2>/dev/null || true
done

# Steps that the Mac check and the iPhone check have in common. Read by both, never run itself.

here=$(dirname "$0")
pictures=${PICTURES:-target/pictures}
mkdir -p "$pictures"
hands=$pictures/../hands
[ -x "$hands" ] || swiftc -O "$here/hands.swift" -o "$hands"

# Waits until a program has a window, and remembers where it is.
wait_for_window() {
    owner=$1
    for _ in $(seq 60); do
        if where=$("$hands" window "$owner" 2>/dev/null); then
            read -r number left top width height <<EOF
$where
EOF
            echo "$owner has a window of $width by $height"
            return
        fi
        sleep 0.5
    done
    echo "$owner never opened a window"
    return 1
}

# Takes a picture of the window and says what is in it.
look() {
    picture=$pictures/$1.png
    screencapture -x -o -l"$number" "$picture"
    echo "== $1: $("$hands" colors "$picture")"
    seen=$("$hands" words "$picture")
    printf '%s\n' "$seen" | cut -d ' ' -f 3- | sed 's/^/   /'
}

# Finds the first text in the last picture that contains some words. Reading them off a picture
# loses some spaces and capital letters, so neither counts.
find_words() {
    printf '%s\n' "$seen" | awk -v words="$1" '
        function plain(text) { gsub(/ /, "", text); return tolower(text) }
        { text = $0; sub(/^[^ ]+ [^ ]+ /, "", text) }
        index(plain(text), plain(words)) { print; found = 1; exit }
        END { exit !found }'
}

# Clicks the first text in the last picture that contains some words.
click_on() {
    place=$(find_words "$1") || {
        echo "\"$1\" is not on the screen"
        return 1
    }
    read -r across down _ <<EOF
$place
EOF
    "$hands" click \
        "$(echo "$left + $width * $across" | bc -l)" "$(echo "$top + $height * $down" | bc -l)"
    sleep 0.5
}

# Takes pictures until one shows some words. The shared Macs can need a minute for a first frame.
look_for() {
    for _ in $(seq "${PATIENCE:-20}"); do
        look "$1"
        if find_words "$2" > /dev/null; then
            echo "ok: \"$2\" is on the screen"
            return
        fi
        sleep 3
    done
    echo "\"$2\" never came on the screen"
    return 1
}

# Fails unless the last picture contains some words.
expect() {
    if find_words "$1" > /dev/null; then
        echo "ok: \"$1\" is on the screen"
    else
        echo "\"$1\" should be on the screen and is not"
        return 1
    fi
}

press() {
    osascript -e "tell application \"System Events\" to $1"
    sleep 0.5
}

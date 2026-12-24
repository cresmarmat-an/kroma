#!/bin/sh
# Fails when an app on Kroma would compile more outside crates than these ceilings allow.
# Lower a ceiling when a crate goes away. Raising one needs a reason in the commit message.
set -eu

check() {
    target=$1
    ceiling=$2
    crates=$(cargo tree --quiet --locked --package kroma --target "$target" \
        --edges normal,build --prefix none --format '{p}')
    count=$(printf '%s\n' "$crates" | cut -d ' ' -f 1,2 | sort -u | grep -cv '^kroma')
    echo "$target: $count of at most $ceiling"
    [ "$count" -le "$ceiling" ]
}

check x86_64-pc-windows-msvc 139
check x86_64-unknown-linux-gnu 238
check aarch64-linux-android 156

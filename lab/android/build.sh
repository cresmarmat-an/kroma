#!/bin/sh
# Builds the phone check into one APK. It needs only the Android SDK and NDK: no Gradle, no
# Android Studio project. The signing key is made for this build and thrown away with it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
lab=$(dirname "$here")
out=$lab/target/apk
sdk=${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}
ndk=${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to the Android NDK}}
least_android=26

newest() {
    find "$1" -mindepth 1 -maxdepth 1 -type d -name "$2" | sort -V | tail -n 1
}

tools=$(newest "$sdk/build-tools" '[0-9]*')
android_jar=$(newest "$sdk/platforms" 'android-[0-9]*')/android.jar
compilers=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin

rm -rf "$out"
mkdir -p "$out/classes"

build_for() {
    rust_target=$1
    folder=$2
    compiler=$compilers/$3$least_android-clang
    name=$(echo "$rust_target" | tr 'a-z-' 'A-Z_')
    # Newer phones load memory in pages of 16 KB, and refuse libraries laid out for 4 KB.
    env "CARGO_TARGET_${name}_LINKER=$compiler" \
        "CARGO_TARGET_${name}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384" \
        cargo build --release --locked --lib --manifest-path "$lab/Cargo.toml" --target "$rust_target"
    mkdir -p "$out/lib/$folder"
    cp "$lab/target/$rust_target/release/libkroma_lab.so" "$out/lib/$folder/"
}

for phone in ${PHONES:-arm64 arm32}; do
    case $phone in
        arm64) build_for aarch64-linux-android arm64-v8a aarch64-linux-android ;;
        arm32) build_for armv7-linux-androideabi armeabi-v7a armv7a-linux-androideabi ;;
        emulator) build_for x86_64-linux-android x86_64 x86_64-linux-android ;;
        *) echo "unknown phone: $phone" >&2; exit 1 ;;
    esac
done

javac --release 11 -classpath "$android_jar" -d "$out/classes" "$here"/java/dev/kroma/lab/*.java
find "$out/classes" -name '*.class' -exec "$tools/d8" --release --min-api $least_android \
    --lib "$android_jar" --output "$out" {} +
"$tools/aapt2" link -I "$android_jar" --manifest "$here/AndroidManifest.xml" -o "$out/loose.apk"
(cd "$out" && zip -q -r loose.apk classes.dex lib)
"$tools/zipalign" -f 4 "$out/loose.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/key.jks" -storepass kroma-lab -alias lab -keyalg RSA \
    -validity 3650 -dname 'CN=Kroma lab'
"$tools/apksigner" sign --ks "$out/key.jks" --ks-pass pass:kroma-lab \
    --out "$out/kroma-check.apk" "$out/aligned.apk"
echo "$out/kroma-check.apk"

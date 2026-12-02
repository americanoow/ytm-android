#!/usr/bin/env bash
# Builds the APK. Usage: android/build.sh [abi...]  (default arm64-v8a, every recent
# phone; x86_64 for the emulator). See android/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
. android/env.sh

abis=("$@")
[ ${#abis[@]} -gt 0 ] || abis=(arm64-v8a)
rm -rf android/app/src/main/jniLibs
for abi in "${abis[@]}"; do
    case "$abi" in
    arm64-v8a) target=aarch64-linux-android ;;
    x86_64) target=x86_64-linux-android ;;
    *) echo "unsupported ABI: $abi" >&2 && exit 1 ;;
    esac
    out="android/app/src/main/jniLibs/$abi"
    mkdir -p "$out"
    # --link-libcxx-shared: the video decoder is C++, and cargo-ndk puts libc++ beside it.
    cargo ndk -t "$abi" -P 30 --link-libcxx-shared -o android/app/src/main/jniLibs \
        build --locked --release --example ytm_rs_android --features android
    cp "${CARGO_TARGET_DIR:-target}/$target/release/examples/libytm_rs_android.so" "$out/"
done
(cd android && sh ./gradlew --no-daemon assembleRelease)
echo "APK: android/app/build/outputs/apk/release/app-release.apk"

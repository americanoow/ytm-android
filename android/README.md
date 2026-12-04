# ytm-rs on Android

The app is the same Rust code as on the desktop, loaded as a library by a small Java
project: `app/src/main/java` (window and keyboard, playback service, sign-in) and
`../src/android/` (the Rust side of the bridge). What isn't there yet is listed in
[ANDROID_PARITY.md](../ANDROID_PARITY.md).

Needs Android 11 or later; built for Android 17 (API 37).

## Building

You need a JDK 17, the Android SDK with `platforms/android-37.0` and an NDK (r28 or
later), Rust with the target, and cargo-ndk:

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk
bash android/build.sh
```

The APK is at `android/app/build/outputs/apk/release/app-release.apk`. It is signed with
your debug key unless `ANDROID_KEYSTORE`, `ANDROID_KEYSTORE_PASSWORD`,
`ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD` say otherwise.

On Windows, run it from Git Bash. It also needs the MSVC Rust toolchain with the same
target (`rustup toolchain install stable-x86_64-pc-windows-msvc -t aarch64-linux-android`),
the SDK's `cmake` package, and libclang (`pip install --user libclang`).

For the emulator, add the `x86_64-linux-android` target and run
`bash android/build.sh x86_64`.

## Installing and logs

```sh
adb install -r android/app/build/outputs/apk/release/app-release.apk
adb logcat -s ytm-rs
```

Or copy the APK to the phone and open it, allowing installs from that app. On Samsung
phones, turn off Auto Blocker (Settings › Security and privacy) if it refuses.

## Signing in

**Sign in** opens Google's own sign-in page in a web view, where you give the account, its
password and any second step. Once YouTube Music loads, the app keeps that session's
cookies in its private folder and clears the view. Google can refuse sign-ins from a web
view at any time. Moving playlists from Spotify asks for its `sp_dc` cookie, pasted from a
browser: it's as good as the password, so don't send it through anything you don't trust.


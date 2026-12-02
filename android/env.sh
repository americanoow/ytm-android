# Sourced by android/build.sh: the NDK, and libclang for bindgen (QuickJS's bindings).
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$LOCALAPPDATA/Android/Sdk}}"
export ANDROID_HOME="$SDK"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"

case "$(uname -s)" in
MINGW* | MSYS*)
    # The windows-gnu toolchain can't build host tools without MinGW; use MSVC.
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable-x86_64-pc-windows-msvc}"
    for dir in "$SDK"/cmake/*/bin; do PATH="$PATH:$(cygpath -u "$dir")"; done
    # The NDK ships no libclang on Windows: `pip install --user libclang`.
    if [ -z "${LIBCLANG_PATH:-}" ]; then
        LIBCLANG_PATH="$(python -c 'import clang, os; print(os.path.join(os.path.dirname(clang.__file__), "native"))')"
        export LIBCLANG_PATH
    fi
    resource="$(cygpath -m "$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/lib/clang/* | head -1)")"
    # Its compiler headers (stdbool.h…), which pip's libclang comes without.
    export C_INCLUDE_PATH="$resource/include"
    ;;
esac

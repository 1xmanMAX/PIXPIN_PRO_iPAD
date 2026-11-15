#!/usr/bin/env bash
# Compila liblector_rvt.so (con el puente JNI) para Android.
#
#   export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018
#   ./compilar-android.sh                  # arm64-v8a armeabi-v7a x86_64
#   ./compilar-android.sh arm64-v8a x86    # solo esas
#
# Salida: $SALIDA/<abi>/liblector_rvt.so (por defecto ./libs), sin simbolos.
# ANDROID_API cambia la API minima (24 por defecto; ver .cargo/config.toml).
set -euo pipefail
cd "$(dirname "$0")"

: "${ANDROID_NDK_HOME:?pon ANDROID_NDK_HOME en la carpeta del NDK}"
API="${ANDROID_API:-24}"
SALIDA="${SALIDA:-$PWD/libs}"

case "$(uname -s)" in
  Linux) HOST=linux-x86_64 ;;
  Darwin) HOST=darwin-x86_64 ;;
  MINGW*|MSYS*|CYGWIN*) HOST=windows-x86_64 ;;
  *) echo "sistema no soportado: $(uname -s)" >&2; exit 1 ;;
esac
BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/bin"
[ -d "$BIN" ] || { echo "no esta $BIN" >&2; exit 1; }
export PATH="$BIN:$PATH"

ABIS=("$@")
[ ${#ABIS[@]} -gt 0 ] || ABIS=(arm64-v8a armeabi-v7a x86_64)

for abi in "${ABIS[@]}"; do
  case "$abi" in
    arm64-v8a)   t=aarch64-linux-android;   clang="aarch64-linux-android$API-clang" ;;
    armeabi-v7a) t=armv7-linux-androideabi; clang="armv7a-linux-androideabi$API-clang" ;;
    x86_64)      t=x86_64-linux-android;    clang="x86_64-linux-android$API-clang" ;;
    x86)         t=i686-linux-android;      clang="i686-linux-android$API-clang" ;;
    *) echo "ABI desconocida: $abi" >&2; exit 1 ;;
  esac
  rustup target list --installed | grep -qx "$t" || rustup target add "$t"
  var="CARGO_TARGET_$(echo "$t" | tr 'a-z-' 'A-Z_')_LINKER"
  export "$var=$clang"
  cargo build --release -j "${TRABAJOS:-2}" -p lector-rvt-ffi --features jni --target "$t"
  mkdir -p "$SALIDA/$abi"
  dir="${CARGO_TARGET_DIR:-target}/$t/release"
  "$BIN/llvm-strip" --strip-unneeded -o "$SALIDA/$abi/liblector_rvt.so" "$dir/liblector_rvt.so"
  echo "$abi: $(wc -c < "$SALIDA/$abi/liblector_rvt.so") bytes"
done

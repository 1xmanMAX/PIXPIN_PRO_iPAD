#!/usr/bin/env bash
# Arma libs/<abi>/liblector_project.so (con el puente JNI) para la app de Android: sin simbolos, con
# paginas de 16 KB y con SONAME (los dos ultimos, en .cargo/config.toml).
#   ANDROID_NDK_HOME=/ruta/al/ndk ./compilar-android.sh [abi...]     (por defecto: arm64-v8a armeabi-v7a x86_64)
# Variables: ANDROID_NDK_HOME (o ANDROID_NDK_ROOT), ANDROID_API (24), SALIDA (./libs), JOBS (2), CARGO_TARGET_DIR.
set -euo pipefail
cd "$(dirname "$0")"
NDK=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}
[ -n "$NDK" ] && [ -d "$NDK" ] || { echo "Falta ANDROID_NDK_HOME (la carpeta del NDK, p. ej. \$ANDROID_HOME/ndk/29.0.14206865)" >&2; exit 1; }
rev=$(sed -n 's/^Pkg.Revision *= *\([0-9]*\).*/\1/p' "$NDK/source.properties" 2>/dev/null)
[ "${rev:-0}" -ge 28 ] || { echo "El NDK de $NDK es r${rev:-?}: hace falta r28 o más (páginas de 16 KB; mejor el 29.0.14206865)" >&2; exit 1; }
case "$(uname -s)" in
    Linux) HOST=linux-x86_64 ;;
    Darwin) HOST=darwin-x86_64 ;;   # el NDK trae binarios universales con este nombre
    MINGW*|MSYS*|CYGWIN*) HOST=windows-x86_64 ;;
    *) echo "Sistema no soportado: $(uname -s)" >&2; exit 1 ;;
esac
BIN="$NDK/toolchains/llvm/prebuilt/$HOST/bin"
[ -d "$BIN" ] || { echo "No esta $BIN" >&2; exit 1; }
export PATH="$BIN:$PATH"
API=${ANDROID_API:-24}
SALIDA=${SALIDA:-$PWD/libs}
OBJ=${CARGO_TARGET_DIR:-$PWD/target}
ABIS=("$@"); [ ${#ABIS[@]} -gt 0 ] || ABIS=(arm64-v8a armeabi-v7a x86_64)

for abi in "${ABIS[@]}"; do
    case "$abi" in
        arm64-v8a)   triple=aarch64-linux-android;     cc=aarch64-linux-android$API-clang ;;
        armeabi-v7a) triple=armv7-linux-androideabi;   cc=armv7a-linux-androideabi$API-clang ;;
        x86_64)      triple=x86_64-linux-android;      cc=x86_64-linux-android$API-clang ;;
        x86)         triple=i686-linux-android;        cc=i686-linux-android$API-clang ;;
        *) echo "ABI desconocida: $abi" >&2; exit 1 ;;
    esac
    rustup target list --installed 2>/dev/null | grep -qx "$triple" || rustup target add "$triple"
    var=$(echo "$triple" | tr 'a-z-' 'A-Z_')
    # El enlazador con la API pedida (pisa al de .cargo/config.toml).
    export "CARGO_TARGET_${var}_LINKER=$cc"
    echo "== $abi ($triple)"
    cargo build --release -j "${JOBS:-2}" -p lector-project-ffi --features jni --target "$triple"
    mkdir -p "$SALIDA/$abi"
    llvm-strip --strip-all -o "$SALIDA/$abi/liblector_project.so" "$OBJ/$triple/release/liblector_project.so"
done

echo
echo "Tamanos (sin simbolos), SONAME y alineacion de los segmentos:"
for abi in "${ABIS[@]}"; do
    f="$SALIDA/$abi/liblector_project.so"
    jni=$(llvm-nm -D --defined-only "$f" | grep -c 'Java_com_forge_pixpin_motor_LectorProjectNativo_' || true)
    soname=$(llvm-readelf -d "$f" | sed -n 's/.*SONAME.*\[\(.*\)\].*/\1/p')
    alineacion=$(llvm-readelf -lW "$f" | awk '$1 == "LOAD" { print $NF }' | sort -u | tr '\n' ' ')
    printf "  %-12s %9d bytes  (%d funciones lp_*, %d de JNI)  SONAME %s  LOAD %s\n" "$abi" "$(wc -c < "$f")" \
        "$(llvm-nm -D --defined-only "$f" | grep -c ' T lp_' || true)" "$jni" "${soname:-(sin SONAME)}" "$alineacion"
done

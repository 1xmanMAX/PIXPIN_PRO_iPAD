#!/usr/bin/env bash
# **El lector de PDF propio de la app** (nov-2026): compila librerias/lector-pdf (Rust, con el puente JNI) y deja
# app/src/main/jniLibs/<abi>/libpixpinpdf.so, sin símbolos y con páginas de 16 KB. Las .so van en el repositorio para
# que compilar la app no pida Rust ni el NDK: esto solo hace falta al cambiar el lector.
#
#   ANDROID_HOME=/ruta/al/sdk librerias/lector-pdf/compilar.sh [abi...]
#
# Por defecto, las ABI de `abiFilters` en app/build.gradle.kts (arm64-v8a y armeabi-v7a). Variables: ANDROID_NDK_HOME
# (o $ANDROID_HOME/ndk/29.0.14206865), ANDROID_API (24), JOBS (2), CARGO_TARGET_DIR (mejor fuera del repositorio) y
# GPU_ABIS: las ABI que llevan el dibujo por GPU (opción `gpu`, dic-2026, fase 1: ~+4 MB por ABI; ver docs/gpu.md). Por
# defecto solo arm64-v8a (los de 32 bits son gama baja: la GPU no les compensa); `GPU_ABIS=` (vacío) lo quita de todas.
# Después: herramientas/comprobar-16kb.sh app/src/main/jniLibs/*/libpixpinpdf.so
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
JNI="$AQUI/../../app/src/main/jniLibs"
cd "$AQUI"

# El NDK, fijado (como en herramientas/pdfsqueeze-android): con r27 y anteriores Google Play avisa de que la .so
# «could crash on 16 KB devices», así que menos de r28 no se acepta.
NDK_VERSION=29.0.14206865
NDK=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}
if [ -z "$NDK" ] && [ -n "${ANDROID_HOME:-}" ]; then
    NDK="$ANDROID_HOME/ndk/$NDK_VERSION"
fi
[ -n "$NDK" ] && [ -d "$NDK" ] || { echo "Falta ANDROID_NDK_HOME (la carpeta del NDK, p. ej. \$ANDROID_HOME/ndk/$NDK_VERSION)" >&2; exit 1; }
rev=$(sed -n 's/^Pkg.Revision *= *\([0-9]*\).*/\1/p' "$NDK/source.properties" 2>/dev/null)
[ "${rev:-0}" -ge 28 ] || { echo "El NDK de $NDK es r${rev:-?}: hace falta r28 o más (páginas de 16 KB)" >&2; exit 1; }
case "$(uname -s)" in
    Linux) HOST=linux-x86_64 ;;
    Darwin) HOST=darwin-x86_64 ;;
    MINGW*|MSYS*|CYGWIN*) HOST=windows-x86_64 ;;
    *) echo "Sistema no soportado: $(uname -s)" >&2; exit 1 ;;
esac
BIN="$NDK/toolchains/llvm/prebuilt/$HOST/bin"
[ -d "$BIN" ] || { echo "No está $BIN" >&2; exit 1; }
export PATH="$BIN:$PATH"
API=${ANDROID_API:-24}
OBJ=${CARGO_TARGET_DIR:-$AQUI/target}
ABIS=("$@"); [ ${#ABIS[@]} -gt 0 ] || ABIS=(arm64-v8a armeabi-v7a)

for abi in "${ABIS[@]}"; do
    case "$abi" in
        arm64-v8a)   triple=aarch64-linux-android;     cc=aarch64-linux-android$API-clang ;;
        # Dic-2026 (docs/procesadores.md): armeabi-v7a con NEON (el target oficial thumbv7neon, misma ABI): el de
        # armv7-linux-androideabi va con +vfp3d16,-neon y ningún bucle del pintor se vectorizaba (los bucles de mezcla de píxeles
        # salen 2–5 veces más rápidos). El NDK ya da NEON por hecho en armeabi-v7a desde r21 y minSdk es 29.
        # ARMV7_SIN_NEON=1 vuelve a lo de antes.
        armeabi-v7a) if [ -n "${ARMV7_SIN_NEON:-}" ]; then triple=armv7-linux-androideabi; else triple=thumbv7neon-linux-androideabi; fi
                     cc=armv7a-linux-androideabi$API-clang ;;
        x86_64)      triple=x86_64-linux-android;      cc=x86_64-linux-android$API-clang ;;
        x86)         triple=i686-linux-android;        cc=i686-linux-android$API-clang ;;
        *) echo "ABI desconocida: $abi" >&2; exit 1 ;;
    esac
    rustup target list --installed 2>/dev/null | grep -qx "$triple" || rustup target add "$triple"
    var=$(echo "$triple" | tr 'a-z-' 'A-Z_')
    export "CARGO_TARGET_${var}_LINKER=$cc"
    export "CC_$(echo "$triple" | tr '-' '_')=$cc"
    export "AR_$(echo "$triple" | tr '-' '_')=llvm-ar"
    echo "== $abi ($triple)"
    opciones=()
    case " ${GPU_ABIS-arm64-v8a} " in *" $abi "*) opciones=(--features gpu) ;; esac
    cargo build --release --locked -j "${JOBS:-2}" --lib --target "$triple" "${opciones[@]}"
    mkdir -p "$JNI/$abi"
    llvm-strip --strip-all -o "$JNI/$abi/libpixpinpdf.so" "$OBJ/$triple/release/libpixpinpdf.so"
done

echo
echo "Tamaños (sin símbolos):"
for abi in "${ABIS[@]}"; do
    f="$JNI/$abi/libpixpinpdf.so"
    printf "  %-12s %9d bytes  (%d funciones de JNI, %d del dibujo por GPU)\n" "$abi" "$(wc -c < "$f")" \
        "$(llvm-nm -D --defined-only "$f" | grep -c 'Java_com_forge_pixpin_pdf_nativo_PdfNativo_' || true)" \
        "$(llvm-nm -D --defined-only "$f" | grep -c 'Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_' || true)"
done

#!/usr/bin/env bash
# **Regresión del lector de PDF** (fase 2, dic-2026): todo con PDFs inventados —nada descargado ni de nadie—.
#
#   herramientas/regresion.sh <carpeta de trabajo fuera del repo> [vueltas de fuzzing=20000]
#
# 1. `cargo test --release` (lector, búsqueda, OCR, dibujo, decodificadores CCITT/JBIG2/JPX con sus casos).
# 2. Fuzzing por mutación propio, largo (PDFs con dibujo y flujos CCITT/JBIG2/JPX): ningún pánico y ninguna vuelta
#    de más de 2 s.
# 3. El corpus generado (herramientas/generar-corpus.py) dibujado y comparado con `pdftoppm` (solo sus píxeles):
#    falla si la media de un documento o de una página pasa de su umbral.
#
# Variables: CARGO_TARGET_DIR (mejor fuera del repo), FONTTOOLS (carpeta con fontTools, para generar el corpus).
set -euo pipefail
AQUI=$(cd "$(dirname "$0")/.." && pwd)
TRABAJO=${1:?carpeta de trabajo}
VUELTAS=${2:-20000}
mkdir -p "$TRABAJO"
cd "$AQUI"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$TRABAJO/target}

echo "== 1. Pruebas"
cargo test --release 2>&1 | grep -E '^test result|FAILED|panicked' | tee "$TRABAJO/pruebas.txt"
if grep -q -E 'FAILED|panicked' "$TRABAJO/pruebas.txt"; then echo "FALLAN PRUEBAS"; exit 1; fi

echo "== 2. Fuzzing ($VUELTAS vueltas por banco)"
LECTOR_PDF_FUZZ=$VUELTAS CODECS_FUZZ=$VUELTAS cargo test --release --test dibujo --test codecs --test fuzz mutaciones 2>&1 \
    | grep -E '^test result|FAILED|panicked|lenta' | tee "$TRABAJO/fuzz.txt"
if grep -q -E 'FAILED|panicked' "$TRABAJO/fuzz.txt"; then echo "FALLA EL FUZZING"; exit 1; fi

echo "== 3. Corpus generado frente a pdftoppm"
command -v pdftoppm >/dev/null || { echo "sin pdftoppm: se salta la comparación"; exit 0; }
cargo build --release --example dibujar 2>/dev/null
FONTTOOLS=${FONTTOOLS:-} python3 -I herramientas/generar-corpus.py "$TRABAJO/corpus" >/dev/null
# documento:umbral de la media del documento:umbral de cualquier página (0–255 por canal, a 72 ppp).
UMBRALES="corpus:5:25 normal:6:10 plano:13:13 cifrado:6:25"
fallos=0
for u in $UMBRALES; do
    IFS=: read -r doc umbral_doc umbral_pag <<<"$u"
    pdf="$TRABAJO/corpus/$doc.pdf"
    [ -f "$pdf" ] || continue
    salida=$(python3 -I herramientas/comparar-corpus.py "$CARGO_TARGET_DIR/release/examples/dibujar" "$pdf" "$TRABAJO/cmp" 72 --sin-imagenes 2>/dev/null)
    echo "$salida" | sed "s/^/  $doc /"
    media=$(echo "$salida" | sed -n 's/^media del documento: //p')
    peor=$(echo "$salida" | sed -n 's/.*media *\([0-9.]*\) .*/\1/p' | sort -g | tail -1)
    if awk -v m="${media:-999}" -v u="$umbral_doc" 'BEGIN{exit !(m > u)}'; then echo "  ✗ $doc: media $media > $umbral_doc"; fallos=1; fi
    if awk -v m="${peor:-999}" -v u="$umbral_pag" 'BEGIN{exit !(m > u)}'; then echo "  ✗ $doc: una página $peor > $umbral_pag"; fallos=1; fi
done
[ $fallos -eq 0 ] && echo "REGRESIÓN SUPERADA" || { echo "REGRESIÓN CON FALLOS"; exit 1; }

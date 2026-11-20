# lector-ecw

Lector propio del formato ráster **ECW (versiones 1 y 2)** en Rust, sin dependencias: cabecera, pirámide,
georreferencia y cualquier ventana de cualquier resolución a RGBA, leyendo del archivo solo los bloques necesarios.
Sirve igual en Android (dentro de `libpixpincad.so`, feature `jni`) y en el PC con Windows. ECW v3: error claro.

Escrito en sala limpia a partir de una especificación (ver `PROCEDENCIA.md`). Uso, API y detalles:
`docs/lector-ecw.md`.

```
src/lib.rs        Ecw (abrir, info, resoluciones, leer_rgba, leer_por_teselas, leer_bandas, fondo_probable)
src/cabecera.rs   cabecera, niveles, georreferencia (EPSG de UTM y geográficas)
src/subbanda.rs   tipos de subbanda (RAW, CEROS, RACHA_CEROS) y reparto
src/huffman.rs    HUFFMAN (árbol en preorden, tabla rápida de 11 bits)
src/rango.rs      RANGO y RANGO8 (codificador de rango con modelo cuasiestático)
src/ondicula.rs   síntesis inversa por ventanas
src/jni.rs        puente JNI de la app (feature `jni`)
tests/            vectores de la especificación, sintéticos de todos los tipos, robustez («fuzz» ligero)
examples/         ecw_volcar: volcado a PPM y tiempos
```

```
cargo test                     # todas las pruebas
cargo rustc --release --features jni --lib --crate-type cdylib   # la .so de esta máquina, para las pruebas de la app
```

# De dónde sale

- `tinyasr/`: **TinyASR** (<https://github.com/dkaraush/tinyasr>), commit `388ffb2eb7d3ba39d9c6b39272f2d6a47b1dc454`
  (31-dic-2026), **sin cambios**, licencia **Apache-2.0** (`tinyasr/LICENSE`). Solo `src`, `include`, `Cargo.toml` y la
  licencia. **Hasta el 29-dic-2026 (commit `ded454f`) era GPL-v3**: no usar nada anterior, tampoco la 0.1.0 de crates.io
  (16-dic-2026).
- Los modelos (`models/*.tzf.gz`, `tinylid.bin.gz`) tienen la misma licencia y se bajan a petición del usuario; no van en el
  APK ni aquí. Entrenados sobre todo con YODAS v3 (ESPnet, CC BY 3.0). Silero VAD: MIT.
- Lo demás (`src/`: el puente, el cortador de frases, los dos idiomas a la vez y los núcleos rápidos) es propio.
- La copia viva es la de Android (`librerias/voz-tinyasr`); aquí va sin el puente JNI ni los núcleos de Linux.

Para subir de versión: copiar otra vez `src`, `include`, `Cargo.toml` y `LICENSE` del commit nuevo, regenerar la tabla de
`CatalogoTinyAsr.kt` (tamaños y sha256), `cargo test --release` con `TINYASR_PRUEBA`, `compilar.sh` y las pruebas de la app.

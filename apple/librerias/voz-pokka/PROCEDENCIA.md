# De dónde sale

- `pokka-core/`: **Pokka TTS** (<https://github.com/bgub/pokka>), commit `2a3e42b859165804536a8299b20c634f89fbf79a` (29-dic-2026),
  `rust/pokka-core`, licencia **Apache-2.0** (`pokka-core/LICENSE`). Con estos cambios:
  - fuera las partes de tarjeta gráfica (CUDA, Metal, WebGPU), `runtime.rs` y los diccionarios de chino y cantonés;
  - `model.rs`: no se da por acabada la frase hasta que se ha leído (`Reading`): se comía finales, sobre todo tras una coma;
  - `pool.rs`: en iPhone y iPad también mira los núcleos grandes, y se puede poner y quitar hilos (`set_limit`) para medir con
    cuántos va mejor; en Android se miran los núcleos grandes como en Linux; `ops.rs` usa Accelerate también en iOS;
  - `ops/simd_arm.rs`: `SDOT` en ensamblador, porque la de `std::arch` aún no es estable en Rust 1.97.
  - sus pruebas leen los diccionarios de `POKKA_PRUEBA` (la carpeta del modelo bajado).
- `voces/`: las huellas de las voces que trae (`voces/CREDITOS.md`).
- El modelo (`pokka-mini-q8`, 151 MB) se baja de <https://huggingface.co/bgub/pokka> (Apache-2.0), revisión
  `1d01f1defb43f71f35869675f0dd00be3a366ed1`; no va en la app.
- `src/` (lo que se dice de los símbolos, el reparto en frases, las palabras que suenan, afinar los núcleos) es propio.
- Sirve igual para Android, Windows, Linux y el Mac: no depende de ningún sistema.

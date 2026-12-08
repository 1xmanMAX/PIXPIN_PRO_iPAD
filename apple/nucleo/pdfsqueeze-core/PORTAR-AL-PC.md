# Cambios de velocidad hechos en Android (6-dic-2026): hay que subirlos al PC

Este núcleo es copia del de `PIXPIN_PRO_WINDOWS/crates/pdfsqueeze-core` (y ese, de Thesis; ver
`PROCEDENCIA.md`). En Android se aceleró sin tocar el formato de salida ni las decisiones de calidad.
**Para portarlo, copia `src/`, `tests/` y `examples/banco.rs` encima de los del PC** (no hay dependencias
nuevas ni cambios de `Cargo.toml`) y pasa `cargo test -p pdfsqueeze-core --release`. Mientras el PC no
tenga `src/fases.rs`, `herramientas/pdfsqueeze-android/traer-del-pc.sh` se niega a traer su copia, que
borraría esto.

## Qué cambió, archivo por archivo

| Archivo | Cambio | ¿Cambia la salida? |
|---|---|---|
| `src/images/resample.rs` | `resize` propio en vez de `image::imageops::resize`: los mismos pesos `f32`, la misma suma en el mismo orden, el mismo recorte y redondeo, pero por filas, con los pesos calculados una vez, solo los canales que hay (no `Rgba<f32>`), una fila intermedia por hilo (no la imagen entera: ~90 MB a 300 ppp) y filas en paralelo. Era la fase más lenta de todo el compresor. | No: idéntico byte a byte (prueba `es_identico_al_de_image`, 1/3/4 canales, Triangle y Lanczos3, ampliar y reducir). |
| `src/images/race.rs` | La luma y la referencia del SSIM solo se calculan donde se usan (rama con pérdida o bitonal): el perfil sin pérdida ya no reduce cada imagen grande para nada. `RaceContext` acepta `stats`, `reference` (los calcula una vez quien llama) y `keep_going` (cancelar entre JPEG de prueba). | No. |
| `src/mrc.rs` | `build_with` recibe la luma y la referencia de `race` (era el mismo plano, calculado dos veces por hoja). `segment`: sin división por píxel (`v < sum/n − 18` ⟺ `(v+19)·n ≤ sum`) y sin leer la ventana del papel claro (lo más de la hoja). `masked_box`: sumas por tramos de bloque sin saltos y el recuento por bloque calculado (ancho×alto), sin otra pasada a resolución completa. Comprueba `keep_going` entre capas. | No (pruebas `la_mascara_es_la_de_antes`, `las_sumas_por_bloque_son_las_de_antes`, `los_bordes_de_bloque_son_los_de_block_of`). |
| `src/images/placement.rs` | Una página o un formulario sin `/XObject` no puede pintar imágenes: su contenido no se descomprime ni se analiza (un plano de CAD son megas de trazos). | No. |
| `src/lossless.rs` | Minificar contenido: si el texto minificado no es más corto se descarta enseguida (antes, tras volver a analizarlo, compararlo y dos Deflate); en flujos de más de 256 KB, primero una muestra de ~64 KB cortada en un fin de línea decide si merece la pena. | Solo si la muestra engaña (empieza compacto y luego no): se dejaría de minificar ese flujo. En el banco, igual. |
| `src/deflate.rs` | `zlib_final` para todo lo que pedía nivel 9: en zlib-rs el 8 es ~2× más rápido **y más pequeño** en contenido y en fotos con predictor, y el 9 gana en gráficos planos y bitonales. Hasta 256 KB se prueban los dos y se queda el menor; más grandes, tres muestras de 64 KB deciden (el 9 solo si gana más de un 0,5 %). | Sí, siempre igual o más pequeña en lo medido: −0,65 % en texto, −0,67 % en el plano, −1 % en escaneos con MRC. |
| `src/pipeline.rs` | Calcula una vez la luma, la referencia y las estadísticas y se las pasa al MRC y a la carrera. Cancelar se pregunta también dentro de cada imagen (`keep_going`), con el último porcentaje repetido bajo un `Mutex` para que el progreso nunca retroceda. | No. |
| `src/fases.rs` (nuevo) | Contadores de tiempo por fase (decodificar, JPEG, SSIM, JBIG2, CCITT, MRC, Flate, remuestreo, luma, segmentar, capas…), una lectura de reloj y dos sumas atómicas por llamada. Los lee el banco. | No. |
| `src/testgen.rs` | `Synth::content_page` para planos vectoriales. | — |
| `examples/banco.rs` | `generar-android` (escaneo, plano vectorial denso, texto largo, mezcla con fotos de móvil), fases, pico de memoria (`VmHWM`) y CPU por ejecución, `BANCO_DETALLE`, y `deflate` con los niveles 6–9 y con `BANCO_IMAGENES`. | — |
| `tests/pipeline.rs` | `cancelar_no_espera_a_que_acabe_la_imagen`, `la_muestra_decide_si_minificar_un_flujo_grande`. | — |

## Medido

Ver la tabla de `docs/compresion.md` §6 (mismo banco, mismo PC, núcleo de antes y de ahora). En resumen:
la CPU total del banco baja a menos de la mitad, ningún resultado crece (de 0 a −1,2 %), el pico de memoria
baja en todos los casos (el plano de 1,2 GB a ~0,6 GB) y las páginas renderizadas con `pdftoppm` son
idénticas a las de antes salvo donde el contenido no cambia (Flate es sin pérdida).

## Descartado (para no repetirlo)

- **Decodificar el JPEG a escala** (`jpeg_decoder::Decoder::scale`) cuando se va a reducir: solo −20 % de
  decodificación en una foto de 12 MP (manda Huffman, no la IDCT), y el SSIM dejaría de compararse con el
  original de verdad.
- **Búsqueda de calidad más barata** (menos pasos, SSIM en muestra, empezar por la calidad de origen): tras lo
  de arriba, SSIM + JPEG de prueba son ~15 % del tiempo; cambiar la búsqueda cambia las salidas para poco.
- **`panic = "abort"`**: el núcleo atrapa con `catch_unwind` el pánico de una imagen rara; con `abort` mataría
  el proceso. El resto del perfil (`lto = "fat"`, `codegen-units = 1`, `opt-level = 3`) ya estaba.
- **Dejar Flate en 6**: −70 % de tiempo de Flate, pero +1,4 % de tamaño en el plano (más del 1 % permitido).

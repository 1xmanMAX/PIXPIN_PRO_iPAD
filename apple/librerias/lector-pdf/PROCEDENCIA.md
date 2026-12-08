# De dónde sale esta librería

`lector-pdf` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026 como **implementación en sala
limpia a partir de la especificación**: ISO 32000-1 (PDF 1.7) y, para el cifrado AES-256 de la revisión 6, ISO
32000-2 (PDF 2.0). Quien lo escribió no copió ni adaptó código de ningún otro lector de PDF (ni pdfium, ni MuPDF, ni
poppler/xpdf, ni pdf.js, ni lopdf/pdf-rs, ni el lector en Kotlin de la app, `motor/PdfLectura.kt`, que se usó solo
para saber qué espera la app).

- Las tablas de `src/texto/tablas.rs` salen de `herramientas/generar-tablas.py`: las codificaciones de un byte del
  Anexo D de la especificación, los nombres de glifo construidos a partir de los nombres de los caracteres de Unicode
  (con la convención de nombres de Adobe) y el pliegue de la búsqueda a partir de la descomposición de Unicode.
- Los anchos de Helvetica y Times para ASCII son los de las métricas públicas de las 14 fuentes estándar.
- Dependencias, todas MIT o Apache-2.0 y solo para lo que no es PDF: `miniz_oxide` (Deflate), `aes`, `md-5` y `sha2`
  (criptografía), `memchr` (buscar bytes), `memmap2` (mapear el archivo), `rayon` (hilos) y `jni` (el puente).
- Las pruebas usan solo PDFs generados en ellas por un escritor propio (`tests/comun`): ningún archivo de nadie va al
  repositorio.

## El dibujo (`src/dibujo`, dic-2026)

El intérprete gráfico, los espacios de color, las funciones, los sombreados, las imágenes (salvo los decodificadores de
abajo), el lector de Type 1 (`eexec`, charstrings, flex, `seac`), la elección de glifos de las fuentes y el pintor por
teselas son **propios, escritos desde ISO 32000-1** (8–11 y 9.6–9.7) y desde «Adobe Type 1 Font Format» para las Type 1,
con la misma regla de sala limpia: sin mirar ni copiar pdfium, MuPDF, poppler/xpdf, pdf.js, hayro (su intérprete de
PDF), lopdf ni pdf-rs. `pdftoppm` se usó **solo como oráculo binario** (sus píxeles, en `herramientas/comparar-corpus.py`)
para comparar, nunca su código.

Dependencias del dibujo (todas permisivas, como bibliotecas, sin copiar su código):

| crate | para qué | licencia |
|---|---|---|
| `tiny-skia` 0.12 | rasterizar trayectos, máscaras, mezclas | BSD-3-Clause |
| `ttf-parser` 0.25 | contornos de TrueType, OpenType y CFF | MIT o Apache-2.0 |
| `jpeg-decoder` 0.3 | DCTDecode (JPEG) | MIT o Apache-2.0 |
| `hayro-jpeg2000` 0.5 | JPXDecode: **ya no se usa por defecto** (decodificador propio); solo con la opción `hayro` | MIT o Apache-2.0 |
| `hayro-jbig2` 0.4 | JBIG2Decode: **ya no se usa por defecto** (decodificador propio); solo con la opción `hayro`, como red y para la prueba diferencial | MIT o Apache-2.0 |
| `hayro-ccitt` 0.5 | CCITTFaxDecode: **ya no se usa por defecto** (propio); ídem | MIT o Apache-2.0 |

(Los tres `hayro-*` son decodificadores de imagen sueltos del mismo autor que el visor hayro; se usan como cajas negras de
imagen, no su intérprete de PDF.)

Las fuentes que sustituyen a las 14 estándar cuando el PDF no las incrusta van en `src/dibujo/fuentes/` (recortadas,
renombradas y comprimidas por `herramientas/fuentes-estandar.py`, licencias en `src/dibujo/fuentes/LICENCIAS.txt`):
Liberation Sans/Serif/Mono 2 (SIL OFL 1.1, métricas de Helvetica/Times/Courier) y DejaVu Sans (licencia de Bitstream
Vera) para Symbol y ZapfDingbats.

Las pruebas del dibujo usan PDFs inventados: los de `tests/dibujo.rs` y los que escribe `herramientas/generar-corpus.py`
(este, con fuentes del sistema, fuera del repositorio).

## Decodificadores de imagen propios (`src/codecs`, fase 2, dic-2026)

Escritos desde las recomendaciones, con la misma regla de sala limpia (sin mirar el código de pdfium, MuPDF,
poppler/xpdf, pdf.js, hayro, OpenJPEG, jbig2dec, libtiff ni lcms; los `hayro-*` solo se usaron como **cajas negras**
en la prueba diferencial, por su salida):

| módulo | desde |
|---|---|
| `codecs/ccitt.rs` (G3 1D/2D, G4, modo sin comprimir, EOL/RTC/EOFB) | ITU-T T.4 (07/2003) y T.6 (11/1988); las tablas 2, 3a y 3b se sacan del texto de T.4 con `herramientas/tablas-t4.py` |
| `codecs/mq.rs` (decodificador MQ y enteros IAx/IAID) | ITU-T T.88 anexos A y E (tabla E.1) |
| `codecs/jbig2/` (segmentos, genérica, refinamiento, símbolos, texto, patrones, medios tonos, tablas B.1–B.15) | ITU-T T.88 (02/2000) | ISO/IEC 14492 |
| `codecs/jpx/` (JP2 y J2K, teselas, EBCOT, paquetes y progresiones, 5-3/9-7, MCT, ROI, decodificación reducida) | ITU-T T.800 (08/2002) | ISO/IEC 15444-1 |

Las pruebas (`tests/codecs.rs`) traen codificadores mínimos escritos aquí desde esas mismas recomendaciones (T.4/T.6 y
el codificador MQ de T.88 E.2) para generar casos, la secuencia de prueba del MQ de T.88 H.2 y el flujo de ejemplo de
T.88 H.1 (`tests/t88-h1.hex`, copiado del texto de la recomendación) y 14 JPEG 2000 diminutos codificados para la
ocasión con OpenJPEG vía Pillow (`tests/jpx-casos.txt`: imágenes inventadas; OpenJPEG solo como codificador y como
oráculo de su salida, nunca su código). El corpus de PDFs reales de la prueba
diferencial se baja aparte, fuera del repositorio.

## Más del dibujo y del texto (fase 2, dic-2026)

Con la misma regla de sala limpia:

- `dibujo/icc.rs` (gestión de color ICC: matriz/curvas, lut8/lut16/lutAToB, PCS XYZ/Lab, Bradford a sRGB), desde
  **ICC.1:2022** (sin mirar lcms ni otro CMS). Los perfiles de prueba de la caja se construyen en la propia prueba.
- `dibujo/apariencias.rs` (apariencias de anotaciones y campos sin `/AP`), desde ISO 32000-1 12.5.6 y 12.7.
- Grupos no aislados y de borrado (ISO 32000-1 11.4.7, 11.4.8, 11.6.6) y `/W2`/`/DW2` (9.7.4.3).
- `ocr.rs`: la capa de texto de los escaneados (formato propio `.pxocr`); el OCR lo pone quien llama (en la app, su
  motor del teléfono).
- Las líneas finas de un píxel (antialias de Xiaolin Wu, algoritmo publicado de 1991) y los rectángulos de píxeles se
  componen a mano para no pasar por la tubería de tiny-skia; tiny-skia sigue para todo lo demás (ver el informe de la
  fase 2: medido, el resto del tiempo no está en su rasterizador).

## Teselas, índice espacial y glifos supermuestreados (dic-2026)

Con la misma regla de sala limpia y **sin dependencias nuevas** (tiny-skia y rayon, las de antes):

- `dibujo/teselas.rs` (pirámide de niveles 2^(n/2), rejilla exacta, lotes en rayon) y la parte de Android
  (`TeselasDelPdf.kt`: plan por prioridad, caché LRU, cargador que cancela): diseño propio a partir de la idea general,
  de dominio público, de los visores por teselas (mapas, imágenes grandes); no se miró el código de ningún visor.
- El índice espacial de la lista (`Lista::indice`, rejilla uniforme en formato CSR) y la caché de glifos generacional:
  estructuras de manual, escritas aquí.
- Los glifos supermuestreados (`pintor::glifo_supermuestreado`: máscara a k× con el rasterizador de tiny-skia y
  promedio de cajas k×k; sustituidos en dic-2026 por la cobertura exacta, ver abajo) y la posición subpíxel con
  acarreo: propios, medidos con las pruebas de `tests/teselas.rs`.
- `capi.rs` + `include/pixpinpdf.h` (opción `c`): interfaz C propia.

Los PDF de las pruebas y del banco (`examples/teselas.rs`) se generan en el propio código: ningún archivo de nadie.

## Rendimiento de abrir, cargar y mover (dic-2026; ver docs/rendimiento.md)

**Sin dependencias nuevas.** Todo escrito aquí:

- `dibujo/cobertura.rs` (cobertura exacta de los glifos por acumulación de áreas con signo): implementación propia de una
  técnica conocida y descrita en prosa en artículos técnicos (el de Raph Levien sobre font-rs, «Inside the fastest font
  renderer in the world», y la explicación de la cobertura trapezoidal en el de Pathfinder). Se leyeron solo esas
  descripciones; no se miró ni copió el código de font-rs, stb_truetype, FreeType ni ningún otro rasterizador.
- La caché de glifos por cobertura, la lista compacta, el camino directo de las imágenes (`pintor::imagen_directa`, que
  imita el resultado de `draw_pixmap` de tiny-skia, comprobado con sus píxeles) y el anillo orientado del plan de
  teselas (`TeselasDelPdf.anillo`): propios.
- El banco (`examples/rendimiento.rs`) y sus PDFs (`herramientas/generar-banco-rendimiento.py`, con Pillow y las fuentes
  del sistema **solo al generar**, fuera del repositorio): inventados, ningún archivo de nadie.

## Dibujo por GPU, prototipo opcional (`src/gpu`, dic-2026; ver docs/gpu.md)

Solo entran en la compilación con las opciones `gpu` o `vello-cpu`; sin ellas la librería no cambia.

Dependencias nuevas:

| Crate | Licencia | Para qué |
|---|---|---|
| vello_hybrid 0.2 | Apache-2.0 o MIT | rasterizado híbrido (franjas en CPU, composición en GPU) |
| wgpu 29 | Apache-2.0 o MIT | Vulkan, GLES, DX12 y Metal |
| vello_cpu 0.4 | Apache-2.0 o MIT | solo con `vello-cpu`; pruebas y banco |
| peniko 0.6 | Apache-2.0 o MIT | tipos de color y pintura |
| kurbo 0.13 | Apache-2.0 o MIT | ya venía |

Dependencias transitivas que acaban en la .so con `gpu`:

- casi todas son MIT o Apache-2.0;
- tres tienen otra licencia permisiva y quedan anotadas:
  - **foldhash** (Zlib), vía hashbrown;
  - **hexf-parse** (CC0-1.0), vía naga;
  - **libloading** (ISC), vía ash, wgpu-hal y khronos-egl;
- yoke y zerofrom (Unicode-3.0) solo entran con `vello-cpu` o al compilar, no en la .so de la app.

Ninguna es GPL/AGPL ni viene de pdfium, MuPDF, poppler o pdf.js.

Código propio:

- La traducción de la lista de dibujo a la escena de Vello (`gpu/escena.rs`) y su motor (`gpu/motor.rs`, `gpu/mod.rs`,
  `gpu/jni.rs`) son propios. Aplican las mismas reglas de líneas finas que el pintor y usan solo la API pública de los
  crates.
- La página de las pruebas (`tests/gpu.rs`) y la del banco (`examples/gpu.rs`) son inventadas y se generan en el
  propio código.

## Tomar del PDF (dic-2026)

Con la misma regla de sala limpia y **sin dependencias nuevas** (tiny-skia y miniz_oxide, las de antes):

- `dibujo/tomar.rs`: las consultas por punto, rectángulo y lazo sobre la lista de dibujo, el agrupado al tocar (una
  heurística propia, documentada en [docs/tomar.md](docs/tomar.md)), el texto en orden de lectura y la exportación.
  Todo está escrito aquí. Los escritores de SVG, PDF y PNG están hechos desde las especificaciones públicas (SVG 1.1 de
  W3C, ISO 32000-1 y PNG de W3C, con su CRC y zlib a mano sobre miniz_oxide); no se miró el código de ningún otro
  programa.
- `jni_tomar.rs` y las funciones `pxpdf_tomar_*` de `capi.rs` también son propios.
- Los PDF de `tests/tomar.rs` se generan en el propio código: ningún archivo de nadie.

## Compresión de lo exportado (dic-2026, `docs/compresion.md` de la app)

Con la misma regla de sala limpia y **sin dependencias nuevas** (miniz_oxide, la de antes):

- `tomar::filtrar_filas_png` (filtros de fila de PNG y predictores `/Predictor 15` de Flate en PDF) está escrito desde
  la especificación W3C PNG (2.ª ed., §9.2 y §12.8) e ISO 32000-1 7.4.4.4. La elección de filtro por fila (el que deja
  menos valores de byte distintos y, a igualdad, la menor suma con signo) es propia y está medida en el banco
  `examples/compresion.rs`, con páginas inventadas en el propio código.
- `pdftoppm` se usó **solo como oráculo binario** (sus píxeles) para comprobar que lo exportado se pinta igual que
  antes.

## Según el procesador (`src/dibujo/rapido.rs`, `src/procesador.rs`, `src/banco.rs`; dic-2026)

Código propio, sin dependencias nuevas:
- los bucles vectorizables del pintor;
- la detección de instrucciones con la biblioteca estándar de Rust (`is_aarch64_feature_detected!`,
  `is_x86_feature_detected!`) y, en arm32, con `getauxval` de la libc de Android;
- `sched_setaffinity`/`sched_getcpu`, también de la libc de Android;
- los PDF inventados del banco, hechos con `miniz_oxide`, que ya estaba.

Las topologías de `docs/procesadores.md` son datos públicos de los fabricantes. No se miró código de ningún lector de PDF
ni de ningún planificador.

Propietaria, todos los derechos reservados.

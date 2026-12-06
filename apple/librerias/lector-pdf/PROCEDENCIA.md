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

Propietaria, todos los derechos reservados.

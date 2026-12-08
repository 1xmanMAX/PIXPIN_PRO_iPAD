# Teselas: lo nítido de cerca sin que el texto se mueva (dic-2026)

El usuario: «al hacer zoom el texto se mueve un poquito y se ve borroso en partes; que carguen rápido las partes
nuevas». Este documento cuenta **por qué se movía**, la **pirámide de teselas** que lo sustituye, la **API** (Rust,
JNI para Android y C para Windows) y los **números** de antes y después. Todo es implementación propia (sala limpia:
ver `PROCEDENCIA.md`); no hay dependencias nuevas.

## Por qué se movía el texto

Eran dos causas que se sumaban.

1. **La colocación en el lector de Android (lo grande).**
   - El trozo nítido se ponía con `IntOffset(r.left.toInt(), r.top.toInt())`: se truncaba hasta 1 px de la hoja.
   - Su tamaño pasaba por `toDp()` y se redondeaba.
   - La hoja base se veía con `Image` a un alto **entero** sacado de su mapa de bits, cuyo alto ya era
     `ancho·alto_pt/ancho_pt` truncado.
   - La capa del lector amplía todo eso por el aumento: a 4×, hasta 4 px de pantalla. Al llegar lo nítido (o al
     quitarlo), el texto saltaba.
   - Ahora todo va en coma flotante: `ColocacionDeLaHoja` y `pintarLaHojaConTeselas` en un solo lienzo.
2. **El rasterizado de las letras (lo fino, hasta 1,9 px de pantalla a 8×).**
   - La posición subpíxel de cada glifo se saturaba en 7/8 en vez de pasar al píxel siguiente.
   - El antialias de tiny-skia cuantiza los bordes a 1/4 de píxel. En letras de 10–15 px (la hoja entera en el
     teléfono), el centro de un trazo fino y el peso de la letra cambiaban de una escala a otra.
   - Ahora los glifos se rasterizan con **supermuestreo propio**: una máscara a k× (hasta 8×) y luego un promedio
     de cajas k×k.
   - **Dic-2026**: el supermuestreo se sustituyó por su límite exacto, la cobertura por áreas de
     `src/dibujo/cobertura.rs`: el texto queda más quieto (hoja→tesela, de 0,43 a 0,18 px) y la hoja de texto sale de 2
     a 4 veces antes. Ver [rendimiento.md](rendimiento.md).
   - La hoja entera usa letras **finas**: posición a 1/16 de píxel y máscara de hasta 192 px. Las teselas, que se ven
     casi 1:1, usan las normales (1/8 de píxel, máscara de hasta 96 px), más rápidas.

Lo prueban estos tests:

- **`tests/teselas.rs::el_texto_no_se_mueve_entre_la_hoja_y_las_teselas`.** Mide el centroide de seis palabras entre
  la hoja base y las teselas de los niveles 1–6.

  | | Antes | Ahora |
  |---|---|---|
  | Hoja → tesela (de ×1,41 a ×8) | 0,25 → 1,90 px | 0,07 → 0,43 px |
  | Entre niveles | — | ≤ 0,42 px |

- **`app/.../TeselasEnPantallaTest`** (Robolectric con esta .so). Compara la pantalla a 4× con la colocación de antes
  y con la de ahora.

Se probaron factores más baratos para las letras finas:

| Tope de la máscara (letras finas) | Hoja de texto, en frío | Peor desplazamiento a ×8 |
|---|---|---|
| 192 px | 129–142 ms | 0,43 px |
| 96 px | 115 ms | 0,58 px |
| 48 px | 103 ms | 0,57 px |
| Sin supermuestreo (lo de antes) | 43 ms | 3,6 px |

Sin antialias en la máscara supermuestreada sale 2,45 px. Solo 192 cumple el medio píxel: es lo que queda. El coste
es una vez por glifo, porque luego sale de la caché.

## La pirámide

- **Niveles.** El nivel `n` amplía `factor(n) = 2^(n/2)` la hoja base (×1,41, ×2, ×2,83, ×4…). Para un aumento `a`
  se usa `nivel_para(a, 1.08, máx)`, el nivel más bajo con `factor ≥ a/1,08`. El 0 es la hoja base.
- **Rejilla.** Teselas de `lado` px (256 en el teléfono). La tesela `(tx, ty)` a `escala` px/pt cubre los píxeles
  `[tx·lado, (tx+1)·lado) × [ty·lado, (ty+1)·lado)` de la página pintada a esa escala, con la transformación
  `[escala, 0, 0, escala, −tx·lado, −ty·lado]`. Sin redondeos: las teselas cosidas son la página entera (prueba
  `las_teselas_cosidas_son_la_pagina_entera`), y en la hoja de la lista cada una va a
  `TeselasDelPdf.caja(nivel, x, y)` en coma flotante.
- **En el teléfono** (`app/.../pdf/TeselasDelPdf.kt`):
  - **Plan por prioridad:**
    1. lo que se ve, del centro hacia fuera;
    2. un anillo de media vista a cada lado;
    3. lo que se ve en el nivel de abajo (para alejar);
    4. el centro en el nivel de arriba (para acercar);
    5. con un presupuesto del 60 % de la caché.
  - **Cargador:**
    - pide lo que falta en un despachador de 1–4 hilos (según la RAM);
    - **cancela lo que deja de verse**, también la tarea en Rust;
    - no repite lo que ya está en curso;
    - vuelve a planear cada ~50 ms mientras uno se mueve.
  - **Caché LRU** por documento, página y ancho de hoja, con un tope de 1/24 de la RAM entre 32 y 256 MB.
    `AlLiberarMemoria` la deja a la mitad o la vacía, y al anotar se olvida la del documento.
  - **Al pellizcar** se dibuja lo que ya hay, sin hueco y sin volver a la hoja borrosa:
    - la hoja base debajo;
    - encima las teselas guardadas que tocan lo visto, de los niveles más lejanos al actual a los más cercanos (a
      igual distancia, la más fina encima);
    - las de más de 4 niveles por encima, no.
  - Sustituye a `PrecargaDelPlano`, que era un único mapa de bits grande con margen que había que rehacer entero.

## Lo que se aceleró en Rust

- **Índice espacial de la lista** (`Lista::indice`):
  - una rejilla CSR de ~√n celdas por cada tramo de la lista con 512 órdenes o más;
  - entran solo las órdenes de arriba (un grupo no directo es una entrada con su propio índice);
  - lo que cubre más de 1/4 de la rejilla va siempre;
  - una tesela solo recorre lo que la toca, en el orden de la lista;
  - se hace una vez por página y se guarda con la lista.
- **Caché de glifos** generacional (dos generaciones, tope ajustable, de 8 a 64 MB según el tope del documento). Un
  glifo ya hecho se compone a mano (src-over premultiplicado) sin pasar por la tubería de tiny-skia.
- **Imágenes**: decodificadas una vez y guardadas con la lista (ya era así). Los avisos de imagen se recogen de la
  lista sin recorrerla.
- **Lotes en paralelo**: `pintar_lote` reparte las teselas en rayon (opción `paralelo`). Cada tesela rasteriza solo
  lo suyo y la lista de la página se comparte.

### Números (banco `cargo run --release --example teselas -- 5`, PDFs inventados, una máquina de 4 núcleos ruidosa)

Teselas de 256 px de lo que se ve en un teléfono de 1080×2400. «Frío»: documento nuevo con la lista hecha y los
glifos sin rasterizar. «Caliente»: al volver a una zona. Mejor de 5, en ms.

| Página | Zoom | Teselas | Frío, 1 hilo (antes → ahora) | Caliente, 1 hilo (antes → ahora) | Caliente, 4 hilos (antes → ahora) | Lote rayon en frío (ahora) |
|---|---|---|---|---|---|---|
| Plano A1 (120 000 trazos + 3 000 rótulos) | 2× | 30 | 227 → 226 | 155 → 112 | 46 → 30 | 75 |
| Plano A1 | 4× | 50 | 222 → 199 | 187 → 78 | 46 → 21 | 69 |
| Plano A1 | 8× | 50 | 168 → 100 | 148 → 34 | 38 → 10 | 41 |
| A4 de texto denso | 2× | 50 | 50 → 53 | 24 → 14 | 8,0 → 5,2 | 19 |
| A4 de texto denso | 4× | 50 | 52 → 36 | 19 → 10 | 5,5 → 3,1 | 12 |
| A4 de texto denso | 8× | 50 | 28 → 22 | 24 → 7,3 | 5,5 → 2,3 | 7,3 |
| A4 con foto 1600×1200 | 2× | 50 | 100 → 85 | 31 → 29 | 8,9 → 8,2 | 65 |
| A4 con foto | 4× | 50 | 72 → 70 | 17 → 15 | 5,1 → 4,4 | 61 |
| A4 con foto | 8× | 50 | 72 → 78 | 18 → 17 | 5,0 → 4,4 | 62 |

Interpretar la página (lista) sigue igual: plano 78–88 ms, texto 1,8 ms.

La **hoja base** a 1080 px, en frío, con letras finas:

| Página | Antes | Ahora | Por qué |
|---|---|---|---|
| Plano | ~230 ms | ~230 ms | |
| Foto | ~75 ms | ~89 ms | |
| Texto | 43 ms | 129 ms | Supermuestreo de cada glifo nuevo de la hoja entera, que es lo que deja el texto quieto |

Además, con el motor propio el lector **ya no vuelve a pintar la hoja entera a 2× o 4× al ampliar**. En un plano eso
eran segundos y decenas de MB; ahora son las teselas de lo que se ve.

## La API

### Rust (el PC la usa directamente)

```rust
use pixpinpdf::dibujo::{self, teselas::{self, Tesela}};

let n = teselas::nivel_para(aumento, 1.08, 12);           // 0: basta la hoja base
let escala = teselas::factor(n) * ancho_hoja_px / ancho_pt; // px por punto de este nivel
let lado = 256;
let quiero = teselas::cubren([l, t, r, b], ancho_px_del_nivel, alto_px_del_nivel, escala, lado); // del centro afuera
let mut buf = vec![0u8; quiero.len() * (lado * lado * 4) as usize];
let cancelar = std::sync::atomic::AtomicBool::new(false);
let informes = teselas::pintar_lote(&doc, pagina, escala, lado, &quiero, &mut buf, Some([255; 4]), Some(&cancelar))?;
// o una: teselas::pintar_tesela(&doc, pagina, escala, lado, Tesela { x, y }, &mut una, Some([255; 4]), None)?
// la hoja entera con letras finas: dibujo::dibujar(...) / dibujar_pagina(...); con las normales: dibujo::dibujar_con(..., false)
```

`buf` sale en RGBA premultiplicado, una tesela tras otra. `teselas::caja(escala, lado, t)` da su rectángulo en
píxeles del nivel.

### JNI (Android: `PdfDibujoNativo`)

```kotlin
external fun tesela(h: Long, pagina: Int, escala: Double, lado: Int, tx: Int, ty: Int,
                    destino: ByteBuffer, fondo: Int, tarea: Long, bgra: Boolean): Int
external fun teselas(h: Long, pagina: Int, escala: Double, lado: Int, xs: IntArray, ys: IntArray,
                     destino: ByteBuffer, fondo: Int, tarea: Long, bgra: Boolean, hilos: Int): Int
```

- Devuelven los avisos (≥ 0) o −1.
- `destino` es un `ByteBuffer` directo de `lado²·4` (o `n·lado²·4`) bytes.
- `tarea` es la de `PdfDibujo.Tarea`, para cancelar.
- En Kotlin, `PdfDibujo.tesela(...)` devuelve el `Bitmap`. Con una .so anterior cae a `pintar`, que da lo mismo.

### C (Windows u otro lenguaje: `include/pixpinpdf.h`, opción `c`)

```sh
cargo build --release --no-default-features --features "paralelo c"   # pixpinpdf.dll / libpixpinpdf.so / .dylib
```

```c
PxPdf *d = pxpdf_abrir("plano.pdf", NULL);
if (!d) { char e[256]; pxpdf_ultimo_error(e, sizeof e); }
double w, h; pxpdf_tamano(d, 0, &w, &h);
int n = pxpdf_nivel_para(4.0, 1.08, 12);
double escala = pxpdf_factor(n) * 1080.0 / w;
uint8_t buf[256 * 256 * 4];
int avisos = pxpdf_tesela(d, 0, escala, 256, 3, 5, buf, 0xFFFFFFFF, /*bgra*/ 1);   /* < 0: error */
/* varias: pxpdf_teselas(d, 0, escala, 256, n, xs, ys, buf_n, 0xFFFFFFFF, 1, 0); el último 0: los hilos de rayon */
pxpdf_cerrar(d);
```

- Los punteros son del que llama.
- No se lanza nada a través de la frontera (todo pasa por `catch_unwind`).
- El último error es por hilo.
- `pxpdf_cancelar` / `pxpdf_seguir` paran o reanudan lo que está pintando ese documento.
- `pxpdf_tope`, `pxpdf_memoria` y `pxpdf_vaciar` gestionan la caché.

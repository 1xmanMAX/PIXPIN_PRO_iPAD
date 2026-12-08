# Rendimiento de abrir, cargar y mover un PDF (dic-2026)

El encargo: gastar menos CPU, RAM, batería y disco al **abrir**, **cargar** (la primera página nítida) y **mover**
(desplazar y ampliar) un PDF, sin perder calidad y pensando en la gama baja. La GPU ya se evaluó y no compensa
([gpu.md](gpu.md)): aquí no se repite. Lo que depende del procesador (hilos y núcleos según el chip, bucles con NEON,
armv7 con NEON y «Medir este teléfono») está en [procesadores.md](procesadores.md).

## Cómo se mide

- **Banco** `examples/rendimiento.rs`, con cuatro PDFs **inventados** por `herramientas/generar-banco-rendimiento.py`
  (semilla fija; se generan fuera del repositorio, nunca con archivos de nadie):

  | PDF | Qué es | Tamaño |
  |---|---|---|
  | plano | 3 hojas A1, rejilla, 150 000 trazos finos y 4 000 rótulos por hoja | 5,1 MB |
  | texto | libro de 600 páginas, flujo de referencias (`/XRef`) y paquetes (`/ObjStm`) | 0,9 MB |
  | escaneado | 60 páginas con un JPEG de 1654×2339 (200 ppp), la mitad en color | 14,8 MB |
  | fuentes | 120 páginas, 34 TrueType incrustadas enteras, 8 por página y colores variados | 9,4 MB |

- Cada PDF se mide **en un proceso aparte**, con el archivo **fuera de la caché del sistema** (`dd iflag=nocache`):
  como recién descargado. Se da la mediana de 5 procesos.
- Qué mide:
  - **abrir**: `Documento::abrir` más las medidas de todas las páginas (lo que pide la app);
  - **primera nítida**: de antes de abrir a tener la hoja base de la página 1 a 1080 px;
  - **hoja nueva**: la hoja base de las páginas 2 a 13, al desplazar;
  - **ms por tesela**: lo que se ve de un teléfono de 1080×2400 a 2× y a 4×, en un hilo, en frío (recién pintada la
    hoja) y en caliente (al volver);
  - **RAM**: el pico del proceso (VmHWM) y el del montón de Rust, con un asignador que cuenta;
  - **asignaciones** y **bytes leídos del disco** (`read_bytes` de `/proc/self/io`).
- **Calidad**: `--volcar` guarda la hoja base de las páginas 1 y 2 y las teselas a 2× y 4× en bruto, y `--comparar`
  las compara con las del pintor anterior, con los umbrales de `tests/gpu.rs` (media ≤ 1,5 por canal y ≤ 1 % de
  canales con más de 64 de diferencia). Además, `tests/teselas.rs` (texto quieto entre la hoja y las teselas) y
  `tests/gpu.rs`.
- **Teselas por cuadro** al desplazar: una simulación del lector en la JVM con el plan de verdad (ver «Predicción del
  desplazamiento», en lo descartado).

Máquina: x86-64 de 4 núcleos compartida con otros trabajos (hay ruido de ±10 %). En un teléfono de gama baja los
tiempos son de 4 a 10 veces mayores, pero las proporciones se mantienen: lo que se quita es trabajo, no espera.

## Antes y después

Mediana de 6 rondas, alternando el banco compilado con el código de antes y el de ahora (mismo binario de medida,
archivos fuera de la caché). Tiempos en un hilo; «tesela» es lo que cuesta de media cada una de 256 px.

| PDF | Medida | Antes | Después | Cambio |
|---|---|---:|---:|---:|
| plano | abrir | 5,1 ms · 5 124 KB leídos | 1,0 ms · 452 KB | −80 % · −91 % |
| plano | primera nítida | 420 ms · 5 124 KB | 276 ms · 1 988 KB | −34 % · −61 % |
| plano | hoja nueva | 306 ms | 247 ms | −19 % |
| plano | tesela 2× / 4× en frío | 14,3 / 4,6 ms | 10,2 / 2,3 ms | −29 % / −50 % |
| plano | lista de una hoja guardada | 87,7 MB | 50,9 MB | −42 % |
| plano | pico del montón / del proceso | 273 / 269 MB | 185 / 223 MB | −32 % / −17 % |
| plano | asignaciones | 3,22 M | 2,41 M | −25 % |
| texto | abrir | 3,5 ms · 904 KB | 2,4 ms · 196 KB | −31 % · −78 % |
| texto | primera nítida | 111 ms | 27 ms | −76 % |
| texto | hoja nueva | 22,2 ms | 10,3 ms | −53 % |
| texto | tesela 2× / 4× en frío | 0,99 / 0,59 ms | 0,38 / 0,32 ms | −61 % / −47 % |
| texto | tesela en caliente (glifos en caché) | 0,15–0,22 ms | 0,17–0,22 ms | +1 a +8 % |
| texto | pico del montón / del proceso | 27,7 / 32,3 MB | 21,7 / 27,3 MB | −22 % / −16 % |
| escaneado | primera nítida | 65 ms | 53 ms | −18 % |
| escaneado | hoja nueva | 85 ms | 73 ms | −15 % |
| escaneado | tesela 2× frío / caliente | 1,60 / 0,99 ms | 1,12 / 0,51 ms | −30 % / −48 % |
| escaneado | tesela 4× | 0,45 ms | 0,17 ms | −62 % |
| fuentes | primera nítida | 185 ms | 56 ms | −70 % |
| fuentes | hoja nueva | 170 ms | 39 ms | −77 % |
| fuentes | tesela 2× / 4× en frío | 1,72 / 0,58 ms | 0,56 / 0,31 ms | −68 % / −47 % |
| fuentes | tesela en caliente | 0,15–0,24 ms | 0,17–0,25 ms | +4 a +13 % |
| fuentes | pico del montón / del proceso | 74,4 / 85,1 MB | 55,9 / 69,3 MB | −25 % / −19 % |
| fuentes | asignaciones | 705 k | 468 k | −34 % |

Sin cambio: lo leído del disco en total al recorrer el plano, el escaneado y el de fuentes (se leen igual, solo que
cuando hace falta), y la RAM del escaneado (la manda el JPEG decodificado). Abrir el escaneado son décimas de ms
(ruido).

**Lo único que empeora**: la tesela de texto **en caliente**, entre 0,01 y 0,02 ms, porque el glifo guardado ya no
lleva el color y se colorea al componer. Se acepta: en frío (lo que se ve al llegar a una zona) gana del 47 al 68 %, y
la caché de glifos ocupa la cuarta parte y vale para todos los colores.

## Lo que se aplicó

### 1. Cobertura exacta de los glifos (`src/dibujo/cobertura.rs`)

El perfil (callgrind) de la primera hoja de un libro daba el **72 %** del tiempo a rasterizar glifos y el 54 % a
`Mask::fill_path` de tiny-skia. Para que el texto no se moviera entre la hoja y las teselas ([teselas.md](teselas.md))
cada glifo se rasterizaba a 8× y se promediaba, y eso para **cada posición subpíxel**: hasta 16×16 en la hoja entera.

- Primero se probó una **máscara maestra** por glifo y fase, de la que salía cada posición corriéndola submuestras
  enteras: idéntica bit a bit, y la primera hoja del libro pasó de 148 a 31 ms. Pero en el PDF de muchas fuentes
  seguía mandando el rasterizado de las maestras (55 %).
- Lo que quedó: un **rasterizador propio por áreas**. Cada segmento del contorno (las curvas, aplanadas a 1/50 de
  píxel) aporta, fila a fila, el área con signo que deja a su derecha en cada columna; la cobertura es la suma de la
  fila, en valor absoluto y sin pasar de 1 (regla del no-cero). Es **el límite exacto** del supersampling de caja que
  se hacía, sin máscara a 8× ni promedio, y con coste proporcional al contorno y no al área. Sustituye a las maestras.
- Calidad: frente al pintor anterior, media ≤ 0,37 por canal y 0 % de canales con más de 64. Las diferencias son de
  antialias en los bordes (a 4×, donde antes no había supersampling, mandaba la cuantización a 1/4 de píxel de
  tiny-skia). **El texto queda más quieto**: hoja→tesela a ×8, de 0,43 a 0,18 px; entre niveles, de 0,42 a 0,11 px.

### 2. La caché de glifos guarda la cobertura, sin color

Cada glifo se guardaba en RGBA y con su color en la clave: el mismo glifo en otro color (enlaces, títulos, capas de un
plano) se rasterizaba otra vez y cada píxel ocupaba 4 bytes. Ahora se guarda 1 byte por píxel y se colorea al componer
con la misma aritmética (los volcados salían idénticos).

### 3. Lista de dibujo más compacta

En el plano, la lista de una hoja de 188 000 órdenes ocupaba 88 MB (≈ 430 B por línea):

- cada trazo creaba su `Arc<Trazo>` aunque fuera igual al anterior: ahora se comparte;
- `Pintura::Sombreado` llevaba su matriz dentro y hacía que cada orden midiera 192 B: va en una caja (es rara) y cada
  orden mide 32 B menos;
- los vectores crecían al doble y se quedaban con la holgura: se ajustan al terminar la página.

Se descartó ir más lejos (índices a una tabla de matrices, cajas en `f32`, trayectos en un arena): tocaba el pintor,
«Tomar del PDF», la GPU y el índice espacial, con más riesgo que ganancia.

### 4. Mapear desde 256 KB (antes, leer entero hasta 8 MB)

Abrir un PDF de menos de 8 MB lo leía entero del disco al montón. Mapeado, abrir lee el índice y el árbol de páginas y
cada página trae lo suyo; lo leído es caché del sistema, que se suelta sola con poca memoria. **En Windows sigue en
8 MB**: allí un archivo mapeado no se puede sobrescribir ni borrar mientras está abierto.

Riesgo conocido (el de siempre con los de más de 8 MB): si otro trunca el archivo mientras se pinta, el sistema manda
SIGBUS. La app reemplaza los PDF escribiendo al lado y con `renameTo` (atómico: lo mapeado sigue valiendo). Solo el
respaldo `copyTo(overwrite = true)` de `ComprimirPdf`/`PdfSqueezeService`, si el renombrado falla, escribe encima; es
código de la compresión (otro trabajo en paralelo) y queda anotado para él.

### 5. Imágenes sin girar pintadas en enteros

Pintar el JPEG de una hoja escaneada pasaba por la tubería de coma flotante de tiny-skia (el 37 % del tiempo de la
hoja). Una imagen sin girar, sin máscara ni mezcla y opaca al 100 % se remuestrea ahora directa al destino, igual que
`draw_pixmap` (bilineal o vecino más cercano, muestra en el centro del píxel, bordes repetidos, el rectángulo con
antialias). Diferencia con tiny-skia: como mucho 1 nivel; con vecino más cercano, ninguna.

## Lo que ya estaba (no se tocó)

- Carga perezosa del índice y de los objetos: abrir lee el final del archivo y su `xref` (tabla clásica, flujos
  `/XRef`, híbridos, `/Prev`); cada objeto se lee la primera vez que se pide, con caché LRU, y los `/ObjStm` se
  descomprimen una vez. Abrir el libro de 600 páginas cuesta ~3 ms.
- DCT escalado (1/2, 1/4, 1/8) al decodificar JPEG y niveles de resolución en JPX, según la escala a la que se ve.
- Caché de fuentes por documento (se leen una vez) y de glifos rasterizados.
- Cancelación temprana (por tesela, también dentro de Rust) y nada de planes con los dedos encima.
- Teselas en blanco compartidas, topes de caché por gama e hilos de baja prioridad.

## Lo que se investigó y se descartó (o se deja para después)

- **Predicción del desplazamiento por velocidad** (precargar hacia donde va el gesto). Se probó un anillo orientado:
  si lo visto se movió más de un 2 % desde el plan anterior (~50 ms), alargarlo hacia delante y casi nada por detrás o
  a los lados, en lugar del anillo simétrico de media vista. Se midió con una simulación del lector (60 cuadros/s, un
  plan cada 3 cuadros, como mucho 3 u 8 teselas pintadas por cuadro, gama baja) en un libro a 2× y 3× y un plano a 6×:

  | Escenario | Simétrico (lo de siempre) | Orientado, 1 vista delante | Orientado, ½ vista |
  |---|---|---|---|
  | libro 2×, 900 px/s, 3 por cuadro | 1,88/cuadro · huecos 7,1 % · inútiles 111 | 2,09 · 6,9 % · 136 | 2,42 · 6,9 % · 175 |
  | plano 6×, en diagonal, 3 por cuadro | 1,76 · 4,7 % · 140 | 2,16 · 4,7 % · 217 | 2,54 · 4,7 % · 284 |
  | plano 6×, a la derecha, 8 por cuadro | 2,37 · 1,5 % · 217 | — | 3,23 · 1,5 % · 372 |

  «Huecos»: teselas que se ven y aún no están; «inútiles»: pintadas y nunca vistas. Lo que deja huecos es la velocidad
  de pintar, no el plan: en 50 ms lo visto se mueve mucho menos que la media vista que ya se precarga, y cambiar la
  forma del anillo a cada plan hace pintar teselas que el plan siguiente ya no quiere. **Más trabajo (del 11 al 40 %)
  y los mismos huecos**: descartada. El anillo simétrico se queda.

- **Linealización (PDF «optimizado para la web»)**: sirve para empezar a mostrar un PDF que se está descargando. En el
  teléfono el archivo ya está entero en el disco y la carga perezosa con mmap lee solo lo necesario: no aporta nada
  más.
- **Árbol de páginas perezoso**: recorrerlo entero cuesta 1–3 ms incluso en 600 páginas, y la app necesita las medidas
  de todas para colocar las hojas. No compensa.
- **Composición de las líneas finas en enteros** (el algoritmo de Wu del plano): se probó y no ganó de forma clara
  (dentro del ruido), y sumaba redondeos donde se solapan muchas líneas (media 0,39, máx. 9). Descartada.
- **DCT escalado para la hoja base de un escaneado**: la hoja de 1080 px de un escaneado de 1654 px necesita la
  resolución completa (1/2 serían 827 px, que habría que ampliar). Ya se usa cuando la imagen se ve a menos de 0,35.
- **Vistas previas progresivas de baja resolución**: el lector ya muestra la hoja base escalada mientras llegan las
  teselas, y con lo de arriba la primera nítida llega en decenas de milisegundos. Otra pasada más borrosa costaría CPU
  sin cambio visible.
- **Reutilizar mapas de bits (`inBitmap`/pool) y pintar directo en el `Bitmap`** (`AndroidBitmap_lockPixels`): la
  copia del búfer al mapa de bits son 256 KB por tesela (~20–40 µs en un teléfono), del 1 al 5 % de una tesela. Un pool
  exige saber cuándo un mapa de bits sale del último fotograma (la caché no lo sabe). No compensa el riesgo; se deja.
- **Teselas comprimidas en RAM o en disco para reabrir rápido**: es terreno del trabajo paralelo sobre compresión. Aquí
  no se toca nada de teselas en disco para no pisarse.
- **Hilos según la temperatura** (la Thermal API de Android, `PowerManager.getThermalHeadroom`, desde Android 11): la
  idea es bajar a un hilo de teselas cuando el margen térmico se acaba. Sin un teléfono real no se puede medir si ahorra
  batería o solo retrasa lo nítido; queda para la fase de medidas en el S24 Ultra y el P40 (ver gpu.md). Los hilos ya
  dependen de los núcleos y de la memoria.

## Referencias (leídas como idea; no se copió código)

- ISO 32000-1:2008, 7.5 (estructura del archivo, `xref`, flujos de objetos) y anexo F (linealización).
- R. Levien, «Inside the fastest font renderer in the world» (font-rs): acumulación de áreas con signo.
  <https://medium.com/@raphlinus/75ae5270c445>
- P. Walton, «Pathfinder, a fast GPU-based font rasterizer in Rust»: la cobertura trapezoidal.
  <https://pcwalton.github.io/_posts/2017-02-14-pathfinder.html>
- Android, «Thermal API» (ADPF). <https://developer.android.com/games/optimize/adpf/thermal>
- La reducción en la IDCT de JPEG (1/2, 1/4, 1/8) y los niveles de resolución de JPEG 2000 (ITU-T T.81, T.800).

# Verificacion de lector-cad

## El oraculo (fuera de la libreria)

Como referencia se uso **opencadcodec** (rev `c9ffcac`, la que usa hoy `crates/pindesk-cad`), MPL-2.0, **solo como
caja negra**: un programa aparte, en una carpeta temporal fuera del repositorio, que la usa como dependencia por su
API publica (`DwgReader`, `DxfReader`, `CadDocument::model_space_entities`, `layers`, `header`). No se copio ni se
leyo su codigo, y ese programa **no es parte de lector-cad ni se sube al repositorio**. Para rehacerlo: un binario de
Rust con `opencadcodec = { git = "https://github.com/HakanSeven12/opencadcodec.git", rev = "c9ffcac" }` y
`serde_json`, que por cada plano escribe una linea JSON con el mismo formato que `lcad-dump --resumen`:

| Campo | Que es |
|---|---|
| `archivo`, `version` | nombre y version (`AC1032`...) |
| `tipos` | cuantas entidades de cada tipo DXF hay en el espacio modelo |
| `capas` | por capa: `color` (ACI; RGB como `-(rgb)-1000`), `apagada`, `congelada`, `grosor` |
| `extension` | `$EXTMIN` y `$EXTMAX` (x, y) |
| `firmas` | por entidad, su tipo y sus coordenadas clave redondeadas a 0,01 (LINE sus extremos, CIRCLE centro y radio, LWPOLYLINE vertices y el primero, INSERT bloque y punto, TEXT/MTEXT punto, HATCH patron y contornos, SPLINE grado y polos...) |
| `ms` | lo que tardo en leerlo |

El mismo programa sirve para generar muestras: lee un plano y lo vuelve a escribir en cada version de DWG (R13 a
2018) y de DXF (R12, 2000 y 2018, en ASCII y binario).

## Las muestras (solo en la carpeta temporal)

- 10 planos de muestra de Autodesk (`download.autodesk.com/us/samplefiles/acad/`): 2007 y 2010.
- 11 planos de las pruebas de opencadcodec (2013 y 2018).
- Todos ellos reescritos por opencadcodec en cada version de DWG y DXF: 190 planos en total.

No se suben al repositorio (su licencia no es clara). Las versiones R13, R14, 2000, 2004 y parte de 2010-2018 solo
existen como reescritas por opencadcodec: estan bien formadas pero no las escribio AutoCAD.

## Como se compara

```sh
oraculo resumen carpeta/ > oraculo.jsonl
lcad-dump --resumen carpeta/ > nuestro.jsonl
lcad-dump --comparar oraculo.jsonl nuestro.jsonl
```

`--comparar` agrupa por version y da la tasa de aciertos (ver `crates/lcad-dump/src/comparar.rs`): **tipos** suma de
min/max de las cuentas por tipo; **capas** nombres comunes / union; **props** capas comunes que coinciden en color,
apagada, congelada y grosor; **ext** extension igual a 1e-6 de la diagonal; **geom** firmas en comun / las del mayor
(los numeros de los bloques anonimos, `*U12`, no cuentan: cada lector los pone a su manera).

## Resultados (9-nov-2026)

| Version | Planos | Leidos | Tipos | Capas | Props | Ext | Geometria | ms lector-cad | ms oraculo |
|---|---|---|---|---|---|---|---|---|---|
| DWG R13 (AC1012) | 12 | 12 | 99,4 % | 100 % | 75,0 %* | 100 % | 99,7 % | 10,0 | 35,0 |
| DWG R14 (AC1014) | 12 | 12 | 99,4 % | 100 % | 75,0 %* | 100 % | 99,7 % | 9,9 | 29,9 |
| DWG 2000 (AC1015) | 12 | 12 | 99,4 % | 100 % | 100 % | 100 % | 99,7 % | 9,3 | 29,2 |
| DWG 2004 (AC1018) | 12 | 12 | 99,4 % | 100 % | 100 % | 100 % | 99,7 % | 14,7 | 42,7 |
| DWG 2007 (AC1021) | 17 | 17 | 100 % | 100 % | 100 % | 100 % | 100 % | 85,4 | 131,7 |
| DWG 2010 (AC1024) | 18 | 18 | 99,4 % | 100 % | 100 % | 100 % | 99,7 % | 26,4 | 101,6 |
| DWG 2013 (AC1027) | 13 | 13 | 98,9 % | 100 % | 100 % | 100 % | 99,4 % | 17,0 | 44,5 |
| DWG 2018 (AC1032) | 18 | 18 | 99,4 % | 100 % | 100 % | 100 % | 99,7 % | 18,6 | 53,2 |
| DXF ASCII (R12, 2000, 2018) | 40 | 40 | 100 % | 100 % | 100 % | 100 % | 100 % | 70,1 | 216,4 |
| DXF binario (R12, 2000, 2018) | 36 | 36 | 100 % | 100 % | 100 % | 100 % | 100 % | 39,0** | 240,7** |

\* R13 y R14 no guardan grosores de linea: lector-cad da «el de por defecto» (-3) y opencadcodec 0. Los demas
campos de las capas coinciden. \*\* opencadcodec no lee 3 de los DXF binarios de R12 (los que el mismo escribio):
los tiempos son de los 33 que leen los dos; lector-cad lee los 36.

Las unicas diferencias en tipos y geometria:

- **MPOLYGON** (6 por version en un plano): no esta en la especificacion de la ODA; lector-cad lo deja como entidad
  desconocida (con su dibujo de reserva) y opencadcodec lo lee como un HATCH. En DXF si se lee (como HATCH).
- **PLANESURFACE**: lector-cad da el nombre de su clase y opencadcodec el generico SURFACE (ninguno lo dibuja).

Ademas, comparando lo que lee lector-cad de un DWG con lo que lee del DXF del mismo plano: los 674 textos y
atributos de `blocks_and_tables` (2000) y los 134 textos, MTEXT y MULTILEADER (texto y lineas) del plano de
anotaciones en 2007, 2010 y 2018 son identicos.

## Tiempo y memoria

Lectura de un plano, media de 5 (Linux, x86_64, un nucleo, `--release`), y pico de memoria del proceso tras leerlo:

| Plano | Version | Tamano | lector-cad | opencadcodec | Memoria lector-cad | Memoria opencadcodec |
|---|---|---|---|---|---|---|
| colorwh.dwg (36 000 SOLID) | 2007 | 1,8 MB | 50-60 ms | 48 ms | 36 MB | 58 MB |
| visualization_-_condominium | 2010 | 1,4 MB | 5,6 ms | 31,0 ms | 7,5 MB | 22,6 MB |
| annotation_scaling_and_multileaders | 2007 | 0,2 MB | 3,5 ms | 9,6 ms | 6,1 MB | 15,6 MB |
| civil_example-imperial | 2010 | 0,2 MB | 0,7 ms | 4,0 ms | | |
| mpolygon-fixture | 2013 | | 0,3 ms | 1,6 ms | | |
| anonymous-names | 2018 | | 0,2 ms | 1,4 ms | | |
| blocks_and_tables (reescrito) | R13 | | 3,2 ms | 11,5 ms | | |
| blocks_and_tables (reescrito) | 2000 | | 3,1 ms | 12,7 ms | 7,2 MB | 23,1 MB |
| blocks_and_tables (reescrito) | 2004 | | 4,8 ms | 11,3 ms | | |
| blocks_and_tables (reescrito) | DXF 2018 | | 6,2 ms | 26,5 ms | 6,5 MB | 16,9 MB |
| blocks_and_tables (reescrito) | DXF binario | | 3,7 ms | 30,9 ms | | |

(El pico de memoria incluye unos 2,7 MB del propio programa antes de leer.) `cargo bench -p lector-cad` da ademas,
para un DXF sintetico de 200 000 entidades (14 MB): leer 220 ms (64 MB/s), teselar 76 ms (667 000 puntos) y cuatro
niveles de detalle en 5 ms.

## Robustez

`cargo test` corre miles de planos rotos a proposito (bytes cambiados, cortados, repetidos, insertados, valores
extremos) sobre un DXF ASCII y binario de prueba y cabeceras DWG de cada version, con las comprobaciones de
desborde activas. Las pruebas `#[ignore]` hacen lo mismo con los planos de una carpeta:

```sh
LECTOR_CAD_MUESTRAS=/ruta/planos cargo test -p lector-cad --test robustez -- --ignored --nocapture
LECTOR_CAD_MUESTRAS=/ruta/planos LECTOR_CAD_MUTACIONES=5000 cargo test -p lector-cad --test robustez muestras_mutadas -- --ignored
```

Con 14 planos de todas las versiones y 5000 mutaciones por plano (70 000 planos rotos), ningun panico. Lo que
encontraron por el camino: un bucle sin fin con un arco de angulo enorme y los MINSERT de miles de filas y columnas
(ahora con tope de entidades desplegadas).

## 3D (9-nov-2026)

### Las muestras (solo en la carpeta temporal)

- Los cuatro planos de muestra de Autodesk con solidos (`download.autodesk.com/us/samplefiles/acad/`, DWG 2010
  escritos por AutoCAD, ACIS en SAB de ASM 216 dentro de cada entidad): `visualization_-_aerial`,
  `visualization_-_condominium_with_skylight`, `visualization_-_conference_room` y
  `visualization_-_sun_and_sky_demo`. 132 modelos ACIS (129 3DSOLID y 3 PLANESURFACE) con planos, cilindros, conos,
  esferas (algunas de radio negativo), toros, B-splines (barridos, redondeos, solevados, extrusiones y desfases) y
  curvas de interseccion.
- Esos cuatro reescritos por opencadcodec (como caja negra) en DWG R14, 2000, 2004, 2007, 2010, 2013 y 2018 y en DXF
  2000, 2013 y 2018: en 2013+ el SAB va al almacen AcDs (DWG) o a ACDSDATA (DXF); en DXF 2000, el modelo pasado a
  SAT de texto (version 21500) y cifrado.
- Siete primitivas (caja, cuna, piramide, cilindro, cono, esfera y toro de medidas conocidas) y un MESH, escritos por
  opencadcodec en las mismas versiones (SAT 4.0 en R14-2007, SAB en 2010+).

No hay a mano un DWG de AutoCAD con SAT de R13-2007, ni con MESH, ni con atributos de varias lineas: esas partes
estan comprobadas con ficheros de opencadcodec (bien formados, pero no escritos por AutoCAD) o, las ultimas, sin
muestra.

### Como se comprueba

No hay un oraculo que tesele ACIS (opencadcodec guarda y reescribe los datos ACIS pero no los dibuja). Se comprueba
con invariantes geometricos:

- **Cerrado y orientado**: soldando los vertices, cada arista con tantos triangulos en un sentido como en el otro
  (`Malla::aristas_abiertas`), y volumen con signo positivo (normales hacia fuera).
- **Volumenes y areas** de primitivas contra sus formulas.
- **Cajas** contra las `$EXTMIN/$EXTMAX` que guardo AutoCAD.
- **El mismo modelo en cada formato** (SAB en la entidad, AcDs, ACDSDATA, SAT de texto) da la misma malla.
- **A ojo**: `lcad-dump 3d` a glTF/OBJ pintado con three.js en Chromium sin pantalla (Playwright), cuatro vistas
  por plano y con un corte horizontal para ver el interior.

`lcad-dump --acis-prueba plano` tesela cada modelo ACIS y dice caras exactas, aproximadas y fallidas, triangulos,
aristas abiertas, volumen, area y ms.

### Resultados

| Muestra | Modelos ACIS | Cerrados | Caras exactas / aproximadas / fallidas | Triangulos (nivel 2) |
|---|---|---|---|---|
| aerial (2010) | 6 | 5 + 1 lamina | 26 / 0 / 0 | 2 450 |
| condominium_with_skylight (2010) | 76 | 76 | 775 / 2 / 0 | 143 904 |
| conference_room (2010) | 35 | 33 + 2 laminas | 327 / 0 / 0 | 85 344 |
| sun_and_sky_demo (2010) | 15 | 15 | 146 / 0 / 0 | 2 276 |

- Los **129 3DSOLID salen cerrados y bien orientados**; las 3 PLANESURFACE son laminas (abiertas por naturaleza).
  Las 2 caras aproximadas son redondeos de vertice (`VBL_SURF`), en el plano de sus lazos.
- **Las 60 reescrituras** (R14-2018 en DWG, 2000/2013/2018 en DXF) dan exactamente los mismos triangulos y los
  mismos solidos cerrados que el original: el SAB de la entidad, el del almacen AcDs, el de ACDSDATA y el SAT de
  texto 21500 se leen igual.
- **Cajas** (`tres_d::modelo`) contra las de AutoCAD: en el condominio coinciden las seis cifras al decimal; en
  aerial y conference_room coinciden x, y y la z maxima (la z minima de AutoCAD baja a -6,7 y -2,0 sin que haya
  solidos ahi: su caja no es ajustada); en sun_and_sky AutoCAD da x hasta 441 y los 15 solidos llegan a 311 (el
  resto lo ponen la camara y el sol de `*temporary_system_cameras_layer`, que no son solidos).
- **Primitivas** (nivel 2): caja 6 000 (exacto), cuna 3 000 (exacto), piramide 500 (exacto), cilindro 1 557,6 de
  1 570,8, cono 519,8 de 523,6, esfera 1 427,3 de 1 436,8, toro 1 751,7 de 1 776,5 (las cuerdas quedan por dentro;
  la diferencia baja con el nivel de detalle, y una prueba lo comprueba).
- **MESH**: el de opencadcodec sale igual en R14-2018 y en su DXF (8 vertices, 6 caras, 12 aristas); con 3 niveles
  de suavizado, 384 cuadrilateros cerrados (y con pliegues -1 en todas las aristas se queda el cubo).
- **A ojo**: el condominio (pisos, tabiques, lamparas, cojines, sillas), la sala de reuniones (mesa ovalada,
  sillas, fluorescentes en sus INSERT a 120 de altura) y las primitivas se ven como deben; lo magenta de las
  capturas son las caras de atras que se ven por los cortes.

### Robustez

- `tests/tres_d.rs`: una caja, un cilindro y una esfera escritos en las pruebas (SAT 4.0 y 7.0 y su SAB) mutados
  1 500 veces cada uno (bytes cambiados, cortados, duplicados, borrados, numeros extremos, punteros a cualquier
  sitio, llaves sueltas) y el DXF 3D de las pruebas otras 1 500. Con `LECTOR_CAD_FUZZ=20000` (140 000 casos):
  ningun panico y ninguno pasa de 5 s. Subtipos anidados 100 000 veces y un `{ ref }` que se apunta a si mismo se
  cortan.
- `tests/robustez.rs` saca ahora tambien el modelo 3D de cada plano mutado; con 1 000 mutaciones de 7 planos 3D
  (SAB en la entidad, SAT de R2000, AcDs de 2013/2018, MESH, DXF con SAT y con ACDSDATA): ningun panico.
- Lo que encontraron: un modelo roto cuyos vertices apuntaban a otro registro daba tamano 0 y troceaba un circulo en
  2 000 tramos (5 s); el tamano ahora cuenta las curvas, y las caras con mas de 20 000 puntos de borde no cambian
  diagonales.

### Tiempo

`cargo bench -p lector-cad` (Linux, x86_64, un nucleo, `--release`), mediana de 5:

| Plano | Nivel 0 | Nivel 1 | Nivel 2 | Nivel 3 |
|---|---|---|---|---|
| 2 000 cilindros 3DSOLID (DXF sintetico) | 91 mil triangulos en 132 ms | 222 mil en 354 ms | 546 mil en 951 ms | 2,2 M en 5,3 s |
| condominium_with_skylight | 51 mil en 179 ms | 84 mil en 265 ms | 142 mil en 392 ms | 362 mil en 1,0 s |
| conference_room | 36 mil en 133 ms | 63 mil en 182 ms | 101 mil en 267 ms | 243 mil en 672 ms |
| sun_and_sky_demo | 1 340 en 2,8 ms | 1 808 en 3,4 ms | 2 744 en 5,0 ms | 5 084 en 9,7 ms |

Entre 270 000 y 690 000 triangulos por segundo. Lo que mas cuesta son las caras B-spline (la inversa de cada punto
del borde) y los cambios de diagonal.

## Una sola implementacion 3D y lo optimizado (10-nov-2026)

El 3D se habia escrito dos veces en paralelo: `tres_d` (la de PinDesk para Windows, esta) y `solidos` (rama
`claude/lector-cad-3d`, commit 42c9415, la que usaba Android). Antes de quedarse con una se compararon sobre los
mismos ficheros, con un arnes fuera de la libreria (los dos crates por ruta, cada plano en su proceso): piezas,
avisos, triangulos, aristas abiertas tras soldar a 1e-7 del tamano de cada pieza (estricto: una union en T cuenta
como abierta), volumen de lo cerrado, tiempos y pico de memoria (`VmHWM`); y se pintaron las dos mallas lado a
lado con un z-buffer, con las aristas abiertas en rojo.

### Como estaban (61 ficheros: 7 SAT de primitivas y 54 planos)

| | `tres_d` (inicial) | `solidos` |
|---|---|---|
| Piezas | 389 | 422 |
| Planos donde faltaban piezas | 12 | 0 |
| Piezas cerradas | 239 | 93 |
| Aristas abiertas | 972 | 35 809 |
| Triangulos | 308 270 | 472 795 |

A `tres_d` le faltaban piezas por **leer**, no por teselar: el SAT de ACIS 1.06 de los 3DSOLID y REGION de R13 y
R14 (cabecera de una sola linea), el SAB que empieza por «ASM BinaryFile4» (AutoCAD 2018+, en AcDs y en ACDSDATA) y
la etiqueta 23 del SAB (superficies de extrusion, revolucion y barrido). `solidos` lo leia todo, pero dejaba uniones
en T entre caras (10 de 76 solidos del condominio cerrados, frente a 76 de 76) y no cerraba cilindros ni conos.

### Como quedo (la unificada frente a `solidos`, mismos 61 ficheros)

| | unificada | `solidos` |
|---|---|---|
| Piezas | 422 | 422 |
| Piezas cerradas | 253 | 93 |
| Aristas abiertas | 1 182 | 35 809 |
| Triangulos | 309 004 | 472 795 |
| Avisos | 1 (2 caras aproximadas) | 7 |

Las 1 182 aristas abiertas que quedan son de lo que es abierto por naturaleza (3DFACE, mallas de caras, REGION,
superficies). Volumenes de primitivas frente al valor exacto (nivel 2; las cuerdas van por dentro):

| Primitiva | Exacto | unificada | `solidos` |
|---|---|---|---|
| Caja 2 x 3 x 4 | 24 | 12 tri, 0,00 % | 12 tri, 0,00 % |
| Cilindro r 2, h 5 | 62,832 | 306 tri, -0,68 % | 106 tri, abierta (42 aristas) |
| Cono r 3, h 4 | 37,699 | 226 tri, -0,45 % | 119 tri, abierta (60) |
| Tronco r 3 a 1, h 4 | 54,454 | 182 tri, -0,54 % | 144 tri, abierta (142) |
| Esfera r 2 | 33,510 | 2 400 tri, -0,66 % | 756 tri, -2,14 % |
| Toro 5 / 1 | 98,696 | 2 100 tri, -1,74 % | 1 296 tri, -2,03 % |
| Toro 1000 / 3 | 177 652,9 | 2 100 tri, -1,74 % | 1 296 tri, -2,03 % |

De `solidos` pasaron a `tres_d`: la lectura de ACIS 1.x, del SAB de ASM y de las etiquetas 18 y 23; las aristas en
alambre para la planta, la caja de las entidades ACIS y los solidos como 3DFACE al exportar a R12; y la llamada por
entidad (`tres_d::malla_de_entidad`). De `tres_d` queda todo lo demas: el modelo de datos (`Entidad::tres_d`), el
B-rep con las aristas compartidas y las uniones en T reparadas, el bufer «LC3D», los ejemplares, los espesores.

### Lo optimizado (medido)

Instrucciones con callgrind (no dependen de lo ocupada que este la maquina), misma malla antes y despues:

| Que | Antes | Despues |
|---|---|---|
| `tres_d::modelo` de conference_room (109 766 triangulos) | 2 432 M | 1 556 M (-36 %) |
| leer un DXF ASCII de 15 MB y 200 000 entidades | 2 054 M | 1 815 M (-12 %) |
| teselarlo en 2D (con los arcos ya finos: 2,47 M de puntos) | 925 M | 694 M (-25 %) |

Tiempos de `cargo bench` (mediana de 5; 4 nucleos compartidos con otros procesos, asi que orientativos):

| Que | Antes | Despues |
|---|---|---|
| condominium 3D, nivel 2 | 417,8 ms | 111,9 ms (un hilo: unos 270 ms) |
| conference_room 3D, nivel 2 | 253,4 ms | 61,0 ms (un hilo: unos 165 ms) |
| 2 000 cilindros 3DSOLID, nivel 2 (546 058 triangulos) | 955,6 ms | 209,4 ms |
| DXF sintetico de 14 MB, leer | 223,8 ms | 177,1 ms |
| DXF sintetico, teselar 2D | 80,7 ms (666 667 puntos) | 98,7 ms (2 466 677 puntos) |

- B-spline: tablas de 8 en vez de 33 y **derivadas exactas** (la normal y el Newton de la inversa, una evaluacion
  por paso en vez de cinco). Delaunay: solo se tocan las aristas que cambian. Hilos: cada entidad en uno.
- El teselado 2D da ahora 3,7 veces mas puntos en ese DXF (circulos y arcos pequenos con 32 lados en vez de 4) en
  un 22 % mas de tiempo: los arcos giran el punto anterior en vez de calcular un seno y un coseno cada vez.
- **Memoria**: el pico al sacar el modelo 3D del condominio es de 32 MB con un hilo y de unos 55 MB con cuatro (cada
  hilo tiene sus mallas a medio hacer a la vez); `Opciones3d::hilos = 1` lo deja como antes. Leer el DXF de 15 MB
  (200 000 entidades), 85 MB de pico, como antes: ahi no se toco nada.

### Robustez de lo nuevo

`cargo test` (27 + 6 + 15 pruebas y el programa en C contra la cabecera) y, con las 114 muestras de la carpeta
temporal: `robustez -- --ignored` (cada plano entero y 40 veces mutado, leer y teselar) y
`tres_d -- --ignored` (113 planos en 3D y sus 326 modelos ACIS mutados 12 veces cada uno en su sitio: 3 912 modelos
rotos por `malla_de_entidad`, `aristas_de_entidad` y `caja_de_entidad`) sin un panico ni un cuelgue. Clippy limpio
(con `jni`), y compilan el puente JNI y el Wasm (`wasm32-unknown-unknown`, 1,1 MB).

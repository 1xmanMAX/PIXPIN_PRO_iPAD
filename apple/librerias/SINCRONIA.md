# Las librerias de formatos, iguales en Windows y en Android

Las librerias de `librerias/` son de PinDesk y viven **iguales** en los dos repositorios
(`PIXPIN_PRO_WINDOWS` y `PIXPIN_PRO_ANDROID`), cada una en su propio espacio de Cargo. Este fichero dice de que
commit de cada lado sale la version de aqui y que tiene que copiar el otro lado para quedar igual.

## Unificacion del 10-nov-2026

| | Commit |
|---|---|
| Android (`PIXPIN_PRO_ANDROID`, `main`) | `1c70d3ec` (0.200.0). Las librerias, de `04550640` (lector-cad, lector-ifc, lector-rvt) y `f1584394` (lector-project; la reescritura es `fb4e43d2`..`f1584394`, y `a0143b94` recompila la `.so`) |
| Windows (`PIXPIN_PRO_WINDOWS`, `main`) | `b9e00496` (las librerias, como en `6b51a29e`), con las ramas `claude/lector-cad-unificado` (`ceaaa93d`) y `claude/lectores-bim` (`ae2f67aa`), que salen de `6b51a29e` |
| La unificada, en Windows | `4cd2356` (lector-cad, lector-ifc, lector-rvt), `6e43daa` (lector-project) y `7e9129a` (la capa nativa: lo de Android en `pindesk-cad` y `pindesk-bim`) |

### lector-cad

Comparacion a tres bandas: la base es `main` de Windows (`6b51a29e`: `$DIMASZ`, `\U+XXXX`, el 3D con `acis/`,
`tres_d/` y LC3D, MESH, los atributos de varias lineas de 2018); Android (`04550640`) copio con `git archive` la rama
de Windows `claude/lector-cad-unificado` (`ceaaa93d`), que sale de esa base y la amplia. **No hay nada de un lado que
falte en el otro**: Android es la rama byte a byte (mas su `PROCEDENCIA.md`) y Windows `main` no cambio la libreria
despues de `6b51a29e`. La unificada es `ceaaa93d`:

- de Windows (la base): todo lo de `main` hasta el 9-nov-2026;
- de la rama (lo que Android ya tenia): un solo 3D (`tres_d`, sin el modulo `solidos` ni `Forma::Acis`/`MallaSub`:
  las entidades 3D son `Forma::Desconocida` con `Entidad::tres_d`), ACIS 1.x y el SAB de ASM, la malla por entidad
  (`tres_d::malla_de_entidad`, `aristas_de_entidad`), pliegues a medias de los MESH, el teselado 2D con curvas
  redondas, polilineas anchas en inglete, trazos unidos y niveles de detalle que no vacian el plano, MPOLYGON con su
  relleno, el DXF ASCII mas ligero y la malla por entidad en la API en C.

Pruebas, clippy (`--all-features -D warnings`) y fmt de su espacio: pasan.

### lector-ifc

Igual: Android (`04550640`) es la rama `claude/lectores-bim` (`ae2f67aa`) de Windows, que sale de `main`
(`6b51a29e`: los nombres canonicos del esquema y las booleanas sin juntas en T). La unificada es `ae2f67aa`: mallas
cosidas (`geom/coser.rs`), `tipo_ifc()`, `en_el_mundo()` (da la vuelta a los espejos), `aristas()` por elemento, los
huecos de una vez, `IfcGridPlacement`, juntas cerradas tras restar los huecos y los tubos con 14 lados. Pruebas,
clippy y fmt: pasan.

### lector-rvt

Igual: la rama `claude/lectores-bim` (`ae2f67aa`) sobre la fase 2 de `main` (grafo de objetos, elementos, vistas,
materiales, geometria, IFC, las funciones publicas del IFC y `VERSIONES_SOPORTADAS`). La unificada anade la escena
directa (`Revit::escena` / `Revit::dibujar`, tambien por la API en C y JNI), los colores por cara, la geometria
cerrada y orientada, las superficies de revolucion y las aristas de cada elemento. `docs/formato-rvt.md` y
`docs/integracion.md` de la raiz de Windows son los `librerias/lector-rvt/docs/` de Android. Pruebas, clippy y fmt:
pasan.

### lector-project

Android lo **reescribio desde cero** (sala limpia, propietario; ver su `PROCEDENCIA.md` y `docs/formato-project/`,
que tambien esta aqui). La copia de Windows era la anterior, LGPL, derivada de MPXJ, y Windows no le habia cambiado
nada (solo la habia copiado, `3b2c0259`): **se quita entera** y la unificada es la de Android (`f1584394`), sin
mezclar nada de la vieja (la sala limpia lo pide). Lo unico de Windows: **`cargo fmt`** (el codigo de Android no
pasaba `cargo fmt --check` en su espacio; solo cambian saltos de linea y sangrias). Pruebas (sin `LP_MUESTRAS`),
clippy y fmt: pasan.

Windows la enlaza por ruta en `crates/pindesk-cronogramas` (ya no hay `lector_project.dll`; ver
`docs/lector-project.md`).

## Lo que tiene que copiar Android para quedar igual

Desde un clon de Windows (sin `target/`):

```sh
# lector-project: el mismo codigo, formateado con cargo fmt (6e43daa).
git -C <repo del PC> archive 6e43daa librerias/lector-project | tar -x -C <repo de Android>
```

y apuntarlo en su `PROCEDENCIA.md`. Despues, `cargo fmt --all --check` y `cargo test --workspace` en
`librerias/lector-project` y recompilar la `liblector_project.so` (`compilar-android.sh`): el codigo es el mismo, asi
que la app no cambia.

Eso es todo lo de las librerias: **lector-cad, lector-ifc y lector-rvt ya son iguales** en los dos (Android tiene
ademas sus `PROCEDENCIA.md` y `librerias/lector-rvt/docs/`, que se quedan; Windows tiene `docs/formato-rvt.md` y
`docs/integracion.md` en la raiz, con el mismo texto). `docs/formato-project/` tambien es igual.

### Hallazgos para Android (no son cambios de las librerias)

- **lector-project con un `.xer` sin tabla `CALENDAR`** (como `crates/pindesk-cronogramas/muestras/obra.xer`): la
  duracion de cada actividad sale 0 (se calcula con el calendario) y el codigo de la tarea es la ruta de la EDT
  (`LP.EST`), no su `task_code` de P6 (`A1000`). Windows sigue leyendo el `.xer` y el MSPDI con sus lectores propios
  primero y la libreria de reserva (ver `docs/lector-project.md`).
- **La capa nativa de Android** (`herramientas/pixpin-cad-android/src/pc/`) y la de Windows (`crates/pindesk-cad`,
  `crates/pindesk-bim`) ya llevan las mismas reglas (lo de `94d85484` esta en Windows desde `7e9129a`). Windows tiene ademas cosas que Android no: el 3D del plano entero con
  `tres_d::modelo` y los bloques cocidos (`convertir3d.rs`), las claves estables de los elementos y niveles (PX3D v4),
  el `calidad.rs` del visor del PC y los textos del plano para el asistente. Para traerlas, comparar a mano: su
  `traer-del-pc.sh` se niega con razon.

## Rendimiento de los lectores BIM (rama `opt-bim`, 10-nov-2026)

Una tanda de optimizaciones de `lector-ifc`, `lector-rvt` y `lector-project` y una libreria nueva,
**`librerias/geometria-comun`** (orejas, aristas, dispersion rapida, soldar vertices, paleta por clase y reales
STEP: lo que antes estaba copiado en los dos lectores BIM). Las dos la toman **por ruta**
(`../../../geometria-comun`), asi que van juntas: copiar una sin la otra no compila.

Salvo donde se dice, la salida es **la misma** (sumas de mallas, aristas, mallas en el mundo, modelo, escena e IFC
de Revit y proyectos con sus calendarios, en las muestras de prueba y en archivos sinteticos grandes). Lo que
cambia:

- **lector-ifc, huecos en 2D** (`geom/huecos.rs`): los huecos que son cajas y atraviesan un muro caja se restan sin
  booleanas. Mismo volumen (1e-9), area y caja (1e-6) que las booleanas; otros triangulos. Por eso la cache 3D del
  PC pasa a `lp3` (`apps/pindesk/src/modelo_bim.rs`); si Android guarda mallas de un IFC, que cambie tambien su
  clave.
- **lector-ifc, colores por cara**: los grupos de igual tamano salian en el orden de un `HashMap` (cambiaba de una
  corrida a otra); ahora, por color.
- **lector-rvt, paleta**: la de lector-ifc (anade IfcSite, IfcSystemFurnitureElement y los huecos; la escena de
  Revit no los da).
- **API nueva (sin quitar nada)**: `lector_ifc::Opciones::{aristas, en_el_mundo}`,
  `GeometriaElemento::tomar_aristas`, `Instancia::tomar_mundo` (las aristas y las mallas en el mundo, hechas en los
  hilos que triangulan; `pindesk-bim` las usa). `GeometriaElemento` e `Instancia` tienen ahora campos privados: ya
  no se pueden armar con un literal fuera de la libreria (nadie lo hacia).

### Lo que tiene que copiar Android

Desde un clon de Windows en la punta de `opt-bim` (sin `target/`):

```sh
git -C <repo del PC> archive opt-bim librerias/geometria-comun librerias/lector-ifc librerias/lector-rvt \
    librerias/lector-project | tar -x -C <repo de Android>
```

y apuntarlo en sus `PROCEDENCIA.md`. Despues, en cada uno de los cuatro espacios: `cargo fmt --all --check`,
`cargo clippy --all-targets --all-features -- -D warnings` y `cargo test --workspace`; y recompilar las `.so`
(`compilar-android.sh` de cada lector: `geometria-comun` entra sola por la ruta). La API en C y el JNI no cambian.
Para aprovechar las aristas en los hilos desde la capa nativa de Android, pedirlas con `Opciones::aristas` y
tomarlas con `tomar_aristas` (como `crates/pindesk-bim/src/ifc.rs`); sin eso, todo sigue como antes.

`lector-cad` va en la seccion siguiente (rama `opt-cad`).

## Rendimiento de lector-cad (rama `opt-cad`, 10-nov-2026)

En Windows, la rama `opt-cad` (desde `main`, `a22e8de`) cambia **lector-cad** para leer, teselar y guardar los
planos con menos tiempo y memoria (ver «Rendimiento» en `lector-cad/README.md` y los commits de la rama, uno por
cambio). Las otras tres librerias no cambian. **Android tiene que copiar `lector-cad` de esta rama** (el ultimo
commit de la rama que toca `librerias/lector-cad`):

```sh
git -C <repo del PC> archive <ultimo commit de opt-cad> librerias/lector-cad | tar -x -C <repo de Android>
```

y apuntarlo en su `PROCEDENCIA.md`; despues `cargo fmt --all --check`, `cargo clippy --all-targets --all-features
-- -D warnings` y `cargo test` en `librerias/lector-cad`, y recompilar `libpixpincad.so` (`compilar-android.sh`).

Lo que sale por la API en C y JNI **no cambia**: el JSON (`lc_to_json`, `lc_entity_json`, `LectorCadNativo.leer`,
con la caja de cada entidad y el nombre de su tipo de linea), el paquete del teselado (LCM1), el del 3D (LC3D) y las
estructuras de `include/lector_cad.h` son los mismos byte a byte. Lo de Kotlin no se toca.

Lo que **si cambia es la API de Rust**, y con ella la capa nativa de Android (`herramientas/pixpin-cad-android/src/pc/`,
la copia de `crates/pindesk-cad`): hay que hacerle lo mismo que a `pindesk-cad` en esta rama.

- `Forma`: Elipse, Spline, Insercion, Solido, Cara3d e Imagen son structs en caja (`Forma::Insercion(i)`,
  `i.bloque`...); Texto, TextoM, Sombreado, LiderM y Ventana van en `Box`.
- `Entidad::caja` ya no esta: `Bloque::cajas` / `Bloque::caja(i)`. `Opciones::default()` ya no calcula las cajas
  (`cajas: true` para pedirlas; la API en C y el JSON de JNI las piden).
- `RefTipoLinea::Nombre(u32)`: indice en `Dibujo::nombres_tipo_linea` (`Dibujo::nombre_tipo_linea`).
- `Forma::Polilinea::vertices` es `Vertices` (se recorre con `.iter()`, que da `Vertice`).
- `teselar::Trazo` no lleva sus puntos ni su estilo: `Teselado::puntos_de`, `estilo_de`, `recorrer`.
- `Opciones::hilos`: los objetos de un DWG se leen en hilos (0 = los de la maquina; en Wasm, uno).

## lector-rvt de Android 0.204-0.208 (12-nov-2026, rama `and-planos`)

Android copio las librerias del PC en `e91ff3a` (su commit `59c76449`) y despues cambio **solo lector-rvt**
(`77df758a`, `e8282dea`, `2b9ccabb`, `2ecb818e` y los docs de `d926e97d`; su `origin/main` en `c7f2f60e`, 0.208.0).
`geometria-comun`, `lector-ifc`, `lector-cad` y `lector-project` no cambiaron alli desde `59c76449`: son iguales
byte a byte (menos sus `PROCEDENCIA.md`).

Comparacion: lo de Android en `59c76449` y lo de Windows antes de esta rama eran iguales byte a byte en las cinco
librerias (Windows no las toco despues de `e91ff3a`), asi que el diff de Android `59c76449..d926e97d` de
`librerias/lector-rvt` entra entero y sin conflictos, y no se pierde nada de Windows. Lo que trae:

- **La misma malla en cada lectura** (`geometria/triangular.rs`): afinar y refinar las caras curvas ya no recorren un
  mapa de `std`.
- **La mitad de memoria** (`inflar.rs`, `lib.rs`, `grafo/cadena.rs`, `grafo/objeto.rs`, `modelo.rs`,
  `geometria/modelo.rs`): `Revit::inflar_documento` y `cadena::Frontera` (de cada particion, solo el documento del
  archivo, sin las familias cargadas), `inflar::quitar_colas_en` e `inflar_hasta`, `Valor::Bytes`, y `Valor` (24
  bytes) y `Objeto` (32) mas chicos. **Cambia la API** de quien arme o desarme un `Valor` u `Objeto`
  (`Cadena(Box<str>)`, `Lista(Box<[Valor]>)`, `Objeto::campos: Box<[Valor]>`); en Windows nadie fuera de la
  libreria lo hace. `Revit::dibujar` y `Revit::a_ifc` (lo que usa `pindesk-bim`) tambien leen solo el documento.
- **Cada elemento en su planta** (`modelo.rs`, `escena.rs`, `ifc/mod.rs`): el nivel por el plano de trabajo (las
  vigas no tenian) y `Modelo::planta_de`.
- `lrvt-dump registros` dice cuanto ocupa el documento 0 y los registros mas grandes.
- `README.md` con lo medido; el `docs/formato-rvt.md` de Android es el `docs/formato-rvt.md` de la raiz de Windows.

Como la malla de un Revit cambia (las plantas de las vigas, los triangulos de las caras curvas), la cache 3D del PC
pasa a `lp4` (`apps/pindesk/src/modelo_bim.rs`).

Despues de esto, **lector-rvt vuelve a ser igual en los dos** (menos el `PROCEDENCIA.md` de Android y los docs, que en
Windows van en la raiz). Android no tiene que copiar nada. Pruebas, clippy (`--all-targets --all-features -D
warnings`) y fmt de los cinco espacios: pasan.

## lector-rvt y geometria-comun de Android 0.209-0.216 (13-nov-2026, rama `a2-revit3d`)

Windows estaba en `8c53957` (lo de Android `c7f2f60e`, 0.208.0) y no toco las librerias despues. Comparado con
`git archive c7f2f60e librerias` de Android: las cinco librerias eran iguales byte a byte (menos los
`PROCEDENCIA.md` de Android, los `librerias/lector-rvt/docs/` que en Windows van en `docs/` de la raiz y el
`teselar.rs.orig` que Windows guarda en lector-cad). Asi que el diff de Android `c7f2f60e..5b3d5fe5` (0.216.0) de
`librerias/` entra entero, sin conflictos y sin perder nada de Windows. Solo cambiaron alli **lector-rvt** y
**geometria-comun** (`7c22aa68` y `4dabdc08`); lector-cad, lector-ifc y lector-project siguen iguales.

Lo que trae (commits de Android `9e35aa9f`, `bd22bfad`, `a5b694f3`, `84e9c038`, `9d16d584`, `cc0828d6`, `0a04620a`,
`305e6f86`, `7c22aa68`, `1ed9f643`, `4dabdc08`):

- **Cada particion en corriente** (`grafo/cadena.rs`, `grafo/documento.rs`, `inflar.rs`): el modelo pide la mitad
  de memoria.
- **Datos del proyecto, cajetin de cada hoja, revisiones y ejes** (`modelo.rs`, `parametros/mod.rs`,
  `vistas/mod.rs`), tambien los ejes en arco.
- **Dibujos 2D, anotaciones y tablas** (`dibujos.rs`, `anotaciones.rs`, `tablas.rs`, `geometria/mod.rs`,
  `elementos/mod.rs`): las curvas y textos de cada grafico, lo que una familia dibuja solo en planta, `GPolyMesh`
  (topografia clasica y siluetas RPC), notas, cotas, etiquetas y rotulos, tablas de planificacion, lo que cada vista
  esconde, la escala y el rotulo de cada ventana y la marca de las puertas. `Recorte` y `Ventana` tienen campos
  nuevos (**cambia la API**).
- **3D mas fiel** (`escena.rs`, `ifc/mod.rs`, `geometria/`): sin masas conceptuales, sin copias de grupos sin
  colocar ni caras calcadas, losas sin cunas, caras enteras y la rampa curva cerrada; `geometria-comun/orejas.rs`
  triangula mejor los contornos con huecos (la malla cambia tambien en lector-ifc).
- `lrvt-dump nodos2d` y `registros`; `docs/formato-rvt.md` (en la raiz) con lo medido.

Lo de Windows: **`cargo fmt`** (el codigo de Android no pasaba `cargo fmt --check` en su espacio) y tres arreglos de
clippy 1.97 (`collapsible_match` en `dibujos.rs`, `too_many_arguments` en `documento::leer_en_corriente` y dos
alias de tipo, `modelo::Enlace` y `explorar::PorClase`). Pruebas, clippy (`--all-targets --all-features -D
warnings`) y fmt de geometria-comun, lector-rvt y lector-ifc: pasan.

Como cambian las mallas de Revit y de IFC, la cache 3D del PC pasa a `lp5` (`apps/pindesk/src/modelo_bim.rs`).

### Lo que tiene que copiar Android

Solo el formato y los arreglos de clippy de lector-rvt (el codigo hace lo mismo):

```sh
git -C <repo del PC> archive <este commit> librerias/lector-rvt | tar -x -C <repo de Android>
```

y apuntarlo en su `PROCEDENCIA.md`.

## lector-cad de Android 0.236 (18-nov-2026, rama `a7-civil`)

Windows estaba en `029dc6e` (lo de Android `5b3d5fe5`, 0.216.0) y no toco las librerias despues. Comparado con
`git archive 5b3d5fe5 librerias` de Android: las cinco librerias eran iguales byte a byte (menos los `PROCEDENCIA.md`
de Android, sus `librerias/lector-rvt/docs/` y el `teselar.rs.orig` que Windows guarda en lector-cad). Desde entonces
Android (`origin/main` en `d37af930`) solo cambio **lector-cad**, en `6096a435`; `geometria-comun`, `lector-ifc`,
`lector-rvt` y `lector-project` siguen iguales. El diff entra entero y sin conflictos:

- **Civil 3D y la georreferencia** (`dwg/civil.rs`, `dwg/objetos.rs`, `dwg/mod.rs`, `modelo.rs`): el sistema de
  coordenadas del `GEODATA` (el XML de CS-MAP: codigo, descripcion y datum) en `Dibujo::geo` y los puntos COGO del
  `AECC_POINT_NODE` (numero, este, norte, cota) en `Dibujo::puntos_cogo`, con pruebas sobre un nodo sintetico que no
  inventa puntos de lo roto. **Cambia la API**: `Dibujo` tiene dos campos mas (quien lo arme con un literal tiene que
  ponerlos; en Windows nadie fuera de la libreria lo hace).
- `diagnostico_objetos_dwg` (oculta, para investigar): la seccion de objetos y su mapa.

Lo de Windows: **`cargo fmt`** (el codigo de Android no pasaba `cargo fmt --check` en su espacio) y tres arreglos de
clippy 1.97 (el alias `dwg::SeccionObjetos` por `type_complexity`, `indexing_slicing` permitido en las pruebas de
`civil.rs` como en las demas y los bits de una cabecera de prueba agrupados de cuatro en cuatro, el mismo numero).
Pruebas, clippy (`--all-targets --all-features -D warnings`) y fmt de lector-cad: pasan.

Como los puntos COGO ahora se dibujan, el plano leido cambia: la cache de planos del PC pasa a `l5`
(`apps/pindesk/src/plano_cad.rs`), y al lado de cada plano leido va `<plano>.pxcad.civil.json`, con el mismo formato
que el de Android (`civil_json` de `herramientas/pixpin-cad-android`; en Windows, `pindesk_cad::civil`).

### Lo que tiene que copiar Android

Solo el formato y los arreglos de clippy (el codigo hace lo mismo):

```sh
git -C <repo del PC> archive <este commit> librerias/lector-cad | tar -x -C <repo de Android>
```

y apuntarlo en su `PROCEDENCIA.md`.

## lector-ecw y lector-cad de Android 0.237 (19-nov-2026, rama `a8-ecw`)

Windows estaba en `3f8324e` (lo de Android `d37af930`, 0.236) y no toco las librerias despues. Android (`origin/main`
en `7d4f1c34`, 0.237.0) trae una libreria nueva y cambia lector-cad; `geometria-comun`, `lector-ifc`, `lector-rvt` y
`lector-project` siguen iguales.

- **`lector-ecw`, nueva** (`c6938036`): el lector propio de ECW v1 y v2 (cabecera, piramide, georreferencia y
  cualquier ventana a RGBA leyendo solo los bloques necesarios). Sin dependencias en el nucleo (la feature `jni` es
  solo el puente de Android). Propietaria (`LicenseRef-PinDesk-Propietaria`, como las demas), escrita en sala limpia
  a partir de una especificacion: ver su `PROCEDENCIA.md`, que viene con ella (no hay codigo de terceros; las pruebas
  usan solo sinteticos). Copiada con `git archive 7d4f1c34 librerias/lector-ecw`.
- **lector-cad** (`9039dcba`, las presentaciones): `Ventana::recorte` y `Ventana::capas_congeladas` (DXF 340 y 341, y
  lo mismo del DWG) y `Presentacion::papel` con el `struct Papel` nuevo (lo de `AcDbPlotSettings`). Solo se lee mas;
  **cambia la API** para quien arme una `Ventana` o una `Presentacion` con un literal (en Windows nadie fuera de la
  libreria). El diff entra entero y sin conflictos sobre lo formateado de Windows.

Lo de Windows: **`cargo fmt`** en lector-ecw (no pasaba `cargo fmt --check`; lector-cad si) y seis arreglos de clippy
1.97 en lector-ecw: `question_mark` en `cabecera.rs` (`SUTM`), `unnecessary_lazy_evaluations` en `jni.rs`,
`too_many_arguments` permitido en `ondicula::sintetizar` y `Ecw::leer_por_teselas`, y en las pruebas `sort_by_key`,
`repeat_n`, un alias de tipo (`Forma` en `sinteticos.rs`) y `needless_range_loop` permitido en un bucle. El codigo
hace lo mismo. Pruebas, clippy (`--all-targets --all-features -D warnings`) y fmt de lector-ecw y lector-cad: pasan.

Windows enlaza lector-ecw por ruta en `crates/pindesk-cad` (las ortofotos ECW del plano, `ortofoto.rs`), sin la
feature `jni`. Las presentaciones en Windows: `crates/pindesk-cad/src/presentaciones.rs` y `recorte.rs` (lo de
`herramientas/pixpin-cad-android/src/` de Android, sobre el `convertir.rs` de Windows).

### Lo que tiene que copiar Android

Solo el formato y los arreglos de clippy de lector-ecw (el codigo hace lo mismo); lector-cad ya es igual:

```sh
git -C <repo del PC> archive <este commit> librerias/lector-ecw | tar -x -C <repo de Android>
```

y apuntarlo en su `PROCEDENCIA.md`; despues `cargo test` en `librerias/lector-ecw` (la `.so` no cambia de comportamiento).

## lector-cad de Android 0.239 y lector-estructural de Android 0.240 (20-nov-2026, rama `a10-estructural`)

Windows estaba en `5e15b0c` (lo de Android 0.238) y no toco las librerias despues de `a8-ecw`. Android (`origin/main`
en `2a2c1dc6`, 0.240.0) cambia lector-cad y trae una libreria nueva; `geometria-comun`, `lector-ifc`, `lector-rvt`,
`lector-project` y `lector-ecw` siguen iguales.

- **lector-cad** (`3dc15323`, ver `docs/presentaciones-desfase-para-el-pc.md` de Android): `dwg/bits.rs`, `Bits::tu`
  (las cadenas UTF-16 de un DWG 2007+) cambia los `\U+XXXX` por su caracter con `texto::escapes_unicode_owned`, como
  ya hacian `Bits::t8` y el DXF (las etiquetas de area de Civil 3D salian «12.34 m\U+00b2»), con su prueba
  (`la_cadena_utf16_cambia_los_escapes_unicode`). El diff entra entero y sin conflictos (`git apply`). Windows no
  guarda el `PROCEDENCIA.md` de lector-cad (se queda en Android, ver arriba): lo de Android lo apunta alli y aqui va
  esta seccion. Pruebas de `dwg::bits`: pasan.

- **`lector-estructural`, nueva** (`a0bb4aac`, juntada en `46edf420`): el lector propio de los modelos de calculo de
  estructuras en texto —SAP2000 (`.s2k`, `.$2k`), ETABS (`.e2k`, `.$et`), SAFE (`.f2k`), CSiBridge (`.b2k`, `.$br`),
  STAAD.Pro (`.std`), OpenSees (`.tcl`) y Robot (`.str`)— y de la cabecera de los binarios de CSI (`.sdb`, `.edb`,
  `.fdb`, `.bdb`: programa, version y miniatura). Sin dependencias ni `unsafe`; propietaria
  (`LicenseRef-PinDesk-Propietaria`), escrita en sala limpia mirando archivos de ejemplo como datos: ver su
  `PROCEDENCIA.md`, que viene con ella (las pruebas usan solo modelos sinteticos). Copiada con
  `git archive 2a2c1dc6 librerias/lector-estructural`, con sus pruebas (`tests/`) y sus ejemplos.

Lo de Windows en lector-estructural: **`cargo fmt`** (no pasaba `cargo fmt --check`; solo cambian saltos de linea y
sangrias), su `.gitignore` (`target/`, como lector-ecw) y, en `src/lib.rs`, un `#![allow(...)]` con los cinco avisos
de clippy 1.97 que el codigo de Android no atiende (`result_large_err` en `leer_bytes` y `leer_archivo`,
`type_complexity` y `needless_range_loop` en `opensees.rs`, `let_and_return` en `secciones.rs` y
`tabs_in_doc_comments` en el ejemplo de `.str` de `robot.rs`, donde el tabulador es a proposito). El codigo hace lo
mismo. Pruebas (33), clippy (`--all-targets --all-features -D warnings`) y fmt de su espacio: pasan.

Windows la enlaza por ruta en `crates/pindesk-bim` (`estructural.rs`, lo de `herramientas/pixpin-cad-android/src/
estructural.rs` de Android: el modelo al visor 3D con sus datos y tablas al lado, como un Revit). Sus pruebas van en el
trabajo `nucleo-portable` de `.github/workflows/ci.yml`, en un paso suyo (`cargo test --manifest-path
librerias/lector-estructural/Cargo.toml`): no es del espacio de trabajo y la lista `PORTABLES` (`-p`) no la encuentra. La cache 3D de un modelo
de calculo es `le1` (`apps/pindesk/src/modelo_bim.rs`).

### Lo que tiene que copiar Android

Solo el formato y el `#![allow(...)]` de clippy de lector-estructural (el codigo hace lo mismo); lector-cad ya es igual:

```sh
git -C <repo del PC> archive <este commit> librerias/lector-estructural | tar -x -C <repo de Android>
```

y apuntarlo en su `PROCEDENCIA.md`; despues `cargo test` en `librerias/lector-estructural` (la `.so` no cambia de
comportamiento).

Lo que no es de la libreria pero va con ella: la lamina de las presentaciones en sus limites
(`crates/pindesk-cad/src/presentaciones.rs`, `lamina`, lo de `herramientas/pixpin-cad-android/src/presentaciones.rs` de
Android con sus tres pruebas), y como el plano leido cambia, la cache de planos del PC pasa a `l7`
(`apps/pindesk/src/plano_cad.rs`; en Android, `REVISION_DE_LETRAS` = 9).

## eco-de-voz de Android 0.244 (23-nov-2026, rama `and-voz`)

Windows estaba en lo de Android 0.242 y no tenia esta libreria. Android (`origin/main` en `a13dd6b6`, 0.246.0) la
trae nueva; las demas (`geometria-comun`, `lector-cad`, `lector-ifc`, `lector-rvt`, `lector-project`, `lector-ecw`,
`lector-estructural`) no cambiaron alli desde la ultima seccion.

- **`eco-de-voz`, nueva** (`db31d843`, con los cambios de `63e74e77` y `03bf378a`, el ultimo que la toca): el
  cancelador de eco acustico propio, con la voz del agente como referencia (filtro adaptativo por bloques en
  frecuencia con 16 particiones y dos filtros, el retardo medido por las huellas por bandas y que la habla doble ya no
  mueve, el supresor del eco residual con la fuga casilla a casilla, ruido por minimos y Wiener, AGC y la voz cercana
  de cada trozo para decidir la interrupcion). Sin dependencias en el nucleo (la feature `jni` es solo el puente de
  Android). Propietaria, escrita desde la teoria publicada: ver su `PROCEDENCIA.md`, que viene con ella (las pruebas
  usan solo senales sinteticas). Copiada con `git archive 03bf378a librerias/eco-de-voz`: **igual byte a byte** que la
  de Android.

Lo de Windows: **solo un `rustfmt.toml`** (`disable_all_formatting = true`), para que el codigo quede igual que el de
Android. El de Android no pasa `cargo fmt --check`, y `cargo fmt --all` del espacio de Windows formatea tambien las
dependencias por ruta (las demas librerias se formatearon al copiarlas; esta no, para no apartarse de Android). El dia
que Android la formatee, se quita el `rustfmt.toml` y se copia de nuevo. Clippy (`--all-targets -D warnings`, sin la
feature `jni`) y las pruebas (`cargo test --release`: 15) de su espacio: pasan en Linux.

Windows la enlaza por ruta en `crates/pindesk-voz` (`llamada::eco::EcoEnElMicro`, el cancelador del oido de la llamada
y de la pildora del agente, con el NLMS de antes de reserva). Sus pruebas van en el trabajo `nucleo-portable` de
`.github/workflows/ci.yml`, en un paso suyo, como lector-estructural. La API que usa es la de `docs/eco-y-voz.md` de
Android (`Cancelador::nuevo`, `procesar`, `estadisticas`); la referencia es el PCM de cada frase de la voz, reanclado a
la posicion del reproductor (`ReferenciaDeLaVoz::reanclar_por_posicion`).

### Lo que tiene que copiar Android

Nada: es la suya. Si se quiere, el `rustfmt.toml` (no cambia nada del codigo).

## lector-pdf de Android 0.261 (29-nov-2026, rama `lector-pdf`)

Windows no tenia esta libreria. Android (`origin/main` en `544b7b97`) la trae nueva; las demas (`geometria-comun`,
`lector-cad`, `lector-ifc`, `lector-rvt`, `lector-project`, `lector-ecw`, `lector-estructural`, `eco-de-voz`) no
cambiaron alli desde la ultima seccion.

- **`lector-pdf`, nueva** (`f5ab4412`, el unico commit que la toca; `b305277b` solo anade las `.so` de Android): el
  lector de PDF propio, escrito desde ISO 32000 (apertura perezosa con el archivo leido o proyectado, xref clasica,
  flujos de xref, hibridos, `/Prev` y reconstruccion, object streams, cache LRU con tope, filtros con predictores,
  cifrado estandar R2–R6, arbol de paginas, etiquetas, indice, destinos con nombre, enlaces, anotaciones y metadatos;
  texto con cajas por palabra y renglon en orden de lectura; busqueda sin mayusculas ni tildes con extraccion en
  paralelo e indice comprimido en disco por documento). La feature `jni` (por defecto) es solo el puente de Android.
  Propietaria, en sala limpia: ver su `PROCEDENCIA.md`, que viene con ella (las pruebas usan solo PDFs inventados).
  Copiada con `git archive f5ab4412 librerias/lector-pdf`: **igual byte a byte** que la de Android, con su
  `.cargo/config.toml` y `compilar.sh` (los del NDK; en Windows no estorban).

Lo de Windows: **solo un `rustfmt.toml`** (`disable_all_formatting = true`), como eco-de-voz: el codigo de Android no
pasa `cargo fmt --check` y `cargo fmt --all` del espacio de Windows formatearia tambien esta dependencia por ruta.
Su `Cargo.lock` resuelve contra crates.io sin nada propio (todo ya estaba en el arbol de Windows menos `memmap2`).
`cargo check --target x86_64-pc-windows-msvc --all-targets` pasa; `cargo clippy -D warnings` da siete avisos de
clippy 1.97 que **no** se arreglan aqui para no apartarse de Android (no son de Windows): `map_flatten` en
`texto/interprete.rs:96` y `texto/fuentes.rs:283`, `single_match` en `texto/fuentes.rs:318` y `:367`,
`redundant_closure` en `texto/codificaciones.rs:83`, `sort_by_key` en `buscar.rs:448` y `useless_vec` en
`tests/lector.rs:167`. El clippy del espacio de Windows no la mira (no es un miembro). Pruebas (`cargo test
--release`): pasan en Linux.

Windows la enlaza por ruta, sin la feature `jni`, en **`crates/pindesk-pdf-rapido`** (nuevo, portable: lo de
`pdf/nativo/PdfRapido.kt` de Android, con sus pruebas de `PdfRapidoTest`), que `crates/pindesk-pdf` envuelve en
`rapido.rs` con la regla de Windows para proyectar (solo en un disco del equipo) y la copia en claro de un PDF con
contrasena. Como en Windows un fichero proyectado no se deja sustituir, los proyectados se sueltan tras 20 s sin usarse
y `rapido::soltar` antes de escribir encima. Se usa para las medidas de las hojas (`vistazo::medidas_de_fichero`), los
marcadores del indice del lector (`lector_pdf/adelanto.rs`) y, en el asistente y el agente, la busqueda con el indice
en `<datos>\cache\pdf-indices` (`documentos_acciones::buscar_rapido`), el texto de unas hojas (`estructura`,
`localizar`, `leer_documento` de un PDF) y el texto para el indice de documentos; si no entiende un archivo, lo de
siempre. Sus pruebas van en el trabajo `nucleo-portable` de `.github/workflows/ci.yml`, en un paso suyo
(`cargo test --release`), como eco-de-voz.

### Lo que tiene que copiar Android

Nada: es la suya. Si se quiere, el `rustfmt.toml` (no cambia nada del codigo) y, el dia que se arreglen los siete
avisos de clippy de arriba, copiarlo aqui otra vez.

## lector-pdf de Android 0.262 (29-nov-2026, rama `pdf-fase2`)

Android (`origin/main` en `c7cdccc8`) amplio mucho `lector-pdf` despues de `f5ab4412`; las demas librerias no
cambiaron alli. Copiada otra vez con `git archive c7cdccc8 librerias/lector-pdf`: **igual byte a byte** que la de
Android (`diff -r` sin mas diferencia que el `rustfmt.toml` de Windows, que se conserva). Lo que trae:

- `6267471c`: un `/Encrypt` que no es un diccionario no se da por abierto con la contrasena vacia (`709dd220` solo
  recompila las `.so`).
- **El motor de dibujo propio** (`src/dibujo`): vectorial, por teselas, nitido a cualquier aumento (`6fa39a75`,
  `078557b4`); interprete CFF Type 2 propio y JPEG con `jpeg-decoder` (`8d3990e1`); grupos no aislados y de borrado y
  gestion de color ICC propia (`8e43efbe`); anotaciones y campos sin apariencia y `/W2` `/DW2` (`488be87e`); lineas
  finas sin la tuberia de tiny-skia y topes duros por pagina (`e4e02b9f`); una imagen reducida que se amplia se
  decodifica entera de una vez (`6dda754b`).
- **Decodificadores propios** (`src/codecs`): CCITT G3/G4 y JBIG2 con su MQ (`09db3d58`), JPEG 2000 parte 1, imagenes
  a la resolucion necesaria y topes contra archivos malos (`80ec74c1`); los `hayro-*` solo con la opcion `hayro`
  (prueba diferencial), que Windows no usa.
- **La capa de OCR de los escaneados** (`src/ocr.rs`, `17fd5876`): `<huella>.pxocr` por documento, que el texto, el
  indice y la busqueda usan en las hojas sin texto propio.
- `899b9c13` «listo para el PC»: `docs/integracion.md` (como la trae el PC) y `examples/pc.rs`, la regresion con
  corpus generado (`herramientas/regresion.sh`) y JBIG2 a prueba de archivos malos.

**Lo que `docs/integracion.md` prepara para el PC, y como se hizo aqui:** depender por ruta **sin** `jni`
(`default-features = false, features = ["paralelo"]`, ya era asi en `crates/pindesk-pdf-rapido`) y sin `hayro`; el
`compilar.sh` del NDK se queda en la copia para que siga siendo byte a byte (en Windows no estorba). La nota de
procedencia de este lado va aqui y no en su `PROCEDENCIA.md`, para no apartarlo del de Android. Dependencias nuevas
(todas MIT/Apache o BSD-3): `tiny-skia` 0.12, `ttf-parser` 0.25 y `jpeg-decoder` 0.3, Rust puro.

Comprobado: `cargo check --locked --lib --no-default-features --features paralelo --target x86_64-pc-windows-msvc`
pasa; `cargo test --release` (`-j 1`, un hilo de pruebas) pasa en Linux (77 pruebas). En el espacio de Windows,
`[profile.dev.package.*]` sube a `opt-level = 3` la libreria, `tiny-skia` y `ttf-parser` (`jpeg-decoder` ya
estaba): sin optimizar, pintar una hoja tarda segundos en las pruebas.

Windows lo usa en `crates/pindesk-pdf-rapido` (`dibujo.rs`, `ocr.rs`, `abre_sin_clave`) y, por el, en
`pindesk_pdf::Documento::renderizar` / `renderizar_trozo` (el motor propio primero; `Windows.Data.Pdf` como «PDF:
dibujo ligero» y como red); ver el commit de la app.

### Lo que tiene que copiar Android

Nada de la libreria: es la suya, sin tocar. Si se quiere, apuntar en su `PROCEDENCIA.md` que el PC la tiene igual
desde `c7cdccc8` (29-nov-2026), como pide `docs/integracion.md`.
## Todas iguales con Android `c7cdccc8` (29-nov-2026, rama `librerias-sync`)

Windows estaba en `0b798d5a` (lo de Android 0.261). Android (`origin/main` en `c7cdccc8`) habia copiado ya lo que
pedian las secciones de arriba (`dfb537f3`: lector-cad, lector-rvt, lector-ecw, lector-estructural y eco-de-voz
«iguales que las del PC», con sus `PROCEDENCIA.md`), fijado el NDK en r29 (`86899d71`) y ampliado lector-estructural
(`00c1e6cf`, `12f2fef1`). Comparadas carpeta a carpeta (`diff -r`, sin `target/` ni `.so`), con los `git log` de
cada lado, **lo nuevo era siempre de Android**; Windows no tenia nada que le faltase a Android. Se trae todo y las
ocho (salvo `lector-pdf`, que va en su rama) quedan **iguales byte a byte**, menos lo que es de un solo lado (abajo).

- **lector-estructural** (`git archive c7cdccc8 librerias/lector-estructural`; el ultimo commit que la toca es
  `12f2fef1`): la vista rapida de los binarios de CSI de 2013 en adelante (`.sdb`, `.edb`, `.fdb`, `.bdb` y sus
  copias `.sbk`, `.ebk`, `.fbk`, `.bbk`: nudos, barras, areas, pisos, apoyos, unidades y nombres de lo definido) con
  su DEFLATE/gzip propio por trozos (`src/inflar.rs`) y el almacenamiento compuesto de Microsoft (`src/cfb.rs`); la
  ficha de los que no se dibujan (Robot `.rtd`, CYPECAD `.c3e`/`.cyp`, Tekla `.db1`, CSI antiguos, ZIP, SQLite,
  Access, RAR/7z); el `.$sf` de SAFE, las tablas de SAFE 2016, los diafragmas del `.e2k` y el reconocimiento por
  dentro (`es_inconfundible`); la copia de texto de al lado (`copia_de_texto`, que `leer_archivo` lee en lugar del
  binario si no es mas antigua); las tablas de geometria sin cortar en 50 000 filas, y el ejemplo `banco`. Pasa ya
  `cargo fmt --check` y trae el `#![allow(...)]` de Windows: no hace falta tocarle nada.
- **`compilar-android.sh`** de lector-cad, lector-ifc, lector-project y lector-rvt: el NDK r29 (`86899d71`), como
  Android. En Windows no se usan.
- **`PROCEDENCIA.md`** de eco-de-voz, lector-ecw, lector-project y lector-estructural: los de Android (lo que
  apunto al copiar de vuelta). Windows sigue sin guardar los de lector-cad, lector-ifc, lector-rvt y
  geometria-comun, ni `librerias/lector-rvt/docs/` (sus textos estan en `docs/formato-rvt.md` y
  `docs/integracion.md` de la raiz), como dicen las secciones de arriba.
- **Fuera de Windows**: `lector-cad/crates/lector-cad/src/teselar.rs.orig`, un resto de un parche que entro sin
  querer en `b2a90a3b` (Android nunca lo tuvo; ningun codigo lo usaba).

Lo que es solo de un lado, y se queda: en Android, los `PROCEDENCIA.md` de lector-cad, lector-ifc, lector-rvt y
geometria-comun y `lector-rvt/docs/`. Nada es solo de Windows (el `rustfmt.toml` de eco-de-voz y los `.gitignore`
ya estan en los dos).

Pruebas (`cargo test --release`, en Linux) de las ocho y `cargo check --target x86_64-pc-windows-msvc --all-targets`
de cada una: pasan. Clippy (`--all-targets --all-features -D warnings`) de lector-estructural: pasa.

Lo que no es de la libreria pero va con ella, en Windows: `crates/pindesk-bim/src/estructural.rs` (lo de
`herramientas/pixpin-cad-android/src/estructural.rs` de Android: la ficha `PXBIN1` con el mismo formato y los
archivos sin extension que lo diga), el visor 3D, que intenta dibujar todos los binarios y de los que no se dibujan
ensena su ficha traducida (`apps/pindesk/src/modelo_bim.rs`), y la cache 3D de un modelo de calculo, que pasa a
`le2`.

### Lo que tiene que copiar Android

Nada de las librerias: ya son las suyas.

## lector-estructural igual que Android `aab19c9c` (29-nov-2026, rama `etabs-planos`)

Windows estaba en la de Android `c7cdccc8` (seccion de arriba; comparada con `diff -r`: igual byte a byte). Android
la amplio en `fd27b67e` (0.264; `693d61f8` solo recompila sus `.so`) y es el ultimo commit que la toca hasta
`aab19c9c`. Se trae entera con `git archive aab19c9c librerias/lector-estructural` y queda **igual byte a byte**
(`diff -r` sin diferencias; su `PROCEDENCIA.md` incluido):

- `src/etabs_binario.rs`: de un `.edb`, el tipo de cada material, la forma y las medidas de cada seccion (I, canal,
  T, angulo, cajon, tubo, rectangular, circulo…) con su material, el espesor, material y tipo de cada propiedad de
  area; de cada barra su seccion, giro, punto de insercion, orientacion, etiqueta y piso; de cada area su propiedad,
  etiqueta y piso; los apoyos, las cargas sobre nudos y areas con su patron y unidades, y los ejes.
- `src/planos.rs`: la planta de cada piso y el alzado de cada eje, dibujados (secciones rellenas, vigas con su
  ancho, losas, muros, arriostres, apoyos, ejes con su circulo, cotas, nombre y cota del piso), con sus capas y su
  color y grosor (`CAPAS`); el ejemplo `planos` los deja en SVG.
- Pruebas nuevas: `tests/etabs_completo.rs` (un edificio de ETABS inventado) y `tests/modelo_real.rs` (opcional,
  con `LECTOR_ESTRUCTURAL_MODELO`).

Pruebas (`cargo test --release`, `-j 1`, un hilo, en Linux), `cargo fmt --check` y
`cargo check --target x86_64-pc-windows-msvc --all-targets`: pasan.

Lo que no es de la libreria pero va con ella, en Windows: `crates/pindesk-bim/src/estructural.rs` escribe esas
vistas en `vistas.jsonl` como Android (`vistas_jsonl`, con `solo_anotado` y los `estilos` de cada capa);
`al_lado` las lee (`Resumen::solo_anotado`, `Vista::solo_anotado`, `Indice::estilos`, `Indice::planta_dibujada`);
`dibujo_vista` no corta el 3D para ellas y usa sus estilos; «Plantas por nivel» de un piso abre su planta dibujada
(`apps/pindesk/src/revit_del_modelo.rs`, `REVISION_DE_VISTAS` 3); la cache 3D de un modelo de calculo pasa a `le3`
(`apps/pindesk/src/modelo_bim.rs`); y la lista de categorias del visor 3D lleva el color de cada una
(`crates/pindesk-cad/src/ventana3d/arbol.rs`).

### Lo que tiene que copiar Android

Nada de la libreria: es la suya, sin tocar.

## lector-pdf de Android `6adb748e` (5-dic-2026, rama `and-teselas`)

Windows estaba en la de Android `c7cdccc8` (seccion «lector-pdf de Android 0.262»; comparada con `diff -r`: igual
byte a byte, salvo el `rustfmt.toml` de Windows). Android la amplio en cuatro commits hasta `6adb748e`
(`5f7ec774` y `6adb748e` solo recompilan sus `.so`). Copiada otra vez con
`git archive 6adb748e librerias/lector-pdf`: **igual byte a byte** que la de Android (`diff -r` sin mas diferencia
que el `rustfmt.toml` de Windows, que se conserva). Lo que trae:

- `bbbecf36` **teselas** (`src/dibujo/teselas.rs`, `docs/teselas.md`): la piramide de aumentos 2^(n/2) con una
  rejilla exacta de 256 px, `nivel_para`, `cubren` del centro hacia fuera y `pintar_lote` en rayon; el texto quieto
  entre la hoja y las teselas (glifos supermuestreados con acarreo, letras finas en la hoja entera: ≤ 0,43 px a 8×);
  el indice espacial por pagina y la cache de glifos generacional; el JNI de teselas y la **interfaz C** (opcion `c`,
  `src/capi.rs`, `include/pixpinpdf.h`) para cargarla como DLL.
- `94caf066` **«Tomar»** (`src/dibujo/tomar.rs`, `docs/tomar.md`): elegir formulas, graficas, texto e imagenes de la
  lista de dibujo (por punto, rectangulo o lazo, agrupado por niveles) y sacarlos a SVG, PDF de una hoja, PNG, la
  imagen original o texto; JNI (`jni_tomar.rs`) y C (`pxpdf_tomar_*`). Sin dependencias nuevas.
- `78510fc5` (con su fusion `7c882943`) el **prototipo de dibujo por GPU** (`src/gpu`, `docs/gpu.md`,
  `tests/gpu.rs`, `examples/gpu.rs`): solo con las opciones `gpu` (vello_hybrid + wgpu) y `vello-cpu`, que **no**
  estan entre las de fabrica (`paralelo` y `jni`); y mejoras de CPU del pintor para la gama baja.

**Windows no trae nada de la GPU**: `crates/pindesk-pdf-rapido` sigue con `default-features = false, features =
["paralelo"]`, asi que vello, wgpu y peniko no se compilan ni entran en el `Cargo.lock` del espacio de Windows
(`cargo metadata --locked` pasa sin tocarlo: el candado no cambia). El `Cargo.lock` propio de la libreria es el de
Android tal cual (las trae para su espacio). Ni la interfaz C (Windows la usa como crate de Rust, sin DLL) ni Tomar se
usan aun en la app de este lado; Tomar lo porta otra rama.

Comprobado: `cargo test --release` (`-j 1`, un hilo de pruebas) de la libreria pasa en Linux (99 pruebas: 34 de la
libreria, 15 de tomar, 5 de teselas; las de la GPU no corren sin su opcion); `cargo check --locked --lib
--no-default-features --features paralelo --target x86_64-pc-windows-msvc` pasa. El banco (`cargo run --release
--example teselas -- 3`, un equipo de 4 nucleos compartido): el plano A1 a 8× en caliente, 38,5 ms con un hilo y
11,1 con cuatro (docs/teselas.md: 34); el A4 de texto a 4×, 10,7 y 3,4 ms.

Lo que no es de la libreria pero va con ella, en Windows: `pindesk_pdf_rapido::teselas` (la logica de
`pdf/TeselasDelPdf.kt` de Android, portable y probada en Linux: niveles con histeresis, plan con anillo y niveles
vecinos, lo que se dibuja sin lo tapado, la cache LRU con tope segun la memoria, la cola que cancela y los hilos que
pintan) y, en el lector, la hoja base mas las teselas en coma flotante (`apps/pindesk/src/lector_pdf/teselas.rs`).

### Lo que tiene que copiar Android

Nada de la libreria: es la suya, sin tocar.

## lector-pdf de Android `31e19138` (6-dic-2026, rama `and-pdf275`)

Windows estaba en la de Android `6adb748e` (seccion de arriba; comparada con `diff -r`: igual byte a byte, salvo el
`rustfmt.toml` de Windows). Android la cambio en siete commits hasta `31e19138` (`0d292171` y `88638f13` solo
recompilan sus `.so`; `d8ac3393` es la fusion de los dos trabajos, que solo junta `PROCEDENCIA.md`). Copiada otra vez
con `git archive 31e19138 librerias/lector-pdf`: **igual byte a byte** que la de Android (`diff -r` sin mas diferencia
que el `rustfmt.toml` de Windows, que se conserva). Lo que trae:

- **Rendimiento de abrir, cargar y mover** (`f1ab52eb`..`03c793cb`, `4f032e31`; `docs/rendimiento.md`): el banco
  `examples/rendimiento.rs` con sus PDFs inventados (`herramientas/generar-banco-rendimiento.py`); los glifos con
  **cobertura exacta por areas** (`src/dibujo/cobertura.rs`, sin supermuestreo: el texto aun mas quieto entre la hoja
  y las teselas, 0,18 px a 8×) tras pasar por las mascaras maestras; la cache de glifos guarda **solo la cobertura**
  (1 byte por pixel, el color al componer); la **lista de dibujo compacta** (el trazo compartido, la matriz del
  sombreado en una caja: `Pintura::Sombreado(_, Box<M>, _)`, sin holgura); **mapear desde 256 KB** (antes, leer entero
  hasta 8 MB) **salvo en Windows**, donde `documento::LEER_ENTERO` sigue en 8 MB con `#[cfg(windows)]`; y las imagenes
  sin girar pintadas en enteros (`pintor::imagen_directa`).
- **Compresion de lo que sale de «Tomar»** (`a9818a03`): filtros de fila de PNG y `/Predictor 15` en el PDF
  (`tomar::filtrar_filas_png`), con su banco `examples/compresion.rs`.

Sin dependencias nuevas; ni la GPU ni nada fuera de `paralelo`: `crates/pindesk-pdf-rapido` sigue con
`default-features = false, features = ["paralelo"]` y el `Cargo.lock` del espacio de Windows no cambia. Lo publico que
usa Windows no cambio (`Pintura::Sombreado` no se usa fuera de la libreria): `pindesk-pdf-rapido` (con `teselas.rs` y
`tomar.rs`), `pindesk-pdf` y la app compilan sin tocar nada por la libreria.

Comprobado: `cargo test --release` (`-j 1`, un hilo de pruebas) de la libreria pasa en Linux (105 pruebas).
El banco de siempre (`cargo run --release --example teselas -- 3`, la de `6adb748e` y la de ahora compiladas aparte y
alternadas, dos rondas, un equipo de 4 nucleos compartido; ±10 % de ruido): el plano A1, hoja base de 174–208 a
113 ms, teselas a 4× en frio con un hilo de 155–191 a 81–99 ms y a 8× de 80 a 54; el A4 de texto, hoja base de
101–120 a 18 ms y teselas a 4× en frio de 34–42 a 15–19 ms; la foto, teselas a 4× en caliente de 14,8 a 5–6 ms. Lo
unico que empeora es la tesela de texto **en caliente** (a 4×, de 7–9 a 10 ms), como dice `docs/rendimiento.md` (el
glifo guardado ya no lleva el color). Con el umbral de 8 MB de Windows, lo de mapear desde 256 KB no cuenta aqui.

Lo que no es de la libreria pero va con ella, en Windows (Android `57584116`): **nunca se escribe encima de un PDF
que el lector pueda tener proyectado**. En Windows un fichero proyectado no se deja recortar, sobrescribir, borrar ni
sustituir con un `rename` encima, pero si cambiarle el nombre; y `soltar` solo lo quita de los `ABIERTOS`, no de
otro hilo que aun tenga su `Arc`. `pindesk_pdf_rapido::sustituir` / `escribir_encima` (y sus envoltorios en
`pindesk_pdf::rapido`, que sueltan tambien la copia en claro) prueban el `rename` y, si no sale, **apartan** el de
antes (`<nombre>.apartado-<n>`), ponen el nuevo y borran el apartado en cuanto se deja. Lo usan aligerar
(pdfsqueeze), unir paginas al documento del proyecto (`pdf_en_chat`), rehacer un documento roto
(`pdf_del_proyecto::reparar`), exportar lo anotado del lector, un archivo que llega del movil encima del de un mensaje
(`recibir::poner_al_dia`) y exportar una carpeta a PDF; en la sincronizacion, `pindesk_sincro::disco::reemplazar`
aparta igual los `.pdf` y ya no los escribe encima. Que Android 0.275 tocase `TeselasDelPdf`/`MedidasDelLector`: no
(el anillo orientado de `docs/rendimiento.md` se descarto); nada que portar al lector de Windows.

### Lo que tiene que copiar Android

Nada de la libreria: es la suya, sin tocar.

## lector-pdf de Android `66fdb0b4` (6-dic-2026, rama `and-matematica`)

Windows estaba en la de Android `31e19138` (seccion de arriba; comparada con `diff -r`: igual byte a byte, salvo el
`rustfmt.toml` de Windows). Android la cambio en un commit hasta `66fdb0b4` (`1d61f5e1`; `efafb7b9` solo recompila sus
`.so` y `89a36405` es de la app). Copiada otra vez con `git archive 66fdb0b4 librerias/lector-pdf`: **igual byte a
byte** que la de Android (`diff -rq` sin mas diferencia que el `rustfmt.toml` de Windows, que se conserva). Lo que trae:

- **Bucles del pintor vectorizables** (`src/dibujo/rapido.rs`): el papel debajo, el glifo, el relleno a medias, el
  paso a BGRA y «¿en blanco?» escritos para que LLVM los vectorice, con atajos para los bloques opacos, vacios o sin
  cobertura; iguales bit a bit a los de antes (sus pruebas lo comprueban). `dibujo::poner_fondo` y el `bgra` de la
  API C pasan por ellos.
- **Deteccion del procesador** (`src/procesador.rs`): las instrucciones detectadas al ejecutar (en x86, SSE4.1 y
  AVX2), fijar un hilo a unos nucleos y en que nucleo corre (solo Linux/Android: en Windows `fijar_hilo` dice
  `false` y `cpu_actual` −1), y el banco de los bucles (`src/banco.rs`, `examples/procesador.rs`). En la API C,
  `pxpdf_funciones_cpu`.
- En JNI (no se compila en Windows): `jni_procesador.rs`, y la tesela dice si es solo papel (`BIT_MIRADA`,
  `BIT_VACIA`) para que la app de Android no la recorra otra vez.
- `compilar.sh` con armeabi-v7a NEON, `docs/procesadores.md` y `PROCEDENCIA.md`.

Sin dependencias nuevas; `crates/pindesk-pdf-rapido` sigue con `default-features = false, features = ["paralelo"]`
y el `Cargo.lock` del espacio de Windows no cambia. Lo publico que usa Windows no cambio: `pindesk-pdf-rapido`,
`pindesk-pdf` y la app compilan sin tocar nada por la libreria.

Lo que no es de la libreria pero va con ella, en Windows (Android `89a36405`, `PerfilDelProcesador`, «hilos = nucleos
grandes»): **los hilos de teselas no pasan de los nucleos grandes** en un procesador hibrido (Intel de 12.ª en
adelante, Snapdragon X). `pindesk_shell::hechos::clases_de_los_nucleos` lee la `EfficiencyClass` de cada nucleo
fisico (`GetLogicalProcessorInformationEx`, la misma llamada que ya contaba los nucleos) y
`pindesk_pdf_rapido::teselas::hilos_del_perfil` recorta `cuantos_hilos` a los de la clase mas alta; con todos
iguales, lo de siempre. Lo demas del perfil de Android no se porta: fijar los hilos a los grandes (en Windows lo
decide el planificador con la clase de eficiencia), la prioridad (los hilos ya van por debajo de lo normal), el calor
(`getThermalHeadroom` no tiene equivalente sencillo en el escritorio) y «Medir este telefono» (de Android). El bit
de «solo papel» es de la tesela por JNI: el lector de Windows no recorria sus teselas para eso, asi que no hay nada
que ahorrar.

Comprobado: `cargo test --release` (`-j 1`, un hilo de pruebas) de la libreria pasa en Linux (113 pruebas).

### Lo que tiene que copiar Android

Nada de la libreria: es la suya, sin tocar.

## lector-pdf de Android `6baced82` (7-dic-2026, rama `and-pdf277`)

Windows estaba en la de Android `66fdb0b4` (seccion de arriba). De `66fdb0b4` a `6baced82` la libreria cambio en un
solo commit, `2becaa6d` (los niveles de optimizacion del lector): el banco `examples/niveles.rs` (un plano A3
inventado muy vectorial y un paseo de 2 s con lo de cada nivel) y su `[[example]]` en `Cargo.toml`. Nada de `src/`.
Copiada con `git archive 6baced82 librerias/lector-pdf`: **igual byte a byte** que la de Android (`diff -rq` sin mas
diferencia que el `rustfmt.toml` de Windows, que se conserva). Sin dependencias nuevas; el ejemplo no se compila en el
espacio de Windows (`librerias` esta fuera de el) y lo publico que usa Windows no cambio.

Lo que no es de la libreria pero va con ella, en Windows: **los once niveles** (`pindesk_pdf_rapido::niveles`: la
tabla, el regulador de los planos con el hueco de 2 s y a saltos, la huella de cada PDF y lo aprendido) y
`teselas::plan_con` / `plan_de_hojas_con`, el plan con el anillo y la precarga de arriba que diga el nivel (con los
de siempre, igual que `plan`). En el lector, `apps/pindesk/src/lector_pdf/niveles.rs`. El 0 sigue siendo el lector
de siempre (en el PC planea en cada fotograma, en Android cada 50 ms) y el modo imagen (el 10) es el «trozo» de lo que
se ve que ya pintaba el motor propio para las hojas sin teselas. Ver `docs/niveles-del-pdf.md` de Android.

### Lo que tiene que copiar Android

Nada de la libreria: es la suya, sin tocar.

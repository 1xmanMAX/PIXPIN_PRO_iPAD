# Como pasa PinDesk a usar lector-cad

**Windows ya esta cambiado** (9-nov-2026, rama `pindesk-cad-con-lector-cad`): `crates/pindesk-cad` lee con
lector-cad y opencadcodec ya no esta en el espacio de trabajo de PinDesk (ver la seccion 2, «Hecho»). Faltan la
version de Apple (`apple/nucleo/pindesk-cad`, que sigue con opencadcodec) y **Android** (seccion 3, «Lo que tiene
que hacer Android ahora»). Abajo, la tabla de lo que pindesk-cad usaba de opencadcodec y con que se cambio cada cosa.

**El visor 3D ya usa `tres_d`** (10-nov-2026, rama `visor-3d-dwg`): los solidos, superficies y mallas de un DWG
o DXF se ven en 3D en PinDesk para Windows (seccion 4, con lo que le toca a Android).

## 1. Lo que usaba pindesk-cad de opencadcodec

`crates/pindesk-cad` (y su copia `apple/nucleo/pindesk-cad`, que todavia la usa) dependian de opencadcodec rev `c9ffcac`
(MPL-2.0). La usaban siete ficheros: `leer.rs`, `convertir.rs`, `convertir3d.rs`, `texto.rs`, `proxy.rs`, `pruebas_png.rs` y
`lib.rs` (solo el comentario).

| Lo que usa | Donde | Con lector-cad |
|---|---|---|
| `DwgReader::from_file(...).read_with_stats()` y, si se salto algo, otra vez con `DwgReadOptions::failsafe()`; lo mismo con `DxfReader` y `DxfReaderConfiguration { failsafe: true }` | `leer.rs` | `lector_cad::leer_archivo(ruta, &Opciones::default())`: una sola pasada, siempre tolerante (un objeto roto se salta y queda en `Dibujo::avisos`); los limites en `Opciones::limites` |
| `CadDocument` | todos | `lector_cad::Dibujo` |
| `doc.model_space_entities()`, `doc.entities_in_block(nombre)` | `convertir.rs`, `convertir3d.rs`, `leer.rs` | `d.modelo()`, `d.bloque(nombre).entidades` |
| `doc.block_records.get(nombre)` y `doc.get_entity(br.block_entity_handle)` (el punto base) | `convertir.rs` | `d.bloque(nombre)`: `Bloque::base` ya trae el punto base |
| `doc.layers.get(nombre)`, `Layer::is_visible`, `color`, `line_weight` | `convertir.rs` | `d.capa_de(e)` (las entidades llevan el indice de su capa) o `d.capa(nombre)`; `Capa::visible()`, `color`, `grosor` |
| `doc.text_styles` (`font_file`, `big_font_file`, `true_type_font`, `height`, `width_factor`) | `texto.rs`, `leer.rs` | `d.estilo(nombre)`: `fuente`, `fuente_grande`, `familia_ttf`, `es_ttf`, `alto`, `factor_ancho`, `oblicuo` |
| `doc.header.model_space_extents_min/max`, `insertion_units` | `convertir.rs` | `d.cabecera.ext_min/ext_max` (`Option`: `None` si no vienen o son las de un plano vacio), `insunits` |
| `doc.version` | `leer.rs` | `d.version` (y `d.formato`) |
| `EntityType::Line, Point, Circle, Arc, Ellipse, LwPolyline, Polyline2D, Polyline3D, Spline, Solid, Face3D, Leader, MultiLeader, Insert, Dimension, Hatch, Text, MText, AttributeEntity, Viewport, RasterImage, PolyfaceMesh, PolygonMesh, Unknown` | `convertir.rs`, `convertir3d.rs` | `Forma::Linea, Punto, Circulo, Arco, Elipse, Polilinea (tipo Ligera/D2/D3), Spline, Solido, Cara3d, Lider, LiderM, Insercion, Cota, Sombreado, Texto, TextoM, Atributo (dentro de Insercion::atributos), Ventana, Imagen, Malla, Desconocida` |
| `e.common()`: `layer`, `color` (`Color::ByLayer/ByBlock/Index/Rgb`), `line_weight` (`LineWeight::ByLayer/ByBlock/Default/Value`), `invisible` | `convertir.rs` | `Entidad::capa`, `color` (`Color::PorCapa/PorBloque/Indice/Rgb`), `grosor` (`GROSOR_POR_CAPA`, `GROSOR_POR_BLOQUE`, `GROSOR_NORMAL` o centesimas), `invisible` |
| `Matrix3::arbitrary_axis(normal)` (OCS) | `convertir.rs` | `lector_cad::geom::ocs(normal)` |
| `Insert`: `block_name`, `insert_point`, `x/y/z_scale()`, `rotation`, `normal`, `row_count`, `column_count`, `row_spacing`, `column_spacing`, `attributes` | `convertir.rs` | `Forma::Insercion(i)` (en caja): `i.bloque`, `pos`, `escala`, `giro`, `normal`, `filas`, `columnas`, `esp_filas`, `esp_columnas`, `atributos` (sin el fallo de la matriz sin punto base que `convertir.rs` corrige a mano: aqui son los valores del fichero) |
| `AttributeEntity`: `value`, `insertion_point`, `alignment_point`, `height`, `rotation`, `width_factor`, `oblique_angle`, `text_style`, alineaciones, `flags.invisible`, `embedded_mtext` | `convertir.rs` | `Forma::Atributo(a)`: `a.texto` (un `Texto` completo), `a.invisible`, `a.mtext` |
| `Text`: `value`, `insertion_point`, `alignment_point`, `height`, `rotation`, `width_factor`, `oblique_angle`, `style`, `horizontal/vertical_alignment`, `normal`, `generation_flags` | `convertir.rs`, `leer.rs` | `Forma::Texto(t)`: `texto`, `pos`, `alineado`, `alto`, `giro`, `factor_ancho`, `oblicuo`, `estilo`, `alin_h`, `alin_v`, `normal`, `volteo` |
| `MText`: `value`, `insertion_point`, `height`, `rotation`, `dwg_x_direction`, `attachment_point`, `rectangle_width`, `line_spacing_factor`, `style`, `normal` | `convertir.rs` | `Forma::TextoM(t)`: `texto`, `pos`, `alto`, `giro`, `direccion`, `adjunto`, `ancho`, `interlineado`, `estilo`, `normal` |
| `mtext_format::parse_mtext` y `parse_plain_text` (parrafos y trozos con fuente, color, alto, ancho, apilados) | `texto.rs` | `lector_cad::mtext::parrafos` (trozos con `fuente`, `negrita`, `cursiva`, `color`, `alto` `Absoluto`/`Factor`, `ancho`, `apilado`...), `mtext::lineas`, `teselar::texto_plano` |
| `Hatch`: `paths` (`BoundaryEdge::Line, Arc, Ellipse, Spline, Polyline`), `is_solid`, `pattern.lines`, `elevation`, `normal` | `convertir.rs`, `pruebas_png.rs` | `Forma::Sombreado(s)`: `contornos[].bordes` (`Borde::Linea, Arco, Elipse, Spline, Polilinea`), `solido`, `lineas`, `patron`, `degradado`, `elevacion`, `normal` |
| `Dimension::base().block_name` | `convertir.rs` | `Forma::Cota(c)`: `c.bloque` (y sus puntos) |
| `MultiLeader::context.leader_roots[].lines[].points`, `text_string`, `text_location`, `text_height` | `convertir.rs` | `Forma::LiderM(m)`: `lineas`, `texto`, `pos_texto`, `alto_texto`, `bloque`, `pos_bloque` |
| `Leader::vertices`, `arrow_enabled`, `arrow_size` | `convertir.rs` | `Forma::Lider { vertices, flecha }`; el tamano de la flecha, `cabecera.dimasz` (`$DIMASZ`, agregado con el cambio) por `cabecera.dimscale` |
| `RasterImage::file_path`, `insertion_point`, `size` | `convertir.rs` | `Forma::Imagen { ruta, pos, u, v, tamano }` |
| `PolyfaceMesh`/`PolygonMesh` (vertices y caras), `Face3D` | `convertir.rs`, `convertir3d.rs` | `Forma::Malla { vertices, caras }` (la de M x N ya con sus caras), `Forma::Cara3d` |
| `Mesh` (la malla de subdivision, MESH) | `convertir.rs`, `convertir3d.rs` | `Forma::Desconocida { tipo: "MESH", .. }` con `Entidad::tres_d = Some(Geom3d::Subd(..))` (vertices, caras, pliegues, nivel); `tres_d::malla_subd(m, nivel)` la suaviza |
| `Solid3D`, `Region`, `Body`, superficies (antes solo su dibujo de reserva) | `convertir3d.rs` | `Entidad::tres_d = Some(Geom3d::Acis(..))`; `tres_d::modelo` las tesela (ver seccion 4, ya hecho) |
| `thickness` de LINE, CIRCLE, ARC, polilineas, SOLID | `convertir3d.rs` | `Entidad::espesor()` (espesor y extrusion) |
| `Unknown { dxf_name, common.graphic_data }` y `proxy_graphics()` | `convertir.rs`, `convertir3d.rs`, `leer.rs` | `Forma::Desconocida { tipo, grafico }`: los mismos bytes, que `proxy::leer` ya sabe leer |
| `Color::Index(i).rgb()` | `proxy.rs`, `texto.rs` | `lector_cad::color::aci_a_rgb(i)` (la paleta estandar, comprobada contra opencadcodec) |
| `DxfWriter::new(&doc).write_to_file(salida)` («exportar a DXF») | `leer.rs` | `lector_cad::escribir::a_dxf_r12(&d)`: un DXF **R12**, el que abre cualquier programa (opencadcodec escribe el DXF de la version del plano; ver 4) |

## 2. Windows (`crates/pindesk-cad`)

### Hecho (9-nov-2026)

- **Dependencia**: `lector-cad = { path = "../../librerias/lector-cad/crates/lector-cad" }` en
  `crates/pindesk-cad/Cargo.toml`, enlazada en el ejecutable (es codigo propio). `librerias` sigue excluida del
  espacio de trabajo de la raiz: la dependencia por ruta hereda `version`, `edition`... del de la libreria y compila
  igual. opencadcodec salio de `Cargo.lock` (y con ella `byteorder`, `foldhash`, `memmap2` y `ryu`) y de `allow-git`
  en `deny.toml`.
- **Lo portado**, segun la tabla: `leer.rs` (una pasada tolerante con `leer_archivo`, sin calcular `Entidad::caja`,
  que el visor no usa; los avisos de `Dibujo::avisos` van al registro, uno a uno hasta 20 y la cuenta del resto),
  `convertir.rs`, `convertir3d.rs` (el `match` sobre `Forma`; bloques por un `HashMap` de nombres en minusculas y
  capas por indice en vez de buscar por nombre en cada entidad), `texto.rs` (`mtext::parrafos`, `mtext::lineas`,
  `teselar::texto_plano`), `proxy.rs` (`color::aci_a_rgb`), `pruebas_png.rs` y los volcados `#[ignore]` de `leer.rs`.
  La exportacion a DXF escribe un DXF R12 (`escribir::a_dxf_r12`).
- **Mensajes**: `pindesk_cad::leer::mensaje` dice al usuario que hacer con un plano con contrasena (guardarlo sin
  ella) y con una version que no se lee (cuales se leen); el visor los ensena tras «No se pudo abrir el plano».
- **Niveles de detalle mientras se mueve**: `pindesk_cad::calidad::Calidad` (como `CalidadDelPlano` de Android)
  elige un `teselar::Detalle` segun lo que tardan los fotogramas mientras se arrastra o se acerca, y
  `Gpu::poner_detalle` lo aplica al plano (no a la barra ni a los avisos). Quieto es `Detalle::QUIETO`, que son
  exactamente los tamanos minimos que el visor ya usaba, asi que quieto se ve igual que antes; al parar (120 ms sin
  moverse) se pinta un fotograma entero. El visor sigue con su `Modelo` (arcos exactos en la tarjeta, tramas por
  pixel, letras por instancias): el teselado de la libreria se usa en las pruebas, para comparar que dibuja lo mismo.
- **Pruebas**: `crates/pindesk-cad/tests/muestras_dxf.rs` con tres DXF hechos a mano (`tests/muestras`: R12, 2000 y
  2000 binario), los mensajes de contrasena y version, y `pruebas_png::el_teselado_de_la_libreria_dibuja_lo_mismo_que_el_visor`
  (la planta pintada con el visor y con `teselar` + `Niveles`, a PNG).
- **Arreglos en la libreria** con el cambio: `Cabecera::dimasz` (`$DIMASZ`, DWG y DXF) para la flecha de los
  LEADER, y los `\U+XXXX` de las cadenas de los DWG de antes de 2007 pasan a su caracter (como ya hacia el DXF).
- **Diferencias** con opencadcodec que se ven: la flecha de los LEADER sale de `$DIMASZ` x `$DIMSCALE` (antes, la
  que opencadcodec sacaba del propio LEADER, que solo la guarda en R13/R14; en los DXF, ninguna); MESH (subdivision) ya no se dibuja con sus caras sino con su dibujo de
  reserva, si lo trae; el MTEXT incrustado de los atributos de varias lineas de 2018+ sale como su texto de una
  linea; los contornos de spline de un sombreado sin polos (solo puntos de ajuste) no se rellenan; la exportacion a
  DXF es R12 (antes, la version del plano). Los planos ya leidos siguen en la cache (`cache/cad`, PXCAD v3, el
  mismo formato) hasta que cambien o salgan de ella: se vuelven a leer con lector-cad entonces.

### Los pasos que se siguieron

1. En `crates/pindesk-cad/Cargo.toml`, cambiar `opencadcodec = { git = ... }` por
   `lector-cad = { path = "../../librerias/lector-cad/crates/lector-cad" }`. No hace falta la DLL ni la API en C:
   PinDesk es Rust y usa el nucleo directamente. El espacio de trabajo de la libreria esta excluido del de PinDesk,
   pero una dependencia por ruta funciona igual (comprobado desde un crate de edicion 2024 fuera del espacio de
   trabajo de la libreria).
2. `leer.rs`: `leer()` pasa a `lector_cad::leer_archivo` (sin el segundo intento «failsafe»); `a_dxf()` a
   `escribir::a_dxf_r12`. Los diagnosticos `#[ignore]` que vuelcan textos y objetos desconocidos se pasan al
   modelo nuevo (o se quitan: `lcad-dump --json` y `--objetos` hacen lo mismo).
3. `convertir.rs` y `convertir3d.rs`: el `match EntityType` pasa a `match Forma` segun la tabla de arriba. La
   logica de PinDesk (la matriz `Afin`, la capa «0» que hereda la del INSERT, el *ByBlock*, el color 7 que cambia
   con el fondo, los SOLID 1-2-4-3, el troceado propio) se queda como esta. Lo que se simplifica: el punto base del
   bloque ya viene en `Bloque::base` y no hay que corregir la matriz del INSERT ni el giro del MINSERT. Los angulos
   ya estaban en radianes en los dos.
4. `texto.rs`: `parrafos_de_mtext` y `lineas_de_mtext` sobre `lector_cad::mtext`; `texto_plano` sobre
   `teselar::texto_plano`.
5. `proxy.rs`: `de_color` con `color::aci_a_rgb`.
6. Probar: las pruebas `#[ignore]` de `leer.rs` con `E:/pindesk-cad/muestras`, y la misma carpeta con
   `LECTOR_CAD_MUESTRAS=E:/pindesk-cad/muestras cargo test -p lector-cad --test robustez -- --ignored` y con
   `lcad-dump --comparar` contra el oraculo (ver `../verificacion/README.md`) antes de quitar opencadcodec.
7. Hecho el cambio: quitar opencadcodec de `deny.toml` (`allow-git`) y de `THIRD-PARTY-NOTICES.md`. El visor ya no
   lleva codigo MPL.
8. La lectura sigue en su proceso aparte (`--cad-convertir`) al principio: lector-cad no deberia caerse con ningun
   fichero, pero el proceso aparte tambien protege de planos que agotan la memoria. Con `Limites` ajustados se
   puede volver a leer en el proceso de PinDesk.

**Opcional**, para pintar mas fluido: `lector_cad::teselar` + `Niveles` + `Detalle` hacen lo que `convertir.rs` +
`modelo.rs` (troceado, cajas, recorte por vista y quitar lo diminuto mientras se mueve). PinDesk puede seguir con
su `Modelo` (que ya va a la tarjeta grafica) y usar de lector-cad solo la lectura; o, para vistas previas y
miniaturas, usar el teselado directamente.

### La version de Apple

`apple/nucleo/pindesk-cad` es una copia con la misma dependencia, **todavia con opencadcodec** (no se toco con el
cambio de Windows): copiar de `crates/pindesk-cad` los ficheros portados (`leer.rs`, `convertir.rs`,
`convertir3d.rs`, `texto.rs`, `proxy.rs`, `pruebas_png.rs`, `calidad.rs`) y cambiar la dependencia, con la ruta
`../../../librerias/lector-cad/crates/lector-cad`. Para una app Swift aparte, el XCFramework del README.

## 3. Android

### Como lee hoy los DWG

- `app/src/main/java/com/forge/pixpin/planos/LectorDePlanos.kt` es un `Service` en su propio proceso (`:planos`)
  que llama a `PlanoNativo` (`System.loadLibrary("pixpincad")`):
  `convertir(entrada, salida, carpetaShx)`, `convertir3d`, `revitAIfc`, `esDeCivil`, `capas` y `aDxf`.
- `libpixpincad.so` (`app/src/main/jniLibs/arm64-v8a/`, 12,7 MB, solo arm64) sale de
  `herramientas/pixpin-cad-android`: `traer-del-pc.sh` copia `crates/pixpin-cad` de este repositorio (el nombre
  de antes de `crates/pindesk-cad`: hay que actualizar esa ruta en el guion) en `src/pc/`
  y lo compila con **opencadcodec rev `c9ffcac`** (la misma que el PC), mas ifc-lite, rvt-rs y lo de Civil 3D. La
  conversion deja el plano en el formato de la cache del PC (PXCAD v3, `Modelo::a_bytes`) y la app lo pinta con
  OpenGL ES (`PlanoEnPantalla`, `PintorDePlano`, `CamaraPlano`, `CapaDelPlano`...).
- `CalidadDelPlano.kt` (v0.186) decide cuanto pintar mientras se mueve: tamanos minimos en pixeles para rayas,
  rellenos, tramas, arcos y letras en cuatro niveles, que se ajustan midiendo los fotogramas. `teselar::Detalle`
  de lector-cad copia esos umbrales (`Detalle::QUIETO` y `Detalle::MOVIENDO[0..4]`).

### Lo que tiene que hacer Android ahora

Windows ya cambio (seccion 2), asi que la proxima vez que `traer-del-pc.sh` copie `pindesk-cad`, el codigo copiado
pedira lector-cad y **no compilara** hasta que:

1. **El guion copie tambien la libreria**: `librerias/lector-cad` entera de este repositorio (al menos
   `Cargo.toml`, `LICENSE` y `crates/lector-cad`) a `herramientas/pixpin-cad-android/lector-cad` (o a
   `librerias/lector-cad` del repositorio de Android, como `lector-project`), y la dependencia del `Cargo.toml` de
   `pixpin-cad-android` pase de `opencadcodec = { git = ..., rev = "c9ffcac" }` a `lector-cad = { path = ... }`
   con la ruta de esa copia. `src/pc/` usa `lector_cad` como el PC (`use lector_cad::...`): nada mas que cambiar en
   el codigo copiado. Si se copia solo `crates/lector-cad`, su `Cargo.toml` hereda del espacio de trabajo de la
   libreria (`version.workspace = true`...): o se copia tambien el `Cargo.toml` de `librerias/lector-cad`, o se
   ponen esos campos a mano en la copia.
2. **Arreglar la ruta vieja** en `traer-del-pc.sh`: copia `crates/pixpin-cad`, que ya no existe; es
   `crates/pindesk-cad` desde que el crate cambio de nombre.
3. Copiar tambien el fichero nuevo `src/calidad.rs` (y las muestras `tests/muestras` si se quieren las pruebas):
   `calidad.rs` es portable, solo depende de lector-cad. La app no cambia: `PlanoNativo` y PXCAD siguen igual.
4. Quitar opencadcodec de sus avisos de terceros y, si lo hay, de su `deny.toml`. La `.so` deberia bajar mucho
   (la libreria sola son unos 1,4 MB en x86_64 sin simbolos, con el 3D).

### Despues, si se quiere

1. Leer con `liblector_cad.so` (`compilar-android.sh`, las tres ABI y paginas de 16 KB) por
   `LectorCadNativo.teselar(bytes, tolerancia, presentacion)`, que devuelve el teselado «LCM1» (f32 respecto al
   origen, listo para un `FloatBuffer` de OpenGL ES) y `leerJson` para las capas y la ficha del plano. Asi tambien
   leerian planos los telefonos de 32 bits (hoy `PlanoNativo.disponible` es falso en ellos). Requiere adaptar
   `PintorDePlano` al formato LCM1 y llevar a Kotlin los textos (`LcText`).
2. El servicio en `:planos` se mantiene al principio, por lo mismo que en el PC.

## 4. El visor 3D de PinDesk (hecho, 10-nov-2026)

Rama `visor-3d-dwg`. Un DWG o DXF con solidos, superficies o mallas se ve en el visor 3D de PinDesk
(`crates/pindesk-cad/src/ventana3d.rs`, el de los IFC y los Revit) con sus formas reales, no solo con lo que tiene
cota.

### Como se hizo

- **`crates/pindesk-cad/src/convertir3d.rs`** lee con `lector_cad::leer_archivo` (como el 2D) y pide
  `tres_d::modelo`. Cada parte (`Parte`) es un elemento de PinDesk (`Constructor3d::elemento(tipo DXF, capa)`) con
  su malla ya en el mundo (`tres_d::transformar` con la matriz de los INSERT por los que se llega: posiciones f64,
  normales por vertice y el sentido de los triangulos si la matriz refleja) y su color resuelto (capa, *PorBloque*
  del INSERT o color verdadero, con la transparencia de la entidad; el blanco del color 7 pasa a gris, que se ve en
  los dos fondos).
- **Bloques**: se cuecen (cada repeticion, una copia). El visor sube un solo bufer de vertices con el elemento en
  cada uno (para elegir, aislar y la caja de seccion), asi que no dibuja ejemplares; las instancias del «LC3D»
  quedan para Android y la web.
- **Claves estables** (marcadores y aislar): el handle en hexadecimal; dentro de un bloque, el camino de handles de
  los INSERT hasta la entidad (`2A/1F`), y las celdas de un MINSERT con `#1`, `#2`... (`2B#1/1F`). Las rayas y las
  3DFACE juntas de una capa: `lineas:<capa>` y `caras:<capa>`.
- **Capas**: van como los «niveles» del visor (clave `capa:<nombre>`, por orden alfabetico), asi el panel L las
  muestra y oculta; para un plano el panel dice «CAPAS» y «Capas y categorías» (`cad-modelo-capas`,
  `cad-modelo-sin-capa`, `cad-modelo-panel-capas`). Lo de las capas apagadas o congeladas no sale (como en planta).
  Las categorias son los tipos («Sólido 3D», «Malla», «Malla de caras», «Cara 3D», «Línea con espesor»...,
  `modelo3d::tipo_legible`).
- **Unidades**: `Modelo3d::metros` es `metros_por_unidad` de `$INSUNITS`; sin `$INSUNITS`, 0 (no se pone unidad).
- **Lo que solo tiene cota** sigue como antes (polilineas 3D, curvas de nivel, puntos, el dibujo de reserva de los
  objetos de Civil 3D, los SOLID planos). Las ramas de `Face3D` y de las mallas de caras salieron: vienen de
  `tres_d`. Lo que ya tiene malla (por su handle) no se dibuja otra vez como raya ni con su dibujo de reserva. Las
  3DFACE de una capa y color se juntan en una malla, como antes (un terreno no ensena cada triangulo).
- **Nivel de detalle**: el visor no cambia de malla mientras se mueve, asi que se elige al convertir:
  `Opciones3d::nivel(2)` y, si con los bloques cocidos pasa de `TRIANGULOS_MAX` (4 millones) o `tres_d` se trunco,
  el 1 y luego el 0; si ni asi cabe, se deja lo que sobra (va al registro, con el nivel, los tiempos y el informe
  ACIS).
- **Fuera de PinDesk y en cache**, como los IFC: `pindesk.exe --bim-convertir <plano> <cache>`
  (`apps/pindesk/src/modelo_bim.rs`) en otro proceso, con la pila grande de `pindesk_bim::convertir_fichero`;
  lo leido queda en `cache/bim/<clave>-lc1.px3d` (`lc1`: el 3D de `tres_d`; lo leido con el 3D de antes no
  vale). Un ACIS enorme no congela la ventana: mientras, el visor dice «Abriendo el modelo…».
- **El visor de planos ofrece el 3D**: al leer el 2D (`convertir::convertir_fichero`, en `--cad-convertir`),
  `convertir3d::lo_que_tiene_3d` mira sin teselar si hay ACIS, MESH, 3DFACE, mallas de caras o espesor en lo
  visible del espacio modelo y de sus bloques, y lo apunta en `Modelo::sin_dibujar` como `3d: <TIPO>` (sin cambiar
  el formato PXCAD; la cache de planos pasa a `-l2` para que los ya leidos lo traigan). El visor
  (`ventana.rs`) entonces enseña abajo «Este plano tiene sólidos, superficies o mallas en 3D: pulsa 3 para verlos»
  (`cad-plano-tiene-3d`) con el boton «3D» encendido durante 10 s; si en planta no hay nada (solidos sin dibujo de
  reserva, como los planos de muestra de Autodesk), abre el visor 3D solo y lo dice (`cad-plano-solo-3d`). Un
  plano sin 3D se ve exactamente igual que antes.

### Probado

- `crates/pindesk-cad/tests/muestras/solidos-3d.dxf` (lo escribe `generar.py`): un 3DSOLID cilindro (SAT 4.0
  cifrado como en AutoCAD) en un bloque insertado dos veces (PorBloque: el azul de la capa y un color verdadero),
  una esfera SAT 7.0, un MESH con dos niveles de suavizado, una malla de caras, dos 3DFACE, una LINE y una
  LWPOLYLINE con espesor, lo plano y una esfera en una capa congelada. `tests/muestras_dxf.rs` comprueba claves,
  tipos, capas como niveles, colores, volumenes (cerrados, ±3 %), sitio, normales suaves, la ida y vuelta por la
  cache, y que el 2D apunta su 3D (y las plantas sin 3D no). `convertir3d::pruebas`: las claves de un MINSERT y de
  un bloque dentro de otro, su sitio y su color, y el nivel de detalle.
- Pintado a PNG fuera de Windows (un arnes que compila los modulos portables de `pindesk-cad` y rasteriza el
  `Modelo3d` con su z-buffer) y mirado: la muestra y `visualization_-_aerial.dwg`,
  `visualization_-_condominium_with_skylight.dwg` y `visualization_-_sun_and_sky_demo.dwg` de Autodesk (solidos
  cerrados, vigas, losas y muros en su sitio; 0,04 a 0,7 s cada uno). Dos de ellos estaban vacios en planta (sus
  3DSOLID no traen dibujo de reserva): ahora abren en 3D.
- `ventana.rs` y `apps/pindesk` (el aviso, el boton, la cache) solo se compilaron (Clippy para Windows): no se
  abrieron en un Windows.

### Android: que llamar (nov-2026, una sola implementacion 3D)

La app de Android usaba la otra implementacion 3D (`lector_cad::solidos::malla(&Dibujo, &Entidad, &OpcionesMalla)`,
de la rama `claude/lector-cad-3d`), que ya no existe: se compararon las dos y quedo `tres_d` con lo que la otra
hacia mejor (leer ACIS 1.x, el SAB de ASM y las etiquetas 18 y 23, el alambre en planta, la caja y el R12 como
3DFACE). El modelo tampoco es el mismo: no hay `Forma::Acis` ni `Forma::MallaSub`; las entidades 3D son
`Forma::Desconocida { tipo, .. }` con `Entidad::tres_d = Some(Geom3d::Acis(..) | Geom3d::Subd(..))`.

Lo que llama `convertir3d.rs` por cada entidad (la matriz del INSERT la sigue poniendo el, como antes):

```rust
// lector_cad::tres_d
pub fn malla_de_entidad(e: &Entidad, o: &Opciones3d) -> Resultado<Option<MallaEntidad>>;
pub struct MallaEntidad { pub malla: Malla, pub informe: Informe }   // Informe: caras, exactas, aproximadas, fallidas
pub struct Malla { pub posiciones: Vec<P3>, pub normales: Vec<P3>, pub indices: Vec<u32>, pub dos_caras: bool }
pub fn es_3d(e: &Entidad) -> bool;                                  // sin teselar: si malla_de_entidad dara algo
pub fn aristas_de_entidad(e: &Entidad, tolerancia: f64) -> Vec<Vec<P3>>;   // en alambre (planta)
pub fn caja_de_entidad(e: &Entidad) -> Option<(P3, P3)>;
```

- La malla va en `f64`, en las **coordenadas de la entidad** (las de su bloque): no despliega bloques ni aplica
  ninguna matriz de INSERT. Un INSERT da `Ok(None)`, igual que cualquier entidad sin nada 3D; un ACIS que no se
  puede leer, `Err`. No hace falta el `Dibujo` (ni restar un origen: ya no hay `f32`).
- Tesela solidos y superficies ACIS, MESH, mallas de caras, 3DFACE y lo que tiene espesor (LINE, POINT, CIRCLE con
  sus tapas, ARC, polilineas, SOLID).
- De `Opciones3d` usa `tolerancia_relativa`, `tolerancia`, `angulo`, `nivel_mesh` y `max_triangulos` (aqui, el tope
  de esa entidad). `Opciones3d::nivel(1)` va bien para un telefono; `nivel(2)` es el del PC.
- Como quedaria `triangulos_de_solido` de `src/pc/convertir3d.rs`:

```rust
fn triangulos_de_solido(e: &Entidad, m: &Afin) -> Option<Vec<[f64; 3]>> {
    let x = lector_cad::tres_d::malla_de_entidad(e, &lector_cad::tres_d::Opciones3d::nivel(1)).ok()??;
    let tri: Vec<[f64; 3]> = x.malla.indices.iter()
        .filter_map(|&i| x.malla.posiciones.get(i as usize))
        .map(|p| p3(m, p[0], p[1], p[2]))
        .collect();
    (!tri.is_empty()).then_some(tri)
}
```

  (`x.malla.normales` trae la normal de cada vertice, por si el visor las quiere suaves; si la matriz del INSERT
  refleja, hay que dar la vuelta a cada triangulo, como hace `tres_d::transformar`.)
- Si en vez de recorrer el plano la app quiere todo de una vez: `tres_d::modelo(&d, &Opciones3d::nivel(1))` (mallas
  por entidad, bloques con ejemplares, capa y color resueltos; los solidos se teselan en hilos) o su bufer «LC3D»
  (`tres_d::empaquetar`, `LectorCadNativo.modelo3d(bytes, nivel)`).
- Desde C (no desde JNI, que no guarda el plano abierto entre llamadas): `lc_entity_mesh3d(p, bloque, i, opts, &err)`.

En **2D**, el visor de Android sigue con su propio troceado (`src/pc/teselar.rs` y `convertir.rs`, copia de
`pindesk-cad`), no con `lector_cad::teselar`: lo arreglado en el teselado de la libreria (circulos redondos al
acercarse, polilineas anchas con sus uniones, rectas de largo cero, tipos de linea, niveles que no vacian el plano)
solo le llega si pasa a usarlo (`LectorCadNativo.teselar`, el bufer «LCM1»). Visto al leer su copia (no medido): su
`tramos` de arco usa `max(r·0,002, tolerancia del plano)` como flecha, con tope en `r·0,5`, asi que un circulo
mas pequeno que la tolerancia del plano sale con tres o cuatro lados; es lo mismo que tenia la libreria.

### Android: lo demas

`herramientas/pixpin-cad-android` es una copia de `pindesk-cad` (ver la seccion 3): cuando `traer-del-pc.sh` traiga
`convertir3d.rs` (y lector-cad), `PlanoNativo.convertir3d` dara los solidos sin tocar la app, con el mismo PX3D v4
(`Modelo3d::a_bytes`). Lo que le toca a la app:

1. **La cache 3D de los planos**: lo convertido con el `convertir3d` de antes no tiene solidos; cambiar el nombre
   de la cache de los DWG/DXF en 3D (como `-lc1` en el PC) para que se vuelvan a convertir.
2. **Ofrecer el 3D**: `PlanoNativo.convertir` deja en `sin_dibujar` del PXCAD entradas `3d: <TIPO>` con su
   cuenta. Donde la app lee `fuente que falta: ` (las letras), mirar tambien `3d: `: si hay, un aviso como el del
   PC y el boton 3D a la vista; si el plano esta vacio en planta y tiene 3D, abrir el 3D. Si algo enseña
   `sin_dibujar` entero, saltarse estas entradas. Tambien la cache de planos tiene que volver a leerse una vez
   (como `-l2` en el PC).
3. **Las capas en el panel del 3D**: las capas vienen como niveles (`Nivel::clave` = `capa:<nombre>`); en un
   plano, titular el panel «Capas» en vez de «Niveles». Las cadenas nuevas estan en los 14 `main.ftl` del PC
   (`cad-plano-tiene-3d`, `cad-plano-solo-3d`, `cad-modelo-capas`, `cad-modelo-sin-capa`,
   `cad-modelo-panel-capas`): copiar sus traducciones a `strings.xml`.
4. **Memoria**: `TRIANGULOS_MAX` (4 millones cocidos) es para un PC; en un telefono conviene bajarlo (por ejemplo
   a 1,5 millones) en la copia, o pedir el nivel 0-1 directamente.
5. **Despues, si se quiere**: leer con `liblector_cad.so` y `LectorCadNativo.modelo3d(bytes, nivel)`, que da el
   «LC3D» con las mallas de bloque una vez y sus ejemplares (matriz 3x4) para dibujarlos con instancias en
   OpenGL ES 3 (`glDrawElementsInstanced`), y el nivel 0 mientras se mueve y 2 quieto si el visor sabe cambiar de
   malla. Lo mismo en la web con `lc_model3d_pack` (Wasm). Las claves (handle) salen igual: en el LC3D cada
   parte y cada ejemplar llevan su handle.

`lcad-dump 3d plano.dwg salida.glb` sigue sirviendo para mirar un plano fuera de PinDesk.

## 5. Lo que todavia no cubre

- **DWG R11/R12 (AC1009 y anteriores)**: no se leen (`Error::VersionNoSoportada`; en DXF R12 si). Es otro formato
  (registros de bytes con tablas de tamano fijo, sin el flujo de bits de R13+), no esta en la especificacion de la
  ODA y la unica descripcion publica detallada esta en codigo GPL, que no se puede usar: habria que deducirlo de
  parejas DWG/DXF (hay una sola muestra de 5 KB). Lo unico que queda sin hacer de la lista de nov-2026.
- **MPOLYGON** en DWG: ya se lee con su relleno (nov-2026), deducido de una sola muestra de 2013 (ver
  `formato-dwg.md`); en otras versiones se aplica el mismo orden sin fichero que lo confirme. No se leen su color de
  relleno propio ni su desplazamiento.
- **ACIS**: las superficies procedurales sin aproximacion ni construccion conocida (`VBL_SURF`, redondeos de vertice)
  salen como una membrana tendida entre sus aristas exactas (no la superficie verdadera); un lazo que da la vuelta a
  un toro en sus dos direcciones a la vez no sale (cara fallida); los lazos que se cortan a si mismos solo se
  resuelven en caras planas de aristas rectas; los cuerpos de alambre no se dibujan. Ver `formato-acis.md`.
- **MESH** (DWG) y **atributos de varias lineas de 2018+**: se leen, pero estan comprobados solo con ficheros
  escritos por opencadcodec (MESH) o sin muestra (atributos); conviene pasar ficheros de AutoCAD.
- **Tamano de la flecha del LEADER** (de `DIMASZ` del estilo de cota) y los estilos de cota en general.
- **Planos con contrasena**: dan `Error::Cifrado` (opencadcodec tampoco los abre).
- **Paginas de codigos asiaticas** (932, 936, 949, 950) en los textos de antes de 2007: se leen como Windows-1252.
- **Escribir DXF de la misma version** (con objetos, diccionarios, estilos de cota...): lector-cad escribe R12, que
  abre cualquier programa pero pierde lo que R12 no tiene (se baja a polilineas, TEXT, INSERT...).
- Las versiones R13, R14, 2000 y 2004 se comprobaron con planos reescritos por opencadcodec, no escritos por
  AutoCAD: conviene pasar el corpus real de PinDesk (`E:/pindesk-cad/muestras`) antes del cambio.

# lector-rvt

Lector propio de **Autodesk Revit** (`.rvt` y `.rte` de proyecto, `.rfa` y `.rft` de familia) en Rust, sin Revit y
sin `unsafe` en el núcleo. Para PinDesk en Windows, Android, macOS, iPad y la web (Wasm). Licencia propietaria de
PinDesk, con dos archivos bajo Apache-2.0 adaptados de rvt-rs (ver `NOTICE`). El formato y lo que se aprendió de quién
está en `docs/formato-rvt.md` (en la raíz del repo); cómo cambiarían Windows y Android, en `docs/integracion.md`.

```
crates/lector-rvt        el núcleo: lector_rvt::Revit (sin unsafe; una dependencia: miniz_oxide)
  src/grafo/             los registros de las particiones y su lectura genérica con el esquema
  src/elementos/         el índice (ElemTable), el modelo de cada elemento y las categorías
  src/parametros/        valores y definiciones de parámetros
  src/vistas/            vistas, hojas, ventanas y recortes
  src/materiales/        materiales y colores
  src/geometria/         superficies, triangulación, teselado del B-rep, ejemplares y el búfer LRVM
  src/escena.rs          lo que se dibuja, listo para un visor: el camino directo de las mallas
  src/ifc/               la exportación a IFC4
  src/modelo.rs          el modelo entero en una pasada por las particiones
crates/lector-rvt-ffi    la API en C (cdylib + staticlib «lector_rvt»), Wasm y, con la feature `jni`, Android
crates/lrvt-dump         herramienta de línea de órdenes (volcado, comparación con rvt-rs, tiempos)
include/lector_rvt.h     la cabecera C (a mano; una prueba la compila con un programa en C)
verificacion/            cómo se compara con rvt-rs (el oráculo vive fuera del repo)
compilar-android.sh      libs/<abi>/liblector_rvt.so para la app
.cargo/config.toml       enlazadores del NDK (por nombre, sin rutas de esta máquina)
```

Es su propio espacio de trabajo de Cargo: el `Cargo.toml` de la raíz lo excluye (`exclude = ["apple", "librerias"]`).

## Qué lee

| Nivel | Qué | Cómo | Estado (contra el oráculo) |
|---|---|---|---|
| 1 | versión, build, proyecto, worksharing, miniatura, familia | `BasicFileInfo`, `ProjectInformation`, `RevitPreview4.0`, `PartAtom` | sólido: igual a rvt-rs |
| 2 | particiones, `ElemTable`, esquema, niveles heurísticos | como en la fase 1 | sólido: 1367/1368 contra rvt-rs (fase 1) |
| 2 | **el grafo de objetos** | cada elemento tiene en su partición una cabecera, un cuerpo y un gráfico; cualquier objeto se lee con el esquema (`grafo`) | **99,997 %** de 4,6 millones de objetos en 40 archivos de 2016 a 2027 leídos hasta su eco |
| 2 | **elementos** | categoría, clase, nombre, tipo, familia, nivel, fases, opción de diseño, anfitrión, vista, grupo, caja, colocación, materiales | contra las exportaciones IFC de Revit (1381 productos): existen 100 %, categoría 99,8 %, nivel 99,7 %, familia 100 %, tipo 99,7 %, plantas 23/23 |
| 2 | **parámetros** | valores (`ParamValueSet*`, `FamilyParams`) con su almacenamiento; definiciones de proyecto, compartidas (GUID) y de familia con su tipo de dato, grupo y categorías | nombres de los parámetros con definición: sí; de los integrados: solo los de la tabla |
| 2 | **subproyectos** | `Global/PartitionTable` leído con el esquema (id, nombre, GUID) | el de cada elemento: no (sin muestras de trabajo compartido) |
| 2 | **vistas y hojas** | plantas, secciones/alzados, 3D, tablas, dibujos, leyendas; hojas con número y ventanas; escala, dirección, plantilla, nivel, recorte | 52 vistas y 6 hojas en la muestra de 2024 |
| 2 | **materiales** | nombre, color, transparencia, brillo, patrones, apariencia; capas de los tipos compuestos; material por elemento, **por cara** (`Face.m_renderStyleId`) y por subcategoría (`GStyleElem`) | colores sin oráculo (las exportaciones son «slim»); a la vista, el vidrio y los marcos |
| 3 | **geometría** | B-rep teselado (plano, cilindro, cono, reglada, de revolución, desplazada; tres niveles de detalle), cerrado y orientado; ejemplares como referencias a la malla de su tipo | cada punto guardado de cada arista da el mismo punto por sus dos caras: 346 000 costuras en cinco proyectos, ninguna a más de 0,001 ft; pares de triángulos vecinos al revés: 110 de 789 505 en `rac_basic` (antes 19 727 de 219 762); fotos |
| 3 | **escena** | lo que se dibuja, por elemento: clase IFC, nombre, familia, tipo, categoría, nivel, GlobalId y la malla en metros partida por material con su color; también de una familia | a la vista, contra las miniaturas y los modelos conocidos |
| 3 | **IFC4** | estructura espacial, productos con geometría (tipos como `IfcRepresentationMap`, un conjunto de caras por material con su estilo), propiedades, materiales | releído con lector-ifc: los mismos elementos que la escena (475 de 475 en `rac_basic`, 13 624 en Core Interior), con sus colores |
## Rendimiento

Medido el 10-nov-2026 en un contenedor Linux x86_64 compartido (`--release`), un proceso por medida, la mejor de 3;
memoria = pico del proceso (`VmHWM`). «Antes» es la versión del 9-nov (la que dibujaba mal lo de «Verificación»).

| Archivo | Hilos | Modelo | Geometría (`Medio`) | Triángulos | Pico | Antes (geometría · triángulos · pico) |
|---|---:|---:|---:|---:|---:|---|
| `2024_Core_Interior.rvt` (34 MB, 27 058 elementos) | 1 | 1,58 s | 2,89 s | 327 359 | 303 MB | 2,47 s · 329 465 · 290 MB |
| | 2 | 0,81 s | 1,62 s | | 439 MB | 1,46 s · · 518 MB |
| `rac_basic` 2024 (20 MB, 8 288 elementos) | 1 | 0,54 s | 0,94 s | 425 372 | 174 MB | 0,55 s · 127 740 · 174 MB |
| `rst_basic` 2023 (6 MB) | 1 | 0,35 s | 0,20 s | 23 441 | 79 MB | 0,19 s · 27 852 · 77 MB |
| `RE1-Architecture` (6,6 MB) | 1 | 0,19 s | 0,16 s | 19 692 | 68 MB | 0,14 s · 13 735 · 67 MB |

(Triángulos sin repetir los de cada tipo de familia.) La geometría tarda algo más porque ahora hace más: comparte
los puntos de cada arista, cose, orienta y tesela las superficies de revolución, que antes salían planas (de ahí los
triángulos de más en `rac_basic`: ocho rieles de focos y dos depósitos). Abrir sigue leyendo solo la cabecera y los
flujos chicos (0,2 ms y 2,5 MB con el proyecto de 34 MB).

La escena entera (`Revit::escena`, modelo + geometría + armar las piezas), con 2 hilos:

| Archivo | `Bajo` | `Medio` | `Alto` |
|---|---:|---:|---:|
| `2024_Core_Interior.rvt` | 2,6 s · 359 362 triángulos | 2,6 s · 399 344 | 3,0 s · 1 170 216 |
| `rac_basic` 2024 | 1,4 s · 367 791 | 1,7 s · 629 343 | 6,0 s · 4 864 145 |
| `RE1-Plumbing` | 0,20 s · 19 210 | 0,23 s · 37 374 | 0,35 s · 159 070 |

(Aquí cada ejemplar cuenta los triángulos de su tipo.) `a_ifc` del proyecto de 34 MB: 4,5 s con un hilo y 329 MB,
21 MB de texto (antes 31 MB: los vértices se comparten).

**Optimizaciones del 10-nov-2026** (medidas en el sintetico `modelo_sintetico_n(20000, 4)`, contenedor de 4
nucleos; las tablas de arriba son de antes): `dibujar` 463 -> 250 ms y `a_ifc` 492 -> 285 ms (cada particion se
descomprime, se recorre y se lee una sola vez para el modelo y la geometria), peticiones de memoria del modelo
373 k -> 292 k (planos compartidos, sin clonar tipos, dispersion rapida), y las orejas ya no son cubicas (lista
enlazada y memoria de lo que impedia cada oreja; los mismos triangulos). Con `paralelo`, los hilos que sobran
leen dentro de la particion. La salida (modelo, geometria, escena, IFC) es la misma.

El camino directo frente al del IFC (de `.rvt` a mallas listas, 2 hilos): `rac_basic`, **1,4 s y 174 MB** con la
escena (`Bajo`) frente a 2,2 s y 253 MB escribiendo el IFC (21 MB de texto) y releyéndolo con lector-ifc;
Core Interior, 2,8 s y 435 MB frente a 3,1 s y 439 MB. Los dos dan los mismos elementos, niveles, nombres y
colores; el IFC lleva además los parámetros como propiedades.

**Memoria, 11-nov-2026** (un hilo, pico del proceso convirtiendo a PX3D con `convertir-plano --3d` de
`herramientas/pixpin-cad-android`, que es lo que hace el teléfono; «antes» es el 10-nov):

| Archivo | Antes | Ahora |
|---|---:|---:|
| Proyecto de estructuras de 27 MB (una partición de 127 MB, 942 vigas) | 250 MB · 2,3 s | **124 MB · 1,4 s** |
| `2024_Core_Interior.rvt` (34 MB) | 302 MB · 4,2 s | 252 MB · 4,0 s |
| `rac_basic` 2024 (20 MB) | 169 MB · 1,5 s | 65 MB · 0,9 s |
| `RE1-Electrical` (13 MB) | 130 MB · 1,0 s | 48 MB · 0,3 s |
| `rst_basic` 2023 (6 MB) | 77 MB · 0,6 s | 59 MB · 0,5 s |

De dónde sale: (1) de cada partición se descomprime solo el documento del archivo (`Revit::inflar_documento`): detrás
van los de las familias cargadas, que nadie lee y que son la mitad de los bytes (796 → 382 MB en las 22 muestras);
(2) las colas de página se quitan sobre el mismo búfer y lo descomprimido se aparta de entrada, sin mudanzas; (3) un
bloque grande de bytes (una imagen incrustada) es `Valor::Bytes` y no una lista con un `Valor` por byte (una imagen de
2 MB eran 60 MB); (4) un `Valor` son 24 bytes y un `Objeto` 32 (antes 32 y 40). La salida es la misma, y **la misma en
cada lectura** (antes, afinar y refinar las caras curvas recorría un mapa de `std` y los triángulos cambiaban de una
corrida a otra; ahora x86_64, arm64 y armv7 dan el mismo búfer byte a byte, con uno o dos hilos).

Lo que queda (Core Interior): el grafo en memoria de sus tres elementos gigantes (registros de 13 a 16 MB, medio millón
de objetos cada uno).

**Dónde se va la memoria** (medido con massif en `2024_Core_Interior`, un hilo, el 10-nov): la partición más grande
descomprimida (99 MB de 17 MB guardados) y, encima, el grafo en memoria del elemento más grande mientras se tesela
(unos 170 MB: un millón de objetos chicos, cada uno con sus listas). Leer el modelo y la geometría en una sola
pasada se probó y es peor (473 MB frente a 303, y no más rápido: el tiempo se va en leer los objetos, no en
descomprimir). Bajarlo de verdad pide guardar los objetos de un elemento en un solo bloque y recorrer la partición
por tramos; no está hecho. `Limites::hilos` cambia memoria por tiempo (cada hilo tiene una partición descomprimida).

## La API en Rust

```rust
let rvt = lector_rvt::Revit::abrir_archivo("obra.rvt".as_ref())?;   // o Revit::abrir_bytes(vec)
let i = rvt.info();
println!("Revit {} ({:?}), compartido: {:?}", i.version, i.build, i.compartido);
if let Some(m) = rvt.miniatura()? { std::fs::write("mini.png", &m.png)?; }
// el modelo (una pasada por las particiones):
let m = rvt.modelo()?;
for e in m.elementos.iter().filter(|e| e.categoria_nombre.as_deref() == Some("OST_Doors") && !e.es_tipo) {
    let tipo = e.tipo.and_then(|t| m.nombre(t));
    let nivel = e.nivel.and_then(|n| m.nombre(n));
    println!("{} {:?} en {:?}, anfitrion {:?}, {} parametros", e.id, tipo, nivel, e.anfitrion, e.parametros.len());
}
// la planta de un elemento (las vigas no guardan nivel; los niveles del acero no son plantas):
let planta = m.elementos.first().and_then(|e| m.planta_de(e, || None));
// lo que se dibuja, listo para un visor (ver «La escena» abajo):
let escena = rvt.escena(lector_rvt::geometria::Detalle::Bajo)?;
// la geometria: la malla de cada elemento y los ejemplares de familia sin duplicar
let g = rvt.geometria(lector_rvt::geometria::Detalle::Medio)?;
let malla = g.mundo(20810);                                   // ya colocada, en pies; malla.por_material()
let bufer = lector_rvt::geometria::buffer::serializar(&g, &|_| true);   // LRVM, para dibujar
// IFC4
let (ifc, resumen) = rvt.a_ifc(lector_rvt::geometria::Detalle::Medio)?;
// el grafo de un elemento, objeto por objeto, con los nombres de los campos
let registros = rvt.registros_de(20810)?;
```

`Revit` es `Send + Sync`. Con la feature `paralelo` (sin efecto en Wasm), el modelo y la geometría leen varias
particiones a la vez (`Limites::hilos`, 2 por defecto).

### La escena: el camino directo para un visor

`Revit::escena(detalle)` (o `Revit::dibujar(detalle, |elemento| …)`, que los entrega de a uno) da lo que se dibuja
sin pasar por un IFC de texto:

```rust
let escena = rvt.escena(lector_rvt::geometria::Detalle::Bajo)?;
for n in &escena.niveles { /* n.nombre, n.cota (m), n.global_id */ }
for e in &escena.elementos {
    // e.clase_ifc («IfcWall»), e.nombre («Familia:Tipo:Id»), e.familia, e.tipo, e.categoria («OST_Walls»),
    // e.nivel (índice en escena.niveles), e.global_id (el mismo que en el IFC), e.id (ElementId)
    for p in &e.piezas {
        // p.posiciones: [f32; 3] en METROS · p.indices: triángulos antihorarios vistos desde fuera
        // p.color: RGBA (el del material de la cara, con su transparencia) · p.material: su ElementId
    }
    let aristas = e.aristas(30.0);   // pares de puntos: pliegues, bordes y límites entre materiales, sin repetir
}
```

- Sale lo que es obra. **No** sale lo que Revit no enseña en una vista 3D: las caras de referencia de muros y
  suelos, lo que una familia dibuja solo en planta o en alzado, las formas de detalle bajo o medio, la fuente de
  luz de las luminarias, las masas, el modelo analítico, las piezas (`Parts`), los huecos, las cajas de sección ni
  lo que es de una vista. Las habitaciones tampoco (son volúmenes de aire).
- De una familia (`.rfa`) salen sus formas, con la clase de su categoría.
- Los colores: el material de cada cara; si no trae, el de la subcategoría de su sólido; si tampoco, el primer
  material del elemento; y si no hay, el de su clase (la misma paleta que lector-ifc).
- `Detalle::Bajo` (curvas cada 22,5°) es el de un teléfono; `Medio`, 15°; `Alto`, 5°. Las piezas chicas de doble
  curvatura (un cordón, un canto redondeado) se parten según su flecha (3, 1 y 0,3 mm), no por ángulo.
- Los parámetros, las vistas y lo demás siguen en `Revit::modelo()`.

## La API en C

Todo está en `include/lector_rvt.h`:

| Función | Qué hace |
|---|---|
| `lrvt_version()` | «0.1.0» |
| `lrvt_open_bytes(data, len, &err)` / `lrvt_open_path(path, &err)` | abre (NULL si falla; `err.code` = `LRVT_ERR_*`, `err.message` en español). `lrvt_open_path` no carga el archivo entero y no existe en Wasm |
| `lrvt_free(doc)` | libera |
| `lrvt_error_message()` | el último error del hilo |
| `lrvt_revit_version`, `lrvt_is_workshared`, `lrvt_is_family` | lo más pedido, sin JSON |
| `lrvt_json(doc, LRVT_JSON_*)` + `lrvt_string_free(s)` | `RESUMEN` (nivel 1, barato), `PARTICIONES`, `ELEMENTOS`, `NIVELES`, `ESQUEMA`, `SUBPROYECTOS`, `MODELO` (el modelo entero; se arma una vez por documento) |
| `lrvt_element_json(doc, id)` | los registros de un elemento leídos con el esquema (clase, campos por nombre, referencias) |
| `lrvt_scene_buffer(doc, LRVT_DETALLE_*, &len)` + `lrvt_bytes_free` | **la escena** en el búfer binario `LRVE` (formato en la cabecera): cada elemento que se dibuja con su clase IFC, nombre, nivel y su malla en metros partida por material con su color |
| `lrvt_mesh_buffer(doc, LRVT_DETALLE_*, &len)` + `lrvt_bytes_free` | las mallas crudas en el búfer `LRVM`: cada tipo una vez y sus ejemplares con su matriz (en pies, sin materiales ni filtro de lo que es obra) |
| `lrvt_ifc(doc, LRVT_DETALLE_*)` + `lrvt_string_free` | el IFC4 |
| `lrvt_preview_png(doc, &data, &len, &w, &h)` | el PNG (del documento: vale hasta `lrvt_free`) |
| `lrvt_inflate_stream(doc, "Partitions/46", &len)` + `lrvt_bytes_free(p, len)` | un flujo descomprimido |
| `lrvt_alloc` / `lrvt_dealloc` | para pasar bytes desde JavaScript |
| `lrvt_error_size()` | `sizeof(LrvtError)` de Rust, para validar enlaces |

Un Revit anterior a 2016 abre (versión, proyecto, miniatura) pero su modelo da `LRVT_ERR_VERSION` (11).
Ningún pánico cruza la frontera (vuelve como `LRVT_ERR_INTERNO`). El JSON es el `serde` del modelo, con claves en
español: `{"tipo":"Familia","info":{"version":2024,"build":"20230308_1635(x64)","compartido":false,…},
"familia":{"titulo":"racbasicsamplefamily","omniclass":"23.40.20.14.17","categoria_revit":"Furniture",…},
"miniatura":{"ancho":128,"alto":128,…},"particiones":[…],"flujos":[…]}`.

```c
#include "lector_rvt.h"
LrvtError err;
LrvtDoc *d = lrvt_open_path("obra.rvt", &err);
if (!d) { fprintf(stderr, "%s\n", err.message); return 1; }
printf("Revit %d\n", lrvt_revit_version(d));
const uint8_t *png; size_t n;
if (lrvt_preview_png(d, &png, &n, NULL, NULL) == 1) fwrite(png, 1, n, fopen("mini.png", "wb"));
char *j = lrvt_json(d, LRVT_JSON_NIVELES); puts(j); lrvt_string_free(j);
lrvt_free(d);
```

## Compilar

Con Rust 1.85 o más (el repo fija 1.97.1 en `rust-toolchain.toml`). En una máquina compartida: `-j 2` y
`CARGO_TARGET_DIR` fuera del repo.

```sh
cd librerias/lector-rvt
cargo fmt --check
cargo clippy -j 2 --all-targets -- -D warnings
cargo test -j 2
```

### Linux

```sh
cargo build --release -p lector-rvt-ffi
# target/release/liblector_rvt.so  y  liblector_rvt.a
cc app.c -Iinclude -Ltarget/release -llector_rvt                       # dinámica
cc app.c -Iinclude target/release/liblector_rvt.a -lpthread -ldl -lm   # estática
```

La prueba `cargo test -p lector-rvt-ffi --test prueba_c` compila `tests/c/prueba.c` contra la cabecera y la estática.

### Windows (DLL)

Con el toolchain MSVC:

```powershell
cargo build --release -p lector-rvt-ffi                                  # x86_64-pc-windows-msvc
cargo build --release -p lector-rvt-ffi --target aarch64-pc-windows-msvc # ARM64
# target\release\lector_rvt.dll (+ lector_rvt.dll.lib para C/C++)
```

Desde Linux se comprueba con `cargo check -p lector-rvt-ffi --target x86_64-pc-windows-msvc`. Desde PinDesk para
Windows no hace falta la DLL: `crates/pindesk-bim` usaría el crate `lector-rvt` directamente (ver
`docs/integracion.md`). C# (P/Invoke), por el JSON:

```csharp
static class Lrvt {
    const string Dll = "lector_rvt";
    [DllImport(Dll)] public static extern IntPtr lrvt_open_path([MarshalAs(UnmanagedType.LPUTF8Str)] string ruta, IntPtr err);
    [DllImport(Dll)] public static extern IntPtr lrvt_json(IntPtr doc, int que);
    [DllImport(Dll)] public static extern void lrvt_string_free(IntPtr s);
    [DllImport(Dll)] public static extern void lrvt_free(IntPtr doc);
    [DllImport(Dll)] public static extern IntPtr lrvt_error_message();
    public static string Resumen(string ruta) {
        IntPtr d = lrvt_open_path(ruta, IntPtr.Zero);
        if (d == IntPtr.Zero) throw new IOException(Marshal.PtrToStringUTF8(lrvt_error_message()));
        try { IntPtr j = lrvt_json(d, 0); try { return Marshal.PtrToStringUTF8(j)!; } finally { lrvt_string_free(j); } }
        finally { lrvt_free(d); }
    }
}
```

### macOS e iPad (XCFramework)

En una Mac con Xcode:

```sh
for t in aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim; do
  rustup target add $t; cargo build --release -p lector-rvt-ffi --target $t
done
mkdir -p build/macos build/include
lipo -create target/{aarch64,x86_64}-apple-darwin/release/liblector_rvt.a -output build/macos/liblector_rvt.a
cp include/lector_rvt.h build/include/
printf 'module LectorRvt {\n  header "lector_rvt.h"\n  export *\n}\n' > build/include/module.modulemap
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/liblector_rvt.a -headers build/include \
  -library target/aarch64-apple-ios-sim/release/liblector_rvt.a -headers build/include \
  -library build/macos/liblector_rvt.a -headers build/include \
  -output LectorRvt.xcframework
```

En Swift:

```swift
import LectorRvt
func miniatura(_ url: URL) -> Data? {
    var err = LrvtError()
    guard let d = lrvt_open_path(url.path, &err) else { return nil }
    defer { lrvt_free(d) }
    var p: UnsafePointer<UInt8>? = nil; var n = 0
    guard lrvt_preview_png(d, &p, &n, nil, nil) == 1, let p else { return nil }
    return Data(bytes: p, count: n)
}
```

La versión de Apple de PinDesk (`apple/`) también puede usar el crate en Rust directamente, como hace con
`pindesk-bim`.

### Android (JNI)

```sh
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018
./compilar-android.sh                 # arm64-v8a armeabi-v7a x86_64 (x86 si se pide)
# → libs/<abi>/liblector_rvt.so (1,1 MB en arm64-v8a, 0,8 MB en armeabi-v7a), sin símbolos, con el puente JNI y
#   páginas de 16 KB
```

En la app (no está hecho; ver `docs/integracion.md`): copiar `libs/*` a `app/src/main/jniLibs/` y declarar

```kotlin
package com.forge.pixpin.motor

object LectorRvtNativo {
    init { System.loadLibrary("lector_rvt") }
    /** que: 0 resumen, 1 particiones, 2 elementos, 3 niveles, 4 esquema, 5 subproyectos, 6 modelo. Lanza IOException. */
    @JvmStatic @Throws(java.io.IOException::class) external fun leerJsonRuta(ruta: String, que: Int): String
    @JvmStatic @Throws(java.io.IOException::class) external fun leerJson(bytes: ByteArray, que: Int): String
    /** El PNG de la miniatura, o null si el archivo no trae. */
    @JvmStatic @Throws(java.io.IOException::class) external fun miniaturaRuta(ruta: String): ByteArray?
    /** La escena lista para dibujar, en el búfer LRVE (detalle: 0 bajo, 1 medio, 2 alto). */
    @JvmStatic @Throws(java.io.IOException::class) external fun escenaRuta(ruta: String, detalle: Int): ByteArray
    /** El búfer de mallas crudas LRVM. */
    @JvmStatic @Throws(java.io.IOException::class) external fun mallaRuta(ruta: String, detalle: Int): ByteArray
    /** Escribe el IFC4 en `salida`. */
    @JvmStatic @Throws(java.io.IOException::class) external fun ifcRuta(ruta: String, salida: String, detalle: Int)
}
```

y en `proguard-rules.pro`: `-keep class com.forge.pixpin.motor.LectorRvtNativo { native <methods>; }`. Con
`leerJsonRuta` el archivo no pasa por el montón de Java.

### Web (Wasm)

```sh
rustup target add wasm32-unknown-unknown
cargo build --release -p lector-rvt-ffi --target wasm32-unknown-unknown
# target/wasm32-unknown-unknown/release/lector_rvt.wasm (~860 KB, sin importaciones)
```

```js
const { instance } = await WebAssembly.instantiateStreaming(fetch('lector_rvt.wasm'), {});
const lr = instance.exports, mem = () => new Uint8Array(lr.memory.buffer);
const cadena = (p) => { const m = mem(); let e = p; while (m[e]) e++; return new TextDecoder().decode(m.subarray(p, e)); };
function resumen(bytes /* Uint8Array */) {
  const p = lr.lrvt_alloc(bytes.length); mem().set(bytes, p);
  const d = lr.lrvt_open_bytes(p, bytes.length, 0); lr.lrvt_dealloc(p, bytes.length);
  if (!d) throw new Error(cadena(lr.lrvt_error_message()));
  try { const j = lr.lrvt_json(d, 0); try { return JSON.parse(cadena(j)); } finally { lr.lrvt_string_free(j); } }
  finally { lr.lrvt_free(d); }
}
```

Probado con Node 22 sobre las muestras (mismos resultados que la versión nativa).

## Robustez

La entrada se trata como hostil: cada número de sector se comprueba contra el archivo, las cadenas de la FAT y la mini
FAT no pueden dar vueltas, el árbol del directorio no repite nodos, y cada paso tiene tope (`Limites`: archivo,
flujos chicos, flujo guardado, miembro descomprimido, flujo descomprimido, entradas, elementos, hilos). El DEFLATE para
al pasar el tope. El XML no resuelve entidades externas ni DTD. El lector de objetos tiene topes de profundidad,
objetos, entradas de mapa y valores, y un largo imposible corta antes de reservar; un registro que falla deja lo leído
(lectura parcial) y nunca un pánico. La triangulación no puede ciclar.

Pruebas: dos Revit sintéticos armados por las propias pruebas (`src/sintetico.rs`: una familia y un proyecto 2024 con
esquema, cabeceras, cuerpos y gráfico), una prueba de punta a punta (grafo, modelo, geometría, búfer, IFC y la API en
C), y mutaciones: 4000 del archivo entero, 1500 del proyecto sintético por modelo, geometría e IFC, 1500 de la partición
y el esquema descomprimidos, y 1200 de los flujos y de entradas al azar para cada lector. Ninguna entra en pánico. Con
muestras reales:

```sh
LECTOR_RVT_CARPETA=/ruta/a/muestras cargo test --release -p lector-rvt -- --ignored carpeta
```

corre `carpeta_de_muestras` (todo, también el modelo, la geometría y el IFC, sobre cada archivo) y
`carpeta_mutaciones` (200 mutaciones de cada archivo de menos de 4 MB, también por el modelo, la geometría y el IFC).
Sobre los 40 archivos del corpus: todo pasa.

## Límites

- **Almacenamiento extensible:** sus entidades se nombran por GUID con un esquema del documento; no se leen (el 0,003 %
  de los objetos). El elemento que las lleva sale con sus campos propios (lectura parcial).
- **Nombres:** los parámetros integrados (`BuiltInParameter`) y las categorías integradas no guardan su nombre en el
  archivo: salen los de las tablas comprobadas (`parametros::INTEGRADOS`, `elementos::categorias`); los demás, con su
  número.
- **Versiones:** el modelo, de 2016 a 2027. De un Revit anterior (probado con una familia de 2013) se lee el nivel 1
  (versión, proyecto, familia, miniatura); el modelo da `Error::VersionNoSoportada`: sus registros se guardan de otra
  forma (el esquema no tiene `ElementHeader`) y no hay muestras para medirla.
- **Geometría:** las mallas guardadas (`GPolyMesh`: la topografía clásica, las siluetas RPC, DirectShape) se leen
  desde el 13-nov-2026; no se leen las superficies Hermite/NURBS ni las regladas con un perfil que no sea recta o arco (sus caras se arman, planas, con los puntos de
  las caras vecinas). De las condiciones de los `GFilter` se entienden la dirección de la vista, el corte y el nivel
  de detalle; las demás no esconden nada. Los cortes de las uniones no se aplican (18 pilares de Core Interior salen
  enteros donde Revit los recorta). Las aristas traen puntos, no curvas: la precisión de un arco es la de los puntos
  que guardó Revit, densificados según el detalle. Quedan bordes sueltos donde una cara vecina no se pudo evaluar.
- **Lo que no es obra** se decide por la clase del esquema y por la categoría (ver `ifc::exportable`): una categoría
  integrada que no está en la tabla sale como `IfcBuildingElementProxy`.
- **Memoria:** el modelo y la geometría leen cada partición entera descomprimida y arman el grafo de cada elemento
  en memoria; el pico lo marcan la partición más grande y el elemento más grande (ver «Rendimiento»). En un teléfono,
  `Limites::hilos = 1`.
- **Subproyectos:** los nombres sí; el de cada elemento no está medido (el corpus no tiene modelos de trabajo
  compartido).
- **Vistas:** sin rangos de vista, filtros ni sustituciones gráficas; el recorte es la caja del `Viewer`.
- **IFC:** sin tipos IFC (`IfcWallType`…), sin aberturas ni capas de material (`IfcMaterialLayerSet`): el material va
  asociado al elemento y el color, por estilo, a cada conjunto de caras; GlobalId propios (deterministas), no los de
  Revit. Los parámetros van en un `IfcPropertySet` «Revit» por elemento.
- **Escritura:** no; solo lectura.
- **Corpus:** 40 archivos públicos (ver `verificacion/README.md`); los 2016-2022 se miden contra la lectura de 2024 del
  mismo modelo y por las cajas de su cabecera, no contra una exportación de Revit.

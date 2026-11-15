# lector-cad

Lector propio de planos **DWG** (R13/R14, 2000, 2004, 2007, 2010, 2013 y 2018+) y **DXF** (ASCII y binario, de R12
a 2018+) en Rust, sin `unsafe` en el nucleo y sin dependencias. Sirve en Windows, macOS, iPad/iPhone, Linux,
Android y la web (Wasm) con la misma API en C. Escrito desde cero a partir de la *Open Design Specification for .dwg
files* de la Open Design Alliance y la *DXF Reference* de Autodesk (ver `docs/formato-dwg.md`). Propietaria, todos
los derechos reservados (ver `LICENSE`).

```
crates/lector-cad       el nucleo: lector_cad::leer(bytes, &opciones) -> Dibujo; cajas, teselado, niveles de detalle,
                        formato de MTEXT y exportar a DXF R12
crates/lector-cad-ffi   la API en C (cdylib + staticlib «lector_cad») y, con la feature `jni`, el puente Android
crates/lcad-dump        herramienta de linea de comandos (volcado, comparacion con un oraculo, tiempos, memoria)
include/lector_cad.h    la cabecera C (a mano; una prueba la compila y compara los sizeof con Rust)
docs/formato-dwg.md     notas del formato, con lo que los ficheros reales hacen distinto de la especificacion
docs/formato-acis.md    notas de ACIS (SAT, SAB y el almacen AcDs de 2013+) y como se teselan los solidos
docs/integracion.md     como paso PinDesk Windows (crates/pindesk-cad, ya cambiado; tambien su visor 3D) y que le falta a Android
verificacion/           como se comparo con opencadcodec (oraculo fuera de la libreria) y los resultados
compilar-android.sh     libs/<abi>/liblector_cad.so para la app
.cargo/config.toml      enlazadores del NDK (por nombre, sin rutas de esta maquina)
```

Es su propio espacio de trabajo de Cargo: el `Cargo.toml` de la raiz de PinDesk lo excluye (`exclude = ["apple",
"librerias"]`). `crates/pindesk-cad` (el visor de planos de Windows) usa el crate `lector-cad` por ruta.

## Que lee

| | |
|---|---|
| Formatos | DWG AC1012, AC1014, AC1015, AC1018, AC1021, AC1024, AC1027, AC1032; DXF ASCII y binario R12-2018+ |
| Cabecera | `$INSUNITS`, `$EXTMIN/$EXTMAX` (modelo y papel), `$LIMMIN/$LIMMAX`, `$INSBASE`, `$LTSCALE`, `$TEXTSIZE`, `$DIMSCALE`, `$DIMASZ`, `$ANGBASE/$ANGDIR`, `$PDMODE/$PDSIZE`, `$MEASUREMENT`, `$TILEMODE`, pagina de codigos |
| Tablas | capas (color ACI o verdadero, tipo de linea, encendida, congelada, bloqueada, imprimible, grosor), tipos de linea (trazos), estilos de texto (fichero SHX/TTF, fuente grande, familia TrueType) |
| Bloques | definiciones con punto base, anonimos (`*U`, `*D`... numerados), xref; INSERT y MINSERT (filas y columnas) con atributos, anidados |
| Entidades | LINE, POINT, CIRCLE, ARC, ELLIPSE, LWPOLYLINE y POLYLINE 2D/3D con bultos y anchos, mallas de caras y M x N, SPLINE (polos, nudos, pesos, puntos de ajuste), TEXT, MTEXT, ATTRIB/ATTDEF, DIMENSION (las siete, ARC_DIMENSION y LARGE_RADIAL_DIMENSION, con su bloque anonimo), HATCH (contornos de rectas, arcos, elipses, splines y polilineas; solido, patron con sus lineas, degradado), SOLID, TRACE, 3DFACE, LEADER, MULTILEADER (lineas, texto o bloque), VIEWPORT, IMAGE (con la ruta del IMAGEDEF), RAY, XLINE |
| 3D | REGION, 3DSOLID, BODY y las superficies (PLANESURFACE, EXTRUDEDSURFACE, LOFTEDSURFACE, REVOLVEDSURFACE, SWEPTSURFACE, NURBSURFACE) con su modelo ACIS (SAT desde ACIS 1.x de R13/R14 hasta 2007, SAB de 2010 y de AcDs en 2013+, tambien el «ASM BinaryFile4» de 2018+, y lo mismo en DXF); MESH con sus pliegues (tambien los de fraccion); el espesor y la extrusion de LINE, POINT, CIRCLE, ARC, polilineas y SOLID; atributos de varias lineas de 2018+ (su MTEXT) |
| MPOLYGON | en DXF y en DWG, como HATCH (`Forma::Sombreado`): relleno solido con huecos, bultos y patron |
| Lo demas | `Forma::Desconocida` con su nombre DXF y, si lo trae, su dibujo de reserva (proxy graphics) en bruto |
| Presentaciones | LAYOUT con su bloque de papel, limites y extension |
| Colores | ACI (paleta estandar) y color verdadero; transparencia |

Para pintar: `Bloque::cajas` / `Bloque::caja(i)` (la caja de cada entidad, la de los INSERT a partir de la de su
bloque; con `Opciones { cajas: true, .. }`, que ya no es lo de por defecto: el teselado se la calcula si le falta),
`teselar::teselar` (polilineas y poligonos de relleno ya troceados con una tolerancia, bloques desplegados, capa y
color heredados, sombreados rayados con su patron, presentaciones con lo que se ve por cada ventana; los circulos y
arcos troceados tambien segun su radio, para que sigan redondos al acercarse; las polilineas anchas como bandas
rellenas unidas en inglete; los tipos de linea a rayas si se pide; los solidos y MESH en alambre) y
`teselar::Niveles` + `teselar::Detalle` (versiones mas ligeras y que pintar segun el tamano en pixeles, quieto o
mientras se arrastra, como `CalidadDelPlano` de Android v0.186). `mtext::parrafos` da los trozos con formato de un
MTEXT y `escribir::a_dxf_r12` el plano como DXF R12.

**En 3D** hay una sola implementacion, `tres_d` (la otra, `solidos` con su bufer «LCM3», de la rama
`claude/lector-cad-3d`, se retiro en nov-2026 tras comparar las dos: ver `verificacion/README.md`).
`tres_d::malla_de_entidad(&entidad, &opciones)` da la malla de **una** entidad en sus coordenadas (las de su bloque,
sin desplegar INSERT), para quien recorre el plano por su cuenta; `tres_d::modelo` da una malla por entidad (solidos ACIS teselados con sus caras recortadas, MESH
suavizados, mallas de caras, 3DFACE y lo que tiene espesor) agrupadas en bloques con ejemplares (INSERT y MINSERT
con su transformacion 3D completa), capa y color resueltos, la caja del modelo y las unidades; con niveles de detalle
0-3. `tres_d::empaquetar` lo pasa al bufer binario «LC3D» (como el «LRVM» de lector-rvt) y `lcad-dump 3d` lo exporta
a OBJ o glTF. Las 3D estan en `Entidad::tres_d` (`Geom3d::Acis`, `Geom3d::Subd`, `Geom3d::Espesor`); en 2D esas
entidades siguen como `Forma::Desconocida`, como antes.

Todo fichero se trata como no confiable: cada lectura comprueba sus limites, los tamanos que declara el fichero se
acotan con `Limites` (tamano, memoria descomprimida, objetos, vertices, profundidad) y un plano roto da un
`Error` con un mensaje en espanol, nunca un panico. Un plano con contrasena da `Error::Cifrado`; una version que no
se lee, `Error::VersionNoSoportada`. Si algunos objetos de un DWG no se entienden, se saltan y quedan en
`Dibujo::avisos`.

```rust
let datos = std::fs::read("plano.dwg")?;
let d = lector_cad::leer(&datos, &lector_cad::Opciones::default())?;
for e in d.modelo() {
    println!("{} en {} {:?}", e.tipo(), d.capa_de(e).nombre, d.nombre_tipo_linea(e.tipo_linea));
}
let fino = lector_cad::teselar::teselar(&d, &Default::default());
let niveles = lector_cad::teselar::Niveles::nuevo(fino, 4);
// En 3D: mallas por entidad, bloques con ejemplares, la caja y el bufer LC3D.
let m3 = lector_cad::tres_d::modelo(&d, &lector_cad::tres_d::Opciones3d::nivel(2));
let bufer = lector_cad::tres_d::empaquetar(&m3);
```

## La API en C

Todo esta en `include/lector_cad.h`. En resumen:

| Funcion | Que hace |
|---|---|
| `lc_version()` | «0.1.0» |
| `lc_open_bytes(data, len, &err)` / `lc_open_path(path, &err)` | abre (NULL si falla; `err.code` = `LC_ERR_*`, `err.message` en espanol). `lc_open_path` no existe en Wasm |
| `lc_free(p)`, `lc_error_message()` | libera; el ultimo error del hilo |
| `lc_info(p, &out)` | formato, version, `$INSUNITS`, extension, cuentas, el indice del espacio modelo |
| `lc_layer_get`, `lc_linetype_get`, `lc_style_get`, `lc_block_get`, `lc_block_index`, `lc_layout_get`, `lc_warning` | tablas, bloques, presentaciones y avisos |
| `lc_entity_get(p, bloque, i, &out)`, `lc_entity_json(p, bloque, i)` | tipo, handle, capa, color, grosor y caja de cada entidad; su geometria completa en JSON |
| `lc_to_json(p)`, `lc_to_dxf(p)` + `lc_string_free(s)` | todo el modelo en JSON (claves en espanol); el plano como DXF R12 |
| `lc_tessellate(p, &opts, &err)`, `lc_mesh_free(m)` | el teselado (opciones: tolerancia, presentacion, capas ocultas, rayar patrones, tipos de linea a rayas, sin alambre 3D, sin unir trazos, tope de puntos) |
| `lc_mesh_polyline_count/get`, `lc_mesh_text_count/get`, `lc_mesh_bounds`, `lc_mesh_point_count`, `lc_mesh_tolerance` | las polilineas (capa, color, grosor, clase, cerrada, rellena, puntos x,y) y los textos colocados |
| `lc_mesh_simplified(m, tol)` | nivel de detalle: otra version mas ligera |
| `lc_mesh_visible(m, min, max, px_por_unidad, moviendo, nivel, out, cap)` | los indices de lo que se pinta en una vista |
| `lc_mesh_pack(m, &len)` + `lc_buffer_free` | el teselado en un bufer «LCM1» (f32 respecto al origen, para Kotlin o JavaScript) |
| `lc_model3d(p, &opts, &err)`, `lc_model3d_free` | el modelo 3D (opciones: nivel 0-3, suavizado de los MESH, tolerancias, tope de triangulos) |
| `lc_model3d_info`, `lc_model3d_mesh_get`, `lc_model3d_placed_get` | resumen (cuentas, caja, metros por unidad, caras ACIS exactas/aproximadas), cada malla (f64 x, y, z, normales, indices) y cada parte ya colocada en el mundo (malla, capa, color, matriz 3x4) |
| `lc_entity_mesh3d(p, bloque, i, &opts, &err)`, `lc_entity_mesh3d_get`, `lc_entity_mesh3d_free` | la malla 3D de **una** entidad en sus coordenadas, sin desplegar INSERT (NULL y `LC_OK` si no tiene nada 3D) |
| `lc_model3d_pack(m, &len)` | el modelo 3D en un bufer «LC3D» (formato en la cabecera) |
| `lc_struct_size(LC_STRUCT_*)` | `sizeof` del lado de Rust, para validar enlaces en otros lenguajes |

Convenciones: las cadenas son UTF-8 con NUL final, **propiedad del plano** (no se liberan; valen hasta `lc_free`);
NULL = sin valor; angulos en radianes; coordenadas en unidades del plano. Un plano abierto es de solo lectura y se
puede leer desde varios hilos. Ningun panico cruza la frontera (`LC_ERR_PANIC`).

```c
#include "lector_cad.h"
LcError err;
LcDrawing *p = lc_open_path("planta.dwg", &err);
if (!p) { fprintf(stderr, "%s\n", err.message); return 1; }
LcInfo info; lc_info(p, &info);
LcMesh *m = lc_tessellate(p, NULL, &err);
LcPolyline pl;
for (size_t i = 0; lc_mesh_polyline_get(m, i, &pl); i++)
    dibujar(pl.points, pl.point_count, pl.color, pl.closed, pl.filled);
lc_mesh_free(m);
lc_free(p);
```

## Compilar

Con Rust >= 1.80 (`rustup`). En una maquina compartida conviene `-j 2` y `CARGO_TARGET_DIR` fuera del repo.

### Linux

```sh
cargo build --release -p lector-cad-ffi
# target/release/liblector_cad.so (unos 1,4 MB sin simbolos, con el 3D) y liblector_cad.a
cc app.c -Iinclude -Ltarget/release -llector_cad                         # dinamica
cc app.c -Iinclude target/release/liblector_cad.a -lpthread -ldl -lm     # estatica
```

Pruebas: `cargo test` (incluye miles de planos rotos a proposito y un programa en C contra la cabecera);
`cargo bench -p lector-cad` para los tiempos.

### Windows (DLL)

En Windows, con el toolchain MSVC:

```powershell
cargo build --release -p lector-cad-ffi                   # x86_64-pc-windows-msvc
rustup target add aarch64-pc-windows-msvc; cargo build --release -p lector-cad-ffi --target aarch64-pc-windows-msvc
# target\release\lector_cad.dll (+ lector_cad.dll.lib para enlazar desde C/C++)
```

Desde Rust (PinDesk) no hace falta la DLL: se usa el crate `lector-cad` como dependencia por ruta (ver
`docs/integracion.md`). Desde C# (.NET 6+), por la via del JSON:

```csharp
[DllImport("lector_cad", CallingConvention = CallingConvention.Cdecl)]
static extern IntPtr lc_open_bytes(byte[] data, UIntPtr len, IntPtr err);
[DllImport("lector_cad")] static extern IntPtr lc_to_json(IntPtr p);
[DllImport("lector_cad")] static extern void lc_string_free(IntPtr s);
[DllImport("lector_cad")] static extern void lc_free(IntPtr p);
[DllImport("lector_cad")] static extern IntPtr lc_error_message();
// ...
IntPtr p = lc_open_bytes(bytes, (UIntPtr)bytes.Length, IntPtr.Zero);
if (p == IntPtr.Zero) throw new IOException(Marshal.PtrToStringUTF8(lc_error_message()));
```

Para las estructuras (`LcLayer`...), `[StructLayout(LayoutKind.Sequential)]` en el orden de la cabecera y comprobar al
arrancar `Marshal.SizeOf<LcLayer>() == (int)lc_struct_size(2)`.

### macOS e iPadOS/iOS (XCFramework)

En una Mac con Xcode:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
for t in aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  cargo build --release -p lector-cad-ffi --target $t
done
mkdir -p build/macos build/ios-sim build/include
lipo -create target/{aarch64,x86_64}-apple-darwin/release/liblector_cad.a -output build/macos/liblector_cad.a
lipo -create target/aarch64-apple-ios-sim/release/liblector_cad.a target/x86_64-apple-ios/release/liblector_cad.a \
     -output build/ios-sim/liblector_cad.a
cp include/lector_cad.h build/include/
printf 'module LectorCad {\n  header "lector_cad.h"\n  export *\n}\n' > build/include/module.modulemap
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/liblector_cad.a -headers build/include \
  -library build/ios-sim/liblector_cad.a -headers build/include \
  -library build/macos/liblector_cad.a -headers build/include \
  -output LectorCad.xcframework
```

En Swift:

```swift
import LectorCad

func capas(de url: URL) throws -> [String] {
    let datos = try Data(contentsOf: url)
    var err = LcError()
    let p = datos.withUnsafeBytes { lc_open_bytes($0.bindMemory(to: UInt8.self).baseAddress, datos.count, &err) }
    guard let p else { throw NSError(domain: "LectorCad", code: Int(err.code),
                                     userInfo: [NSLocalizedDescriptionKey: String(cString: lc_error_message())]) }
    defer { lc_free(p) }
    var c = LcLayer()
    return (0...).lazy.prefix { lc_layer_get(p, $0, &c) == 1 }.map { _ in String(cString: c.name) }
}
```

La version de Apple de PinDesk (`apple/`) tiene su propio espacio de trabajo en Rust: puede usar el crate por ruta,
como Windows.

### Android (JNI)

```sh
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018
./compilar-android.sh                 # arm64-v8a armeabi-v7a x86_64 (y x86 si se pide)
# -> libs/<abi>/liblector_cad.so, sin simbolos, con el puente JNI y paginas de 16 KB
```

El guion agrega los objetivos con `rustup target add` si faltan, usa los `clang` del NDK con la API 24 (cambiar con
`ANDROID_API`) y deja la salida en `SALIDA` (por defecto `./libs`). En la app:

```kotlin
package com.forge.pixpin.motor

object LectorCadNativo {
    init { System.loadLibrary("lector_cad") }
    /** El plano en JSON (el modelo de lector-cad, claves en espanol). */
    @JvmStatic @Throws(java.io.IOException::class)
    external fun leerJson(bytes: ByteArray): String
    /** El plano troceado: el bufer «LCM1» (ver `empaquetar` en crates/lector-cad-ffi/src/lib.rs). */
    @JvmStatic @Throws(java.io.IOException::class)
    external fun teselar(bytes: ByteArray, tolerancia: Double, presentacion: String?): ByteArray
    /** El modelo 3D: el bufer «LC3D» (ver lector_cad.h); nivel 0-3. */
    @JvmStatic @Throws(java.io.IOException::class)
    external fun modelo3d(bytes: ByteArray, nivel: Int): ByteArray
}
```

Y en `proguard-rules.pro`: `-keep class com.forge.pixpin.motor.LectorCadNativo { native <methods>; }`.

### Web (Wasm)

```sh
rustup target add wasm32-unknown-unknown
cargo build --release -p lector-cad-ffi --target wasm32-unknown-unknown
# target/wasm32-unknown-unknown/release/lector_cad.wasm (alrededor de 1 MB con el 3D; no importa nada)
```

```js
const { instance } = await WebAssembly.instantiateStreaming(fetch('lector_cad.wasm'), {});
const lc = instance.exports;
const mem = () => new Uint8Array(lc.memory.buffer);
const cadena = (p) => { const m = mem(); let e = p; while (m[e]) e++; return new TextDecoder().decode(m.subarray(p, e)); };

function leerPlano(bytes /* Uint8Array */) {
  const datos = lc.lc_alloc(bytes.length);
  mem().set(bytes, datos);
  const h = lc.lc_open_bytes(datos, bytes.length, 0);
  lc.lc_dealloc(datos, bytes.length);
  if (!h) throw new Error(cadena(lc.lc_error_message()));
  try {
    const j = lc.lc_to_json(h);
    try { return JSON.parse(cadena(j)); } finally { lc.lc_string_free(j); }
  } finally { lc.lc_free(h); }
}
```

## Verificacion y rendimiento

Comparada con opencadcodec (como oraculo de caja negra, fuera de la libreria) sobre 190 planos: los de muestra de
Autodesk (2007 y 2010), los de las pruebas de opencadcodec (2013 y 2018) y todos ellos reescritos por opencadcodec en
cada version de DWG (R13-2018) y de DXF (ASCII y binario). Coinciden del 98,9 al 100 % por version en tipos de
entidad, el 100 % en capas, extension y propiedades de las capas (salvo el grosor en R13/R14, que no existe en esas
versiones), y del 99,4 al 100 % en geometria. Lee entre 1,2 y 10 veces mas rapido y con menos memoria (36 MB frente a
58 MB en el plano mas grande, 36 000 SOLID). Detalle en `verificacion/README.md`.

### Rendimiento (nov-2026)

Lo optimizado en la rama `opt-cad` (un commit por cambio; la salida es la misma: huellas del Dibujo en JSON, del
teselado, de los niveles y del 3D, y del PXCAD/PX3D del visor, en las muestras del repositorio, las de Autodesk y
planos sinteticos). Un portatil de 4 nucleos, mediana de varias pasadas, `Opciones::default()` (sin cajas):

| | antes | ahora |
|---|---|---|
| DXF de 200 000 entidades (62 MB), leer | 323 ms, 1,91 M reservas | 225 ms, 0,46 M |
| DWG 2018 de 200 000, leer | 495 ms | 345 ms (1 hilo), 255 ms (4) |
| DWG 2000 de 200 000, leer | 420 ms | 294 ms (1 hilo), 218 ms (4) |
| DWG 2000 de 1 M de entidades, leer | 2,47 s, pico 1,26 GB | 1,46 s (4 hilos), pico 0,77 GB |
| DXF de 1 M, el Dibujo en memoria | 834 MB | 661 MB |
| `Entidad` / `Forma` / vertice de LWPOLYLINE | 288 / 176 / 48 bytes | 136 / 80 / 16 bytes |
| 20 000 bloques y 200 000 INSERT: cajas / teselar | 19,3 s / 17,8 s | 0,30 s / 0,14 s |
| un bloque de 20 splines puesto 5 000 veces, teselar | 1667 ms | 247 ms |
| teselar el DXF de 200 000 (con cajas) | 771 ms, 303 MB | 579 ms, 246 MB |
| `Niveles::nuevo(.., 4)` del mismo | 273 ms, 4,1 M reservas | 114 ms, 0,36 M |

Lo que cambio: un indice de bloques por nombre (`IndiceBloques`) en vez de buscar uno a uno; el DXF sin cadenas de
mas (nombres prestados, capas por sus bytes, numeros sin `str::parse` cuando es exacto); en el DWG mapas de handles
con un hasher rapido, la entidad hecha al leer cada objeto (sin la lectura y la entidad vivas a la vez), el vector
de entidades que se queda como el del espacio modelo y los objetos leidos en hilos (`Opciones::hilos`); las formas
grandes en caja, las cajas aparte (`Bloque::cajas`), el tipo de linea por indice y los vertices apretados
(`Vertices`); De Boor sin pedir memoria y las splines de un bloque troceadas una vez; la tolerancia automatica sin
cajas (antes caia a 0,01); y el teselado en un solo vector de puntos con estilos por indice, que los niveles
comparten. El pico al teselar un plano grande sube algo (el vector de puntos crece doblando: 357 MB frente a 294 MB
en el de 200 000).

En 3D, los 129 3DSOLID de los planos de muestra de Autodesk con solidos (2010, SAB) salen **cerrados y bien
orientados**, igual leidos del DWG 2010, reescritos en R14-2018 (SAT, SAB en el DWG y en AcDs) y en DXF (SAT y
ACDSDATA); la caja del modelo coincide al decimal con las `$EXTMIN/$EXTMAX` que guardo AutoCAD en x e y en tres de
los cuatro planos (en las seis cifras en el del condominio) y los volumenes de primitivas conocidas con sus
formulas. De 0,4 a 0,6 millones de triangulos por segundo y nucleo en los solidos con B-splines (1,2 a 1,7 millones
con los cuatro nucleos de la maquina de pruebas, `Opciones3d::hilos`). Detalle, la comparacion de las dos
implementaciones 3D y lo optimizado en nov-2026, en `verificacion/README.md`.

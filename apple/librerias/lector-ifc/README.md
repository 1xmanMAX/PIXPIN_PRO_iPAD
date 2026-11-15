# lector-ifc

Lector de **IFC** (BIM) propio de PinDesk, en Rust: IFC2x3, IFC4 e IFC 4.3 en STEP (ISO 10303-21, `.ifc`) y
`.ifczip`. Sin dependencias en el núcleo y sin `unsafe`. Sirve en Windows, macOS, iOS/iPadOS, Linux, Android y la
web (Wasm). Licencia propietaria, como el resto del repositorio (ver `LICENSE` en la raíz).

```
crates/lector-ifc       el núcleo: Modelo::abrir(bytes) → estructura, propiedades, materiales y mallas
crates/lector-ifc-ffi   la API en C (cdylib + staticlib «lector_ifc»), el puente JNI (feature `jni`) y Wasm
crates/lifc-dump        herramienta de línea de comandos: volcado, tiempos, comparación con otro lector
include/lector_ifc.h    la cabecera C (a mano; una prueba la compila y compara los sizeof con Rust)
docs/formato-ifc.md     el formato, en nuestras palabras
docs/integracion.md     cómo pasan PinDesk Windows y Android a esta librería
verificacion/           cómo se comparó con ifc-lite y qué salió
herramientas/           el generador de la tabla de entidades (desde los esquemas EXPRESS de buildingSMART)
compilar-android.sh     libs/<abi>/liblector_ifc.so para la app
.cargo/config.toml      enlazadores del NDK (por nombre, sin rutas de esta máquina)
```

Es su propio espacio de trabajo: el `Cargo.toml` de la raíz del repositorio excluye `librerias/`. Todo se compila
desde esta carpeta.

## Qué lee

- **STEP**: cabecera, entidades con todos los tipos de valor, textos con sus escapes (`\X2\…\X0\`, `\X\`, `\S\`,
  UTF-8 directo), comentarios. Un índice de 12 bytes por entidad en una pasada (≈1–2,5 GB/s; en varios hilos a
  partir de 8 MB) y los atributos al pedirlos: un archivo de 500 MB no se decodifica entero.
- **Estructura espacial**: proyecto → sitio → edificio → plantas → espacios (y las `IfcFacility` de 4.3), lo que
  contiene cada uno, y la planta de cada elemento (también de las piezas de una escalera o un muro cortina).
- **Propiedades**: psets (valor simple, enumerado, lista, rango, tabla, referencia, complejas), cantidades
  (longitud, área, volumen, número, peso, tiempo, compuestas), los psets del tipo y el tipo del objeto.
- **Materiales**: simple, capas (con espesor), lista, constituyentes, perfiles; su color.
- **Colores**: `IfcStyledItem` (IFC2x3 e IFC4), color del material, `IfcIndexedColourMap` (un color por cara).
- **Geometría**, en triángulos con normales:
  - `IfcExtrudedAreaSolid` (y la ahusada, como recta) con todos los perfiles comunes: rectángulo, redondeado, hueco,
    círculo, círculo hueco, elipse, I, I asimétrica, L, U, C, T, Z, trapecio, arbitrario con y sin huecos,
    derivado, espejado, compuesto y de línea central;
  - curvas: polilínea, polilínea indexada con arcos, compuesta, recortada (círculo, elipse, recta), círculo,
    elipse, recta, B-spline (y racional);
  - `IfcRevolvedAreaSolid`, `IfcSweptDiskSolid` (con radio interior; sobre un círculo con sus parámetros),
    `IfcSurfaceCurveSweptAreaSolid`, `IfcFixedReferenceSweptAreaSolid`, `IfcDirectrixCurveSweptAreaSolid`;
  - `IfcFacetedBrep` (con huecos), `IfcShellBasedSurfaceModel`, `IfcFaceBasedSurfaceModel`,
    `IfcTriangulatedFaceSet`, `IfcPolygonalFaceSet`, `IfcTriangulatedIrregularNetwork`. Lo que viene ya en caras se
    **cose y se orienta**: se quitan los triángulos repetidos y sin área (Revit repite sólidos enteros), se cierran
    las juntas en T y las rajas entre caras vecinas que el exportador trianguló por separado, y cada pieza cerrada
    queda mirando afuera (`Resumen::triangulos_repetidos`, `Resumen::lados_cosidos`);
  - `IfcAdvancedBrep`: caras planas exactas, cilíndricas, B-spline (el parche entero); otras superficies por su
    contorno, con aviso;
  - `IfcMappedItem` como **instancias** de una malla compartida (también anidadas);
  - `IfcBooleanResult` / `IfcBooleanClippingResult` (resta, unión, intersección, con BSP) con
    `IfcHalfSpaceSolid`, `IfcBoxedHalfSpace` e `IfcPolygonalBoundedHalfSpace`;
  - `IfcCsgSolid` con bloque, cilindro, cono, esfera y pirámide;
  - huecos (`IfcRelVoidsElement`) restados a su elemento, **todos de una vez** (un muro con cincuenta ventanas no
    se parte en miles de trozos), también en elementos que pasan de `max_triangulos_csg` (se corta solo cerca de
    cada hueco);
  - colocaciones: cadenas de `IfcLocalPlacement`, `IfcAxis2Placement3D/2D`, `IfcGridPlacement` (el cruce de dos ejes
    de la rejilla, con sus desplazamientos) y la posición cartesiana de `IfcLinearPlacement` (4.3); unidades (mm,
    pies, grados…).
- Lo que no sabe dibujar lo cuenta por tipo en `Resumen::sin_soporte` y sigue.

Rendimiento y entrega:

- La geometría se entrega **elemento a elemento, planta por planta** de abajo arriba (`Modelo::geometria`), para
  que un visor enseñe el edificio mientras se lee; se puede parar (`geometria_hasta`).
- Con la feature `hilos` (por defecto) se triangula en todos los núcleos; el orden de entrega es el mismo que en un
  hilo. Sin ella (Wasm) va en uno.
- Las formas mapeadas se triangulan una vez y se comparten entre hilos.
- Con `Opciones::aristas` y `Opciones::en_el_mundo`, las aristas y las mallas en el mundo salen hechas de los
  hilos que triangulan (`GeometriaElemento::tomar_aristas`, `Instancia::tomar_mundo`); las de una forma compartida
  colocada sin deformar se calculan una vez por malla.
- Un muro caja con huecos caja que lo atraviesan se resta en 2D (`geom/huecos.rs`), sin booleanas.

Medido el 10-nov-2026 (contenedor Linux x86_64 de 4 nucleos compartido, `--release`; sinteticos de
`gen_ifc.py`: m500k = 496 701 entidades, 6 000 muros con hueco, 12 000 muebles mapeados, 3 000 b-reps):

| Caso | Antes | Ahora |
|---|---:|---:|
| m500k, geometria, 1 hilo | 762 ms | 264 ms |
| m500k, geometria, 4 hilos | 336 ms | 210 ms |
| m500k, 4 hilos con mundo y aristas (lo que pide `pindesk-bim`) | 1 095 ms (aristas 648 ms en el hilo que recibe) | 330 ms (aristas 10 ms) |
| m500k, peticiones de memoria | 7,24 M | 2,02 M |
| poligono convexo de 20 000 lados (bigloop) | 1 357 ms | 76 ms |
| estrella de 2 000 puntas | 559 ms | 257 ms |
| teselado de 40 MB, 1,24 M triangulos, pico del heap (4 hilos) | 214 MB | 128 MB |

Las sumas de las mallas, las mallas en el mundo y las aristas son las mismas que antes, salvo los muros con huecos
(otros triangulos, mismo volumen: ver la prueba de `geom/huecos.rs`).

Robustez (un archivo es un dato no confiable): ningún pánico (`catch_unwind` por elemento como última red, y la
prueba de mutaciones lo vigila), recursión acotada (listas anidadas, colocaciones, items, curvas), topes de
tamaño (`Limites`: bytes y entidades; `Opciones`: triángulos por elemento y por booleana), bucles sin
iteraciones abiertas, `.ifczip` con tope de salida.

## La API en Rust

```rust
use lector_ifc::{Modelo, Opciones};

let bytes = std::fs::read("obra.ifc")?;
let m = Modelo::abrir_archivo(&bytes)?;          // .ifc o .ifczip; sin copiar los bytes
println!("{} con {} entidades", m.esquema().nombre(), m.num_entidades());

let est = m.estructura();
for p in &est.plantas {
    println!("{} a {:.2} m", p.nombre, p.cota);
}
for c in m.propiedades(1234) {                    // el #id del archivo
    for p in &c.propiedades { println!("{}.{} = {:?}", c.nombre, p.nombre, p.valor); }
}
let resumen = m.geometria(&Opciones::default(), |g| {
    let tipo = g.tipo_ifc();                      // «IfcWallStandardCase» (g.tipo va en mayúsculas, como en el archivo)
    for i in &g.instancias {
        // i.malla: posiciones/normales f32 e indices; i.matriz: al mundo en metros (por columnas)
        // i.compartida + i.malla_id: subir la malla una vez y dibujarla en cada instancia
        let w = i.en_el_mundo();                  // o ya colocada: puntos f64 en metros, normales e índices
    }                                             //   (dados la vuelta si la matriz es un espejo)
    let aristas = g.aristas(30.0);                // las aristas del elemento: pares de puntos del mundo
});
println!("{} triangulos; sin soporte: {:?}", resumen.triangulos, resumen.sin_soporte);
```

`Modelo` es `Sync`: la estructura, las propiedades y la geometría se pueden pedir desde varios hilos.

Para un visor:

- **El nombre del tipo**: `GeometriaElemento::tipo_ifc()` (o `esquema::nombre_legible`) da `IfcWall`; no hace falta
  una tabla aparte.
- **La malla en el mundo**: `Instancia::en_el_mundo()`. Quien multiplique a mano tiene que dar la vuelta a los
  triángulos cuando el determinante de la matriz es negativo (una puerta de mano contraria).
- **Las aristas**: `GeometriaElemento::aristas(grados)` las calcula sobre el elemento entero con los vértices
  soldados por posición (pliegues de más de `grados`, bordes sueltos y el límite entre dos mallas). Calcularlas
  malla a malla repite la arista donde se tocan dos mallas del mismo elemento. Las mallas son de caras planas (cada
  cara con sus vértices): con 16 segmentos por vuelta o más (`segmentos_circulo`), un cilindro dobla menos de 30° por
  cara y no saca aristas en su superficie. Los tubos (`IfcSweptDiskSolid`: armaduras, barandas) van con 14 lados
  (`segmentos_tubo`; con 12 doblaban justo 30° y una armadura se llenaba de rayas).

## La API en C

Todo en `include/lector_ifc.h`:

| Función | Qué hace |
|---|---|
| `lifc_version()` | «0.1.0» |
| `lifc_open_bytes(data, len, &err)` / `lifc_open_path(path, &err)` | abre (NULL si falla; `err.code` = `LIFC_ERR_*`, `err.message` en español). `lifc_open_path` no existe en Wasm |
| `lifc_free(m)` | libera el modelo |
| `lifc_error_message()` | el último error del hilo |
| `lifc_info_json(m)` | cabecera, esquema, unidades, entidades por tipo |
| `lifc_spatial_json(m)` | el árbol espacial y las plantas |
| `lifc_element_json(m, id)` | tipo, nombre, GlobalId, planta, tipo del objeto, material, propiedades |
| `lifc_options_default(&o)`, `lifc_geometry_start(m, &o)` | empieza a triangular (en otro hilo con `hilos`) |
| `lifc_geometry_next(g, &e)` | el siguiente `LifcElement` (1), fin (0), error (-1) |
| `lifc_geometry_next_packed(g, &len)` | lo mismo en un paquete binario (JNI, Wasm); cada malla va una sola vez |
| `lifc_geometry_summary_json(g)` | el resumen (elementos, triángulos, sin soporte…) |
| `lifc_geometry_free(g)` | libera la geometría y sus mallas |
| `lifc_string_free(s)` | libera las cadenas de `*_json` |
| `lifc_struct_size(LIFC_STRUCT_*)` | `sizeof` del lado de Rust, para validar enlaces |

Las cadenas de `LifcElement` valen hasta el siguiente `lifc_geometry_next`; las mallas, hasta
`lifc_geometry_free`. Ningún pánico cruza la frontera.

## Compilar

Con el Rust de `rust-toolchain.toml` (el de la raíz, 1.97.1). En una máquina compartida, `-j 2` y
`CARGO_TARGET_DIR` fuera del repositorio.

```sh
cd librerias/lector-ifc
cargo fmt --check && cargo clippy -j 2 --all-targets -- -D warnings && cargo test -j 2
cargo bench -j 2 -p lector-ifc                      # el edificio sintético; LIFC_BENCH_ARCHIVO=obra.ifc para uno real
```

### Linux

```sh
cargo build --release -p lector-ifc-ffi
# target/release/liblector_ifc.so y liblector_ifc.a
cc app.c -Iinclude -Ltarget/release -llector_ifc                          # dinámica
cc app.c -Iinclude target/release/liblector_ifc.a -lpthread -ldl -lm      # estática
```

Prueba de la cabecera con un programa en C: `cargo test -p lector-ifc-ffi --test prueba_c`.

### Windows (DLL)

```powershell
cargo build --release -p lector-ifc-ffi                                   # x86_64-pc-windows-msvc
cargo build --release -p lector-ifc-ffi --target aarch64-pc-windows-msvc
# target\release\lector_ifc.dll (+ lector_ifc.dll.lib)
```

Desde Linux se comprueba con `cargo check -p lector-ifc-ffi --target x86_64-pc-windows-msvc`. Desde Rust (PinDesk)
no hace falta la DLL: `crates/pindesk-bim` usa el núcleo como dependencia por ruta desde el 9-nov-2026 (ver `docs/integracion.md`).

C# (P/Invoke, .NET 6+), por el JSON y los paquetes:

```csharp
static class Lifc
{
    const string Dll = "lector_ifc";
    [DllImport(Dll)] public static extern IntPtr lifc_open_bytes(byte[] data, UIntPtr len, IntPtr err);
    [DllImport(Dll)] public static extern void lifc_free(IntPtr m);
    [DllImport(Dll)] public static extern IntPtr lifc_error_message();
    [DllImport(Dll)] public static extern IntPtr lifc_spatial_json(IntPtr m);
    [DllImport(Dll)] public static extern void lifc_string_free(IntPtr s);
    [DllImport(Dll)] public static extern IntPtr lifc_geometry_start(IntPtr m, IntPtr options);
    [DllImport(Dll)] public static extern IntPtr lifc_geometry_next_packed(IntPtr g, out UIntPtr len);
    [DllImport(Dll)] public static extern void lifc_geometry_free(IntPtr g);
}
// Marshal.PtrToStringUTF8(lifc_spatial_json(m)) → JsonDocument; los paquetes con BinaryReader (little-endian).
```

### macOS e iOS/iPadOS (XCFramework)

En una Mac con Xcode:

```sh
for t in aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  rustup target add $t; cargo build --release -p lector-ifc-ffi --target $t
done
mkdir -p build/macos build/ios-sim build/include
lipo -create target/{aarch64,x86_64}-apple-darwin/release/liblector_ifc.a -output build/macos/liblector_ifc.a
lipo -create target/aarch64-apple-ios-sim/release/liblector_ifc.a target/x86_64-apple-ios/release/liblector_ifc.a \
     -output build/ios-sim/liblector_ifc.a
cp include/lector_ifc.h build/include/
printf 'module LectorIfc {\n  header "lector_ifc.h"\n  export *\n}\n' > build/include/module.modulemap
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/liblector_ifc.a -headers build/include \
  -library build/ios-sim/liblector_ifc.a -headers build/include \
  -library build/macos/liblector_ifc.a -headers build/include \
  -output LectorIfc.xcframework
```

En Swift: `import LectorIfc`, `lifc_open_bytes(…)`, y `lifc_geometry_next` en un bucle (las estructuras C se ven
tal cual). El núcleo de la app de Apple (`apple/nucleo`) está en Rust: allí se usa el crate directamente.

### Android (JNI)

```sh
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018
./compilar-android.sh                 # arm64-v8a armeabi-v7a x86_64 (y x86 si se pide)
# → libs/<abi>/liblector_ifc.so (1,1 MB en arm64-v8a, 0,85 MB en armeabi-v7a), sin símbolos, con el puente JNI y
#   páginas de 16 KB
```

La clase Kotlin (`com.forge.pixpin.motor.LectorIfcNativo`) y cómo armar el `Malla3D` del croquis 3D con los
paquetes están en `docs/integracion.md`; el contrato JNI, en `crates/lector-ifc-ffi/src/jni_android.rs`.

### Web (Wasm)

```sh
rustup target add wasm32-unknown-unknown
cargo build --release -p lector-ifc-ffi --no-default-features --target wasm32-unknown-unknown
# target/wasm32-unknown-unknown/release/lector_ifc.wasm (~750 KB), sin importaciones
```

Sin la feature `hilos`, la geometría se calcula al pedir cada elemento. Desde JavaScript:

```js
const { instance } = await WebAssembly.instantiateStreaming(fetch('lector_ifc.wasm'), {});
const L = instance.exports;
const mem = () => new Uint8Array(L.memory.buffer);
function abrir(bytes) {
  const p = L.lifc_alloc(bytes.length); mem().set(bytes, p);
  const m = L.lifc_open_bytes(p, bytes.length, 0); L.lifc_dealloc(p, bytes.length);
  if (!m) throw new Error('no es un IFC');
  return m;
}
function* elementos(m) {
  const g = L.lifc_geometry_start(m, 0), largo = L.lifc_alloc(4);
  try {
    for (;;) {
      const p = L.lifc_geometry_next_packed(g, largo);
      if (!p) return;
      const n = new DataView(L.memory.buffer).getUint32(largo, true);
      yield new DataView(L.memory.buffer.slice(p, p + n));   // formato en lector_ifc.h
    }
  } finally { L.lifc_geometry_free(g); L.lifc_dealloc(largo, 4); }
}
```

## Verificación

`verificacion/README.md`: el corpus (muestras públicas de buildingSMART y de IfcOpenShell, y modelos de ejemplo
de Revit), cómo se comparó con ifc-lite como caja negra y los resultados (tasa de coincidencia, tiempos y memoria).
Las pruebas propias: `tests/modelo.rs` (un IFC hecho a mano con valores calculados), `tests/mutaciones.rs` (miles de
variantes rotas sin pánico ni cuelgue) y la prueba de carpeta:

```sh
LIFC_CARPETA=/ruta/a/ifcs cargo test --release -p lector-ifc --test mutaciones -- --ignored carpeta
```

## Qué falta

Ver la sección «Qué falta» de `verificacion/README.md`.

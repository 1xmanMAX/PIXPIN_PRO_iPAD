# Cómo pasan PinDesk Windows y Android a lector-ifc

**Windows: hecho (9-nov-2026).** `crates/pindesk-bim` ya no usa ifc-lite. Lo que sigue (secciones 1 a 5) es el plan
tal como se escribió; lo que de verdad se hizo, y lo que le toca a Android, está aquí:

### Lo hecho en Windows

- `crates/pindesk-bim/Cargo.toml`: `lector-ifc = { path = "../../librerias/lector-ifc/crates/lector-ifc" }`, sin
  feature intermedia (el cambio se hizo de una vez, comparando antes; ver abajo). `ifc-lite-processing` fuera de
  `Cargo.toml` y de `Cargo.lock`. La raíz sigue excluyendo `librerias/`: el crate se compila como dependencia por ruta
  y su versión queda en el `Cargo.lock` de la raíz.
- `pindesk_bim::ifc::de_ifc(bytes) -> Result<Modelo3d, String>` (antes devolvía un `Modelo3d` vacío si no se
  entendía): `Modelo::abrir_archivo` (también `.ifczip`), `estructura()` y `geometria()` con `incluir_espacios: false`,
  `incluir_huecos: false` y **`relativo_al_sitio: true`** (ver «El marco» abajo). Cada instancia se hornea al mundo
  (`hornear`: la matriz para los puntos, la inversa traspuesta para las normales y, si la matriz es un espejo, los
  triángulos dados la vuelta). El tipo va como lo escribe el esquema (`IfcWall`, con
  `esquema::nombre_canonico`, nuevo): es lo que guardan los marcadores para las categorías ocultas.
- `niveles.rs` ya no lee el texto STEP: los niveles salen de `Estructura` (las plantas, su cota con la unidad del
  proyecto y su GlobalId; la planta de cada elemento en `GeometriaElemento::planta`). Arregla el fallo de las cotas en
  pies. Con plantas de más de un edificio, el nombre lleva delante el del edificio (del árbol espacial).
- Sin el hilo de pila de 256 MB por lector-ifc (se queda por el DWG en 3D, que va por la misma función).
- Comparado con el `pindesk-bim` de antes en las 31 muestras de prueba de ifc-lite y en una casa hecha a mano
  (`crates/pindesk-bim/tests/`): los mismos elementos, tipos, claves, plantas y cajas en 25 de 27 archivos (los otros
  dos son geometrías rotas a propósito); además: las cotas en pies bien; los `IfcVoidingFeature` ya no se dibujan
  como sólidos (se restan); las «formas» de un `IfcBuilding`/`IfcBuildingStorey` (`IfcShellBasedSurfaceModel` como
  `Tessellation`, inválido) no salen. Sin estilo, los colores por tipo son los de `color_por_tipo` (ifc-lite tenía
  otra paleta). Más rápido en 29 de 30 (hasta 100 veces: 306 ms → 3 ms en `issue_3641`; uno de 0,8 ms tarda 0,9).
- **Arreglado en la librería**: las booleanas (`geom/csg.rs`) dejaban juntas en T (un lado partido por el BSP y su
  vecino no): la malla no era cerrada y el visor marcaba rayas en medio de un muro con una puerta. Ahora
  `sin_juntas_en_t` mete esos vértices en el polígono vecino (prueba `un_muro_con_puerta_queda_cerrado_sin_juntas_en_t`).
- **Lo que no se aprovechó todavía** (está en la librería, pero el visor no lo recibe): la entrega planta por planta
  (el modelo se lee en otro proceso, `pindesk.exe --bim-convertir`, y llega entero al visor como PX3D) y las mallas
  compartidas (`Modelo3d` y PX3D no tienen instancias: cada ventana se hornea). Las dos piden tocar
  `crates/pindesk-cad` (`modelo3d.rs`, `ventana3d.rs`).
- La copia de Apple (`apple/nucleo/pindesk-bim`) no se tocó: sigue con ifc-lite y rvt-rs.

### Novedades del 10-nov-2026 (para los dos visores)

- **El nombre del tipo**: `GeometriaElemento::tipo_ifc()` da `IfcWall` (y `esquema::nombre_legible` para cualquier
  nombre). `herramientas/pixpin-cad-android/src/nombres_ifc.rs` **ya no hace falta**: sus 239 nombres están, letra
  por letra, entre los 465 de la tabla de la librería (comprobado), y lo que no está sale igual que allí (`Ifc` y
  el resto en minúsculas).
- **La malla en el mundo**: `Instancia::en_el_mundo()` da los puntos (f64, metros), las normales y los índices ya
  colocados, con los triángulos dados la vuelta si la matriz es un espejo. `colocar` de Android no los daba la vuelta
  (una puerta de mano contraria quedaba mirando hacia dentro); `hornear` del PC sí. Las dos se pueden cambiar por
  esta llamada.
- **Las aristas**: `GeometriaElemento::aristas(30.0)` (pares de puntos del mundo), calculadas sobre el elemento
  entero. `Constructor3d::malla` las calcula malla a malla: donde se tocan dos mallas del mismo elemento la arista
  sale dos veces. Para usarlas: `malla_sin_aristas` y las aristas aparte.
- **Menos rayas sueltas**: lo que Revit exporta triangulado cara a cara llega cosido (ver `verificacion/README.md`):
  los bordes sueltos, que el visor dibuja, bajan a la mitad en el corpus y a la décima parte en un Revit MEP.
- **Huecos**: se restan todos (antes, pasado el tope de triángulos, los últimos se quedaban); el muro sale con
  muchos menos triángulos.
- `Resumen` trae `triangulos_repetidos` y `lados_cosidos`.

### Lo que le toca a Android

`herramientas/pixpin-cad-android` copia `crates/pindesk-bim` del PC (`traer-del-pc.sh`). Desde el 9-nov-2026 esa
copia depende por ruta de `librerias/lector-ifc` y `librerias/lector-rvt`, así que hay que:

1. Copiar también `librerias/lector-ifc` y `librerias/lector-rvt` (las dos carpetas enteras; cada una es su propio
   espacio de trabajo) y ajustar las rutas del `Cargo.toml` de la copia de `pindesk-bim`
   (`../../librerias/...` → donde queden).
2. Quitar `ifc-lite-processing` y `rvt` del `Cargo.toml` de `pixpin-cad-android` y su `Cargo.lock`; añadir el aviso
   Apache-2.0 de los dos archivos de lector-rvt (`librerias/lector-rvt/NOTICE`) a los avisos de la app.
3. `PlanoNativo.revitAIfc` (que hoy usa rvt-rs): con `lector_rvt::Revit::abrir_archivo(..)?.a_ifc(Detalle::Medio)`,
   o mejor, ver si el croquis 3D puede tomar el PX3D de `convertir3d` también para Revit.
4. La caché de los PX3D: el PC la marca con el lector (`-lp1`); un PX3D de ifc-lite no debe valer.
5. Después, el resto de la sección 4 (el lector Kotlin y el JNI de `liblector_ifc.so`).

Hecho ya en Android (30-oct a 9-nov-2026, `herramientas/pixpin-cad-android/src/pc/bim/mod.rs`): los pasos 1 a 3.
Con esta versión de la librería, allí cambia:

```rust
// de_ifc: el tipo y la malla, de la libreria
let e = c.elemento(&g.tipo_ifc(), &g.nombre);            // fuera crate::nombres_ifc
for i in &g.instancias {
    let w = i.en_el_mundo();                              // fuera colocar(): da la vuelta a los espejos
    c.malla(e, &w.puntos, Some(&w.normales), &w.indices, i.color);
}
// convertir_fichero, para .rvt y .rfa: la escena de lector-rvt, sin pasar por un IFC
let escena = lector_rvt::Revit::abrir_archivo(ruta)?.escena(lector_rvt::geometria::Detalle::Bajo)?;
```

(lo de Revit, en `docs/integracion.md` de la raíz y en el README de `librerias/lector-rvt`).

## 1. Lo que hay hoy

### Windows (y macOS/iPad, que comparten el núcleo)

`crates/pindesk-bim/src/lib.rs` (copiado en `apple/nucleo/pindesk-bim`):

- `convertir_fichero(ruta)` abre un hilo con **pila de 256 MB** (las booleanas de ifc-lite recurren hondo) y, para
  `.ifc` (o `.rvt` pasado a IFC4 con rvt-rs), llama a `de_ifc(bytes)`.
- `de_ifc` llama a **una sola función de ifc-lite**:
  `ifc_lite_processing::process_geometry_filtered_with_quality_and_ids(ifc, OpeningFilterMode::Default,
  TessellationQuality::default(), None)` y recorre `r.meshes` (`MeshData`). De cada malla usa:
  `express_id`, `ifc_type`, `name`, `global_id`, `positions` (f32, relativas a `origin`, f64), `normals`, `indices`,
  `color` (RGBA f32) y `geometry_class` (descarta 1 y 2, las formas de los tipos).
- Esconde por tipo: `IfcSpace`, `IfcOpeningElement`, `IfcOpeningStandardCase`, `IfcVirtualElement`,
  `IfcAnnotation`, `IfcZone`, `IfcSpatialZone`.
- Arma un `pindesk_cad::modelo3d::Modelo3d` con `Constructor3d`: `elemento(tipo, nombre)`,
  `poner_clave(elemento, GlobalId)` (la clave estable de los marcadores), `malla(elemento, puntos f64 en el mundo,
  normales, indices, color)`, y `niveles(Vec<Nivel{nombre, cota, clave}>, &[(elemento, nivel)])`.
- Las plantas no salen de ifc-lite: `niveles.rs` recorre el texto STEP por su cuenta (`IfcBuildingStorey`,
  `IfcRelContainedInSpatialStructure`, `IfcRelAggregates`) y además busca el `GlobalId` de los elementos que
  ifc-lite no trajo.
- No lee propiedades ni materiales: el visor muestra tipo y nombre.

**Un fallo de hoy que la verificación destapó**: `niveles.rs::metros_de_la_unidad` toma el primer `IfcSIUnit` de
longitud que encuentra. En un archivo en pies (el Duplex de Revit) ese es el metro que sirve de base al pie, así que
las cotas de las plantas salen en pies tratados como metros (10,17 en vez de 3,10). lector-ifc lee la unidad de la
asignación del proyecto y da 3,10.

### Android

Dos caminos, los dos en el repositorio PIXPIN_PRO_ANDROID:

1. **`app/.../motor/LectorIfc.kt`** (Kotlin propio, unas 1 500 líneas): mapea el archivo en memoria, indexa las
   entidades y triangula extrusiones, b-reps, caras teseladas, formas mapeadas y booleanas (con `Csg.kt`), con topes
   (1,5 M triángulos; no resta huecos a elementos de más de 6 000 triángulos). Devuelve un `Malla3D`: `vertices`
   (FloatArray x,y,z), `triangulos` (IntArray), `colores` (un ARGB por triángulo) y `piezas` (tramos de triángulos
   por elemento, con nombre y tipo). Lo pinta el croquis 3D (`croquis3d/`).
2. **`herramientas/pixpin-cad-android`** (Rust, `libpixpincad.so`, JNI `com.forge.pixpin.planos.PlanoNativo`):
   `traer-del-pc.sh` copia `crates/pindesk-bim` del PC (con ifc-lite) y `convertir3d(entrada, salida)` deja el
   modelo en el formato PX3D del PC (`Modelo3d::a_bytes`). Se usa para Revit → IFC y modelos 3D en el proceso
   aparte `:planos`.

## 2. Lo que da lector-ifc a cambio

| Hace falta | Con lector-ifc |
|---|---|
| Mallas por elemento con tipo, nombre y GlobalId | `Modelo::geometria(&Opciones, \|g: GeometriaElemento\| …)`: `g.tipo`, `g.nombre`, `g.global_id`, `g.instancias` |
| Posiciones en el mundo, en metros | cada `Instancia` trae `matriz` (f64, por columnas, ya con la unidad) y la malla en f32 local: `mundo = matriz × posición` |
| Normales, color | `malla.normales`; `instancia.color` (estilo del item, del material o uno por tipo) |
| Esconder espacios y huecos | `Opciones { incluir_espacios: false, incluir_huecos: false, .. }` (los huecos ya se restan); `IfcVirtualElement` y `IfcAnnotation` se filtran por `g.tipo` como hoy |
| Sin las formas de los tipos | solo se entregan productos colocados: no hay `geometry_class` que mirar |
| Plantas con cota y GlobalId, y en cuál está cada elemento | `Modelo::estructura()`: `plantas` (ordenadas, cota en metros) y `planta_de`; además cada `GeometriaElemento` trae `planta` |
| Revit | igual que hoy: rvt-rs a IFC4 y `Modelo::abrir` sobre esos bytes |
| (nuevo) Propiedades, cantidades, tipo, materiales | `Modelo::propiedades(id)`, `tipo_del_objeto(id)`, `material(id)` |
| (nuevo) El árbol espacial completo | `estructura().raices` |
| (nuevo) Formas compartidas | `Instancia::compartida` y el mismo `malla_id`: se puede subir una malla y dibujarla N veces |
| (nuevo) Ver el edificio mientras se lee | `geometria` entrega planta por planta, de abajo arriba |
| (nuevo) Lo que no se dibujó | `Resumen::sin_soporte` por tipo y `Resumen::avisos` |

Sin pila grande: la librería no recurre sin tope (todo acotado e iterativo donde puede crecer), así que el hilo de
256 MB ya no hace falta (sí un hilo, para no bloquear la ventana).

## 3. Windows, paso a paso

1. **Dependencia** en `crates/pindesk-bim/Cargo.toml`:
   `lector-ifc = { path = "../../librerias/lector-ifc/crates/lector-ifc" }`. La raíz excluye `librerias/`, así que
   lector-ifc no es miembro del espacio de trabajo de la raíz pero se puede usar como dependencia por ruta (Cargo
   resuelve su versión en el `Cargo.lock` de la raíz). Detrás de una feature `lector-propio`, apagada al principio.
2. **`de_ifc` nuevo**, al lado del viejo:

   ```rust
   pub fn de_ifc_propio(ifc: &[u8]) -> Result<Modelo3d, String> {
       let m = lector_ifc::Modelo::abrir_archivo(ifc).map_err(|e| e.to_string())?;
       let op = lector_ifc::Opciones { incluir_espacios: false, ..Default::default() };
       let est = m.estructura();
       let mut c = Constructor3d::nuevo();
       let mut de: Vec<(u32, u32)> = Vec::new();
       let indice: HashMap<u32, u32> = est.plantas.iter().enumerate().map(|(k, p)| (p.id, k as u32)).collect();
       m.geometria(&op, |g| {
           if g.instancias.is_empty() || se_esconde(&g.tipo) { return; }
           let e = c.elemento(&g.tipo, &g.nombre);
           if !g.global_id.is_empty() { c.poner_clave(e, &g.global_id); }
           for i in &g.instancias {
               let mm = &i.matriz;
               let puntos: Vec<[f64; 3]> = i.malla.posiciones.chunks_exact(3).map(|p| {
                   let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
                   [mm[0]*x + mm[4]*y + mm[8]*z + mm[12], mm[1]*x + mm[5]*y + mm[9]*z + mm[13],
                    mm[2]*x + mm[6]*y + mm[10]*z + mm[14]]
               }).collect();
               // Normales: la parte 3x3 de la matriz (sin escala no uniforme basta) y normalizar.
               let normales = /* … */;
               c.malla(e, &puntos, Some(&normales), &i.malla.indices, i.color);
           }
           if let Some(k) = g.planta.and_then(|p| indice.get(&p)) { de.push((e, *k)); }
       });
       c.niveles(est.plantas.iter().map(|p| Nivel { nombre: p.nombre.clone(), cota: p.cota,
                                                   clave: p.global_id.clone() }).collect(), &de);
       Ok(c.terminar())
   }
   ```

   `Constructor3d` no sabe de instancias: aquí se hornean (como hace hoy con lo que da ifc-lite). Un paso
   siguiente es enseñarle instancias a `Modelo3d` y al formato PX3D para no repetir ventanas iguales.
3. **Comparar** el viejo y el nuevo con el corpus (`lifc-dump --comparar`, ver `verificacion/README.md`) y con los
   modelos de los usuarios que hayan llegado como fallo.
4. **Cambiar el defecto** a `lector-propio`; quitar `ifc-lite-processing` de `pindesk-bim` (y su aviso MPL-2.0 de
   `THIRD-PARTY-NOTICES.md`), `niveles.rs` y el hilo de pila grande. `apple/nucleo/pindesk-bim` lo mismo, con la
   ruta `../../../librerias/...`.
5. **Propiedades en el visor**: el panel de un elemento puede pedir `m.propiedades(id)` y `m.material(id)`. Como el
   visor guarda el modelo en su caché (PX3D) y no el IFC abierto, lo más simple es volcar al abrir el JSON de cada
   elemento (`lector_ifc_ffi::elemento` hace ese JSON) junto a la caché, o reabrir el IFC (abrir es ~1 GB/s) cuando
   se pide.

## 4. Android, paso a paso

1. **La librería**: `librerias/lector-ifc/compilar-android.sh` arma `libs/<abi>/liblector_ifc.so` (arm64-v8a,
   armeabi-v7a, x86_64; API 24; páginas de 16 KB) con el puente JNI. Se copian a `app/src/main/jniLibs/`.
2. **La clase** (el contrato está en `crates/lector-ifc-ffi/src/jni_android.rs`):

   ```kotlin
   package com.forge.pixpin.motor
   object LectorIfcNativo {
       init { System.loadLibrary("lector_ifc") }
       @JvmStatic @Throws(java.io.IOException::class) external fun abrir(bytes: ByteArray): Long
       @JvmStatic external fun cerrar(modelo: Long)
       @JvmStatic external fun infoJson(modelo: Long): String
       @JvmStatic external fun espacialJson(modelo: Long): String
       @JvmStatic external fun elementoJson(modelo: Long, id: Int): String
       @JvmStatic external fun geometriaInicio(modelo: Long, restarHuecos: Boolean, segmentos: Int): Long
       @JvmStatic external fun geometriaSiguiente(geometria: Long): ByteArray?
       @JvmStatic external fun geometriaResumenJson(geometria: Long): String
       @JvmStatic external fun geometriaFin(geometria: Long)
   }
   ```

   y en `proguard-rules.pro`: `-keep class com.forge.pixpin.motor.LectorIfcNativo { native <methods>; }`.
3. **`LectorIfc.leer` nuevo**: el mismo `Malla3D` que hoy, armado con los paquetes de `geometriaSiguiente` (formato
   en `include/lector_ifc.h`: little-endian, la malla solo la primera vez que aparece):

   ```kotlin
   fun leer(archivo: File, avance: (Float) -> Unit = {}): Malla3D {
       val m = LectorIfcNativo.abrir(archivo.readBytes())
       try {
           val g = LectorIfcNativo.geometriaInicio(m, true, 16)   // 16 segmentos: teléfono
           val mallas = HashMap<Int, Pair<FloatArray, IntArray>>()
           val salida = Malla3D.Constructor()
           while (true) {
               val p = LectorIfcNativo.geometriaSiguiente(g) ?: break
               val b = java.nio.ByteBuffer.wrap(p).order(java.nio.ByteOrder.LITTLE_ENDIAN)
               b.position(4); val id = b.int; val planta = b.int; b.int; val n = b.int
               b.int; repeat(6) { b.double }
               fun texto() = ByteArray(b.int).also { b.get(it) }.toString(Charsets.UTF_8)
               val tipo = texto(); texto(); val nombre = texto()
               repeat(n) {
                   val malla = b.int; val banderas = b.int
                   val color = FloatArray(4) { b.float }; val mat = DoubleArray(16) { b.double }
                   if (banderas and 2 != 0) {
                       val nv = b.int; val ni = b.int
                       val pos = FloatArray(nv * 3) { b.float }; repeat(nv * 3) { b.float }  // normales
                       mallas[malla] = pos to IntArray(ni) { b.int }
                   }
                   val (pos, idx) = mallas[malla]!!
                   salida.pieza(nombre, tipo, pos, idx, mat, argb(color))   // transforma con mat
               }
               if (salida.cuantosTriangulos > TOPE_DE_TRIANGULOS) break
           }
           LectorIfcNativo.geometriaFin(g)
           return salida.malla()
       } finally { LectorIfcNativo.cerrar(m) }
   }
   ```

   El croquis 3D puede empezar a pintar con la primera planta en vez de esperar al final.
4. **Comprobar** con `app/src/test/resources/ifc/revit-ejemplo.ifc` (hay un `.px3d` de referencia al lado) y con
   los tests de `DiagnosticoIfcTest`, `HuecosIfcTest`, `LectorIfcTest`; después borrar el lector Kotlin y `Csg.kt`.
5. **`pixpin-cad-android`**: cuando `crates/pindesk-bim` del PC cambie (paso 4 de Windows), `traer-del-pc.sh` trae
   la versión nueva; en su `Cargo.toml` se cambia `ifc-lite-processing` por `lector-ifc` (por ruta a una copia o
   por git). Así el PX3D de Android sale igual que el del PC.
6. **Panel de propiedades**: `elementoJson(modelo, id)` da tipo, nombre, planta, material y psets; `espacialJson`
   el árbol para una lista por plantas.

## 5. Qué vigilar al cambiar

- **El marco** (Windows usa `relativo_al_sitio: true`, que es lo que coincidía con ifc-lite): lector-ifc da el mundo del archivo (toda la cadena de colocaciones, también la del sitio); ifc-lite
  lo da relativo al sitio en algunos archivos. Las cajas coinciden en un marco o en el otro (ver la verificación).
  Para modelos georreferenciados con coordenadas enormes hay `Opciones::relativo_al_sitio`, o se resta el origen
  de la primera caja antes de pasar a f32, como hace hoy `Constructor3d` con `origin`.
- **Teselado**: los círculos van en 24 segmentos (`segmentos_circulo`); el número de triángulos cambia algo
  respecto de ifc-lite. En teléfono conviene 12–16.
- **Booleanas**: las de lector-ifc tienen tope (`max_triangulos_csg`); un elemento más grande se entrega sin
  recortar y se cuenta en el resumen.
- **Lo no soportado** (ver README): queda en `Resumen::sin_soporte`; conviene registrarlo para saber qué pedir.
- **Licencias**: al quitar ifc-lite, `pindesk-bim` deja de depender de código MPL-2.0.

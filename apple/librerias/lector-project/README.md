# lector-project

Lector propio de cronogramas en Rust: **`.mpp` y `.mpt` de Microsoft Project** (Project 98, 2000–2003, 2007 y
2010–2024), **MSPDI** (el XML de Project), **MPX** (el texto de Project 4.0/98) y **Primavera P6 XER**. Lee desde
los bytes del archivo, sin `unsafe` en el núcleo y sin dependencias. Sirve en Android, Windows, macOS, iPad/iPhone,
Linux y la web (Wasm) con la misma API en C.

Escrito desde cero a partir de la especificación de `docs/formato-project` y de documentación pública; no contiene
código de terceros (ver `PROCEDENCIA.md`). Propietaria, todos los derechos reservados (ver `LICENSE`).

```
crates/lector-project       el núcleo: lector_project::leer(bytes, nombre) -> Proyecto; tiempo laborable, JSON
crates/lector-project-ffi   la API en C (cdylib + staticlib «lector_project»), el puente JNI (feature `jni`) y Wasm
crates/lp-dump              línea de comandos: volcado en JSON, comparación con resultados de referencia, tiempos
include/lector_project.h    la cabecera C (a mano; una prueba compila un programa en C contra ella)
herramientas/               generar-campos.py: la tabla de campos de .mpp a partir del anexo A de la especificación
compilar-android.sh         libs/<abi>/liblector_project.so para la app
.cargo/config.toml          enlazadores del NDK (por nombre), páginas de 16 KB y SONAME
```

Es su propio espacio de trabajo de Cargo.

## Qué lee

| | |
|---|---|
| Formatos | `.mpp`/`.mpt` MPP8 (Project 98), MPP9 (2000–2003), MPP12 (2007) y MPP14 (2010–2024, con las dos disposiciones: 2010 y 2013+); MSPDI; MPX en nueve idiomas; XER |
| Proyecto | título, asunto, autor, empresa, responsable, comentarios, comienzo y fin, fecha de estado, creación y guardado, minutos por día y por semana, días por mes, moneda, calendario del proyecto, versión de la aplicación |
| Tareas | ID e ID único, nombre, EDT, número de esquema, nivel, madre, fechas (planificadas, reales, tempranas, tardías), duración con su unidad, trabajo, porcentajes, hito, resumen, crítica, activa, manual, nula, holguras, costos, restricción, fecha límite, prioridad, calendario, notas en texto plano, hipervínculo, líneas base 0 a 10, campos personalizados, predecesoras con tipo y posposición |
| Recursos | tipo (trabajo, material, costo), iniciales, grupo, correo, capacidad, tasas por hora, costo por uso, costo, trabajo, calendario, notas, campos personalizados |
| Asignaciones | tarea, recurso (o «sin recurso»), unidades, trabajo, trabajo real, costo, comienzo y fin |
| Calendarios | base y derivados, semana tipo, excepciones (las periódicas, ya desplegadas en fechas) y semanas laborales con vigencia |
| Campos personalizados | Text1–30, Number1–20, Date1–10, Start1–10, Finish1–10, Cost1–10, Duration1–10, Flag1–20, OutlineCode1–10 (con sus listas de valores) y sus alias |
| Lo que no se guarda | resumen, jerarquía, EDT y número de esquema generados, holgura total y tarea crítica, calculados con las reglas de Project |

El modelo es el mismo para todos los formatos (`modelo.rs`): referencias por ID único, «sin valor» como `None`,
duraciones con la unidad del archivo, porcentajes de 0 a 100, tasas por hora, semanas de lunes a domingo y fechas
sin zona horaria con precisión de minutos.

Todo archivo se trata como no confiable: ninguna lectura sale de su bloque, las cadenas de enlaces llevan tope o
detección de ciclos y los contadores se acotan. Un archivo malo da un `ErrorLectura` con un mensaje en español
(formato desconocido, cortado, dañado, versión no soportada, con contraseña, XML no admitido, sin tareas), nunca un
pánico. Un `.mpp` con contraseña de lectura se rechaza; con contraseña solo de escritura, se lee.

```rust
let bytes = std::fs::read("obra.mpp")?;
let p = lector_project::leer(&bytes, Some("obra.mpp"))?;
for t in p.tareas.iter().filter(|t| !t.nula) {
    println!("{} {} {:?} -> {:?}", t.id, t.nombre, t.inicio, t.fin);
}
let json = lector_project::json::a_json(&p);            // el modelo entero
let visor = lector_project::cronograma::a_json(&p);     // el resumen para un visor
// ¿Se trabaja ese día?
let cs = lector_project::calendario::Calendarios::nuevo(&p.calendarios);
let laborable = cs.es_laborable(p.propiedades.calendario, p.propiedades.inicio.unwrap().fecha);
```

### El resumen para el visor (`cronograma`)

Es lo que consume la app de Android (`CronogramaMpp.kt`), ya calculado:

```json
{"titulo":"Obra","origen":"MSP 14","tareas":[{"uid":7,"id":1,"codigo":"1","nombre":"Obra gruesa","nivel":0,
  "inicio":"2025-12-01T08:00","fin":"2025-12-10T17:00","dias":8.0,"avance":50.0,"hito":false,"resumen":true,
  "critica":true,"pred":"5, 6 CC","holgura":0.0,"costo":null,"vinculos":[[5,"FC"],[6,"CC"]]}],
 "libres":["2025-12-07","2025-12-08"]}
```

Tareas visibles (sin la de nivel 0 ni las nulas) en orden de ID; `nivel` empieza en 0; `dias` y `holgura` en días
(las unidades transcurridas, en días de calendario); `pred` con el ID de cada predecesora al estilo de Project;
`vinculos` por ID único; `libres`, los días no laborables del calendario del proyecto alrededor de las fechas de las
tareas (nulo si el proyecto no tiene calendario).

## Rendimiento

Los calendarios (`calendario::Calendarios`) parten las excepciones de varios dias en trozos ordenados y buscan por
busqueda binaria (antes, una pasada por todas en cada dia consultado). Con un calendario de 2000 dias sueltos y
500 rangos (10-nov-2026): 400 000 `es_laborable` 155 -> 33 ms, 1000 `trabajo_entre` de 400 dias 145 -> 30 ms. Las
775 muestras dan el mismo proyecto y los mismos dias.

## Cómo se compila

Hace falta Rust 1.82 o posterior. Nada más: el núcleo no tiene dependencias y la FFI solo usa el crate `jni` cuando
se pide el puente de Android.

```sh
cargo test                                   # pruebas (las de muestras se saltan sin LP_MUESTRAS)
cargo build --release -p lp-dump             # la herramienta de línea de comandos
```

### Android

```sh
ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018 ./compilar-android.sh arm64-v8a armeabi-v7a
# libs/<abi>/liblector_project.so: sin símbolos, páginas de 16 KB, SONAME liblector_project.so
```

En este repositorio, `herramientas/compilar-lector-project.sh` (en la raíz) hace lo mismo y deja las `.so` en
`app/src/main/jniLibs/`. El puente es `com.forge.pixpin.motor.LectorProjectNativo`:

```kotlin
external fun leerJson(bytes: ByteArray, nombre: String?): String            // el modelo entero
external fun leerCronogramaJson(bytes: ByteArray, nombre: String?): String  // el resumen para el visor
```

Las dos lanzan `java.io.IOException` con el mensaje del lector. Para las pruebas de la app en la JVM de esta máquina:
`cargo build --release -p lector-project-ffi --features jni` y `LP_LIB_HOST=target/release/liblector_project.so`.

### Windows

```sh
cargo build --release -p lector-project-ffi
# target/release/lector_project.dll (+ lector_project.dll.lib) y lector_project.lib (estática)
```

Desde otro crate de Rust de PinDesk basta la dependencia por ruta al núcleo:
`lector-project = { path = "librerias/lector-project/crates/lector-project" }`.

### macOS, iPad y iPhone

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
cargo build --release -p lector-project-ffi --target aarch64-apple-darwin      # liblector_project.dylib y .a
cargo build --release -p lector-project-ffi --target aarch64-apple-ios         # liblector_project.a
cargo build --release -p lector-project-ffi --target aarch64-apple-ios-sim
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/liblector_project.a -headers include \
  -library target/aarch64-apple-ios-sim/release/liblector_project.a -headers include \
  -output LectorProject.xcframework
```

En Swift se usa con la cabecera `include/lector_project.h` (por un `module.modulemap` o un puente de Objective-C).

### Linux

```sh
cargo build --release -p lector-project-ffi
# target/release/liblector_project.so y liblector_project.a
cc -I include mi_programa.c target/release/liblector_project.a -lpthread -ldl -lm
```

### Web (Wasm)

```sh
rustup target add wasm32-unknown-unknown
cargo build --release -p lector-project-ffi --target wasm32-unknown-unknown
# target/wasm32-unknown-unknown/release/lector_project.wasm (unos 750 KB; no importa nada)
node crates/lector-project-ffi/tests/wasm/prueba.mjs target/wasm32-unknown-unknown/release/lector_project.wasm obra.mpp
```

El anfitrión copia el archivo a la memoria del módulo (`lp_reservar`), llama a `lp_leer_json` y lee la cadena
resultante; `tests/wasm/prueba.mjs` es el ejemplo completo.

## La API en C

`include/lector_project.h`. Lo esencial:

```c
LpError e;
LpProyecto *p = lp_leer(datos, n, "obra.mpp", &e);
if (!p) { fprintf(stderr, "%d: %s\n", e.codigo, e.mensaje); return 1; }
puts(lp_cronograma_json(p));   /* o lp_json(p): el modelo entero */
lp_liberar(p);
```

## La herramienta `lp-dump`

```sh
lp-dump obra.mpp                         # el proyecto entero en JSON
lp-dump --cronograma obra.mpp            # el resumen para el visor
lp-dump comparar oraculo.json [filtro]   # aciertos por formato y grupo de campos contra un volcado de referencia
lp-dump comparar-cronograma <ref> <muestras> [filtro]   # el resumen contra JSON de referencia, archivo por archivo
lp-dump tiempos <carpeta>                # tiempo de lectura de cada archivo
```

## Pruebas

- Unitarias, sin muestras: los ejemplos literales de la especificación (fechas, duraciones, cifrado, RTF,
  excepciones periódicas, trabajo entre instantes, EDT generada, tokenizado de MPX, texto estructurado de XER…).
- `tests/muestras.rs`: respuestas conocidas del anexo B. `tests/robustez.rs`: entradas mínimas, textos de ejemplo
  alterados y cortados byte a byte, archivos compuestos de basura y, con muestras, mutación de cada una (truncados,
  de 1 a 64 bytes cambiados, bloques de 4096 bytes a `0xFF`) con un generador de semilla fija.
- Las muestras no van en el repositorio. Con ellas: `LP_MUESTRAS=/ruta/a/junit/data cargo test`
  (`LP_MUESTRAS_TODAS=1` muta todas; `LP_RONDAS=150` para una pasada larga).
- `crates/lector-project-ffi/tests/prueba_c.rs` compila un programa en C contra la cabecera y la biblioteca estática.
- En 32 bits (como `armeabi-v7a`): `crates/lector-project-ffi/tests/wasm/mutacion.mjs` hace la misma mutación sobre el
  módulo Wasm compilado con el perfil `estricto` (optimizado, pero con comprobación de desbordes), donde cualquier
  pánico detiene el módulo y se cuenta:
  `cargo build --profile estricto -p lector-project-ffi --target wasm32-unknown-unknown` y
  `node crates/lector-project-ffi/tests/wasm/mutacion.mjs target/wasm32-unknown-unknown/estricto/lector_project.wasm <muestras>`.

## En qué se aparta, a propósito, del lector anterior

- El ID único de la madre de una tarea de primer nivel se entrega vacío (no la tarea 0).
- Las tareas nulas se reconocen por el bit del meta; los calendarios eliminados no se listan.
- La Marca10 de recurso, los identificadores de campos de asignación y el recurso interno de ID único 0.
- Los proyectos insertados se marcan como resumen en todas las versiones de `.mpp`.
- El hipervínculo de la tarea es la dirección (y, si falta, el texto a mostrar).
- MSPDI: se leen las semanas laborales; tasas y capacidad son las del propio recurso, no las «vigentes hoy».
  XER: la tarifa de fecha más reciente. MPX: los años de dos cifras se sitúan con el origen de fechas de Project
  (1984). Así ninguna lectura depende de la fecha del sistema.
- Las páginas de códigos (resumen del documento, notas RTF con `\ansicpg`, MPX y XER) cubren 437, 850, 874, 1250 a
  1258, Mac Roman, UTF-8 y UTF-16.
- MPP8: los calendarios derivados heredan de su base los días «por defecto».

## Lo que no hace

- Datos distribuidos en el tiempo, vistas, tablas, filtros y grupos de los `.mpp`.
- Los campos de empresa (Project Server) y el bloque «Enterprise Data» de MPP9.
- Páginas de códigos de dos bytes (932, 936, 949, 950) en notas que no traigan sus caracteres como `\u`.
- Bases de datos `.mpd` y archivos de Project 4.x/95: se rechazan con «versión no soportada».
- No escribe ningún formato.

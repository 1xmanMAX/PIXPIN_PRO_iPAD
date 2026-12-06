# De dónde sale esta librería

`lector-project` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026 para reemplazar al lector
anterior (un porte de MPXJ, LGPL), que por su licencia había que compilar y entregar como biblioteca aparte.

## Cómo se hizo: dos equipos separados

1. Un primer equipo documentó los formatos **como hechos** (estructuras, valores, reglas y tablas, sin código ni
   seudocódigo) en `docs/formato-project/`. Su procedencia está en `docs/formato-project/PROCEDENCIA.md`.
2. Un segundo equipo escribió este código **solo a partir de ese documento** y de documentación pública.

Quien escribió el código declara:

- **No leyó MPXJ** en ninguna forma: ni su código fuente, ni sus jar descompilados, ni la documentación de sus
  interioridades. Tampoco lo descargó.
- **No leyó el lector anterior** (`librerias/lector-project` hasta el commit `fb4e43d2`, que lo retira): ni en el
  historial de git, ni en otras ramas, ni en otras copias de trabajo.
- **No leyó** los guiones ni las carpetas de trabajo del primer equipo que interpretan estos formatos.

## Lo que sí se usó

| Material | Para qué |
|---|---|
| `docs/formato-project/` (documentos 00 a 13 y anexos A y B) | La especificación: todo lo que el código hace sale de ahí, salvo lo indicado abajo |
| Documentación pública de los formatos: [MS-CFB] y [MS-OLEPS] de Microsoft, el esquema de MSPDI (`mspdi_pj12.xsd`), la descripción del formato MPX 4.0, la especificación de RTF y la documentación del esquema de Primavera P6 y de la exportación XER, de Oracle | Como conocimiento general de esos documentos, para completar lo que la especificación resume (por ejemplo, `ValueList` en MSPDI). No se copiaron textos ni tablas de ellos |
| Las tablas de correspondencia de páginas de códigos del Unicode Consortium (las que trae Python en `encodings`) | `src/paginas.rs` (generado) |
| Los archivos de muestra (el juego de pruebas público de MPXJ, solo sus **datos**, y dos `.mpp` propios) | Inspeccionados byte a byte para resolver lo que la especificación no decía o decía mal |
| Resultados de referencia, **como caja negra** | Un volcado en JSON de lo que un lector de confianza da para cada muestra, y la biblioteca compilada del lector anterior llamada por JNI para comparar el JSON del resumen. No se desensambló ni se leyó su código |

La tabla de campos de `.mpp` (`crates/lector-project/src/mpp/tabla.rs`) la genera `herramientas/generar-campos.py`
desde el anexo A de la especificación: solo números (identificador, tipo de almacenamiento, ubicación por defecto).
Los nombres «Text1», «Number3», «Flag2»… son los nombres internos de Project que pide el modelo de salida; todos los
demás nombres del código son propios.

## Donde la especificación se quedaba corta o no cuadraba

Resuelto con las muestras y anotado para que el documento se pueda corregir:

| Dónde | Qué decía | Qué se encontró |
|---|---|---|
| Doc. 03, § 7.1 / anexo A | El nivel de esquema es el campo 85 (o 249) | Los mapas de campos de las muestras solo citan el 249; con el 85 solo, el nivel no se lee |
| Doc. 04, § 5 | El recurso de ID único 0 queda fuera porque no tiene datos variables | En muchas muestras sí los tiene: hay que descartarlo por ID único 0 y nombre vacío |
| Doc. 04, § 8 | Una asignación por par (tarea, recurso) | Además puede repetirse el **ID único** de la asignación (resto de una anterior, `sf248.mpp`): vale la primera |
| Doc. 04, § 6 | Dos nulas con el mismo ID: se conserva una | En MPP9, una fila nula tampoco puede ocupar el ID de una tarea real (`legacy/bug1.mpp`) |
| Doc. 07, § 5 | Trabajo de 6 bytes en centésimas (valor / 100 = horas) | Va en milésimas de minuto (valor / 60 000 = horas); `legacy/sample98.mpp` da 500 h como su gemelo MPX |
| Doc. 07, § 3 y § 8 | Los registros con ID único < 1 son cabeceras | En asignaciones no hay cabeceras y el ID único 0 es una asignación real |
| Doc. 07, § 6 | Marcas: Y lógico byte a byte de los offsets 268 y 303; Marca*n* = bit *n* | La máscara del 303 va desplazada un bit (su bit 0 valida la Marca1): con la regla escrita se pierde la Marca20. En los registros de 366 bytes las marcas están en el offset 353, con la Marca1 en el bit 0 |
| Doc. 07, § 10 | Los días «por defecto» de un calendario derivado valen la semana estándar (sin verificar) | Heredan del calendario base: en `legacy/sample98.mpp` el calendario de «Second Resource» deriva de «Night Shift», como dice su gemelo MPX |
| Doc. 09, § 7 | `ValueID` remite «a la lista de valores del campo» | La lista está en `ExtendedAttribute/ValueList/Value` (`ID`, `Value`) de la definición, además de en `OutlineCodes` |
| Doc. 13, § 3.3 | `sample.de.mpx` da lo mismo que `legacy/sample.mpx` | No son idénticos (difieren el título y algún vínculo); sí coinciden tareas, fechas, duraciones, prioridades y restricciones |
| Doc. 13, § 7 | Dos duraciones de `mpp14timephasedsegmentsmanualoffsets.mpp` no coinciden con la referencia | Con este lector coinciden las duraciones; sigue sin coincidir la marca de crítica de la tarea 14 |

## Diferencias deliberadas con los resultados de referencia

- `assignment/assignment-deletion/sf248.mpp`: se descartan los registros sin nombre ni datos (dos tareas reales, con
  ID 1 y 2), como razona la especificación.
- `resourceFlags-mpp14Project2013.mpp`: el recurso «Cost 2» se da como de costo.
- `legacy/sample98.mpp`: el calendario de «Second Resource» hereda de «Night Shift».
- `mspdiassignmentfields.xml`: un calendario cuya base no existe se trata como calendario base.
- `sample.de.mpx`: se lee (la referencia da error).
- No se listan los calendarios eliminados ni el del recurso interno de ID único 0.
- La EDT se genera también para la tarea de resumen del proyecto («0») y en archivos de una sola tarea.

## Ida y vuelta con el PC

El repositorio del PC (`github.com/1xmanMAX/pixpin_pro_windows`) adoptó esta librería el 10-nov-2026 en lugar de su
copia LGPL, que quitó entera, y desde entonces las dos viven iguales (ver `librerias/SINCRONIA.md` del PC). Lo que
está aquí es su carpeta `librerias/lector-project` de `main` en `e91ff3a` (`e91ff3a1b502b9033e27488ecfd6aa75eb4f6aa7`),
copiada con `git archive` el 10-nov-2026. Respecto a lo que Android tenía (`f1584394`) trae:

- `6e43daa`: **`cargo fmt`** del espacio entero (solo saltos de línea y sangrías; el código es el mismo).
- `675866c`: **las excepciones de varios días por trozos** (`crates/lector-project/src/calendario.rs`): cada
  calendario parte la recta de fechas donde empieza o acaba una excepción de varios días y guarda en cada trozo la
  primera que lo cubre; la consulta es una búsqueda binaria en vez de recorrerlas todas. Con su prueba contra la
  búsqueda lineal. Está escrito sobre este código, no sobre el lector anterior ni sobre MPXJ.
- `355020e`: las medidas de `675866c` en el `README.md`.

Android no tenía nada que le faltase al PC: sin el formato, su copia era byte a byte la de `6e43daa`.

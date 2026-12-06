# De dónde sale esta librería

`lector-estructural` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026 a partir de la
**observación de archivos de ejemplo** (abiertos como datos con herramientas de lectura: `od`, `grep` y guiones
propios de Python que solo leen) y de lo que cualquier usuario ve en los menús de los programas. No se leyó ni se
copió el código fuente de ningún otro lector de estos formatos.

Las muestras reales se descargaron de repositorios públicos para investigar, se guardaron fuera del repositorio y no
están en él: las pruebas (`tests/comun`) usan solo modelos sintéticos escritos a mano para ellas. El detalle de los
formatos está en `docs/modelos-estructurales.md`.

**Los binarios** (29-nov-2026: `src/inflar.rs`, `src/cfb.rs`, `src/csi_binario.rs` y lo nuevo de `src/binario.rs`):
igual, en sala limpia. La descompresión (DEFLATE y gzip) y el almacenamiento compuesto de Microsoft se escribieron
desde sus especificaciones públicas (RFC 1951 y 1952; [MS-CFB] y [MS-OLEPS]). Lo de los binarios de CSI y de Robot
sale de mirar como datos unas 60 muestras públicas (repositorios de ejemplos de GitHub, ver
`docs/modelos-estructurales.md`), comparándolas con la copia de texto del mismo modelo cuando la había; las unidades,
de la enumeración `eUnits` de la documentación pública de la API de CSI. No se usó el código de ningún programa ni de
ningún lector de estos formatos (los de Tekla de código abierto, tampoco: lo de Tekla viene del estudio de formatos de
Universal Editor, `docs/formatos/estructuras-binarios.md`, que cita la documentación pública de TdbIO). Ninguna
muestra está en el repositorio: las pruebas construyen binarios inventados (`csi_binario::sintetico`,
`cfb::sintetico`).

**Lo de cada cosa en ETABS y los planos** (29-nov-2026: `src/etabs_binario.rs` y `src/planos.rs`): igual, en sala
limpia. Lo de `etabs_binario` sale de mirar como datos una muestra de ETABS 21 (fuera del repositorio), buscando en lo
descomprimido valores que se sabían (las medidas de perfiles de catálogo, la longitud de las barras, las cotas de los
ejes) y viendo dónde caen; los códigos de forma, de material y de orientación son las enumeraciones `eFramePropType`,
`eMatType` y `eFrameDesignOrientation` de la documentación pública de la API de CSI. Los planos (plantas y alzados) son
dibujo propio. Las pruebas usan un edificio inventado (`csi_binario::sintetico::etabs_completo`).

**Del Universal Editor** (repositorio del propio usuario, `1xmanMAX/universal-editor`, rama
`ccr-36040296-2ynkpy`, commit `73e72d3b` «Tanda 23: Estructuras», `crates/ue-struct/src/binary.rs`; código de la casa,
así que se puede aprovechar): se adaptaron —reescritas sobre lo de aquí, sin `flate2` ni `serde`— la aceptación de
cualquier programa de CSI si la cabecera y la miniatura cuadran, el tope de 1 MB de la miniatura, el listado de un ZIP
por su directorio central y de las tablas de una base SQLite, el reconocimiento de Access, RAR/7z, la base de entorno
de Tekla (`DBV@`) y del `.fdb` que no es de SAFE (¿Firebird?), el filtro de títulos con rutas en el `.rtd`, el de los
nombres internos («~…») de CSI y **la copia de texto que el programa deja al lado del binario** (`.$et`, `.$2k`,
`.$sf`, `.$br`; aquí, además, se lee en su lugar si no es más antigua: `copia_de_texto` y `leer_archivo`).

SAP2000, ETABS, SAFE y CSiBridge son marcas de Computers and Structures, Inc.; STAAD.Pro, de Bentley Systems; Robot
Structural Analysis, de Autodesk; CYPECAD, de CYPE Ingenieros; Tekla Structures, de Trimble; OpenSees es de la
Universidad de California. Esta librería no está relacionada con ellos: solo lee los archivos que esos programas guardan
y exportan, sin escribirlos nunca.

Propietaria, todos los derechos reservados.

## Igual que la del PC (29-nov-2026)

Copiada de vuelta del PC (`PIXPIN_PRO_WINDOWS`, `main` en `44d8f449`), como pide su `librerias/SINCRONIA.md`: `cargo fmt`, su `.gitignore` y, en `src/lib.rs`, el `#![allow(...)]` con los cinco avisos de clippy 1.97 que el código no atiende. **El código hace lo mismo**: `cargo test --release --workspace` pasa aquí y las `.so` no se recompilan por esto (no cambia lo que hacen).

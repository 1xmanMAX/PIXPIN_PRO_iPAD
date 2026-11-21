# De dónde sale esta librería

`lector-estructural` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026 a partir de la
**observación de archivos de ejemplo** (abiertos como datos con herramientas de lectura: `od`, `grep` y guiones
propios de Python que solo leen) y de lo que cualquier usuario ve en los menús de los programas. No se leyó ni se
copió el código fuente de ningún otro lector de estos formatos.

Las muestras reales se descargaron de repositorios públicos para investigar, se guardaron fuera del repositorio y no
están en él: las pruebas (`tests/comun`) usan solo modelos sintéticos escritos a mano para ellas. El detalle de los
formatos está en `docs/modelos-estructurales.md`.

SAP2000, ETABS, SAFE y CSiBridge son marcas de Computers and Structures, Inc.; STAAD.Pro, de Bentley Systems; Robot
Structural Analysis, de Autodesk; OpenSees es de la Universidad de California. Esta librería no está relacionada con
ellos: solo lee los archivos de texto que esos programas exportan.

Propietaria, todos los derechos reservados.

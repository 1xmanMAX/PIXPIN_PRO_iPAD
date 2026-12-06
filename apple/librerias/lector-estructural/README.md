# lector-estructural

Lector propio de los **modelos de cálculo de estructuras** —SAP2000 (`.s2k`, `.$2k`), ETABS (`.e2k`, `.$et`), SAFE
(`.f2k`, `.$sf`), CSiBridge (`.b2k`, `.$br`), STAAD.Pro (`.std`), OpenSees (`.tcl`) y Robot (`.str`) en texto— y de
una **vista rápida de los binarios de CSI** (`.sdb`, `.edb`, `.fdb`, `.bdb` y sus copias `.sbk`, `.ebk`, `.fbk`,
`.bbk`: nudos, barras, áreas, pisos, unidades y los nombres de lo definido). De los binarios de Robot (`.rtd`),
CYPECAD (`.c3e`, `.cyp`) y Tekla (`.db1`) da su ficha. Pasa el modelo a una escena 3D en metros (secciones extruidas,
placas, apoyos, niveles) y da la ficha de cada pieza con las unidades del archivo.

Sin dependencias ni `unsafe`; lo usan la app de Android (`herramientas/pixpin-cad-android`) y el PC.

- Formatos, decisiones y API: `docs/modelos-estructurales.md`.
- Procedencia: `PROCEDENCIA.md`.
- Pruebas: `cargo test` (modelos sintéticos de cada formato, unidades, secciones, áreas, pisos y robustez).
- Mirar un modelo real: `cargo run --release --example resumen -- modelo.e2k` (o `--example a_obj -- modelo salida.obj`).
- Medir los grandes: `cargo run --release --example banco` (modelos inventados de hasta 330 000 elementos; con rutas, esos archivos).

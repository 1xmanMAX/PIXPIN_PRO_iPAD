# lector-estructural

Lector propio de los **modelos de cálculo de estructuras en texto** —SAP2000 (`.s2k`, `.$2k`), ETABS (`.e2k`,
`.$et`), SAFE (`.f2k`), CSiBridge (`.b2k`, `.$br`), STAAD.Pro (`.std`), OpenSees (`.tcl`) y Robot (`.str`)— y de la
cabecera de los binarios de CSI (`.sdb`, `.edb`: programa, versión y miniatura). Pasa el modelo a una escena 3D en
metros (secciones extruidas, placas, apoyos, niveles) y da la ficha de cada pieza con las unidades del archivo.

Sin dependencias ni `unsafe`; lo usan la app de Android (`herramientas/pixpin-cad-android`) y el PC.

- Formatos, decisiones y API: `docs/modelos-estructurales.md`.
- Procedencia: `PROCEDENCIA.md`.
- Pruebas: `cargo test` (modelos sintéticos de cada formato, unidades, secciones, áreas, pisos y robustez).
- Mirar un modelo real: `cargo run --release --example resumen -- modelo.e2k` (o `--example a_obj -- modelo salida.obj`).

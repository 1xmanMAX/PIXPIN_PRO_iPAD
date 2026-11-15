# geometria-comun

Lo que comparten `lector-ifc` y `lector-rvt` (los dos la toman por ruta, `../../../geometria-comun`): las orejas
(una variante por lector, que no se mezclan), soldar vertices y sacar las aristas que marcan la forma, la
dispersion rapida de los mapas (multiplicador secreto por proceso), `redondear` sin libm (igual bit a bit que
`round`), la paleta por clase IFC y los reales STEP. Sin dependencias y sin `unsafe`; su propio espacio de Cargo:

```sh
cargo test && cargo clippy --all-targets --all-features -- -D warnings && cargo fmt --check
```

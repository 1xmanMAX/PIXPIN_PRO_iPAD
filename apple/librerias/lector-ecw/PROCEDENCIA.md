# De dónde sale esta librería

`lector-ecw` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026: una **implementación en sala
limpia a partir de una especificación escrita** (fuentes de esa especificación: documentación pública, la patente
caducada US 6,442,298 y el análisis de archivos).

1. Una primera fase redactó la especificación del formato con palabras propias, con vectores de prueba sintéticos.
2. Esta fase escribió el código **solo a partir de esa especificación**. Quien lo escribió no leyó código fuente de
   ninguna otra implementación de ECW (ni libecwj2 ni el SDK de Hexagon/ERDAS). El prototipo de la primera fase se
   usó solo como caja negra (ejecutándolo) para comparar salidas.

El codificador de rango sigue el algoritmo público de M. Schindler (1997-98). Las pruebas usan solo archivos
sintéticos generados en ellas (`tests/comun`) y los vectores de la especificación; ninguna muestra real va al
repositorio.

Propietaria, todos los derechos reservados.

## Igual que la del PC (29-nov-2026)

Copiada de vuelta del PC (`PIXPIN_PRO_WINDOWS`, `main` en `44d8f449`), como pide su `librerias/SINCRONIA.md`: `cargo fmt` y los seis arreglos de clippy 1.97 del PC (`question_mark` en `cabecera.rs`, `unnecessary_lazy_evaluations` en `jni.rs`, `too_many_arguments` permitido en `ondicula::sintetizar` y `Ecw::leer_por_teselas`, y en las pruebas `sort_by_key`, `repeat_n`, el alias `Forma` y `needless_range_loop`). **El código hace lo mismo**: `cargo test --release --workspace` pasa aquí y las `.so` no se recompilan por esto (no cambia lo que hacen).

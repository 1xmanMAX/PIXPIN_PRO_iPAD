# De dónde sale esta librería

`eco-de-voz` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026 a partir de la **teoría
publicada** sobre cancelación de eco acústico, sin copiar código de ninguna implementación (ni de WebRTC AEC3, ni de
Speex MDF, ni de ninguna otra):

- Filtro adaptativo por bloques en frecuencia con particiones (MDF/PBFDAF): J.-S. Soo y K. K. Pang, «Multidelay block
  frequency domain adaptive filter», IEEE Trans. ASSP, 1990; y S. Haykin, «Adaptive Filter Theory».
- Paso variable en habla doble a partir de la fuga estimada: J.-M. Valin, «On adjusting the learning rate in frequency
  domain echo cancellation with double-talk», IEEE Trans. ASLP, 2007 (solo la idea y su fórmula; la estimación de la
  fuga de aquí es propia: covarianza de las potencias y una medida directa con su propia puerta de habla doble).
- Dos filtros (de fondo y de delante): K. Ochiai, T. Araseki y T. Ogihara, «Echo canceller with two echo path
  models», IEEE Trans. Commun., 1977.
- Ruido: R. Martin, «Noise power spectral density estimation based on optimal smoothing and minimum statistics», 2001
  (en una versión simplificada), y la ganancia de Wiener con la SNR a priori de Y. Ephraim y D. Malah, 1984.
- El retardo: correlación cruzada de las derivadas de las envolventes por bandas (procedimiento propio).

**Por qué no WebRTC AEC3** (BSD, la primera opción): compilarlo con el NDK pide su árbol de C++ (abseil, meson o GN) y
traer ese código al repositorio, y las reglas del proyecto no permiten descargar código de fuera dentro del repositorio
ni de las ramas de trabajo. Con una implementación propia en Rust, sin dependencias, se comparte tal cual con el PC.

Las pruebas usan solo señales generadas en ellas (`tests/comun`: voz sintética, salas de mentira, ruido); ninguna
grabación real va al repositorio.

Propietaria, todos los derechos reservados.

## Igual que la del PC (29-nov-2026)

Copiada de vuelta del PC (`PIXPIN_PRO_WINDOWS`, `main` en `44d8f449`), como pide su `librerias/SINCRONIA.md`: solo el `rustfmt.toml` (`disable_all_formatting = true`) que el PC le pone para que `cargo fmt` no la toque; el código ya era igual byte a byte. **El código hace lo mismo**: `cargo test --release --workspace` pasa aquí y las `.so` no se recompilan por esto (no cambia lo que hacen).

# eco-de-voz

Cancelador de eco acústico propio en Rust, **con la señal de referencia de la propia app** (la voz del agente que se
pone por el altavoz): filtro adaptativo por bloques en frecuencia con particiones (128 ms de cola), medida del retardo,
supresor de eco residual, supresión de ruido y AGC opcional. Sin dependencias. Sirve igual en Android (dentro de
`libpixpincad.so`, feature `jni`, clase `com.forge.pixpin.audio.EcoNativo`) y en el PC con Windows.

Escrito desde la teoría publicada (ver `PROCEDENCIA.md`). Arquitectura, API para el PC y lo que falta probar:
`docs/eco-y-voz.md`.

```
src/lib.rs        Cancelador (procesar, estadisticas, reiniciar, fijar_retardo), Config, Estadisticas
src/fft.rs        FFT radix 2
src/filtro.rs     PBFDAF de solapar y guardar (estimar, adaptar, restringir)
src/retardo.rs    el retardo por correlación de las huellas por bandas
src/supresor.rs   eco residual, ruido (mínimos y Wiener) y la voz cercana
src/agc.rs        control automático de ganancia y limitador
src/jni.rs        puente JNI de la app (feature `jni`)
tests/            eco simulado: ERLE, habla doble, retardo largo, altavoz saturado, otra sala, interrupción, robustez
```

```
cargo test --release -- --nocapture                               # las pruebas, con los dB medidos
cargo rustc --release --features jni --lib --crate-type cdylib     # la .so de esta máquina, para las pruebas de la app
```

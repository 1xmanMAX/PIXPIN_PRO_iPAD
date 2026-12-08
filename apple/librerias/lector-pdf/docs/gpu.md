# Dibujo de teselas por GPU (fase 1, dic-2026): prototipo medido

**Estado: opcional y apagado.** Por defecto la app sigue con el pintor de CPU de siempre. En Ajustes → Rendimiento hay
una tarjeta experimental «PDF: dibujo por GPU»: la elección *Automática* la deja **apagada** en todos los teléfonos;
solo *Activada* la enciende, y únicamente si el aparato puede (`DibujoPorGpu.puede`).

## Qué se eligió y por qué

Se evaluaron tres caminos sobre una escena sintética (crate aparte, fuera del repo) y luego sobre la lista de dibujo
real:

| Camino | Qué hace | .so arm64 sin símbolos (gzip) | Notas |
|---|---|---|---|
| tiny-skia (el de siempre) | todo en CPU | 532 KB (275 KB) | referencia |
| vello_cpu 0.4 | todo en CPU, otro rasterizador | 906 KB (444 KB) | útil para validar la traducción |
| **vello_hybrid 0.2 + wgpu 29** | franjas en CPU, composición en sombreadores de fragmentos | 4,78 MB (2,09 MB) | **elegido** |
| vello 0.12 (compute) + wgpu 30 | todo en sombreadores de cómputo | 5,70 MB (2,42 MB) | descartado |

vello_hybrid se eligió frente a vello (compute) porque:

- funciona con límites de nivel WebGL2/GLES 3, así que tiene un plan B por GLES en Mali/Adreno antiguos;
- tiene pocos sombreadores, con un arranque en frío menor que el primer cuadro de vello compute (2,8 s en llvmpipe);
- vello compute tiene problemas conocidos en Mali;
- ocupa menos.

Las API se prueban en este orden: Vulkan → DX12 → Metal → GLES. Se pide un adaptador de bajo consumo y se rechazan los
de software, salvo en las pruebas.

## Arquitectura (archivos nuevos; el resto casi intacto)

- `src/gpu/escena.rs`: traduce la `Lista` de dibujo a un `Destino`, implementado para la escena de vello_hybrid y para
  vello_cpu.
  - Mismas reglas de líneas finas que el pintor de CPU (`UMBRAL_FINA`, `rects_de_linea`).
  - Recortes anidados, grupos aislados con alfa y grupos directos.
  - Lo que no traduce: imágenes, sombreados, máscaras suaves, grupos no aislados y mezclas ≠ normal. Se detecta en una
    pasada de comprobación y esa tesela la pinta la CPU.
- `src/gpu/motor.rs`: adaptador y dispositivo wgpu, `Renderer` de vello_hybrid, lectura de la tesela con un límite de
  2 s, y memoria por el informe del asignador.
- `src/gpu/mod.rs`: arranque en segundo plano (hilo `pixpinpdf-gpu`), estado, medidas y `pintar_tesela`.
  - Si el arranque falla o tarda, se pinta en CPU sin esperar.
  - Un pánico o un dispositivo perdido marca la GPU como no disponible y la tesela cae a la CPU.
- `src/gpu/jni.rs`: clase `PdfGpuNativo` (preparar, estado, descripción, apagar, medidas, tesela).
- Android:
  - `DibujoPorGpu.kt`: elección, capacidades del aparato y caída a CPU;
  - `TeselaEnBlanco.kt`;
  - una línea en `PdfDibujo.teselaSinTraza`.

## Calidad (tests/gpu.rs)

Página variada:

- 2 500 líneas finas;
- trazos gruesos y discontinuos;
- curvas y relleno par-impar;
- recortes anidados y grupo con alfa;
- texto.

Se compara contra el pintor de CPU por tesela, a ×1, ×2,37, ×4 y ×9,1:

| | Diferencia media por canal (0–255) | Canales que difieren > 64 | Texto quieto (base→tesela / entre niveles) |
|---|---|---|---|
| vello_cpu | 0,30–0,52 | ≤ 0,04 % | 0,367 / 0,372 px |
| GPU (lavapipe) | 0,31–0,52 | ≤ 0,04 % | 0,367 / 0,372 px |

Umbrales de las pruebas: media ≤ 1,5, canales > 64 ≤ 1 %, texto < 0,5 px. Las diferencias son de antialias en los
bordes, no visibles.

## Rendimiento (examples/gpu.rs)

Banco: pantalla de 1080×2400, teselas de 256 px, mejor de 3, un hilo. Los valores son milisegundos por tesela.

| Página | Zoom | Teselas | En blanco | No traducibles | Pintor CPU | vello_cpu | GPU (lavapipe) | GPU: solo la parte de CPU |
|---|---|---|---|---|---|---|---|---|
| Plano A1 | 2× | 30 | 0 | 0 | 3,68 | 7,23 | 19,87 | 7,28 |
| Plano A1 | 4× | 50 | 0 | 0 | 1,71 | 2,30 | 8,78 | 1,79 |
| Plano A1 | 8× | 50 | 0 | 0 | 0,67 | 0,94 | 3,56 | 0,54 |
| A4 de texto | 2× | 50 | 0 | 0 | 0,26 | 0,47 | 2,34 | 0,40 |
| A4 de texto | 4× | 50 | 0 | 0 | 0,18 | 0,24 | 2,20 | 0,17 |
| A4 de texto | 8× | 50 | 0 | 0 | 0,12 | 0,13 | 1,78 | 0,10 |
| A4 con foto | 2× | 50 | 20 | 30 | 0,56 | — | 1,08 | — |
| A4 con foto | 4× | 50 | 15 | 35 | 0,34 | — | 0,60 | — |
| A4 con foto | 8× | 50 | 10 | 40 | 0,49 | — | 0,59 | — |

Cómo leer la tabla:

- «GPU (lavapipe)» es una GPU emulada en CPU: no es el tiempo de una GPU real.
- **La columna que manda es la última.** Lo que la GPU no puede quitarle a la CPU (traducir la lista y generar las
  franjas) ya cuesta lo mismo que el pintor entero, o más.
  - La GPU solo podría ahorrar la composición, que en el pintor de CPU es una parte pequeña.
  - A eso se suman la copia de vuelta (256 KB por tesela) y el despertar del controlador.
- Por eso **no se espera ahorro de batería ni de CPU** en el uso real: la GPU duplica el trabajo en vez de quitarlo.

Arranque y memoria:

| Medida | Valor | Notas |
|---|---|---|
| Arranque y sombreadores, en frío | 736–1 258 ms | lavapipe; vello_hybrid no tiene caché de tuberías propia |
| Arranque con la caché de sombreadores del controlador caliente | 143–164 ms | |
| Memoria de la GPU (asignador de wgpu) | 12 MB | |
| RAM del proceso: 3,4 MB → 108 MB al arrancar, 158 MB al terminar el banco | | de Mesa/llvmpipe; un controlador real ocupa menos, pero hay que medirlo |

Tamaño:

- La .so arm64 de la app pasa de 2 640 848 a 7 083 288 B (+4,4 MB en el APK, que no comprime la .so).
- En gzip pasa de 1,49 a 3,40 MB, unos +1,9 MB de descarga en Play.
- armeabi-v7a se compila sin GPU (`GPU_ABIS`) y no cambia.

### Pellizco nítido a la frecuencia de la pantalla

No se prototipó. Una pantalla de S24 Ultra (1440×3120) son unas 98 teselas de 256 px. Con 0,1–1,8 ms de CPU por tesela
incluso por GPU, eso da 10–180 ms por cuadro, contra los 8,3 ms de un cuadro a 120 Hz. El pellizco sigue escalando el
mapa de bits y re-tesela al soltar, que es lo barato.

## Mejoras de CPU para gama baja (activas para todos, sin la GPU)

| Mejora | Antes | Después |
|---|---|---|
| Teselas en blanco (solo papel) compartidas | 256 KB cada una (10–20 de 50 en la página con foto) | 0 B: un mapa de bits compartido; ahorra 2,5–5 MB por vista |
| Tope de la caché de teselas, gama BAJA, 3 GB de RAM | 128 MB | 64 MB (`/32`, entre 24 y 64 MB) |
| Tope de la caché de teselas, gama BAJA, 2 GB de RAM | 85 MB | 64 MB |
| Hilos de hojas con ≤ 4 núcleos | 2 | 1 (menos competencia con la interfaz) |

## Pruebas

- CPU (siempre): `cargo test --release --features vello-cpu --test gpu`.
- GPU con adaptador de software:
  - Linux, con lavapipe (`mesa-vulkan-drivers`):
    `PIXPIN_GPU_SOFTWARE=1 VK_ICD_FILENAMES=…/lvp_icd.json cargo test --release --features "vello-cpu gpu" --test gpu`;
  - Windows: WARP (DX12) hace el mismo papel.
- Android (Robolectric): `DibujoPorGpuTest`. Cubre la elección, la caída a CPU sin la .so, el arranque sin esperar,
  las excepciones nativas, la tesela en blanco compartida y los topes de gama baja. Con `PDF_LIB_HOST` también usa la
  .so de escritorio.

## PC / Windows

Misma librería:

1. Dependencia `pixpinpdf = { path = …, features = ["paralelo", "gpu"] }`.
2. `gpu::preparar(motor::DX12 | motor::VULKAN, false, false)` al arrancar.
3. `gpu::pintar_tesela(...)` en lugar de `teselas::pintar_tesela(...)`; cae sola a la CPU.

## Riesgos

- Tamaño: +4,4 MB de APK por una función que hoy no aporta.
- Controladores:
  - Mali-G76 (P40) con Vulkan 1.1 y los PowerVR tienen fallos conocidos (los PowerVR se excluyen en `puede`);
  - un dispositivo perdido se recupera cayendo a la CPU, pero no se ha probado en hardware real.
- Arranque: entre 0,15 y 1,3 s la primera vez. Se hace en segundo plano y mientras tanto pinta la CPU.
- Licencias: todas permisivas. Tres no son MIT/Apache/BSD: foldhash (Zlib), hexf-parse (CC0) y libloading (ISC); ver
  PROCEDENCIA.md.

## Fase 2 (necesita el S24 Ultra y el P40 reales)

1. Activarla a mano en los dos teléfonos y medir:
   - el arranque (frío y caliente);
   - ms por tesela con `PdfGpuNativo.medidas()`;
   - la batería en 10 min de lectura de un plano, GPU contra CPU;
   - la memoria de la GPU y la RAM del proceso;
   - en el P40, si va por Vulkan o cae a GLES.
2. Si la GPU real no baja de forma clara el tiempo total y la batería, quitarla del APK con `GPU_ABIS=` en
   `compilar.sh` (vuelve a 2,6 MB) y quedarse solo con las mejoras de CPU. Es lo que se espera por las medidas.
3. Si compensa en algún aparato, mover la GPU a un módulo bajo demanda para no cargar el APK de todos.

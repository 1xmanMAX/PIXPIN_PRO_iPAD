# El lector de PDF según el procesador (dic-2026)

El usuario: optimizar abrir, pintar teselas, mover y ampliar un PDF «para los distintos procesadores de Android», sobre
todo los **Kirin** (tiene un Huawei P40 con Kirin 990 y un Galaxy S24 Ultra con Snapdragon 8 Gen 3).

Las piezas:

| Dónde | Qué |
|---|---|
| `app/.../rendimiento/PerfilDelProcesador.kt` | El perfil (núcleos, chip, instrucciones, memoria, clase de rendimiento, temperatura) y **lo que se decide** con él. Es de toda la app: cualquier módulo que reparta trabajo en hilos puede usar `ajustesAhora()`. |
| `app/.../pdf/TeselasDelPdf.kt` (`HilosDelPerfil`) | Los hilos de las teselas y de las hojas siguen al perfil: cuántos, a qué núcleos y con qué prioridad, y se reajustan con el calor. |
| `app/.../rendimiento/MedirEsteTelefono.kt`, `TarjetaDeMedir.kt` | «Medir este teléfono» (Ajustes → Rendimiento): lo de antes contra el perfil, en el propio teléfono, y se queda con lo que gane. |
| `src/dibujo/rapido.rs` | Los bucles calientes del pintor reescritos para que LLVM los vectorice (NEON en arm64 y armv7, SSE/AVX en x86), **iguales bit a bit** a los de antes. |
| `src/procesador.rs`, `src/jni_procesador.rs` | Qué instrucciones tiene la CPU **al ejecutar** (no al compilar), fijar un hilo a unos núcleos, el banco de los bucles. |
| `src/banco.rs`, `examples/procesador.rs` | Tres PDF inventados (texto, plano, foto) y el banco de escritorio/qemu. |
| `compilar.sh` | armeabi-v7a se compila con **NEON** (target `thumbv7neon-linux-androideabi`, la misma ABI). |

## Qué se mira del teléfono

- **Los núcleos**: `cpuinfo_max_freq` de cada CPU (o de su grupo, `cpufreq/policyN` + `related_cpus`) y el modelo
  (`CPU implementer`/`CPU part` de `/proc/cpuinfo`). Pequeño = A7, A35, A53, A55, A510, A520 o Kryo plata; si no hay
  modelos, el grupo más lento si va a menos del 85 % del más rápido. *Prime* = el grupo más rápido de los grandes si son
  uno o dos. El modelo hace falta en los Unisoc T6xx (A75 y A55 a la misma frecuencia).
- **El chip**: `Build.SOC_MANUFACTURER`/`SOC_MODEL` (Android 12+), `Build.HARDWARE` y la línea `Hardware` de
  `/proc/cpuinfo` (la única que dice «Kirin990» en un Huawei con EMUI/HarmonyOS y Android 10).
- **Las instrucciones**: `Features` de `/proc/cpuinfo` y, en la .so, `is_aarch64_feature_detected!` (arm64),
  `getauxval(AT_HWCAP)` (arm32) o `is_x86_feature_detected!`: NEON, dotprod, fp16, i8mm, SVE, CRC, AES y LSE.
- **La L2/L3** (`/sys/devices/system/cpu/cpuN/cache`, si el fabricante lo enseña), **la memoria**, `isLowRamDevice`,
  `MEDIA_PERFORMANCE_CLASS` y **la temperatura**: `currentThermalStatus` (con aviso al cambiar) y `getThermalHeadroom(10)`
  (Android 11+, como mucho cada 10 s y nunca en el hilo principal). Manda el peor de los dos: NORMAL, TEMPLADO
  (estado 1 o margen ≥ 0,7), CALIENTE (2 o ≥ 0,85) y CRÍTICO (≥ 3 o ≥ 1).

## Qué se decide

| | Antes (hasta dic-2026) | Con el perfil |
|---|---|---|
| Hilos de teselas | 1 / 2 / 4 según la memoria (< 3 GB / < 6 GB / más), sin pasar de núcleos − 2 | **Los núcleos grandes** (con los prime), de 1 a 4, sin pasar de núcleos − 2; 1 con < 3 GB o `isLowRamDevice` (salvo clase ≥ 30); sin núcleos grandes (todo A53/A55), lo de antes |
| Núcleos | Los que diga el sistema | **Fijados a los grandes** si hay ≥ 3 grandes y ≥ 2 pequeños; si no, sueltos |
| Prioridad | `THREAD_PRIORITY_BACKGROUND` (10) | **9** |
| Lado de la tesela | 256 px | 256 px (medido abajo) |
| Caché | `topeDeMemoria` por memoria y gama | igual |
| Templado | — | igual que normal |
| Caliente | — | la mitad de hilos, **sueltos** (que el sistema use los pequeños), anillo de 1/4 en vez de 1/2, sin precargar el nivel de arriba |
| Crítico | — | 1 hilo, solo lo que se ve |

**Por qué prioridad 9 y no 10**: con 10 o más, `androidSetThreadPriority` mete el hilo en el grupo de fondo del sistema
(`SP_BACKGROUND`). Según el fabricante, eso lo manda a los núcleos pequeños o le recorta el reloj (uclamp), **aunque lo
que pinta sea lo que el usuario está mirando**. Con 9 sigue en el grupo de la app de delante. Ante la interfaz cede igual:
el peso de CFS de nice 9 es 36 y el de nice −10 (hilo principal y `RenderThread`) es 9548. *Hipótesis sin medir en
teléfono*: «Medir este teléfono» la pone a prueba en cada aparato.

**Por qué no se fija con dos grandes** (Helio G85/G99, Dimensity 700/7050, Unisoc T606, Snapdragon 695): esos dos son
justo los que necesitan el hilo principal y el `RenderThread`. Fijar ahí las teselas sería competir con la interfaz.

**«Medir este teléfono» puede deshacerlo**: pinta 48 teselas (16 de cada muestra; texto y foto a 4 px/pt, plano a 2)
con lo de antes y con el perfil, alternando A-B-A-B después de una vuelta de calentamiento. Si el perfil sale más de un 3 %
más lento (mediana), se guarda `COMO_ANTES` y los hilos vuelven a lo de antes. El informe (para copiar) dice también:
ms por tesela con un hilo en un núcleo grande y en uno pequeño, qué CPUs se usaron de verdad y el banco de los bucles.

## Perfiles

Topologías públicas de cada chip. «Hilos» y «Fijados» son lo que decide `PerfilDelProcesador.ajustes` con 8 GB y sin
calor. Las instrucciones son las de la arquitectura: el teléfono puede no exponer alguna, como SVE, que muchos núcleos
v9 traen apagada.

| Chip | Núcleos (prime + grandes + pequeños) | Arq. | Instrucciones | Hilos | Fijados a | Nota |
|---|---|---|---|---|---|---|
| **Kirin 990** (P40) | 2×A76 2,86 + 2×A76 2,36 (4G: 2,09) + 4×A55 1,95 GHz | v8.2 | neon dotprod fp16 crc aes lse | 4 | los 4 A76 | antes: 4 hilos sueltos con prioridad de fondo |
| **Kirin 9000** | 1×A77 3,13 + 3×A77 2,54 + 4×A55 2,05 | v8.2 | neon dotprod fp16 crc aes lse | 4 | los 4 A77 | |
| Kirin 9000S / 9010 | 1+3 TaiShan (con SMT: 8 CPU lógicas) + 4×A510 | v8.2+ | neon dotprod fp16 crc aes lse | 4 | las 8 lógicas grandes | TaiShan = fabricante 0x48, cuenta como grande |
| **Snapdragon 8 Gen 3** (S24 Ultra) | 1×X4 3,39 + 3×A720 3,15 + 2×A720 2,96 + 2×A520 2,27 | v9 | neon dotprod fp16 i8mm crc aes lse (SVE según el kernel) | 4 | los 6 grandes | |
| Snapdragon 8 Gen 1/2, 8 Elite | 1+4/5 + 3 (8 Elite: Oryon 2+6, sin pequeños) | v9 | + i8mm | 4 | los grandes (8 Elite: sueltos) | |
| Snapdragon 7 Gen 1–3, 7s Gen 2 | 1+3+4 o 4+4 | v8.2–v9 | neon dotprod fp16 crc aes lse | 4 | los 4 grandes | |
| Snapdragon 6 Gen 1 / 695 / 4 Gen | 4+4 (6 Gen 1) o 2+6 | v8.2 | neon dotprod fp16 crc aes lse | 4 / 2 | 4 grandes / sueltos | |
| Exynos 2400 / 2200 / 1380 | 1+2+3+4 / 1+3+4 / 4×A78+4×A55 | v9 / v8.2 | neon dotprod fp16 (i8mm en v9) crc aes lse | 4 | los grandes | Exynos 850 (8×A55): lo de antes |
| Dimensity 9300 / 9400 | 4×X4 + 4×A720 (sin pequeños) | v9 | + i8mm | 4 | sueltos | no hay pequeños de los que apartarse |
| Dimensity 8xxx / 1080 / 7050 / 700 | 4+4 / 2+6 | v8.2 | neon dotprod fp16 crc aes lse | 4 / 2 | grandes / sueltos | |
| Helio G99 / G85 / P35 | 2×A76+6×A55 / 2×A75+6×A55 / 8×A53 | v8.2 / v8.0 | G9x: + dotprod fp16; P35: neon crc aes | 2 / 2 / RAM | sueltos | P35 y A22: todo pequeños, lo de antes |
| **Unisoc T606/T612/T616** | 2×A75 + 6×A55, **a la misma frecuencia** | v8.2 | neon dotprod fp16 crc aes lse | 2 | sueltos | solo el `CPU part` los distingue |
| Unisoc T760/T820 | 4×A76 + 4×A55 / 1+3+4 | v8.2 | neon dotprod fp16 crc aes lse | 4 | los 4 grandes | |
| Tensor G1 / G2 / G3 / G4 | 2×X1+2×A76+4×A55 … 1×X3/X4+4×A715/A720+4×A510/A520 | v8.2 / v9 | neon dotprod fp16 crc aes lse (+ i8mm en v9) | 4 | los grandes | |
| armeabi-v7a (32 bits) | lo que sea (A7, A53 en modo 32 bits…) | v7 | **neon** (siempre en Android 10+) | según núcleos | | desde dic-2026, con NEON (ver abajo) |

## El código del pintor (`src/dibujo/rapido.rs`)

Los bucles que pasan por cada píxel de cada tesela:

- **papel debajo**: componer la tesela sobre el papel blanco;
- **glifo**: cobertura × color sobre el destino;
- **relleno**: una fila de un color semitransparente;
- RGBA → BGRA, y «¿está en blanco?».

Antes eran escalares, con saltos por píxel, y LLVM no los vectorizaba. Ahora:

- **arm64 / armv7 con NEON**: los cuatro canales se escriben a mano sobre `chunks_exact_mut(4)`. LLVM usa entonces
  `ld4`/`st4` (16 píxeles por vuelta en arm64 y 8 en armv7). `div255(x) = ((x+128) + ((x+128)>>8)) >> 8` es exacto
  hasta 255·255 y cabe en u16.
- **x86**: bloques de 16 bytes en arrays, que en x86 salen mejor y en arm64 peor (cargas carril a carril). Se elige al
  compilar por arquitectura.
- **Atajos**: un bloque de 16 píxeles opacos no se toca, uno vacío se rellena con el papel y uno sin cobertura se salta.
  Así la foto, que es casi toda opaca, no paga el cálculo.
- Las versiones antiguas siguen en `rapido::antes` como referencia. Las pruebas comparan las variantes con todos los
  alfas, tramos y bloques.

**dotprod, i8mm, fp16 y SVE no ayudan a mezclar bytes**: son productos escalares de enteros de 8 bits, matrices,
coma flotante de 16 bits y vectores de longitud variable. Se detectan y se enseñan en el informe, pero no cambian el
código. Por eso no hay multiversionado con `#[target_feature]`: con NEON básico, que tienen todos los arm64, basta.
**El mínimo de CPU no se sube**: el APK sigue funcionando en cualquier arm64. Las atómicas LSE ya van solas por
`outline-atomics`, que trae el target de Rust. tiny-skia (opción `simd`) ya usa NEON en aarch64 para lo suyo, y no se
duplica.

**armv7**: el target `armv7-linux-androideabi` de Rust va con `+vfp3d16,-neon`, y ningún bucle se vectorizaba (tampoco
dentro de tiny-skia). `thumbv7neon-linux-androideabi` es la misma ABI armeabi-v7a con NEON y Thumb-2. El NDK da NEON por
hecho en armeabi-v7a desde r21, y la app pide Android 10. Coma flotante: VFPv3 por hardware (`softfp` en la ABI, como
siempre en armeabi-v7a). Ninguna ruta pasa por emulación de coma flotante. `ARMV7_SIN_NEON=1 compilar.sh` vuelve a lo de
antes.

**Perfil de compilación**: release ya tenía `opt-level=3`, `lto="fat"`, `codegen-units=1`, `strip` y `panic=unwind`
(sin cambios).

## Medidas

### Calidad: idéntica

Teselas a 2×, 4× y 8× y la hoja base de las tres muestras, volcadas con el código de antes y el de ahora y comparadas
**byte a byte**:

| Dónde | Resultado |
|---|---|
| x86-64 | 12/12 idénticas |
| arm64 (qemu, cortex-a76) | 12/12 idénticas |
| armv7 con NEON antes → ahora (qemu, cortex-a7) | 12/12 idénticas |
| armv7 sin NEON (antes) → thumbv7neon (ahora) | 12/12 idénticas |

Al ser idénticas, cumplen de sobra los umbrales de `tests/gpu.rs`: media ≤ 1,5 por canal y ≤ 1 % de canales con más de
64 de diferencia.

### Velocidad de los bucles (ciclos por píxel, `llvm-mca`)

Estimación estática del bucle interior. El código de antes se mide por su camino más corto, sin contar los fallos de
predicción de los saltos por píxel; para él es una cota optimista.

| Bucle | arm64 A55 (pequeño) antes → ahora | arm64 A76 (Kirin 990, grande) | armv7 (modelo A57) sin NEON → NEON |
|---|---|---|---|
| papel debajo | 21 → 5,4 (×3,9) | 8,0 → 2,1 (×3,8) | 12,1 → 5,1 (×2,3) |
| glifo | 44 → 6,6 (×6,7) | 10,2 → 3,1 (×3,3) | 25,6 → 5,3 (×4,9) |
| relleno a medias | 11,3 → 5,6 (×2,0) | 7,4 → 2,0 (×3,8) | 17,0 → 4,8 (×3,6) |

### Por tesela (x86-64, este equipo, mediana de 3×7)

ms por tesela de 256 px con 1 hilo, código de antes y de ahora alternados en el mismo equipo (había otras compilaciones
en marcha: comparar los porcentajes, no los números sueltos). «Frío»: la primera vez que se pinta la tesela, con el
análisis de la página. «Caliente»: otra vez, con la lista de dibujo y los glifos ya hechos, como al mover.

| Muestra | Aumento | Frío antes → ahora | Cambio | Caliente antes → ahora | Cambio |
|---|---|---|---|---|---|
| texto | 2× | 0,428 → 0,300 | −30 % | 0,253 → 0,143 | **−43 %** |
| texto | 4× | 0,341 → 0,264 | −23 % | 0,188 → 0,112 | **−40 %** |
| texto | 8× | 0,257 → 0,203 | −21 % | 0,145 → 0,091 | **−37 %** |
| plano | 2× | 1,385 → 1,333 | −4 % | 0,902 → 0,814 | −10 % |
| plano | 4× | 0,680 → 0,591 | −13 % | 0,457 → 0,366 | −20 % |
| plano | 8× | 0,832 → 0,777 | −7 % | 0,711 → 0,647 | −9 % |
| foto | 2× | 0,350 → 0,350 | 0 % | 0,108 → 0,099 | −9 % |
| foto | 4× | 0,365 → 0,349 | −4 % | 0,116 → 0,104 | −11 % |
| foto | 8× | 0,382 → 0,369 | −3 % | 0,129 → 0,117 | −10 % |

En arm se espera más que en x86, porque antes allí no se vectorizaba nada (tabla de `llvm-mca`). En armv7, mucho más:
antes no tenía NEON en ninguna parte.

### Lado de la tesela

Medido con `examples/procesador.rs` en ms por megapíxel:
- 128 px cuesta un 5–20 % más por megapíxel que 256, por el borde y el arranque de cada tesela;
- 512 px da lo mismo o algo peor, y tarda 4 veces más en cancelarse al moverse;
- 256 KB por tesela caben en la L2 de cualquier núcleo grande de la tabla.

Se queda en 256 px.

## Lo que no se pudo medir sin teléfono

- **Los ms por tesela en un Kirin 990 y en un Snapdragon 8 Gen 3**. qemu traduce las instrucciones y no imita los
  tiempos. Lo que dice es que el código es correcto e idéntico, no cuánto tarda. «Medir este teléfono» lo mide en el
  propio aparato y el informe se puede copiar.
- **Si fijar a los núcleos grandes y la prioridad 9 ganan de verdad** (planificador, EAS, uclamp y los grupos de cada
  fabricante; los de Huawei son distintos). Por eso se mide y, si no gana, se vuelve a lo de antes.
- **El calor sostenido** (un rato de pellizco con el teléfono caliente).
- `getThermalHeadroom` en EMUI y HarmonyOS: algunos devuelven NaN. Entonces solo cuenta `currentThermalStatus`.
- La L2/L3 de verdad: muchos kernels Android no publican `/sys/.../cache`. No cambia ninguna decisión, solo sale en el
  informe.

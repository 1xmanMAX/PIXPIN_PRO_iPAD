# Manual: la voz de PinDesk y lo nuevo de los chats, para Android, Windows, Linux y el Mac

Decisiones tomadas el 1-ene-2027 (versión 99 de iPhone/iPad) y cómo llevarlas a los demás. La copia viva está en el
repositorio **PIXPIN_PRO_iPAD**, rama `main`, carpeta `apple/`.

---

## 1. Lo decidido, en una página

| Tema | Decisión |
|---|---|
| Voz a texto | **TinyASR por defecto en toda la app.** El del sistema queda como segunda opción y de reserva (idioma que no sabe, modelo sin bajar). |
| Texto a voz | **Pokka Mini por defecto en toda la app**: la IA, los documentos, los mensajes y las llamadas. La del sistema queda de segunda opción y de reserva. |
| Motor | **Rust** en los dos, en el procesador (sin tarjeta gráfica), sin internet tras la descarga. |
| Rapidez | La IA **empieza a hablar con las primeras palabras** que escribe, no al acabar. |
| Núcleos | Cada aparato **se mide una vez** y se queda con el número de hilos más rápido. |
| Voces | Mujer y hombre en español; **copiar una voz** con 5–10 segundos, solo en el aparato. |
| Modelos | No van dentro de la app: se pregunta una vez, con lo que pesan, y se bajan juntos (≈157 MB + ≈38 MB). |
| Lo hablado con la IA de un chat | **Aparte**: no sale en la conversación, y lo mandado desde ahí se queda ahí. |
| Tareas | **Sin gestos de lado** (borrar y marcar deslizando se confundían con pasar de grupo). |
| Funciones de un chat | Lo que **junta varias cosas dentro**: cuadernos y grabaciones. Nada de lo que ya está en «adjuntar». |

### Por qué Pokka Mini

Se probaron 12 voces de 5 modelos con los mismos 8 textos (números, dinero, fechas, siglas, listas e inglés). Medido en
el mismo servidor, con **un** núcleo:

| Modelo | Veces más rápido que el habla | Memoria | Lee los números tal como los escribe la IA |
|---|---|---|---|
| **Pokka Mini** | 2,6 | 250 MB | **El mejor** |
| Piper (México, España) | 10 | 380 MB | Se entiende; «S barra» por «soles» |
| Supertonic 3 | 1,3–2,2 | 550 MB | Mal |
| Kokoro | 1,2 | 870 MB | Regular |
| Pocket TTS | 1,1 | más de 1 GB | Se inventa palabras |

Además está escrito en Rust y su licencia es Apache-2.0. Piper y Kokoro suelen apoyarse en `espeak-ng`, que es GPL.
**No usar ninguna versión de Pokka con `espeak`** (esta no lo lleva).

---

## 2. La librería: `apple/librerias/voz-pokka`

Copiar la carpeta **entera** a `librerias/voz-pokka` de cada repositorio. No depende de ningún sistema.

| Parte | Qué es |
|---|---|
| `pokka-core/` | El motor de Ben Gubler (Apache-2.0), con cambios nuestros. Ver `PROCEDENCIA.md`. |
| `src/texto.rs` | Lo que se escribe, como se dice: `f'c`, `kg/cm²`, `km 102+350`, `5/8"`, `capítulo IV`, `plano_v2.dwg`, siglas, marcas de formato. |
| `src/lib.rs` | `Habla`: `abrir`, `decir`, `copiar`, `afinar`, `medir`; `voz()` y `nucleos()`. |
| `voces/` | Las 10 voces que trae (8 kB cada una) y sus créditos. |
| `examples/di.rs` | Para probarla desde la consola. |

### Los cambios que NO se pueden perder al subir de versión

1. **Se comía finales de frase.** El modelo cree que ha acabado en una coma. `model.rs` (`Reading`) mira por qué palabra
   va la atención y no le deja parar hasta la última (con paciencia de 15 pasos, para que no balbucee).
2. **Núcleos** (`pool.rs`): `possible()` y `set_limit(n)`; los hilos que sobran duermen del todo. En Apple y Android mira
   los núcleos grandes.
3. **`SDOT` en ensamblador** (`ops/simd_arm.rs`): la función de `std::arch` no es estable en Rust 1.97.
4. **Accelerate también en iOS** (`ops.rs`). Hay que enlazar el framework `Accelerate`.
5. Fuera CUDA, Metal, WebGPU y los diccionarios de chino y cantonés.

### Uso desde Rust

```rust
let h = voz_pokka::Habla::abrir(carpeta)?;          // 250 MB mientras vive
voz_pokka::nucleos(n);                              // lo que dijo `afinar` (guardado)
let v = voz_pokka::voz("es")?;                      // o la huella de una copiada
h.decir(texto, "es", &v, |pcm, palabras| {          // 24 kHz, un canal, f32
    sonar(pcm);                                     // cada trozo, en cuanto sale
    for p in palabras { resaltar(p.muestra, p.ini, p.fin); }  // bytes de `texto`
    sigue_vivo                                      // false: se calla
})?;
```

- **`decir` bloquea**: en su propio hilo, y de una en una (una cola para toda la app).
- `p.muestra` cuenta desde el principio de esa frase. `p.ini..p.fin` son bytes UTF-8 del texto original; Java, Kotlin y
  Swift cuentan en UTF-16, así que hay que pasarlos (ver `EnUtf16` en `habla.rs`).
- Una misma palabra escrita puede avisar varias veces («210 kg/cm²» son siete palabras dichas). Es lo esperado.

### El puente ya hecho

`apple/nucleo/pixpin-nucleo/src/habla.rs`. Lleva la lista de ficheros con su sha256, la comprobación, `HablaPokka` y
`hasta_donde_decir`. **Windows y Linux** pueden usar ese código casi tal cual, sin `uniffi`.

---

## 3. El modelo: qué se baja y de dónde

`https://huggingface.co/bgub/pokka/resolve/1d01f1defb43f71f35869675f0dd00be3a366ed1/pokka-mini-q8/<fichero>`

| Fichero | Bytes |
|---|---|
| `config.json` | 1 687 |
| `tokenizer-v5.json` | 961 201 |
| `assets/en_us.json.gz` | 1 347 651 |
| `assets/en_pos.bin.gz` | 1 217 674 |
| `assets/fr_ipa.json.gz` | 1 087 353 |
| `model.safetensors` | 151 480 484 |

Los sha256 están en `habla.rs` (`FICHEROS`). Reglas:

- **La revisión, fija** (nunca `main`): si cambian el modelo, no nos cambia a nosotros.
- Lo que no cuadra con su tamaño y su sha256 **no entra**. Se escribe a un `.parte` y se renombra.
- Se guarda en una carpeta con el nombre de la revisión, **fuera de las copias de seguridad**.
- **Se pregunta una sola vez**, la primera que hace falta una voz, con los megas de los dos motores juntos. Si dice que
  no, no se vuelve a preguntar: queda el botón en Ajustes.
- Mientras baja o si falta, **oye y habla el sistema**. Nunca se queda nadie esperando.

---

## 4. Hablar sin esperar

**De la IA a la voz**: `hasta_donde_decir(texto, primera)` dice cuántas letras (UTF-16) del texto acumulado se pueden
decir ya. 0: aún no.

- **La primera vez**, media frase: hasta la primera pausa con al menos 2 palabras o, sin pausas, a las 9 palabras.
- **Después**, frases enteras; si una se alarga, hasta su última coma pasadas 14 palabras.
- No corta en «3.5», «plano.dwg», «Ing. Ramos» ni «1. » de una lista.

```
resto += trozo_nuevo
mientras n = hasta_donde_decir(resto, !hubo) > 0:
    decir(resto[..n]);  resto = resto[n..];  hubo = true
al acabar: decir(resto)     // y si no hubo nada, la respuesta entera
```

**De la voz al altavoz**:

- Cada trozo suena en cuanto sale; no se espera a la frase.
- Lo siguiente se prepara **mientras suena** lo anterior: así no hay huecos entre frases.
- La velocidad (0,75× a 2×) se cambia **al sonar**, sin tocar el tono. No se vuelve a generar.
- Callar es al momento: se vacía el altavoz y se devuelve `false` en el siguiente trozo.
- **Hablarle encima la calla.** Sigue mandando la oreja que ya tiene cada sistema.
- **El eco**: donde el cancelador es nuestro (Android, Windows), hay que darle el PCM que suena. Ahora llega limpio, a
  24 kHz: pasarlo a 16 kHz y dárselo. Ya no hace falta decodificar un MP3 para sacar la envolvente.
- El modelo se abre al empezar a conversar (no en la primera palabra) y se suelta a los 2 minutos sin uso o si el
  sistema pide memoria.

---

## 5. Los núcleos

`afinar()` prueba con 1, 2, 3… hilos y se queda con el más rápido. Entre dos parecidos (menos del 8 %), el que gasta
menos. Tarda unos segundos: **una vez, tras bajar el modelo**, y se guarda.

Más núcleos hacen que hable **antes**, no que suene mejor: la voz que sale es la misma.

Veces más rápido que el habla, medido el 1-ene-2027:

| Hilos | Mac con Apple Silicon (GitHub, 3 núcleos) | Linux ARM (GitHub, 4 núcleos) | Servidor x86 con AVX2 (4 núcleos) |
|---|---|---|---|
| 1 | 3,0 | 2,8 | 3,4 |
| 2 | 5,7 | 5,2 | 4,5 |
| 3 | 6,7 | 7,2 | 8,9 |
| 4 | — | 9,3 | 9,6 |

La primera palabra sale entre 0,1 y 0,3 segundos después de pedirla. Son máquinas compartidas: los números bailan.

**No hay medidas de teléfonos todavía.** En el iPhone se ven en Ajustes › Voz y dictado. En Android hay que medir
al menos uno de gama baja antes de ponerla por defecto ahí.

Regla propuesta para aparatos lentos: si `afinar` da **menos de 1,3**, por defecto la voz del sistema, y Pokka se ofrece
con el aviso de que puede entrecortarse.

---

## 6. Copiar una voz

1. Grabar de 5 a 10 segundos (o elegir un audio): una persona, sin ruido.
2. Pasarlo a 24 kHz, un canal, `f32`, y llamar a `copiar`. Quita los silencios e iguala el volumen.
3. Devuelve la **huella**: 32 números cada 80 ms, unos 14–16 kB. Es todo lo que se guarda.
4. Esa huella se da en `decir` en lugar de una voz. **Sirve para todos los idiomas.**

Reglas:

- **Casilla obligatoria**: «Es mi voz, o tengo permiso de su dueño». Sin marcar, no se copia.
- La grabación se borra; la huella no sale del aparato. **No se sincroniza** hasta que se decida.
- Con menos de 3 segundos de voz limpia da error.

Formato en el disco: los `f32` seguidos, en little-endian, sin cabecera (`<id>.voz`), y una lista `voces.json` con
`[{"id": "...", "nombre": "..."}]`. Si cada sistema usa el mismo, el día que se sincronicen no habrá que convertir nada.

---

## 7. Cada sistema

### Android

- Copiar `librerias/voz-pokka` y añadir `src/jni.rs` como en `voz-tinyasr`: `crate-type = ["cdylib", "rlib"]`,
  `panic = "unwind"` y las páginas de 16 KB. Copiar también su `compilar.sh`.
- **`arm64-v8a`**: compila (comprobado con `cargo check`). En procesadores sin `dotprod` funciona, más despacio.
- **`armeabi-v7a`** (32 bits): compila, pero no tiene camino rápido. Ahí, la voz del sistema.
- El audio, con `AudioTrack` en modo `STREAM` y `ENCODING_PCM_FLOAT` a 24 kHz. La velocidad, con `PlaybackParams`.
- Dónde se enchufa: `HablaDeLaLlamada` y `SesionDeVoz` (llamada y agente), `VozDelAsistente` y `LectorEnVoz`
  (documentos). `EdgeVoz` queda detrás de Pokka en el APK general; en Google Play no está.
- `HablaDeLaLlamada.partir` y el primer trozo → `hasta_donde_decir`, para que todos corten igual.
- TinyASR ya es el único motor: no hay nada que cambiar.

### Windows

- Crate en `librerias/voz-pokka`; lo usa `crates/pindesk-voz` con un módulo `pokka.rs` al lado de `edge.rs` y `sapi.rs`.
  Compila para `x86_64-pc-windows-msvc` (comprobado con `cargo check`). Con AVX2 va por el camino rápido.
- Dónde se enchufa: `leer_en_voz.rs`, `llamada_con_ia/hablar.rs`, `conversacion.rs`, `agente_global.rs` y
  `ajustes_voz.rs`. Orden: **Pokka → Microsoft (si está encendida) → SAPI**.
- `Dicha` lleva `sobre` y `pcm`: salen del mismo audio de Pokka, sin decodificar nada.
- TinyASR: traer `librerias/voz-tinyasr` y ponerlo por defecto en lugar de Whisper.

### Linux

- Lo mismo que Windows, sin SAPI. Detecta los núcleos grandes de los procesadores híbridos.

### Mac

- El Swift del iPad vale casi igual: `Voz/VozPokka.swift` (`VozQueHabla` es un `AVSpeechSynthesizer` que habla con
  Pokka: basta con cambiar quién se crea), `Ajustes/VozEnAjustes.swift` y `Voz/MotorDeVoz.swift`.
- Cambiar `AVAudioSession` (no existe en el Mac) y enlazar `Accelerate`.

---

## 8. Lo hablado con la IA, aparte (importa para sincronizar)

Un mensaje **es de la IA del chat** si cumple una de estas tres:

1. lo escribió ella (`aparato == "IA"`);
2. es una nota que la menciona (`@asistente`);
3. lleva **`"conLaIa": true`** en `resto`. Es el campo nuevo.

`conLaIa` se pone en lo que se manda desde el lado de la IA **sin** mencionarla: una foto, un archivo, una tabla.
Los aparatos que no lo conocen lo conservan, porque `resto` viaja tal cual, y lo enseñan en el chat como hasta ahora.

**Qué se ve en cada lado**

| | Lado «Chat» | Lado «IA» |
|---|---|---|
| Nota mía normal | Sí | No |
| `@asistente …` y su respuesta | **No** | Sí |
| Foto o archivo con `conLaIa` | **No** | Sí |
| Lienzo, tabla o documento que **hizo** la IA | Sí | Sí |
| Mensajes fijados (la barra de arriba) | Sí | **No** |

Además:

- Escribir `@asistente` en el lado «Chat» lleva al lado «IA».
- Ir a un mensaje de la IA (desde Buscar o una cita) abre ese lado.
- La lupa de cada lado busca solo en lo suyo.
- Cada lado guarda su borrador y por dónde se iba leyendo.
- Con archivos y texto a la vez, **primero los archivos**: cuando la IA lee la pregunta, ya están.
- Lo que la IA **crea** mientras contesta no se marca: es del chat.
- El nombre del chat lleva un globito «✦ IA» en la esquina.
- El chat «Asistente» no se parte: ahí todo es la IA.

En el núcleo: `es_con_la_ia` (`asistente/chat.rs`), `ia_lo_nuevo_es_suyo` y el campo `con_la_ia` de `MensajeChat`.
En Android, `EntornoDelChat.esConLaIa` ya hace las reglas 1 y 2; falta la 3 y quitarlo del lado «Chat».

---

## 9. Tareas y Funciones del chat

**Tareas**

- Fuera deslizar para borrar y para marcar. Se marca en su círculo y se borra manteniendo pulsado.
- En las apariencias nuevas (Limpia y Sencilla), arriba no hay barra: «‹» y la lupa son botones sueltos, el título va
  suelto y más grande, y detrás hay un degradado del color del fondo. Abajo, lo mismo con la caja de escribir.

**Funciones** (el cuarto icono de un chat)

- **Cuadernos**: los del chat, con cuántas cosas llevan y los logos de las primeras. Botón «Nuevo cuaderno»: pide el
  nombre, lo crea y lo abre.
- **Grabaciones**: las clases y reuniones del chat. Botón «Grabar».
- Foto, archivo, cámara, nota, tabla y lista **no** van aquí: son del «+» de la caja de escribir.

---

## 10. Cómo comprobar que quedó bien

1. `POKKA_PRUEBA=<carpeta del modelo> cargo test --release --lib -p voz-pokka -p pokka-core -- --test-threads=1`
   (30 pruebas; sin la variable, las que piden el modelo no hacen nada).
2. `cargo run --release --example di <carpeta> nucleos`: la tabla de velocidad de esa máquina.
3. **Los finales**: `di <carpeta> es-m "Te quedan 3 pendientes: 1) Llamar al Ing. Ramos; 2) Revisar el encofrado del 2.º piso;
   3) Medir el eje B. El capítulo IV explica el 1.er paso, y el avance va del 45 % al 60 %."` tiene que llegar hasta
   «sesenta por ciento».
4. **Lo de la obra**: «El concreto es de f'c = 210 kg/cm²» → «efe prima ce… kilogramos por centímetro cuadrado».
5. Preguntar algo largo a la IA: empieza a hablar **antes** de que acabe de escribir.
6. Hablarle encima: se calla al momento.
7. En modo avión, con el modelo bajado: oye y habla igual.
8. Mandar una foto desde el lado «IA» y sincronizar: en el otro aparato también se queda en ese lado.

El flujo **`voz.yml`** del repositorio del iPad hace los puntos 1 y 2 en un Mac y en un Linux ARM.

---

## 11. Conversar deprisa (build 101)

Lo que hace que la charla conteste enseguida, por orden de lo que ahorra:

1. **El modelo**: hablando contesta el rápido del proveedor elegido (Haiku en Claude, Flash en DeepSeek), sin pensar y
   con esfuerzo bajo. «Piénsalo bien» usa el de siempre. (`agente_mac.rs`: `motor_del_agente`, `motor_rapido`.)
2. **La conexión no se cierra** entre preguntas, y al empezar la charla se manda lo fijo (instrucciones y herramientas)
   con `max_tokens: 0`: la nube lo deja leído y no cobra respuesta. Por eso, hablando, **las herramientas y las
   instrucciones son siempre las mismas** (`registro::hablando`, `planificador::HABLANDO`): si cambiaran de un turno a
   otro habría que leerlas de nuevo. Lo que cambia (dónde está, la página) va con la pregunta.
3. **Cerrar la frase según lo que dijo**: a los 200 ms de silencio se pasa a texto lo dicho (`EventoDeOreja::Pausa`) y se
   devuelve con `entendido(id, texto)`. Si suena acabada, se cierra a unos 420 ms; si acaba en «el», «de», «y»…, se le
   esperan 1.600. Sin texto, 700 como antes. Y aprende: si sigue justo después, espera algo más la próxima vez.
4. **Seguir hablando antes de que conteste** no pierde la primera mitad: se corta lo pedido y se juntan las dos.
5. **Sin foto si hay texto**: con la página escrita no se manda la captura, salvo que pregunte por una figura.
6. **La voz** arranca con las primeras seis palabras (o la primera coma).

**Dónde está**: cada turno lleva la pantalla, el documento, su página y el chat (`PildoraMac::donde`). El texto de la
página va si pregunta por ello o si en Ajustes se permiten los documentos en la nube; con «no», nunca.

**Manejar la app**: «siguiente página», «baja», «acerca», «vuelve», «modo oscuro»… se hacen sin modelo
(`manejo_dicho`, frase entera o nada); dicho de otra manera, el modelo usa `manejar_app`.

**La barra de conversar** (`BarraDeCharla.swift`): abajo y encima de todo, vaya donde vaya. La caja para escribirle (con
un botón para enseñarle una zona de la pantalla) y, debajo, ajustes de la voz, micrófono, altavoz (contestar solo por
escrito) y ✕. Los botones van sueltos, flotando. Con la
flecha se pliega: queda un redondel que se mueve, y la charla sigue. En un chat ocupa el sitio de su caja de escribir.
**Pulsar para hablar** (en los ajustes de la barra): solo oye con el micrófono pulsado, así no se oye a sí misma. En manos
libres, lo oído que se parece a lo que acaba de decir se descarta (`es_eco`). Lo hablado se guarda
en el chat desde el que se empezó (o en el del Asistente) con `ia_guardar_hablado`: dos notas del lado de la IA. Las
órdenes hechas al instante no se guardan.

## 12. Créditos obligatorios

En «Licencias» de cada app:

- **Pokka TTS**, Ben Gubler, Apache-2.0 (`pokka-core/LICENSE`).
- **Las voces** (`voces/CREDITOS.md`): casi todas son CC BY 4.0, que **obliga a nombrar** a sus autores.
- **Kyutai Mimi** (CC BY 4.0) y los diccionarios de Misaki (Apache-2.0) e ipa-dict (MIT).
- **TinyASR** (Apache-2.0).

En la política de privacidad: los modelos se bajan de Hugging Face (y TinyASR, también de GitHub), y la voz y el texto
se tratan en el aparato.

---

## 13. Sin decidir

- Si las voces copiadas se sincronizan entre aparatos.
- La versión grande de Pokka (497 MB): suena mejor según sus autores, pero no se ha probado aquí.
- Usar la tarjeta gráfica en iPhone. No se ha probado; con el procesador ya sobra velocidad en lo medido.
- Qué hacer en los Android de 32 bits: por ahora, la voz del sistema.

### Arreglos del 2-ene-2027 (versión 102)

- **DeepSeek escribe a veces la llamada en vez de hacerla** (`<｜｜DSML｜｜ invoke name="…">`). No se enseña ni se lee, y se
  convierte en la llamada que quería ser: `pindesk-ia/src/nube/dsml.rs`. También se quita del historial, o la imita.
- **Plegada**: los toques del redondel se medían donde nació, no donde se arrastró. La zona va **antes** del desplazamiento.
- **Un turno cortado que espera a la red** no bloquea el siguiente: a los 2,5 s se sigue con otro agente.
- **El micrófono** se vigila cada 2 s y se vuelve a encender si el sistema lo paró.
- **Pulsar para hablar**: se mantiene, o se toca una vez para hablar y otra para enviar.
- **Lo que contesta** va en una tarjeta opaca, se queda mientras se sigue hablando (también plegada) y se esconde con el ojo.
- **De noche, el degradado de arriba va sin desenfoque**, solo con el color del papel.

## 14. El compañero: señala, dibuja, recuerda y gasta poco (versión 102)

Pedido del usuario (2-ene-2027): un compañero que sabe más que tú y te ayuda a
estudiar, con su nombre y su puntero.

### Señala mientras habla

- El modelo mete marcas en lo que dice, delante de la frase que habla de eso:
  `{{caja x,y,ancho,alto}}`, `{{circulo …}}`, `{{resalta …}}`, `{{subraya …}}`,
  `{{punto x,y}}` (píxeles de la última imagen que le llegó), o un texto exacto:
  `{{subraya "plazo de doce meses"}}`. `{{nada}}` aparta el puntero. Las saca
  `pindesk_agente::senales` según llega el texto, aunque vengan partidas.
- No es una acción aparte: así no hay una vuelta más a la nube y va a la vez que
  la voz. Cada marca deja en el texto una letra invisible (`U+E000`…); al
  empezar a decir esa frase se mueve el puntero.
- `LoMirado` recuerda qué trozo de la pantalla era la imagen (entera, acercada o
  la zona que marcó el usuario) y qué hojas se veían. En un PDF el puntero se
  agarra a la hoja: sigue en su sitio al desplazarse y, si no se ve, se va a ella.
- Es temporal: se va al callar. Lo que pide dejar marcado va a la capa de tinta.
- Se llama «Pepe»; se cambia en Ajustes › Asistente o diciéndole «te llamas…».

### Edita aunque solo se esté leyendo

- La app dice qué hojas se ven (`HojaEnPantalla`), y con eso `marcar_en_imagen`
  ya sabe en qué página cae lo señalado. Antes contestaba que el documento no
  tenía capa de anotaciones.
- `dibujar`: un SVG que se convierte en figuras editables, en la página que ve, el
  lienzo abierto, el plano o, si no hay dónde, un lienzo nuevo
  (`agente_delante.rs`). Dibujando se usa el modelo bueno y pensando, con 9000
  tokens de sitio.
- El lector abierto tiene que volver a mirar qué hojas tienen tinta al recibir
  `PixPinDocumentoAnotado`: una hoja que no tenía no se veía hasta reabrir.

### Recuerda

- Es la memoria de siempre (`pindesk_ia::memoria`, ficheros del chat
  «Asistente»): ahora también la lee y la escribe el agente que habla.
- Al abrir saluda por el nombre y con lo que estaban estudiando; al acabar, una
  sola pregunta corta al modelo rápido guarda lo que dura.
- El texto de la memoria se lee al empezar y **no cambia durante la charla**.

### Gasta poco

DeepSeek y Claude no guardan la conversación: cada petición lleva todo, y lo que
empieza **exactamente igual** que la anterior se cobra a una fracción. Por eso:

1. El documento va entero **una sola vez** por conversación (hasta 120 000 letras),
   en su propio mensaje; después solo se dice en qué página está.
2. Lo ya mandado no se toca. Nada de quedarse con «los últimos 12 mensajes»: se
   guarda hasta 600 000 letras con DeepSeek (300 000 con Claude), y al llenarse se
   suelta la mitad de golpe.
3. Siempre las mismas herramientas y las mismas instrucciones. Lo que cambia en
   cada pregunta (la hoja de trabajo del chat) va **al final**, no delante.
4. Las imágenes viejas se quitan de tres en tres.

La prueba `el_documento_va_una_vez_y_lo_de_antes_no_se_toca` comprueba que cada
petición empieza igual que la anterior.

### Las marcas, finas (versión 103)

Tras probar la 102: el resaltado quedaba a un lado de lo señalado, no seguía al
plano al moverlo y en diagonal era un cuadro enorme.

- **Centrado**: las coordenadas del modelo son aproximadas. `agente_ajuste.rs`
  mira la foto con todos sus píxeles: separa el fondo, junta las manchas de
  dibujo, se queda con las que son de ahí (sin los bordes de la tabla ni las
  líneas que siguen de largo), completa la cifra o la ecuación cortada y da la
  caja justa. Si no hay nada claro (una foto), se queda como estaba.
- **En diagonal**: si girándola la caja ahorra mucho sitio, va girada; y una
  barra dentro de una figura toda unida se marca por su eje.
- Lo mismo para lo que queda guardado (`marcar_en_imagen`).
- **Sujeto**: `SujetaMarcas` en cada vista con cámara (plano, lienzo, modelo 3D,
  nube): pasa de la pantalla a su dibujo y al revés. Se clava con la cámara de
  **cuando la IA miró**, no la de cuando habla. En las listas, al contenido; en un
  PDF, a la hoja.
- **Marcas**: `resalta` (rotulador), `caja`, `circulo` (óvalo), `subraya`,
  `linea`, `flecha`, `llave`, `foco` (oscurece lo demás), `numero` y `punto`. Los
  números, las líneas y las flechas se acumulan mientras explica.

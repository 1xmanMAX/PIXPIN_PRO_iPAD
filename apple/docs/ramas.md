# Las ramas de PinDesk para iPhone y iPad

**23-dic-2026, el usuario: «unifícalas en una sola rama».** La principal es **`main`** y lo lleva todo. La
edición restringida ya no necesita rama: se compila desde `main` con *Actions › Run workflow › Edicion =
restringida* (pone `PINDESK_EDICION`). `restringida` solo se distingue en `apple/edicion.txt`; no tiene
nada que no esté aquí. `claude/vibrant-gates-0lx4dc` es donde se trabaja, y `main` se pone igual al acabar.

## La general y la de la App Store

**25-dic-2026, el usuario: «mantener la versión de la App Store separada de la versión general».** Salen
del **mismo código** (`main`); lo que cambia se elige al compilar y nunca se guarda en una rama, así que
lo probado en la general es lo que se sube.

| | **General** | **App Store** |
|---|---|---|
| Para qué | Probar todo lo nuevo, instalada a mano | La que se sube |
| Compilar | *Run workflow* tal cual | *Run workflow › version = **tienda*** |
| Identificador | `io.github.1xmanmax.pixpin` | `io.github.1xmanmax.pindesk` |
| Límite gratis y pago | No | Sí (`Cuenta/Compra.swift`) |
| Número | `0.x` de `project.yml` | `1.0.0` (`PINDESK_NUMERO`) |
| Sale como | `PinDesk-sin-firmar.ipa` | `PinDesk-AppStore-sin-firmar.ipa` |

- **Solo en la general**: las voces de Microsoft y saltar los anuncios de YouTube (`VersionDeLaApp`), que las
  condiciones de esos servicios no dejan en una app que se vende. La de la tienda lee con las voces de Apple.
- Las dos caben en el mismo iPhone y cada una tiene sus datos (App Group y avisos propios).
- Al montar el `.ipa` se comprueba que la general no cobra y que la de la tienda sí; si no, falla.
- Lo que solo deba ir en una se decide en el código con `Compra.activa` (la de la tienda).
- El identificador de la tienda no se puede cambiar después de publicarla.

---

Lo de abajo es como se hacía con dos ramas (8-nov-2026).

El usuario: «divídelo en dos ramas. Una rama en la que tengas todas las funciones bien actualizadas
de todo, de la Mac. Y la otra en la que solo tengas las funciones restringidas y las nuevas, así
las funciones restringidas como se está haciendo en Android también».

| Rama | Edición | Qué es |
|---|---|---|
| **`claude/vibrant-gates-0lx4dc`** | completa | **Todo, al día con el Mac** (y con él, con Windows). Aquí entra **todo lo nuevo**. |
| **`restringida`** | restringida | La misma, con `apple/edicion.txt` = `restringida`: **el catálogo del servidor decide qué se ve** (de fábrica: visores, asistente, tareas, cuenta y pines), como la rama `restringida` de Android y de Windows. |

## Cómo se diferencian

- **La edición** es una palabra en `apple/edicion.txt` (`completa` o `restringida`). El núcleo la lee al
  compilar (`nucleo/pixpin-nucleo/build.rs`, como `app/edicion.txt` → `BuildConfig.EDICION` de Android y
  `edicion.txt` de Windows); se puede forzar con la variable `PINDESK_EDICION`.
- **Qué se ve** lo decide `nucleo/pindesk-licencia` (el crate de Windows, tal cual: el catálogo y la
  licencia firmados con ECDSA P-256, los ids de Android y el catálogo de fábrica) desde
  `pixpin-nucleo/src/funciones_disponibles.rs`; en Swift, `Cuenta/Disponible.swift` (`ve` y `puede`).
  - **oculta**: no sale (ni con candado);
  - **gratis**: para todos;
  - **pro**: sale, pero sin Pro se ofrece Pro.
- En la **completa** todo se ve y se usa, y el catálogo no manda.
- En la **restringida**, como Android: sin chats, la pantalla principal es **Funciones** (sin lupa, «+» ni
  cámara; sincronizar solo si su id se ve), con «Abrir un archivo» y «Asistente»; cada mosaico, cada cosa
  de la hoja «Adjuntar» y cada botón del riel de los visores (marcador, lápiz, marco) mira su id.
- **La cuenta y el servidor** (Mac b69f72b, `cuenta.rs` del núcleo): Ajustes › General › Cuenta para
  entrar con el correo (un código de 6 cifras), el plan, el cupo del asistente y «Cómo tener Pro». Si la
  compilación trae `SERVIDOR_PINDESK` y `FIRMA_PUBLICA` (variables del repositorio, las de Android y
  Windows; la CI las pasa), la app pregunta al servidor al abrirse y cada 6 horas; sin ellas, manda el de
  fábrica. Lo guardado va cifrado (AES-GCM) con una llave que solo vive en el Llavero del aparato, y el
  catálogo y la licencia solo valen si su firma cuadra. «Entrar con Google» no está en iOS (el núcleo abre
  el navegador como en un ordenador).
- Nunca se borra nada del usuario: lo que deja de verse sigue en su sitio.

## Cómo se trabaja

1. Todo cambio (y lo que se trae del Mac, cada media hora) va a **`claude/vibrant-gates-0lx4dc`**.
2. Después, esa rama **se junta en `restringida`** (`git checkout restringida && git merge
   claude/vibrant-gates-0lx4dc`). Como la completa nunca toca `apple/edicion.txt`, juntar nunca choca.
3. Lo que solo es de la restringida se hace en `restringida`; nunca se junta `restringida` en la completa.
4. La CI (`.github/workflows/ipad.yml`) compila y prueba las dos; las capturas de `restringida` enseñan
   lo que ve esa edición.

# Las dos ramas de PinDesk para iPhone y iPad (8-nov-2026)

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
- **El servidor**: si la compilación trae `SERVIDOR_PINDESK` y `FIRMA_PUBLICA` (las de Android y
  Windows), la app pide `GET /v1/catalogo` al abrirse y cada 6 horas; sin ellas, manda el de fábrica.
  Lo bueno se guarda en `<datos>/cuenta/` y solo vale si su firma cuadra.
- Nunca se borra nada del usuario: lo que deja de verse sigue en su sitio.

## Cómo se trabaja

1. Todo cambio (y lo que se trae del Mac, cada media hora) va a **`claude/vibrant-gates-0lx4dc`**.
2. Después, esa rama **se junta en `restringida`** (`git checkout restringida && git merge
   claude/vibrant-gates-0lx4dc`). Como la completa nunca toca `apple/edicion.txt`, juntar nunca choca.
3. Lo que solo es de la restringida se hace en `restringida`; nunca se junta `restringida` en la completa.
4. La CI (`.github/workflows/ipad.yml`) compila y prueba las dos; las capturas de `restringida` enseñan
   lo que ve esa edición.

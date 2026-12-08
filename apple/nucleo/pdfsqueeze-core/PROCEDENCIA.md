# De donde sale este crate

Es una **copia** del nucleo de pdfsqueeze, el compresor de PDF del propio autor
de PixPin.

| | |
|---|---|
| Repositorio | `github.com/1xmanMAX/Thesis` (privado) |
| Rama | `claude/laughing-davinci-l4jl8f` (la de por defecto) |
| Commit | `2db0a8338af4b565e7787eba85d456d023025ea7` (2026-09-20) |
| Carpeta de origen | `crates/core` (paquete `pdfsqueeze-core`) |
| Licencia | MIT, ver `LICENSE` (copiado de la raiz de Thesis) |
| Copiado | 2026-09-24 |

## Por que copiado y no como dependencia git

El repositorio es privado. Una dependencia `git = "..."` obliga a tener
credenciales de GitHub para compilar: la CI y cualquier equipo sin ellas no
compilarian PixPin. Copiado, compila en cualquier sitio.

## Que se cambio respecto al original

Hasta el 2026-11-22, nada del codigo. Desde entonces, **la velocidad** (ver
«Cambios propios» abajo): **hay que subirlos a Thesis**, o la proxima copia
los borra. El `Cargo.toml` es propio: alli las versiones venian de
`[workspace.dependencies]` del workspace de Thesis y aqui estan escritas a mano,
con los mismos numeros y las mismas features salvo lopdf y flate2 (ver abajo).
La edicion se queda en 2021 (la de Thesis) y no en la 2024 del workspace de
PixPin.

### Cambios propios (2026-11-22): aligerar rapido

Medido con `examples/banco.rs` (corpus sintetico de `testgen` + PDF publicos),
el tiempo se iba en zopfli (40-60 s en un RFC de 311 paginas para ganar un
4,5 %), en la carrera de imagenes y en el MRC de los escaneos. Lo cambiado:

- `deflate.rs`: zlib-rs (feature `zlib-rs` de flate2, ya en el `Cargo.lock`)
  y **zopfli apagado en todos los perfiles** (`zopfli_iterations: 0`); un
  nivel rapido (`Effort::probe`, nivel 4) para comparar candidatos y el 9 solo
  para el ganador.
- `images/quality.rs`: SSIM en franjas (O(ancho) de memoria, mismos valores
  que las imagenes integrales) y el p10 por teselas en la misma pasada.
- `jbig2.rs`: contexto de la plantilla 0 deslizante (tres registros) en vez de
  16 lecturas por pixel.
- `mrc.rs`: el fondo y la tinta salen de una media por bloques con mascara
  (sin pintar la pagina a resolucion completa con cuatro imagenes integrales,
  ~140 MB a 300 ppp), la busqueda de capas poda lo que ya es mas grande que lo
  aprobado, y la mascara se codifica en otro nucleo mientras tanto.
- `images/race.rs`: busqueda de calidad JPEG por interpolacion (Illinois), sin
  pasar de la calidad del JPEG de origen a su misma resolucion
  (`encode::jpeg_quality`), Flate exacto de fotos solo si una muestra dice que
  puede ganar, y los extremos de la busqueda en paralelo si sobran nucleos.
- `images/classify.rs`: sin plano de luma entero; y el «gris exacto» se
  comprueba en todos los pixeles (con muestra podia convertir a gris una
  imagen con un pixel de color en el perfil sin perdida).
- `pipeline.rs` y `verify.rs`: sin copia entera del documento para verificar
  (el texto de cada pagina se lee antes, en paralelo), solo se vuelven a
  decodificar las imagenes que se escribieron, el PDF de salida se analiza una
  vez, y las imagenes van de mayor a menor, una a una, a los hilos.

### Cambios propios de Android (2026-12-06): más rápido aún

Hechos en PinDesk para Android (`herramientas/pdfsqueeze-android/pc/`, commit 42d29096) y **traídos aquí
tal cual el mismo día** (`src/`, `tests/` y `examples/banco.rs`); **todavía no en Thesis**: remuestreo propio idéntico byte a byte al de `image`, referencia SSIM y luma compartidas entre la
carrera y el MRC, `segment`/`masked_box` sin trabajo repetido, placements sin analizar páginas sin
XObjects, minificar con muestra, Flate final eligiendo entre los niveles 8 y 9 de zlib-rs, cancelar dentro
de cada imagen y contadores por fase. Lista por archivo, medidas y lo descartado: `PORTAR-AL-PC.md` (copiado de Android con
su nombre de allí). Sin dependencias nuevas.

En PixPin solo lo enlaza su propio ejecutable, `pindesk-aligerar.exe`
(`apps/pindesk-aligerar`), que `pixpinmax.exe` lanza como proceso desde
`apps/pindesk/src/aligerar.rs`. Asi el programa principal no carga ~1,8 MB en
cada arranque, y como el perfil release es `panic = "abort"`, un PDF que haga
entrar en panico al lector de PDF mata al compresor y no a la aplicacion. Es lo
mismo que hace Android con su proceso `:pdfsqueeze`. Una prueba de
`apps/pindesk/tests/capas.rs` vigila que `pixpin` no lo enlace.

## Como actualizarlo

```sh
gh repo clone 1xmanMAX/Thesis thesis
cd thesis && git log -1 --format=%H          # el commit nuevo
rm -rf "<pixpin>/crates/pdfsqueeze-core/src" "<pixpin>/crates/pdfsqueeze-core/tests"
cp -r crates/core/src crates/core/tests "<pixpin>/crates/pdfsqueeze-core/"
cp LICENSE "<pixpin>/crates/pdfsqueeze-core/LICENSE"
```

Despues:

1. Comparar `crates/core/Cargo.toml` y el `[workspace.dependencies]` de Thesis
   con el `Cargo.toml` de aqui, y copiar a mano cualquier dependencia nueva.
2. Apuntar el commit nuevo en la tabla de arriba.
3. `cargo test -p pdfsqueeze-core -p pindesk-aligerar -p pindesk --no-fail-fast -- --test-threads=1`
   y `cargo deny check` (una dependencia nueva tiene que tener licencia de la
   lista de `deny.toml`).

## Lo del Cargo.toml que no es como en Thesis

- **flate2 con `zlib-rs`.** Rust puro (una version de zlib-ng), ya en el
  `Cargo.lock` por `pindesk-hojas`; comprime y descomprime 1,5-3 veces mas
  rapido que miniz_oxide al mismo nivel.

- **lopdf 0.42 en vez de 0.36.** La 0.36 tiene el aviso RUSTSEC-2026-0187 (un
  PDF con arrays anidados miles de veces agota la pila y aborta el proceso) y
  `cargo deny` la rechaza. Con la 0.42 el codigo compila sin tocar una linea y
  las 21 pruebas de pdfsqueeze siguen en verde (medido en Thesis y aqui). Al
  actualizar, conviene subir tambien la de Thesis.
- **La licencia de jpeg-encoder** es `(MIT OR Apache-2.0) AND IJG`: parte de su
  codigo viene de la libjpeg. `deny.toml` la permite solo para ese crate. La
  licencia IJG pide decirlo en la documentacion: *este programa se basa en
  parte en el trabajo del Independent JPEG Group*.

## Pruebas en depuracion

pdfsqueeze cuenta con la aritmetica del release, que da la vuelta sin avisar (la
imagen integral de `mrc.rs` resta `u32` que se envuelven a proposito). En Thesis
las pruebas se corren con `--release`; aqui el `Cargo.toml` del workspace le
quita a este paquete las comprobaciones de desbordamiento tambien en
depuracion (`[profile.dev.package.pdfsqueeze-core]`), para que
`cargo test -p pdfsqueeze-core` pruebe el mismo codigo que va en el ejecutable.

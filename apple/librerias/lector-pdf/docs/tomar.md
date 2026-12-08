# Tomar del PDF (dic-2026)

> El usuario: «todo elemento de un PDF lo dibujamos según su posición y fórmulas matemáticas; una vez dibujados, ¿no
> podríamos seleccionarlos y hacer un recorte de esas fórmulas de dibujo del elemento, y extraer fórmulas matemáticas
> complejas, gráficas de funciones o imágenes?»

La página ya está interpretada en una lista de dibujo (`dibujo::lista::Lista`). Cada orden lleva su forma, su matriz,
su pintura, su recorte y su caja. Desde ahora, la lista lleva también un `InfoGlifo` por cada letra: fuente, código,
texto, cuerpo, origen y fin del avance. **Tomar** consiste en consultar esa lista y volver a escribir lo elegido. Todo
está en `src/dibujo/tomar.rs`; las pruebas, con PDF generados en el propio código, están en `tests/tomar.rs`.

## Consultas

| Función | Qué da |
| --- | --- |
| `elementos(doc, i)` | Todos los elementos de la página `i`. Cada uno tiene su clase (trazado, glifo, imagen o sombreado), su caja ya recortada, el relleno o el trazo, el grosor, la matriz y el recorte. Los glifos añaden fuente, código, texto y posición; las imágenes, su resolución original. |
| `en_punto(p, x, y, tol)` | Lo que **pinta de verdad** bajo el punto. Se rasteriza la forma en un cuadrado de 8×8, así que no basta con estar dentro de la caja. Lo de más arriba sale primero. |
| `en_region(p, i, poligono)` | Lo que queda dentro de un rectángulo o de un lazo: el centro tiene que caer dentro y el área no puede pasar de 1,5 veces la de la caja. En un escaneado se toma la imagen con el lazo como recorte. |
| `agrupar(p, i, x, y, tol, nivel)` | El grupo que corresponde a un toque (ver la heurística). |
| `seleccion_json` / `elementos_json` | Lo mismo, en JSON, para la app y la interfaz C. |

Las coordenadas son **puntos de la vista**: desde arriba a la izquierda de lo que se ve, ya girado y recortado como se
muestra.

## La heurística del agrupado al tocar

1. **La semilla** es lo que pinta bajo el dedo: el elemento de más arriba que no sea un fondo (un relleno blanco o algo
   que ocupa casi toda la página).
   - Si nada pinta bajo el dedo, se toma el elemento más pequeño cuya caja contiene el punto.
   - Si tampoco hay ninguno, se toma el más cercano a 3 veces la tolerancia.
   - Una imagen puede ser semilla aunque ocupe toda la página (un escaneado).
2. **El modo** se decide por la semilla:
   - **Fórmula**:
     - una letra de matemáticas, reconocida por su fuente (CMMI, CMSY, CMEX, MSAM, STIX, Cambria Math, Symbol…) o por
       su carácter (griego, operadores, flechas);
     - una cifra o un signo;
     - una letra de texto pegada a las anteriores;
     - un trayecto pequeño (≤ 40 pt) con letras a medio cuerpo, como una barra de fracción o una raíz.
   - **Texto**: cualquier otra letra. El grupo es el renglón.
   - **Gráfica**: cualquier otro trayecto.
   - **Imagen**: una imagen.
3. **Crecer** por vecinos, buscándolos en una rejilla de la página. Las reglas de unión dependen del modo:
   - **Letra con letra en una fórmula**: hasta 0,45 cuerpos de distancia.
     - Una letra de texto solo entra si su palabra tiene 3 letras o menos («sin», «log», «lim») y además está pegada
       (≤ 0,25 cuerpos, menos que el espacio entre palabras) o apilada.
     - Una palabra de 4 letras o más es texto y corta el grupo.
   - **Letra con trazado**:
     - en una fórmula, hasta 0,45 cuerpos, para barras, raíces y paréntesis dibujados de 8 cuerpos o menos;
     - en una gráfica, hasta 0,9 cuerpos, para los rótulos de los ejes y de las marcas.
   - **Trazado con trazado** (continuidad): hasta max(1,5 pt, 0,2 % de la diagonal de la página). Así se unen ejes,
     curvas, marcas, rejilla y leyenda.
   - **En el modo texto**, el renglón: letras a 0,6 cuerpos o menos sobre la misma línea base.
   - Un fondo, o algo que ocupa casi toda la página, no une nada.
4. Si una «fórmula» acaba con 3 o más trazados largos (más de 4 cuerpos), era una gráfica y se repite el paso 3 en modo
   gráfica.
5. Se añade lo que quede dentro de la caja del grupo, como el fondo blanco de una gráfica o una marca suelta.

**Niveles** (los botones «−» y «+» de la app):

| Nivel | Qué elige |
| --- | --- |
| 0 | Solo el elemento tocado. |
| 1 | El grupo. Es el nivel por defecto. |
| 2 | Algo más amplio: distancias × 2,2; en texto, el párrafo. |
| 3 | El bloque: distancias × 5, uniendo también imágenes y palabras. |

### Límites conocidos

- **Fórmulas en línea** dentro de un párrafo: con fuentes TeX se separan bien del texto. Con una sola fuente para todo
  (por ejemplo, una fórmula escrita en Times cursiva en Word), la fórmula y las palabras cortas de al lado («y», «de»)
  pueden quedar juntas. En ese caso se ajusta con «−» o con el rectángulo o el lazo.
- **Fórmulas con mucho aire**, como matrices con columnas separadas más de 0,45 cuerpos: el nivel 1 puede quedarse con
  una columna. El nivel 2 las junta.
- **Gráficas sin ejes que se toquen**, como puntos sueltos de un diagrama de dispersión sin marco: cada punto queda
  aparte. Se usa el rectángulo.
- **Gráficas hechas imagen** (un PNG incrustado): se toman como imagen, con su original.
- **Páginas escaneadas**: no hay elementos, solo la imagen. Se recorta como imagen y la app lo avisa.
- **Texto en orden de lectura**: se ordena por renglones (línea base) y se pone un espacio cuando el hueco supera 0,25
  cuerpos. No reconoce columnas ni la estructura de las fórmulas (un índice sale en el mismo renglón o en el de abajo).

## Exportar

| Formato | Cómo sale |
| --- | --- |
| **SVG propio** (`svg`) | Marcado con `data-pindesk="tomar-1"`, con `viewBox` en puntos (la caja de lo elegido con medio punto de margen). Usa `path` con su `transform="matrix(…)"`, recortes como `clipPath` anidados, imágenes en `data:` y, si se pide, el texto invisible encima. Es lo que la app guarda como **figura vectorial** de «Mías». |
| **PDF de una página** (`pdf`) | Con un escritor propio. Lleva solo lo elegido, con el texto como contornos y, opcionalmente, también como texto invisible (Helvetica, modo 3 Tr, WinAnsi) para buscarlo y copiarlo. Las imágenes van en Flate con su SMask, y el JPEG tal cual. |
| **PNG** (`png`) | A cualquier escala, con fondo transparente. Mide `ceil(caja × escala)`. |
| **Original** (`original`) | La imagen a su resolución: el **JPEG en bruto** si es DCT en Gris o RGB y sin máscaras; si no, un PNG. |
| **Texto** (`texto`) | En orden de lectura. |

**Opciones** (`Opciones`):

- recolorear todo a un color (incluidas las máscaras de esténcil, pero no las fotos);
- quitar los rellenos blancos;
- grosor mínimo de línea;
- texto invisible en el PDF y en el SVG.

**Lo que no se conserva en vectores**: la transparencia de grupo y los modos de mezcla. Las máscaras suaves y los
sombreados se rasterizan dentro del SVG o del PDF como recurso.

Fidelidad, comprobada en `tests/tomar.rs` y en la app (`TomarDelPdfTest`): el PDF y el SVG exportados, vueltos a
pintar, coinciden con el PNG del motor **a menos de un píxel**.

## API

- **Rust**: `pixpinpdf::dibujo::tomar`.
- **JNI** (`src/jni_tomar.rs`, opción `jni`): `com.forge.pixpin.pdf.nativo.PdfTomarNativo` (`tocar`, `region`,
  `elementos`, `exportar`, `original`, `texto`).
- **C** (`src/capi.rs`, opción `c`, `include/pixpinpdf.h`): las funciones `pxpdf_tomar_*` (`tocar`, `region`,
  `elementos`, `exportar`, `original`, `texto`). La memoria que devuelven se suelta con `pxpdf_liberar(p, largo,
  es_cadena)`.

## Siguiente paso posible

**Convertir una fórmula a LaTeX.** Ya se tienen las letras con su fuente, su código, su texto y su posición, además de
las barras y las raíces. El paso que falta es reconstruir la estructura: fracciones (lo que hay por encima y por
debajo de una barra), índices (cuerpo menor y línea base desplazada), raíces, matrices (rejilla de columnas) y
símbolos grandes (CMEX). Se puede hacer de forma determinista con esas mismas reglas de geometría.

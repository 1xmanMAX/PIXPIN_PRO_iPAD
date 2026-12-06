# Cómo usar `lector-pdf` fuera del teléfono (PC: Windows, macOS, Linux)

`lector-pdf` es una librería de Rust **sin nada de Android**: el puente JNI (`src/jni.rs`, `src/jni_dibujo.rs`) va
detrás de la opción `jni` y lo demás es Rust puro (más `rayon` detrás de `paralelo`). Se compila igual para el
teléfono y para el escritorio; comprobado (dic-2026, `cargo check --locked --lib --no-default-features --features
paralelo`) en `x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`,
`x86_64-unknown-linux-gnu` y `aarch64-unknown-linux-gnu`. Las pruebas (`cargo test --release`) corren en el host.

## Cómo la trae el PC (convención PROCEDENCIA / SINCRONIA)

Como las demás librerías compartidas (`lector-cad`, `lector-ecw`…), el PC (`PIXPIN_PRO_WINDOWS`) guarda una **copia**
de la carpeta en su `librerias/lector-pdf` y apunta en su `librerias/SINCRONIA.md` de qué commit de aquí viene. Al
copiar:

1. Copiar la carpeta entera menos `target/` (y sin `compilar.sh`, que es del NDK).
2. En el PC, depender de ella por ruta y **sin** la opción `jni`:

   ```toml
   [dependencies]
   lector-pdf = { path = "../librerias/lector-pdf", default-features = false, features = ["paralelo"] }
   ```

   (el nombre de la crate en el código es `pixpinpdf`). La opción `hayro` no hace falta: solo sirve para la prueba
   diferencial de los decodificadores de imagen.
3. Anotar en el `PROCEDENCIA.md` de las dos copias el commit y la fecha («Igual que la del PC (fecha)», como en
   `lector-cad`), y que `cargo test --release` pasa en los dos lados. Lo que se arregle en un lado se copia de vuelta
   igual: el código es uno solo.

Los datos que la librería guarda en disco (índices `.pxix`, capas de OCR `.pxocr`) llevan una huella del PDF y no
dependen de la plataforma (todo en little-endian y comprimido con Deflate): un índice hecho en el teléfono vale en
el PC y al revés.

## La API

```rust
use pixpinpdf::{Documento, dibujo, ocr};

// Abrir (perezoso: lee el índice del archivo y nada más; los > 8 MB se mapean). `None`: contraseña vacía.
let doc = Documento::abrir("plano.pdf", None)?;
let n = doc.num_paginas();
let (ancho_pt, alto_pt) = doc.pagina(0).unwrap().tamano();   // lo que se ve (CropBox, ya girada)

// Texto con cajas, en orden de lectura (renglones → palabras, puntos desde arriba a la izquierda).
let t = doc.texto_de_pagina(0)?;
for l in &t.lineas { println!("{} {:?}", l.texto, l.caja); }

// Buscar en todo el documento, con índice en disco (carpeta de la caché de la app) y 4 hilos.
let aciertos = doc.buscar("cimentación", Some(std::path::Path::new("cache/pdf")), 4, 2000)?;

// Dibujar: una página entera a 2 px por punto, o una tesela con su transformación (vista → píxeles).
let (w, h, rgba, informe) = dibujo::dibujar_pagina(&doc, 0, 2.0)?;      // RGBA premultiplicado
let mut tesela = vec![0u8; 512 * 512 * 4];
dibujo::dibujar(&doc, 0, [8.0, 0.0, 0.0, 8.0, -1024.0, -512.0], 512, 512, &mut tesela, Some([255; 4]), None)?;
// `informe.avisos` (ver dibujo::lista::aviso): LIMITE, FUENTE… para decidir si mostrar un aviso.

// Memoria: tope de la caché de listas e imágenes, y topes duros de una página (tiempo, bytes de lista).
doc.dibujo_topes_de_pagina(30_000, 512 << 20);

// Escaneados: la capa de texto de OCR (la hace el OCR del PC; la librería la guarda y la usa para todo).
ocr::poner_carpeta(Some(std::path::Path::new("datos/pdf-ocr")));
for i in doc.paginas_sin_texto() {
    // renglones: palabras con su caja en fracciones (0–1) de lo que se ve de la página
    let renglones = vec![ocr::RenglonOcr { palabras: vec![("Hola".into(), [0.1, 0.1, 0.2, 0.13])] }];
    doc.poner_ocr(i, &renglones)?;
}
```

Hilos: `Documento` es `Sync`; se pueden pintar teselas de la misma página en varios hilos a la vez (es lo que hace el
teléfono). La cancelación va por un `AtomicBool` por tarea (el último argumento de `dibujar`) o por
`Documento::cancelar()` para todo.

### Decodificadores de imagen sueltos

También se pueden usar solos (`pixpinpdf::codecs`), sin PDF:

| módulo | entrada | salida |
|---|---|---|
| `codecs::ccitt::decodificar(datos, &Parametros)` | G3 1D/2D, G4 | filas de bits |
| `codecs::jbig2::decodificar_pdf(datos, globales)` / `decodificar_archivo(datos)` | JBIG2 incrustado o archivo `.jb2` | `Mapa` de bits (1 = negro) |
| `codecs::jpx::decodificar(datos, &Opciones { reducir, max_pixeles, .. })` | JP2 / J2K | `Imagen` de 8 bits entrelazada, alfa, espacio, ICC, a 1/2^r si se pide |

## Lo que el PC no tiene que hacer como el teléfono

- No hace falta `compilar.sh` ni el NDK: `cargo build --release` en la máquina.
- La selección de hilos (`hilos` de `buscar`/`indexar`) en el teléfono depende de la RAM; en el PC se puede usar el
  número de núcleos.
- PdfRenderer (la red de seguridad del teléfono) no existe en el PC: si una página avisa `LIMITE`, se puede subir el
  tope (`dibujo_topes_de_pagina`) o pintarla igual con lo que dio.

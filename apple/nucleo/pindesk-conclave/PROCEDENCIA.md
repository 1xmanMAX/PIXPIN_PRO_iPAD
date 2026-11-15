# De donde sale este crate

Es el **puerto a Rust** de `app/src/main/java/com/forge/pixpin/conclave/` de PinDesk para Android (repositorio
`PIXPIN_PRO_ANDROID`, version 0.210), del mismo autor y con la misma licencia (`LicenseRef-PinDesk-Propietaria`).

| | Commit de Android |
|---|---|
| Descifrar PDF y Office con contrasena, desde las especificaciones | `396fa3a3` |
| Los visores piden la contrasena (`ArchivosConClave`, `Descifrados`) | `f41a2255` |
| PDF de LibreOffice, qpdf, PDFBox, iText y Acrobat, tambien remendados | `fea776b0` |
| Excel antiguo con RC4 CryptoAPI y VelvetSweatshop; la vida de la copia en claro | `8cd06373` |
| Lo cifrado que no se entiende no pasa por plano; contrasena frente a danado | `a84b2898` |
| Candado en las miniaturas, el asistente lee lo abierto, no se hace proyecto | `0025e6a7` |

## Sala limpia

Android lo escribio **desde las especificaciones publicas**, sin mirar el codigo de nadie: PDF 1.7 / ISO 32000-2
§7.6 («Standard security handler», algoritmos 1, 2, 2.A, 2.B, 6 y 7), [MS-OFFCRYPTO] (Agile, Standard, RC4 y
RC4 CryptoAPI), [MS-XLS] 2.2.10 y [MS-CFB]. Este puerto sigue el Kotlin linea a linea (los nombres son los mismos:
`Manejador`, `Reescritura`, `CompuestoOle`, `EsquemaXls`…) y la sintaxis del PDF sigue al lector propio de
`pindesk-pdf` (`union.rs`, puerto de `PdfUnion.kt`). Los cifrados de bloque y los hashes son de RustCrypto (`aes`,
`sha1`, `sha2`, `md-5`; MIT o Apache-2.0); RC4 se escribe a mano, como en Android.

## Las muestras

`muestras/` es `app/src/test/resources/con-clave/` de Android, tal cual (436 KB). Todas salen de un texto conocido
(«PinDesk secreto 42»), nunca de un archivo de nadie, y las cifraron herramientas **ajenas** a la aplicacion (pypdf,
qpdf, fpdf2, reportlab, LibreOffice, PDFBox, iText 5 y msoffcrypto-tool) para que un mismo error no se cuele a la vez
en el cifrado y en el descifrado. Como se hicieron: `muestras/generar.py`,
`muestras/herramientas/generar_herramientas.py` y `muestras/herramientas/GenerarConJava.java`. Las pruebas son las de
`ConClaveTest.kt`, `PdfDeHerramientasTest.kt`, `XlsConClaveTest.kt` y `ArchivosConClaveTest.kt`.

## Lo que no

Como en Android: el manejador de clave publica del PDF (certificados) y los `.doc`/`.ppt` antiguos con contrasena
(la aplicacion no los ensena por dentro ni sin ella).

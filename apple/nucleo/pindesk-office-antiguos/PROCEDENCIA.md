# De donde sale este crate

Es el **puerto a Rust** de `app/src/main/java/com/forge/pixpin/office/antiguos/` y de `motor/LectorXlsb.kt` de
PinDesk para Android (repositorio `PIXPIN_PRO_ANDROID`), del mismo autor y con la misma licencia
(`LicenseRef-PinDesk-Propietaria`).

| | Commit de Android |
|---|---|
| Word 97-2003 y 6/95, RTF, OpenDocument texto | `cc31babd`, `684fdc44` |
| PowerPoint 97-2003 y OpenDocument presentacion | `8a1a34ce`, `ce99cd6a` |
| OpenDocument hoja, Excel binario `.xlsb` y escritor `.xlsx` | `15b0c5bd`, `65d8d405` |
| Reconocimiento por dentro de los archivos sin extension; avisos | `c19b0eb7` |

## Sala limpia

Android escribio estos lectores **desde las especificaciones publicas**: [MS-CFB], [MS-DOC], [MS-PPT], [MS-ODRAW] y
[MS-XLSB] de Microsoft (Open Specifications), ECMA-376 (para escribir las copias `.docx`, `.pptx` y `.xlsx`), OASIS
OpenDocument 1.2/1.3 y RTF 1.9.1. No se leyo ni copio codigo de LibreOffice, AbiWord, Apache POI ni de ningun otro
lector. Este puerto sigue el Kotlin linea a linea; el compuesto OLE y el analizador XML son los de `pindesk-hojas` y
`pindesk-docs`. Dependencias externas: `zip`, `flate2`, `base64` y `encoding_rs` (MIT o Apache-2.0), ya presentes en
el espacio de trabajo.

## Las muestras

`pruebas/antiguos/` es la carpeta de muestras de Android, tal cual: documentos inventados para las pruebas, nunca un
archivo de nadie. LibreOffice se uso **solo como conversor** (`pruebas/hacer-antiguos.sh`) para pasarlos a `.doc`,
`.ppt`, `.odt`...; los cifrados salen de `pruebas/cifrar-con-uno.py` y los compuestos minimos de
`pruebas/cfb_minimo.py`. Nada de eso forma parte de la aplicacion.

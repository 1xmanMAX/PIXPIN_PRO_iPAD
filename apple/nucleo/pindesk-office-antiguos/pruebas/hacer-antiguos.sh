#!/bin/sh
# Rehace los fixtures de las pruebas de pindesk-office-antiguos (pruebas/antiguos/; copiados de Android, mismos guiones): documentos con contenido inventado
# (hacer-antiguos.py) pasados con LibreOffice —solo como conversor de formatos, sin copiar nada de su código— a .doc,
# .odt, .fodt, .rtf, .ppt, .odp, .xls y .fods, más sus variantes con contraseña (LibreOffice por UNO) y un .ppt marcado
# como cifrado (LibreOffice no cifra los .ppt). El .ppt se adelgaza: sin la miniatura de SummaryInformation.
set -e
AQUI=$(cd "$(dirname "$0")" && pwd)
TMP=$(mktemp -d)
export HOME="$TMP/casa"
python3 -I "$AQUI/hacer-antiguos.py" "$TMP"
cd "$TMP"
for par in "documento.docx doc" "documento.docx odt" "documento.docx fodt" "documento.docx rtf" \
           "presentacion.pptx ppt" "presentacion.pptx odp" "libro.xlsx xls" "libro.xlsx fods" "libro.xlsx ods"; do
    set -- $par
    soffice --headless --convert-to "$2" "$1" >/dev/null 2>&1
done
soffice --headless --infilter="HTML (StarWriter)" --convert-to "doc:MS Word 97" complejo.html >/dev/null 2>&1
python3 -I "$AQUI/cfb_minimo.py" adelgazar presentacion.ppt presentacion-fina.ppt "Current User" "PowerPoint Document" "Pictures"
python3 -I "$AQUI/cfb_minimo.py" cifrar-ppt presentacion-fina.ppt cifrado.ppt
# Con contraseña («cometa»), por UNO: storeToURL con Password.
/usr/bin/python3 "$AQUI/cifrar-con-uno.py" "$TMP/casa-uno" documento.docx cifrado.doc "MS Word 97" documento.docx cifrado.odt writer8 \
    presentacion.pptx cifrado.odp impress8 libro.xlsx cifrado.xls "MS Excel 97"
D="$AQUI/antiguos"
mkdir -p "$D"
cp documento.doc documento.odt documento.fodt documento.rtf presentacion.odp libro.xls libro.fods libro.ods complejo.doc \
   cifrado.doc cifrado.odt cifrado.odp cifrado.xls cifrado.ppt "$D/"
cp presentacion-fina.ppt "$D/presentacion.ppt"
rm -rf "$TMP"
ls -l "$D"

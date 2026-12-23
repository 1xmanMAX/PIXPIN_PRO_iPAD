#!/usr/bin/env python3
"""**Muestras pequenas de cada formato que abre PixPin** (una por extension,
`muestra.<ext>`), para las pruebas de integracion
(`app/Tests/PixPinKitTests/FormatosYFuncionesTests.swift`) y las capturas de
cada formato abierto en el simulador (`herramientas/app.sh capturas`).

    apple/herramientas/muestras-formatos.py [carpeta]

Por omision escribe en `app/Tests/PixPinKitTests/Muestras/`, que va en el
repositorio: las pruebas y las capturas usan esas, asi que esto solo hace
falta para rehacerlas.

- Con la biblioteca estandar: texto (txt, md, html, csv), PDF, Office minimo
  valido (docx, xlsx, pptx), EPUB, zip, planos (dxf), 3D (obj, stl, ifc,
  landxml, usdz), lienzo (excalidraw), png y wav.
- Con Pillow, si esta: jpg, gif, webp, tiff. Con `ffmpeg`, si esta: m4a,
  mp3, mp4, mov. En un Mac, si faltan: `sips` (jpg, gif, tiff, heic) y
  `afconvert` (m4a).
- El `.pixpin` y el `.pixpin2d` los escribe el nucleo (no se rehacen aqui).

Cada texto lleva una palabra que solo esta en el ("girasol" + formato) para
que «Buscar en todo» las encuentre.
"""

import io
import json
import os
import shutil
import struct
import subprocess
import sys
import wave
import zipfile
import zlib
import math

AQUI = os.path.dirname(os.path.abspath(__file__))
POR_OMISION = os.path.join(AQUI, "..", "app", "Tests", "PixPinKitTests", "Muestras")


def escribir(carpeta, nombre, datos):
    ruta = os.path.join(carpeta, nombre)
    modo = "wb" if isinstance(datos, (bytes, bytearray)) else "w"
    with open(ruta, modo, **({} if modo == "wb" else {"encoding": "utf-8", "newline": "\n"})) as f:
        f.write(datos)
    return ruta


def zip_de(entradas, primero_sin_comprimir=None):
    """Un zip en memoria; `primero_sin_comprimir` (el `mimetype` del EPUB)
    va el primero y guardado tal cual."""
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
        if primero_sin_comprimir:
            n, d = primero_sin_comprimir
            z.writestr(zipfile.ZipInfo(n, date_time=(2026, 11, 1, 0, 0, 0)), d, compress_type=zipfile.ZIP_STORED)
        for n, d in entradas:
            z.writestr(zipfile.ZipInfo(n, date_time=(2026, 11, 1, 0, 0, 0)), d, compress_type=zipfile.ZIP_DEFLATED)
    return b.getvalue()


# ---------------------------------------------------------------- imagenes

def png(ancho=160, alto=120):
    """Un PNG RGB: degradado con una franja (que se vea algo en la captura)."""
    filas = bytearray()
    for y in range(alto):
        filas.append(0)
        for x in range(ancho):
            r = 40 + (x * 200) // ancho
            g = 90 + (y * 120) // alto
            b = 200 if abs(x - y) < 12 else 120
            filas += bytes((r, g, b))
    def trozo(tipo, datos):
        c = struct.pack(">I", len(datos)) + tipo + datos
        return c + struct.pack(">I", zlib.crc32(tipo + datos) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + trozo(b"IHDR", struct.pack(">IIBBBBB", ancho, alto, 8, 2, 0, 0, 0))
            + trozo(b"IDAT", zlib.compress(bytes(filas), 9)) + trozo(b"IEND", b""))


# ---------------------------------------------------------------- sonido

def wav(segundos=1.0, hz=440, muestreo=22050):
    b = io.BytesIO()
    with wave.open(b, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(muestreo)
        n = int(segundos * muestreo)
        w.writeframes(b"".join(struct.pack("<h", int(12000 * math.sin(2 * math.pi * hz * i / muestreo)))
                               for i in range(n)))
    return b.getvalue()


# ---------------------------------------------------------------- Office

TIPOS_XML = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'


def docx():
    tipos = TIPOS_XML + (
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
        '</Types>')
    rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>'
        '</Relationships>')
    def parrafo(t, negrita=False, estilo=None):
        p = '<w:p>'
        if estilo:
            p += f'<w:pPr><w:pStyle w:val="{estilo}"/></w:pPr>'
        p += '<w:r>'
        if negrita:
            p += '<w:rPr><w:b/></w:rPr>'
        return p + f'<w:t xml:space="preserve">{t}</w:t></w:r></w:p>'
    cuerpo = (parrafo("Informe de la obra", negrita=True, estilo="Heading1")
              + parrafo("Este documento de Word de muestra dice girasolword para buscarlo.")
              + parrafo("Segundo parrafo: el forjado se hormigono el lunes y la cubierta el viernes."))
    doc = TIPOS_XML + (
        '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
        f'<w:body>{cuerpo}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>'
        '<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>')
    return zip_de([("[Content_Types].xml", tipos), ("_rels/.rels", rels), ("word/document.xml", doc)])


def xlsx():
    tipos = TIPOS_XML + (
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
        '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
        '<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>'
        '</Types>')
    rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>'
        '</Relationships>')
    libro = TIPOS_XML + (
        '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" '
        'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
        '<sheets><sheet name="Partidas" sheetId="1" r:id="rId1"/></sheets></workbook>')
    libro_rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>'
        '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>'
        '</Relationships>')
    textos = ["Partida", "Importe", "girasolexcel cemento", "Arena"]
    compartidos = TIPOS_XML + (
        f'<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="{len(textos)}" uniqueCount="{len(textos)}">'
        + "".join(f"<si><t>{t}</t></si>" for t in textos) + "</sst>")
    hoja = TIPOS_XML + (
        '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
        '<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>'
        '<row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2"><v>120.5</v></c></row>'
        '<row r="3"><c r="A3" t="s"><v>3</v></c><c r="B3"><v>79.5</v></c></row>'
        '<row r="4"><c r="B4"><f>SUM(B2:B3)</f><v>200</v></c></row>'
        '</sheetData></worksheet>')
    return zip_de([("[Content_Types].xml", tipos), ("_rels/.rels", rels), ("xl/workbook.xml", libro),
                   ("xl/_rels/workbook.xml.rels", libro_rels), ("xl/sharedStrings.xml", compartidos),
                   ("xl/worksheets/sheet1.xml", hoja)])


def pptx():
    ns = ('xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
          'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
          'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"')
    tipos = TIPOS_XML + (
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>'
        '<Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>'
        '<Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>'
        '<Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>'
        '</Types>')
    rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>'
        '</Relationships>')
    pres = TIPOS_XML + (
        f'<p:presentation {ns}>'
        '<p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>'
        '<p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst>'
        '<p:sldSz cx="9144000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>')
    pres_rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>'
        '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/>'
        '</Relationships>')
    arbol_vacio = ('<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
                   '<p:grpSpPr/></p:spTree></p:cSld>')
    maestro = TIPOS_XML + (
        f'<p:sldMaster {ns}>{arbol_vacio}'
        '<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" '
        'accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>'
        '<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>')
    maestro_rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>'
        '</Relationships>')
    disposicion = TIPOS_XML + f'<p:sldLayout {ns}>{arbol_vacio}</p:sldLayout>'
    disposicion_rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>'
        '</Relationships>')

    def caja(i, nombre, x, y, cx, cy, texto, tam):
        return (f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{nombre}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
                f'<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>'
                '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
                '<a:solidFill><a:srgbClr val="DDEEFF"/></a:solidFill></p:spPr>'
                f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="es-ES" sz="{tam}"/>'
                f'<a:t>{texto}</a:t></a:r></a:p></p:txBody></p:sp>')
    diapo = TIPOS_XML + (
        f'<p:sld {ns}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
        '<p:grpSpPr/>'
        + caja(2, "Titulo", 457200, 457200, 8229600, 1143000, "Presentación de la obra", 4000)
        + caja(3, "Texto", 457200, 2057400, 8229600, 2743200, "girasolpower: avance de la semana", 2400)
        + '</p:spTree></p:cSld></p:sld>')
    diapo_rels = TIPOS_XML + (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>'
        '</Relationships>')
    return zip_de([("[Content_Types].xml", tipos), ("_rels/.rels", rels), ("ppt/presentation.xml", pres),
                   ("ppt/_rels/presentation.xml.rels", pres_rels),
                   ("ppt/slideMasters/slideMaster1.xml", maestro),
                   ("ppt/slideMasters/_rels/slideMaster1.xml.rels", maestro_rels),
                   ("ppt/slideLayouts/slideLayout1.xml", disposicion),
                   ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", disposicion_rels),
                   ("ppt/slides/slide1.xml", diapo), ("ppt/slides/_rels/slide1.xml.rels", diapo_rels)])


def epub():
    contenedor = TIPOS_XML + (
        '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
        '<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>'
        '</container>')
    opf = TIPOS_XML + (
        '<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">'
        '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">'
        '<dc:identifier id="id">urn:uuid:7c1f6a8e-0000-4000-8000-pixpinmuestra</dc:identifier>'
        '<dc:title>Libro de muestra</dc:title><dc:language>es</dc:language>'
        '<meta property="dcterms:modified">2026-11-01T00:00:00Z</meta></metadata>'
        '<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>'
        '<item id="c1" href="cap1.xhtml" media-type="application/xhtml+xml"/>'
        '<item id="c2" href="cap2.xhtml" media-type="application/xhtml+xml"/></manifest>'
        '<spine><itemref idref="c1"/><itemref idref="c2"/></spine></package>')
    def xhtml(titulo, cuerpo):
        return (TIPOS_XML + '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">'
                f'<head><title>{titulo}</title></head><body>{cuerpo}</body></html>')
    nav = xhtml("Índice", '<nav epub:type="toc"><ol><li><a href="cap1.xhtml">Capítulo 1</a></li>'
                          '<li><a href="cap2.xhtml">Capítulo 2</a></li></ol></nav>')
    c1 = xhtml("Capítulo 1", "<h1>Capítulo 1</h1><p>Había una vez un libro que decía girasollibro.</p>"
                             "<p>Y seguía con otro párrafo para que haya que leer.</p>")
    c2 = xhtml("Capítulo 2", "<h1>Capítulo 2</h1><p>Fin del libro de muestra.</p>")
    return zip_de([("META-INF/container.xml", contenedor), ("OEBPS/content.opf", opf),
                   ("OEBPS/nav.xhtml", nav), ("OEBPS/cap1.xhtml", c1), ("OEBPS/cap2.xhtml", c2)],
                  primero_sin_comprimir=("mimetype", "application/epub+zip"))


def pdf():
    """Un PDF de dos hojas A4 con texto (Helvetica), escrito a mano."""
    def hoja(texto):
        return (f"BT /F1 28 Tf 72 760 Td ({texto}) Tj ET\n"
                "BT /F1 14 Tf 72 720 Td (Documento PDF de muestra: girasolpdf) Tj ET\n"
                "0.2 0.5 0.9 rg 72 420 450 220 re f\n").encode("latin-1")
    contenidos = [hoja("Hoja 1"), hoja("Hoja 2")]
    objetos = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [4 0 R 6 0 R] /Count 2 >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ]
    for i, c in enumerate(contenidos):
        n_contenido = 5 + 2 * i
        objetos.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> "
                       f"/Contents {n_contenido} 0 R >>".encode())
        objetos.append(f"<< /Length {len(c)} >>\nstream\n".encode() + c + b"endstream")
    salida = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    posiciones = []
    for i, o in enumerate(objetos, start=1):
        posiciones.append(len(salida))
        salida += f"{i} 0 obj\n".encode() + o + b"\nendobj\n"
    xref = len(salida)
    salida += f"xref\n0 {len(objetos) + 1}\n0000000000 65535 f \n".encode()
    for p in posiciones:
        salida += f"{p:010d} 00000 n \n".encode()
    salida += f"trailer\n<< /Size {len(objetos) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return bytes(salida)


# ---------------------------------------------------------------- planos y 3D

def dxf():
    """El de las pruebas de Android (`planos/prueba.dxf`): un rectangulo, un
    circulo, un arco y un texto."""
    pares = [
        (0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (9, "$INSUNITS"), (70, "6"), (0, "ENDSEC"),
        (0, "SECTION"), (2, "ENTITIES"),
    ]
    for (x0, y0, x1, y1, c) in [(0, 0, 10, 0, 7), (10, 0, 10, 5, 1), (10, 5, 0, 5, 7), (0, 5, 0, 0, 7)]:
        pares += [(0, "LINE"), (8, "0"), (62, str(c)), (10, str(x0)), (20, str(y0)), (30, "0"),
                  (11, str(x1)), (21, str(y1)), (31, "0")]
    pares += [(0, "CIRCLE"), (8, "0"), (62, "3"), (10, "5"), (20, "2.5"), (30, "0"), (40, "1.5")]
    pares += [(0, "ARC"), (8, "0"), (62, "5"), (10, "0"), (20, "0"), (30, "0"), (40, "2"), (50, "0"), (51, "90")]
    pares += [(0, "TEXT"), (8, "0"), (10, "1"), (20, "4"), (30, "0"), (40, "0.5"), (1, "PIXPIN 1:50")]
    pares += [(0, "ENDSEC"), (0, "EOF")]
    return "".join(f"{c}\n{v}\n" for c, v in pares)


def letras_cad():
    """Un cajetin con las letras de los planos: cada texto, centrado en una
    casilla hecha a la medida de esa letra en Windows. Si se sale o no queda
    en medio, la letra que se usa no mide lo mismo."""
    pares = [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1015"), (9, "$INSUNITS"), (70, "6"), (0, "ENDSEC"),
             (0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "STYLE"), (70, "5")]
    for nombre, letra, ancho in [("ARIAL", "arial.ttf", 1), ("ESTRECHA", "arialn.ttf", 1), ("ROMANA", "times.ttf", 1),
                                 ("CALIBRI", "calibri.ttf", 1), ("SIMPLE", "romans.shx", 0.8)]:
        pares += [(0, "STYLE"), (100, "AcDbSymbolTableRecord"), (100, "AcDbTextStyleTableRecord"), (2, nombre), (70, "0"),
                  (40, "0"), (41, str(ancho)), (50, "0"), (71, "0"), (42, "1"), (3, letra), (4, "")]
    pares += [(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")]

    def casilla(x0, y0, x1, y1):
        r = []
        for a, b, c, d in [(x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)]:
            r += [(0, "LINE"), (100, "AcDbEntity"), (8, "0"), (62, "8"), (100, "AcDbLine"), (10, str(a)), (20, str(b)), (30, "0"),
                  (11, str(c)), (21, str(d)), (31, "0")]
        return r

    # Lo que mide cada texto en Windows con una mayuscula de 1.
    for i, (estilo, texto, ancho) in enumerate([
        ("ARIAL", "PLANTA BAJA 1:50", 12.25), ("ESTRECHA", "PLANTA BAJA 1:50", 10.04), ("ROMANA", "SECCION A-A", 9.41),
        ("CALIBRI", "COTA +3.50 m", 8.86), ("SIMPLE", "EJE B - PILAR 12", 13.48),
    ]):
        y = 14 - i * 2.4
        x = 7.0
        pares += casilla(x - ancho / 2 - 0.3, y - 0.9, x + ancho / 2 + 0.3, y + 0.9)
        pares += [(0, "TEXT"), (100, "AcDbEntity"), (8, "0"), (62, "7"), (100, "AcDbText"), (10, str(x - ancho / 2)), (20, str(y - 0.5)),
                  (30, "0"), (40, "1"), (1, texto), (7, estilo), (72, "1"), (11, str(x)), (21, str(y)), (31, "0"),
                  (100, "AcDbText"), (73, "2")]
    # Un MTEXT en su caja: izquierda, centro y derecha, con otro interlineado.
    pares += casilla(0.4, -3.4, 13.6, 2.6)
    pares += [(0, "MTEXT"), (100, "AcDbEntity"), (8, "0"), (62, "7"), (100, "AcDbMText"), (10, "0.8"), (20, "2.2"), (30, "0"), (40, "0.8"),
              (41, "12.4"), (71, "1"), (72, "1"),
              (1, "\\pxql;Izquierda\\P\\pxqc;{\\fArial|b1|i0;Centrado}\\P\\pxqr;A la derecha"), (7, "ARIAL"), (44, "1.2")]
    pares += [(0, "ENDSEC"), (0, "EOF")]
    return "".join(f"{c}\n{v}\n" for c, v in pares)


CUBO = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]
CARAS = [(0, 2, 1), (0, 3, 2), (4, 5, 6), (4, 6, 7), (0, 1, 5), (0, 5, 4),
         (1, 2, 6), (1, 6, 5), (2, 3, 7), (2, 7, 6), (3, 0, 4), (3, 4, 7)]


def obj():
    return ("# Un cubo de muestra\no cubo\n" + "".join(f"v {x} {y} {z}\n" for x, y, z in CUBO)
            + "".join(f"f {a + 1} {b + 1} {c + 1}\n" for a, b, c in CARAS))


def stl():
    t = "solid cubo\n"
    for a, b, c in CARAS:
        t += "  facet normal 0 0 0\n    outer loop\n"
        for i in (a, b, c):
            t += "      vertex %g %g %g\n" % CUBO[i]
        t += "    endloop\n  endfacet\n"
    return t + "endsolid cubo\n"


def usdz():
    """Un USDZ: un zip sin comprimir con el `.usda` alineado a 64 bytes."""
    usda = ('#usda 1.0\n(\n    defaultPrim = "Cubo"\n    metersPerUnit = 1\n    upAxis = "Y"\n)\n\n'
            'def Mesh "Cubo"\n{\n    uniform token subdivisionScheme = "none"\n'
            '    int[] faceVertexCounts = [4, 4, 4, 4, 4, 4]\n'
            '    int[] faceVertexIndices = [0, 3, 2, 1, 4, 5, 6, 7, 0, 1, 5, 4, 1, 2, 6, 5, 2, 3, 7, 6, 3, 0, 4, 7]\n'
            '    point3f[] points = [(0, 0, 0), (0.2, 0, 0), (0.2, 0.2, 0), (0, 0.2, 0), '
            '(0, 0, 0.2), (0.2, 0, 0.2), (0.2, 0.2, 0.2), (0, 0.2, 0.2)]\n'
            '    color3f[] primvars:displayColor = [(0.2, 0.6, 0.9)]\n}\n')
    datos = usda.encode()
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_STORED) as z:
        nombre = "cubo.usda"
        # Cabecera local: 30 + nombre + extra; el dato tiene que empezar en
        # un multiplo de 64.
        relleno = (64 - (30 + len(nombre)) % 64) % 64
        if relleno < 4:
            relleno += 64
        info = zipfile.ZipInfo(nombre, date_time=(2026, 11, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_STORED
        info.extra = struct.pack("<HH", 0x1986, relleno - 4) + b"\0" * (relleno - 4)
        z.writestr(info, datos)
    return b.getvalue()


def ifc():
    """Un IFC minimo: un muro (un prisma extruido) en una planta."""
    lineas = [
        "#1=IFCPERSON($,'PixPin',$,$,$,$,$,$);",
        "#2=IFCORGANIZATION($,'PixPin',$,$,$);",
        "#3=IFCPERSONANDORGANIZATION(#1,#2,$);",
        "#4=IFCAPPLICATION(#2,'1.0','PixPin','PixPin');",
        "#5=IFCOWNERHISTORY(#3,#4,$,.ADDED.,$,$,$,1767225600);",
        "#10=IFCCARTESIANPOINT((0.,0.,0.));",
        "#11=IFCDIRECTION((0.,0.,1.));",
        "#12=IFCDIRECTION((1.,0.,0.));",
        "#13=IFCAXIS2PLACEMENT3D(#10,#11,#12);",
        "#14=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#13,$);",
        "#15=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);",
        "#16=IFCUNITASSIGNMENT((#15));",
        "#20=IFCPROJECT('0PixPinProyecto00000001',#5,'Obra de muestra',$,$,$,$,(#14),#16);",
        "#21=IFCLOCALPLACEMENT($,#13);",
        "#22=IFCSITE('0PixPinSitio000000000001',#5,'Solar',$,$,#21,$,$,.ELEMENT.,$,$,$,$,$);",
        "#23=IFCLOCALPLACEMENT(#21,#13);",
        "#24=IFCBUILDING('0PixPinEdificio00000001',#5,'Edificio',$,$,#23,$,$,.ELEMENT.,$,$,$);",
        "#25=IFCLOCALPLACEMENT(#23,#13);",
        "#26=IFCBUILDINGSTOREY('0PixPinPlanta0000000001',#5,'Planta baja',$,$,#25,$,$,.ELEMENT.,0.);",
        "#27=IFCRELAGGREGATES('0PixPinAgrega0000000001',#5,$,$,#20,(#22));",
        "#28=IFCRELAGGREGATES('0PixPinAgrega0000000002',#5,$,$,#22,(#24));",
        "#29=IFCRELAGGREGATES('0PixPinAgrega0000000003',#5,$,$,#24,(#26));",
        "#30=IFCCARTESIANPOINT((0.,0.));",
        "#31=IFCDIRECTION((1.,0.));",
        "#32=IFCAXIS2PLACEMENT2D(#30,#31);",
        "#33=IFCRECTANGLEPROFILEDEF(.AREA.,'Muro',#32,4.,0.3);",
        "#34=IFCEXTRUDEDAREASOLID(#33,#13,#11,3.);",
        "#35=IFCSHAPEREPRESENTATION(#14,'Body','SweptSolid',(#34));",
        "#36=IFCPRODUCTDEFINITIONSHAPE($,$,(#35));",
        "#37=IFCLOCALPLACEMENT(#25,#13);",
        "#38=IFCWALL('0PixPinMuro000000000001',#5,'Muro de muestra',$,$,#37,#36,$,$);",
        "#39=IFCRELCONTAINEDINSPATIALSTRUCTURE('0PixPinContiene00000001',#5,$,$,(#38),#26);",
    ]
    return ("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\n"
            "FILE_NAME('muestra.ifc','2026-11-01T00:00:00',('PixPin'),('PixPin'),'','PixPin','');\n"
            "FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n" + "\n".join(lineas) + "\nENDSEC;\nEND-ISO-10303-21;\n")


def landxml():
    """El de las pruebas de Android (`planos/tramo.xml`): un terreno y un eje."""
    return ('<?xml version="1.0"?>\n'
            '<LandXML xmlns="http://www.landxml.org/schema/LandXML-1.2" version="1.2">\n'
            '<Units><Metric linearUnit="meter" areaUnit="squareMeter" volumeUnit="cubicMeter"/></Units>\n'
            '<Surfaces><Surface name="TN"><Definition surfType="TIN"><Pnts>\n'
            '<P id="1">0 0 10</P>\n<P id="2">0 100 12</P>\n<P id="3">100 100 15</P>\n'
            '<P id="4">100 0 11</P>\n<P id="5">50 50 20</P>\n</Pnts><Faces>\n'
            '<F>1 2 5</F>\n<F>2 3 5</F>\n<F>3 4 5</F>\n<F>4 1 5</F>\n'
            '</Faces></Definition></Surface></Surfaces>\n'
            '<Alignments><Alignment name="EJE 1" length="141.42" staStart="0"><CoordGeom><Line>'
            '<Start>0 0</Start><End>100 100</End></Line></CoordGeom></Alignment></Alignments>\n'
            '</LandXML>\n')


def excalidraw():
    """Un lienzo de excalidraw.com: un rectangulo, una flecha y un texto."""
    comun = {"angle": 0, "strokeColor": "#1e1e1e", "backgroundColor": "transparent", "fillStyle": "solid",
             "strokeWidth": 2, "strokeStyle": "solid", "roughness": 1, "opacity": 100, "groupIds": [],
             "frameId": None, "roundness": None, "seed": 1, "version": 1, "versionNonce": 1,
             "isDeleted": False, "boundElements": None, "updated": 1767225600000, "link": None,
             "locked": False}
    elementos = [
        dict(comun, id="rect1", type="rectangle", x=40, y=40, width=260, height=140, backgroundColor="#a5d8ff"),
        dict(comun, id="flecha1", type="arrow", x=320, y=110, width=160, height=0,
             points=[[0, 0], [160, 0]], lastCommittedPoint=None, startBinding=None, endBinding=None,
             startArrowhead=None, endArrowhead="arrow"),
        dict(comun, id="texto1", type="text", x=60, y=90, width=220, height=25, text="girasollienzo",
             fontSize=20, fontFamily=1, textAlign="left", verticalAlign="top", containerId=None,
             originalText="girasollienzo", lineHeight=1.25, baseline=18),
        # Un trazo de grafito (`material: cuadritos`), para las capturas.
        dict(comun, id="grafito1", type="freedraw", x=60, y=230, width=360, height=60, material="cuadritos",
             strokeWidth=4, roughness=0, points=[[i * 6, round(30 - 30 * math.cos(i / 5), 1)] for i in range(61)],
             pressures=[0.6] * 61, simulatePressure=False, lastCommittedPoint=None),
    ]
    return json.dumps({"type": "excalidraw", "version": 2, "source": "https://excalidraw.com",
                       "elements": elementos, "appState": {"viewBackgroundColor": "#ffffff", "gridSize": None},
                       "files": {}}, ensure_ascii=False, indent=1)


# ---------------------------------------------------------------- todo

def hacer(carpeta):
    os.makedirs(carpeta, exist_ok=True)
    hechos = []
    def poner(nombre, datos):
        hechos.append(escribir(carpeta, nombre, datos))

    poner("muestra.txt", "Texto de muestra de PixPin.\nDice girasoltexto para buscarlo.\n")
    poner("muestra.md", "# Apuntes de muestra\n\nUna nota en **Markdown** con *cursiva* y girasolmarkdown.\n\n"
                        "- uno\n- dos\n- [ ] una tarea\n\n> Una cita.\n")
    poner("muestra.html", "<!doctype html>\n<html lang=\"es\"><head><meta charset=\"utf-8\"><title>Página de muestra</title>"
                          "</head><body><h1>Página de muestra</h1><p>Una página web que dice girasolweb.</p>"
                          "<ul><li>uno</li><li>dos</li></ul></body></html>\n")
    poner("muestra.csv", "Partida,Importe\ngirasolcsv yeso,12.5\nLadrillo,30\nTotal,42.5\n")
    poner("muestra.pdf", pdf())
    poner("muestra.docx", docx())
    poner("muestra.xlsx", xlsx())
    poner("muestra.pptx", pptx())
    poner("muestra.epub", epub())
    poner("muestra.zip", zip_de([("leeme.txt", "Un zip de muestra.\n"), ("carpeta/dato.csv", "a,b\n1,2\n")]))
    poner("muestra.dxf", dxf())
    poner("letras-cad.dxf", letras_cad())
    poner("muestra.obj", obj())
    poner("muestra.stl", stl())
    poner("muestra.usdz", usdz())
    poner("muestra.ifc", ifc())
    poner("muestra.landxml", landxml())
    poner("muestra.excalidraw", excalidraw())
    poner("muestra.png", png())
    poner("muestra.wav", wav())

    origen_png = os.path.join(carpeta, "muestra.png")
    origen_wav = os.path.join(carpeta, "muestra.wav")
    try:
        from PIL import Image  # noqa: PLC0415
        img = Image.open(origen_png).convert("RGB")
        img.save(os.path.join(carpeta, "muestra.jpg"), quality=85)
        img.convert("P", palette=Image.ADAPTIVE).save(os.path.join(carpeta, "muestra.gif"))
        img.save(os.path.join(carpeta, "muestra.webp"), lossless=True)
        img.save(os.path.join(carpeta, "muestra.tiff"))
        hechos += [os.path.join(carpeta, f"muestra.{e}") for e in ("jpg", "gif", "webp", "tiff")]
    except ImportError:
        pass
    if shutil.which("sips"):
        for ext, fmt in (("jpg", "jpeg"), ("gif", "gif"), ("tiff", "tiff"), ("heic", "heic")):
            destino = os.path.join(carpeta, f"muestra.{ext}")
            if not os.path.exists(destino):
                subprocess.run(["sips", "-s", "format", fmt, origen_png, "--out", destino],
                               check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if shutil.which("ffmpeg"):
        def ff(*args):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *args], check=False)
        ff("-i", origen_wav, "-c:a", "aac", "-b:a", "48k", os.path.join(carpeta, "muestra.m4a"))
        ff("-i", origen_wav, "-c:a", "libmp3lame", "-b:a", "32k", os.path.join(carpeta, "muestra.mp3"))
        video = ["-f", "lavfi", "-i", "testsrc=size=160x120:rate=10:duration=1",
                 "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
                 "-c:v", "libx264", "-pix_fmt", "yuv420p", "-profile:v", "baseline", "-c:a", "aac", "-b:a", "32k",
                 "-shortest"]
        ff(*video, "-movflags", "+faststart", os.path.join(carpeta, "muestra.mp4"))
        ff(*video, os.path.join(carpeta, "muestra.mov"))
    elif shutil.which("afconvert"):
        subprocess.run(["afconvert", "-f", "m4af", "-d", "aac", origen_wav, os.path.join(carpeta, "muestra.m4a")],
                       check=False)
    for n in sorted(os.listdir(carpeta)):
        print(f"{os.path.getsize(os.path.join(carpeta, n)):>8}  {n}")


if __name__ == "__main__":
    hacer(os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else POR_OMISION))

#!/usr/bin/env python3
"""Hace los documentos inventados de las pruebas de los formatos antiguos (13-dic-2026).

Escribe en la carpeta que se le da un Word, un PowerPoint y un Excel modernos con contenido inventado (texto con
formato, encabezados, listas, una tabla con celdas unidas, una imagen pequeña dibujada aquí, fórmulas, fechas y varias
hojas). Luego `hacer-antiguos.sh` los pasa con LibreOffice (solo como conversor) a .doc, .odt, .rtf, .ppt, .odp, .xls…

Uso: python3 -I hacer-antiguos.py <carpeta>
"""
import datetime
import struct
import sys
import zlib
from pathlib import Path

from docx import Document
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.shared import Pt, RGBColor, Inches
from pptx import Presentation
from pptx.util import Inches as PInches, Pt as PPt
from openpyxl import Workbook


def png(ancho, alto, color):
    """Un PNG liso de un color con una franja blanca, sin bibliotecas de imagen."""
    filas = b""
    for y in range(alto):
        fila = b"\x00"
        for x in range(ancho):
            fila += bytes((255, 255, 255)) if alto // 3 <= y < alto // 3 + 4 else bytes(color)
        filas += fila

    def trozo(tipo, datos):
        return struct.pack(">I", len(datos)) + tipo + datos + struct.pack(">I", zlib.crc32(tipo + datos) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + trozo(b"IHDR", struct.pack(">IIBBBBB", ancho, alto, 8, 2, 0, 0, 0))
            + trozo(b"IDAT", zlib.compress(filas)) + trozo(b"IEND", b""))


def word(carpeta: Path):
    d = Document()
    d.add_heading("Informe de la granja de cometas", level=1)
    p = d.add_paragraph("Este párrafo tiene ")
    p.add_run("negrita").bold = True
    p.add_run(", ")
    p.add_run("cursiva").italic = True
    p.add_run(" y ")
    p.add_run("subrayado").underline = True
    p.add_run(". ")
    r = p.add_run("Letra grande en rojo")
    r.font.size = Pt(20)
    r.font.color.rgb = RGBColor(0xC0, 0x10, 0x10)
    d.add_heading("Cosecha del trimestre", level=2)
    d.add_paragraph("Cometas de papel", style="List Bullet")
    d.add_paragraph("Cometas de tela", style="List Bullet")
    d.add_paragraph("Primer paso numerado", style="List Number")
    d.add_paragraph("Segundo paso numerado", style="List Number")
    t = d.add_table(rows=3, cols=3)
    t.style = "Table Grid"
    datos = [["Modelo", "Color", "Unidades"], ["Halcón", "Azul", "12"], ["Golondrina", "Verde", "7"]]
    for i, fila in enumerate(datos):
        for j, v in enumerate(fila):
            t.cell(i, j).text = v
    # Una cuarta fila con dos celdas unidas.
    f = t.add_row().cells
    f[0].merge(f[1])
    f[0].text = "Total unido"
    f[2].text = "19"
    (carpeta / "dibujo.png").write_bytes(png(48, 32, (30, 90, 200)))
    d.add_paragraph("Debajo va el dibujo del logotipo:")
    d.add_picture(str(carpeta / "dibujo.png"), width=Inches(1.0))
    c = d.add_paragraph("Párrafo final centrado con acentos: ñandú, pingüino, café.")
    c.alignment = WD_ALIGN_PARAGRAPH.CENTER
    d.save(carpeta / "documento.docx")


def powerpoint(carpeta: Path):
    pr = Presentation()
    s = pr.slides.add_slide(pr.slide_layouts[0])
    s.shapes.title.text = "Festival de cometas"
    s.placeholders[1].text = "Presentación inventada para las pruebas"
    s2 = pr.slides.add_slide(pr.slide_layouts[1])
    s2.shapes.title.text = "Programa del día"
    cuerpo = s2.placeholders[1].text_frame
    cuerpo.text = "Montaje a las diez"
    pp = cuerpo.add_paragraph()
    pp.text = "Vuelo libre por la tarde"
    pp.runs[0].font.bold = True
    s3 = pr.slides.add_slide(pr.slide_layouts[5])
    s3.shapes.title.text = "El logotipo"
    s3.shapes.add_picture(str(carpeta / "dibujo.png"), PInches(2), PInches(2.5), width=PInches(3))
    caja = s3.shapes.add_textbox(PInches(1), PInches(5.5), PInches(6), PInches(1))
    caja.text_frame.text = "Texto suelto bajo la foto"
    caja.text_frame.paragraphs[0].runs[0].font.size = PPt(28)
    pr.save(carpeta / "presentacion.pptx")


def excel(carpeta: Path):
    from openpyxl.styles import Alignment, Border, Font, PatternFill, Side
    wb = Workbook()
    h = wb.active
    h.title = "Ventas"
    h.append(["Producto", "Precio", "Cantidad", "Total", "Fecha", "Descuento", "Saldo", "Oculta"])
    h.append(["Cometa", 12.5, 3, "=B2*C2", datetime.date(2026, 3, 14), 0.1, 125.5, "secreto"])
    h.append(["Cordel", 2.25, 10, "=B3*C3", datetime.date(2026, 4, 1), 0.25, -40.75, "secreto"])
    h["D4"] = "=SUM(D2:D3)"
    h["A4"] = "Suma unida"
    h.merge_cells("A4:C4")
    h["A6"] = "Un texto largo que se ajusta en varias líneas dentro de su celda"
    h["A6"].alignment = Alignment(wrap_text=True, vertical="top")
    h.row_dimensions[6].height = 45
    fino = Side(style="thin")
    for fila in h["A1:E4"]:
        for c in fila:
            c.border = Border(left=fino, right=fino, top=fino, bottom=fino)
    for c in h[1]:
        c.font = Font(bold=True, color="FFFFFF")
        c.fill = PatternFill("solid", fgColor="1E5AC8")
        c.alignment = Alignment(horizontal="center")
    for f in (2, 3):
        h[f"E{f}"].number_format = "dd/mm/yyyy"
        h[f"F{f}"].number_format = "0%"
        h[f"G{f}"].number_format = "#,##0.00;[Red]-#,##0.00"
    h["A4"].font = Font(italic=True)
    h.column_dimensions["A"].width = 18
    h.column_dimensions["E"].width = 13
    h.column_dimensions["G"].width = 11
    h.column_dimensions["H"].hidden = True
    o = wb.create_sheet("Notas")
    o["A1"] = "Segunda hoja inventada"
    o["B2"] = 42
    o["A3"] = "Doble del total"
    o["B3"] = "=Ventas!D4*2"
    o["A4"] = "Hora de salida"
    o["B4"] = datetime.time(10, 30)
    o["B4"].number_format = "hh:mm"
    o.column_dimensions["A"].width = 24
    wb.save(carpeta / "libro.xlsx")


def complejo(carpeta: Path):
    """Un documento más enrevesado (en HTML, que LibreOffice pasa a .doc): tabla dentro de tabla, celdas unidas, títulos
    de tres niveles, listas anidadas, un enlace, colores, una imagen y saltos de página."""
    import base64
    img = base64.b64encode(png(40, 20, (200, 60, 30))).decode()
    p = ['<html><head><meta charset="utf-8"><title>Complejo</title></head><body>',
         '<h1>Manual inventado del faro</h1><p>Texto con <b>negrita</b>, <i>cursiva</i>, <u>subrayado</u>, '
         '<span style="color:#008000">verde</span> y un <a href="https://ejemplo.invalid/faro">enlace</a>.</p>',
         '<h2>Listas anidadas</h2><ol><li>Primero<ul><li>Sub uno</li><li>Sub dos</li></ul></li><li>Segundo</li></ol>',
         '<h3>Tabla con otra dentro</h3><table border="1"><tr><td>Exterior A</td><td><table border="1"><tr><td>Interior 1</td>'
         '<td>Interior 2</td></tr></table></td></tr><tr><td colspan="2">Fila unida</td></tr></table>',
         f'<p>Imagen: <img src="data:image/png;base64,{img}" width="80" height="40"></p>']
    for k in range(1, 4):
        p.append(f'<h2 style="page-break-before:always">Capítulo {k}</h2>' + ''.join(
            f'<p>Párrafo {j} del capítulo {k}: el farero anota el viento y la marea.</p>' for j in range(1, 6)))
    p.append('<p>FIN DEL DOCUMENTO</p></body></html>')
    (carpeta / "complejo.html").write_text("\n".join(p), encoding="utf-8")


if __name__ == "__main__":
    c = Path(sys.argv[1])
    c.mkdir(parents=True, exist_ok=True)
    word(c)
    powerpoint(c)
    excel(c)
    complejo(c)

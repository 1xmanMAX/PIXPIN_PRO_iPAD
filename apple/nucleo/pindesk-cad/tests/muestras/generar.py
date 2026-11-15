"""Genera los DXF de muestra de pindesk-cad (planos pequenos hechos a mano):
una planta R12, la misma en 2000 (ASCII y binario) y uno con 3D (solidos
ACIS, MESH, malla de caras, 3DFACE y espesores).

python3 crates/pindesk-cad/tests/muestras/generar.py crates/pindesk-cad/tests/muestras
"""
import struct
import sys
from pathlib import Path


def pares(lista):
    out = []
    for c, v in lista:
        out.append(f"{c:>3}")
        out.append(str(v))
    return "\n".join(out) + "\n"


def seccion(nombre, cuerpo):
    return [(0, "SECTION"), (2, nombre)] + cuerpo + [(0, "ENDSEC")]


def capa(nombre, color, flags=0, tipo="CONTINUOUS", grosor=None, rgb=None):
    p = [(0, "LAYER"), (2, nombre), (70, flags), (62, color), (6, tipo)]
    if rgb is not None:
        p.append((420, rgb))
    if grosor is not None:
        p.append((370, grosor))
    return p


def linea(capa_, a, b, extra=()):
    return [(0, "LINE"), (8, capa_), *extra, (10, a[0]), (20, a[1]), (30, 0.0), (11, b[0]), (21, b[1]), (31, 0.0)]


def circulo(capa_, c, r, extra=()):
    return [(0, "CIRCLE"), (8, capa_), *extra, (10, c[0]), (20, c[1]), (30, 0.0), (40, r)]


def arco(capa_, c, r, a0, a1, extra=()):
    return [(0, "ARC"), (8, capa_), *extra, (10, c[0]), (20, c[1]), (30, 0.0), (40, r), (50, a0), (51, a1)]


def texto(capa_, p, alto, valor, extra=(), alin=None):
    t = [(0, "TEXT"), (8, capa_), *extra, (10, p[0]), (20, p[1]), (30, 0.0), (40, alto), (1, valor)]
    if alin is not None:
        h, q = alin
        t += [(72, h), (11, q[0]), (21, q[1]), (31, 0.0)]
    return t


def insert(capa_, bloque, p, giro=0.0, esc=1.0, extra=(), atributos=None):
    e = [(0, "INSERT"), (8, capa_), *extra]
    if atributos:
        e.append((66, 1))
    e += [(2, bloque), (10, p[0]), (20, p[1]), (30, 0.0), (41, esc), (42, esc), (43, esc), (50, giro)]
    for (tag, val, q, h) in atributos or []:
        e += [(0, "ATTRIB"), (8, "0"), (10, q[0]), (20, q[1]), (30, 0.0), (40, h), (1, val), (2, tag), (70, 0)]
    if atributos:
        e += [(0, "SEQEND"), (8, capa_)]
    return e


# ------------------------------------------------------------------ R12


def plano_r12():
    cab = [(9, "$ACADVER"), (1, "AC1009"),
           (9, "$EXTMIN"), (10, 0.0), (20, 0.0), (30, 0.0),
           (9, "$EXTMAX"), (10, 1200.0), (20, 800.0), (30, 0.0)]
    tablas = [(0, "TABLE"), (2, "LAYER"), (70, 6)]
    tablas += capa("0", 7) + capa("MUROS", 7) + capa("PUERTAS", 1) + capa("MOBILIARIO", 5)
    tablas += capa("TEXTOS", 3) + capa("OCULTA", -2)
    tablas += [(0, "ENDTAB")]
    bloques = []
    # Una puerta de 90: la hoja y su barrido (en la capa 0: hereda la del INSERT).
    bloques += [(0, "BLOCK"), (8, "0"), (2, "PUERTA"), (70, 0), (10, 0.0), (20, 0.0), (30, 0.0), (3, "PUERTA")]
    bloques += linea("0", (0, 0), (0, 90)) + arco("0", (0, 0), 90, 0, 90)
    bloques += [(0, "ENDBLK"), (8, "0")]
    # Una mesa redonda con cuatro sillas, con su punto base en el centro.
    bloques += [(0, "BLOCK"), (8, "0"), (2, "MESA"), (70, 0), (10, 50.0), (20, 50.0), (30, 0.0), (3, "MESA")]
    bloques += circulo("0", (50, 50), 40)
    for (x, y) in [(50, 0), (100, 50), (50, 100), (0, 50)]:
        bloques += circulo("0", (x, y), 8)
    bloques += [(0, "ENDBLK"), (8, "0")]
    ent = []
    # Los muros de fuera y uno de dentro con su hueco de puerta.
    for a, b in [((0, 0), (1200, 0)), ((1200, 0), (1200, 800)), ((1200, 800), (0, 800)), ((0, 800), (0, 0)),
                 ((600, 0), (600, 350)), ((600, 440), (600, 800))]:
        ent += linea("MUROS", a, b)
    # Una POLYLINE con bulto: el muro curvo de la esquina.
    ent += [(0, "POLYLINE"), (8, "MUROS"), (66, 1), (70, 0), (10, 0.0), (20, 0.0), (30, 0.0)]
    for (x, y, bul) in [(900.0, 800.0, -0.41421356), (1200.0, 500.0, 0.0)]:
        ent += [(0, "VERTEX"), (8, "MUROS"), (10, x), (20, y), (30, 0.0), (42, bul)]
    ent += [(0, "SEQEND"), (8, "MUROS")]
    ent += circulo("MUROS", (300, 600), 25)
    ent += insert("PUERTAS", "PUERTA", (600, 350))
    ent += insert("PUERTAS", "PUERTA", (210, 0), giro=90)
    ent += insert("MOBILIARIO", "MESA", (900, 300), esc=1.5)
    ent += texto("TEXTOS", (200, 400), 30, "SALA")
    ent += texto("TEXTOS", (0, 0), 25, "COCINA", alin=(1, (900, 650)))
    ent += texto("TEXTOS", (650, 40), 15, "Columna %%c50")
    # Lo de una capa apagada no se ve en el visor.
    ent += linea("OCULTA", (0, 0), (1200, 800))
    datos = seccion("HEADER", cab) + seccion("TABLES", tablas) + seccion("BLOCKS", bloques)
    datos += seccion("ENTITIES", ent) + [(0, "EOF")]
    return datos


# ---------------------------------------------------------------- 2000


def plano_2000():
    cab = [(9, "$ACADVER"), (1, "AC1015"), (9, "$INSUNITS"), (70, 4),
           (9, "$EXTMIN"), (10, 0.0), (20, 0.0), (30, 0.0),
           (9, "$EXTMAX"), (10, 6000.0), (20, 4000.0), (30, 0.0),
           (9, "$DIMSCALE"), (40, 1.0), (9, "$DIMASZ"), (40, 120.0)]
    tablas = [(0, "TABLE"), (2, "LAYER"), (70, 7)]
    tablas += capa("0", 7) + capa("MUROS", 7, grosor=50) + capa("RELLENOS", 8)
    tablas += capa("COTAS", 3, rgb=0x00A0FF) + capa("TEXTOS", 2) + capa("SANITARIOS", 4)
    tablas += capa("CONGELADA", 1, flags=1)
    tablas += [(0, "ENDTAB")]
    tablas += [(0, "TABLE"), (2, "STYLE"), (70, 1),
               (0, "STYLE"), (2, "Standard"), (70, 0), (40, 0.0), (41, 1.0), (50, 0.0), (71, 0), (42, 2.5),
               (3, "txt.shx"), (4, ""), (0, "ENDTAB")]
    bloques = []
    # El bloque de la cota (lo que se ve de una DIMENSION).
    bloques += [(0, "BLOCK"), (8, "0"), (2, "*D1"), (70, 1), (10, 0.0), (20, 0.0), (30, 0.0), (3, "*D1")]
    bloques += linea("0", (0, -400), (6000, -400)) + linea("0", (0, -100), (0, -500))
    bloques += linea("0", (6000, -100), (6000, -500))
    bloques += [(0, "SOLID"), (8, "0"), (10, 0.0), (20, -400.0), (30, 0.0), (11, 150.0), (21, -370.0), (31, 0.0),
                (12, 150.0), (22, -430.0), (32, 0.0), (13, 150.0), (23, -430.0), (33, 0.0)]
    bloques += texto("0", (2850, -350), 120, "6000")
    bloques += [(0, "ENDBLK"), (8, "0")]
    # Una silla con su numero (ATTDEF).
    bloques += [(0, "BLOCK"), (8, "0"), (2, "SILLA"), (70, 2), (10, 0.0), (20, 0.0), (30, 0.0), (3, "SILLA")]
    bloques += [(0, "LWPOLYLINE"), (8, "0"), (90, 4), (70, 1),
                (10, 0.0), (20, 0.0), (10, 450.0), (20, 0.0), (10, 450.0), (20, 450.0), (10, 0.0), (20, 450.0)]
    bloques += [(0, "ATTDEF"), (8, "0"), (10, 150.0), (20, 150.0), (30, 0.0), (40, 100.0), (1, ""),
                (3, "Numero"), (2, "NUM"), (70, 0)]
    bloques += [(0, "ENDBLK"), (8, "0")]
    ent = []
    # Muros: una LWPOLYLINE cerrada con ancho.
    ent += [(0, "LWPOLYLINE"), (8, "MUROS"), (90, 4), (70, 1), (43, 30.0),
            (10, 0.0), (20, 0.0), (10, 6000.0), (20, 0.0), (10, 6000.0), (20, 4000.0), (10, 0.0), (20, 4000.0)]
    # Un tabique con un tramo curvo (bulto).
    ent += [(0, "LWPOLYLINE"), (8, "MUROS"), (90, 3), (70, 0),
            (10, 3500.0), (20, 0.0), (10, 3500.0), (20, 1500.0), (42, 1.0), (10, 3500.0), (20, 2500.0)]
    # Un pilar relleno (sombreado solido).
    ent += [(0, "HATCH"), (8, "RELLENOS"), (10, 0.0), (20, 0.0), (30, 0.0), (210, 0.0), (220, 0.0), (230, 1.0),
            (2, "SOLID"), (70, 1), (71, 0), (91, 1),
            (92, 3), (72, 0), (73, 1), (93, 4),
            (10, 2900.0), (20, 1900.0), (10, 3100.0), (20, 1900.0), (10, 3100.0), (20, 2100.0), (10, 2900.0), (20, 2100.0),
            (97, 0), (75, 0), (76, 1), (98, 0)]
    # La terraza rayada (ANSI31: rayas a 45 cada 100), con un borde de arco.
    ent += [(0, "HATCH"), (8, "RELLENOS"), (10, 0.0), (20, 0.0), (30, 0.0), (210, 0.0), (220, 0.0), (230, 1.0),
            (2, "ANSI31"), (70, 0), (71, 0), (91, 1),
            (92, 1), (93, 3),
            (72, 1), (10, 4000.0), (20, 3000.0), (11, 5500.0), (21, 3000.0),
            (72, 2), (10, 5500.0), (20, 3500.0), (40, 500.0), (50, 270.0), (51, 90.0), (73, 1),
            (72, 1), (10, 5500.0), (20, 4000.0), (11, 4000.0), (21, 3000.0),
            (97, 0), (75, 0), (76, 1), (52, 0.0), (41, 1.0), (77, 0), (78, 1),
            (53, 45.0), (43, 0.0), (44, 0.0), (45, -70.710678), (46, 70.710678), (79, 0), (98, 0)]
    # Los textos: un MTEXT con formato y un caracter fuera de la pagina.
    ent += [(0, "MTEXT"), (8, "TEXTOS"), (10, 600.0), (20, 3400.0), (30, 0.0), (40, 150.0), (41, 2500.0),
            (71, 1), (1, "{\\fArial|b1;DORMITORIO}\\P12 m\\U+00B2"), (7, "Standard")]
    ent += [(0, "MTEXT"), (8, "TEXTOS"), (10, 4700.0), (20, 1800.0), (30, 0.0), (40, 120.0), (41, 0.0),
            (71, 5), (50, 1.5707963267948966), (1, "PASILLO"), (7, "Standard")]
    ent += texto("TEXTOS", (300, 300), 100, "Escala 1:50")
    ent += insert("0", "SILLA", (1000, 1000), atributos=[("NUM", "S1", (1150, 1150), 100.0)])
    ent += insert("0", "SILLA", (1600, 1000), giro=30, atributos=[("NUM", "S2", (1750, 1150), 100.0)])
    # La cota de lo ancho.
    ent += [(0, "DIMENSION"), (8, "COTAS"), (2, "*D1"), (10, 6000.0), (20, -400.0), (30, 0.0),
            (11, 3000.0), (21, -350.0), (31, 0.0), (70, 32), (1, ""), (13, 0.0), (23, 0.0), (33, 0.0),
            (14, 6000.0), (24, 0.0), (34, 0.0), (50, 0.0)]
    # Una directriz con flecha.
    ent += [(0, "LEADER"), (8, "COTAS"), (71, 1), (72, 0), (76, 3),
            (10, 2600.0), (20, 2500.0), (30, 0.0), (10, 2300.0), (20, 2900.0), (30, 0.0), (10, 1800.0), (20, 2900.0), (30, 0.0)]
    # El bano: una elipse (el lavabo), una spline y un SOLID.
    ent += [(0, "ELLIPSE"), (8, "SANITARIOS"), (10, 5500.0), (20, 600.0), (30, 0.0), (11, 250.0), (21, 0.0), (31, 0.0),
            (210, 0.0), (220, 0.0), (230, 1.0), (40, 0.6), (41, 0.0), (42, 6.283185307179586)]
    ent += [(0, "SPLINE"), (8, "SANITARIOS"), (210, 0.0), (220, 0.0), (230, 1.0), (70, 8), (71, 3), (72, 8), (73, 4), (74, 0),
            (40, 0.0), (40, 0.0), (40, 0.0), (40, 0.0), (40, 1.0), (40, 1.0), (40, 1.0), (40, 1.0),
            (10, 4000.0), (20, 300.0), (30, 0.0), (10, 4300.0), (20, 900.0), (30, 0.0),
            (10, 4700.0), (20, 100.0), (30, 0.0), (10, 5000.0), (20, 700.0), (30, 0.0)]
    ent += [(0, "SOLID"), (8, "SANITARIOS"), (10, 5200.0), (20, 1500.0), (30, 0.0), (11, 5800.0), (21, 1500.0), (31, 0.0),
            (12, 5200.0), (22, 1700.0), (32, 0.0), (13, 5800.0), (23, 1700.0), (33, 0.0)]
    ent += circulo("SANITARIOS", (4500, 1500), 200, extra=[(62, 1)])
    ent += [(0, "POINT"), (8, "0"), (10, 100.0), (20, 3900.0), (30, 0.0)]
    # Lo de una capa congelada no se ve.
    ent += circulo("CONGELADA", (3000, 2000), 1500)
    datos = seccion("HEADER", cab) + seccion("TABLES", tablas) + seccion("BLOCKS", bloques)
    datos += seccion("ENTITIES", ent) + [(0, "EOF")]
    return datos


# ---------------------------------------------------------------- 3D

def sat_cilindro(r, h):
    """Un cilindro de radio r y alto h sobre el origen (SAT 4.0)."""
    return f"""400 0 1 0
7 pruebas 8 ACIS 4.0 24 Mon Jan 01 00:00:00 2026
1 1e-06 1e-10
body $-1 $1 $-1 $-1 #
lump $-1 $-1 $2 $0 #
shell $-1 $-1 $-1 $3 $-1 $1 #
face $-1 $4 $6 $2 $-1 $9 forward single #
face $-1 $5 $7 $2 $-1 $10 forward single #
face $-1 $-1 $8 $2 $-1 $11 forward single #
loop $-1 $-1 $12 $3 #
loop $-1 $-1 $13 $4 #
loop $-1 $16 $14 $5 #
plane-surface $-1 0 0 0 0 0 -1 1 0 0 forward_v I I I I #
plane-surface $-1 0 0 {h} 0 0 1 1 0 0 forward_v I I I I #
cone-surface $-1 0 0 0 0 0 1 {r} 0 0 1 I I 0 1 {r} forward I I I I #
coedge $-1 $12 $12 $14 $17 reversed $6 $-1 #
coedge $-1 $13 $13 $15 $18 forward $7 $-1 #
coedge $-1 $14 $14 $12 $17 forward $8 $-1 #
coedge $-1 $15 $15 $13 $18 reversed $16 $-1 #
loop $-1 $-1 $15 $5 #
edge $-1 $19 $19 $12 $21 forward #
edge $-1 $20 $20 $13 $22 forward #
vertex $-1 $17 $23 #
vertex $-1 $18 $24 #
ellipse-curve $-1 0 0 0 0 0 1 {r} 0 0 1 I I #
ellipse-curve $-1 0 0 {h} 0 0 1 {r} 0 0 1 I I #
point $-1 {r} 0 0 #
point $-1 {r} 0 {h} #
End-of-ACIS-data"""


def sat_esfera(c, r):
    """Una esfera entera de centro c (una cara sin lazos, SAT 7.0)."""
    return f"""700 0 1 0
@7 pruebas @8 ACIS 7.0 @24 Mon Jan 01 00:00:00 2026
1 1e-06 1e-10
body $-1 -1 $1 $-1 $-1 #
lump $-1 -1 $-1 $2 $0 #
shell $-1 -1 $-1 $-1 $3 $-1 $1 #
face $-1 -1 $-1 $-1 $2 $-1 $4 forward single #
sphere-surface $-1 -1 {c[0]} {c[1]} {c[2]} {r} 1 0 0 0 0 1 forward_v I I I I #
End-of-ACIS-data"""


def cifrar_sat(texto):
    """Como lo guarda AutoCAD en un DXF hasta 2010: 159 - c (salvo espacios)."""
    return "".join(chr(0x9F - ord(c)) if 0x21 <= ord(c) <= 0x7E else c for c in texto)


def solido3d(capa_, handle, sat, extra=()):
    e = [(0, "3DSOLID"), (5, handle), (100, "AcDbEntity"), (8, capa_), *extra,
         (100, "AcDbModelerGeometry"), (70, 1)]
    for linea_sat in sat.split("\n"):
        e.append((1, cifrar_sat(linea_sat)))
    return e


def plano_3d():
    """Un plano 2004 en milimetros con lo 3D que se ve en el visor 3D:
    solidos ACIS (un cilindro en un bloque insertado dos veces, una esfera),
    un MESH, una malla de caras, dos 3DFACE, muros con espesor y lo de una
    capa congelada, que no se ve."""
    cab = [(9, "$ACADVER"), (1, "AC1018"), (9, "$INSUNITS"), (70, 4),
           (9, "$EXTMIN"), (10, 0.0), (20, 0.0), (30, 0.0),
           (9, "$EXTMAX"), (10, 6000.0), (20, 4000.0), (30, 3400.0)]
    tablas = [(0, "TABLE"), (2, "LAYER"), (70, 6)]
    tablas += capa("0", 7) + capa("SOLIDOS", 5) + capa("MALLAS", 3) + capa("CARAS", 30)
    tablas += capa("MUROS", 1) + capa("CONGELADA", 6, flags=1)
    tablas += [(0, "ENDTAB")]
    # Una columna: el cilindro en la capa 0 y PorBloque (toma los del INSERT).
    bloques = [(0, "BLOCK"), (8, "0"), (2, "COLUMNA"), (70, 0), (10, 0.0), (20, 0.0), (30, 0.0), (3, "COLUMNA")]
    bloques += solido3d("0", "30", sat_cilindro(200, 2800), extra=[(62, 0)])
    bloques += [(0, "ENDBLK"), (8, "0")]
    ent = []
    ent += insert("SOLIDOS", "COLUMNA", (1000, 1000), extra=[(5, "40")])
    ent += insert("SOLIDOS", "COLUMNA", (5000, 1000), extra=[(5, "41"), (62, 30), (420, 0xC08040)])
    ent += solido3d("SOLIDOS", "50", sat_esfera((3000, 3000, 600), 600), extra=[(62, 2)])
    # Un cubo de 800 como MESH con dos niveles de suavizado.
    lado = 800.0
    ox, oy = 4600.0, 2600.0
    cubo = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]
    caras = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    ent += [(0, "MESH"), (5, "51"), (100, "AcDbEntity"), (8, "MALLAS"), (100, "AcDbSubDMesh"),
            (71, 2), (72, 0), (91, 2), (92, len(cubo))]
    for (x, y, z) in cubo:
        ent += [(10, ox + x * lado), (20, oy + y * lado), (30, z * lado)]
    ent += [(93, len(caras) * 5)]
    for c in caras:
        ent += [(90, 4)] + [(90, i) for i in c]
    ent += [(94, 0), (95, 0), (90, 0)]
    # Una piramide como malla de caras (POLYLINE 64): 5 puntos y 4 caras.
    pts = [(0.0, 2400.0, 0.0), (1200.0, 2400.0, 0.0), (1200.0, 3600.0, 0.0), (0.0, 3600.0, 0.0),
           (600.0, 3000.0, 1500.0)]
    caras_p = [(1, 2, 5), (2, 3, 5), (3, 4, 5), (4, 1, 5)]
    ent += [(0, "POLYLINE"), (5, "52"), (8, "MALLAS"), (66, 1), (10, 0.0), (20, 0.0), (30, 0.0),
            (70, 64), (71, len(pts)), (72, len(caras_p))]
    h = 0x53
    for (x, y, z) in pts:
        ent += [(0, "VERTEX"), (5, f"{h:X}"), (8, "MALLAS"), (10, x), (20, y), (30, z), (70, 192)]
        h += 1
    for (a, b, c) in caras_p:
        ent += [(0, "VERTEX"), (5, f"{h:X}"), (8, "MALLAS"), (10, 0.0), (20, 0.0), (30, 0.0), (70, 128),
                (71, a), (72, b), (73, c)]
        h += 1
    ent += [(0, "SEQEND"), (5, f"{h:X}"), (8, "MALLAS")]
    # Una marquesina: dos 3DFACE inclinadas.
    for (hh, y0, y1) in [("60", 0.0, 300.0), ("61", 300.0, 600.0)]:
        z0, z1 = 2800.0 + y0, 2800.0 + y1
        ent += [(0, "3DFACE"), (5, hh), (8, "CARAS"),
                (10, 0.0), (20, y0), (30, z0), (11, 6000.0), (21, y0), (31, z0),
                (12, 6000.0), (22, y1), (32, z1), (13, 0.0), (23, y1), (33, z1)]
    # Un muro (LINE con espesor) y un murete cerrado (LWPOLYLINE con espesor).
    ent += linea("MUROS", (0, 0), (6000, 0), extra=[(5, "70"), (39, 2800.0)])
    ent += [(0, "LWPOLYLINE"), (5, "71"), (8, "MUROS"), (39, 1000.0), (90, 4), (70, 1),
            (10, 2200.0), (20, 200.0), (10, 3800.0), (20, 200.0), (10, 3800.0), (20, 1200.0), (10, 2200.0), (20, 1200.0)]
    # Lo plano: un circulo y un texto (solo en planta).
    ent += circulo("0", (3000, 3000), 900, extra=[(5, "72")])
    ent += texto("0", (100, 3800), 150, "PLANTA", extra=[(5, "73")])
    # Lo de una capa congelada no se ve, tampoco en 3D.
    ent += solido3d("CONGELADA", "80", sat_esfera((3000, 1500, 3000), 2000))
    datos = seccion("HEADER", cab) + seccion("TABLES", tablas) + seccion("BLOCKS", bloques)
    datos += seccion("ENTITIES", ent) + [(0, "EOF")]
    return datos

def binario(lista):
    v = bytearray(b"AutoCAD Binary DXF\r\n\x1a\x00")
    for c, val in lista:
        v += struct.pack("<H", c)
        if 10 <= c <= 59 or 110 <= c <= 149 or 210 <= c <= 239 or 1010 <= c <= 1059:
            v += struct.pack("<d", float(val))
        elif 60 <= c <= 79 or 170 <= c <= 179 or 270 <= c <= 289 or 370 <= c <= 389 or 400 <= c <= 409:
            v += struct.pack("<h", int(val))
        elif 90 <= c <= 99 or 420 <= c <= 429 or 440 <= c <= 459:
            v += struct.pack("<i", int(val))
        elif 290 <= c <= 299:
            v += struct.pack("<B", int(val))
        else:
            v += str(val).encode("cp1252") + b"\x00"
    return bytes(v)


def main():
    salida = Path(sys.argv[1])
    salida.mkdir(parents=True, exist_ok=True)
    (salida / "planta-r12.dxf").write_bytes(pares(plano_r12()).replace("\n", "\r\n").encode("cp1252"))
    p = plano_2000()
    (salida / "planta-2000.dxf").write_bytes(pares(p).replace("\n", "\r\n").encode("cp1252"))
    (salida / "planta-2000-binario.dxf").write_bytes(binario(p))
    (salida / "solidos-3d.dxf").write_bytes(pares(plano_3d()).replace("\n", "\r\n").encode("cp1252"))


main()

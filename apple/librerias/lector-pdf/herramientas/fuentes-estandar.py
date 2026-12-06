#!/usr/bin/env python3
# Prepara los sustitutos de las 14 fuentes estándar de PDF que van dentro de la .so (src/dibujo/fuentes/*.ttf.z):
#   FONTTOOLS=<carpeta con fontTools> python3 -I herramientas/fuentes-estandar.py <carpeta de Liberation 2> \
#       <DejaVuSans.ttf> src/dibujo/fuentes
# - Liberation Sans/Serif/Mono 2.x (SIL OFL 1.1, con las métricas de Helvetica/Times/Courier) para las 12 de texto.
# - DejaVu Sans (licencia de Bitstream Vera, libre) para Symbol y ZapfDingbats (griego, matemáticas, flechas, dingbats).
# Se recortan a los caracteres que pueden pedir las codificaciones de un byte (más griego y cirílico), sin hinting ni
# tablas de maquetación, y se comprimen con Deflate (se inflan al usarlas). Las licencias van en LICENCIAS.txt.
import sys, os, zlib, io
sys.path.insert(0, os.environ.get("FONTTOOLS", ""))
from fontTools import subset
from fontTools.ttLib import TTFont

lib, dejavu, salida = sys.argv[1], sys.argv[2], sys.argv[3]


def rangos(*rs):
    s = set()
    for r in rs:
        if isinstance(r, tuple):
            s.update(range(r[0], r[1] + 1))
        else:
            s.add(r)
    return s


TEXTO = rangos((0x20, 0x7E), (0xA0, 0x17F), 0x192, (0x218, 0x21B), (0x2C6, 0x2DD), (0x391, 0x3C9), (0x400, 0x45F),
               (0x2010, 0x2027), (0x2030, 0x203A), 0x2044, 0x20AC, 0x2116, 0x2122, (0x2190, 0x2195), 0x2202, 0x2206,
               0x220F, 0x2211, 0x2212, 0x2215, 0x2219, 0x221A, 0x221E, 0x222B, 0x2248, 0x2260, 0x2264, 0x2265, 0x25CA,
               0xFB01, 0xFB02)
SIMBOLOS = rangos((0x20, 0x7E), 0xA9, 0xAC, 0xAE, 0xB0, 0xB1, 0xB5, 0xD7, 0xF7, 0x192, (0x391, 0x3D6), 0x2022, 0x2026,
                  0x2032, 0x2033, 0x2044, 0x20AC, 0x2111, 0x2118, 0x211C, 0x2122, 0x2126, 0x2135, (0x2190, 0x21FF),
                  (0x2200, 0x22FF), (0x2320, 0x232A), (0x239B, 0x23AF), (0x25A0, 0x25FF), (0x2600, 0x266F),
                  (0x2700, 0x27BF))


def recortar(origen, unis, destino):
    f = TTFont(origen)
    op = subset.Options()
    op.hinting = False
    op.layout_features = []
    op.name_IDs = [0, 1, 2, 3, 4, 6, 13, 14]
    op.notdef_outline = True
    op.glyph_names = True
    op.drop_tables += ["GSUB", "GPOS", "GDEF", "kern", "DSIG", "FFTM", "gasp", "prep", "fpgm", "cvt ", "hdmx", "LTSH",
                       "VDMX"]
    s = subset.Subsetter(op)
    s.populate(unicodes=sorted(unis))
    s.subset(f)
    # La OFL (3) no deja que una versión modificada —recortar es modificar— lleve el nombre reservado («Liberation»,
    # «Arimo», «Tinos», «Cousine»): se renombra. El aviso de copyright (0) y la licencia (13, 14) se quedan.
    nuevo = "PinDesk Sustituta " + destino.split(".")[0]
    for r in list(f["name"].names):
        if r.nameID in (1, 3, 4, 6, 16, 17):
            f["name"].removeNames(nameID=r.nameID)
    for nid, v in ((1, nuevo), (4, nuevo), (6, nuevo.replace(" ", "-")), (3, nuevo)):
        f["name"].setName(v, nid, 3, 1, 0x409)
    b = io.BytesIO()
    f.save(b)
    datos = b.getvalue()
    z = zlib.compress(datos, 9)
    open(os.path.join(salida, destino), "wb").write(z)
    print(f"{destino}: {len(datos)} -> {len(z)} bytes")


for fam in ("Sans", "Serif", "Mono"):
    for est in ("Regular", "Bold", "Italic", "BoldItalic"):
        recortar(os.path.join(lib, f"Liberation{fam}-{est}.ttf"), TEXTO, f"{fam.lower()}-{est.lower()}.ttf.z")
recortar(dejavu, SIMBOLOS, "simbolos.ttf.z")

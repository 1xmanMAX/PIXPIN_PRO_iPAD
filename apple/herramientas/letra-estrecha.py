#!/usr/bin/env python3
"""**La letra estrecha de los planos** (`PinDeskNarrow-*.ttf`, por Arial
Narrow y Swiss Condensed): Liberation Sans al 82 % de ancho, que es la
proporcion de Arial Narrow con Arial.

Antes iba Liberation Sans Narrow, que es GPL v2: no casa con las condiciones
de la App Store. Liberation Sans es OFL 1.1, que deja cambiarla con otro
nombre (el suyo esta reservado) y con la misma licencia.

    pip install fonttools && python3 herramientas/letra-estrecha.py
"""
import os
from fontTools.ttLib import TTFont

AQUI = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "xcode/App/FuentesPlanos")
X = 0.82
for estilo in ("Regular", "Bold"):
    f = TTFont(os.path.join(AQUI, f"LiberationSans-{estilo}.ttf"))
    # Las instrucciones de rejilla y el espaciado por parejas eran para el
    # ancho de antes.
    for t in ("fpgm", "prep", "cvt ", "hdmx", "VDMX", "LTSH", "gasp", "kern", "GPOS", "GSUB", "GDEF", "DSIG"):
        if t in f:
            del f[t]
    glifos = f["glyf"]
    for n in f.getGlyphOrder():
        g = glifos[n]
        if hasattr(g, "program"):
            g.removeHinting()
        if g.isComposite():
            for c in g.components:
                if hasattr(c, "x"):
                    c.x = round(c.x * X)
        elif g.numberOfContours > 0:
            g.coordinates.scale((X, 1))
            g.coordinates.toInt()
    for n in f.getGlyphOrder():
        glifos[n].recalcBounds(glifos)
        f["hmtx"][n] = (round(f["hmtx"][n][0] * X), getattr(glifos[n], "xMin", 0))
    f["hhea"].recalc(f)
    o = f["OS/2"]
    o.xAvgCharWidth = round(o.xAvgCharWidth * X)
    o.usWidthClass = 3
    copia = f["name"].getDebugName(0)
    f["name"].names = []
    for i, v in {0: f"{copia} Modificada (al 82 % de ancho) para PinDesk.", 1: "PinDesk Narrow", 2: estilo,
                 3: f"PinDeskNarrow-{estilo}", 4: f"PinDesk Narrow {estilo}", 5: "Version 1.000",
                 6: f"PinDeskNarrow-{estilo}", 13: "SIL Open Font License, Version 1.1",
                 14: "https://openfontlicense.org"}.items():
        f["name"].setName(v, i, 3, 1, 0x409)
        f["name"].setName(v, i, 1, 0, 0)
    f.save(os.path.join(AQUI, f"PinDeskNarrow-{estilo}.ttf"))

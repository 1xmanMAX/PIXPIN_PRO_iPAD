#!/usr/bin/env python3
# El corpus de pruebas del dibujo: PDFs inventados que cubren lo que pinta src/dibujo (trazos, recortes, texto en
# todas las clases de fuente, espacios de color, transparencia, sombreados, imágenes, patrones, giro, anotaciones,
# capas y cifrado), para compararlos con un oráculo (`pdftoppm`) en herramientas/comparar-corpus.py.
#
#   FONTTOOLS=<carpeta con fontTools> python3 -I herramientas/generar-corpus.py <carpeta de salida>
#
# Usa fuentes del sistema (Liberation, Inter, Bitstream Charter) solo al generar: los PDFs no van al repositorio.
import sys, os, zlib, io, math, random, hashlib, struct
sys.path.insert(0, os.environ.get("FONTTOOLS", ""))
from fontTools.ttLib import TTFont
from PIL import Image

SALIDA = sys.argv[1]
os.makedirs(SALIDA, exist_ok=True)
LIB = "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf"
LIBS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
OTF = "/usr/share/fonts/opentype/inter/Inter-Regular.otf"
PFB = "/usr/share/fonts/X11/Type1/c0648bt_.pfb"


class Pdf:
    def __init__(self):
        self.objs = []
        self.paginas = []
        self.extra_cat = ""

    def nuevo(self):
        self.objs.append(None)
        return len(self.objs)

    def poner(self, n, s):
        self.objs[n - 1] = s if isinstance(s, bytes) else s.encode("latin-1")

    def obj(self, s):
        n = self.nuevo()
        self.poner(n, s)
        return n

    def flujo(self, dicc, datos, comprimir=True):
        if isinstance(datos, str):
            datos = datos.encode("latin-1")
        if comprimir:
            datos = zlib.compress(datos)
            dicc = dicc + " /Filter /FlateDecode"
        return self.obj(b"<< " + dicc.encode("latin-1") + b" /Length %d >>\nstream\n" % len(datos) + datos + b"\nendstream")

    def pagina(self, contenido, recursos, caja=(0, 0, 300, 300), extra=""):
        c = self.flujo("", contenido)
        self.paginas.append((c, recursos, caja, extra))

    def escribir(self, ruta, cifrar=None):
        arbol = self.nuevo()
        kids = []
        for c, r, caja, extra in self.paginas:
            kids.append(self.obj("<< /Type /Page /Parent %d 0 R /MediaBox [%s] /Contents %d 0 R /Resources %s %s >>" % (arbol, " ".join(str(x) for x in caja), c, r, extra)))
        self.poner(arbol, "<< /Type /Pages /Kids [%s] /Count %d >>" % (" ".join("%d 0 R" % k for k in kids), len(kids)))
        cat = self.obj("<< /Type /Catalog /Pages %d 0 R %s >>" % (arbol, self.extra_cat))
        idf = hashlib.md5(ruta.encode()).digest()
        enc = None
        if cifrar is not None:
            enc, clave = rc4_encrypt_dict(cifrar, idf)
            self.cifrar_todo(clave, enc_num=None)
            encn = self.obj(enc)
        out = io.BytesIO()
        out.write(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
        ofs = []
        for i, o in enumerate(self.objs):
            ofs.append(out.tell())
            out.write(b"%d 0 obj\n" % (i + 1) + o + b"\nendobj\n")
        x = out.tell()
        out.write(b"xref\n0 %d\n0000000000 65535 f \n" % (len(self.objs) + 1))
        for o in ofs:
            out.write(b"%010d 00000 n \n" % o)
        idh = idf.hex().encode()
        tr = b"trailer\n<< /Size %d /Root %d 0 R /ID [<%s> <%s>]" % (len(self.objs) + 1, cat, idh, idh)
        if cifrar is not None:
            tr += b" /Encrypt %d 0 R" % encn
        out.write(tr + b" >>\nstartxref\n%d\n%%%%EOF\n" % x)
        open(ruta, "wb").write(out.getvalue())

    def cifrar_todo(self, clave, enc_num):
        # RC4 por objeto: cadenas (...) y flujos. Las cadenas se reescriben en hexadecimal.
        for i, o in enumerate(self.objs):
            num = i + 1
            k = hashlib.md5(clave + struct.pack("<I", num)[:3] + b"\x00\x00").digest()[: min(len(clave) + 5, 16)]
            if b"stream\n" in o:
                cab, resto = o.split(b"stream\n", 1)
                datos = resto[: resto.rindex(b"\nendstream")]
                c = rc4(k, datos)
                cab = cab.replace(b"/Length %d" % len(datos), b"/Length %d" % len(c))
                o = cab + b"stream\n" + c + b"\nendstream"
            o = cifrar_cadenas(o, k)
            self.objs[i] = o


def rc4(k, d):
    s = list(range(256)); j = 0
    for i in range(256):
        j = (j + s[i] + k[i % len(k)]) % 256; s[i], s[j] = s[j], s[i]
    i = j = 0; out = bytearray()
    for b in d:
        i = (i + 1) % 256; j = (j + s[i]) % 256; s[i], s[j] = s[j], s[i]
        out.append(b ^ s[(s[i] + s[j]) % 256])
    return bytes(out)


def cifrar_cadenas(o, k):
    # Solo las cadenas literales simples (sin paréntesis anidados) fuera de los flujos.
    if b"stream\n" in o:
        cab, resto = o.split(b"stream\n", 1)
        return cifrar_cadenas(cab, k) + b"stream\n" + resto
    out = bytearray(); i = 0
    while i < len(o):
        if o[i:i + 1] == b"(":
            j = o.index(b")", i)
            out += b"<" + rc4(k, o[i + 1:j]).hex().encode() + b">"
            i = j + 1
        else:
            out += o[i:i + 1]; i += 1
    return bytes(out)


RELLENO = bytes.fromhex("28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A")


def rc4_encrypt_dict(claves, idf):
    usuario, propietario = claves
    # Algoritmo 3 (O) y 2 (clave), R3, 128 bits.
    po = (propietario.encode() + RELLENO)[:32]
    h = hashlib.md5(po).digest()
    for _ in range(50): h = hashlib.md5(h).digest()
    pu = (usuario.encode() + RELLENO)[:32]
    o = rc4(h, pu)
    for i in range(1, 20): o = rc4(bytes(b ^ i for b in h), o)
    p = -3904
    m = hashlib.md5(pu + o + struct.pack("<i", p) + idf)
    clave = m.digest()
    for _ in range(50): clave = hashlib.md5(clave).digest()
    # Algoritmo 5 (U).
    u = rc4(clave, hashlib.md5(RELLENO + idf).digest())
    for i in range(1, 20): u = rc4(bytes(b ^ i for b in clave), u)
    u = u + b"\x00" * 16
    d = "<< /Filter /Standard /V 2 /R 3 /Length 128 /P %d /O <%s> /U <%s> >>" % (p, o.hex(), u.hex())
    return d, clave


def esc(s):
    return s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def estandar(pdf, base, cod="/Encoding /WinAnsiEncoding"):
    return pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /%s %s >>" % (base, cod))


def anchos_ttf(f, cmap, desde=32, hasta=255, enc="cp1252"):
    hm = f["hmtx"]; upm = f["head"].unitsPerEm; v = []
    for c in range(desde, hasta + 1):
        try:
            u = ord(bytes([c]).decode(enc))
        except Exception:
            u = 0
        g = cmap.get(u)
        v.append(str(round(hm[g][0] * 1000 / upm)) if g else "0")
    return " ".join(v)


def descriptor(pdf, nombre, archivo_clave, archivo, flags=32, bbox="[-200 -300 1200 1000]"):
    return pdf.obj("<< /Type /FontDescriptor /FontName /%s /Flags %d /FontBBox %s /ItalicAngle 0 /Ascent 900 /Descent -250 /CapHeight 700 /StemV 80 /%s %d 0 R >>" % (nombre, flags, bbox, archivo_clave, archivo))


def p_trazos(pdf):
    c = []
    c.append("1 0 0 RG 0 w 20 280 m 280 280 l S")
    for i, w in enumerate([0.3, 1, 3, 8]):
        c.append("%g w %d J 0 0.4 0.8 RG 20 %d m 140 %d l S" % (w, i % 3, 260 - i * 16, 260 - i * 16))
    c.append("6 w 0 j 160 200 m 200 250 l 240 200 l S 1 j 160 170 m 200 220 l 240 170 l S 2 j 160 140 m 200 190 l 240 140 l S")
    c.append("2 w [6 3] 0 d 0 g 20 180 m 140 180 l S [2 2 8] 1 d 20 170 m 140 170 l S [] 0 d")
    c.append("0.2 0.6 0.2 rg 20 100 m 60 150 l 100 100 l 30 135 l 90 135 l f")
    c.append("0.6 0.2 0.6 rg 110 100 m 150 150 l 190 100 l 120 135 l 180 135 l f*")
    c.append("0 0 0 1 K 1 0 0 0 k 2 w 200 60 80 80 re B")
    c.append("0.5 g 20 20 m 40 80 100 80 120 20 c S 0 0 1 rg 20 20 m 60 0 120 20 v 140 10 120 0 y h f")
    c.append("q 230 40 m 270 40 l 270 80 l 230 80 l h W n 0.9 0.5 0 rg 220 30 m 250 95 l 285 30 l f Q")
    c.append("q 130 30 m 130 41 139 50 150 50 c 161 50 170 41 170 30 c 170 19 161 10 150 10 c 139 10 130 19 130 30 c W n 0 0.7 0.7 rg 120 0 60 60 re f Q")
    pdf.pagina("\n".join(c), "<< >>")


def p_estandar(pdf):
    fs = {"F1": "Helvetica", "F2": "Times-Roman", "F3": "Courier", "F4": "Helvetica-Bold", "F5": "Times-BoldItalic", "F6": "Courier-Oblique"}
    rec = " ".join("/%s %d 0 R" % (k, estandar(pdf, v)) for k, v in fs.items())
    rec += " /S %d 0 R /Z %d 0 R" % (estandar(pdf, "Symbol", ""), estandar(pdf, "ZapfDingbats", ""))
    c = ["BT"]
    y = 270
    for k, v in fs.items():
        c.append("/%s 15 Tf 1 0 0 1 15 %d Tm (%s: \xc1\xe9\xf1 \x80 fi \x93q\x94) Tj" % (k, y, esc(v)))
        y -= 22
    c.append("/S 16 Tf 1 0 0 1 15 %d Tm (abgdpW \xa5\xb6\xe5\xf2) Tj" % y); y -= 22
    c.append("/Z 16 Tf 1 0 0 1 15 %d Tm (3456HIlnsu\xac\xad) Tj" % y); y -= 26
    c.append("/F1 14 Tf 1 0 0 1 15 %d Tm 2 Tc 4 Tw (Tc y Tw) Tj 0 Tc 0 Tw 150 Tz ( Tz150) Tj 100 Tz" % y); y -= 22
    c.append("1 0 0 1 15 %d Tm [(Kern)-500(ing) 300 (TJ)] TJ 5 Ts (arriba) Tj 0 Ts" % y); y -= 26
    c.append("/F4 22 Tf 1 Tr 0.5 w 1 0 0 RG 1 0 0 1 15 %d Tm (Contorno) Tj 2 Tr 0 0 1 rg ( Ambos) Tj 0 Tr" % y); y -= 30
    c.append("ET")
    c.append("BT /F4 30 Tf 7 Tr 1 0 0 1 15 %d Tm (RECORTE) Tj ET" % y)
    c.append("1 0 0 rg 0 0 300 300 re f 0 0 1 rg 15 %d 200 12 re f" % y)
    pdf.pagina("\n".join(c), "<< /Font << %s >> >>" % rec)


def p_truetype(pdf):
    f = TTFont(LIB); cmap = f.getBestCmap(); datos = open(LIB, "rb").read()
    ff = pdf.flujo("/Length1 %d" % len(datos), datos)
    d = descriptor(pdf, "LiberationSerif", "FontFile2", ff)
    tt = pdf.obj("<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSerif /FirstChar 32 /LastChar 255 /Widths [%s] /Encoding /WinAnsiEncoding /FontDescriptor %d 0 R >>" % (anchos_ttf(f, cmap), d))
    # La misma como CID (Identity-H, CIDToGIDMap Identity): los códigos son los glifos.
    texto = "CID Identidad: Ñandú ½ €"
    gids = [f.getGlyphID(f.getBestCmap()[ord(ch)]) for ch in texto]
    hm = f["hmtx"]; upm = f["head"].unitsPerEm
    w = " ".join("%d [%d]" % (g, round(hm[f.getGlyphName(g)][0] * 1000 / upm)) for g in sorted(set(gids)))
    ff2 = pdf.flujo("/Length1 %d" % len(datos), datos)
    d2 = descriptor(pdf, "LiberationSerifCID", "FontFile2", ff2, flags=4)
    cid = pdf.obj("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSerifCID /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor %d 0 R /W [%s] /CIDToGIDMap /Identity >>" % (d2, w))
    t0 = pdf.obj("<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSerifCID /Encoding /Identity-H /DescendantFonts [%d 0 R] >>" % cid)
    hexs = "".join("%04X" % g for g in gids)
    c = "BT /T 20 Tf 1 0 0 1 15 260 Tm (TrueType: \xc1rbol \x80 \x93ok\x94) Tj /T 12 Tf 1 0 0 1 15 235 Tm (abcdefghijklmnopqrstuvwxyz 0123456789) Tj /C 18 Tf 1 0 0 1 15 200 Tm <%s> Tj /T 40 Tf 0.6 0 0 rg 0.966 0.259 -0.259 0.966 40 80 Tm (Girado) Tj ET" % hexs
    pdf.pagina(c, "<< /Font << /T %d 0 R /C %d 0 R >> >>" % (tt, t0))


def pfb_a_partes(ruta):
    d = open(ruta, "rb").read(); partes = []; i = 0
    while i < len(d) and d[i] == 0x80 and d[i + 1] != 3:
        n = struct.unpack("<I", d[i + 2:i + 6])[0]
        partes.append(d[i + 6:i + 6 + n]); i += 6 + n
    return partes


def p_cff_type1(pdf):
    # OpenType CFF entera (FontFile3 /OpenType).
    f = TTFont(OTF); cmap = f.getBestCmap(); datos = open(OTF, "rb").read()
    ff = pdf.flujo("/Subtype /OpenType", datos)
    d = descriptor(pdf, "Inter", "FontFile3", ff)
    otf = pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /Inter /FirstChar 32 /LastChar 255 /Widths [%s] /Encoding /WinAnsiEncoding /FontDescriptor %d 0 R >>" % (anchos_ttf(f, cmap), d))
    # El CFF a pelo (FontFile3 /Type1C), con /Differences por nombre de glifo.
    cff = f.reader["CFF "]
    ff2 = pdf.flujo("/Subtype /Type1C", cff)
    d2 = descriptor(pdf, "InterC", "FontFile3", ff2)
    nombres = ["A", "B", "C", "a", "b", "c", "eacute", "ntilde", "zero", "one", "two"]
    anch = []
    for n in nombres:
        anch.append(str(f["hmtx"][n][0]) if n in f["hmtx"].metrics else "500")
    t1c = pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /InterC /FirstChar 65 /LastChar %d /Widths [%s] /Encoding << /Type /Encoding /Differences [65 %s] >> /FontDescriptor %d 0 R >>" % (64 + len(nombres), " ".join(anch), " ".join("/" + n for n in nombres), d2))
    # Type 1 (Bitstream Charter) con Length1/2/3.
    partes = pfb_a_partes(PFB)
    claro, cifrado = partes[0], partes[1]
    resto = partes[2] if len(partes) > 2 else b""
    ff3 = pdf.flujo("/Length1 %d /Length2 %d /Length3 %d" % (len(claro), len(cifrado), len(resto)), claro + cifrado + resto)
    d3 = descriptor(pdf, "CharterBT-Roman", "FontFile", ff3, flags=34)
    t1 = pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /CharterBT-Roman /Encoding /WinAnsiEncoding /FontDescriptor %d 0 R >>" % d3)
    c = "BT /O 18 Tf 1 0 0 1 15 260 Tm (OpenType CFF: \xc1\xe9\xf1 \x80 0123) Tj /C 22 Tf 1 0 0 1 15 220 Tm (ABCDEFGHIJK) Tj /P 20 Tf 1 0 0 1 15 180 Tm (Type 1 Charter: \xc1rbol \xe9\xf1) Tj /P 11 Tf 1 0 0 1 15 155 Tm (The quick brown fox jumps over the lazy dog.) Tj ET"
    pdf.pagina(c, "<< /Font << /O %d 0 R /C %d 0 R /P %d 0 R >> >>" % (otf, t1c, t1))


def p_type3(pdf):
    g1 = pdf.flujo("", "1000 0 0 0 750 750 d1 0 0 m 375 750 l 750 0 l h f")
    g2 = pdf.flujo("", "1000 0 d0 0 0 1 rg 50 50 650 650 re f 1 1 0 rg 200 200 300 300 re f")
    t3 = pdf.obj("<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /tri %d 0 R /cua %d 0 R >> /Encoding << /Type /Encoding /Differences [65 /tri /cua] >> /FirstChar 65 /LastChar 66 /Widths [1000 1000] /Resources << >> >>" % (g1, g2))
    c = "BT /T 40 Tf 1 0 0 rg 1 0 0 1 20 200 Tm (ABAB) Tj 0 0.6 0 rg 1 0 0 1 20 120 Tm /T 60 Tf (BA) Tj ET"
    pdf.pagina(c, "<< /Font << /T %d 0 R >> >>" % t3)


def p_colores(pdf):
    icc = pdf.flujo("/N 1 /Alternate /DeviceGray", b"\x00" * 128)
    f4 = pdf.flujo("/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1]", "{ 2 copy add 2 div 3 1 roll exch pop 0 }")
    cs = ("/Lab [/Lab << /WhitePoint [0.9505 1 1.089] /Range [-100 100 -100 100] >>] /ICC [/ICCBased %d 0 R] "
          "/Idx [/Indexed /DeviceRGB 3 <FF0000 00FF00 0000FF FFFF00>] "
          "/Sep [/Separation /Naranja /DeviceCMYK << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 0.5 1 0] /N 1 >>] "
          "/DN [/DeviceN [/Cian /Magenta] /DeviceRGB %d 0 R] /Todas [/Separation /All /DeviceGray << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>]") % (icc, f4)
    c = []
    for i, (n, v) in enumerate([("Lab", "50 60 40"), ("Lab", "80 -60 70"), ("ICC", "0.3"), ("Idx", "0"), ("Idx", "3"), ("Sep", "1"), ("Sep", "0.4"), ("DN", "1 0"), ("DN", "0.3 0.9"), ("Todas", "0.6")]):
        c.append("/%s cs %s sc %d %d 50 50 re f" % (n, v, 20 + (i % 5) * 55, 220 - (i // 5) * 70))
    c.append("0.3 0.6 0.9 0.1 k 20 20 120 60 re f 0.9 g 160 20 120 60 re f")
    pdf.pagina("\n".join(c), "<< /ColorSpace << %s >> >>" % cs)


def p_transparencia(pdf):
    gs = "/A << /ca 0.5 /CA 0.5 >> /M << /BM /Multiply >> /S << /BM /Screen >> /D << /BM /Difference >> /N << /BM /Normal /ca 1 >>"
    grad = pdf.obj("<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 300 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> /Extend [true true] >>")
    g = pdf.flujo("/Type /XObject /Subtype /Form /BBox [0 0 300 300] /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Shading << /Sh %d 0 R >> >>" % grad, "/Sh sh")
    gs += " /SM << /SMask << /S /Luminosity /G %d 0 R >> >>" % g
    form = pdf.flujo("/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Group << /S /Transparency >>", "1 0 0 rg 0 0 70 70 re f 0 0 1 rg 30 30 70 70 re f")
    c = ["1 0.8 0 rg 0 0 300 150 re f",
         "1 0 0 rg 20 200 80 80 re f /A gs 0 0 1 rg 60 170 80 80 re f /N gs",
         "/M gs 0 0.8 0 rg 160 200 60 60 re f /S gs 0.8 0 0.8 rg 200 170 60 60 re f /D gs 1 1 1 rg 230 230 50 50 re f /N gs",
         "q /SM gs 0 0 0.6 rg 20 20 260 110 re f Q",
         "q /A gs 1 0 0 1 180 20 cm /Fm Do Q"]
    pdf.pagina("\n".join(c), "<< /ExtGState << %s >> /XObject << /Fm %d 0 R >> >>" % (gs, form))


def p_sombreados(pdf):
    fn = "<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >>"
    ax = pdf.obj("<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [20 220 130 280] /Function %s /Extend [false true] >>" % fn)
    pts = ("<< /FunctionType 3 /Domain [0 1] /Functions [<< /FunctionType 2 /Domain [0 1] /C0 [1 1 0] /C1 [1 0 0] /N 1 >> "
           "<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0.5 0] /N 1 >>] /Bounds [0.5] /Encode [0 1 0 1] >>")
    ra = pdf.obj("<< /ShadingType 3 /ColorSpace /DeviceRGB /Coords [215 245 5 225 250 45] /Function %s /Extend [true true] >>" % pts)
    muestras = bytes(int(255 * (0.5 + 0.5 * math.sin(i / 3.0))) for i in range(16 * 16 * 1))
    f0 = pdf.flujo("/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [16 16] /BitsPerSample 8", muestras)
    t1 = pdf.obj("<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] /Matrix [110 0 0 70 20 130] /Function %d 0 R >>" % f0)
    # Tipo 4: dos triángulos libres (8 bits de bandera, 16 de coordenada, 8 de color).
    def v(fl, x, y, r, g, b):
        return struct.pack(">BHHBBB", fl, int(x / 300 * 65535), int(y / 300 * 65535), r, g, b)
    tri = v(0, 160, 130, 255, 0, 0) + v(0, 280, 130, 0, 255, 0) + v(0, 220, 200, 0, 0, 255) + v(1, 280, 200, 255, 255, 0)
    t4 = pdf.flujo("/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 16 /BitsPerComponent 8 /BitsPerFlag 8 /Decode [0 300 0 300 0 1 0 1 0 1]", tri, comprimir=False)
    # Tipo 6: un parche de Coons.
    puntos = [(20, 20), (20, 60), (40, 100), (30, 120), (70, 130), (110, 110), (140, 120), (130, 80), (150, 40), (140, 20), (100, 30), (60, 10)]
    dat = struct.pack(">B", 0) + b"".join(struct.pack(">HH", int(x / 300 * 65535), int(y / 300 * 65535)) for x, y in puntos)
    dat += bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])
    t6 = pdf.flujo("/ShadingType 6 /ColorSpace /DeviceRGB /BitsPerCoordinate 16 /BitsPerComponent 8 /BitsPerFlag 8 /Decode [0 300 0 300 0 1 0 1 0 1]", dat, comprimir=False)
    pat = pdf.obj("<< /PatternType 2 /Shading %d 0 R /Matrix [1 0 0 1 0 0] >>" % ax)
    c = ["/Ax sh", "q 160 210 m 280 210 l 280 290 l 160 290 l h W n /Ra sh Q", "q 20 130 110 70 re W n /T1 sh Q", "/T4 sh", "/T6 sh",
         "/Pattern cs /P scn 160 20 120 60 re f"]
    pdf.pagina("\n".join(c), "<< /Shading << /Ax %d 0 R /Ra %d 0 R /T1 %d 0 R /T4 %d 0 R /T6 %d 0 R >> /Pattern << /P %d 0 R >> >>" % (ax, ra, t1, t4, t6, pat))


def p_imagenes(pdf):
    w, h = 32, 24
    rgb = bytes(v for y in range(h) for x in range(w) for v in (x * 8, y * 10, 128))
    i1 = pdf.flujo("/Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceRGB /BitsPerComponent 8" % (w, h), rgb)
    im = Image.new("RGB", (64, 48))
    for y in range(48):
        for x in range(64):
            im.putpixel((x, y), (255 - x * 4, y * 5, (x * y) % 255))
    b = io.BytesIO(); im.save(b, "JPEG", quality=92)
    i2 = pdf.flujo("/Type /XObject /Subtype /Image /Width 64 /Height 48 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode", b.getvalue(), comprimir=False)
    imc = im.convert("CMYK"); b = io.BytesIO(); imc.save(b, "JPEG", quality=92)
    i3 = pdf.flujo("/Type /XObject /Subtype /Image /Width 64 /Height 48 /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /DCTDecode", b.getvalue(), comprimir=False)
    bits = bytes(((0xAA if (y // 2) % 2 else 0x55) ^ (0xFF if y > 12 else 0)) for y in range(24) for _ in range(2))
    i4 = pdf.flujo("/Type /XObject /Subtype /Image /Width 16 /Height 24 /ColorSpace /DeviceGray /BitsPerComponent 1", bits)
    idx = bytes(((x // 2) % 4) << 4 | ((x // 2 + 1) % 4) for y in range(8) for x in range(8))
    i5 = pdf.flujo("/Type /XObject /Subtype /Image /Width 16 /Height 8 /ColorSpace [/Indexed /DeviceRGB 3 <FF000000FF000000FFFFFF00>] /BitsPerComponent 4", idx)
    st = pdf.flujo("/Type /XObject /Subtype /Image /Width 16 /Height 16 /ImageMask true", bytes((0x0F if y < 8 else 0xF0) for y in range(16) for _ in range(2)))
    alfa = bytes(int(255 * x / 31) for y in range(24) for x in range(32))
    sm = pdf.flujo("/Type /XObject /Subtype /Image /Width 32 /Height 24 /ColorSpace /DeviceGray /BitsPerComponent 8", alfa)
    i6 = pdf.flujo("/Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask %d 0 R" % (w, h, sm), rgb)
    ck = pdf.flujo("/Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceRGB /BitsPerComponent 8 /Mask [0 120 0 255 0 255] /Decode [1 0 1 0 1 0]" % (w, h), rgb)
    en_linea = "BI /W 4 /H 4 /CS /G /BPC 8 ID " + "".join(chr(v) for v in [0, 80, 160, 240, 80, 160, 240, 0, 160, 240, 0, 80, 240, 0, 80, 160]) + " EI"
    c = ["0.85 g 0 0 300 300 re f",
         "q 80 0 0 60 10 230 cm /I1 Do Q", "q 80 0 0 60 100 230 cm /I2 Do Q", "q 80 0 0 60 190 230 cm /I3 Do Q",
         "q 40 0 0 60 10 160 cm /I4 Do Q", "q 80 0 0 40 60 170 cm /I5 Do Q", "1 0 0 rg q 60 0 0 60 150 150 cm /St Do Q",
         "q 80 0 0 60 10 80 cm /I6 Do Q", "q 80 0 0 60 100 80 cm /Ck Do Q",
         "q 60 0 0 60 200 80 cm " + en_linea + " Q",
         "q 0 60 -80 0 120 10 cm /I2 Do Q"]
    pdf.pagina("\n".join(c), "<< /XObject << /I1 %d 0 R /I2 %d 0 R /I3 %d 0 R /I4 %d 0 R /I5 %d 0 R /St %d 0 R /I6 %d 0 R /Ck %d 0 R >> >>" % (i1, i2, i3, i4, i5, st, i6, ck))


def p_patrones(pdf):
    cel = pdf.flujo("/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 20 20] /XStep 20 /YStep 20 /Resources << >>",
                    "1 0 0 rg 0 0 10 10 re f 0 0 1 rg 10 10 10 10 re f")
    sin = pdf.flujo("/Type /Pattern /PatternType 1 /PaintType 2 /TilingType 1 /BBox [0 0 12 12] /XStep 12 /YStep 12 /Matrix [0.866 0.5 -0.5 0.866 0 0] /Resources << >>",
                    "1 w 0 0 m 12 12 l S 6 6 3 0 360 re f")
    c = ["/Pattern cs /P1 scn 20 160 260 120 re f",
         "/CS0 cs 0 0.6 0 /P2 scn 20 20 260 120 re f",
         "0 g 2 w 20 160 260 120 re S"]
    pdf.pagina("\n".join(c), "<< /Pattern << /P1 %d 0 R /P2 %d 0 R >> /ColorSpace << /CS0 [/Pattern /DeviceRGB] >> >>" % (cel, sin))


def p_girada(pdf):
    f = estandar(pdf, "Helvetica")
    c = "0.9 0.9 1 rg 0 0 400 300 re f 1 0 0 rg 20 20 100 50 re f BT /F 24 Tf 0 g 1 0 0 1 30 200 Tm (Girada 90) Tj ET 0 0 1 RG 4 w 0 0 m 400 300 l S"
    pdf.pagina(c, "<< /Font << /F %d 0 R >> >>" % f, caja=(0, 0, 400, 300), extra="/Rotate 90 /CropBox [10 10 390 290]")


def p_anotacion_capas(pdf):
    f = estandar(pdf, "Helvetica")
    visible = pdf.obj("<< /Type /OCG /Name (Visible) >>")
    oculta = pdf.obj("<< /Type /OCG /Name (Oculta) >>")
    pdf.extra_cat = "/OCProperties << /OCGs [%d 0 R %d 0 R] /D << /OFF [%d 0 R] >> >>" % (visible, oculta, oculta)
    ap = pdf.flujo("/Type /XObject /Subtype /Form /BBox [0 0 100 40] /Resources << /Font << /F %d 0 R >> >>" % f,
                   "1 1 0 rg 0 0 100 40 re f 0 g BT /F 14 Tf 8 14 Td (Nota AP) Tj ET")
    an = pdf.obj("<< /Type /Annot /Subtype /FreeText /Rect [150 200 250 240] /AP << /N %d 0 R >> /F 4 >>" % ap)
    xo = pdf.flujo("/Type /XObject /Subtype /Form /BBox [0 0 300 300] /OC %d 0 R" % oculta, "1 0 0 rg 0 0 300 300 re f")
    c = ("BT /F 16 Tf 1 0 0 1 20 260 Tm (Capas y anotaciones) Tj ET /OC /V BDC 0 0.6 0 rg 20 120 100 100 re f EMC "
         "/OC /O BDC 1 0 0 rg 150 120 100 60 re f EMC /X Do")
    pdf.pagina(c, "<< /Font << /F %d 0 R >> /Properties << /V %d 0 R /O %d 0 R >> /XObject << /X %d 0 R >> >>" % (f, visible, oculta, xo),
               extra="/Annots [%d 0 R]" % an)


def p_plano(pdf, n=20000, textos=1500, semilla=7):
    random.seed(semilla)
    f = estandar(pdf, "Helvetica")
    c = ["0.3 w"]
    for i in range(n):
        x, y = random.uniform(0, 1190), random.uniform(0, 840)
        c.append("%.2f %.2f m %.2f %.2f l %s S" % (x, y, x + random.uniform(-40, 40), y + random.uniform(-40, 40), "" if i % 50 else "0.%d G" % (i % 9)))
    c.append("BT /F 4 Tf")
    for i in range(textos):
        c.append("1 0 0 1 %.1f %.1f Tm (C-%d 12.5m) Tj" % (random.uniform(0, 1150), random.uniform(0, 830), i))
    c.append("ET")
    pdf.pagina("\n".join(c), "<< /Font << /F %d 0 R >> >>" % f, caja=(0, 0, 1191, 842))


pdf = Pdf()
for p in (p_trazos, p_estandar, p_truetype, p_cff_type1, p_type3, p_colores, p_transparencia, p_sombreados, p_imagenes, p_patrones, p_girada, p_anotacion_capas):
    p(pdf)
pdf.escribir(os.path.join(SALIDA, "corpus.pdf"))

pdf = Pdf(); p_estandar(pdf); p_imagenes(pdf)
pdf.escribir(os.path.join(SALIDA, "cifrado.pdf"), cifrar=("", "dueno"))

pdf = Pdf(); p_plano(pdf)
pdf.escribir(os.path.join(SALIDA, "plano.pdf"))
pdf = Pdf(); p_plano(pdf, n=200000, textos=8000, semilla=3)
pdf.escribir(os.path.join(SALIDA, "plano-pesado.pdf"))

# Una página «normal»: texto corrido en dos columnas y un dibujo.
pdf = Pdf(); f = TTFont(LIBS); cmap = f.getBestCmap(); datos = open(LIBS, "rb").read()
ff = pdf.flujo("/Length1 %d" % len(datos), datos)
d = descriptor(pdf, "LiberationSans", "FontFile2", ff)
tt = pdf.obj("<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 /LastChar 255 /Widths [%s] /Encoding /WinAnsiEncoding /FontDescriptor %d 0 R >>" % (anchos_ttf(f, cmap), d))
random.seed(1)
palabras = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua".split()
c = ["BT /T 9 Tf 11 TL"]
for col in range(2):
    c.append("1 0 0 1 %d 800 Tm" % (50 + col * 260))
    for _ in range(64):
        c.append("(%s) '" % " ".join(random.choice(palabras) for _ in range(9)))
c.append("ET 0.2 0.4 0.8 RG 1 w 50 40 m 545 40 l S")
pdf.pagina("\n".join(c), "<< /Font << /T %d 0 R >> >>" % tt, caja=(0, 0, 595, 842))
pdf.escribir(os.path.join(SALIDA, "normal.pdf"))
print("corpus en", SALIDA)

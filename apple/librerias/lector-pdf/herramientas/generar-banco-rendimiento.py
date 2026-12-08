#!/usr/bin/env python3
# Los PDFs del banco de rendimiento (examples/rendimiento.rs, docs/rendimiento.md): cuatro documentos GRANDES e
# INVENTADOS aquí (ningún archivo de nadie), con semilla fija para que las medidas se puedan repetir.
#
#   python3 -I herramientas/generar-banco-rendimiento.py <carpeta de salida fuera del repo>
#
# 1. plano.pdf     plano vectorial denso: 3 hojas A1, rejilla, 150 000 trazos finos y 4 000 rótulos cada una.
# 2. texto.pdf     texto largo: 600 páginas A4 de 46 renglones, con flujo de referencias (/XRef) y paquetes (/ObjStm).
# 3. escaneado.pdf 60 páginas escaneadas: una foto JPEG (DCTDecode) de 1654×2339 (200 ppp) a toda la hoja.
# 4. fuentes.pdf   120 páginas con muchas fuentes: ~30 TrueType del sistema incrustadas enteras (FontFile2), varias
#                  por página.
#
# Usa Pillow (JPEG y anchos de las letras) y las fuentes del sistema solo al generar: los PDFs no van al repositorio.
import sys, os, zlib, io, random, glob
from PIL import Image, ImageDraw, ImageFont, ImageFilter

SALIDA = sys.argv[1]
os.makedirs(SALIDA, exist_ok=True)

PALABRAS = ("muro losa viga cota eje nivel planta corte detalle armado hormigón acero cimentación zapata pilar "
            "escalera rampa forjado cubierta fachada ventana puerta tabique instalación desagüe pendiente junta "
            "replanteo medición presupuesto memoria pliego cláusula contrato entrega plazo garantía revisión").split()


class Pdf:
    def __init__(self):
        self.objs = []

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
            datos = zlib.compress(datos, 6)
            dicc = dicc + " /Filter /FlateDecode"
        return self.obj(b"<< " + dicc.encode("latin-1") + b" /Length %d >>\nstream\n" % len(datos) + datos + b"\nendstream")

    def escribir(self, ruta, raiz, paquetes=False):
        """Clásico (tabla xref) o, con `paquetes`, los diccionarios en /ObjStm y un flujo /XRef (PDF 1.5)."""
        out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
        n = len(self.objs)
        entradas = {}  # num -> (tipo, a, b)
        empaquetables = [] if not paquetes else [i + 1 for i, o in enumerate(self.objs) if b"stream\n" not in o]
        en_paquete = set(empaquetables)
        for i, o in enumerate(self.objs):
            num = i + 1
            if num in en_paquete:
                continue
            entradas[num] = (1, len(out), 0)
            out += b"%d 0 obj\n" % num + o + b"\nendobj\n"
        total = n
        if paquetes:
            for k in range(0, len(empaquetables), 200):
                grupo = empaquetables[k:k + 200]
                cab, cuerpo = [], bytearray()
                for j, num in enumerate(grupo):
                    cab.append(b"%d %d" % (num, len(cuerpo)))
                    cuerpo += self.objs[num - 1] + b"\n"
                    entradas[num] = (2, total + 1, j)
                cabb = b" ".join(cab) + b"\n"
                datos = zlib.compress(cabb + bytes(cuerpo), 6)
                total += 1
                entradas[total] = (1, len(out), 0)
                out += b"%d 0 obj\n<< /Type /ObjStm /N %d /First %d /Filter /FlateDecode /Length %d >>\nstream\n" % (total, len(grupo), len(cabb), len(datos)) + datos + b"\nendstream\nendobj\n"
            total += 1
            xnum = total
            entradas[xnum] = (1, len(out), 0)
            filas = bytearray()
            for num in range(0, total + 1):
                t, a, b = entradas.get(num, (0, 0, 65535 if num == 0 else 0))
                filas += bytes([t]) + a.to_bytes(4, "big") + b.to_bytes(2, "big")
            datos = zlib.compress(bytes(filas), 6)
            ini = len(out)
            out += b"%d 0 obj\n<< /Type /XRef /Size %d /W [1 4 2] /Root %d 0 R /Filter /FlateDecode /Length %d >>\nstream\n" % (xnum, total + 1, raiz, len(datos)) + datos + b"\nendstream\nendobj\n"
            out += b"startxref\n%d\n%%%%EOF\n" % ini
        else:
            ini = len(out)
            out += b"xref\n0 %d\n0000000000 65535 f \n" % (n + 1)
            for num in range(1, n + 1):
                out += b"%010d 00000 n \n" % entradas[num][1]
            out += b"trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (n + 1, raiz, ini)
        with open(ruta, "wb") as f:
            f.write(out)
        print(ruta, len(out) // 1024, "KB")


def arbol(pdf, paginas):
    """paginas: lista de (contenido, recursos, caja). Árbol de dos niveles (nodos de 50 hojas), como los de verdad."""
    raiz = pdf.nuevo()
    nodos = []
    for k in range(0, len(paginas), 50):
        nodo = pdf.nuevo()
        kids = []
        for c, r, caja in paginas[k:k + 50]:
            cn = pdf.flujo("", c)
            kids.append(pdf.obj("<< /Type /Page /Parent %d 0 R /MediaBox [%s] /Contents %d 0 R /Resources %s >>" % (nodo, " ".join("%g" % x for x in caja), cn, r)))
        pdf.poner(nodo, "<< /Type /Pages /Parent %d 0 R /Kids [%s] /Count %d >>" % (raiz, " ".join("%d 0 R" % x for x in kids), len(kids)))
        nodos.append((nodo, len(kids)))
    pdf.poner(raiz, "<< /Type /Pages /Kids [%s] /Count %d >>" % (" ".join("%d 0 R" % x for x, _ in nodos), len(paginas)))
    return pdf.obj("<< /Type /Catalog /Pages %d 0 R >>" % raiz)


def lit(s):
    return "(" + s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)") + ")"


def helvetica(pdf):
    return pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")


def plano():
    pdf = Pdf()
    f1 = helvetica(pdf)
    paginas = []
    w, h = 2384, 1684
    for hoja in range(3):
        az = random.Random(1000 + hoja)
        c = ["0.2 w 0 0 0 RG"]
        for i in range(121):
            x = i * w / 120
            c.append("%.2f 0 m %.2f %d l S" % (x, x, h))
        for i in range(81):
            y = i * h / 80
            c.append("0 %.2f m %d %.2f l S" % (y, w, y))
        c.append("0.35 w 0.1 0.1 0.5 RG")
        for _ in range(150_000):
            x, y = az.randrange(23800) / 10, az.randrange(16800) / 10
            c.append("%.1f %.1f m %.1f %.1f l S" % (x, y, x + (az.randrange(400) - 200) / 10, y + (az.randrange(400) - 200) / 10))
        c.append("0 g")
        for _ in range(4000):
            x, y = az.randrange(23000) / 10, az.randrange(16700) / 10
            c.append("BT /F1 %d Tf %.1f %.1f Td %s Tj ET" % (4 + az.randrange(4), x, y, lit("%s %d" % (az.choice(PALABRAS), az.randrange(999)))))
        paginas.append(("\n".join(c), "<< /Font << /F1 %d 0 R >> >>" % f1, (0, 0, w, h)))
    pdf.escribir(os.path.join(SALIDA, "plano.pdf"), arbol(pdf, paginas))


def texto():
    pdf = Pdf()
    f1 = helvetica(pdf)
    f2 = pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold /Encoding /WinAnsiEncoding >>")
    az = random.Random(42)
    paginas = []
    for p in range(600):
        c = ["BT /F2 14 Tf 56 790 Td %s Tj ET" % lit("Capítulo %d. %s" % (p + 1, az.choice(PALABRAS).capitalize()))]
        for k in range(46):
            s = ""
            while len(s) < 92:
                s += az.choice(PALABRAS) + " "
            c.append("BT /F1 10 Tf 56 %.1f Td %s Tj ET" % (760 - k * 15.2, lit(s)))
        paginas.append(("\n".join(c), "<< /Font << /F1 %d 0 R /F2 %d 0 R >> >>" % (f1, f2), (0, 0, 595, 842)))
    pdf.escribir(os.path.join(SALIDA, "texto.pdf"), arbol(pdf, paginas), paquetes=True)


def escaneado():
    pdf = Pdf()
    az = random.Random(7)
    iw, ih = 1654, 2339
    # Una «hoja escaneada»: papel con grano y renglones oscuros borrosos; cada página, desplazada y con su ruido.
    base = Image.effect_noise((iw, ih), 18).point(lambda v: 228 + (v - 128) // 6)
    paginas = []
    for p in range(60):
        im = base.copy()
        dib = ImageDraw.Draw(im)
        for k in range(48):
            y = 160 + k * 44 + az.randrange(6)
            x = 140
            while x < iw - 200:
                lw = 30 + az.randrange(120)
                dib.rectangle([x, y, x + lw, y + 16 + az.randrange(6)], fill=40 + az.randrange(40))
                x += lw + 14 + az.randrange(10)
        if p % 3 == 0:
            dib.rectangle([300, 900, 1300, 1500], fill=120)
        im = im.filter(ImageFilter.GaussianBlur(1.2))
        if p % 2:
            im = Image.merge("RGB", (im, im.point(lambda v: min(255, v + 6)), im.point(lambda v: max(0, v - 10))))
        b = io.BytesIO()
        im.save(b, "JPEG", quality=70)
        esp = "/DeviceRGB" if im.mode == "RGB" else "/DeviceGray"
        img = pdf.flujo("/Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace %s /BitsPerComponent 8 /Filter /DCTDecode" % (iw, ih, esp), b.getvalue(), comprimir=False)
        paginas.append(("q 595.3 0 0 841.9 0 0 cm /Im0 Do Q", "<< /XObject << /Im0 %d 0 R >> >>" % img, (0, 0, 595.3, 841.9)))
    pdf.escribir(os.path.join(SALIDA, "escaneado.pdf"), arbol(pdf, paginas))


def fuentes():
    pdf = Pdf()
    rutas = sorted(glob.glob("/usr/share/fonts/truetype/liberation/*.ttf") + glob.glob("/usr/share/fonts/truetype/crosextra/*.ttf")
                   + glob.glob("/usr/share/fonts/truetype/freefont/*.ttf") + [r for r in glob.glob("/usr/share/fonts/truetype/dejavu/*.ttf") if "Math" not in r])[:34]
    fs = []
    for k, ruta in enumerate(rutas):
        datos = open(ruta, "rb").read()
        ff = pdf.flujo("/Length1 %d" % len(datos), datos)
        pil = ImageFont.truetype(ruta, 1000)
        anchos = []
        for c in range(32, 256):
            try:
                anchos.append(str(int(round(pil.getlength(bytes([c]).decode("cp1252"))))))
            except Exception:
                anchos.append("500")
        nombre = "F%02d+%s" % (k, os.path.basename(ruta)[:-4].replace(" ", ""))
        fd = pdf.obj("<< /Type /FontDescriptor /FontName /%s /Flags 32 /FontBBox [-200 -300 1200 1000] /ItalicAngle 0 /Ascent 900 /Descent -250 /CapHeight 700 /StemV 80 /FontFile2 %d 0 R >>" % (nombre, ff))
        fs.append(pdf.obj("<< /Type /Font /Subtype /TrueType /BaseFont /%s /FirstChar 32 /LastChar 255 /Widths [%s] /Encoding /WinAnsiEncoding /FontDescriptor %d 0 R >>" % (nombre, " ".join(anchos), fd)))
    az = random.Random(99)
    paginas = []
    for p in range(120):
        usadas = az.sample(range(len(fs)), 8)
        rec = "<< /Font << %s >> >>" % " ".join("/T%d %d 0 R" % (j, fs[j]) for j in usadas)
        c = []
        y = 790
        while y > 60:
            j = az.choice(usadas)
            tam = az.choice([8, 9, 10, 11, 12, 14, 18])
            s = ""
            while len(s) < 520 / tam * 9:
                s += az.choice(PALABRAS) + " "
            c.append("BT /T%d %d Tf %.2f %.2f %.2f rg 50 %.1f Td %s Tj ET" % (j, tam, az.random() * 0.3, az.random() * 0.3, az.random() * 0.5, y, lit(s[:int(1000 / tam * 4.4)])))
            y -= tam * 1.35
        paginas.append(("\n".join(c), rec, (0, 0, 595, 842)))
    pdf.escribir(os.path.join(SALIDA, "fuentes.pdf"), arbol(pdf, paginas))


for f in (plano, texto, escaneado, fuentes):
    f()

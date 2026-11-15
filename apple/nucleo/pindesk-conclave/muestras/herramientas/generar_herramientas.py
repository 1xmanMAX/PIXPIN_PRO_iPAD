#!/usr/bin/env python3
"""Genera la matriz de PDF cifrados por herramientas ajenas (qpdf/pikepdf, pypdf, fpdf2, reportlab, LibreOffice)."""
import io, os, subprocess, sys, tempfile, json

import pikepdf
from pikepdf import Encryption, Permissions

TEXTO = "PinDesk secreto 42"
TITULO = "Prueba con clave"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
manifiesto = {}


def poner(nombre, datos, clave, propietario="duenyo", solo=False, texto=True, nota=""):
    with open(os.path.join(OUT, nombre), "wb") as f:
        f.write(datos)
    manifiesto[nombre] = {"clave": clave, "propietario": propietario, "soloPropietario": solo, "texto": texto, "nota": nota}


def base_reportlab(paginas=1) -> bytes:
    from reportlab.pdfgen import canvas
    b = io.BytesIO()
    c = canvas.Canvas(b, pagesize=(300, 200), pageCompression=1)
    c.setTitle(TITULO)
    for i in range(paginas):
        c.setFont("Helvetica", 18)
        c.drawString(20, 100, TEXTO)
        c.drawString(20, 60, "hoja %d" % (i + 1))
        c.showPage()
    c.save()
    # Con XMP, para probar /EncryptMetadata false.
    pdf = pikepdf.open(io.BytesIO(b.getvalue()))
    with pdf.open_metadata(set_pikepdf_as_editor=False) as m:
        m["dc:title"] = TITULO
    o = io.BytesIO(); pdf.save(o); return o.getvalue()


def base_lo() -> bytes:
    d = tempfile.mkdtemp()
    with open(os.path.join(d, "doc.txt"), "w") as f:
        f.write(TEXTO + "\n\nSegunda línea con acentos: año, pingüino.\n")
    subprocess.run(["soffice", "--headless", "--convert-to", "pdf", "--outdir", d, os.path.join(d, "doc.txt")], check=True, capture_output=True)
    pdf = pikepdf.open(os.path.join(d, "doc.pdf"))
    pdf.docinfo["/Title"] = TITULO
    o = io.BytesIO(); pdf.save(o, object_stream_mode=pikepdf.ObjectStreamMode.disable); return o.getvalue()


def qpdf(base, nombre, clave, R, aes=True, metadata=True, propietario="duenyo", objstm=False, lineal=False, solo=False, nota="", texto=True):
    pdf = pikepdf.open(io.BytesIO(base))
    o = io.BytesIO()
    pdf.save(o, encryption=Encryption(owner=propietario, user=clave, R=R, aes=aes, metadata=metadata and aes) if R >= 4 else Encryption(owner=propietario, user=clave, R=R, aes=False, metadata=False),
             object_stream_mode=pikepdf.ObjectStreamMode.generate if objstm else pikepdf.ObjectStreamMode.disable,
             linearize=lineal, fix_metadata_version=False)
    poner(nombre, o.getvalue(), clave, propietario, solo, texto, nota or f"qpdf R{R} aes={aes} meta={metadata} objstm={objstm} lineal={lineal}")


def incremental(datos: bytes, flujo: bool) -> bytes:
    """Una actualización incremental sin cadenas nuevas: la primera página con /Rotate 90 (ningún dato nuevo que cifrar)."""
    r = pikepdf.open(io.BytesIO(datos), password="duenyo")
    p = r.pages[0].obj
    num, gen = p.objgen
    def u(v):
        return "%d %d R" % v.objgen if v.is_indirect else v.unparse().decode("latin-1")
    entradas = [str(k) + " " + u(v) for k, v in p.items() if k != "/Rotate"]
    texto = "<< " + " ".join(entradas) + " /Rotate 90 >>"
    assert "(" not in texto, texto
    trailer = r.trailer
    enc = trailer["/Encrypt"].objgen
    ident = trailer["/ID"]
    root = trailer["/Root"].objgen
    size = int(trailer["/Size"])
    r.close()
    # El último startxref
    i = datos.rfind(b"startxref")
    prev = int(datos[i + 9:].split()[0])
    out = bytearray(datos)
    if not out.endswith(b"\n"):
        out += b"\n"
    sitio = len(out)
    out += b"%d %d obj\n%s\nendobj\n" % (num, gen, texto.encode("latin-1"))
    ids = b"[<" + bytes(ident[0]).hex().encode() + b"> <" + bytes(ident[1]).hex().encode() + b">]"
    if not flujo:
        x = len(out)
        out += b"xref\n0 1\n0000000000 65535 f \n%d 1\n%010d %05d n \n" % (num, sitio, gen)
        out += b"trailer\n<< /Size %d /Root %d %d R /Encrypt %d %d R /ID %s /Prev %d >>\nstartxref\n%d\n%%%%EOF\n" % (size, root[0], root[1], enc[0], enc[1], ids, prev, x)
    else:
        import zlib, struct
        nx = size
        x = len(out)
        filas = struct.pack(">BIH", 1, sitio, gen) + struct.pack(">BIH", 1, x, 0)
        z = zlib.compress(filas)
        out += b"%d 0 obj\n<< /Type /XRef /Size %d /W [1 4 2] /Index [%d 1 %d 1] /Root %d %d R /Encrypt %d %d R /ID %s /Prev %d /Filter /FlateDecode /Length %d >>\nstream\n" % (
            nx, nx + 1, num, nx, root[0], root[1], enc[0], enc[1], ids, prev, len(z))
        out += z + b"\nendstream\nendobj\nstartxref\n%d\n%%%%EOF\n" % x
    return bytes(out)


rl = base_reportlab()
rl3 = base_reportlab(3)
lo = base_lo()
open(os.path.join(OUT, "_base-reportlab.pdf"), "wb").write(rl)
open(os.path.join(OUT, "_base-lo.pdf"), "wb").write(lo)

# ---- qpdf (pikepdf)
qpdf(rl, "qpdf-rc4-40.pdf", "clave", 2, aes=False)
qpdf(rl, "qpdf-rc4-128.pdf", "clave", 3, aes=False)
qpdf(rl, "qpdf-rc4-128-r4-sin-metadatos.pdf", "clave", 4, aes=False, metadata=False)
qpdf(rl, "qpdf-aes-128.pdf", "clave", 4)
qpdf(rl, "qpdf-aes-128-sin-metadatos.pdf", "clave", 4, metadata=False)
qpdf(rl, "qpdf-aes-256-r6.pdf", "clave", 6)
qpdf(rl, "qpdf-aes-256-r6-sin-metadatos.pdf", "clave", 6, metadata=False)
qpdf(rl3, "qpdf-aes-256-r6-objstm.pdf", "clave", 6, objstm=True)
qpdf(rl3, "qpdf-rc4-128-objstm.pdf", "clave", 4, aes=False, objstm=True)
qpdf(rl3, "qpdf-aes-128-objstm.pdf", "clave", 4, objstm=True)
qpdf(rl3, "qpdf-aes-256-r6-lineal.pdf", "clave", 6, lineal=True)
qpdf(rl3, "qpdf-aes-128-lineal-objstm.pdf", "clave", 4, lineal=True, objstm=True)
qpdf(rl3, "qpdf-rc4-40-lineal.pdf", "clave", 2, aes=False, lineal=True)
qpdf(lo, "qpdf-lo-aes-256-r6.pdf", "clave", 6, texto=False)
qpdf(lo, "qpdf-lo-rc4-128.pdf", "clave", 3, aes=False, texto=False)
# Contraseña de usuario vacía (solo permisos): abre sin preguntar.
for R, aes, n in [(2, False, "rc4-40"), (3, False, "rc4-128"), (4, True, "aes-128"), (6, True, "aes-256-r6")]:
    qpdf(rl, f"qpdf-{n}-solo-propietario.pdf", "", R, aes=aes, solo=True)
# Unicode. R2-R4: PDFDocEncoding (qpdf convierte; € es 0xA0 en PDFDoc, no en Latin-1).
qpdf(rl, "qpdf-rc4-128-unicode.pdf", "contraseña€", 3, aes=False)
qpdf(rl, "qpdf-aes-128-unicode.pdf", "contraseña€", 4)
qpdf(rl, "qpdf-aes-256-r6-unicode.pdf", "contraseña€ñ😀", 6)
# R6 con lo que SASLprep cambia: Acrobat cifra con la forma preparada; se escribe la cruda.
# «Ⅻ» → «XII» (NFKC), U+00A0 → espacio, U+00AD desaparece.
qpdf(rl, "qpdf-aes-256-r6-saslprep.pdf", "XIIpa ss", 6, nota="cifrado con saslprep('Ⅻpa\\u00a0s\\u00ads'); se abre escribiendo la cruda")
manifiesto["qpdf-aes-256-r6-saslprep.pdf"]["clave"] = "Ⅻpa s­s"
# R6 cifrado SIN normalizar (lo que hace qpdf o pypdf con una contraseña descompuesta): «cafe» + acento combinado.
qpdf(rl, "qpdf-aes-256-r6-sin-normalizar.pdf", "café", 6, nota="cifrado con la forma descompuesta, sin NFKC")
# Revisiones incrementales encima de un cifrado.
base = open(os.path.join(OUT, "qpdf-aes-128.pdf"), "rb").read()
poner("qpdf-aes-128-incremental.pdf", incremental(base, flujo=False), "clave", nota="qpdf AES-128 + actualización incremental (tabla clásica)")
pdf = pikepdf.open(io.BytesIO(rl)); o = io.BytesIO()
pdf.save(o, encryption=Encryption(owner="duenyo", user="clave", R=6), object_stream_mode=pikepdf.ObjectStreamMode.generate)
poner("qpdf-aes-256-r6-objstm-incremental.pdf", incremental(o.getvalue(), flujo=True), "clave", nota="qpdf R6 objstm + actualización incremental con índice comprimido")

# ---- pypdf
from pypdf import PdfReader, PdfWriter
for alg, n in [("RC4-40", "rc4-40"), ("RC4-128", "rc4-128"), ("AES-128", "aes-128"), ("AES-256-R5", "aes-256-r5"), ("AES-256", "aes-256-r6")]:
    w = PdfWriter(clone_from=PdfReader(io.BytesIO(rl)))
    w.encrypt(user_password="clave", owner_password="duenyo", algorithm=alg)
    b = io.BytesIO(); w.write(b)
    poner(f"pypdf-{n}.pdf", b.getvalue(), "clave", nota=f"pypdf {alg}")

# ---- fpdf2
from fpdf import FPDF
from fpdf.enums import EncryptionMethod
for met, n in [(EncryptionMethod.RC4, "rc4-128"), (EncryptionMethod.AES_128, "aes-128"), (EncryptionMethod.AES_256, "aes-256-r6")]:
    for meta in (False, True):
        f = FPDF(unit="pt", format=(300, 200))
        f.set_title(TITULO)
        f.add_page(); f.set_font("Helvetica", size=18); f.text(20, 100, TEXTO)
        f.set_encryption(owner_password="duenyo", user_password="clave", encryption_method=met, encrypt_metadata=meta)
        poner(f"fpdf2-{n}{'' if meta else '-sin-metadatos'}.pdf", bytes(f.output()), "clave", nota=f"fpdf2 {met.name} encrypt_metadata={meta}")

# ---- reportlab
from reportlab.pdfgen import canvas
from reportlab.lib import pdfencrypt
for fuerza in (40, 128):
    b = io.BytesIO()
    enc = pdfencrypt.StandardEncryption("clave", ownerPassword="duenyo", strength=fuerza)
    c = canvas.Canvas(b, pagesize=(300, 200), encrypt=enc)
    c.setTitle(TITULO); c.setFont("Helvetica", 18); c.drawString(20, 100, TEXTO); c.showPage(); c.save()
    poner(f"reportlab-rc4-{fuerza}.pdf", b.getvalue(), "clave", nota=f"reportlab RC4 {fuerza}")

# ---- LibreOffice (su propio cifrado al exportar)
d = tempfile.mkdtemp()
with open(os.path.join(d, "doc.txt"), "w") as f:
    f.write(TEXTO + "\n")
filtro = 'pdf:writer_pdf_Export:{"EncryptFile":{"type":"boolean","value":"true"},"DocumentOpenPassword":{"type":"string","value":"clave"},"PermissionPassword":{"type":"string","value":"duenyo"},"RestrictPermissions":{"type":"boolean","value":"true"}}'
subprocess.run(["soffice", "--headless", "--convert-to", filtro, "--outdir", d, os.path.join(d, "doc.txt")], check=True, capture_output=True)
poner("libreoffice.pdf", open(os.path.join(d, "doc.pdf"), "rb").read(), "clave", texto=False, nota="LibreOffice 24.2 exportar con contraseña")
filtro = 'pdf:writer_pdf_Export:{"EncryptFile":{"type":"boolean","value":"true"},"DocumentOpenPassword":{"type":"string","value":"contraseña€"},"PermissionPassword":{"type":"string","value":"duenyo"}}'
subprocess.run(["soffice", "--headless", "--convert-to", filtro, "--outdir", d, os.path.join(d, "doc.txt")], check=True, capture_output=True)
poner("libreoffice-unicode.pdf", open(os.path.join(d, "doc.pdf"), "rb").read(), "contraseña€", texto=False, nota="LibreOffice 24.2, contraseña con ñ y €")

json.dump(manifiesto, open(os.path.join(OUT, "manifiesto.json"), "w"), ensure_ascii=False, indent=1)
for k, v in manifiesto.items():
    print(k, v["nota"])

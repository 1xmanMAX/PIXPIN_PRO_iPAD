#!/usr/bin/env python3
"""
Genera los archivos con contraseña de las pruebas de `ConClave*Test` (12-nov-2026).

Todo sale de un texto conocido («PinDesk secreto 42»), nunca de un archivo de nadie. Se cifran con
implementaciones **ajenas a la de la app** siempre que se puede, para que un mismo error no se
cuele a la vez en el cifrado y en el descifrado:

- PDF: pypdf (RC4 40 y 128, AES-128, AES-256 R5 y R6, y uno con solo contraseña de propietario).
  El de índice comprimido y objetos empaquetados lo cifra este script (pypdf no los escribe).
- Office moderno, Standard (AES-128 + SHA-1): LibreOffice al guardar con contraseña (.docx, .xlsx, .pptx).
- Office moderno, Agile (AES-256 + SHA-512): msoffcrypto-tool, sobre lo mismo descifrado.
- Excel antiguo (.xls, RC4 de Office 97): LibreOffice.

Uso (no hace falta para las pruebas: los archivos ya van en el repositorio):
    python3 -m venv --system-site-packages venv && venv/bin/pip install pypdf cryptography msoffcrypto-tool
    venv/bin/python generar.py <carpeta de salida>
"""
import hashlib, io, os, struct, subprocess, sys, tempfile, time, zipfile

from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

TEXTO = "PinDesk secreto 42"
CLAVE = "clave"
CLAVE_UNICODE = "contraseña€"


# ---------------------------------------------------------------- PDF

def pdf_base() -> bytes:
    contenido = f"BT /F1 18 Tf 20 100 Td ({TEXTO}) Tj ET\n".encode()
    objetos = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        b"<< /Length %d >>\nstream\n" % len(contenido) + contenido + b"endstream",
    ]
    out = io.BytesIO()
    out.write(b"%PDF-1.4\n")
    sitios = []
    for i, o in enumerate(objetos, 1):
        sitios.append(out.tell())
        out.write(b"%d 0 obj\n" % i + o + b"\nendobj\n")
    xref = out.tell()
    out.write(b"xref\n0 %d\n0000000000 65535 f \n" % (len(objetos) + 1))
    for s in sitios:
        out.write(b"%010d 00000 n \n" % s)
    out.write(b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objetos) + 1, xref))
    return out.getvalue()


def pdf_con_pypdf(algoritmo, usuario, propietario) -> bytes:
    from pypdf import PdfReader, PdfWriter
    w = PdfWriter(clone_from=PdfReader(io.BytesIO(pdf_base())))
    w.add_metadata({"/Title": "Prueba con clave"})
    w.encrypt(user_password=usuario, owner_password=propietario, algorithm=algoritmo)
    b = io.BytesIO()
    w.write(b)
    return b.getvalue()


def rc4(clave: bytes, datos: bytes) -> bytes:
    s = list(range(256)); j = 0
    for i in range(256):
        j = (j + s[i] + clave[i % len(clave)]) & 255; s[i], s[j] = s[j], s[i]
    i = j = 0; out = bytearray()
    for b in datos:
        i = (i + 1) & 255; j = (j + s[i]) & 255; s[i], s[j] = s[j], s[i]
        out.append(b ^ s[(s[i] + s[j]) & 255])
    return bytes(out)


RELLENO = bytes.fromhex("28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A")


def pdf_rc4_objstm(usuario: str) -> bytes:
    """RC4 de 128 bits (R3) con índice comprimido y los diccionarios dentro de un /ObjStm."""
    import zlib
    ident = hashlib.md5(b"pindesk-objstm").digest()
    p = -44  # permisos cualesquiera
    propietario_pw = (b"duenyo" + RELLENO)[:32]
    k = hashlib.md5(propietario_pw).digest()
    for _ in range(50): k = hashlib.md5(k).digest()
    o = rc4(k, (usuario.encode("latin-1") + RELLENO)[:32])
    for i in range(1, 20): o = rc4(bytes(b ^ i for b in k), o)
    clave = hashlib.md5((usuario.encode("latin-1") + RELLENO)[:32] + o + struct.pack("<i", p) + ident).digest()
    for _ in range(50): clave = hashlib.md5(clave).digest()
    u = rc4(clave, hashlib.md5(RELLENO + ident).digest())
    for i in range(1, 20): u = rc4(bytes(b ^ i for b in clave), u)
    u = u + bytes(16)

    def k_obj(n, g=0):
        return hashlib.md5(clave + struct.pack("<i", n)[:3] + struct.pack("<i", g)[:2]).digest()[:16]

    contenido = zlib.compress(f"BT /F1 18 Tf 20 100 Td ({TEXTO}) Tj ET\n".encode())
    empaquetados = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        4: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        # La cadena de dentro de un paquete NO se cifra: el paquete entero ya lo está.
        7: b"<< /Title (Prueba con clave) >>",
    }
    cuerpo = b""; cabeza = b""
    for n, d in empaquetados.items():
        cabeza += b"%d %d " % (n, len(cuerpo)); cuerpo += d + b"\n"
    paquete = zlib.compress(cabeza + cuerpo)
    out = io.BytesIO(); out.write(b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n"); sitios = {}

    sitios[5] = out.tell()
    cifrado = rc4(k_obj(5), contenido)
    out.write(b"5 0 obj\n<< /Length %d /Filter /FlateDecode >>\nstream\n" % len(cifrado) + cifrado + b"\nendstream\nendobj\n")
    sitios[6] = out.tell()
    cifrado = rc4(k_obj(6), paquete)
    out.write(b"6 0 obj\n<< /Type /ObjStm /N %d /First %d /Length %d /Filter /FlateDecode >>\nstream\n"
              % (len(empaquetados), len(cabeza), len(cifrado)) + cifrado + b"\nendstream\nendobj\n")
    sitios[8] = out.tell()
    out.write(b"8 0 obj\n<< /Filter /Standard /V 2 /R 3 /Length 128 /P %d /O <%s> /U <%s> >>\nendobj\n" % (p, o.hex().encode(), u.hex().encode()))
    sitios[9] = out.tell()
    filas = b""
    for n in range(10):
        if n in sitios: filas += struct.pack(">BIH", 1, sitios[n], 0)
        elif n in empaquetados: filas += struct.pack(">BIH", 2, 6, list(empaquetados).index(n))
        else: filas += struct.pack(">BIH", 0, 0, 0)
    filas = zlib.compress(filas)
    out.write(b"9 0 obj\n<< /Type /XRef /Size 10 /W [1 4 2] /Root 1 0 R /Info 7 0 R /Encrypt 8 0 R /ID [<%s> <%s>] /Filter /FlateDecode /Length %d >>\nstream\n"
              % (ident.hex().encode(), ident.hex().encode(), len(filas)) + filas + b"\nendstream\nendobj\n")
    out.write(b"startxref\n%d\n%%%%EOF\n" % sitios[9])
    return out.getvalue()


# ---------------------------------------------------------------- LibreOffice

def con_libreoffice(salida: str):
    import uno
    from com.sun.star.beans import PropertyValue
    perfil = tempfile.mkdtemp(prefix="lo-perfil-")
    proc = subprocess.Popen(["soffice", "--headless", "--invisible", "--norestore", f"-env:UserInstallation=file://{perfil}",
                             "--accept=pipe,name=pindeskclave;urp;"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        local = uno.getComponentContext()
        resolver = local.ServiceManager.createInstanceWithContext("com.sun.star.bridge.UnoUrlResolver", local)
        for _ in range(60):
            try:
                ctx = resolver.resolve("uno:pipe,name=pindeskclave;urp;StarOffice.ComponentContext"); break
            except Exception:
                time.sleep(0.5)
        escritorio = ctx.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop", ctx)

        def prop(n, v):
            p = PropertyValue(); p.Name = n; p.Value = v; return p

        def guardar(doc, nombre, filtro):
            ruta = os.path.abspath(os.path.join(salida, nombre))
            doc.storeToURL(uno.systemPathToFileUrl(ruta), (prop("FilterName", filtro), prop("Password", CLAVE)))

        oculto = (prop("Hidden", True),)
        w = escritorio.loadComponentFromURL("private:factory/swriter", "_blank", 0, oculto)
        w.Text.setString(TEXTO)
        guardar(w, "word-standard.docx", "MS Word 2007 XML")
        w.close(True)
        c = escritorio.loadComponentFromURL("private:factory/scalc", "_blank", 0, oculto)
        c.Sheets.getByIndex(0).getCellByPosition(0, 0).setString(TEXTO)
        guardar(c, "excel-standard.xlsx", "Calc MS Excel 2007 XML")
        guardar(c, "excel-antiguo.xls", "MS Excel 97")
        c.close(True)
        i = escritorio.loadComponentFromURL("private:factory/simpress", "_blank", 0, oculto)
        pagina = i.DrawPages.getByIndex(0)
        caja = i.createInstance("com.sun.star.drawing.TextShape")
        pagina.add(caja); caja.setString(TEXTO)
        guardar(i, "powerpoint-standard.pptx", "Impress MS PowerPoint 2007 XML")
        i.close(True)
        try: escritorio.terminate()
        except Exception: pass
    finally:
        time.sleep(1); proc.kill()
        subprocess.run(["rm", "-rf", perfil])


def main():
    salida = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(salida, exist_ok=True)

    def escribir(nombre, datos):
        with open(os.path.join(salida, nombre), "wb") as f: f.write(datos)

    escribir("pdf-plano.pdf", pdf_base())
    escribir("pdf-rc4-40.pdf", pdf_con_pypdf("RC4-40", CLAVE, "duenyo"))
    escribir("pdf-rc4-128.pdf", pdf_con_pypdf("RC4-128", CLAVE, "duenyo"))
    escribir("pdf-aes-128.pdf", pdf_con_pypdf("AES-128", CLAVE, "duenyo"))
    escribir("pdf-aes-256-r5.pdf", pdf_con_pypdf("AES-256-R5", CLAVE, "duenyo"))
    escribir("pdf-aes-256-r6.pdf", pdf_con_pypdf("AES-256", CLAVE_UNICODE, "duenyo"))
    escribir("pdf-solo-propietario.pdf", pdf_con_pypdf("AES-128", "", "duenyo"))
    escribir("pdf-rc4-objstm.pdf", pdf_rc4_objstm(CLAVE))
    con_libreoffice(salida)
    import msoffcrypto
    for tipo in ("word.docx", "excel.xlsx", "powerpoint.pptx"):
        base, ext = tipo.split(".")
        with open(os.path.join(salida, f"{base}-standard.{ext}"), "rb") as f:
            o = msoffcrypto.OfficeFile(f); o.load_key(password=CLAVE); plano = io.BytesIO(); o.decrypt(plano)
        cifrado = io.BytesIO()
        msoffcrypto.format.ooxml.OOXMLFile(io.BytesIO(plano.getvalue())).encrypt(CLAVE, cifrado)
        escribir(f"{base}-agile.{ext}", cifrado.getvalue())


if __name__ == "__main__":
    main()

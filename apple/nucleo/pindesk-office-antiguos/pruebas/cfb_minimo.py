#!/usr/bin/env python3
"""Lee y escribe archivos compuestos (CFB/OLE2) mínimos para los fixtures de las pruebas (13-dic-2026).

Solo flujos de primer nivel. Sirve para adelgazar un .ppt de LibreOffice (quitarle la miniatura de 600 KB de
SummaryInformation) y para fabricar variantes (un .ppt marcado como cifrado). Escrito a partir de [MS-CFB].

Uso: python3 -I cfb_minimo.py adelgazar <entrada> <salida> <flujo>...   (se quedan solo esos flujos)
     python3 -I cfb_minimo.py cifrar-ppt <entrada> <salida>              (Current User con el token de cifrado)
"""
import struct
import sys

FIN, LIBRE, FATSECT = 0xFFFFFFFE, 0xFFFFFFFF, 0xFFFFFFFD


def leer(datos: bytes) -> dict:
    assert datos[:8] == bytes.fromhex("d0cf11e0a1b11ae1")
    sec = 1 << struct.unpack_from("<H", datos, 0x1E)[0]
    nfat = struct.unpack_from("<I", datos, 0x2C)[0]
    difat = list(struct.unpack_from("<109I", datos, 0x4C))[:nfat]
    sd = struct.unpack_from("<I", datos, 0x44)[0]
    while sd < FATSECT and len(difat) < nfat:
        o = (sd + 1) * sec
        v = struct.unpack_from("<%dI" % (sec // 4), datos, o)
        difat += [x for x in v[:-1] if x < FATSECT]
        sd = v[-1]
    fat = []
    for s in difat:
        fat += struct.unpack_from("<%dI" % (sec // 4), datos, (s + 1) * sec)

    def cadena(s, tam=None):
        r = b""
        while s < FATSECT:
            r += datos[(s + 1) * sec:(s + 2) * sec]
            s = fat[s]
        return r if tam is None else r[:tam]

    d = cadena(struct.unpack_from("<I", datos, 0x30)[0])
    entradas = []
    for o in range(0, len(d), 128):
        n = struct.unpack_from("<H", d, o + 0x40)[0]
        nombre = d[o:o + max(n - 2, 0)].decode("utf-16-le")
        tipo = d[o + 0x42]
        inicio, tam = struct.unpack_from("<II", d, o + 0x74)
        entradas.append((nombre, tipo, inicio, tam))
    raiz = entradas[0]
    mini = cadena(raiz[2], raiz[3])
    mf = cadena(struct.unpack_from("<I", datos, 0x3C)[0])
    minifat = list(struct.unpack_from("<%dI" % (len(mf) // 4), mf, 0))
    flujos = {}
    for nombre, tipo, inicio, tam in entradas[1:]:
        if tipo != 2:
            continue
        if tam < 4096:
            r, s = b"", inicio
            while s < FATSECT:
                r += mini[s * 64:(s + 1) * 64]
                s = minifat[s]
            flujos[nombre] = r[:tam]
        else:
            flujos[nombre] = cadena(inicio, tam)
    return flujos


def escribir(flujos: dict) -> bytes:
    SEC = 512
    sectores, fat = [], []

    def cadena(datos):
        n = (len(datos) + SEC - 1) // SEC
        ini = len(sectores)
        for k in range(n):
            sectores.append(datos[k * SEC:(k + 1) * SEC].ljust(SEC, b"\0"))
            fat.append(ini + k + 1 if k < n - 1 else FIN)
        return ini if n else FIN

    nombres = sorted(flujos, key=lambda n: (len(n), n.upper()))
    mini, minifat, sitio = b"", [], {}
    for n in nombres:
        d = flujos[n]
        if len(d) < 4096:
            k = (len(d) + 63) // 64
            ini = len(mini) // 64
            minifat += [ini + j + 1 if j < k - 1 else FIN for j in range(k)]
            mini += d.ljust(k * 64, b"\0")
            sitio[n] = ini if k else FIN
    for n in nombres:
        if len(flujos[n]) >= 4096:
            sitio[n] = cadena(flujos[n])
    ini_mini = cadena(mini) if mini else FIN
    mf = b"".join(struct.pack("<I", x) for x in minifat)
    mf = mf.ljust(((len(mf) + SEC - 1) // SEC) * SEC, b"\xff")
    ini_minifat = cadena(mf) if minifat else FIN
    n_minifat = len(mf) // SEC if minifat else 0

    def entrada(nombre, tipo, hijo, der, inicio, tam):
        e = nombre.encode("utf-16-le") + b"\0\0"
        e = e.ljust(64, b"\0")
        e += struct.pack("<HBB", len(nombre) * 2 + 2 if nombre else 0, tipo, 1)
        e += struct.pack("<III", LIBRE, der, hijo)
        e += b"\0" * 16 + b"\0" * 4 + b"\0" * 16
        e += struct.pack("<II", inicio, tam) + b"\0" * 4
        return e

    d = entrada("Root Entry", 5, 1 if nombres else LIBRE, LIBRE, ini_mini, len(mini))
    for k, n in enumerate(nombres):
        d += entrada(n, 2, LIBRE, k + 2 if k + 1 < len(nombres) else LIBRE, sitio[n], len(flujos[n]))
    while len(d) % SEC:
        d += entrada("", 0, LIBRE, LIBRE, 0, 0)
    ini_dir = cadena(d)
    nfat = 1
    while (len(sectores) + nfat) > nfat * (SEC // 4):
        nfat += 1
    assert nfat <= 109
    ini_fat = len(sectores)
    fat += [FATSECT] * nfat
    fat += [LIBRE] * (nfat * (SEC // 4) - len(fat))
    for k in range(nfat):
        sectores.append(b"".join(struct.pack("<I", x) for x in fat[k * 128:(k + 1) * 128]))
    h = bytes.fromhex("d0cf11e0a1b11ae1") + b"\0" * 16
    h += struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6) + b"\0" * 6
    h += struct.pack("<IIIIIIIII", 0, nfat, ini_dir, 0, 4096, ini_minifat, n_minifat, FIN, 0)
    h += b"".join(struct.pack("<I", ini_fat + k) for k in range(nfat))
    h += b"\xff" * (4 * (109 - nfat))
    return h + b"".join(sectores)


if __name__ == "__main__":
    orden, entrada_, salida = sys.argv[1], sys.argv[2], sys.argv[3]
    f = leer(open(entrada_, "rb").read())
    if orden == "adelgazar":
        f = {n: f[n] for n in sys.argv[4:] if n in f}
    elif orden == "cifrar-ppt":
        cu = bytearray(f["Current User"])
        # CurrentUserAtom: cabecera de registro (8), size (4), headerToken (4): 0xF3D1C4DF = cifrado.
        struct.pack_into("<I", cu, 12, 0xF3D1C4DF)
        f["Current User"] = bytes(cu)
    open(salida, "wb").write(escribir(f))

#!/usr/bin/env python3
"""**Los avisos de las librerias de otros** (`xcode/App/Licencias.txt`), los
que ensena la app en Ajustes › General › Privacidad y datos: MIT, BSD, Apache
y las letras (OFL) piden que su aviso vaya con la app.

Sale de lo que de verdad va en la app (`cargo tree` de `pixpin-nucleo` para
iOS, sin lo de compilar ni probar) y del fichero de licencia de cada una.

    python3 herramientas/licencias.py          # lo rehace
    python3 herramientas/licencias.py --mirar  # falla si no esta al dia
"""
import glob, json, os, re, subprocess, sys

AQUI = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SALIDA = os.path.join(AQUI, "xcode/App/Licencias.txt")


def ordenar(*args):
    return subprocess.run(["cargo", *args], cwd=AQUI, check=True, capture_output=True, text=True).stdout


def leer(ruta):
    with open(ruta, encoding="utf-8", errors="replace") as f:
        return f.read().replace("\r\n", "\n").strip()


dentro = set()
for l in ordenar("tree", "-p", "pixpin-nucleo", "--target", "aarch64-apple-ios", "-e", "normal",
                 "--prefix", "none", "-f", "{p}").splitlines():
    m = re.match(r"(\S+) v(\S+)", l)
    if m:
        dentro.add((m[1], m[2]))

textos = {}   # texto -> [quien]
sin = []
for p in json.loads(ordenar("metadata", "--format-version", "1"))["packages"]:
    if (p["name"], p["version"]) not in dentro or not p["source"]:
        continue
    carpeta = os.path.dirname(p["manifest_path"])
    quien = f"{p['name']} {p['version']} ({p['license'] or 'ver abajo'})"
    if p.get("repository"):
        quien += f" — {p['repository']}"
    ficheros = sorted(f for f in glob.glob(os.path.join(carpeta, "*"))
                      if re.match(r"(licen[cs]e|copying|notice|copyright|unlicense)", os.path.basename(f), re.I)
                      and os.path.isfile(f)
                      # Con licencia a elegir, se elige la que no es GPL.
                      and not (" OR " in (p["license"] or "") and leer(f).lstrip().startswith("GNU")))
    if not ficheros:
        sin.append((quien, ", ".join(p["authors"])))
    for f in ficheros:
        textos.setdefault(leer(f), []).append(quien)

propios = [
    ("Letras de la interfaz y del lienzo", "xcode/App/Fuentes/LICENCIAS-letras.txt"),
    ("Letras de los planos: Liberation, y PinDesk Narrow (Liberation Sans al 82 % de ancho)", "xcode/App/FuentesPlanos/LICENCIA-Liberation.txt"),
    ("Letras de los planos: Carlito", "xcode/App/FuentesPlanos/LICENCIA-Carlito.txt"),
    ("Letras de los planos: Caladea", "xcode/App/FuentesPlanos/LICENCIA-Caladea.txt"),
    ("Letras de las paginas exportadas", "nucleo/pixpin-nucleo/letras/LICENCIAS.txt"),
    ("Letras del lector de PDF", "librerias/lector-pdf/src/dibujo/fuentes/LICENCIAS.txt"),
    ("Lector de Revit: partes de rvt-rs", "librerias/lector-rvt/NOTICE"),
    ("TinyASR, el segundo motor de voz (Apache-2.0) — https://github.com/dkaraush/tinyasr", "librerias/voz-tinyasr/tinyasr/LICENSE"),
    ("Pokka Mini, la voz (Apache-2.0) — https://github.com/bgub/pokka", "librerias/voz-pokka/pokka-core/LICENSE"),
    ("Las voces de Pokka Mini", "librerias/voz-pokka/voces/CREDITOS.md"),
]

raya = "=" * 60
o = ["Software de otros en PinDesk", "",
     "PinDesk usa estas librerias y letras de codigo abierto. Gracias a quienes las hacen.",
     "Las de licencia MPL-2.0 (uniffi) van sin cambios; su codigo esta en la direccion que se indica.", ""]
for titulo, ruta in propios:
    o += [raya, titulo, raya, "", leer(os.path.join(AQUI, ruta)), ""]
for texto, quienes in sorted(textos.items(), key=lambda x: sorted(set(x[1]))[0].lower()):
    o += [raya, *sorted(set(quienes)), raya, "", texto, ""]
if sin:
    o += [raya, "Sin fichero propio de licencia (vale la que declaran)", raya, ""]
    o += [f"{q}" + (f"\n    {a}" if a else "") for q, a in sorted(sin)]
nuevo = "\n".join(o) + "\n"

if "--mirar" in sys.argv:
    if not os.path.exists(SALIDA) or open(SALIDA, encoding="utf-8").read() != nuevo:
        sys.exit("Licencias.txt no esta al dia: python3 herramientas/licencias.py")
else:
    with open(SALIDA, "w", encoding="utf-8") as f:
        f.write(nuevo)
    print(f"{len(dentro)} paquetes, {len(textos)} textos, {len(sin)} sin fichero, {len(nuevo) // 1024} KB")

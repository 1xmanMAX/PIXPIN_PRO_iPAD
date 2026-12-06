#!/usr/bin/env python3
# Compara el dibujo propio (examples/dibujar.rs) con un oráculo (pdftoppm, solo su salida en píxeles) página a página.
#   python3 -I herramientas/comparar-corpus.py <binario dibujar> <pdf> <carpeta de trabajo> [ppp=72] [--clave x]
# Por página: diferencia media absoluta (0–255, en RGB), % de píxeles que difieren en más de 32 y un PNG con las dos
# y su diferencia lado a lado (para mirarlo).
import sys, os, subprocess
import numpy as np
from PIL import Image

binario, pdf, trabajo = sys.argv[1], sys.argv[2], sys.argv[3]
ppp = sys.argv[4] if len(sys.argv) > 4 and not sys.argv[4].startswith("--") else "72"
clave = None
if "--clave" in sys.argv:
    clave = sys.argv[sys.argv.index("--clave") + 1]
paginas = None
if "--paginas" in sys.argv:
    paginas = sys.argv[sys.argv.index("--paginas") + 1]
os.makedirs(trabajo, exist_ok=True)
base = os.path.join(trabajo, os.path.splitext(os.path.basename(pdf))[0])

op = ["pdftoppm", "-cropbox", "-r", ppp]
if clave is not None:
    op += ["-opw", clave]
if paginas:
    a, b = paginas.split("-")
    op += ["-f", a, "-l", b]
subprocess.run(op + [pdf, base + "-o"], check=True)
mio = [binario, pdf, base + "-m", ppp, paginas or "todas"] + (["--clave", clave] if clave is not None else [])
subprocess.run(mio, check=True, stderr=subprocess.DEVNULL)

def lista(prefijo):
    d = os.path.dirname(prefijo); p = os.path.basename(prefijo)
    return sorted(f for f in os.listdir(d) if f.startswith(p) and f.endswith(".ppm"))

o = lista(base + "-o-"); m = lista(base + "-m-")
total = []
for a, b in zip(o, m):
    A = np.asarray(Image.open(os.path.join(trabajo, a)).convert("RGB")).astype(np.int16)
    B = np.asarray(Image.open(os.path.join(trabajo, b)).convert("RGB")).astype(np.int16)
    h, w = min(A.shape[0], B.shape[0]), min(A.shape[1], B.shape[1])
    tam = "" if A.shape == B.shape else f" (tamaños {A.shape[1]}x{A.shape[0]} y {B.shape[1]}x{B.shape[0]})"
    A, B = A[:h, :w], B[:h, :w]
    d = np.abs(A - B)
    media = d.mean()
    mucho = (d.max(axis=2) > 32).mean() * 100
    total.append(media)
    print(f"{a[len(os.path.basename(base)) + 3:-4]:>4}: media {media:6.2f}  >32: {mucho:5.1f}%{tam}")
    if "--sin-imagenes" in sys.argv:
        continue
    lado = np.concatenate([A, B, np.clip(255 - d * 3, 0, 255)], axis=1).astype(np.uint8)
    Image.fromarray(lado).save(os.path.join(trabajo, b.replace(".ppm", "-cmp.png")))
if total:
    print(f"media del documento: {sum(total) / len(total):.2f}")

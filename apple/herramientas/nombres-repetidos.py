#!/usr/bin/env python3
"""Tipos de primer nivel con el mismo nombre en el modulo (Swift no los
admite, salvo `private`/`fileprivate` en ficheros distintos).
Uso: nombres-repetidos.py [carpeta de fuentes]"""
import collections
import pathlib
import re
import sys

raiz = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parents[1] / "app/Sources/PixPinKit")
patron = re.compile(r"^(?:@\w+(?:\([^)]*\))?\s+)*((?:public|open|internal|private|fileprivate|final|indirect|nonisolated)\s+)*"
                    r"(?:struct|class|enum|protocol|actor|typealias)\s+(\w+)", re.M)
vistos = collections.defaultdict(list)
for f in sorted(raiz.rglob("*.swift")):
    for m in patron.finditer(f.read_text()):
        privado = "private" in m.group(0)
        vistos[m.group(2)].append((str(f.relative_to(raiz)), privado))
malos = {n: s for n, s in vistos.items() if len({f for f, _ in s}) > 1 and not all(p for _, p in s)}
for n, s in malos.items():
    print(n, ":", ", ".join(f + (" (privado)" if p else "") for f, p in s))

# Y los que tapan a uno del nucleo (`PixPinCore`): lo que usaba el de alli
# pasa a ver el de aqui y deja de compilar.
del_nucleo = pathlib.Path(__file__).parents[1] / "PixPinCore/Sources/PixPinCore/pixpin_nucleo.swift"
if len(sys.argv) < 2 and del_nucleo.exists():
    nucleo = {m.group(2) for m in patron.finditer(del_nucleo.read_text()) if m.group(0).lstrip().startswith(("public", "open"))}
    # Estos dos ya estaban y nadie usa el del nucleo.
    for n in sorted((set(vistos) & nucleo) - {"AvatarDelChat", "VistaTareas"}):
        if all(p for _, p in vistos[n]):
            continue
        malos[n] = vistos[n]
        print(n, ": tapa al del nucleo;", ", ".join(f for f, _ in vistos[n]))
sys.exit(bool(malos))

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
sys.exit(bool(malos))

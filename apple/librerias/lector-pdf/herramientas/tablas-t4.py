#!/usr/bin/env python3
"""Saca las tablas 2, 3a y 3b de ITU-T T.4 (07/2003) del texto de la recomendación (pdftotext -layout del PDF
gratuito de la UIT) y las escribe en Rust para src/codecs/ccitt.rs:

    python3 -I herramientas/tablas-t4.py T.4-200307-I.txt >> src/codecs/ccitt.rs
"""
import re,sys
L=open(sys.argv[1]).read().split('\n')
w={};b={}
for ln in L[433:600]:
    m=re.match(r'^\s*(\d+)\s+([01]+)\s+(\d+)\s+([01]+)\s*$',ln)
    if m:
        w[int(m[1])]=m[2]; b[int(m[3])]=m[4]; continue
    m=re.match(r'^\s*(\d+)\s+([01]+)\s*$',ln)
    if m and int(m[1])>=1792:
        w[int(m[1])]=m[2]; b[int(m[1])]=m[2]
assert len(w)==64+27+13, len(w)
def emit(n,d):
    print(f"const {n}: [(u16, u8, u16); {len(d)}] = [")
    for k in sorted(d):
        c=d[k]; print(f"    (0b{c}, {len(c)}, {k}),")
    print("];")
emit("BLANCOS",w); emit("NEGROS",b)

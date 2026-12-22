#!/usr/bin/env python3
"""Un levantamiento inventado (PNEZD) con un punto de cada codigo, para la
foto de los simbolos: `levantamiento-de-muestra.py > levantamiento.csv`."""
n = 0


def punto(norte, este, cota, codigo):
    global n
    n += 1
    print(f"{n},{norte:.3f},{este:.3f},{cota:.3f},{codigo}")


for i in range(6):
    punto(1000 + i * 8, 2000 + i * 1.5, 100 + i * 0.2, "EJ")
for i in range(6):
    punto(1000 + i * 8, 2006 + i * 1.5, 100.1 + i * 0.2, "BC")
for i in range(6):
    punto(1002 + i * 8, 1990 + i * 1.5, 99.8 + i * 0.2, "TN")
for i, codigo in enumerate(["EST", "BM1", "PO", "AR", "GR", "BZ", "CAG", "CDE", "CLZ", "SEN", "PU", "COI", "XYZ"]):
    punto(1000 + (i % 7) * 6.5, 2014 + (i // 7) * 7 + i * 0.6, 100.4, codigo)

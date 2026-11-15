#!/usr/bin/env python3
"""Genera crates/lector-project/src/mpp/tabla.rs a partir del anexo A de la especificacion.

    python3 herramientas/generar-campos.py ../../docs/formato-project/anexo-a-campos.md \
        > crates/lector-project/src/mpp/tabla.rs

Del anexo solo se toman numeros: el ID del campo, su tipo de almacenamiento, el campo que guarda su
unidad y la ubicacion por defecto en cada version. Los rotulos en ingles no pasan al codigo, salvo
para reconocer las familias de campos personalizados (Text1, Number3...), cuyos nombres son los que
Project usa y el modelo de salida pide.
"""
import re
import sys

TIPOS = {
    "fecha-hora": "Fe", "entero32": "E4", "entero16": "E2", "duración": "Du", "unidad-tiempo": "Ut",
    "porcentaje": "Pc", "moneda": "Mo", "unidades": "Un", "trabajo": "Tr", "tasa": "Ta",
    "número": "Nu", "texto": "Tx", "notas": "No", "booleano": "Bo", "restricción": "E2",
    "prioridad": "E2", "tipo-tarea": "E2", "acumulación": "E2", "retraso": "E2", "unidad-tasa": "E2",
    "unidad-trabajo": "E1", "grupo-trabajo": "E2", "guid": "Gu", "binario": "Bi",
}
FAMILIAS = [
    (r"Text(\d+)$", "Texto"), (r"Number(\d+)$", "Numero"), (r"Date(\d+)$", "Fecha"),
    (r"Start(\d+)$", "Comienzo"), (r"Finish(\d+)$", "Fin"), (r"Cost(\d+)$", "Costo"),
    (r"Duration(\d+)$", "Duracion"), (r"Flag(\d+)$", "Marca"), (r"Outline Code(\d+)$", "Codigo"),
    (r"Outline Code(\d+) Index$", "IndiceCodigo"),
]


def ubicacion(celda):
    celda = celda.replace("✓", "").replace("✗", "").strip()
    m = re.match(r"F([01])\+(\d+)$", celda)
    if m:
        return f"F{m.group(1)}({m.group(2)})"
    m = re.match(r"V(\d+)$", celda)
    if m:
        return f"V({m.group(1)})"
    return "X"


def main():
    seccion = None
    tablas = {"Tareas": [], "Recursos": [], "Asignaciones": []}
    alterna = []
    for linea in open(sys.argv[1], encoding="utf-8"):
        if linea.startswith("## "):
            seccion = linea[3:].split()[0]
            sub = None
            continue
        if linea.startswith("### "):
            sub = linea[4:].strip()
            continue
        if not linea.startswith("|"):
            continue
        celdas = [c.strip() for c in linea.strip().strip("|").split("|")]
        if not celdas[0].isdigit():
            continue
        if seccion in tablas and sub is None and len(celdas) == 7:
            ident, nombre, tipo, unidad, m9, m12, m14 = celdas
            fam = "N"
            for patron, f in FAMILIAS:
                m = re.match(patron, nombre)
                if m:
                    fam = f"P({f},{m.group(1)})"
                    break
            tablas[seccion].append(
                f"    C({ident},{TIPOS.get(tipo, 'Ot')},{unidad or 0},[{ubicacion(m9)},{ubicacion(m12)},{ubicacion(m14)}],{fam}),"
            )
        elif seccion == "Asignaciones" and sub and "alternativa" in sub and len(celdas) == 3:
            for patron, f in FAMILIAS:
                m = re.match(patron, celdas[1])
                if m:
                    alterna.append(f"    ({celdas[0]},{f},{m.group(1)}),")
    print("// Generado por herramientas/generar-campos.py desde docs/formato-project/anexo-a-campos.md.")
    print("// No editar a mano: corregir el anexo y volver a generar.")
    print("#![allow(clippy::all)]")
    print("use super::campos::{Alm::*, Campo as C, Familia::*, Pers::{N, P}, Ubic::{F0, F1, V, X}};")
    print("use super::campos::Familia;")
    for nombre, const in (("Tareas", "TAREAS"), ("Recursos", "RECURSOS"), ("Asignaciones", "ASIGNACIONES")):
        print(f"\npub(crate) static {const}: &[C] = &[")
        print("\n".join(tablas[nombre]))
        print("];")
    print("\n/// Numeracion alternativa de los campos personalizados de asignacion (bit 0x4000 del ID).")
    print("pub(crate) static ASIGNACION_ALTERNA: &[(u16, Familia, u8)] = &[")
    print("\n".join(alterna))
    print("];")


main()

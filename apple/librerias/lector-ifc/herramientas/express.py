"""Lector minimo de EXPRESS (ISO 10303-11): entidades, supertipo y atributos explicitos."""
import re


def entidades(ruta):
    t = open(ruta, encoding="utf-8", errors="replace").read()
    t = re.sub(r"\(\*.*?\*\)", "", t, flags=re.S)
    out = {}
    for m in re.finditer(r"\bENTITY\s+(\w+)(.*?)END_ENTITY;", t, flags=re.S):
        nombre, cuerpo = m.group(1), m.group(2)
        sup = re.search(r"SUBTYPE OF\s*\(\s*(\w+)\s*\)", cuerpo)
        abstracta = bool(re.search(r"\bABSTRACT\b", cuerpo.split(";")[0]))
        # Atributos explicitos: hasta DERIVE / INVERSE / WHERE / UNIQUE.
        resto = cuerpo.split(";", 1)[1] if ";" in cuerpo else ""
        corte = re.split(r"\b(DERIVE|INVERSE|WHERE|UNIQUE)\b", resto)[0]
        attrs = []
        for linea in corte.split(";"):
            linea = linea.strip()
            mm = re.match(r"(\w+)\s*:\s*(.*)", linea, flags=re.S)
            if mm:
                attrs.append((mm.group(1), " ".join(mm.group(2).split())))
        out[nombre.upper()] = {
            "nombre": nombre,
            "sup": sup.group(1).upper() if sup else None,
            "attrs": attrs,
            "abstracta": abstracta,
        }
    return out


def todos_los_atributos(ents, nombre):
    cadena = []
    n = nombre.upper()
    while n:
        cadena.append(n)
        n = ents[n]["sup"]
    attrs = []
    for n in reversed(cadena):
        attrs.extend(a for a, _ in ents[n]["attrs"])
    return attrs


def es_sub(ents, nombre, base):
    n = nombre.upper()
    while n:
        if n == base.upper():
            return True
        n = ents[n]["sup"]
    return False

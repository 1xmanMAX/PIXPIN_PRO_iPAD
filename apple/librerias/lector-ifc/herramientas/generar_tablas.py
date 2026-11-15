"""Genera src/esquema/tablas.rs: que entidades son productos, espaciales, tipos...

Uso: python3 generar_tablas.py CARPETA > ../crates/lector-ifc/src/esquema/tablas.rs
CARPETA es reference_schemas/ de github.com/buildingSMART/IFC4.3.x-development.
Solo lee los esquemas EXPRESS publicos de buildingSMART (IFC2X3_TC1, IFC4_ADD2_TC1, IFC4x3).
"""
import sys
from express import entidades, es_sub

R = sys.argv[1]
ESQ = [
    ("IFC2X3", entidades(R + "/IFC2X3_TC1.exp")),
    ("IFC4", entidades(R + "/IFC4_ADD2_TC1.exp")),
    ("IFC4X3", entidades(R + "/IFC4x3_RC4.exp")),
]

# Las entidades de IFC 4.3.2 (ADD2) que no estan todavia en el RC4, con su
# supertipo segun la documentacion publicada de IFC 4.3.2.
NUEVAS_4X3 = {
    "IFCBRIDGEPART": "IFCFACILITYPART",
    "IFCFACILITYPARTCOMMON": "IFCFACILITYPART",
    "IFCMARINEPART": "IFCFACILITYPART",
    "IFCRAILWAYPART": "IFCFACILITYPART",
    "IFCROADPART": "IFCFACILITYPART",
    "IFCTRANSPORTATIONDEVICE": "IFCELEMENT",
    "IFCVEHICLE": "IFCTRANSPORTATIONDEVICE",
    "IFCTRANSPORTATIONDEVICETYPE": "IFCELEMENTTYPE",
    "IFCVEHICLETYPE": "IFCTRANSPORTATIONDEVICETYPE",
}
# Y su nombre tal como lo escribe la documentacion.
NOMBRES_4X3 = {
    "IFCBRIDGEPART": "IfcBridgePart",
    "IFCFACILITYPARTCOMMON": "IfcFacilityPartCommon",
    "IFCMARINEPART": "IfcMarinePart",
    "IFCRAILWAYPART": "IfcRailwayPart",
    "IFCROADPART": "IfcRoadPart",
    "IFCTRANSPORTATIONDEVICE": "IfcTransportationDevice",
    "IFCVEHICLE": "IfcVehicle",
    "IFCTRANSPORTATIONDEVICETYPE": "IfcTransportationDeviceType",
    "IFCVEHICLETYPE": "IfcVehicleType",
}
_e43 = ESQ[2][1]
for _n, _sup in NUEVAS_4X3.items():
    _e43.setdefault(_n, {"nombre": NOMBRES_4X3[_n], "sup": _sup, "attrs": [], "abstracta": False})

BANDERAS = [
    ("PRODUCTO", "IfcProduct"),
    ("ELEMENTO", "IfcElement"),
    ("ESPACIAL", "IfcSpatialElement"),
    ("ESPACIAL", "IfcSpatialStructureElement"),
    ("TIPO", "IfcTypeObject"),
    ("HUECO", "IfcFeatureElementSubtraction"),
    ("RELACION", "IfcRelationship"),
    ("CONTEXTO", "IfcContext"),
    ("CONTEXTO", "IfcProject"),
]

todas = {}
# El nombre de cada entidad como lo escribe su esquema (`IfcWall`): el mas
# nuevo manda si cambia de un esquema a otro.
canonico = {}
for clave, e in ESQ:
    bit = {"IFC2X3": 1, "IFC4": 2, "IFC4X3": 4}[clave]
    for nombre in e:
        f = todas.setdefault(nombre, [set(), 0])
        canonico[nombre] = e[nombre]["nombre"]
        f[1] |= bit
        for b, base in BANDERAS:
            if base.upper() in e and es_sub(e, nombre, base):
                f[0].add(b)

print("// Generado por herramientas/generar_tablas.py a partir de los esquemas EXPRESS")
print("// publicos de buildingSMART (IFC2X3_TC1, IFC4_ADD2_TC1, IFC4X3). No editar a mano.")
print("//")
print("// Cada fila: nombre en mayusculas, banderas (B_*) y en que esquemas existe (E_*).")
print("")
print("use super::{B_CONTEXTO, B_ELEMENTO, B_ESPACIAL, B_HUECO, B_PRODUCTO, B_RELACION, B_TIPO};")
print("use super::{E_IFC2X3, E_IFC4, E_IFC4X3};")
print("")
print("pub(super) static ENTIDADES: &[(&str, u8, u8)] = &[")
for nombre in sorted(todas):
    bands, esq = todas[nombre]
    if not bands:
        continue
    b = " | ".join("B_" + x for x in sorted(bands)) or "0"
    e = " | ".join(n for n, bit in (("E_IFC2X3", 1), ("E_IFC4", 2), ("E_IFC4X3", 4)) if esq & bit)
    print(f'    ("{nombre}", {b}, {e}),')
print("];")
print("")
print("/// El nombre de cada entidad de `ENTIDADES` como lo escribe su esquema, en el")
print("/// mismo orden.")
print("pub(super) static NOMBRES: &[&str] = &[")
for nombre in sorted(todas):
    if todas[nombre][0]:
        print(f'    "{canonico[nombre]}",')
print("];")

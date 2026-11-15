//! Lo que hace falta saber del esquema IFC: que entidades son productos (con
//! colocacion y forma), cuales son espaciales, cuales tipos, y en que version
//! existe cada una. La tabla sale de los esquemas EXPRESS publicos de
//! buildingSMART con `herramientas/generar_tablas.py`.

#[rustfmt::skip]
mod tablas;

pub(crate) const B_PRODUCTO: u8 = 1;
pub(crate) const B_ELEMENTO: u8 = 2;
pub(crate) const B_ESPACIAL: u8 = 4;
pub(crate) const B_TIPO: u8 = 8;
pub(crate) const B_HUECO: u8 = 16;
pub(crate) const B_RELACION: u8 = 32;
pub(crate) const B_CONTEXTO: u8 = 64;

pub(crate) const E_IFC2X3: u8 = 1;
pub(crate) const E_IFC4: u8 = 2;
pub(crate) const E_IFC4X3: u8 = 4;

/// La version del esquema segun `FILE_SCHEMA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Esquema {
    Ifc2x3,
    Ifc4,
    Ifc4x3,
    /// Otro (IFC2X2, IFC4X1…): se lee como el IFC4 mas cercano.
    Otro,
}

impl Esquema {
    pub fn de_cabecera(esquemas: &[String]) -> Esquema {
        let s = esquemas
            .first()
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or_default();
        if s.starts_with("IFC2X3") {
            Esquema::Ifc2x3
        } else if s.starts_with("IFC4X3") {
            Esquema::Ifc4x3
        } else if s == "IFC4" || s.starts_with("IFC4_") || s.starts_with("IFC4 ") {
            Esquema::Ifc4
        } else {
            Esquema::Otro
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Esquema::Ifc2x3 => "IFC2X3",
            Esquema::Ifc4 => "IFC4",
            Esquema::Ifc4x3 => "IFC4X3",
            Esquema::Otro => "otro",
        }
    }
}

/// Las banderas de una entidad (0 si no es de las que importan).
pub(crate) fn banderas(nombre: &str) -> u8 {
    tablas::ENTIDADES
        .binary_search_by(|(n, _, _)| (*n).cmp(nombre))
        .map(|k| tablas::ENTIDADES[k].1)
        .unwrap_or(0)
}

/// En que esquemas existe (0 si en ninguno de los tres: tipo desconocido).
pub fn existe_en(nombre: &str) -> u8 {
    tablas::ENTIDADES
        .binary_search_by(|(n, _, _)| (*n).cmp(nombre))
        .map(|k| tablas::ENTIDADES[k].2)
        .unwrap_or(0)
}

/// El nombre de una entidad como lo escribe su esquema (`IFCWALL` →
/// `IfcWall`), para ensenarlo; `None` si no es de las de la tabla
/// (productos, espaciales, tipos, huecos, relaciones y contextos).
pub fn nombre_canonico(nombre: &str) -> Option<&'static str> {
    tablas::ENTIDADES
        .binary_search_by(|(n, _, _)| (*n).cmp(nombre))
        .ok()
        .and_then(|k| tablas::NOMBRES.get(k).copied())
}

/// El nombre de una entidad para ensenarlo, siempre: el del esquema
/// (`IFCWALLSTANDARDCASE` → `IfcWallStandardCase`) o, si no esta en la
/// tabla, `Ifc` y el resto en minusculas (`IFCRARO` → `IfcRaro`). Lo que no
/// empieza por `IFC` sale tal cual.
pub fn nombre_legible(nombre: &str) -> String {
    let mayus = nombre.to_ascii_uppercase();
    if let Some(n) = nombre_canonico(&mayus) {
        return n.to_string();
    }
    match mayus.strip_prefix("IFC") {
        Some(resto) if !resto.is_empty() => {
            let mut s = String::with_capacity(nombre.len());
            s.push_str("Ifc");
            let mut c = resto.chars();
            if let Some(p) = c.next() {
                s.push(p);
                s.extend(c.map(|x| x.to_ascii_lowercase()));
            }
            s
        }
        _ => nombre.to_string(),
    }
}

/// Un producto: tiene colocacion y representacion (atributos 5 y 6).
pub fn es_producto(nombre: &str) -> bool {
    banderas(nombre) & B_PRODUCTO != 0
}

pub fn es_espacial(nombre: &str) -> bool {
    banderas(nombre) & B_ESPACIAL != 0
}

pub fn es_tipo(nombre: &str) -> bool {
    banderas(nombre) & B_TIPO != 0
}

pub fn es_hueco(nombre: &str) -> bool {
    banderas(nombre) & B_HUECO != 0
}

pub fn es_elemento(nombre: &str) -> bool {
    banderas(nombre) & B_ELEMENTO != 0
}

pub fn es_relacion(nombre: &str) -> bool {
    banderas(nombre) & B_RELACION != 0
}

pub fn es_contexto(nombre: &str) -> bool {
    banderas(nombre) & B_CONTEXTO != 0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tabla_esta_ordenada_y_sabe_lo_basico() {
        assert!(tablas::ENTIDADES.windows(2).all(|w| w[0].0 < w[1].0));
        // Un nombre por entidad, en el mismo orden.
        assert_eq!(tablas::ENTIDADES.len(), tablas::NOMBRES.len());
        assert!(
            tablas::ENTIDADES
                .iter()
                .zip(tablas::NOMBRES)
                .all(|(e, n)| e.0 == n.to_ascii_uppercase())
        );
        assert_eq!(nombre_canonico("IFCWALL"), Some("IfcWall"));
        assert_eq!(
            nombre_canonico("IFCBUILDINGELEMENTPROXY"),
            Some("IfcBuildingElementProxy")
        );
        assert_eq!(nombre_canonico("IFCBRIDGEPART"), Some("IfcBridgePart"));
        assert_eq!(nombre_canonico("IFCCARTESIANPOINT"), None);
        assert!(es_producto("IFCWALL") && es_elemento("IFCWALL"));
        assert!(es_producto("IFCBUILDINGSTOREY") && es_espacial("IFCBUILDINGSTOREY"));
        assert!(es_hueco("IFCOPENINGELEMENT"));
        assert!(es_tipo("IFCWALLTYPE") && !es_producto("IFCWALLTYPE"));
        assert!(es_contexto("IFCPROJECT") && !es_producto("IFCPROJECT"));
        assert!(es_relacion("IFCRELAGGREGATES"));
        // Solo de IFC4.3.
        assert!(es_producto("IFCBEARING") && existe_en("IFCBEARING") == E_IFC4X3);
        assert!(existe_en("IFCWALLSTANDARDCASE") & E_IFC2X3 != 0);
        assert!(!es_producto("IFCCARTESIANPOINT"));
    }

    #[test]
    fn version_de_la_cabecera() {
        let e = |s: &str| Esquema::de_cabecera(&[s.to_string()]);
        assert_eq!(e("IFC2X3"), Esquema::Ifc2x3);
        assert_eq!(e("IFC4"), Esquema::Ifc4);
        assert_eq!(e("IFC4X3_ADD2"), Esquema::Ifc4x3);
        assert_eq!(e("IFC2X2_FINAL"), Esquema::Otro);
    }
}

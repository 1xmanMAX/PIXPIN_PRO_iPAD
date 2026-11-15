//! Las unidades del proyecto: `IfcProject.UnitsInContext` → `IfcUnitAssignment`
//! con `IfcSIUnit` (prefijo + nombre) o `IfcConversionBasedUnit` (un factor
//! sobre una unidad SI, como el pie o el grado).

use crate::modelo::{Modelo, Unidades};
use crate::step::Valor;

fn prefijo(p: Option<&str>) -> f64 {
    match p.unwrap_or("") {
        "EXA" => 1e18,
        "PETA" => 1e15,
        "TERA" => 1e12,
        "GIGA" => 1e9,
        "MEGA" => 1e6,
        "KILO" => 1e3,
        "HECTO" => 1e2,
        "DECA" => 1e1,
        "DECI" => 1e-1,
        "CENTI" => 1e-2,
        "MILLI" => 1e-3,
        "MICRO" => 1e-6,
        "NANO" => 1e-9,
        "PICO" => 1e-12,
        "FEMTO" => 1e-15,
        "ATTO" => 1e-18,
        _ => 1.0,
    }
}

/// `(tipo de unidad, factor al SI)` de una unidad, con profundidad acotada.
fn unidad(m: &Modelo<'_>, id: u32, prof: u32) -> Option<(String, f64)> {
    if prof > 4 {
        return None;
    }
    let (tipo, a) = m.atributos(id)?;
    let clase = a.get(1)?.como_enum()?.to_owned();
    match tipo {
        "IFCSIUNIT" => {
            let p = prefijo(a.get(2).and_then(|v| v.como_enum()));
            let f = match clase.as_str() {
                "AREAUNIT" => p * p,
                "VOLUMEUNIT" => p * p * p,
                _ => p,
            };
            Some((clase, f))
        }
        "IFCCONVERSIONBASEDUNIT" | "IFCCONVERSIONBASEDUNITWITHOFFSET" => {
            let medida = a.get(3)?.como_ref()?;
            let (_, mw) = m.atributos(medida)?;
            let valor = mw.first()?.como_finito()?;
            let base = mw
                .get(1)
                .and_then(Valor::como_ref)
                .and_then(|u| unidad(m, u, prof + 1))
                .map(|(_, f)| f)
                .unwrap_or(1.0);
            let f = valor * base;
            (f.is_finite() && f > 0.0).then_some((clase, f))
        }
        _ => None,
    }
}

pub(crate) fn leer(m: &Modelo<'_>) -> Unidades {
    let mut u = Unidades::default();
    // La asignacion del proyecto; si no hay proyecto, la primera que haya.
    let asignacion = m
        .ids_de_tipo("IFCPROJECT")
        .next()
        .and_then(|p| m.entidad(p)?.atributo(8)?.como_ref())
        .or_else(|| m.ids_de_tipo("IFCUNITASSIGNMENT").next());
    let Some(asignacion) = asignacion else {
        return u;
    };
    let Some((_, a)) = m.atributos(asignacion) else {
        return u;
    };
    for v in a.first().map(|v| v.como_lista()).unwrap_or(&[]) {
        let Some((clase, f)) = v.como_ref().and_then(|id| unidad(m, id, 0)) else {
            continue;
        };
        if !(f.is_finite() && f > 0.0) {
            continue;
        }
        match clase.as_str() {
            "LENGTHUNIT" => u.longitud = f,
            "PLANEANGLEUNIT" => u.angulo = f,
            "AREAUNIT" => u.area = f,
            "VOLUMEUNIT" => u.volumen = f,
            _ => {}
        }
    }
    u
}

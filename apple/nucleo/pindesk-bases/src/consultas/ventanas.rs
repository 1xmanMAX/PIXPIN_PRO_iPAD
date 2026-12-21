//! **Consultas por pagina** (§6.8; `Ventanas.kt`): la consulta solo da ids
//! en el orden final; la vista pide las filas de lo que se ve por ventanas.
//! Nada de esto crea objetos de interfaz.

use super::{GrupoResultado, ResultadoConsulta};
use crate::modelo::{Fila, IdFila};
use crate::repositorio::InstantaneaFilas;

/// Las filas de `ids[desde, desde + cuantas)` (las que ya no existan se
/// saltan).
pub fn filas<'d>(
    datos: &'d InstantaneaFilas,
    ids: &[IdFila],
    desde: usize,
    cuantas: usize,
) -> Vec<&'d Fila> {
    if desde >= ids.len() || cuantas == 0 {
        return Vec::new();
    }
    let hasta = ids.len().min(desde.saturating_add(cuantas));
    ids[desde..hasta]
        .iter()
        .filter_map(|id| datos.fila(id))
        .collect()
}

/// Un elemento de la lista plana de una vista agrupada.
#[derive(Clone, Debug, PartialEq)]
pub enum Elemento<'r> {
    Cabecera {
        ruta: Vec<String>,
        grupo: &'r GrupoResultado,
        nivel: usize,
    },
    Fila {
        id: IdFila,
        ruta: Vec<String>,
    },
}

/// Una lista plana para una vista agrupada (tabla o lista con cabeceras):
/// cada grupo da su cabecera y, si no esta plegado, sus filas (y sus
/// subgrupos). La vista la pinta y pide [`filas`] para lo visible.
pub fn aplanar<'r>(
    r: &'r ResultadoConsulta,
    plegados: &std::collections::BTreeSet<String>,
    subplegados: &std::collections::BTreeSet<String>,
) -> Vec<Elemento<'r>> {
    fn rec<'r>(
        g: &'r GrupoResultado,
        ruta: Vec<String>,
        nivel: usize,
        pl: &std::collections::BTreeSet<String>,
        sub: &std::collections::BTreeSet<String>,
        out: &mut Vec<Elemento<'r>>,
    ) {
        let sin_cabecera = g.clave == GrupoResultado::SIN_GRUPO && nivel == 0;
        if !sin_cabecera {
            out.push(Elemento::Cabecera {
                ruta: ruta.clone(),
                grupo: g,
                nivel,
            });
        }
        let plegado = if nivel == 0 {
            pl.contains(&g.clave)
        } else {
            sub.contains(&g.clave)
        };
        if plegado {
            return;
        }
        if !g.subgrupos.is_empty() {
            for s in &g.subgrupos {
                let mut r2 = ruta.clone();
                r2.push(s.clave.clone());
                rec(s, r2, nivel + 1, pl, sub, out);
            }
        } else {
            for id in &g.filas {
                out.push(Elemento::Fila {
                    id: id.clone(),
                    ruta: ruta.clone(),
                });
            }
        }
    }
    let mut out = Vec::new();
    for g in &r.grupos {
        rec(g, vec![g.clave.clone()], 0, plegados, subplegados, &mut out);
    }
    out
}

//! La geometria de todo el documento: la de cada elemento (su malla propia
//! y sus ejemplares) y la de los tipos que esos ejemplares dibujan, una vez
//! por tipo.

use super::{Detalle, Geometria, Malla, componer};
use crate::Revit;
use crate::error::Resultado;
use crate::esquema::Esquema;
use crate::grafo::documento::{self, Que};
use crate::grafo::{self, Acceso};
use std::collections::BTreeMap;

/// La geometria del documento, por elemento.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct GeometriaModelo {
    /// Cada elemento con geometria (malla o ejemplares), por id. Los tipos
    /// de familia estan aqui con su geometria en coordenadas de familia.
    pub elementos: BTreeMap<u32, Geometria>,
    pub detalle: Detalle,
}

impl GeometriaModelo {
    /// La malla de un elemento en coordenadas del modelo, con la de los
    /// tipos de sus ejemplares ya colocada (y la de los ejemplares anidados).
    pub fn mundo(&self, id: u32) -> Malla {
        let mut m = Malla::default();
        self.agregar(id, None, &mut m, 0);
        m
    }

    fn agregar(&self, id: u32, t: Option<&[f64; 12]>, m: &mut Malla, prof: usize) {
        if prof > 16 {
            return;
        }
        let Some(g) = self.elementos.get(&id) else {
            return;
        };
        m.agregar(&g.malla, t);
        // La geometria incrustada solo si falta la del tipo de un ejemplar.
        if !g.incrustada.vacia()
            && g.ejemplares
                .iter()
                .any(|e| !self.elementos.contains_key(&e.simbolo))
        {
            m.agregar(&g.incrustada, t);
        }
        for e in &g.ejemplares {
            let tt = match t {
                Some(t) => componer(t, &e.transformacion),
                None => e.transformacion,
            };
            // La geometria del tipo esta en coordenadas de familia.
            self.agregar(e.simbolo, Some(&tt), m, prof + 1);
        }
    }

    /// Cuantos triangulos tiene [`GeometriaModelo::mundo`] de un elemento
    /// (con los de los tipos de sus ejemplares), sin armar la malla.
    pub fn triangulos_del_mundo(&self, id: u32) -> usize {
        self.contar(id, 0)
    }

    fn contar(&self, id: u32, prof: usize) -> usize {
        if prof > 16 {
            return 0;
        }
        let Some(g) = self.elementos.get(&id) else {
            return 0;
        };
        let mut n = g.malla.triangulos();
        if !g.incrustada.vacia()
            && g.ejemplares
                .iter()
                .any(|e| !self.elementos.contains_key(&e.simbolo))
        {
            n += g.incrustada.triangulos();
        }
        for e in &g.ejemplares {
            n = n.saturating_add(self.contar(e.simbolo, prof + 1));
        }
        n
    }

    /// Triangulos en total, contando cada tipo una vez.
    pub fn triangulos(&self) -> usize {
        self.elementos.values().map(|g| g.malla.triangulos()).sum()
    }
}

fn leer_una(r: &Revit, ruta: &str, detalle: Detalle) -> Resultado<Vec<(u32, Geometria)>> {
    let e = r.esquema_compartido()?;
    let reglas = grafo::reglas_de(r, &e)?;
    let que = Que {
        cabecera: false,
        cuerpo: false,
        grafico: true,
        familias: false,
    };
    if r.limites().en_corriente {
        let mut out = Vec::new();
        r.documento_en_corriente(ruta, &reglas, &e, que, |t| {
            if let documento::Trozo::Grafico { id, lectura } = t {
                agregar_grafico(&e, id, &lectura, detalle, &mut out);
            }
        })?;
        return Ok(out);
    }
    let d = r.inflar_documento(ruta, &reglas)?;
    let trozos = documento::leer_particion_en_hilos(
        &d.datos,
        &reglas,
        &e,
        que,
        r.limites().max_elementos,
        crate::modelo::hilos_dentro(r),
        Vec::new,
        |out, x| agregar(&e, &x, detalle, out),
    );
    Ok(trozos.into_iter().flatten().collect())
}

/// La geometria del grafico de un elemento leido, si tiene.
pub(crate) fn agregar(
    e: &Esquema,
    x: &documento::ElementoLeido,
    detalle: Detalle,
    out: &mut Vec<(u32, Geometria)>,
) {
    if let Some(l) = x.grafico.as_ref() {
        agregar_grafico(e, x.id, l, detalle, out);
    }
}

/// La geometria de un registro grafico ya leido, si tiene.
pub(crate) fn agregar_grafico(
    e: &Esquema,
    id: u32,
    l: &crate::grafo::objeto::Lectura,
    detalle: Detalle,
    out: &mut Vec<(u32, Geometria)>,
) {
    let a = Acceso::nuevo(l, e);
    let g = super::de_grafico(&a, detalle);
    if !g.malla.vacia() || !g.ejemplares.is_empty() || g.dibujo.is_some() {
        out.push((id, g));
    }
}

/// Lee y tesela la geometria de todo el documento.
pub fn construir(r: &Revit, detalle: Detalle) -> Resultado<GeometriaModelo> {
    let partes = crate::modelo::por_particiones(r, |p| leer_una(r, &p.ruta, detalle))?;
    Ok(juntar(partes, detalle))
}

/// La geometria de todo el documento a partir de la de cada particion.
pub(crate) fn juntar(partes: Vec<Vec<(u32, Geometria)>>, detalle: Detalle) -> GeometriaModelo {
    let mut m = GeometriaModelo {
        detalle,
        ..Default::default()
    };
    // En orden de particion: la ultima copia gana.
    for p in partes {
        for (id, g) in p {
            m.elementos.insert(id, g);
        }
    }
    m
}

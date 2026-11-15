//! **La estructura espacial**: proyecto → sitio → edificio → plantas →
//! espacios, por `IfcRelAggregates`, y lo que contiene cada uno por
//! `IfcRelContainedInSpatialStructure`. Las piezas de algo (los tramos de una
//! escalera) cuelgan de la planta de ese algo.

use std::collections::{HashMap, HashSet};

use crate::esquema;
use crate::modelo::Modelo;

/// Un nodo del arbol espacial.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NodoEspacial {
    pub id: u32,
    pub tipo: String,
    pub global_id: String,
    pub nombre: String,
    pub nombre_largo: Option<String>,
    /// La cota de una planta (`IfcBuildingStorey.Elevation`), en metros.
    pub cota: Option<f64>,
    pub hijos: Vec<NodoEspacial>,
    /// Los elementos que contiene directamente.
    pub elementos: Vec<u32>,
}

/// Una planta (`IfcBuildingStorey`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Planta {
    pub id: u32,
    pub global_id: String,
    pub nombre: String,
    /// En metros (0 si no la trae).
    pub cota: f64,
}

/// El arbol, las plantas (de abajo arriba) y en cual esta cada elemento.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Estructura {
    /// Normalmente uno: el `IfcProject`. Si el archivo no lo trae, las
    /// estructuras espaciales que no cuelgan de nada.
    pub raices: Vec<NodoEspacial>,
    pub plantas: Vec<Planta>,
    /// Elemento → planta (id del `IfcBuildingStorey`).
    #[cfg_attr(feature = "serde", serde(skip))]
    pub planta_de: HashMap<u32, u32>,
}

const PROFUNDIDAD: usize = 64;

impl Modelo<'_> {
    pub fn estructura(&self) -> Estructura {
        let rel = self.relaciones();
        let mut vistos = HashSet::new();
        let mut raices: Vec<u32> = self.ids_de_tipo("IFCPROJECT").collect();
        if raices.is_empty() {
            raices = self
                .ids_donde(esquema::es_espacial)
                .into_iter()
                .filter(|id| !rel.padre.contains_key(id))
                .collect();
        }
        let raices: Vec<NodoEspacial> = raices
            .into_iter()
            .filter_map(|id| self.nodo(id, 0, &mut vistos))
            .collect();
        let escala = self.unidades().longitud;
        let mut plantas: Vec<Planta> = self
            .ids_de_tipo("IFCBUILDINGSTOREY")
            .map(|id| Planta {
                id,
                global_id: self.global_id(id).unwrap_or_default(),
                nombre: self
                    .nombre(id)
                    .filter(|n| !n.is_empty())
                    .or_else(|| self.texto(id, 7))
                    .unwrap_or_default(),
                cota: self
                    .entidad(id)
                    .and_then(|e| e.atributo(9))
                    .and_then(|v| v.como_finito())
                    .map(|c| c * escala)
                    .unwrap_or(0.0),
            })
            .collect();
        plantas.sort_by(|a, b| a.cota.total_cmp(&b.cota).then(a.id.cmp(&b.id)));
        let es_planta: HashSet<u32> = plantas.iter().map(|p| p.id).collect();
        let mut planta_de = HashMap::new();
        let candidatos = rel.contenido_en.keys().chain(rel.padre.keys());
        for &e in candidatos {
            if let Some(p) = self.subir_a_planta(e, &es_planta) {
                planta_de.insert(e, p);
            }
        }
        Estructura {
            raices,
            plantas,
            planta_de,
        }
    }

    /// La planta de un elemento: la de su contenedor, o la de aquello de lo
    /// que es pieza.
    fn subir_a_planta(&self, e: u32, es_planta: &HashSet<u32>) -> Option<u32> {
        let rel = self.relaciones();
        let mut x = e;
        for _ in 0..PROFUNDIDAD {
            if es_planta.contains(&x) && x != e {
                return Some(x);
            }
            x = match rel.contenido_en.get(&x) {
                Some(&s) => s,
                None => *rel.padre.get(&x)?,
            };
        }
        None
    }

    fn nodo(&self, id: u32, prof: usize, vistos: &mut HashSet<u32>) -> Option<NodoEspacial> {
        if prof > PROFUNDIDAD || !vistos.insert(id) {
            return None;
        }
        let rel = self.relaciones();
        let tipo = self.tipo_de(id)?.to_owned();
        let e = self.entidad(id)?;
        let a = e.atributos().ok()?;
        let txt = |k: usize| a.get(k).and_then(|v| v.como_texto());
        let es_contexto = esquema::es_contexto(&tipo);
        let cota = (tipo == "IFCBUILDINGSTOREY")
            .then(|| a.get(9).and_then(|v| v.como_finito()))
            .flatten()
            .map(|c| c * self.unidades().longitud);
        let mut hijos = Vec::new();
        let mut elementos: Vec<u32> = rel.contiene.get(&id).cloned().unwrap_or_default();
        for &h in rel.hijos.get(&id).map(|v| v.as_slice()).unwrap_or(&[]) {
            let bh = self.banderas_de(h);
            if bh & crate::esquema::B_ESPACIAL != 0 {
                if let Some(n) = self.nodo(h, prof + 1, vistos) {
                    hijos.push(n);
                }
            } else if bh & crate::esquema::B_PRODUCTO != 0 {
                elementos.push(h);
            }
        }
        Some(NodoEspacial {
            id,
            tipo,
            global_id: txt(0).unwrap_or_default(),
            nombre: txt(2).unwrap_or_default(),
            nombre_largo: if es_contexto { txt(5) } else { txt(7) },
            cota,
            hijos,
            elementos,
        })
    }

    /// La planta de un elemento (id del `IfcBuildingStorey`).
    pub fn planta_de(&self, id: u32) -> Option<u32> {
        let es_planta: HashSet<u32> = self.ids_de_tipo("IFCBUILDINGSTOREY").collect();
        self.subir_a_planta(id, &es_planta)
    }
}

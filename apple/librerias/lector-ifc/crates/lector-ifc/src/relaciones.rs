//! Las relaciones del modelo, leidas una sola vez: solo se decodifican las
//! entidades `IFCREL…` (y los estilos), no el resto del archivo. Los mapas,
//! con la dispersion rapida: solo se consultan (o se recorren para algo que
//! no depende del orden). Vectores densos por id costarian 4 bytes por
//! entidad del archivo y por mapa, casi todos vacios.

use crate::geom::dispersion::Mapa;

use crate::modelo::Modelo;
use crate::step::Valor;

#[derive(Debug, Default)]
pub(crate) struct Relaciones {
    /// Elemento → estructura espacial que lo contiene.
    pub contenido_en: Mapa<u32, u32>,
    /// Estructura espacial → elementos que contiene (en el orden del archivo).
    pub contiene: Mapa<u32, Vec<u32>>,
    /// Hijo → padre (`IfcRelAggregates`; `IfcRelNests` si no hay agregado).
    pub padre: Mapa<u32, u32>,
    /// Padre → hijos agregados.
    pub hijos: Mapa<u32, Vec<u32>>,
    /// Objeto → definiciones de propiedades (psets y cantidades).
    pub psets: Mapa<u32, Vec<u32>>,
    /// Objeto → su tipo (`IfcRelDefinesByType`).
    pub tipo: Mapa<u32, u32>,
    /// Objeto o tipo → su material (`IfcRelAssociatesMaterial`).
    pub material: Mapa<u32, u32>,
    /// Elemento → sus huecos (`IfcRelVoidsElement`).
    pub huecos: Mapa<u32, Vec<u32>>,
    /// Puerta/ventana → el hueco que rellena (`IfcRelFillsElement`).
    pub rellena: Mapa<u32, u32>,
    /// Item de representacion → su `IfcStyledItem`.
    pub estilo: Mapa<u32, u32>,
    /// Material → sus `IfcStyledItem` (por `IfcMaterialDefinitionRepresentation`).
    pub estilo_material: Mapa<u32, Vec<u32>>,
    /// Conjunto de caras teselado → su `IfcIndexedColourMap`.
    pub mapa_de_color: Mapa<u32, u32>,
}

fn refs(v: Option<&Valor<'_>>) -> Vec<u32> {
    match v {
        Some(Valor::Lista(l)) => l.iter().filter_map(Valor::como_ref).collect(),
        Some(Valor::Ref(r)) => vec![*r],
        _ => Vec::new(),
    }
}

fn r(v: Option<&Valor<'_>>) -> Option<u32> {
    v.and_then(Valor::como_ref)
}

impl Relaciones {
    pub fn leer(m: &Modelo<'_>) -> Relaciones {
        let mut rel = Relaciones::default();
        let tipos = [
            "IFCRELCONTAINEDINSPATIALSTRUCTURE",
            "IFCRELAGGREGATES",
            "IFCRELNESTS",
            "IFCRELDEFINESBYPROPERTIES",
            "IFCRELDEFINESBYTYPE",
            "IFCRELASSOCIATESMATERIAL",
            "IFCRELVOIDSELEMENT",
            "IFCRELFILLSELEMENT",
            "IFCSTYLEDITEM",
            "IFCMATERIALDEFINITIONREPRESENTATION",
            "IFCINDEXEDCOLOURMAP",
        ];
        let mut anidados: Vec<(u32, u32)> = Vec::new();
        for t in tipos {
            for id in m.ids_de_tipo(t) {
                let Some((_, a)) = m.atributos(id) else {
                    continue;
                };
                match t {
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                        if let Some(sitio) = r(a.get(5)) {
                            let hijos = refs(a.get(4));
                            for &h in &hijos {
                                rel.contenido_en.entry(h).or_insert(sitio);
                            }
                            rel.contiene.entry(sitio).or_default().extend(hijos);
                        }
                    }
                    "IFCRELAGGREGATES" => {
                        if let Some(p) = r(a.get(4)) {
                            let hijos = refs(a.get(5));
                            for &h in &hijos {
                                if h != p {
                                    rel.padre.entry(h).or_insert(p);
                                }
                            }
                            rel.hijos.entry(p).or_default().extend(hijos);
                        }
                    }
                    "IFCRELNESTS" => {
                        if let Some(p) = r(a.get(4)) {
                            for h in refs(a.get(5)) {
                                anidados.push((h, p));
                            }
                        }
                    }
                    "IFCRELDEFINESBYPROPERTIES" => {
                        // En IFC4 puede ser una lista de definiciones.
                        let defs = refs(a.get(5));
                        for o in refs(a.get(4)) {
                            rel.psets.entry(o).or_default().extend(defs.iter().copied());
                        }
                    }
                    "IFCRELDEFINESBYTYPE" => {
                        if let Some(ty) = r(a.get(5)) {
                            for o in refs(a.get(4)) {
                                rel.tipo.entry(o).or_insert(ty);
                            }
                        }
                    }
                    "IFCRELASSOCIATESMATERIAL" => {
                        if let Some(mat) = r(a.get(5)) {
                            for o in refs(a.get(4)) {
                                rel.material.entry(o).or_insert(mat);
                            }
                        }
                    }
                    "IFCRELVOIDSELEMENT" => {
                        if let (Some(e), Some(h)) = (r(a.get(4)), r(a.get(5))) {
                            rel.huecos.entry(e).or_default().push(h);
                        }
                    }
                    "IFCRELFILLSELEMENT" => {
                        if let (Some(h), Some(e)) = (r(a.get(4)), r(a.get(5))) {
                            rel.rellena.entry(e).or_insert(h);
                        }
                    }
                    "IFCSTYLEDITEM" => {
                        if let Some(item) = r(a.first()) {
                            rel.estilo.entry(item).or_insert(id);
                        }
                    }
                    "IFCMATERIALDEFINITIONREPRESENTATION" => {
                        if let Some(mat) = r(a.get(3)) {
                            for rep in refs(a.get(2)) {
                                let Some((_, ra)) = m.atributos(rep) else {
                                    continue;
                                };
                                for item in refs(ra.get(3)) {
                                    if m.tipo_de(item) == Some("IFCSTYLEDITEM") {
                                        rel.estilo_material.entry(mat).or_default().push(item);
                                    }
                                }
                            }
                        }
                    }
                    "IFCINDEXEDCOLOURMAP" => {
                        if let Some(caras) = r(a.first()) {
                            rel.mapa_de_color.entry(caras).or_insert(id);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Lo anidado (IfcRelNests) solo si no tiene ya un padre agregado.
        for (h, p) in anidados {
            if h != p && !rel.padre.contains_key(&h) {
                rel.padre.insert(h, p);
            }
        }
        rel
    }
}

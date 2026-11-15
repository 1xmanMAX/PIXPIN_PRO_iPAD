//! **Materiales y colores**. Un objeto (o su tipo) tiene un material por
//! `IfcRelAssociatesMaterial`: uno solo, capas, una lista, constituyentes o
//! perfiles. Los colores salen de los `IfcStyledItem`: de un item de la
//! geometria o del material (`IfcMaterialDefinitionRepresentation`).

use crate::modelo::Modelo;
use crate::step::Valor;

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ParteMaterial {
    pub material_id: u32,
    pub material: String,
    pub categoria: Option<String>,
    /// El nombre de la capa, constituyente o perfil.
    pub nombre: Option<String>,
    /// Espesor de una capa, en metros.
    pub espesor: Option<f64>,
    /// Fraccion de un constituyente.
    pub fraccion: Option<f64>,
    pub color: Option<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Material {
    pub id: u32,
    /// `IFCMATERIAL`, `IFCMATERIALLAYERSET`, `IFCMATERIALLIST`…
    pub tipo: String,
    pub nombre: Option<String>,
    pub partes: Vec<ParteMaterial>,
}

const PROFUNDIDAD: u32 = 6;

impl Modelo<'_> {
    /// El material del objeto, o el de su tipo si el objeto no trae.
    pub fn material(&self, id: u32) -> Option<Material> {
        let rel = self.relaciones();
        let m = rel
            .material
            .get(&id)
            .or_else(|| rel.tipo.get(&id).and_then(|t| rel.material.get(t)))?;
        self.leer_material(*m, 0)
    }

    fn leer_material(&self, id: u32, prof: u32) -> Option<Material> {
        if prof > PROFUNDIDAD {
            return None;
        }
        let (tipo, a) = self.atributos(id)?;
        let txt = |k: usize| a.get(k).and_then(|v| v.como_texto());
        let escala = self.unidades().longitud;
        let refs = |k: usize| -> Vec<u32> {
            a.get(k)
                .map(|l| l.como_lista().iter().filter_map(Valor::como_ref).collect())
                .unwrap_or_default()
        };
        let mut mat = Material {
            id,
            tipo: tipo.to_owned(),
            nombre: None,
            partes: Vec::new(),
        };
        match tipo {
            "IFCMATERIAL" => {
                mat.nombre = txt(0);
                mat.partes.push(self.parte(id, None, None, None)?);
            }
            "IFCMATERIALLAYERSETUSAGE"
            | "IFCMATERIALPROFILESETUSAGE"
            | "IFCMATERIALPROFILESETUSAGETAPERING" => {
                let base = a.first().and_then(Valor::como_ref)?;
                let mut m = self.leer_material(base, prof + 1)?;
                m.id = id;
                m.tipo = tipo.to_owned();
                return Some(m);
            }
            "IFCMATERIALLAYERSET" => {
                mat.nombre = txt(1);
                for capa in refs(0) {
                    let Some((_, c)) = self.atributos(capa) else {
                        continue;
                    };
                    let Some(mid) = c.first().and_then(Valor::como_ref) else {
                        continue;
                    };
                    let espesor = c.get(1).and_then(|v| v.como_finito()).map(|e| e * escala);
                    let nombre = c.get(3).and_then(|v| v.como_texto());
                    if let Some(p) = self.parte(mid, nombre, espesor, None) {
                        mat.partes.push(p);
                    }
                }
            }
            "IFCMATERIALLIST" => {
                for mid in refs(0) {
                    if let Some(p) = self.parte(mid, None, None, None) {
                        mat.partes.push(p);
                    }
                }
            }
            "IFCMATERIALCONSTITUENTSET" | "IFCMATERIALPROFILESET" => {
                mat.nombre = txt(0);
                // MaterialConstituents / MaterialProfiles: los dos en el 2.
                for c in refs(2) {
                    let Some((_, ca)) = self.atributos(c) else {
                        continue;
                    };
                    let Some(mid) = ca.get(2).and_then(Valor::como_ref) else {
                        continue;
                    };
                    let nombre = ca.first().and_then(|v| v.como_texto());
                    let fraccion = (tipo == "IFCMATERIALCONSTITUENTSET")
                        .then(|| ca.get(3).and_then(|v| v.como_finito()))
                        .flatten();
                    if let Some(p) = self.parte(mid, nombre, None, fraccion) {
                        mat.partes.push(p);
                    }
                }
            }
            "IFCMATERIALCONSTITUENT" | "IFCMATERIALPROFILE" => {
                mat.nombre = txt(0);
                let mid = a.get(2).and_then(Valor::como_ref)?;
                mat.partes.push(self.parte(mid, txt(0), None, None)?);
            }
            "IFCMATERIALLAYER" => {
                let mid = a.first().and_then(Valor::como_ref)?;
                let espesor = a.get(1).and_then(|v| v.como_finito()).map(|e| e * escala);
                mat.partes.push(self.parte(mid, txt(3), espesor, None)?);
            }
            _ => return None,
        }
        Some(mat)
    }

    fn parte(
        &self,
        mid: u32,
        nombre: Option<String>,
        espesor: Option<f64>,
        fraccion: Option<f64>,
    ) -> Option<ParteMaterial> {
        let (tipo, a) = self.atributos(mid)?;
        if tipo != "IFCMATERIAL" {
            return None;
        }
        Some(ParteMaterial {
            material_id: mid,
            material: a.first().and_then(|v| v.como_texto()).unwrap_or_default(),
            categoria: a.get(2).and_then(|v| v.como_texto()),
            nombre,
            espesor,
            fraccion,
            color: self.color_de_material_simple(mid),
        })
    }

    /// El color de un `IfcMaterial` (por su representacion con estilo).
    pub fn color_de_material_simple(&self, mid: u32) -> Option<[f32; 4]> {
        let items = self.relaciones().estilo_material.get(&mid)?;
        items.iter().find_map(|&s| self.color_de_item_con_estilo(s))
    }

    /// El color con el que pintar un objeto segun su material: el de la
    /// primera parte que tenga color.
    pub fn color_de_material(&self, id: u32) -> Option<[f32; 4]> {
        self.material(id)?.partes.iter().find_map(|p| p.color)
    }

    /// El color de un `IfcStyledItem`.
    pub fn color_de_item_con_estilo(&self, styled: u32) -> Option<[f32; 4]> {
        let estilos = self.entidad(styled)?.atributo(1)?;
        estilos
            .como_lista()
            .iter()
            .filter_map(Valor::como_ref)
            .find_map(|s| self.color_de_estilo(s, 0))
    }

    fn color_de_estilo(&self, id: u32, prof: u32) -> Option<[f32; 4]> {
        if prof > PROFUNDIDAD {
            return None;
        }
        let (tipo, a) = self.atributos(id)?;
        match tipo {
            // IFC2x3: una asignacion con la lista de estilos.
            "IFCPRESENTATIONSTYLEASSIGNMENT" => a
                .first()?
                .como_lista()
                .iter()
                .filter_map(Valor::como_ref)
                .find_map(|s| self.color_de_estilo(s, prof + 1)),
            "IFCSURFACESTYLE" => a
                .get(2)?
                .como_lista()
                .iter()
                .filter_map(Valor::como_ref)
                .find_map(|s| self.color_de_estilo(s, prof + 1)),
            "IFCSURFACESTYLESHADING" | "IFCSURFACESTYLERENDERING" => {
                let c = self.rgb(a.first()?.como_ref()?)?;
                // La transparencia: atributo 1 (en IFC2x3 el sombreado no la tiene).
                let t = a
                    .get(1)
                    .and_then(|v| v.como_finito())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                Some([c[0], c[1], c[2], (1.0 - t) as f32])
            }
            _ => None,
        }
    }

    pub(crate) fn rgb(&self, id: u32) -> Option<[f32; 3]> {
        let (tipo, a) = self.atributos(id)?;
        if tipo != "IFCCOLOURRGB" {
            return None;
        }
        let c = |k: usize| {
            a.get(k)
                .and_then(|v| v.como_finito())
                .map(|x| x.clamp(0.0, 1.0) as f32)
        };
        Some([c(1)?, c(2)?, c(3)?])
    }
}

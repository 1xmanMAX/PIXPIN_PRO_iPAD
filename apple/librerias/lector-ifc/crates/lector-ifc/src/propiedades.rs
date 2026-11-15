//! **Propiedades y cantidades**: los `IfcPropertySet` y `IfcElementQuantity`
//! de un objeto (`IfcRelDefinesByProperties`) y los de su tipo
//! (`IfcTypeObject.HasPropertySets`), con su tipo (`IfcRelDefinesByType`).

use crate::modelo::Modelo;
use crate::step::Valor;

/// Un valor de propiedad.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum ValorPropiedad {
    Texto(String),
    Real(f64),
    Entero(i64),
    Logico(bool),
    Lista(Vec<ValorPropiedad>),
    /// Una referencia a otra entidad (una tabla, un documento…).
    Referencia(u32),
    Nulo,
}

impl ValorPropiedad {
    fn de(v: &Valor<'_>) -> ValorPropiedad {
        match v {
            Valor::Texto(_) => ValorPropiedad::Texto(v.como_texto().unwrap_or_default()),
            Valor::Real(r) => ValorPropiedad::Real(*r),
            Valor::Entero(e) => ValorPropiedad::Entero(*e),
            Valor::Enum(_) => match v.como_logico() {
                Some(b) => ValorPropiedad::Logico(b),
                None => ValorPropiedad::Texto(v.como_enum().unwrap_or_default().to_owned()),
            },
            Valor::Ref(r) => ValorPropiedad::Referencia(*r),
            Valor::Lista(l) => ValorPropiedad::Lista(l.iter().map(ValorPropiedad::de).collect()),
            Valor::Tipado(_, x) => ValorPropiedad::de(x),
            Valor::Binario(b) => ValorPropiedad::Texto(String::from_utf8_lossy(b).into_owned()),
            Valor::Nulo | Valor::Derivado => ValorPropiedad::Nulo,
        }
    }
}

/// Una propiedad o una cantidad.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Propiedad {
    pub nombre: String,
    pub valor: ValorPropiedad,
    /// El tipo de medida tal como viene (`IFCLENGTHMEASURE`, `IFCLABEL`…) o,
    /// en una cantidad, `LENGTH`/`AREA`/`VOLUME`/`COUNT`/`WEIGHT`/`TIME`.
    pub tipo_valor: Option<String>,
    /// Las sub-propiedades de una `IfcComplexProperty` o
    /// `IfcPhysicalComplexQuantity`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub partes: Vec<Propiedad>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ClaseConjunto {
    Propiedades,
    Cantidades,
    /// Otra definicion (IfcDoorLiningProperties…): solo el nombre.
    Otra,
}

/// Un pset o un conjunto de cantidades.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Conjunto {
    pub id: u32,
    pub nombre: String,
    pub clase: ClaseConjunto,
    /// Viene del tipo del objeto, no del objeto.
    pub del_tipo: bool,
    pub propiedades: Vec<Propiedad>,
}

const PROFUNDIDAD: usize = 8;

fn tipo_de_valor(v: Option<&Valor<'_>>) -> Option<String> {
    match v {
        Some(Valor::Tipado(t, _)) => Some(String::from_utf8_lossy(t).into_owned()),
        Some(Valor::Lista(l)) => tipo_de_valor(l.first()),
        _ => None,
    }
}

impl Modelo<'_> {
    /// Los psets y cantidades del objeto `id` y los de su tipo.
    pub fn propiedades(&self, id: u32) -> Vec<Conjunto> {
        let rel = self.relaciones();
        let mut out = Vec::new();
        for &d in rel.psets.get(&id).map(|v| v.as_slice()).unwrap_or(&[]) {
            if let Some(c) = self.conjunto(d, false) {
                out.push(c);
            }
        }
        if let Some(&ty) = rel.tipo.get(&id) {
            for d in self.psets_del_tipo(ty) {
                if let Some(c) = self.conjunto(d, true) {
                    out.push(c);
                }
            }
        }
        out
    }

    /// El tipo del objeto (`IfcWallType`…), si tiene.
    pub fn tipo_del_objeto(&self, id: u32) -> Option<u32> {
        self.relaciones().tipo.get(&id).copied()
    }

    fn psets_del_tipo(&self, ty: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .entidad(ty)
            .and_then(|e| e.atributo(5))
            .map(|l| l.como_lista().iter().filter_map(Valor::como_ref).collect())
            .unwrap_or_default();
        // Los psets asignados al tipo por relacion (IFC4 lo permite).
        if let Some(extra) = self.relaciones().psets.get(&ty) {
            for &d in extra {
                if !v.contains(&d) {
                    v.push(d);
                }
            }
        }
        v
    }

    /// Lee un `IfcPropertySet`, un `IfcElementQuantity` u otra definicion.
    pub fn conjunto(&self, id: u32, del_tipo: bool) -> Option<Conjunto> {
        let (tipo, a) = self.atributos(id)?;
        let nombre = a.get(2).and_then(|v| v.como_texto()).unwrap_or_default();
        let (clase, lista) = match tipo {
            "IFCPROPERTYSET" => (ClaseConjunto::Propiedades, a.get(4)),
            "IFCELEMENTQUANTITY" => (ClaseConjunto::Cantidades, a.get(5)),
            _ => (ClaseConjunto::Otra, None),
        };
        let propiedades = lista
            .map(|l| {
                l.como_lista()
                    .iter()
                    .filter_map(Valor::como_ref)
                    .filter_map(|p| self.propiedad(p, 0))
                    .collect()
            })
            .unwrap_or_default();
        Some(Conjunto {
            id,
            nombre,
            clase,
            del_tipo,
            propiedades,
        })
    }

    fn propiedad(&self, id: u32, prof: usize) -> Option<Propiedad> {
        if prof > PROFUNDIDAD {
            return None;
        }
        let (tipo, a) = self.atributos(id)?;
        let nombre = a.first().and_then(|v| v.como_texto()).unwrap_or_default();
        let mut p = Propiedad {
            nombre,
            valor: ValorPropiedad::Nulo,
            tipo_valor: None,
            partes: Vec::new(),
        };
        let sub = |l: Option<&Valor<'_>>| -> Vec<Propiedad> {
            l.map(|l| {
                l.como_lista()
                    .iter()
                    .filter_map(Valor::como_ref)
                    .filter_map(|x| self.propiedad(x, prof + 1))
                    .collect()
            })
            .unwrap_or_default()
        };
        match tipo {
            "IFCPROPERTYSINGLEVALUE" => {
                p.valor = a
                    .get(2)
                    .map(ValorPropiedad::de)
                    .unwrap_or(ValorPropiedad::Nulo);
                p.tipo_valor = tipo_de_valor(a.get(2));
            }
            "IFCPROPERTYENUMERATEDVALUE" | "IFCPROPERTYLISTVALUE" => {
                let v = a
                    .get(2)
                    .map(ValorPropiedad::de)
                    .unwrap_or(ValorPropiedad::Nulo);
                p.tipo_valor = tipo_de_valor(a.get(2));
                // Un solo valor en la lista: se da tal cual.
                p.valor = match v {
                    ValorPropiedad::Lista(mut l) if l.len() == 1 => l.remove(0),
                    v => v,
                };
            }
            "IFCPROPERTYBOUNDEDVALUE" => {
                let sup = a
                    .get(2)
                    .map(ValorPropiedad::de)
                    .unwrap_or(ValorPropiedad::Nulo);
                let inf = a
                    .get(3)
                    .map(ValorPropiedad::de)
                    .unwrap_or(ValorPropiedad::Nulo);
                p.tipo_valor = tipo_de_valor(a.get(2)).or_else(|| tipo_de_valor(a.get(3)));
                p.valor = ValorPropiedad::Lista(vec![inf, sup]);
            }
            "IFCPROPERTYTABLEVALUE" | "IFCPROPERTYREFERENCEVALUE" => {
                p.valor = a
                    .get(2)
                    .map(ValorPropiedad::de)
                    .unwrap_or(ValorPropiedad::Nulo);
            }
            "IFCCOMPLEXPROPERTY" => p.partes = sub(a.get(3)),
            "IFCPHYSICALCOMPLEXQUANTITY" => p.partes = sub(a.get(2)),
            t if t.starts_with("IFCQUANTITY") => {
                p.valor = a
                    .get(3)
                    .map(ValorPropiedad::de)
                    .unwrap_or(ValorPropiedad::Nulo);
                p.tipo_valor = Some(t.trim_start_matches("IFCQUANTITY").to_owned());
            }
            _ => {}
        }
        Some(p)
    }
}

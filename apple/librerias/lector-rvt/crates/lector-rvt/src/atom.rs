//! `PartAtom` (familias) y `ProjectInformation` (proyectos): una entrada
//! Atom (`urn:schemas-autodesk-com:partatom`) con el titulo, la categoria,
//! la OmniClass, el archivo de diseno, los grupos de parametros y, en las
//! familias, sus tipos con sus valores.

use crate::xml::{self, Nodo};

#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Categoria {
    pub termino: String,
    pub esquema: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Parametro {
    /// La etiqueta XML (`OmniClass_Number`).
    pub clave: String,
    /// Lo que se ve en Revit (`OmniClass Number`).
    pub nombre: String,
    /// `system` / `custom`.
    pub origen: Option<String>,
    /// `Text`, `Length`, `Yes/No`, `Material`…
    pub tipo: Option<String>,
    pub unidades: Option<String>,
    pub valor: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Grupo {
    /// La caracteristica que lo contiene (`Family Parameters`, `Project Information`…).
    pub caracteristica: Option<String>,
    /// `Identity Data`, `Constraints`, `Other`…
    pub titulo: String,
    pub parametros: Vec<Parametro>,
}

/// Un tipo de la familia (`0610 x 0915mm`) con sus valores.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TipoFamilia {
    pub titulo: String,
    pub parametros: Vec<Parametro>,
}

#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Familia {
    /// `user` / `system`.
    pub clase: Option<String>,
    pub variaciones: Option<u32>,
    pub tipos: Vec<TipoFamilia>,
}

#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ArchivoDiseno {
    pub titulo: Option<String>,
    pub producto: Option<String>,
    pub version_producto: Option<String>,
    pub actualizado: Option<String>,
}

/// Una entrada Atom de Revit.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Atom {
    /// El `<title>` de la entrada: el nombre del documento.
    pub titulo: Option<String>,
    pub id: Option<String>,
    /// Fecha de guardado (ISO 8601).
    pub actualizado: Option<String>,
    pub taxonomias: Vec<(String, String)>,
    pub categorias: Vec<Categoria>,
    /// La categoria con esquema `std:oc1` (`23.40.20.14.17`).
    pub omniclass: Option<String>,
    /// La categoria de Revit (esquema `adsk:revit:grouping`: `Furniture`, `Doors`…).
    pub categoria_revit: Option<String>,
    pub archivo: Option<ArchivoDiseno>,
    pub grupos: Vec<Grupo>,
    pub familia: Option<Familia>,
}

impl Atom {
    /// Busca un parametro por su nombre visible o su clave, en todos los grupos.
    pub fn parametro(&self, nombre: &str) -> Option<&Parametro> {
        self.grupos
            .iter()
            .flat_map(|g| &g.parametros)
            .find(|p| p.nombre == nombre || p.clave == nombre)
    }
}

/// Las etiquetas de estructura del Atom (lo demas dentro de un grupo es un parametro).
fn es_estructura(n: &str) -> bool {
    matches!(
        n,
        "title" | "group" | "feature" | "features" | "part" | "family" | "variationCount" | "link"
    )
}

fn parametro(n: &Nodo) -> Parametro {
    Parametro {
        clave: n.nombre.clone(),
        nombre: n
            .atributo("displayName")
            .map(str::to_string)
            .unwrap_or_else(|| n.nombre.replace('_', " ")),
        origen: n.atributo("type").map(str::to_string),
        tipo: n.atributo("typeOfParameter").map(str::to_string),
        unidades: n.atributo("units").map(str::to_string),
        valor: n.texto.trim().to_string(),
    }
}

fn parametros(n: &Nodo) -> Vec<Parametro> {
    n.hijos
        .iter()
        .filter(|h| !es_estructura(&h.nombre))
        .map(parametro)
        .collect()
}

/// Lee el XML de una entrada Atom. `None` si no es XML o no tiene `<entry>`.
pub fn leer(bytes: &[u8]) -> Option<Atom> {
    let texto = String::from_utf8_lossy(bytes);
    let raiz = xml::leer(&texto)?;
    if raiz.nombre != "entry" {
        return None;
    }
    let mut a = Atom {
        titulo: raiz.texto_de("title"),
        id: raiz.texto_de("id"),
        actualizado: raiz.texto_de("updated"),
        ..Default::default()
    };
    for t in raiz.hijos_llamados("taxonomy") {
        a.taxonomias.push((
            t.texto_de("term").unwrap_or_default(),
            t.texto_de("label").unwrap_or_default(),
        ));
    }
    for c in raiz.hijos_llamados("category") {
        let cat = Categoria {
            termino: c.texto_de("term").unwrap_or_default(),
            esquema: c.texto_de("scheme"),
        };
        match cat.esquema.as_deref() {
            Some("std:oc1") if a.omniclass.is_none() => a.omniclass = Some(cat.termino.clone()),
            Some("adsk:revit:grouping") if a.categoria_revit.is_none() => {
                a.categoria_revit = Some(cat.termino.clone())
            }
            _ => {}
        }
        a.categorias.push(cat);
    }
    if let Some(d) = raiz
        .hijos_llamados("link")
        .find_map(|l| l.hijo("design-file"))
    {
        a.archivo = Some(ArchivoDiseno {
            titulo: d.texto_de("title"),
            producto: d.texto_de("product"),
            version_producto: d.texto_de("product-version"),
            actualizado: d.texto_de("updated"),
        });
    }
    if let Some(fs) = raiz.hijo("features") {
        for f in fs.hijos_llamados("feature") {
            let caracteristica = f.texto_de("title");
            for g in f.hijos_llamados("group") {
                a.grupos.push(Grupo {
                    caracteristica: caracteristica.clone(),
                    titulo: g.texto_de("title").unwrap_or_default(),
                    parametros: parametros(g),
                });
            }
        }
    }
    if let Some(f) = raiz.hijo("family") {
        a.familia = Some(Familia {
            clase: f.atributo("type").map(str::to_string),
            variaciones: f.texto_de("variationCount").and_then(|v| v.parse().ok()),
            tipos: f
                .hijos_llamados("part")
                .map(|p| TipoFamilia {
                    titulo: p.texto_de("title").unwrap_or_default(),
                    parametros: parametros(p),
                })
                .collect(),
        });
    }
    Some(a)
}

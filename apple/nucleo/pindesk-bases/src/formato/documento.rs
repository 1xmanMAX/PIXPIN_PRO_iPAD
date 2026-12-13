//! **Un documento «un registro por linea»** (§4.2–4.3,
//! `DocumentoDeRegistros.kt`) visto sin interpretar: la cabecera y los
//! registros por su clave `(k, id)`. Es la capa comun de los documentos
//! `basedatos`, `fila` y `pagina`, y la que necesitara la fusion de PT2.
//!
//! ```text
//! documento := cabecera "\n" registro ("\n" registro)*   ; UTF-8, "\n", sin linea final vacia
//! cabecera  := {"k":"cab","doc":…,"formato":1,…}
//! registro  := objeto JSON en una linea, claves ordenadas, sin espacios, con "k" e "id"
//! orden     := cabecera; despues por (k, id) (como String.compareTo)
//! ```
//! Una linea que no es un objeto con `k` e `id` (cadenas) se conserva tal
//! cual y se escribe justo detras de la linea que tenia delante (su
//! `ancla`); sin ancla, detras de la cabecera.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::json::{self, Json, Objeto, comparar_utf16};
use crate::modelo::RegistroCrudo;

pub const CABECERA: &str = "cab";

/// Un registro con clave tal como llego.
#[derive(Clone, Debug, PartialEq)]
pub struct Registro {
    pub k: String,
    pub id: String,
    pub json: Objeto,
    pub linea: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocumentoDeRegistros {
    pub cabecera: Objeto,
    /// Con clave, en el orden en que llegaron. Una clave repetida: el primero
    /// aqui y los demas en `sueltas`.
    pub registros: Vec<Registro>,
    pub sueltas: Vec<RegistroCrudo>,
}

fn texto_de<'a>(o: &'a Objeto, k: &str) -> Option<&'a str> {
    o.get(k).and_then(Json::como_texto)
}

impl DocumentoDeRegistros {
    /// El `doc` de la cabecera, si es una cadena.
    pub fn tipo(&self) -> Option<&str> {
        texto_de(&self.cabecera, "doc")
    }

    /// El `formato` de la cabecera (1 si falta o no es un entero).
    pub fn formato(&self) -> i32 {
        self.cabecera
            .get("formato")
            .and_then(Json::contenido)
            .and_then(|c| c.parse().ok())
            .unwrap_or(1)
    }

    pub fn registro(&self, k: &str, id: &str) -> Option<&Registro> {
        self.registros.iter().find(|r| r.k == k && r.id == id)
    }

    /// El `doc` de un texto si su primera linea es una cabecera de registros.
    pub fn tipo_de(texto: Option<&str>) -> Option<String> {
        let texto = texto.filter(|t| !t.is_empty())?;
        let primera = texto.split('\n').next().unwrap_or("");
        if !primera.starts_with('{') {
            return None;
        }
        let o = json::objeto(primera)?;
        if o.get("k").and_then(Json::contenido).as_deref() != Some(CABECERA) {
            return None;
        }
        texto_de(&o, "doc").map(str::to_string)
    }

    /// Lee el texto; `None` si la primera linea no es una cabecera.
    pub fn leer(texto: &str) -> Option<DocumentoDeRegistros> {
        let mut lineas: Vec<&str> = texto.split('\n').collect();
        if lineas.last() == Some(&"") {
            lineas.pop();
        }
        let primera = lineas.first()?;
        let cabecera = json::objeto(primera)?;
        if cabecera.get("k").and_then(Json::contenido).as_deref() != Some(CABECERA) {
            return None;
        }
        let mut registros = Vec::new();
        let mut vistas: HashSet<(String, String)> = HashSet::new();
        let mut sueltas = Vec::new();
        let mut ancla: Option<(String, String)> = None;
        for l in &lineas[1..] {
            let o = if l.starts_with('{') {
                json::objeto(l)
            } else {
                None
            };
            let k = o
                .as_ref()
                .and_then(|o| texto_de(o, "k"))
                .map(str::to_string);
            let id = o
                .as_ref()
                .and_then(|o| texto_de(o, "id"))
                .map(str::to_string);
            match (o, k, id) {
                (Some(o), Some(k), Some(id)) if k != CABECERA => {
                    if vistas.insert((k.clone(), id.clone())) {
                        registros.push(Registro {
                            k: k.clone(),
                            id: id.clone(),
                            json: o,
                            linea: l.to_string(),
                        });
                    } else {
                        sueltas.push(RegistroCrudo {
                            linea: l.to_string(),
                            k: Some(k.clone()),
                            id: Some(id.clone()),
                            ancla: None,
                        });
                    }
                    ancla = Some((k, id));
                }
                _ => sueltas.push(RegistroCrudo {
                    linea: l.to_string(),
                    k: None,
                    id: None,
                    ancla: ancla.clone(),
                }),
            }
        }
        Some(DocumentoDeRegistros {
            cabecera,
            registros,
            sueltas,
        })
    }
}

fn comparar(a: &(String, String), b: &(String, String)) -> Ordering {
    comparar_utf16(&a.0, &b.0).then_with(|| comparar_utf16(&a.1, &b.1))
}

/// **Escribe en forma canonica**: la cabecera y los registros (los
/// conocidos ya serializados y los crudos con clave) por `(k, id)`; ante la
/// misma clave, primero el conocido y luego los crudos en su orden. Las
/// lineas sin clave van detras de su ancla.
pub fn escribir(cabecera: &Objeto, registros: &[Objeto], crudos: &[RegistroCrudo]) -> String {
    struct L {
        k: String,
        id: String,
        prioridad: u8,
        n: usize,
        texto: String,
    }
    let mut con_clave: Vec<L> = Vec::with_capacity(registros.len() + crudos.len());
    for (i, r) in registros.iter().enumerate() {
        con_clave.push(L {
            k: r.get("k").and_then(Json::contenido).unwrap_or_default(),
            id: r.get("id").and_then(Json::contenido).unwrap_or_default(),
            prioridad: 0,
            n: i,
            texto: json::escribir_objeto(r),
        });
    }
    let mut sin_clave: Vec<&RegistroCrudo> = Vec::new();
    for (i, c) in crudos.iter().enumerate() {
        match (&c.k, &c.id) {
            (Some(k), Some(id)) => con_clave.push(L {
                k: k.clone(),
                id: id.clone(),
                prioridad: 1,
                n: i,
                texto: c.linea.clone(),
            }),
            _ => sin_clave.push(c),
        }
    }
    con_clave.sort_by(|a, b| {
        comparar_utf16(&a.k, &b.k)
            .then_with(|| comparar_utf16(&a.id, &b.id))
            .then(a.prioridad.cmp(&b.prioridad))
            .then(a.n.cmp(&b.n))
    });
    let mut sb = json::escribir_objeto(cabecera);
    // Las sueltas sin ancla van detras de la cabecera; las ancladas, detras
    // de la ultima linea con clave <= su ancla.
    let sueltas_tras = |sb: &mut String,
                        clave: Option<&(String, String)>,
                        siguiente: Option<&(String, String)>| {
        for s in &sin_clave {
            let a = s.ancla.as_ref();
            let toca = match (clave, a) {
                (None, _) => {
                    a.is_none()
                        || siguiente.is_none()
                        || comparar(
                            a.unwrap_or(&Default::default()),
                            siguiente.unwrap_or(&Default::default()),
                        ) == Ordering::Less
                }
                (Some(_), None) => false,
                (Some(c), Some(a)) => {
                    comparar(a, c) != Ordering::Less
                        && siguiente.is_none_or(|sg| comparar(a, sg) == Ordering::Less)
                }
            };
            if toca {
                sb.push('\n');
                sb.push_str(&s.linea);
            }
        }
    };
    let primera = con_clave.first().map(|l| (l.k.clone(), l.id.clone()));
    sueltas_tras(&mut sb, None, primera.as_ref());
    for (i, l) in con_clave.iter().enumerate() {
        sb.push('\n');
        sb.push_str(&l.texto);
        let siguiente = con_clave.get(i + 1);
        // Solo tras la ultima de un mismo (k, id).
        if siguiente.is_none_or(|s| s.k != l.k || s.id != l.id) {
            let clave = (l.k.clone(), l.id.clone());
            let sig = siguiente.map(|s| (s.k.clone(), s.id.clone()));
            sueltas_tras(&mut sb, Some(&clave), sig.as_ref());
        }
    }
    sb
}

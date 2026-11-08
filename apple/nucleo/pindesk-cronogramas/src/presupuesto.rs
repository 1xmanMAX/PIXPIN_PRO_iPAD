//! **Los presupuestos de obra en BC3** (FIEBDC-3): puerto de
//! `motor/Presupuesto.kt` de Android (v0.181.0). Es el formato de
//! intercambio que exportan Presto, Arquimedes (CYPE), Delphin y casi todos
//! los programas de costos y presupuestos. Se lee el arbol (titulo →
//! capitulos → partidas → sus recursos), con unidad, metrado, precio
//! unitario y parcial, sus mediciones (largo × ancho × alto) y los textos
//! largos.
//!
//! Los registros que se usan: `~V` (cabecera y juego de caracteres), `~C`
//! (conceptos: codigo, unidad, resumen, precio, tipo), `~D` (descomposicion:
//! hijo\factor\rendimiento), `~M` (mediciones) y `~T` (textos). Los campos
//! van con `|` y los subcampos con `\`. El codigo raiz acaba en `##` y los
//! capitulos en `#`.

use std::collections::HashMap;

use crate::NoSeLee;
use crate::juego::{self, Juego};

/// Un concepto (`~C`).
#[derive(Debug, Clone, PartialEq)]
pub struct Concepto {
    pub codigo: String,
    pub unidad: String,
    pub resumen: String,
    pub precio: Option<f64>,
    pub tipo: String,
}

/// Un hijo de una descomposicion (`~D`).
#[derive(Debug, Clone, PartialEq)]
pub struct Hijo {
    pub codigo: String,
    pub factor: f64,
    pub rendimiento: f64,
}

/// Una linea de medicion: comentario, unidades, largo, ancho, alto y su
/// parcial (el producto de lo que haya).
#[derive(Debug, Clone, PartialEq)]
pub struct Linea {
    pub comentario: String,
    pub unidades: Option<f64>,
    pub largo: Option<f64>,
    pub ancho: Option<f64>,
    pub alto: Option<f64>,
    pub parcial: Option<f64>,
}

/// La medicion de una partida (`~M`).
#[derive(Debug, Clone, PartialEq)]
pub struct Medicion {
    pub total: Option<f64>,
    pub lineas: Vec<Linea>,
}

/// Un nodo del arbol: un capitulo, una partida o un recurso.
#[derive(Debug, Clone, PartialEq)]
pub struct Nodo {
    pub codigo: String,
    pub resumen: String,
    pub unidad: String,
    pub cantidad: f64,
    pub precio: f64,
    pub es_capitulo: bool,
    pub hijos: Vec<Nodo>,
    pub medicion: Option<Medicion>,
    pub texto: String,
}

impl Nodo {
    /// Cantidad × precio.
    pub fn importe(&self) -> f64 {
        self.cantidad * self.precio
    }
}

/// Un presupuesto leido. `certificacion`: el BC3 es una **certificacion**
/// (valorizacion: el avance medido), no el presupuesto (`~V`, tipo 3).
#[derive(Debug, Clone, PartialEq)]
pub struct Presupuesto {
    pub titulo: String,
    pub programa: String,
    pub raiz: Nodo,
    pub partidas: usize,
    pub certificacion: bool,
}

/// Un numero de BC3: con punto o con coma decimal.
fn n(s: Option<&str>) -> Option<f64> {
    let s = s?.trim();
    if s.is_empty() {
        return None;
    }
    s.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn antes_de_barra(s: &str) -> &str {
    s.split('\\').next().unwrap_or("")
}

/// **El juego de caracteres que dice la cabecera `~V`**: ANSI es
/// Windows-1252; 850 y 437, los de MS-DOS. Vacio o «850»: el 850, el de la
/// norma.
pub fn juego(bytes: &[u8]) -> Juego {
    let cab = juego::latin1(&bytes[..bytes.len().min(2000)]);
    let v: Vec<&str> = cab
        .split(['\n', '\r'])
        .find(|l| l.starts_with("~V"))
        .map(|l| l.split('|').collect())
        .unwrap_or_default();
    match v.get(5).map(|s| s.trim().to_ascii_uppercase()).as_deref() {
        Some("ANSI" | "1252" | "WINDOWS-1252") => Juego::Windows1252,
        Some("437") => Juego::Ibm437,
        Some("UTF-8" | "UTF8") => Juego::Utf8,
        _ => Juego::Ibm850,
    }
}

/// **Lee un BC3.**
pub fn leer(bytes: &[u8]) -> Result<Presupuesto, NoSeLee> {
    let texto = juego::descodificar(bytes, juego(bytes));
    let mut conceptos: HashMap<String, Concepto> = HashMap::new();
    let mut orden_conceptos: Vec<String> = Vec::new();
    let mut desc: HashMap<String, Vec<Hijo>> = HashMap::new();
    let mut orden_desc: Vec<String> = Vec::new();
    let mut med: HashMap<String, Medicion> = HashMap::new();
    let mut textos: HashMap<String, String> = HashMap::new();
    let mut programa = String::new();
    let mut certificacion = false;
    // Un registro empieza en «~» a principio de linea y puede ocupar varias.
    for reg in registros(&texto) {
        let campos: Vec<String> = reg
            .split('|')
            .map(|c| c.replace('\r', "").replace('\n', " "))
            .collect();
        let c = |i: usize| campos.get(i).map(String::as_str).unwrap_or("");
        match c(0) {
            "V" => {
                programa = antes_de_barra(c(3)).trim().to_string();
                certificacion = c(7).trim() == "3";
            }
            "C" => {
                let cod = antes_de_barra(c(1)).trim().to_string();
                if !cod.is_empty() {
                    let nuevo = Concepto {
                        codigo: cod.clone(),
                        unidad: c(2).trim().to_string(),
                        resumen: c(3).trim().to_string(),
                        precio: n(Some(antes_de_barra(c(4)))),
                        tipo: c(6).trim().to_string(),
                    };
                    if conceptos.insert(cod.clone(), nuevo).is_none() {
                        orden_conceptos.push(cod);
                    }
                }
            }
            "D" => {
                let padre = c(1).trim().to_string();
                let partes: Vec<&str> = c(2).split('\\').collect();
                let hijos: Vec<Hijo> = (0..partes.len() / 3)
                    .filter_map(|k| {
                        let cod = partes[k * 3].trim();
                        (!cod.is_empty()).then(|| Hijo {
                            codigo: cod.to_string(),
                            factor: n(Some(partes[k * 3 + 1])).unwrap_or(1.0),
                            rendimiento: n(Some(partes[k * 3 + 2])).unwrap_or(1.0),
                        })
                    })
                    .collect();
                if desc.insert(padre.clone(), hijos).is_none() {
                    orden_desc.push(padre);
                }
            }
            "M" => {
                // padre\hijo
                let clave = c(1).trim().to_string();
                let datos: Vec<&str> = c(4).split('\\').collect();
                let lineas = (0..datos.len() / 6)
                    .map(|k| {
                        let u = n(Some(datos[k * 6 + 2]));
                        let l = n(Some(datos[k * 6 + 3]));
                        let a = n(Some(datos[k * 6 + 4]));
                        let h = n(Some(datos[k * 6 + 5]));
                        let factores: Vec<f64> = [u, l, a, h].into_iter().flatten().collect();
                        Linea {
                            comentario: datos[k * 6 + 1].trim().to_string(),
                            unidades: u,
                            largo: l,
                            ancho: a,
                            alto: h,
                            parcial: (!factores.is_empty()).then(|| factores.iter().product()),
                        }
                    })
                    .filter(|l| !l.comentario.is_empty() || l.parcial.is_some())
                    .collect();
                med.insert(
                    clave,
                    Medicion {
                        total: n(Some(c(3))),
                        lineas,
                    },
                );
            }
            "T" => {
                textos.insert(c(1).trim().to_string(), c(2).trim().to_string());
            }
            _ => {}
        }
    }
    let raiz_cod = orden_conceptos
        .iter()
        .find(|k| k.ends_with("##"))
        .or_else(|| {
            orden_desc
                .iter()
                .find(|k| !desc.values().any(|l| l.iter().any(|h| &h.codigo == *k)))
        })
        .cloned()
        .ok_or(NoSeLee::Bc3SinRaiz)?;

    let mut l = Lector {
        conceptos: &conceptos,
        desc: &desc,
        med: &med,
        textos: &textos,
        calculado: HashMap::new(),
        partidas: 0,
    };
    let raiz = l.nodo(&raiz_cod, None, 1.0, 0);
    Ok(Presupuesto {
        titulo: raiz.resumen.clone(),
        programa,
        raiz,
        partidas: l.partidas,
        certificacion,
    })
}

/// Los registros: lo que va de un «~» a principio de linea al siguiente,
/// sin el «~» y sin blancos a los lados (`split(Regex("(?m)^~"))`).
fn registros(texto: &str) -> Vec<&str> {
    let mut cortes = vec![0usize];
    let b = texto.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        // El del principio ya es el corte 0.
        if c == b'~' && i > 0 && (b[i - 1] == b'\n' || b[i - 1] == b'\r') {
            cortes.push(i);
        }
    }
    cortes.push(texto.len());
    cortes
        .windows(2)
        .map(|w| {
            let t = &texto[w[0]..w[1]];
            t.strip_prefix('~').unwrap_or(t).trim()
        })
        .filter(|t| !t.is_empty())
        .collect()
}

struct Lector<'a> {
    conceptos: &'a HashMap<String, Concepto>,
    desc: &'a HashMap<String, Vec<Hijo>>,
    med: &'a HashMap<String, Medicion>,
    textos: &'a HashMap<String, String>,
    calculado: HashMap<String, f64>,
    partidas: usize,
}

impl Lector<'_> {
    /// El precio de un concepto: el suyo o, sin el, la suma de su
    /// descomposicion.
    fn precio(&mut self, cod: &str, guarda: usize) -> f64 {
        if let Some(p) = self.calculado.get(cod) {
            return *p;
        }
        let p = match self.conceptos.get(cod).and_then(|c| c.precio) {
            Some(p) => p,
            None if guarda > 60 => 0.0,
            None => {
                let hijos = self.desc.get(cod).cloned().unwrap_or_default();
                hijos
                    .iter()
                    .map(|h| h.factor * h.rendimiento * self.precio(&h.codigo, guarda + 1))
                    .sum()
            }
        };
        self.calculado.insert(cod.to_string(), p);
        p
    }

    fn nodo(&mut self, cod: &str, padre: Option<&str>, cantidad: f64, nivel: usize) -> Nodo {
        let limpio = cod.trim_end_matches('#').to_string();
        let capitulo = cod.ends_with('#');
        let hijos: Vec<Nodo> = if nivel > 40 {
            Vec::new()
        } else {
            let desc = self.desc.get(cod).cloned().unwrap_or_default();
            desc.iter()
                .map(|h| {
                    let m = self
                        .med
                        .get(&format!("{cod}\\{}", h.codigo))
                        .or_else(|| self.med.get(&format!("{limpio}\\{}", h.codigo)))
                        .cloned();
                    let c = m
                        .as_ref()
                        .and_then(|m| m.total)
                        .unwrap_or(h.factor * h.rendimiento);
                    let mut x = self.nodo(&h.codigo, Some(cod), c, nivel + 1);
                    x.medicion = m;
                    x
                })
                .collect()
        };
        // Las partidas: lo que no es capitulo colgando de un capitulo.
        if !capitulo && padre.is_some_and(|p| p.ends_with('#')) {
            self.partidas += 1;
        }
        let precio = if capitulo {
            hijos.iter().map(Nodo::importe).sum()
        } else {
            self.precio(cod, 0)
        };
        let con = self.conceptos.get(cod);
        Nodo {
            resumen: con.map_or_else(|| limpio.clone(), |c| c.resumen.clone()),
            unidad: con.map(|c| c.unidad.clone()).unwrap_or_default(),
            cantidad,
            precio,
            es_capitulo: capitulo,
            hijos,
            medicion: None,
            texto: self
                .textos
                .get(cod)
                .or_else(|| self.textos.get(&limpio))
                .cloned()
                .unwrap_or_default(),
            codigo: limpio,
        }
    }
}

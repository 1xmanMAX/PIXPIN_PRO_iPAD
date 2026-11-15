//! Un objeto leido, escrito como arbol de texto (para volcados y pruebas):
//! cada objeto una vez, con sus campos por nombre; si se repite, `#n`.

use super::objeto::{Lectura, Valor};
use crate::esquema::Esquema;
use std::fmt::Write;

/// Opciones del arbol.
#[derive(Debug, Clone, Copy)]
pub struct Opciones {
    /// No escribir los campos nulos, vacios, `-1` ni `false`.
    pub ocultar_vacios: bool,
    /// Profundidad maxima.
    pub profundidad: usize,
    /// Elementos de una lista que se escriben.
    pub max_lista: usize,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            ocultar_vacios: true,
            profundidad: 12,
            max_lista: 24,
        }
    }
}

fn vacio(v: &Valor) -> bool {
    matches!(v, Valor::Nulo | Valor::Id(-1) | Valor::Bool(false))
        || matches!(v, Valor::Lista(l) if l.is_empty())
}

struct Escritor<'a> {
    l: &'a Lectura,
    e: &'a Esquema,
    o: Opciones,
    vistos: Vec<bool>,
    s: String,
}

impl Escritor<'_> {
    fn nombre_clase(&self, c: u16) -> &str {
        self.e.por_etiqueta(c).map_or("?", |k| k.nombre.as_str())
    }

    fn valor(&mut self, v: &Valor, prof: usize) {
        match v {
            Valor::Objeto(i) => self.objeto(*i, prof),
            Valor::Lista(l) => {
                let simple = l
                    .iter()
                    .all(|x| !matches!(x, Valor::Objeto(_) | Valor::Lista(_)));
                if simple {
                    let partes: Vec<String> = l
                        .iter()
                        .take(self.o.max_lista)
                        .map(|x| self.corto(x))
                        .collect();
                    let resto = if l.len() > self.o.max_lista {
                        format!(", … ({} en total)", l.len())
                    } else {
                        String::new()
                    };
                    let _ = write!(self.s, "[{}{resto}]", partes.join(", "));
                } else {
                    let _ = write!(self.s, "[{} elementos]", l.len());
                    for (k, x) in l.iter().enumerate().take(self.o.max_lista) {
                        self.salto(prof + 1);
                        let _ = write!(self.s, "[{k}] ");
                        self.valor(x, prof + 1);
                    }
                    if l.len() > self.o.max_lista {
                        self.salto(prof + 1);
                        self.s.push('…');
                    }
                }
            }
            otro => {
                let c = self.corto(otro);
                self.s.push_str(&c);
            }
        }
    }

    fn corto(&self, v: &Valor) -> String {
        match v {
            Valor::Nulo => "nulo".into(),
            Valor::Bool(b) => b.to_string(),
            Valor::Entero(i) => i.to_string(),
            Valor::Real(x) => format!("{x}"),
            Valor::Cadena(t) => format!("{t:?}"),
            Valor::Guid(g) => g.iter().map(|b| format!("{b:02x}")).collect(),
            Valor::Id(i) => format!("id {i}"),
            Valor::Clase(c) => format!("clase {}", self.nombre_clase(*c)),
            Valor::Objeto(i) => format!("#{i}"),
            Valor::Referencia(r) => format!("ref {r}"),
            Valor::Lista(l) => format!("[{}]", l.len()),
            Valor::Bytes(b) => format!("[{} bytes]", b.len()),
        }
    }

    fn salto(&mut self, prof: usize) {
        self.s.push('\n');
        for _ in 0..prof {
            self.s.push_str("  ");
        }
    }

    fn objeto(&mut self, i: u32, prof: usize) {
        let Some(o) = self.l.objeto(i) else {
            self.s.push_str("¿objeto?");
            return;
        };
        let nombre = self.nombre_clase(o.clase).to_string();
        let ya = self.vistos.get(i as usize).copied().unwrap_or(true);
        if ya || prof >= self.o.profundidad {
            let _ = write!(self.s, "{nombre} #{i}");
            return;
        }
        if let Some(v) = self.vistos.get_mut(i as usize) {
            *v = true;
        }
        let _ = write!(self.s, "{nombre} #{i}");
        let nombres = super::nombres_de_campos(self.e, o.clase);
        for (k, v) in o.campos.iter().enumerate() {
            if self.o.ocultar_vacios && vacio(v) {
                continue;
            }
            self.salto(prof + 1);
            let n = nombres.get(k).map_or("?", |s| s.as_str());
            let _ = write!(self.s, "{n}: ");
            self.valor(v, prof + 1);
        }
    }
}

/// El arbol de una lectura, desde su raiz.
pub fn arbol(l: &Lectura, e: &Esquema, o: Opciones) -> String {
    let mut w = Escritor {
        l,
        e,
        o,
        vistos: vec![false; l.objetos.len()],
        s: String::new(),
    };
    if !l.objetos.is_empty() {
        w.objeto(0, 0);
    }
    w.s
}

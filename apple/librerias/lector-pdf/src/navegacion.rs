//! **Lo que ayuda a moverse por el documento**: el índice (`/Outlines`, 12.3.3), los destinos con nombre (`/Dests`
//! y el árbol `/Names`, 12.3.2.3), los enlaces y las anotaciones de cada página (12.5) y los metadatos (`/Info`, 14.3).

use crate::documento::Documento;
use crate::objeto::{rectangulo, Dicc, Obj};
use crate::texto::codificaciones::texto_pdf;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Elemento {
    pub titulo: String,
    pub nivel: usize,
    pub pagina: Option<usize>,
    /// La altura del destino en la hoja, de 0 (arriba) a 1, si la dice.
    pub alto: Option<f64>,
    pub uri: Option<String>,
    pub abierto: bool,
}

#[derive(Clone, Debug)]
pub struct Enlace {
    /// En fracciones de lo que se ve de la hoja (desde arriba a la izquierda).
    pub caja: [f64; 4],
    pub pagina: Option<usize>,
    pub alto: Option<f64>,
    pub uri: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Anotacion {
    pub tipo: String,
    pub caja: [f64; 4],
    pub contenido: String,
    pub autor: String,
}

const MAX_ELEMENTOS: usize = 100_000;

impl Documento {
    fn texto_de(&self, d: &Dicc, k: &[u8]) -> Option<String> {
        self.get(d, k).and_then(|o| o.como_cadena().map(texto_pdf))
    }

    /// La caja de un rectángulo de la página `i` en fracciones de la vista.
    pub fn caja_en_vista(&self, i: usize, r: [f64; 4]) -> Option<[f64; 4]> {
        let p = self.pagina(i)?;
        let (w, h) = p.tamano();
        let a = p.a_vista(r[0], r[1]);
        let b = p.a_vista(r[2], r[3]);
        Some([a.0.min(b.0) / w, a.1.min(b.1) / h, a.0.max(b.0) / w, a.1.max(b.1) / h])
    }

    fn nombres(&self) -> &HashMap<Vec<u8>, Obj> {
        self.nombres_celda().get_or_init(|| {
            let mut m = HashMap::new();
            let Some(cat) = self.catalogo() else { return m };
            let Some(cd) = cat.como_dicc() else { return m };
            // /Dests del catálogo (PDF 1.1): nombre → destino.
            if let Some(d) = self.get(cd, b"Dests") {
                if let Some(d) = d.como_dicc() {
                    for (k, v) in d.0.iter() {
                        m.insert(k.to_vec(), v.clone());
                    }
                }
            }
            // /Names /Dests (árbol de nombres).
            if let Some(n) = self.get(cd, b"Names") {
                if let Some(raiz) = n.como_dicc().and_then(|n| n.get(b"Dests")).cloned() {
                    let mut vistos = HashSet::new();
                    self.arbol_nombres(&raiz, &mut m, 0, &mut vistos);
                }
            }
            m
        })
    }

    fn arbol_nombres(&self, nodo: &Obj, out: &mut HashMap<Vec<u8>, Obj>, prof: usize, vistos: &mut HashSet<u32>) {
        if prof > 32 || out.len() > 500_000 {
            return;
        }
        if let Some(r) = nodo.como_ref() {
            if !vistos.insert(r.num) {
                return;
            }
        }
        let v = self.resolver(nodo);
        let Some(d) = v.como_dicc() else { return };
        if let Some(l) = self.get(d, b"Names") {
            if let Some(l) = l.como_lista() {
                for par in l.chunks(2) {
                    if let [k, val] = par {
                        if let Some(k) = self.resolver(k).como_cadena() {
                            out.insert(k.to_vec(), val.clone());
                        }
                    }
                }
            }
        }
        if let Some(k) = self.get(d, b"Kids") {
            if let Some(k) = k.como_lista() {
                for x in k {
                    self.arbol_nombres(x, out, prof + 1, vistos);
                }
            }
        }
    }

    /// Un destino (lista, nombre o cadena) → página y altura.
    pub fn destino(&self, o: &Obj) -> (Option<usize>, Option<f64>) {
        let mut v = self.resolver(o).clone();
        for _ in 0..4 {
            match &v {
                Obj::Nombre(n) => v = self.nombres().get(&n.to_vec()).map(|x| self.resolver(x).clone()).unwrap_or(Obj::Nulo),
                Obj::Cadena(s) => v = self.nombres().get(s).map(|x| self.resolver(x).clone()).unwrap_or(Obj::Nulo),
                Obj::Dicc(d) => v = d.get(b"D").map(|x| self.resolver(x).clone()).unwrap_or(Obj::Nulo),
                _ => break,
            }
        }
        let Some(l) = v.como_lista() else { return (None, None) };
        let pagina = match l.first() {
            Some(Obj::Ref(r)) => self.indice_de_pagina(*r),
            Some(o) => o.como_entero().filter(|&i| i >= 0 && (i as usize) < self.num_paginas()).map(|i| i as usize),
            None => None,
        };
        let arriba = match l.get(1).and_then(|o| o.como_nombre()) {
            Some(b"XYZ") => l.get(3).and_then(|o| o.como_num()),
            Some(b"FitH") | Some(b"FitBH") => l.get(2).and_then(|o| o.como_num()),
            Some(b"FitR") => l.get(5).and_then(|o| o.como_num()),
            _ => None,
        };
        let alto = match (pagina, arriba) {
            (Some(i), Some(y)) => self.pagina(i).map(|p| {
                let (_, h) = p.tamano();
                let x = p.crop[0];
                let (_, vy) = p.a_vista(x, y);
                (vy / h).clamp(0.0, 1.0)
            }),
            _ => None,
        };
        (pagina, alto)
    }

    fn accion(&self, d: &Dicc) -> (Option<usize>, Option<f64>, Option<String>) {
        if let Some(dest) = d.get(b"Dest") {
            let (p, a) = self.destino(dest);
            return (p, a, None);
        }
        let Some(a) = self.get(d, b"A") else { return (None, None, None) };
        let Some(a) = a.como_dicc() else { return (None, None, None) };
        match a.nombre(b"S") {
            Some(b"GoTo") => {
                let (p, al) = a.get(b"D").map(|x| self.destino(x)).unwrap_or((None, None));
                (p, al, None)
            }
            Some(b"URI") => (None, None, self.get(a, b"URI").and_then(|u| u.como_cadena().map(|s| String::from_utf8_lossy(s).into_owned()))),
            _ => (None, None, None),
        }
    }

    /// **El índice del documento** (los marcadores), en orden y con su nivel.
    pub fn indice_documento(&self) -> Vec<Elemento> {
        let mut out = Vec::new();
        let Some(cat) = self.catalogo() else { return out };
        let Some(raiz) = cat.como_dicc().and_then(|c| self.get(c, b"Outlines")).map(|o| o.clone()) else { return out };
        let Some(primero) = raiz.como_dicc().and_then(|r| r.get(b"First")).cloned() else { return out };
        let mut vistos = HashSet::new();
        // Pila de (siguiente elemento a visitar, nivel).
        let mut pila: Vec<(Obj, usize)> = vec![(primero, 0)];
        while let Some((nodo, nivel)) = pila.pop() {
            if out.len() >= MAX_ELEMENTOS || nivel > 64 {
                break;
            }
            if let Some(r) = nodo.como_ref() {
                if !vistos.insert(r.num) {
                    continue;
                }
            }
            let v = self.resolver(&nodo);
            let Some(d) = v.como_dicc() else { continue };
            let titulo = self.texto_de(d, b"Title").unwrap_or_default().trim().to_string();
            let (pagina, alto, uri) = self.accion(d);
            let cuenta = self.get(d, b"Count").and_then(|o| o.como_entero()).unwrap_or(0);
            out.push(Elemento { titulo, nivel, pagina, alto, uri, abierto: cuenta > 0 });
            // Primero los hijos, luego el siguiente hermano.
            if let Some(n) = d.get(b"Next") {
                pila.push((n.clone(), nivel));
            }
            if let Some(f) = d.get(b"First") {
                pila.push((f.clone(), nivel + 1));
            }
        }
        out
    }

    fn anotaciones_crudas(&self, i: usize) -> Vec<Dicc> {
        let Some(p) = self.pagina(i) else { return Vec::new() };
        let Some(a) = self.get(p.diccionario(), b"Annots") else { return Vec::new() };
        let Some(l) = a.como_lista() else { return Vec::new() };
        l.iter().take(10_000).filter_map(|x| self.resolver(x).como_dicc().cloned()).collect()
    }

    /// Los enlaces de la página `i`.
    pub fn enlaces(&self, i: usize) -> Vec<Enlace> {
        let mut out = Vec::new();
        for d in self.anotaciones_crudas(i) {
            if d.nombre(b"Subtype") != Some(b"Link") {
                continue;
            }
            let Some(r) = self.get(&d, b"Rect").and_then(|o| rectangulo(&o)) else { continue };
            let Some(caja) = self.caja_en_vista(i, r) else { continue };
            let (pagina, alto, uri) = self.accion(&d);
            if pagina.is_some() || uri.is_some() {
                out.push(Enlace { caja, pagina, alto, uri });
            }
        }
        out
    }

    /// Las anotaciones de la página `i` (menos los enlaces y los widgets de formulario).
    pub fn anotaciones(&self, i: usize) -> Vec<Anotacion> {
        let mut out = Vec::new();
        for d in self.anotaciones_crudas(i) {
            let tipo = d.nombre(b"Subtype").map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
            if tipo == "Link" || tipo == "Widget" || tipo == "Popup" {
                continue;
            }
            let Some(r) = self.get(&d, b"Rect").and_then(|o| rectangulo(&o)) else { continue };
            let Some(caja) = self.caja_en_vista(i, r) else { continue };
            out.push(Anotacion {
                tipo,
                caja,
                contenido: self.texto_de(&d, b"Contents").unwrap_or_default(),
                autor: self.texto_de(&d, b"T").unwrap_or_default(),
            });
        }
        out
    }

    /// Los metadatos de `/Info` (Title, Author, Subject, Keywords, Creator, Producer, CreationDate, ModDate).
    pub fn metadatos(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let t = self.trailer();
        let Some(info) = t.get(b"Info").map(|o| self.resolver(o).clone()) else { return out };
        let Some(d) = info.como_dicc() else { return out };
        for k in ["Title", "Author", "Subject", "Keywords", "Creator", "Producer", "CreationDate", "ModDate"] {
            if let Some(v) = self.texto_de(d, k.as_bytes()) {
                if !v.trim().is_empty() {
                    out.push((k.to_string(), v.trim().to_string()));
                }
            }
        }
        out
    }
}

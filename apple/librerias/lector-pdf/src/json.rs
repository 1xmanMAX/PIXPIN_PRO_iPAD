//! Lo que sale hacia la app, en JSON (claves cortas en español). Escrito a mano: es poco y así no hay dependencias.

use crate::buscar::Acierto;
use crate::documento::Documento;
use crate::navegacion::{Anotacion, Elemento, Enlace};
use crate::texto::TextoDePagina;
use std::fmt::Write;

pub fn cadena(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
}

pub fn num(v: f64, o: &mut String) {
    if v.is_finite() {
        // Cuatro decimales sobran para fracciones de una hoja (una décima de punto en un A0).
        let r = (v * 100_000.0).round() / 100_000.0;
        let _ = write!(o, "{r}");
    } else {
        o.push_str("null");
    }
}

fn caja(c: &[f64; 4], o: &mut String) {
    o.push('[');
    for (i, v) in c.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        num(*v, o);
    }
    o.push(']');
}

fn opt_num(v: Option<f64>, o: &mut String) {
    match v {
        Some(v) => num(v, o),
        None => o.push_str("null"),
    }
}

fn opt_txt(v: &Option<String>, o: &mut String) {
    match v {
        Some(v) => cadena(v, o),
        None => o.push_str("null"),
    }
}

pub fn info(d: &Documento) -> String {
    let mut o = String::from("{");
    let _ = write!(o, "\"paginas\":{},", d.num_paginas());
    o.push_str("\"version\":");
    cadena(&d.version, &mut o);
    let x = d.xref();
    let _ = write!(
        o,
        ",\"cifrado\":{},\"clave\":{},\"reparado\":{},\"secciones\":{},\"objetos\":{},",
        d.cifrado,
        d.necesita_clave,
        x.reconstruida,
        x.secciones,
        x.entradas.len()
    );
    let tiene_indice = d.catalogo().and_then(|c| c.como_dicc().and_then(|c| c.get(b"Outlines").cloned())).is_some();
    let _ = write!(o, "\"indice\":{},\"meta\":{{", tiene_indice);
    for (i, (k, v)) in d.metadatos().iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        cadena(k, &mut o);
        o.push(':');
        cadena(v, &mut o);
    }
    o.push_str("}}");
    o
}

/// Por página, 10 números: crop (4), media (4), giro y unidad de usuario.
pub fn geometria(d: &Documento) -> Vec<f32> {
    let mut v = Vec::with_capacity(d.num_paginas() * 10);
    for p in d.paginas() {
        v.extend(p.crop.iter().map(|x| *x as f32));
        v.extend(p.media.iter().map(|x| *x as f32));
        v.push(p.rotacion as f32);
        v.push(p.unidad as f32);
    }
    v
}

/// Los renglones de una página, en fracciones de lo que se ve.
pub fn renglones(t: &TextoDePagina) -> String {
    let (w, h) = (t.ancho.max(1e-9), t.alto.max(1e-9));
    let fr = |c: &[f64; 4]| [c[0] / w, c[1] / h, c[2] / w, c[3] / h];
    let mut o = String::with_capacity(t.lineas.len() * 120 + 32);
    o.push_str("{\"w\":");
    num(t.ancho, &mut o);
    o.push_str(",\"h\":");
    num(t.alto, &mut o);
    o.push_str(",\"l\":[");
    for (i, l) in t.lineas.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str("{\"t\":");
        cadena(&l.texto, &mut o);
        o.push_str(",\"c\":");
        caja(&fr(&l.caja), &mut o);
        o.push_str(",\"s\":");
        num(l.tam / h, &mut o);
        let _ = write!(o, ",\"b\":{},\"g\":{},\"k\":{},\"p\":[", l.negrita as u8, l.guion as u8, l.bloque);
        for (k, p) in l.palabras.iter().enumerate() {
            if k > 0 {
                o.push(',');
            }
            o.push('[');
            cadena(&p.texto, &mut o);
            for v in fr(&p.caja) {
                o.push(',');
                num(v, &mut o);
            }
            o.push(']');
        }
        o.push_str("]}");
    }
    o.push_str("]}");
    o
}

pub fn indice(v: &[Elemento]) -> String {
    let mut o = String::from("[");
    for (i, e) in v.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str("{\"t\":");
        cadena(&e.titulo, &mut o);
        let _ = write!(o, ",\"n\":{},\"p\":{},\"a\":", e.nivel, e.pagina.map(|p| p as i64).unwrap_or(-1));
        opt_num(e.alto, &mut o);
        o.push_str(",\"u\":");
        opt_txt(&e.uri, &mut o);
        let _ = write!(o, ",\"o\":{}}}", e.abierto);
    }
    o.push(']');
    o
}

pub fn enlaces(v: &[Enlace]) -> String {
    let mut o = String::from("[");
    for (i, e) in v.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str("{\"c\":");
        caja(&e.caja, &mut o);
        let _ = write!(o, ",\"p\":{},\"a\":", e.pagina.map(|p| p as i64).unwrap_or(-1));
        opt_num(e.alto, &mut o);
        o.push_str(",\"u\":");
        opt_txt(&e.uri, &mut o);
        o.push('}');
    }
    o.push(']');
    o
}

pub fn anotaciones(v: &[Anotacion]) -> String {
    let mut o = String::from("[");
    for (i, e) in v.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str("{\"s\":");
        cadena(&e.tipo, &mut o);
        o.push_str(",\"c\":");
        caja(&e.caja, &mut o);
        o.push_str(",\"t\":");
        cadena(&e.contenido, &mut o);
        o.push_str(",\"a\":");
        cadena(&e.autor, &mut o);
        o.push('}');
    }
    o.push(']');
    o
}

pub fn etiquetas(v: &Option<Vec<String>>) -> String {
    match v {
        None => "null".into(),
        Some(v) => {
            let mut o = String::from("[");
            for (i, e) in v.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                cadena(e, &mut o);
            }
            o.push(']');
            o
        }
    }
}

pub fn aciertos(v: &[Acierto]) -> String {
    let mut o = String::from("[");
    for (i, a) in v.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        let _ = write!(o, "{{\"p\":{},\"r\":", a.pagina);
        cadena(&a.renglon, &mut o);
        o.push_str(",\"c\":[");
        for (k, c) in a.cajas.iter().enumerate() {
            if k > 0 {
                o.push(',');
            }
            caja(&[c[0] as f64, c[1] as f64, c[2] as f64, c[3] as f64], &mut o);
        }
        o.push_str("]}");
    }
    o.push(']');
    o
}

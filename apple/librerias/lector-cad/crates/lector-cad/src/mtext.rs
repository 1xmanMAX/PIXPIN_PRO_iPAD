//! **El formato de un MTEXT**: los codigos en linea de la DXF Reference
//! («MTEXT inline codes») pasados a parrafos y trozos con su fuente, alto,
//! color... Para pintar cada trozo como lo pinta AutoCAD.
//!
//! - `\P` parrafo; `\~` espacio duro; `\\`, `\{`, `\}` los caracteres.
//! - `\fArial|b1|i0|c0|p34;` fuente TrueType (negrita, cursiva); `\Ffichero.shx;` SHX.
//! - `\H2.5;` alto absoluto, `\H1.5x;` relativo; `\W0.8;` ancho; `\Q15;` inclinacion; `\T2;` espaciado.
//! - `\C1;` color ACI, `\c16711680;` color verdadero.
//! - `\L`/`\l` subrayado, `\O`/`\o` sobrerrayado, `\K`/`\k` tachado.
//! - `\S1^2;`, `\S1/2;`, `\S1#2;` fracciones apiladas.
//! - `\A1;` alineacion vertical (se salta) y `\p...;` propiedades de parrafo (solo la alineacion, `q`).
//! - `{ ... }` agrupa: lo de dentro no pasa afuera.

use crate::color::Color;
use crate::teselar::texto_plano;

#[cfg(feature = "serde")]
use serde::Serialize;

/// Un alto: absoluto o un factor del alto del MTEXT.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Alto {
    Absoluto(f64),
    Factor(f64),
}

/// Un trozo de texto con el mismo formato.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Trozo {
    pub texto: String,
    /// Familia TrueType (`\f`) o fichero SHX (`\F`).
    pub fuente: Option<String>,
    pub shx: bool,
    pub negrita: bool,
    pub cursiva: bool,
    pub color: Option<Color>,
    pub alto: Option<Alto>,
    pub ancho: Option<f64>,
    /// Inclinacion en grados.
    pub inclinacion: Option<f64>,
    pub espaciado: Option<f64>,
    pub subrayado: bool,
    pub sobrerrayado: bool,
    pub tachado: bool,
    /// Fraccion apilada (arriba, abajo); `texto` queda vacio.
    pub apilado: Option<(String, String)>,
    /// La alineacion de su parrafo (`\pxqc;`): `l`, `c` o `r`.
    pub alineacion: Option<char>,
}

/// Un parrafo: sus trozos.
pub type Parrafo = Vec<Trozo>;

#[derive(Clone, Default)]
struct Estado {
    fuente: Option<String>,
    shx: bool,
    negrita: bool,
    cursiva: bool,
    color: Option<Color>,
    alto: Option<Alto>,
    ancho: Option<f64>,
    inclinacion: Option<f64>,
    espaciado: Option<f64>,
    subrayado: bool,
    sobrerrayado: bool,
    tachado: bool,
    alineacion: Option<char>,
}

impl Estado {
    fn trozo(&self, texto: String) -> Trozo {
        Trozo {
            texto,
            fuente: self.fuente.clone(),
            shx: self.shx,
            negrita: self.negrita,
            cursiva: self.cursiva,
            color: self.color,
            alto: self.alto,
            ancho: self.ancho,
            inclinacion: self.inclinacion,
            espaciado: self.espaciado,
            subrayado: self.subrayado,
            sobrerrayado: self.sobrerrayado,
            tachado: self.tachado,
            apilado: None,
            alineacion: self.alineacion,
        }
    }
}

fn numero(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Los parrafos de un MTEXT (siempre al menos uno).
pub fn parrafos(t: &str) -> Vec<Parrafo> {
    let mut r: Vec<Parrafo> = vec![Vec::new()];
    let mut pila: Vec<Estado> = Vec::new();
    let mut e = Estado::default();
    let mut actual = String::new();
    let cerrar = |r: &mut Vec<Parrafo>, actual: &mut String, e: &Estado| {
        if !actual.is_empty() {
            let texto = texto_plano(&std::mem::take(actual));
            if let Some(p) = r.last_mut() {
                p.push(e.trozo(texto));
            }
        }
    };
    let ch: Vec<char> = t.chars().collect();
    let mut i = 0;
    // Hasta el `;` que cierra un codigo con argumento.
    let argumento = |i: &mut usize| -> String {
        let mut a = String::new();
        while let Some(&c) = ch.get(*i) {
            *i += 1;
            if c == ';' {
                break;
            }
            a.push(c);
        }
        a
    };
    while let Some(&c) = ch.get(i) {
        i += 1;
        match c {
            '{' => {
                cerrar(&mut r, &mut actual, &e);
                if pila.len() < 64 {
                    pila.push(e.clone());
                }
            }
            '}' => {
                cerrar(&mut r, &mut actual, &e);
                if let Some(x) = pila.pop() {
                    e = x;
                }
            }
            '\\' => {
                let Some(&k) = ch.get(i) else {
                    actual.push('\\');
                    break;
                };
                i += 1;
                match k {
                    'P' | 'X' | 'N' => {
                        cerrar(&mut r, &mut actual, &e);
                        r.push(Vec::new());
                    }
                    '~' => actual.push('\u{a0}'),
                    '\\' | '{' | '}' => actual.push(k),
                    'f' | 'F' => {
                        cerrar(&mut r, &mut actual, &e);
                        let a = argumento(&mut i);
                        let mut partes = a.split('|');
                        let nombre = partes.next().unwrap_or("").to_string();
                        e.shx = k == 'F';
                        e.negrita = false;
                        e.cursiva = false;
                        for p in partes {
                            match p.get(..1) {
                                Some("b") => e.negrita = p.get(1..) == Some("1"),
                                Some("i") => e.cursiva = p.get(1..) == Some("1"),
                                _ => {}
                            }
                        }
                        e.fuente = if nombre.is_empty() {
                            None
                        } else {
                            Some(nombre)
                        };
                    }
                    'H' | 'W' | 'Q' | 'T' => {
                        cerrar(&mut r, &mut actual, &e);
                        let a = argumento(&mut i);
                        let factor = a.ends_with('x') || a.ends_with('X');
                        let v = numero(a.trim_end_matches(['x', 'X']));
                        match k {
                            'H' => {
                                e.alto = v.map(|v| {
                                    if factor {
                                        Alto::Factor(v)
                                    } else {
                                        Alto::Absoluto(v)
                                    }
                                })
                            }
                            'W' => e.ancho = v,
                            'Q' => e.inclinacion = v,
                            _ => e.espaciado = v,
                        }
                    }
                    'C' => {
                        cerrar(&mut r, &mut actual, &e);
                        let a = argumento(&mut i);
                        e.color = numero(&a).map(|v| Color::de_aci(v as i32));
                    }
                    'c' => {
                        cerrar(&mut r, &mut actual, &e);
                        let a = argumento(&mut i);
                        e.color = a
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .map(|v| Color::Rgb(v & 0xff_ffff));
                    }
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' => {
                        cerrar(&mut r, &mut actual, &e);
                        let on = k.is_ascii_uppercase();
                        match k.to_ascii_uppercase() {
                            'L' => e.subrayado = on,
                            'O' => e.sobrerrayado = on,
                            _ => e.tachado = on,
                        }
                    }
                    'S' => {
                        cerrar(&mut r, &mut actual, &e);
                        let a = argumento(&mut i);
                        let corte = a.find(['^', '/', '#']).unwrap_or(a.len());
                        let arriba = a.get(..corte).unwrap_or("").to_string();
                        let abajo = a.get(corte + 1..).unwrap_or("").trim_start().to_string();
                        let mut tr = e.trozo(String::new());
                        tr.apilado = Some((texto_plano(&arriba), texto_plano(&abajo)));
                        if let Some(p) = r.last_mut() {
                            p.push(tr);
                        }
                    }
                    'A' => {
                        argumento(&mut i);
                    }
                    'p' => {
                        // De lo del parrafo, solo como se alinea (`q`); las
                        // sangrias y los tabuladores se saltan.
                        cerrar(&mut r, &mut actual, &e);
                        for p in argumento(&mut i).split(',') {
                            let p = p.trim_start_matches(['x', ' ']);
                            if let Some(q) = p.strip_prefix('q') {
                                e.alineacion = q.chars().next().map(|c| c.to_ascii_lowercase()).filter(|c| "lcr".contains(*c));
                            }
                        }
                    }
                    otro => {
                        // Codigo desconocido: se deja como texto.
                        actual.push('\\');
                        actual.push(otro);
                    }
                }
            }
            _ => actual.push(c),
        }
    }
    cerrar(&mut r, &mut actual, &e);
    r
}

/// Las lineas de un MTEXT sin formato (las fracciones como «1/2»).
pub fn lineas(t: &str) -> Vec<String> {
    parrafos(t)
        .iter()
        .map(|p| {
            p.iter()
                .map(|x| match &x.apilado {
                    Some((a, b)) => format!("{}{a}/{b}", x.texto),
                    None => x.texto.clone(),
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_y_parrafos() {
        let p = parrafos("{\\fArial|b1|i0;Hola} \\H2x;\\C1;mundo\\P%%c10 \\S1^2;");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0][0].texto, "Hola");
        assert_eq!(p[0][0].fuente.as_deref(), Some("Arial"));
        assert!(p[0][0].negrita);
        assert_eq!(p[0][1].texto, " ");
        assert_eq!(p[0][1].fuente, None);
        assert_eq!(p[0][2].texto, "mundo");
        assert_eq!(p[0][2].alto, Some(Alto::Factor(2.0)));
        assert_eq!(p[0][2].color, Some(Color::Indice(1)));
        assert_eq!(p[1][0].texto, "Ø10 ");
        assert_eq!(p[1][1].apilado, Some(("1".into(), "2".into())));
        assert_eq!(
            lineas("A\\PB\\S3/4;"),
            vec!["A".to_string(), "B3/4".to_string()]
        );
        assert_eq!(lineas(""), vec![String::new()]);
        assert_eq!(lineas("roto \\"), vec!["roto \\".to_string()]);
    }
}

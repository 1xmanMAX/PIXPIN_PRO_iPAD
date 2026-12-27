//! **PLY** (Stanford): escrito como texto o en binario, con el byte mayor
//! delante o detras. Los de «gaussian splatting» son PLY con el color en
//! `f_dc_*` y la opacidad aparte: cada mancha sale como un punto.

use crate::bytes::{Tipo, linea};
use crate::recoger::{Llega, Recoger};
use crate::splat::{color_de_armonico, se_ve};

struct Propiedad {
    nombre: String,
    tipo: Tipo,
    /// El tipo de la cuenta, si es una lista.
    lista: Option<Tipo>,
}

struct Elemento {
    nombre: String,
    cuantos: u64,
    p: Vec<Propiedad>,
}

struct Cabecera<'a> {
    texto: bool,
    grande: bool,
    elementos: Vec<Elemento>,
    datos: &'a [u8],
}

fn tipo(t: &str) -> Option<Tipo> {
    Some(match t {
        "char" | "int8" => Tipo::I8,
        "uchar" | "uint8" => Tipo::U8,
        "short" | "int16" => Tipo::I16,
        "ushort" | "uint16" => Tipo::U16,
        "int" | "int32" => Tipo::I32,
        "uint" | "uint32" => Tipo::U32,
        "float" | "float32" => Tipo::F32,
        "double" | "float64" => Tipo::F64,
        _ => return None,
    })
}

fn cabecera(b: &[u8]) -> Result<Cabecera<'_>, String> {
    let (mut texto, mut grande, mut elementos) = (true, false, Vec::<Elemento>::new());
    let mut q = b;
    for _ in 0..10_000 {
        let (l, sigue) = linea(q);
        q = sigue;
        let l = String::from_utf8_lossy(l);
        let p: Vec<&str> = l.split_whitespace().collect();
        match p.as_slice() {
            ["format", f, ..] => {
                texto = *f == "ascii";
                grande = *f == "binary_big_endian";
            }
            ["element", n, c, ..] => elementos.push(Elemento {
                nombre: (*n).into(),
                cuantos: c.parse().map_err(|_| "un PLY con una cuenta que no es un numero")?,
                p: Vec::new(),
            }),
            ["property", "list", c, t, n, ..] => {
                let (Some(c), Some(t), Some(e)) = (tipo(c), tipo(t), elementos.last_mut()) else {
                    return Err("un PLY con un tipo desconocido".into());
                };
                e.p.push(Propiedad { nombre: (*n).into(), tipo: t, lista: Some(c) });
            }
            ["property", t, n, ..] => {
                let (Some(t), Some(e)) = (tipo(t), elementos.last_mut()) else {
                    return Err("un PLY con un tipo desconocido".into());
                };
                e.p.push(Propiedad { nombre: (*n).into(), tipo: t, lista: None });
            }
            ["end_header", ..] => return Ok(Cabecera { texto, grande, elementos, datos: q }),
            _ => {}
        }
        if q.is_empty() {
            break;
        }
    }
    Err("la cabecera del PLY no acaba".into())
}

pub fn tiene_caras(b: &[u8]) -> bool {
    b.starts_with(b"ply")
        && cabecera(b).is_ok_and(|c| {
            c.elementos.iter().any(|e| matches!(e.nombre.as_str(), "face" | "tristrips") && e.cuantos > 0)
        })
}

/// Que propiedad es cada cosa.
struct Cuales {
    p: [usize; 3],
    color: Option<[usize; 3]>,
    armonico: Option<[usize; 3]>,
    opacidad: Option<usize>,
    intensidad: Option<usize>,
    clase: Option<usize>,
    /// El color va de 0 a 1.
    unidad: bool,
}

impl Cuales {
    fn de(e: &Elemento) -> Result<Cuales, String> {
        let en = |n: &[&str]| e.p.iter().position(|p| p.lista.is_none() && n.contains(&p.nombre.to_ascii_lowercase().as_str()));
        let tres = |a: &[&str], b: &[&str], c: &[&str]| Some([en(a)?, en(b)?, en(c)?]);
        let color = tres(&["red", "r", "diffuse_red"], &["green", "g", "diffuse_green"], &["blue", "b", "diffuse_blue"]);
        Ok(Cuales {
            p: tres(&["x"], &["y"], &["z"]).ok_or("los puntos del PLY no traen x, y, z")?,
            unidad: color.is_some_and(|c| matches!(e.p[c[0]].tipo, Tipo::F32 | Tipo::F64)),
            color,
            armonico: tres(&["f_dc_0"], &["f_dc_1"], &["f_dc_2"]),
            opacidad: en(&["opacity"]),
            intensidad: en(&["intensity", "scalar_intensity", "reflectance", "quality"]),
            clase: en(&["classification", "scalar_classification", "class", "label"]),
        })
    }

    fn llega(&self, v: impl Fn(usize) -> f64) -> Option<Llega> {
        if self.armonico.is_some() && self.opacidad.is_some_and(|o| !se_ve(1.0 / (1.0 + (-v(o)).exp()))) {
            return None;
        }
        let color = match (self.color, self.armonico) {
            (Some(c), _) => Some(c.map(|i| {
                let x = v(i) * if self.unidad { 255.0 } else { 1.0 };
                x.clamp(0.0, 65535.0) as u16
            })),
            (None, Some(c)) => Some(c.map(|i| u16::from(color_de_armonico(v(i))))),
            _ => None,
        };
        Some(Llega {
            p: self.p.map(&v),
            color,
            intensidad: self.intensidad.map(|i| v(i) as f32),
            clase: self.clase.map(|i| v(i).clamp(0.0, 255.0) as u8),
        })
    }
}

pub fn leer(b: &[u8], r: &mut Recoger) -> Result<&'static str, String> {
    let c = cabecera(b)?;
    let mut d = c.datos;
    for e in &c.elementos {
        if e.nombre != "vertex" {
            // Lo de delante de los puntos: se pasa por encima.
            d = saltar(d, e, &c)?;
            continue;
        }
        let cuales = Cuales::de(e)?;
        let splat = cuales.armonico.is_some();
        if c.texto {
            let reparto = r.reparto(e.cuantos);
            let mut v = Vec::with_capacity(e.p.len());
            for i in 0..e.cuantos {
                if d.is_empty() {
                    break;
                }
                let (l, sigue) = linea(d);
                d = sigue;
                if !reparto.se_queda(i) {
                    continue;
                }
                v.clear();
                v.extend(String::from_utf8_lossy(l).split_whitespace().map(|x| x.parse::<f64>().unwrap_or(f64::NAN)));
                if v.len() >= e.p.len() {
                    if let Some(l) = cuales.llega(|k| v[k]) {
                        r.poner(l);
                    }
                }
            }
        } else {
            if e.p.iter().any(|p| p.lista.is_some()) {
                return Err("un PLY con listas en sus puntos no se lee".into());
            }
            let mut sitios = Vec::new();
            let mut largo = 0;
            for p in &e.p {
                sitios.push((largo, p.tipo));
                largo += p.tipo.ancho();
            }
            let n = e.cuantos.min((d.len() / largo.max(1)) as u64);
            let reparto = r.reparto(n);
            for i in 0..n {
                if reparto.se_queda(i) {
                    let f = &d[i as usize * largo..];
                    if let Some(l) = cuales.llega(|k| sitios[k].1.leer(f, sitios[k].0, c.grande)) {
                        r.poner(l);
                    }
                }
            }
        }
        return Ok(if splat { "Splats" } else { "PLY" });
    }
    Err("el PLY no trae puntos".into())
}

fn saltar<'a>(mut d: &'a [u8], e: &Elemento, c: &Cabecera) -> Result<&'a [u8], String> {
    for _ in 0..e.cuantos {
        if c.texto {
            d = linea(d).1;
            continue;
        }
        for p in &e.p {
            let n = match p.lista {
                Some(t) => {
                    let n = t.leer(d, 0, c.grande) as usize;
                    d = d.get(t.ancho()..).ok_or("el PLY esta cortado")?;
                    n
                }
                None => 1,
            };
            d = n.checked_mul(p.tipo.ancho()).and_then(|n| d.get(n..)).ok_or("el PLY esta cortado")?;
        }
    }
    Ok(d)
}

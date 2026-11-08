//! **Un plano en DXF R12** (AC1009, ASCII): lo leen el visor de planos de la
//! app (`pindesk-cad`, que solo lee) y cualquier programa de CAD. Solo
//! entidades sencillas y universales: LINE, POLYLINE, CIRCLE, ARC y TEXT; las
//! cotas se dibujan con líneas, marcas y su texto (no la entidad DIMENSION,
//! que cada programa entiende a su manera). El mismo escritor que el de
//! Android (`ia/Artefactos.kt`, `object Dxf`), byte a byte.

use serde_json::{Map, Value};

use crate::{MAX_ENTIDADES, numero};

/// Los tipos que se pueden pedir.
pub const TIPOS: [&str; 7] = [
    "linea",
    "polilinea",
    "rectangulo",
    "circulo",
    "arco",
    "texto",
    "cota",
];

pub type Punto = (f64, f64);

#[derive(Debug, Clone, PartialEq)]
pub struct Capa {
    pub nombre: String,
    /// Color de AutoCAD (1-255).
    pub color: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entidad {
    /// Linea (2 puntos sin cerrar) o polilinea.
    Polilinea {
        capa: String,
        puntos: Vec<Punto>,
        cerrada: bool,
    },
    Circulo {
        capa: String,
        centro: Punto,
        radio: f64,
    },
    Arco {
        capa: String,
        centro: Punto,
        radio: f64,
        desde: f64,
        hasta: f64,
    },
    Texto {
        capa: String,
        en: Punto,
        texto: String,
        /// 0: la de por omision (la diagonal entre 80).
        altura: f64,
    },
    Cota {
        capa: String,
        a: Punto,
        b: Punto,
        /// Vacio: la medida.
        texto: String,
        altura: f64,
        separacion: f64,
    },
}

impl Entidad {
    pub fn tipo(&self) -> &'static str {
        match self {
            Entidad::Polilinea { .. } => "polilinea",
            Entidad::Circulo { .. } => "circulo",
            Entidad::Arco { .. } => "arco",
            Entidad::Texto { .. } => "texto",
            Entidad::Cota { .. } => "cota",
        }
    }

    pub fn capa(&self) -> &str {
        match self {
            Entidad::Polilinea { capa, .. }
            | Entidad::Circulo { capa, .. }
            | Entidad::Arco { capa, .. }
            | Entidad::Texto { capa, .. }
            | Entidad::Cota { capa, .. } => capa,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plano {
    /// «m», «cm» o «mm».
    pub unidades: String,
    pub capas: Vec<Capa>,
    pub entidades: Vec<Entidad>,
}

fn pt(e: Option<&Value>) -> Option<Punto> {
    match e? {
        Value::Array(a) if a.len() >= 2 => Some((numero(a.first())?, numero(a.get(1))?)),
        Value::Object(o) => Some((numero(o.get("x"))?, numero(o.get("y"))?)),
        _ => None,
    }
}

/// Un nombre de capa que vale en cualquier CAD: mayúsculas, letras ASCII,
/// números, `_` y `-`, hasta 31.
pub fn capa_limpia(s: Option<&str>) -> String {
    let s: String = s
        .unwrap_or("0")
        .to_uppercase()
        .chars()
        .map(|c| {
            if c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(31)
        .collect();
    if s.trim().is_empty() { "0".into() } else { s }
}

fn texto_de(o: &Map<String, Value>, k: &str) -> Option<String> {
    match o.get(k)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// **Valida el plano** de los argumentos de `crear_plano`.
pub fn validar(a: &Map<String, Value>) -> Result<Plano, String> {
    let unidades = match texto_de(a, "unidades")
        .map(|u| u.trim().to_lowercase())
        .as_deref()
    {
        None | Some("m") | Some("") => "m",
        Some("cm") => "cm",
        Some("mm") => "mm",
        Some(_) => return Err("«unidades» tiene que ser m, cm o mm".into()),
    }
    .to_string();
    let mut capas: Vec<Capa> = Vec::new();
    for e in a
        .get("capas")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(o) = e.as_object() else { continue };
        let nombre = capa_limpia(texto_de(o, "nombre").as_deref());
        let color = numero(o.get("color")).map_or(7, |c| c.round().clamp(1.0, 255.0) as u8);
        if !capas.iter().any(|c| c.nombre == nombre) {
            capas.push(Capa { nombre, color });
        }
    }
    let lista = a
        .get("entidades")
        .and_then(Value::as_array)
        .ok_or("falta «entidades»")?;
    if lista.is_empty() {
        return Err("«entidades» esta vacia".into());
    }
    if lista.len() > MAX_ENTIDADES {
        return Err(format!("mas de {MAX_ENTIDADES} entidades: divide el plano"));
    }
    let mut entidades = Vec::with_capacity(lista.len());
    for (i, e) in lista.iter().enumerate() {
        let o = e
            .as_object()
            .ok_or_else(|| format!("entidades[{i}] tiene que ser un objeto"))?;
        let tipo = texto_de(o, "tipo")
            .map(|t| match t.trim().to_lowercase().as_str() {
                "línea" => "linea".to_string(),
                "círculo" => "circulo".to_string(),
                "rectángulo" => "rectangulo".to_string(),
                otro => otro.to_string(),
            })
            .ok_or_else(|| format!("falta entidades[{i}].tipo"))?;
        let capa = capa_limpia(texto_de(o, "capa").as_deref());
        let mut puntos = Vec::new();
        for p in o
            .get("puntos")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            puntos.push(
                pt(Some(p))
                    .ok_or_else(|| format!("entidades[{i}].puntos: cada punto es [x, y]"))?,
            );
        }
        let radio = |o: &Map<String, Value>| numero(o.get("radio")).filter(|r| *r > 0.0);
        let ent = match tipo.as_str() {
            "linea" => {
                if puntos.len() < 2 {
                    return Err(format!("entidades[{i}]: una linea necesita 2 puntos"));
                }
                puntos.truncate(2);
                Entidad::Polilinea {
                    capa,
                    puntos,
                    cerrada: false,
                }
            }
            "polilinea" => {
                if puntos.len() < 2 {
                    return Err(format!(
                        "entidades[{i}]: una polilinea necesita 2 puntos o mas"
                    ));
                }
                Entidad::Polilinea {
                    capa,
                    puntos,
                    cerrada: o.get("cerrada").and_then(Value::as_bool) == Some(true),
                }
            }
            "rectangulo" => {
                let (x, y) = pt(o.get("esquina")).or(puntos.first().copied()).ok_or_else(|| {
                    format!("entidades[{i}]: el rectangulo necesita «esquina» [x, y] y «tam» [ancho, alto]")
                })?;
                let (w, h) = pt(o.get("tam"))
                    .or(puntos.get(1).map(|p| (p.0 - x, p.1 - y)))
                    .ok_or_else(|| format!("entidades[{i}]: falta «tam» [ancho, alto]"))?;
                Entidad::Polilinea {
                    capa,
                    puntos: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
                    cerrada: true,
                }
            }
            "circulo" => Entidad::Circulo {
                capa,
                centro: pt(o.get("centro"))
                    .ok_or_else(|| format!("entidades[{i}]: falta «centro»"))?,
                radio: radio(o)
                    .ok_or_else(|| format!("entidades[{i}]: falta «radio» (mayor que 0)"))?,
            },
            "arco" => Entidad::Arco {
                capa,
                centro: pt(o.get("centro"))
                    .ok_or_else(|| format!("entidades[{i}]: falta «centro»"))?,
                radio: radio(o).ok_or_else(|| format!("entidades[{i}]: falta «radio»"))?,
                desde: numero(o.get("desde")).unwrap_or(0.0),
                hasta: numero(o.get("hasta")).unwrap_or(90.0),
            },
            "texto" => Entidad::Texto {
                capa,
                en: pt(o.get("en"))
                    .or(puntos.first().copied())
                    .ok_or_else(|| format!("entidades[{i}]: el texto necesita «en» [x, y]"))?,
                texto: texto_de(o, "texto")
                    .filter(|t| !t.trim().is_empty())
                    .ok_or_else(|| format!("entidades[{i}]: falta «texto»"))?,
                altura: numero(o.get("altura")).filter(|h| *h > 0.0).unwrap_or(0.0),
            },
            "cota" => {
                if puntos.len() < 2 {
                    return Err(format!(
                        "entidades[{i}]: la cota necesita sus 2 extremos en «puntos»"
                    ));
                }
                Entidad::Cota {
                    capa,
                    a: puntos[0],
                    b: puntos[1],
                    texto: texto_de(o, "texto").unwrap_or_default(),
                    altura: numero(o.get("altura")).unwrap_or(0.0),
                    separacion: numero(o.get("separacion")).unwrap_or(0.0),
                }
            }
            otro => {
                return Err(format!(
                    "entidades[{i}].tipo «{otro}» no existe; usa {}",
                    TIPOS.join(", ")
                ));
            }
        };
        entidades.push(ent);
    }
    Ok(Plano {
        unidades,
        capas,
        entidades,
    })
}

/// El recuadro de todo el plano `[x0, y0, x1, y1]` (para la altura de letra
/// por omisión y el resumen).
pub fn limites(p: &Plano) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut ver = |x: f64, y: f64| {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    };
    for e in &p.entidades {
        match e {
            Entidad::Polilinea { puntos, .. } => puntos.iter().for_each(|q| ver(q.0, q.1)),
            Entidad::Circulo { centro, radio, .. } | Entidad::Arco { centro, radio, .. } => {
                ver(centro.0 - radio, centro.1 - radio);
                ver(centro.0 + radio, centro.1 + radio);
            }
            Entidad::Texto { en, .. } => ver(en.0, en.1),
            Entidad::Cota { a, b, .. } => {
                ver(a.0, a.1);
                ver(b.0, b.1);
            }
        }
    }
    if x0 > x1 {
        return [0.0, 0.0, 1.0, 1.0];
    }
    [x0, y0, x1, y1]
}

/// Un número como lo escribe el de Android: «8.0» los enteros; si no, seis
/// decimales sin los ceros de la cola.
fn f(v: f64) -> String {
    if v == v.round() && v.abs() < 1e15 {
        format!("{}.0", v as i64)
    } else {
        format!("{v:.6}").trim_end_matches('0').to_string()
    }
}

/// El texto en ASCII: lo de fuera, como `\U+00B2` (lo que entiende AutoCAD).
fn ascii(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if (32..=126).contains(&(c as u32)) {
            o.push(c);
        } else {
            o.push_str(&format!("\\U+{:04X}", c as u32));
        }
    }
    o
}

/// «3.45» (en metros, con dos decimales), «345» (cm), «3450» (mm).
pub fn medida(v: f64, unidades: &str) -> String {
    if unidades == "m" {
        format!("{v:.2}")
    } else {
        format!("{v:.0}")
    }
}

/// **El DXF entero**, en texto ASCII.
pub fn escribir(p: &Plano) -> String {
    let lim = limites(p);
    let diag = (lim[2] - lim[0]).hypot(lim[3] - lim[1]).max(1e-6);
    let letra = diag / 80.0;
    let mut s = String::new();
    let mut g = |codigo: i32, valor: &str| {
        s.push_str(&codigo.to_string());
        s.push('\n');
        s.push_str(valor);
        s.push('\n');
    };
    let mut capas = p.capas.clone();
    for e in &p.entidades {
        if !capas.iter().any(|c| c.nombre == e.capa()) {
            capas.push(Capa {
                nombre: e.capa().to_string(),
                color: 7,
            });
        }
    }
    if !capas.iter().any(|c| c.nombre == "0") {
        capas.insert(
            0,
            Capa {
                nombre: "0".into(),
                color: 7,
            },
        );
    }
    g(0, "SECTION");
    g(2, "HEADER");
    g(9, "$ACADVER");
    g(1, "AC1009");
    g(9, "$INSUNITS");
    g(
        70,
        match p.unidades.as_str() {
            "mm" => "4",
            "cm" => "5",
            _ => "6",
        },
    );
    g(9, "$EXTMIN");
    g(10, &f(lim[0]));
    g(20, &f(lim[1]));
    g(30, "0.0");
    g(9, "$EXTMAX");
    g(10, &f(lim[2]));
    g(20, &f(lim[3]));
    g(30, "0.0");
    g(0, "ENDSEC");
    g(0, "SECTION");
    g(2, "TABLES");
    g(0, "TABLE");
    g(2, "LTYPE");
    g(70, "1");
    g(0, "LTYPE");
    g(2, "CONTINUOUS");
    g(70, "0");
    g(3, "Solid line");
    g(72, "65");
    g(73, "0");
    g(40, "0.0");
    g(0, "ENDTAB");
    g(0, "TABLE");
    g(2, "LAYER");
    g(70, &capas.len().to_string());
    for c in &capas {
        g(0, "LAYER");
        g(2, &c.nombre);
        g(70, "0");
        g(62, &c.color.to_string());
        g(6, "CONTINUOUS");
    }
    g(0, "ENDTAB");
    g(0, "TABLE");
    g(2, "STYLE");
    g(70, "1");
    g(0, "STYLE");
    g(2, "STANDARD");
    g(70, "0");
    g(40, "0.0");
    g(41, "1.0");
    g(50, "0.0");
    g(71, "0");
    g(42, &f(letra));
    g(3, "txt");
    g(4, "");
    g(0, "ENDTAB");
    g(0, "ENDSEC");
    g(0, "SECTION");
    g(2, "ENTITIES");
    let linea = |g: &mut dyn FnMut(i32, &str), capa: &str, a: Punto, b: Punto| {
        g(0, "LINE");
        g(8, capa);
        g(10, &f(a.0));
        g(20, &f(a.1));
        g(30, "0.0");
        g(11, &f(b.0));
        g(21, &f(b.1));
        g(31, "0.0");
    };
    let texto = |g: &mut dyn FnMut(i32, &str),
                 capa: &str,
                 en: Punto,
                 t: &str,
                 alto: f64,
                 angulo: f64,
                 centrado: bool| {
        g(0, "TEXT");
        g(8, capa);
        g(10, &f(en.0));
        g(20, &f(en.1));
        g(30, "0.0");
        g(40, &f(alto));
        g(1, &ascii(t));
        if angulo != 0.0 {
            g(50, &f(angulo));
        }
        if centrado {
            g(72, "1");
            g(11, &f(en.0));
            g(21, &f(en.1));
            g(31, "0.0");
        }
    };
    for e in &p.entidades {
        match e {
            Entidad::Polilinea {
                capa,
                puntos,
                cerrada,
            } => {
                if puntos.len() == 2 && !cerrada {
                    linea(&mut g, capa, puntos[0], puntos[1]);
                } else {
                    g(0, "POLYLINE");
                    g(8, capa);
                    g(66, "1");
                    g(10, "0.0");
                    g(20, "0.0");
                    g(30, "0.0");
                    g(70, if *cerrada { "1" } else { "0" });
                    for (x, y) in puntos {
                        g(0, "VERTEX");
                        g(8, capa);
                        g(10, &f(*x));
                        g(20, &f(*y));
                        g(30, "0.0");
                    }
                    g(0, "SEQEND");
                    g(8, capa);
                }
            }
            Entidad::Circulo {
                capa,
                centro,
                radio,
            } => {
                g(0, "CIRCLE");
                g(8, capa);
                g(10, &f(centro.0));
                g(20, &f(centro.1));
                g(30, "0.0");
                g(40, &f(*radio));
            }
            Entidad::Arco {
                capa,
                centro,
                radio,
                desde,
                hasta,
            } => {
                g(0, "ARC");
                g(8, capa);
                g(10, &f(centro.0));
                g(20, &f(centro.1));
                g(30, "0.0");
                g(40, &f(*radio));
                g(50, &f(*desde));
                g(51, &f(*hasta));
            }
            Entidad::Texto {
                capa,
                en,
                texto: t,
                altura,
            } => {
                let alto = if *altura > 0.0 { *altura } else { letra };
                texto(&mut g, capa, *en, t, alto, 0.0, false);
            }
            Entidad::Cota {
                capa,
                a,
                b,
                texto: t,
                altura,
                separacion,
            } => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let largo = dx.hypot(dy);
                if largo > 0.0 {
                    let (ux, uy) = (dx / largo, dy / largo);
                    let (nx, ny) = (-uy, ux);
                    let alto = if *altura > 0.0 { *altura } else { letra };
                    let sep = if *separacion != 0.0 {
                        *separacion
                    } else {
                        alto * 2.0
                    };
                    let a2 = (a.0 + nx * sep, a.1 + ny * sep);
                    let b2 = (b.0 + nx * sep, b.1 + ny * sep);
                    // Las lineas de referencia, la de cota y sus marcas a 45°.
                    let ref_ = sep + alto / 2.0;
                    linea(&mut g, capa, *a, (a.0 + nx * ref_, a.1 + ny * ref_));
                    linea(&mut g, capa, *b, (b.0 + nx * ref_, b.1 + ny * ref_));
                    linea(&mut g, capa, a2, b2);
                    let m = alto / 2.0;
                    for q in [a2, b2] {
                        linea(
                            &mut g,
                            capa,
                            (q.0 - (ux + nx) * m / 1.4, q.1 - (uy + ny) * m / 1.4),
                            (q.0 + (ux + nx) * m / 1.4, q.1 + (uy + ny) * m / 1.4),
                        );
                    }
                    let mut ang = dy.atan2(dx).to_degrees();
                    if !(-90.0..=90.0).contains(&ang) {
                        ang += 180.0;
                    }
                    let medio = (
                        (a2.0 + b2.0) / 2.0 + nx * alto * 0.7,
                        (a2.1 + b2.1) / 2.0 + ny * alto * 0.7,
                    );
                    let dicho = if t.trim().is_empty() {
                        medida(largo, &p.unidades)
                    } else {
                        t.clone()
                    };
                    texto(&mut g, capa, medio, &dicho, alto, ang, true);
                }
            }
        }
    }
    g(0, "ENDSEC");
    g(0, "EOF");
    s
}

/// **Lo que se le cuenta al modelo del plano hecho**: cuánto mide y qué
/// lleva, para que lo compruebe.
pub fn resumen(p: &Plano) -> String {
    let l = limites(p);
    let mut cuantas: Vec<(&str, usize)> = Vec::new();
    for e in &p.entidades {
        match cuantas.iter_mut().find(|(t, _)| *t == e.tipo()) {
            Some(c) => c.1 += 1,
            None => cuantas.push((e.tipo(), 1)),
        }
    }
    let mut capas: Vec<&str> = Vec::new();
    for e in &p.entidades {
        if !capas.contains(&e.capa()) {
            capas.push(e.capa());
        }
    }
    let u = p.unidades.as_str();
    format!(
        "mide {} × {} {u} (de {},{} a {},{}); {}; capas: {}",
        medida(l[2] - l[0], u),
        medida(l[3] - l[1], u),
        medida(l[0], u),
        medida(l[1], u),
        medida(l[2], u),
        medida(l[3], u),
        cuantas
            .iter()
            .map(|(t, n)| format!("{n} {t}"))
            .collect::<Vec<_>>()
            .join(", "),
        capas.join(", ")
    )
}

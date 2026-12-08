//! **Un dibujo en el formato `VectorDrawable` de Android**, leido y pasado a
//! pixeles (Android 6570e27c, «los dibujos salen de tres recursos faciles de
//! cambiar»): los dibujos de «Tomar» son `res/drawable/tomar_*.xml` en el
//! movil, y el PC usa **los mismos ficheros**, tal cual. Cambiar un dibujo en
//! los dos es copiar el fichero.
//!
//! Se lee el subconjunto que llevan esos dibujos (y el que escribe Android
//! Studio al importar un SVG sencillo):
//!
//! - `<vector>` con `android:viewportWidth` y `android:viewportHeight`;
//! - `<path>` con `android:pathData` (M L H V Q C Z, absolutas y relativas,
//!   el lector de [`crate::figuras_propias::vectorial::trayecto`]),
//!   `fillColor`, `fillAlpha`, `fillType` (`evenOdd`), `strokeColor`,
//!   `strokeAlpha`, `strokeWidth`, `strokeLineCap`, `strokeLineJoin` y
//!   `strokeMiterLimit`;
//! - el color de relleno o de trazo como degradado lineal
//!   (`<aapt:attr name="android:fillColor"><gradient android:type="linear">`
//!   con sus `<item android:offset android:color>`).
//!
//! Lo que no entiende (grupos con giro, recortes, degradados radiales) lo
//! salta: el dibujo sale sin eso, no se rompe. Cada `path` se pinta como en
//! Android: primero el relleno y luego el trazo, en el orden del fichero.

use crate::figuras_propias::vectorial::{Trayecto, a_skia, atributos, trayecto};

/// Lo mas grande que se lee (los de «Tomar» miden unos 30 KB).
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// El lado mas grande al pasarlo a pixeles.
pub const LADO_MAXIMO: u32 = 2048;

/// Un color RGBA, de 0 a 255, sin premultiplicar.
pub type Rgba = [u8; 4];

/// Con que se pinta un relleno o un trazo.
#[derive(Debug, Clone, PartialEq)]
pub enum Pintura {
    Color(Rgba),
    /// Un degradado lineal de `desde` a `hasta` (en las unidades del
    /// `viewport`), con sus paradas `(posicion de 0 a 1, color)`.
    Lineal {
        desde: (f32, f32),
        hasta: (f32, f32),
        paradas: Vec<(f32, Rgba)>,
    },
}

/// Como acaba una linea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Extremo {
    #[default]
    Plano,
    Redondo,
    Cuadrado,
}

/// Como dobla una linea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Union {
    #[default]
    Inglete,
    Redonda,
    Bisel,
}

/// Un `<path>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Camino {
    pub trayecto: Trayecto,
    pub relleno: Option<Pintura>,
    pub alfa_relleno: f32,
    pub par_impar: bool,
    pub trazo: Option<Pintura>,
    pub alfa_trazo: f32,
    pub grosor: f32,
    pub extremo: Extremo,
    pub union: Union,
    pub inglete: f32,
}

/// El dibujo entero: su rejilla (`viewport`) y sus caminos, en orden.
#[derive(Debug, Clone, PartialEq)]
pub struct Dibujo {
    pub ancho: f32,
    pub alto: f32,
    pub caminos: Vec<Camino>,
}

/// `#RGB`, `#ARGB`, `#RRGGBB` o `#AARRGGBB` (el orden de Android: el alfa
/// delante).
pub fn color(v: &str) -> Option<Rgba> {
    let h = v.trim().strip_prefix('#')?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = |i: usize, l: usize| u8::from_str_radix(&h[i..i + l], 16).ok();
    let doble = |i: usize| n(i, 1).map(|x| x * 17);
    match h.len() {
        3 => Some([doble(0)?, doble(1)?, doble(2)?, 255]),
        4 => Some([doble(1)?, doble(2)?, doble(3)?, doble(0)?]),
        6 => Some([n(0, 2)?, n(2, 2)?, n(4, 2)?, 255]),
        8 => Some([n(2, 2)?, n(4, 2)?, n(6, 2)?, n(0, 2)?]),
        _ => None,
    }
}

fn numero(v: Option<&String>, de_fabrica: f32) -> f32 {
    v.and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|x| x.is_finite())
        .unwrap_or(de_fabrica)
}

/// El siguiente `<nombre ...>` desde `k`: (inicio, fin de la etiqueta, si se
/// cierra sola). Respeta las comillas.
fn etiqueta(t: &str, k: usize, nombre: &str) -> Option<(usize, usize, bool)> {
    let b = t.as_bytes();
    let mut desde = k;
    loop {
        let a = t[desde..].find(&format!("<{nombre}"))? + desde;
        let tras = a + 1 + nombre.len();
        // `<path` y no `<pathX`.
        if b.get(tras)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b':')
        {
            desde = tras;
            continue;
        }
        let mut comilla = 0u8;
        for (j, &c) in b.iter().enumerate().skip(tras) {
            if comilla != 0 {
                if c == comilla {
                    comilla = 0;
                }
            } else if c == b'"' || c == b'\'' {
                comilla = c;
            } else if c == b'>' {
                return Some((a, j, b[j - 1] == b'/'));
            }
        }
        return None;
    }
}

/// Los atributos de la etiqueta `t[a..fin]`, sin el `android:` delante.
fn atributos_de(
    t: &str,
    a: usize,
    fin: usize,
    nombre: &str,
) -> std::collections::HashMap<String, String> {
    let dentro = t[a + 1 + nombre.len()..fin].trim_end_matches('/');
    atributos(dentro)
        .into_iter()
        .map(|(k, v)| (k.strip_prefix("android:").unwrap_or(&k).to_string(), v))
        .collect()
}

/// El degradado de `<aapt:attr name="android:<cual>">` dentro de `cuerpo`.
fn degradado(cuerpo: &str, cual: &str) -> Option<Pintura> {
    let marca = format!("name=\"android:{cual}\"");
    let a = cuerpo.find(&marca)?;
    let fin_attr = cuerpo[a..]
        .find("</aapt:attr>")
        .map_or(cuerpo.len(), |f| f + a);
    let trozo = &cuerpo[a..fin_attr];
    let (ga, gf, _) = etiqueta(trozo, 0, "gradient")?;
    let g = atributos_de(trozo, ga, gf, "gradient");
    if g.get("type").is_some_and(|t| t != "linear") {
        return None;
    }
    let mut paradas = Vec::new();
    let mut k = gf;
    while let Some((ia, ifin, _)) = etiqueta(trozo, k, "item") {
        let it = atributos_de(trozo, ia, ifin, "item");
        if let Some(c) = it.get("color").and_then(|c| color(c)) {
            paradas.push((numero(it.get("offset"), 0.0).clamp(0.0, 1.0), c));
        }
        k = ifin;
    }
    // Sin `item`: los de `startColor`, `centerColor` y `endColor`.
    if paradas.is_empty() {
        for (clave, en) in [("startColor", 0.0), ("centerColor", 0.5), ("endColor", 1.0)] {
            if let Some(c) = g.get(clave).and_then(|c| color(c)) {
                paradas.push((en, c));
            }
        }
    }
    if paradas.is_empty() {
        return None;
    }
    Some(Pintura::Lineal {
        desde: (numero(g.get("startX"), 0.0), numero(g.get("startY"), 0.0)),
        hasta: (numero(g.get("endX"), 0.0), numero(g.get("endY"), 0.0)),
        paradas,
    })
}

/// **Lee un `VectorDrawable`**. `None` si no es uno, si no tiene rejilla o si
/// no tiene ningun camino que se entienda.
pub fn leer(xml: &str) -> Option<Dibujo> {
    if xml.len() > MAX_BYTES {
        return None;
    }
    let (va, vf, _) = etiqueta(xml, 0, "vector")?;
    let v = atributos_de(xml, va, vf, "vector");
    let ancho = numero(v.get("viewportWidth"), 0.0);
    let alto = numero(v.get("viewportHeight"), 0.0);
    if ancho <= 0.0 || alto <= 0.0 {
        return None;
    }
    let mut caminos = Vec::new();
    let mut k = vf;
    while let Some((a, fin, sola)) = etiqueta(xml, k, "path") {
        let at = atributos_de(xml, a, fin, "path");
        // El cuerpo (los `aapt:attr` de los degradados), hasta `</path>`.
        let (cuerpo, siguiente) = if sola {
            ("", fin + 1)
        } else {
            let cierre = xml[fin..].find("</path>").map_or(xml.len(), |c| c + fin);
            (&xml[fin + 1..cierre], cierre)
        };
        k = siguiente;
        let Some(t) = at.get("pathData").and_then(|d| trayecto(d)) else {
            continue;
        };
        let relleno = at
            .get("fillColor")
            .and_then(|c| color(c))
            .map(Pintura::Color)
            .or_else(|| degradado(cuerpo, "fillColor"));
        let trazo = at
            .get("strokeColor")
            .and_then(|c| color(c))
            .map(Pintura::Color)
            .or_else(|| degradado(cuerpo, "strokeColor"));
        caminos.push(Camino {
            trayecto: t,
            relleno,
            alfa_relleno: numero(at.get("fillAlpha"), 1.0).clamp(0.0, 1.0),
            par_impar: at.get("fillType").is_some_and(|f| f == "evenOdd"),
            trazo,
            alfa_trazo: numero(at.get("strokeAlpha"), 1.0).clamp(0.0, 1.0),
            grosor: numero(at.get("strokeWidth"), 0.0).max(0.0),
            extremo: match at.get("strokeLineCap").map(String::as_str) {
                Some("round") => Extremo::Redondo,
                Some("square") => Extremo::Cuadrado,
                _ => Extremo::Plano,
            },
            union: match at.get("strokeLineJoin").map(String::as_str) {
                Some("round") => Union::Redonda,
                Some("bevel") => Union::Bisel,
                _ => Union::Inglete,
            },
            inglete: numero(at.get("strokeMiterLimit"), 4.0).max(1.0),
        });
    }
    (!caminos.is_empty()).then_some(Dibujo {
        ancho,
        alto,
        caminos,
    })
}

fn color_skia(c: Rgba, alfa: f32) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(
        c[0],
        c[1],
        c[2],
        (c[3] as f32 * alfa).round().clamp(0.0, 255.0) as u8,
    )
}

fn pintura(p: &Pintura, alfa: f32) -> Option<tiny_skia::Paint<'static>> {
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..Default::default()
    };
    match p {
        Pintura::Color(c) => paint.set_color(color_skia(*c, alfa)),
        Pintura::Lineal {
            desde,
            hasta,
            paradas,
        } => {
            if paradas.len() == 1 {
                paint.set_color(color_skia(paradas[0].1, alfa));
            } else {
                paint.shader = tiny_skia::LinearGradient::new(
                    tiny_skia::Point::from_xy(desde.0, desde.1),
                    tiny_skia::Point::from_xy(hasta.0, hasta.1),
                    paradas
                        .iter()
                        .map(|(en, c)| tiny_skia::GradientStop::new(*en, color_skia(*c, alfa)))
                        .collect(),
                    tiny_skia::SpreadMode::Pad,
                    tiny_skia::Transform::identity(),
                )?;
            }
        }
    }
    Some(paint)
}

/// **El dibujo en pixeles**, en un cuadrado de `lado` x `lado` (la rejilla
/// entera, centrada si no es cuadrada): RGBA sin premultiplicar,
/// transparente donde no hay nada.
pub fn rasterizar(d: &Dibujo, lado: u32) -> Option<Vec<u8>> {
    let lado = lado.clamp(1, LADO_MAXIMO);
    let mut px = tiny_skia::Pixmap::new(lado, lado)?;
    let s = lado as f32 / d.ancho.max(d.alto);
    let t = tiny_skia::Transform::from_row(
        s,
        0.0,
        0.0,
        s,
        (lado as f32 - d.ancho * s) / 2.0,
        (lado as f32 - d.alto * s) / 2.0,
    );
    for c in &d.caminos {
        let Some(camino) = a_skia(&c.trayecto) else {
            continue;
        };
        if let Some(p) = c.relleno.as_ref().and_then(|r| pintura(r, c.alfa_relleno)) {
            let regla = if c.par_impar {
                tiny_skia::FillRule::EvenOdd
            } else {
                tiny_skia::FillRule::Winding
            };
            px.fill_path(&camino, &p, regla, t, None);
        }
        if c.grosor > 0.0
            && let Some(p) = c.trazo.as_ref().and_then(|r| pintura(r, c.alfa_trazo))
        {
            let trazo = tiny_skia::Stroke {
                width: c.grosor,
                miter_limit: c.inglete,
                line_cap: match c.extremo {
                    Extremo::Plano => tiny_skia::LineCap::Butt,
                    Extremo::Redondo => tiny_skia::LineCap::Round,
                    Extremo::Cuadrado => tiny_skia::LineCap::Square,
                },
                line_join: match c.union {
                    Union::Inglete => tiny_skia::LineJoin::Miter,
                    Union::Redonda => tiny_skia::LineJoin::Round,
                    Union::Bisel => tiny_skia::LineJoin::Bevel,
                },
                dash: None,
            };
            px.stroke_path(&camino, &p, &trazo, t, None);
        }
    }
    let mut v = px.take();
    for q in v.chunks_exact_mut(4) {
        let a = q[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut q[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CUADRADO: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="32dp" android:height="32dp"
    android:viewportWidth="10" android:viewportHeight="10">
    <path android:pathData="M0,0 L5,0 L5,10 L0,10 Z" android:fillColor="#FF0000"/>
    <path android:pathData="M5,0 L10,0 L10,10 L5,10 Z">
        <aapt:attr name="android:fillColor">
            <gradient android:type="linear" android:startX="5" android:startY="0" android:endX="10" android:endY="0">
                <item android:offset="0" android:color="#0000FF"/>
                <item android:offset="1" android:color="#00FF00"/>
            </gradient>
        </aapt:attr>
    </path>
    <path android:pathData="M2,2 L8,8" android:strokeColor="#80FFFFFF" android:strokeWidth="1"
        android:strokeLineCap="round" android:strokeLineJoin="round"/>
</vector>"##;

    #[test]
    fn los_colores_llevan_el_alfa_delante_como_en_android() {
        assert_eq!(color("#FF0000"), Some([255, 0, 0, 255]));
        assert_eq!(color("#80FFFFFF"), Some([255, 255, 255, 128]));
        assert_eq!(color("#f00"), Some([255, 0, 0, 255]));
        assert_eq!(color("#8f00"), Some([255, 0, 0, 136]));
        // Casos negativos.
        assert_eq!(color("FF0000"), None);
        assert_eq!(color("#GG0000"), None);
        assert_eq!(color("#12345"), None);
    }

    #[test]
    fn lee_la_rejilla_los_colores_los_degradados_y_los_trazos() {
        let d = leer(CUADRADO).unwrap();
        assert_eq!((d.ancho, d.alto), (10.0, 10.0));
        assert_eq!(d.caminos.len(), 3);
        assert_eq!(d.caminos[0].relleno, Some(Pintura::Color([255, 0, 0, 255])));
        let Some(Pintura::Lineal { paradas, hasta, .. }) = &d.caminos[1].relleno else {
            panic!("sin degradado: {:?}", d.caminos[1].relleno)
        };
        assert_eq!(paradas.len(), 2);
        assert_eq!(*hasta, (10.0, 0.0));
        let c = &d.caminos[2];
        assert!(c.relleno.is_none());
        assert_eq!(c.trazo, Some(Pintura::Color([255, 255, 255, 128])));
        assert_eq!(
            (c.extremo, c.union, c.grosor),
            (Extremo::Redondo, Union::Redonda, 1.0)
        );
    }

    #[test]
    fn en_pixeles_cada_mitad_sale_con_su_color() {
        let d = leer(CUADRADO).unwrap();
        let v = rasterizar(&d, 20).unwrap();
        assert_eq!(v.len(), 20 * 20 * 4);
        let en = |x: usize, y: usize| &v[(y * 20 + x) * 4..(y * 20 + x) * 4 + 4];
        assert_eq!(en(1, 18), &[255, 0, 0, 255]);
        // El degradado: azul a la izquierda de su mitad, verde a la derecha.
        let izq = en(11, 18);
        let der = en(19, 18);
        assert!(izq[2] > izq[1] && der[1] > der[2], "{izq:?} {der:?}");
    }

    #[test]
    fn lo_que_no_es_un_vector_no_se_lee() {
        assert!(leer("").is_none());
        assert!(leer("<svg viewBox=\"0 0 10 10\"><path d=\"M0 0L1 1\"/></svg>").is_none());
        // Sin rejilla, o sin ningun camino que se entienda.
        assert!(leer("<vector><path android:pathData=\"M0,0 L1,1\"/></vector>").is_none());
        assert!(
            leer(
                "<vector android:viewportWidth=\"4\" android:viewportHeight=\"4\">\
                 <path android:pathData=\"X1\"/></vector>"
            )
            .is_none()
        );
        // Un camino roto se salta y los demas se quedan.
        let d = leer(
            "<vector android:viewportWidth=\"4\" android:viewportHeight=\"4\">\
             <path android:pathData=\"X1\"/><path android:pathData=\"M0,0 L4,4\" \
             android:strokeColor=\"#000\" android:strokeWidth=\"1\"/></vector>",
        )
        .unwrap();
        assert_eq!(d.caminos.len(), 1);
    }
}

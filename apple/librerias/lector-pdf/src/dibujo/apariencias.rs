//! **Apariencias de las anotaciones que no traen `/AP`** (ISO 32000-1, 12.5.6 y 12.7): muchos PDFs (sobre todo los
//! que salen de programas sencillos o de formularios rellenados por otro) dejan que el visor dibuje la anotación.
//! Aquí se genera un contenido de página equivalente al que pondría un visor, en el espacio de la página:
//!
//! - Square, Circle, Line (con flechas), Polygon, PolyLine, Ink: borde (`/BS`, `/Border`, `/C`), relleno (`/IC`) y
//!   opacidad (`/CA`);
//! - Highlight (multiplicando), Underline, StrikeOut y Squiggly sobre sus `/QuadPoints`;
//! - FreeText (su `/DA` y su `/Contents`), Text (el icono de nota) y Stamp (el nombre en un recuadro);
//! - Widget de formulario sin apariencia (o con `/NeedAppearances`): el **valor** del campo — texto, casilla
//!   marcada, opción elegida —, heredando `/FT`, `/V`, `/DA` y `/Q` de los padres.

use crate::documento::Documento;
use crate::objeto::{Dicc, Obj};
use crate::texto::codificaciones::texto_pdf;
use std::fmt::Write;

fn nums(doc: &Documento, o: Option<crate::documento::Val<'_>>) -> Vec<f64> {
    o.and_then(|v| v.como_lista().map(|l| l.iter().filter_map(|x| doc.resolver(x).como_num()).collect())).unwrap_or_default()
}

/// Un color de `/C` o `/IC` como operador (`rg`/`g`/`k` o en mayúsculas para el trazo). `None`: transparente.
fn color(c: &[f64], trazo: bool) -> Option<String> {
    let op = |s: &str| if trazo { s.to_uppercase() } else { s.to_string() };
    match c.len() {
        1 => Some(format!("{:.3} {}", c[0], op("g"))),
        3 => Some(format!("{:.3} {:.3} {:.3} {}", c[0], c[1], c[2], op("rg"))),
        4 => Some(format!("{:.3} {:.3} {:.3} {:.3} {}", c[0], c[1], c[2], c[3], op("k"))),
        _ => None,
    }
}

/// Lo de un campo, buscando también en sus padres (12.7.3.1: campos heredables).
fn heredado<'a>(doc: &'a Documento, d: &Dicc, k: &[u8]) -> Option<Obj> {
    let mut actual = d.clone();
    for _ in 0..16 {
        if let Some(v) = doc.get(&actual, k) {
            return Some(v.clone());
        }
        let p = doc.get(&actual, b"Parent")?.como_dicc()?.clone();
        actual = p;
    }
    None
}

fn latin1(s: &str) -> Vec<u8> {
    // A WinAnsi (lo que pinta la Helvetica sustituta); lo que no cabe, «?».
    s.chars()
        .map(|c| match c {
            '\u{20AC}' => 0x80,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            c if (c as u32) < 256 => c as u8,
            _ => b'?',
        })
        .collect()
}

fn cadena(b: &[u8]) -> String {
    let mut s = String::from("(");
    for &c in b {
        match c {
            b'(' | b')' | b'\\' => {
                s.push('\\');
                s.push(c as char);
            }
            b'\n' | b'\r' => s.push(' '),
            _ if c >= 0x80 || c < 0x20 => {
                let _ = write!(s, "\\{:03o}", c);
            }
            _ => s.push(c as char),
        }
    }
    s.push(')');
    s
}

/// Ancho aproximado de Helvetica (en milésimas de em) para ajustar y centrar.
fn ancho_helvetica(b: &[u8]) -> f64 {
    b.iter()
        .map(|&c| match c {
            b' ' => 278.0,
            b'i' | b'j' | b'l' | b'.' | b',' | b':' | b';' | b'!' | b'\'' | b'|' => 230.0,
            b'f' | b't' | b'r' | b'I' | b'(' | b')' | b'-' => 333.0,
            b'm' | b'M' | b'W' => 833.0,
            b'w' => 722.0,
            b'A'..=b'Z' => 667.0,
            _ => 556.0,
        })
        .sum()
}

/// Lee de un `/DA` el tamaño de letra y el operador de color (`0 g`, `1 0 0 rg`...).
fn de_da(da: &str) -> (f64, String) {
    let t: Vec<&str> = da.split_whitespace().collect();
    let mut tam = 0.0;
    let mut col = "0 g".to_string();
    for (i, w) in t.iter().enumerate() {
        match *w {
            "Tf" if i >= 1 => tam = t[i - 1].parse().unwrap_or(0.0),
            "g" if i >= 1 => col = format!("{} g", t[i - 1]),
            "rg" if i >= 3 => col = format!("{} {} {} rg", t[i - 3], t[i - 2], t[i - 1]),
            "k" if i >= 4 => col = format!("{} {} {} {} k", t[i - 4], t[i - 3], t[i - 2], t[i - 1]),
            _ => {}
        }
    }
    (tam, col)
}

/// Un texto de una línea dentro de `r` (alineado según `q`: 0 izq., 1 centro, 2 der.), con la Helvetica.
fn texto_en(c: &mut String, r: [f64; 4], txt: &str, tam: f64, col: &str, q: i64) {
    let b = latin1(txt);
    let alto = (r[3] - r[1]).max(1.0);
    let ancho = (r[2] - r[0]).max(1.0);
    let mut t = if tam > 0.0 { tam } else { (alto * 0.7).clamp(4.0, 12.0) };
    let w = ancho_helvetica(&b) / 1000.0;
    if tam <= 0.0 && w * t > ancho - 4.0 && w > 0.0 {
        t = ((ancho - 4.0) / w).max(4.0);
    }
    let x = match q {
        1 => r[0] + (ancho - w * t) / 2.0,
        2 => r[2] - 2.0 - w * t,
        _ => r[0] + 2.0,
    };
    let y = r[1] + (alto - t) / 2.0 + 0.22 * t;
    let _ = write!(c, "q {} {} {} {} re W n BT /Helv {:.2} Tf {} {:.2} {:.2} Td {} Tj ET Q ", r[0], r[1], ancho, alto, t, col, x, y, cadena(&b));
}

/// Varias líneas (FreeText): de arriba abajo, partidas por palabras para caber.
fn parrafo(c: &mut String, r: [f64; 4], txt: &str, tam: f64, col: &str) {
    let t = if tam > 0.0 { tam } else { 10.0 };
    let ancho = (r[2] - r[0] - 4.0).max(t);
    let mut lineas: Vec<Vec<u8>> = Vec::new();
    for parte in txt.split(['\n', '\r']) {
        let mut actual: Vec<u8> = Vec::new();
        for palabra in parte.split(' ') {
            let p = latin1(palabra);
            let prueba: Vec<u8> = if actual.is_empty() { p.clone() } else { [actual.clone(), b" ".to_vec(), p.clone()].concat() };
            if ancho_helvetica(&prueba) / 1000.0 * t > ancho && !actual.is_empty() {
                lineas.push(std::mem::take(&mut actual));
                actual = p;
            } else {
                actual = prueba;
            }
        }
        lineas.push(actual);
    }
    let _ = write!(c, "q {} {} {} {} re W n BT /Helv {:.2} Tf {} {:.2} TL {:.2} {:.2} Td ", r[0], r[1], r[2] - r[0], r[3] - r[1], t, col, t * 1.15, r[0] + 2.0, r[3] - 2.0 - t);
    for l in lineas.iter().take(200) {
        let _ = write!(c, "{} Tj T* ", cadena(l));
    }
    c.push_str("ET Q ");
}

/// La apariencia de una anotación sin `/AP` (o un widget con `/NeedAppearances`): el contenido (en el espacio de la
/// página) y sus recursos. `None` si no hay nada que pintar.
pub fn generar(doc: &Documento, d: &Dicc, acroform: Option<&Dicc>) -> Option<(Vec<u8>, Dicc)> {
    let tipo = d.nombre(b"Subtype")?.to_vec();
    let r = d.get(b"Rect").map(|o| doc.resolver(o)).and_then(|o| crate::objeto::rectangulo(&o))?;
    let r = [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])];
    let col_c = nums(doc, doc.get(d, b"C"));
    let col_ic = nums(doc, doc.get(d, b"IC"));
    let ca = doc.get(d, b"CA").and_then(|o| o.como_num()).unwrap_or(1.0).clamp(0.0, 1.0);
    // Grosor del borde: /BS /W, o el tercero de /Border, o 1.
    let bs = doc.get(d, b"BS").and_then(|o| o.como_dicc().cloned());
    let w = bs
        .as_ref()
        .and_then(|b| doc.get(b, b"W").and_then(|o| o.como_num()))
        .or_else(|| nums(doc, doc.get(d, b"Border")).get(2).copied())
        .unwrap_or(1.0)
        .clamp(0.0, 100.0);
    let guiones = bs.as_ref().filter(|b| b.nombre(b"S") == Some(b"D")).map(|b| {
        let v = nums(doc, doc.get(b, b"D"));
        if v.is_empty() {
            "[3] 0 d ".to_string()
        } else {
            format!("[{}] 0 d ", v.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "))
        }
    });
    let mut c = String::new();
    let mut rec = Dicc::default();
    let mut fuentes = Dicc::default();
    let helv = {
        let mut f = Dicc::default();
        f.poner(b"Type", Obj::Nombre(b"Font".to_vec().into()));
        f.poner(b"Subtype", Obj::Nombre(b"Type1".to_vec().into()));
        f.poner(b"BaseFont", Obj::Nombre(b"Helvetica".to_vec().into()));
        f.poner(b"Encoding", Obj::Nombre(b"WinAnsiEncoding".to_vec().into()));
        Obj::Dicc(f)
    };
    fuentes.poner(b"Helv", helv);
    let mut gs = Dicc::default();
    gs.poner(b"CA", Obj::Real(ca));
    gs.poner(b"ca", Obj::Real(ca));
    if &tipo[..] == b"Highlight" {
        gs.poner(b"BM", Obj::Nombre(b"Multiply".to_vec().into()));
    }
    let mut ext = Dicc::default();
    ext.poner(b"A", Obj::Dicc(gs));
    rec.poner(b"ExtGState", Obj::Dicc(ext));
    c.push_str("q /A gs ");
    let trazo = color(&col_c, true);
    let relleno = color(&col_ic, false);
    let cuads = || -> Vec<[f64; 8]> {
        let v = nums(doc, doc.get(d, b"QuadPoints"));
        v.chunks_exact(8).map(|q| [q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7]]).collect()
    };
    match &tipo[..] {
        b"Square" | b"Circle" => {
            if trazo.is_none() && relleno.is_none() {
                return None;
            }
            let m = w / 2.0;
            let (x0, y0, x1, y1) = (r[0] + m, r[1] + m, r[2] - m, r[3] - m);
            let _ = write!(c, "{} w {}", w, guiones.clone().unwrap_or_default());
            if let Some(t) = &trazo {
                c.push_str(t);
                c.push(' ');
            }
            if let Some(f) = &relleno {
                c.push_str(f);
                c.push(' ');
            }
            if &tipo[..] == b"Square" {
                let _ = write!(c, "{x0} {y0} {} {} re ", x1 - x0, y1 - y0);
            } else {
                // Elipse con cuatro Bézier (k = 0,5523).
                let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
                let k = 0.552_284_75;
                let _ = write!(
                    c,
                    "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c h ",
                    cx + rx, cy,
                    cx + rx, cy + k * ry, cx + k * rx, cy + ry, cx, cy + ry,
                    cx - k * rx, cy + ry, cx - rx, cy + k * ry, cx - rx, cy,
                    cx - rx, cy - k * ry, cx - k * rx, cy - ry, cx, cy - ry,
                    cx + k * rx, cy - ry, cx + rx, cy - k * ry, cx + rx, cy
                );
            }
            c.push_str(match (trazo.is_some() && w > 0.0, relleno.is_some()) {
                (true, true) => "B ",
                (true, false) => "S ",
                (false, true) => "f ",
                _ => "n ",
            });
        }
        b"Line" | b"PolyLine" | b"Polygon" | b"Ink" => {
            let t = trazo.clone().unwrap_or_else(|| "0 G".into());
            let _ = write!(c, "{} w 1 J 1 j {}{} ", w.max(0.25), guiones.clone().unwrap_or_default(), t);
            let tramos: Vec<Vec<f64>> = match &tipo[..] {
                b"Line" => vec![nums(doc, doc.get(d, b"L"))],
                b"Ink" => doc
                    .get(d, b"InkList")
                    .and_then(|o| o.como_lista().map(|l| l.to_vec()))
                    .unwrap_or_default()
                    .iter()
                    .map(|x| doc.resolver(x).como_lista().map(|l| l.iter().filter_map(|y| doc.resolver(y).como_num()).collect()).unwrap_or_default())
                    .collect(),
                _ => vec![nums(doc, doc.get(d, b"Vertices"))],
            };
            for p in tramos.iter().take(1000) {
                if p.len() < 4 {
                    continue;
                }
                let _ = write!(c, "{} {} m ", p[0], p[1]);
                for q in p[2..].chunks_exact(2).take(100_000) {
                    let _ = write!(c, "{} {} l ", q[0], q[1]);
                }
                if &tipo[..] == b"Polygon" {
                    if let Some(f) = &relleno {
                        let _ = write!(c, "h {f} B ");
                        continue;
                    }
                    c.push_str("h ");
                }
                c.push_str("S ");
            }
            // Flechas de /LE en las líneas (las abiertas y cerradas, que son las de siempre).
            if &tipo[..] == b"Line" {
                if let (Some(l), Some(le)) = (tramos.first().filter(|l| l.len() >= 4), doc.get(d, b"LE").and_then(|o| o.como_lista().map(|v| v.to_vec()))) {
                    let ang = (l[3] - l[1]).atan2(l[2] - l[0]);
                    let largo = (w * 6.0).max(6.0);
                    for (k, e) in le.iter().take(2).enumerate() {
                        let nombre = doc.resolver(e).como_nombre().map(|x| x.to_vec()).unwrap_or_default();
                        let (px, py, a) = if k == 0 { (l[0], l[1], ang + std::f64::consts::PI) } else { (l[2], l[3], ang) };
                        let (ax, ay) = (px - largo * (a - 0.45).cos(), py - largo * (a - 0.45).sin());
                        let (bx, by) = (px - largo * (a + 0.45).cos(), py - largo * (a + 0.45).sin());
                        match &nombre[..] {
                            b"OpenArrow" => {
                                let _ = write!(c, "{ax} {ay} m {px} {py} l {bx} {by} l S ");
                            }
                            b"ClosedArrow" => {
                                let _ = write!(c, "{ax} {ay} m {px} {py} l {bx} {by} l h {} b ", relleno.clone().unwrap_or_else(|| t.to_lowercase()));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        b"Highlight" => {
            let f = color(&col_c, false).unwrap_or_else(|| "1 1 0 rg".into());
            let _ = write!(c, "{f} ");
            for q in cuads() {
                let _ = write!(c, "{} {} m {} {} l {} {} l {} {} l h f ", q[0], q[1], q[2], q[3], q[6], q[7], q[4], q[5]);
            }
        }
        b"Underline" | b"StrikeOut" | b"Squiggly" => {
            let t = trazo.clone().unwrap_or_else(|| "0 G".into());
            let _ = write!(c, "{t} ");
            for q in cuads() {
                // Arriba: (x1,y1)-(x2,y2); abajo: (x3,y3)-(x4,y4) (el orden habitual de los lectores).
                let alto = ((q[1] - q[5]).abs()).max(1.0);
                let grosor = (alto / 14.0).max(0.5);
                let (bx0, by0, bx1, by1) = (q[4], q[5], q[6], q[7]);
                let _ = write!(c, "{grosor} w ");
                match &tipo[..] {
                    b"Underline" => {
                        let _ = write!(c, "{} {} m {} {} l S ", bx0, by0 + grosor, bx1, by1 + grosor);
                    }
                    b"StrikeOut" => {
                        let _ = write!(c, "{} {} m {} {} l S ", bx0, by0 + alto * 0.45, bx1, by1 + alto * 0.45);
                    }
                    _ => {
                        let paso = (alto / 6.0).max(1.0);
                        let mut x = bx0;
                        let mut arriba = false;
                        let _ = write!(c, "{} {} m ", x, by0);
                        while x < bx1 && x - bx0 < 10_000.0 {
                            x += paso;
                            arriba = !arriba;
                            let _ = write!(c, "{} {} l ", x.min(bx1), by0 + if arriba { paso } else { 0.0 });
                        }
                        c.push_str("S ");
                    }
                }
            }
        }
        b"FreeText" => {
            let da = doc.get(d, b"DA").and_then(|o| o.como_cadena().map(|s| String::from_utf8_lossy(s).into_owned())).unwrap_or_default();
            let (tam, col) = de_da(&da);
            if let Some(f) = &relleno {
                let _ = write!(c, "{f} {} {} {} {} re f ", r[0], r[1], r[2] - r[0], r[3] - r[1]);
            }
            if w > 0.0 {
                if let Some(t) = &trazo {
                    let _ = write!(c, "{w} w {t} {} {} {} {} re S ", r[0] + w / 2.0, r[1] + w / 2.0, r[2] - r[0] - w, r[3] - r[1] - w);
                }
            }
            let txt = doc.get(d, b"Contents").and_then(|o| o.como_cadena().map(texto_pdf)).unwrap_or_default();
            parrafo(&mut c, r, &txt, tam, &col);
        }
        b"Text" => {
            // El icono de una nota: un papel amarillo doblado, de 20×18 en la esquina de arriba a la izquierda.
            let f = color(&col_c, false).unwrap_or_else(|| "1 0.9 0.3 rg".into());
            let (x, y) = (r[0], r[3] - 18.0);
            let _ = write!(c, "0.5 w 0.3 G {f} {x} {y} m {} {y} l {} {} l {} {} l {x} {} l h B ", x + 20.0, x + 20.0, y + 13.0, x + 15.0, y + 18.0, y + 18.0);
            for k in 0..3 {
                let yy = y + 4.0 + 4.0 * k as f64;
                let _ = write!(c, "{} {yy} m {} {yy} l S ", x + 4.0, x + 15.0);
            }
        }
        b"Stamp" => {
            let nombre = d.nombre(b"Name").map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| "Draft".into());
            let _ = write!(c, "2 w 0.8 0.1 0.1 RG {} {} {} {} re S ", r[0] + 1.0, r[1] + 1.0, r[2] - r[0] - 2.0, r[3] - r[1] - 2.0);
            texto_en(&mut c, r, &nombre.to_uppercase(), 0.0, "0.8 0.1 0.1 rg", 1);
        }
        b"Widget" => {
            let ft = heredado(doc, d, b"FT").and_then(|o| o.como_nombre().map(|x| x.to_vec())).unwrap_or_default();
            let mk = doc.get(d, b"MK").and_then(|o| o.como_dicc().cloned());
            // Fondo y borde del /MK.
            if let Some(mk) = &mk {
                if let Some(f) = color(&nums(doc, doc.get(mk, b"BG")), false) {
                    let _ = write!(c, "{f} {} {} {} {} re f ", r[0], r[1], r[2] - r[0], r[3] - r[1]);
                }
                if let Some(t) = color(&nums(doc, doc.get(mk, b"BC")), true) {
                    if w > 0.0 {
                        let _ = write!(c, "{w} w {t} {} {} {} {} re S ", r[0] + w / 2.0, r[1] + w / 2.0, r[2] - r[0] - w, r[3] - r[1] - w);
                    }
                }
            }
            let da = heredado(doc, d, b"DA")
                .or_else(|| acroform.and_then(|a| doc.get(a, b"DA").map(|x| x.clone())))
                .and_then(|o| doc.resolver(&o).como_cadena().map(|s| String::from_utf8_lossy(s).into_owned()))
                .unwrap_or_default();
            let (tam, col) = de_da(&da);
            let q = heredado(doc, d, b"Q").and_then(|o| o.como_entero()).or_else(|| acroform.and_then(|a| doc.get(a, b"Q").and_then(|o| o.como_entero()))).unwrap_or(0);
            let v = heredado(doc, d, b"V");
            match &ft[..] {
                b"Btn" => {
                    let flags = heredado(doc, d, b"Ff").and_then(|o| o.como_entero()).unwrap_or(0);
                    if flags & (1 << 16) != 0 {
                        // Pulsador: su texto de /MK /CA, si lo hay.
                        if let Some(t) = mk.as_ref().and_then(|m| doc.get(m, b"CA")).and_then(|o| o.como_cadena().map(texto_pdf)) {
                            texto_en(&mut c, r, &t, tam, &col, 1);
                        }
                    } else {
                        // Casilla o botón de opción: marcado si /AS (o /V) no es /Off.
                        let estado = d.nombre(b"AS").map(|x| x.to_vec()).or_else(|| v.as_ref().and_then(|o| doc.resolver(o).como_nombre().map(|x| x.to_vec())));
                        if estado.as_deref().map(|e| e != b"Off").unwrap_or(false) {
                            let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                            let s = ((r[2] - r[0]).min(r[3] - r[1]) * 0.35).max(1.0);
                            if flags & (1 << 15) != 0 {
                                // Radio: un punto.
                                let k = 0.552_284_75 * s * 0.6;
                                let rr = s * 0.6;
                                let _ = write!(c, "{col} {} {cy} m {} {} {} {} {cx} {} c {} {} {} {} {} {cy} c {} {} {} {} {cx} {} c {} {} {} {} {} {cy} c f ",
                                    cx + rr, cx + rr, cy + k, cx + k, cy + rr, cy + rr, cx - k, cy + rr, cx - rr, cy + k, cx - rr,
                                    cx - rr, cy - k, cx - k, cy - rr, cy - rr, cx + k, cy - rr, cx + rr, cy - k, cx + rr);
                            } else {
                                let t = col.replace(" g", " G").replace(" rg", " RG").replace(" k", " K");
                                let _ = write!(c, "{} w 1 J 1 j {t} {} {} m {} {} l {} {} l S ", (s * 0.25).max(0.5), cx - s, cy, cx - s * 0.3, cy - s * 0.7, cx + s, cy + s * 0.8);
                            }
                        }
                    }
                }
                b"Tx" | b"Ch" => {
                    let txt = match v.as_ref().map(|o| doc.resolver(o).clone()) {
                        Some(Obj::Cadena(s)) => texto_pdf(&s),
                        Some(Obj::Lista(l)) => l.iter().filter_map(|x| doc.resolver(x).como_cadena().map(texto_pdf)).collect::<Vec<_>>().join(", "),
                        Some(Obj::Nombre(n)) => String::from_utf8_lossy(&n).into_owned(),
                        _ => String::new(),
                    };
                    if txt.is_empty() {
                        if c.len() <= "q /A gs ".len() {
                            return None;
                        }
                    } else {
                        let flags = heredado(doc, d, b"Ff").and_then(|o| o.como_entero()).unwrap_or(0);
                        let txt = if flags & (1 << 13) != 0 { "*".repeat(txt.chars().count()) } else { txt };
                        if &ft[..] == b"Tx" && flags & (1 << 12) != 0 {
                            parrafo(&mut c, r, &txt, tam, &col);
                        } else {
                            texto_en(&mut c, r, &txt, tam, &col, q);
                        }
                    }
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    c.push_str("Q");
    rec.poner(b"Font", Obj::Dicc(fuentes));
    Some((c.into_bytes(), rec))
}

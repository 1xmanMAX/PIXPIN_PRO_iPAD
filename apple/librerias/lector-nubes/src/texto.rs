//! **Nubes escritas como texto**: XYZ, ASC, PTS (Leica) y PTX (Leica, por
//! estaciones). No hay una norma: cuantas columnas traen y que son se mira en
//! las primeras lineas.

use crate::bytes::linea;
use crate::recoger::{Llega, Recoger};

/// Los numeros de una linea separados por blancos, comas o puntos y coma.
fn numeros(l: &[u8], v: &mut Vec<f64>) -> bool {
    v.clear();
    let l = String::from_utf8_lossy(l);
    for x in l.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|x| !x.is_empty()) {
        match x.parse() {
            Ok(n) => v.push(n),
            Err(_) => return false,
        }
    }
    v.len() >= 3
}

/// Que es cada columna detras de x, y, z.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Columnas {
    color: Option<usize>,
    /// De 0 a 1.
    unidad: bool,
    intensidad: Option<usize>,
}

fn mirar(b: &[u8], pts: bool) -> Columnas {
    let (mut q, mut v, mut filas) = (b, Vec::new(), Vec::<Vec<f64>>::new());
    for _ in 0..2_000 {
        if q.is_empty() || filas.len() >= 500 {
            break;
        }
        let (l, sigue) = linea(q);
        q = sigue;
        if numeros(l, &mut v) {
            filas.push(v.clone());
        }
    }
    let n = filas.iter().map(Vec::len).min().unwrap_or(0);
    // Tres columnas seguidas que son un color: enteros de 0 a 255, o de 0 a 1
    // sin ninguno negativo (tres con negativos son la normal).
    let entero = |c: usize| filas.iter().all(|f| (c..c + 3).all(|k| f[k].fract() == 0.0 && (0.0..=255.0).contains(&f[k])));
    let unidad = |c: usize| filas.iter().all(|f| (c..c + 3).all(|k| (0.0..=1.0).contains(&f[k])));
    let mut s = Columnas::default();
    // En un PTS, la intensidad va delante del color.
    let sitios: &[usize] = if pts { &[4, 3] } else { &[3, 4, 6] };
    for &c in sitios {
        if n >= c + 3 && (entero(c) || unidad(c)) {
            s.color = Some(c);
            s.unidad = !entero(c) || filas.iter().all(|f| (c..c + 3).all(|k| f[k] <= 1.0));
            break;
        }
    }
    s.intensidad = match s.color {
        Some(4) => Some(3),
        Some(3) if n == 7 => Some(6),
        None if n == 4 || (pts && n >= 4) => Some(3),
        _ => None,
    };
    s
}

fn llega(v: &[f64], c: Columnas) -> Llega {
    Llega {
        p: [v[0], v[1], v[2]],
        color: c.color.filter(|k| v.len() >= k + 3).map(|k| {
            [0, 1, 2].map(|i| (v[k + i] * if c.unidad { 255.0 } else { 1.0 }).clamp(0.0, 255.0) as u16)
        }),
        intensidad: c.intensidad.and_then(|k| v.get(k)).map(|x| *x as f32),
        clase: None,
    }
}

/// **Si un texto de puntos es un escaneo** y no el levantamiento de una
/// estacion total, que son las mismas columnas: solo numeros y, ademas, un
/// color por punto, la cuenta arriba (PTS) o muchisimos puntos sin numerar.
pub fn es_escaneo(cabeza: &[u8], pts: bool, bytes: u64) -> bool {
    let (mut q, mut v) = (cabeza, Vec::new());
    let (mut filas, mut malas, mut seguidos, mut cuenta, mut antes) = (0u32, 0u32, 0u32, false, None);
    while !q.is_empty() && filas < 500 {
        let (l, sigue) = linea(q);
        q = sigue;
        // La ultima puede estar cortada.
        if q.is_empty() && bytes > cabeza.len() as u64 {
            break;
        }
        let t = l.trim_ascii();
        if t.is_empty() || t.starts_with(b"#") || t.starts_with(b"//") {
            continue;
        }
        if numeros(t, &mut v) {
            filas += 1;
            seguidos += u32::from(antes.is_some_and(|a: f64| v[0] == a + 1.0));
            antes = Some(v[0]);
        } else if filas == 0 && t.iter().all(u8::is_ascii_digit) {
            cuenta = true;
        } else if filas == 0 && malas == 0 {
            // Un titulo.
            malas = 1;
        } else {
            return false;
        }
    }
    if filas < 2 {
        return false;
    }
    // La primera columna de uno en uno es el numero del punto; con solo tres,
    // es la X de una cuadricula.
    let numerados = v.len() > 3 && seguidos * 10 >= filas * 9;
    (pts && cuenta) || mirar(cabeza, pts).color.is_some() || (bytes > 300_000 && !numerados)
}

pub fn leer(b: &[u8], r: &mut Recoger, pts: bool) -> Result<(), String> {
    let c = mirar(b, pts);
    r.blanco = 255;
    let (mut q, mut v) = (b, Vec::new());
    while !q.is_empty() {
        let (l, sigue) = linea(q);
        q = sigue;
        // Los titulos, las cuentas y lo que no son numeros, fuera.
        if numeros(l, &mut v) {
            r.suelto(llega(&v, c));
        }
    }
    Ok(())
}

/// Un PTX: por cada estacion, columnas, filas, donde estaba el aparato y sus
/// ejes, la matriz de 4x4, y un punto por linea (0 0 0: no volvio nada).
pub fn leer_ptx(b: &[u8], r: &mut Recoger) -> Result<(), String> {
    let mut q = b;
    let mut v = Vec::new();
    r.blanco = 255;
    let mut sigue = |q: &mut &[u8]| -> Vec<f64> {
        let (l, resto) = linea(q);
        *q = resto;
        numeros(l, &mut v);
        v.clone()
    };
    while !q.is_empty() {
        let columnas = sigue(&mut q);
        let filas = sigue(&mut q);
        let (Some(c), Some(f)) = (columnas.first(), filas.first()) else { break };
        let cuantos = (c * f) as u64;
        for _ in 0..4 {
            sigue(&mut q);
        }
        let m: Vec<Vec<f64>> = (0..4).map(|_| sigue(&mut q)).collect();
        if m.iter().any(|f| f.len() < 4) {
            return Err("a una estacion del PTX le falta su matriz".into());
        }
        for _ in 0..cuantos {
            if q.is_empty() {
                break;
            }
            let p = sigue(&mut q);
            if p.len() < 3 || p[..3] == [0.0; 3] {
                continue;
            }
            // Los vectores van por filas.
            let e = |k: usize| p[0] * m[0][k] + p[1] * m[1][k] + p[2] * m[2][k] + m[3][k];
            r.suelto(Llega {
                p: [e(0), e(1), e(2)],
                color: (p.len() >= 7).then(|| [p[4], p[5], p[6]].map(|x| x.clamp(0.0, 255.0) as u16)),
                intensidad: p.get(3).map(|x| *x as f32),
                clase: None,
            });
        }
    }
    Ok(())
}

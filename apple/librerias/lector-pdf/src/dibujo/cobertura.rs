//! **La cobertura exacta de un glifo** (dic-2026, docs/rendimiento.md): qué fracción de cada píxel tapa la forma,
//! calculada por áreas, sin supermuestreo.
//!
//! Implementación propia de una idea conocida (la acumulación de áreas con signo que describen varios artículos sobre
//! rasterizadores de fuentes): el contorno se aplana en segmentos rectos; cada segmento, en cada fila de píxeles que
//! cruza, aporta a un acumulador el área (con el signo de su sentido) que deja a su derecha dentro de cada columna, y
//! la cobertura de un píxel es la suma de su fila hasta él, en valor absoluto y sin pasar de 1 (regla del no-cero).
//!
//! Es el **límite** del supersampling de caja que se usaba (máscara a 8× con tiny-skia y promedio de 8×8): la misma
//! cobertura, pero exacta y sin la cuantización a 1/4 de píxel del antialias de tiny-skia, con un coste proporcional a
//! los bordes y no al área a 64×. Solo para glifos (formas pequeñas, cerradas, regla del no-cero).

use tiny_skia::{Path, PathSegment};

/// La tolerancia del aplanado de las curvas, en píxeles del glifo: a 1/50 de píxel el error no llega a un nivel de gris.
const TOLERANCIA: f32 = 0.02;

/// La cobertura (0–255, redondeada) de `forma` transformada por `[sx, 0, 0, sy, tx, ty]` (ya en píxeles del glifo, con
/// la esquina del glifo en el origen) en un glifo de `w`×`h` píxeles, regla del no-cero.
pub fn cobertura(forma: &Path, sx: f64, sy: f64, tx: f64, ty: f64, w: u32, h: u32) -> Option<Vec<u8>> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 || !(sx.is_finite() && sy.is_finite() && tx.is_finite() && ty.is_finite()) {
        return None;
    }
    let mut a = Acumulador { w: w as usize, h: h as usize, celdas: vec![0.0; w as usize * h as usize] };
    let t = |p: tiny_skia::Point| ((p.x as f64 * sx + tx) as f32, (p.y as f64 * sy + ty) as f32);
    let mut inicio = (0.0f32, 0.0f32);
    let mut ahora = (0.0f32, 0.0f32);
    let mut abierto = false;
    for seg in forma.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                if abierto {
                    a.linea(ahora, inicio);
                }
                inicio = t(p);
                ahora = inicio;
                abierto = true;
            }
            PathSegment::LineTo(p) => {
                let q = t(p);
                a.linea(ahora, q);
                ahora = q;
            }
            PathSegment::QuadTo(p1, p2) => {
                let (c, q) = (t(p1), t(p2));
                // El error de una cuadrática partida en n tramos es |p0 − 2p1 + p2| / (4n²).
                let d = dist(ahora.0 - 2.0 * c.0 + q.0, ahora.1 - 2.0 * c.1 + q.1);
                let n = ((d / (4.0 * TOLERANCIA)).sqrt().ceil() as usize).clamp(1, 64);
                let mut prev = ahora;
                for i in 1..=n {
                    let s = i as f32 / n as f32;
                    let u = 1.0 - s;
                    let p = (u * u * ahora.0 + 2.0 * u * s * c.0 + s * s * q.0, u * u * ahora.1 + 2.0 * u * s * c.1 + s * s * q.1);
                    a.linea(prev, p);
                    prev = p;
                }
                ahora = q;
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                let (c1, c2, q) = (t(p1), t(p2), t(p3));
                // Cota del error de una cúbica en n tramos: 3·max|segundas diferencias| / (4n²).
                let d1 = dist(ahora.0 - 2.0 * c1.0 + c2.0, ahora.1 - 2.0 * c1.1 + c2.1);
                let d2 = dist(c1.0 - 2.0 * c2.0 + q.0, c1.1 - 2.0 * c2.1 + q.1);
                let n = ((3.0 * d1.max(d2) / (4.0 * TOLERANCIA)).sqrt().ceil() as usize).clamp(1, 96);
                let mut prev = ahora;
                for i in 1..=n {
                    let s = i as f32 / n as f32;
                    let u = 1.0 - s;
                    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * s, 3.0 * u * s * s, s * s * s);
                    let p = (b0 * ahora.0 + b1 * c1.0 + b2 * c2.0 + b3 * q.0, b0 * ahora.1 + b1 * c1.1 + b2 * c2.1 + b3 * q.1);
                    a.linea(prev, p);
                    prev = p;
                }
                ahora = q;
            }
            PathSegment::Close => {
                a.linea(ahora, inicio);
                ahora = inicio;
                abierto = false;
            }
        }
    }
    if abierto {
        a.linea(ahora, inicio);
    }
    Some(a.cerrar())
}

fn dist(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

struct Acumulador {
    w: usize,
    h: usize,
    /// Por cada píxel, cuánto cambia la cobertura respecto al de su izquierda.
    celdas: Vec<f32>,
}

impl Acumulador {
    /// El área (con signo) que el segmento deja a su derecha, fila a fila.
    fn linea(&mut self, p: (f32, f32), q: (f32, f32)) {
        if !(p.0.is_finite() && p.1.is_finite() && q.0.is_finite() && q.1.is_finite()) || p.1 == q.1 {
            return;
        }
        // De arriba abajo; el signo dice el sentido (el no-cero cuenta vueltas).
        let (signo, (x0, y0), (x1, y1)) = if p.1 < q.1 { (1.0f32, p, q) } else { (-1.0f32, q, p) };
        let pendiente = (x1 - x0) / (y1 - y0);
        let (ya, yb) = (y0.max(0.0), y1.min(self.h as f32));
        if ya >= yb {
            return;
        }
        let mut fila = ya.floor() as usize;
        while fila < self.h && (fila as f32) < yb {
            let (f0, f1) = (ya.max(fila as f32), yb.min(fila as f32 + 1.0));
            if f1 > f0 {
                let (xa, xb) = (x0 + (f0 - y0) * pendiente, x0 + (f1 - y0) * pendiente);
                self.tramo(fila, xa, xb, (f1 - f0) * signo);
            }
            fila += 1;
        }
    }

    /// Un tramo dentro de una fila: de `xa` a `xb` (en cualquier orden) con altura `d` (con signo). La cobertura de la
    /// columna c es el área de la franja a la derecha del tramo dentro de [c, c+1]: F(c+1) − F(c), con F(t) el área entre
    /// el tramo y la vertical x = t (cero a la izquierda del tramo).
    fn tramo(&mut self, fila: usize, xa: f32, xb: f32, d: f32) {
        let (l, r) = if xa <= xb { (xa, xb) } else { (xb, xa) };
        let base = fila * self.w;
        let ancho = r - l;
        let f = |t: f32| -> f32 {
            if t <= l {
                0.0
            } else if t >= r {
                t - (l + r) * 0.5
            } else {
                (t - l) * (t - l) / (2.0 * ancho)
            }
        };
        let c0 = l.floor();
        let c1 = r.floor();
        // Columnas a la izquierda de la tesela: lo suyo se acumula en la 0 (la suma de la fila llega igual).
        let mut previa = 0.0f32;
        let mut c = c0;
        while c <= c1 + 1.0 {
            let cov = if c > c1 { 1.0 } else { f(c + 1.0) - f(c) };
            let delta = (cov - previa) * d;
            previa = cov;
            let col = if c < 0.0 { 0 } else { c as usize };
            if col < self.w {
                self.celdas[base + col] += delta;
            } else {
                break;
            }
            c += 1.0;
        }
    }

    fn cerrar(self) -> Vec<u8> {
        let mut out = vec![0u8; self.w * self.h];
        for (fila, salida) in self.celdas.chunks_exact(self.w).zip(out.chunks_exact_mut(self.w)) {
            let mut s = 0.0f32;
            for (v, o) in fila.iter().zip(salida.iter_mut()) {
                s += v;
                *o = (s.abs().min(1.0) * 255.0 + 0.5) as u8;
            }
        }
        out
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

    fn suma(v: &[u8]) -> f64 {
        v.iter().map(|&x| x as f64 / 255.0).sum()
    }

    #[test]
    fn un_cuadrado_a_medio_pixel() {
        // De (0,5, 0,5) a (2,5, 2,5): las esquinas a 1/4, los bordes a 1/2 y el centro entero.
        let p = PathBuilder::from_rect(tiny_skia::Rect::from_ltrb(0.5, 0.5, 2.5, 2.5).unwrap());
        let c = cobertura(&p, 1.0, 1.0, 0.0, 0.0, 3, 3).unwrap();
        assert_eq!(c, vec![64, 128, 64, 128, 255, 128, 64, 128, 64]);
    }

    #[test]
    fn el_area_de_un_circulo() {
        let p = PathBuilder::from_circle(10.0, 10.0, 7.3).unwrap();
        let c = cobertura(&p, 1.0, 1.0, 0.0, 0.0, 20, 20).unwrap();
        let area = std::f64::consts::PI * 7.3 * 7.3;
        assert!((suma(&c) - area).abs() < 0.3, "{} contra {area}", suma(&c));
        // Y en ambos sentidos del contorno (el no-cero no depende de él).
        let mut pb = PathBuilder::new();
        pb.push_circle(10.0, 10.0, 7.3);
        let inv = pb.finish().unwrap().transform(Transform::from_row(-1.0, 0.0, 0.0, 1.0, 20.0, 0.0)).unwrap();
        let c2 = cobertura(&inv, 1.0, 1.0, 0.0, 0.0, 20, 20).unwrap();
        assert!((suma(&c2) - area).abs() < 0.3);
    }

    #[test]
    fn agujeros_y_solapes_con_el_no_cero() {
        // Un anillo (el de dentro al revés) y dos cuadrados solapados en el mismo sentido.
        let mut pb = PathBuilder::new();
        pb.push_rect(tiny_skia::Rect::from_ltrb(1.0, 1.0, 9.0, 9.0).unwrap());
        pb.move_to(3.0, 3.0);
        pb.line_to(3.0, 7.0);
        pb.line_to(7.0, 7.0);
        pb.line_to(7.0, 3.0);
        pb.close();
        let anillo = pb.finish().unwrap();
        let c = cobertura(&anillo, 1.0, 1.0, 0.0, 0.0, 10, 10).unwrap();
        assert!((suma(&c) - 48.0).abs() < 0.01);
        assert_eq!(c[5 * 10 + 5], 0);
        let mut pb = PathBuilder::new();
        pb.push_rect(tiny_skia::Rect::from_ltrb(1.0, 1.0, 6.0, 6.0).unwrap());
        pb.push_rect(tiny_skia::Rect::from_ltrb(3.0, 3.0, 8.0, 8.0).unwrap());
        let dos = pb.finish().unwrap();
        let c = cobertura(&dos, 1.0, 1.0, 0.0, 0.0, 10, 10).unwrap();
        assert!((suma(&c) - (25.0 + 25.0 - 9.0)).abs() < 0.01);
    }

    #[test]
    fn lo_que_se_sale_se_recorta() {
        let p = PathBuilder::from_rect(tiny_skia::Rect::from_ltrb(-3.0, -2.0, 2.5, 20.0).unwrap());
        let c = cobertura(&p, 1.0, 1.0, 0.0, 0.0, 4, 4).unwrap();
        for fila in c.chunks(4) {
            assert_eq!(fila, &[255, 255, 128, 0]);
        }
    }

    /// Lo mismo que el supermuestreo a 16× con tiny-skia (que tiende a esto), con letras de verdad (las sustitutas).
    #[test]
    fn como_el_supermuestreo_fino() {
        let mut az = 12345u64;
        let mut peor = 0u8;
        let mut media = (0.0f64, 0usize);
        for k in 0..60 {
            az = az.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut pb = PathBuilder::new();
            // Una «letra» con curvas: una elipse girada y un trazo cúbico cerrado.
            let (cx, cy) = (7.0 + (az >> 40) as f32 % 3.0 / 3.0, 8.0 + (az >> 20) as f32 % 5.0 / 5.0);
            pb.move_to(cx - 5.0, cy);
            pb.cubic_to(cx - 5.0, cy - 6.0, cx + 4.0, cy - 7.0, cx + 5.0, cy - 1.0);
            pb.quad_to(cx + 6.0, cy + 6.0, cx, cy + 6.5);
            pb.cubic_to(cx - 3.0, cy + 6.0, cx - 6.0, cy + 3.0, cx - 5.0, cy);
            pb.close();
            pb.push_circle(cx, cy, 2.0 + k as f32 % 3.0 * 0.4);
            let p = pb.finish().unwrap();
            let c = cobertura(&p, 1.0, 1.0, 0.0, 0.0, 16, 18).unwrap();
            let s = 16u32;
            let mut m = Mask::new(16 * s, 18 * s).unwrap();
            m.fill_path(&p, FillRule::Winding, true, Transform::from_scale(s as f32, s as f32));
            for y in 0..18usize {
                for x in 0..16usize {
                    let mut t = 0u32;
                    for yy in 0..s as usize {
                        for xx in 0..s as usize {
                            t += m.data()[(y * s as usize + yy) * 16 * s as usize + x * s as usize + xx] as u32;
                        }
                    }
                    let r = ((t + s * s / 2) / (s * s)) as u8;
                    let dd = r.abs_diff(c[y * 16 + x]);
                    peor = peor.max(dd);
                    media.0 += dd as f64;
                    media.1 += 1;
                }
            }
        }
        let media = media.0 / media.1 as f64;
        assert!(peor <= 6 && media < 0.5, "peor {peor}, media {media}");
    }
}

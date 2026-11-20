//! **El recorte de una ventana grafica** (18-nov-2026): lo del modelo que se ve por una ventana de
//! una presentacion queda dentro de su marco (un rectangulo, o el contorno que la recorta: una
//! polilinea, un circulo...). Se recorta en el plano, al ponerlo en el [`crate::modelo::Constructor`]:
//! la tarjeta dibuja lo de siempre y todo lo del visor (medir, imprimir, anotar) sigue igual.
//!
//! - Las rayas se cortan en los bordes y se quedan los trozos de dentro.
//! - Los rellenos (triangulos, el contorno de un sombreado con patron, que su patron lo pinta la
//!   tarjeta pixel a pixel dentro de el) se recortan contra trozos convexos del marco (el mismo,
//!   si es convexo; si no, sus triangulos).
//! - Los arcos y circulos siguen exactos: se parten por donde cruzan el borde.
//! - Las letras enteras dentro se quedan como letras; las que quedan a caballo pasan a rayas o
//!   rellenos (su malla, llevada al plano) y se recortan como ellos.

/// Un contorno cerrado que recorta.
#[derive(Debug, Clone)]
pub struct Recorte {
    /// Sus puntos, sin repetir el primero al final, en sentido contrario al reloj.
    puntos: Vec<[f64; 2]>,
    /// `[x0, y0, x1, y1]`.
    caja: [f64; 4],
    /// Trozos convexos (en sentido contrario al reloj) que juntos son el contorno.
    convexos: Vec<Vec<[f64; 2]>>,
}

/// Donde cae una letra respecto al recorte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letra {
    Dentro,
    Fuera,
    ACaballo,
}

/// Triangulos sueltos (cada tres puntos, uno) de una malla con indices.
pub fn de_indices(puntos: &[[f64; 2]], indices: &[u32]) -> Vec<[f64; 2]> {
    let mut v = Vec::with_capacity(indices.len());
    for t in indices.chunks_exact(3) {
        if let (Some(a), Some(b), Some(c)) = (
            puntos.get(t[0] as usize),
            puntos.get(t[1] as usize),
            puntos.get(t[2] as usize),
        ) {
            v.extend_from_slice(&[*a, *b, *c]);
        }
    }
    v
}

fn area2(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

fn cruz(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn es_convexo(p: &[[f64; 2]]) -> bool {
    let n = p.len();
    (0..n).all(|i| {
        cruz(p[i], p[(i + 1) % n], p[(i + 2) % n]) >= -1e-12 * (1.0 + p[i][0].abs() + p[i][1].abs())
    })
}

/// Triangula un poligono simple en sentido contrario al reloj (orejas).
fn orejas(p: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    let mut vueltas = 0;
    while idx.len() > 3 && vueltas < 4 * p.len() * p.len() + 16 {
        vueltas += 1;
        let n = idx.len();
        let mut cortada = false;
        for i in 0..n {
            let (a, b, c) = (p[idx[(i + n - 1) % n]], p[idx[i]], p[idx[(i + 1) % n]]);
            if cruz(a, b, c) <= 0.0 {
                continue;
            }
            let dentro = idx.iter().any(|&k| {
                let q = p[k];
                q != a
                    && q != b
                    && q != c
                    && cruz(a, b, q) >= 0.0
                    && cruz(b, c, q) >= 0.0
                    && cruz(c, a, q) >= 0.0
            });
            if dentro {
                continue;
            }
            out.push(vec![a, b, c]);
            idx.remove(i);
            cortada = true;
            break;
        }
        if !cortada {
            break;
        }
    }
    if idx.len() == 3 {
        out.push(idx.iter().map(|&k| p[k]).collect());
    }
    out
}

/// `sujeto` recortado por el convexo `c` (Sutherland-Hodgman).
fn recortar_convexo(sujeto: &[[f64; 2]], c: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = sujeto.to_vec();
    let n = c.len();
    for i in 0..n {
        if out.is_empty() {
            break;
        }
        let (a, b) = (c[i], c[(i + 1) % n]);
        let entrada = std::mem::take(&mut out);
        let m = entrada.len();
        for j in 0..m {
            let (p, q) = (entrada[j], entrada[(j + 1) % m]);
            let (dp, dq) = (cruz(a, b, p), cruz(a, b, q));
            if dp >= 0.0 {
                out.push(p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let t = dp / (dp - dq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
    }
    out
}

impl Recorte {
    /// El recorte de un contorno (abierto o con el primero repetido al final). Null si no encierra nada.
    pub fn nuevo(contorno: &[[f64; 2]]) -> Option<Recorte> {
        let mut p: Vec<[f64; 2]> = contorno
            .iter()
            .copied()
            .filter(|q| q[0].is_finite() && q[1].is_finite())
            .collect();
        p.dedup();
        if p.len() > 1 && p.first() == p.last() {
            p.pop();
        }
        if p.len() < 3 {
            return None;
        }
        let a = area2(&p);
        if !(a.abs() > 0.0) {
            return None;
        }
        if a < 0.0 {
            p.reverse();
        }
        let mut caja = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in &p {
            caja = [
                caja[0].min(q[0]),
                caja[1].min(q[1]),
                caja[2].max(q[0]),
                caja[3].max(q[1]),
            ];
        }
        let convexos = if es_convexo(&p) {
            vec![p.clone()]
        } else {
            orejas(&p)
        };
        if convexos.is_empty() {
            return None;
        }
        Some(Recorte {
            puntos: p,
            caja,
            convexos,
        })
    }

    /// Un rectangulo.
    pub fn rectangulo(x0: f64, y0: f64, x1: f64, y1: f64) -> Option<Recorte> {
        Recorte::nuevo(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
    }

    pub fn caja(&self) -> [f64; 4] {
        self.caja
    }

    pub fn puntos(&self) -> &[[f64; 2]] {
        &self.puntos
    }

    /// Si `p` esta dentro (par-impar).
    pub fn dentro(&self, p: [f64; 2]) -> bool {
        if p[0] < self.caja[0] || p[0] > self.caja[2] || p[1] < self.caja[1] || p[1] > self.caja[3]
        {
            return false;
        }
        let n = self.puntos.len();
        let mut d = false;
        for i in 0..n {
            let (a, b) = (self.puntos[i], self.puntos[(i + n - 1) % n]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                d = !d;
            }
        }
        d
    }

    fn fuera_de_la_caja(&self, c: [f64; 4]) -> bool {
        c[0] > self.caja[2] || c[2] < self.caja[0] || c[1] > self.caja[3] || c[3] < self.caja[1]
    }

    /// Donde el tramo `a`-`b` cruza el borde (fracciones de 0 a 1).
    fn cortes(&self, a: [f64; 2], b: [f64; 2], t: &mut Vec<f64>) {
        let n = self.puntos.len();
        let d = [b[0] - a[0], b[1] - a[1]];
        for i in 0..n {
            let (p, q) = (self.puntos[i], self.puntos[(i + 1) % n]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let den = d[0] * e[1] - d[1] * e[0];
            if den.abs() < 1e-300 {
                continue;
            }
            let w = [p[0] - a[0], p[1] - a[1]];
            let s = (w[0] * e[1] - w[1] * e[0]) / den;
            let u = (w[0] * d[1] - w[1] * d[0]) / den;
            if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&u) {
                t.push(s);
            }
        }
    }

    /// Los trozos de la polilinea `pts` que caen dentro.
    pub fn rayas(&self, pts: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
        let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in pts {
            c = [
                c[0].min(q[0]),
                c[1].min(q[1]),
                c[2].max(q[0]),
                c[3].max(q[1]),
            ];
        }
        if self.fuera_de_la_caja(c) {
            return Vec::new();
        }
        let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
        let mut actual: Vec<[f64; 2]> = Vec::new();
        let mut t = Vec::new();
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            t.clear();
            t.push(0.0);
            t.push(1.0);
            self.cortes(a, b, &mut t);
            t.sort_by(f64::total_cmp);
            t.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
            let en = |s: f64| [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            for k in t.windows(2) {
                let (s0, s1) = (k[0], k[1]);
                if self.dentro(en((s0 + s1) / 2.0)) {
                    let p0 = en(s0);
                    if actual.last() != Some(&p0) {
                        if actual.len() >= 2 {
                            out.push(std::mem::take(&mut actual));
                        }
                        actual.clear();
                        actual.push(p0);
                    }
                    actual.push(en(s1));
                } else if !actual.is_empty() {
                    if actual.len() >= 2 {
                        out.push(std::mem::take(&mut actual));
                    }
                    actual.clear();
                }
            }
        }
        if actual.len() >= 2 {
            out.push(actual);
        }
        out
    }

    /// Los triangulos sueltos `pts` (cada tres, uno) recortados, otra vez como triangulos sueltos.
    pub fn triangulos(&self, pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        for t in pts.chunks_exact(3) {
            let c = [
                t[0][0].min(t[1][0]).min(t[2][0]),
                t[0][1].min(t[1][1]).min(t[2][1]),
                t[0][0].max(t[1][0]).max(t[2][0]),
                t[0][1].max(t[1][1]).max(t[2][1]),
            ];
            if self.fuera_de_la_caja(c) {
                continue;
            }
            // Contrario al reloj, como los trozos.
            let tri: Vec<[f64; 2]> = if cruz(t[0], t[1], t[2]) < 0.0 {
                vec![t[0], t[2], t[1]]
            } else {
                t.to_vec()
            };
            for k in &self.convexos {
                let p = recortar_convexo(&tri, k);
                for i in 1..p.len().saturating_sub(1) {
                    out.extend_from_slice(&[p[0], p[i], p[i + 1]]);
                }
            }
        }
        out
    }

    /// Los trozos de dentro del arco de `centro` y `radio` que empieza en `inicio` y barre `barrido`
    /// (radianes, contra reloj): pares (inicio, barrido).
    pub fn arcos(
        &self,
        centro: [f64; 2],
        radio: f64,
        inicio: f64,
        barrido: f64,
    ) -> Vec<(f64, f64)> {
        let c = [
            centro[0] - radio,
            centro[1] - radio,
            centro[0] + radio,
            centro[1] + radio,
        ];
        if self.fuera_de_la_caja(c) {
            return Vec::new();
        }
        let tau = std::f64::consts::TAU;
        let mut t = vec![0.0, barrido];
        let n = self.puntos.len();
        for i in 0..n {
            let (p, q) = (self.puntos[i], self.puntos[(i + 1) % n]);
            let d = [q[0] - p[0], q[1] - p[1]];
            let f = [p[0] - centro[0], p[1] - centro[1]];
            let a = d[0] * d[0] + d[1] * d[1];
            if a <= 0.0 {
                continue;
            }
            let b = 2.0 * (f[0] * d[0] + f[1] * d[1]);
            let cc = f[0] * f[0] + f[1] * f[1] - radio * radio;
            let disc = b * b - 4.0 * a * cc;
            if disc < 0.0 {
                continue;
            }
            let r = disc.sqrt();
            for s in [(-b - r) / (2.0 * a), (-b + r) / (2.0 * a)] {
                if (0.0..=1.0).contains(&s) {
                    let x = [f[0] + d[0] * s, f[1] + d[1] * s];
                    let ang = (x[1].atan2(x[0]) - inicio).rem_euclid(tau);
                    if ang > 0.0 && ang < barrido {
                        t.push(ang);
                    }
                }
            }
        }
        t.sort_by(f64::total_cmp);
        t.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
        let mut out: Vec<(f64, f64)> = Vec::new();
        for k in t.windows(2) {
            let medio = inicio + (k[0] + k[1]) / 2.0;
            if self.dentro([
                centro[0] + radio * medio.cos(),
                centro[1] + radio * medio.sin(),
            ]) {
                match out.last_mut() {
                    Some(u) if (u.0 + u.1 - (inicio + k[0])).abs() < 1e-12 => u.1 += k[1] - k[0],
                    _ => out.push((inicio + k[0], k[1] - k[0])),
                }
            }
        }
        // Un circulo entero cortado: el ultimo trozo y el primero son uno.
        if out.len() >= 2 && (barrido - tau).abs() < 1e-9 {
            let (u0, u1) = (out[0], out[out.len() - 1]);
            if (u1.0 + u1.1 - (u0.0 + tau)).abs() < 1e-9 {
                out[0] = (u1.0, u1.1 + u0.1);
                out.pop();
            }
        }
        out
    }

    /// Donde cae la letra puesta en `pos` con la matriz `m` (de em al plano): su em, de -0,25 a 1.
    pub fn letra(&self, pos: [f64; 2], m: [f64; 4]) -> Letra {
        let esquinas: Vec<[f64; 2]> = [(0.0, -0.25), (1.0, -0.25), (1.0, 1.0), (0.0, 1.0)]
            .iter()
            .map(|&(x, y)| [pos[0] + m[0] * x + m[1] * y, pos[1] + m[2] * x + m[3] * y])
            .collect();
        let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in &esquinas {
            c = [
                c[0].min(q[0]),
                c[1].min(q[1]),
                c[2].max(q[0]),
                c[3].max(q[1]),
            ];
        }
        if self.fuera_de_la_caja(c) {
            return Letra::Fuera;
        }
        let dentro = esquinas.iter().filter(|q| self.dentro(**q)).count();
        // Que ningun borde la cruce: ninguna esquina del recorte dentro de su caja y ningun lado de
        // la letra cortado.
        let cruza = (0..4).any(|i| {
            let mut t = Vec::new();
            self.cortes(esquinas[i], esquinas[(i + 1) % 4], &mut t);
            !t.is_empty()
        });
        if dentro == 4 && !cruza {
            Letra::Dentro
        } else if dentro == 0
            && !cruza
            && !self
                .puntos
                .iter()
                .any(|p| p[0] >= c[0] && p[0] <= c[2] && p[1] >= c[1] && p[1] <= c[3])
        {
            Letra::Fuera
        } else {
            Letra::ACaballo
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn una_raya_que_cruza_el_rectangulo_se_queda_con_lo_de_dentro() {
        let r = Recorte::rectangulo(0.0, 0.0, 10.0, 10.0).unwrap();
        let t = r.rayas(&[[-5.0, 5.0], [15.0, 5.0]]);
        assert_eq!(t.len(), 1);
        assert!(cerca(t[0][0][0], 0.0) && cerca(t[0][1][0], 10.0));
        assert!(r.rayas(&[[-5.0, -5.0], [-1.0, -1.0]]).is_empty());
        // Entra, sale y vuelve a entrar: dos trozos.
        let t = r.rayas(&[[5.0, 5.0], [5.0, 15.0], [7.0, 15.0], [7.0, 5.0]]);
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn un_contorno_en_l_recorta_rayas_y_rellenos() {
        // Una L: el cuadrado de 10 sin su cuarto de arriba a la derecha.
        let r = Recorte::nuevo(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 5.0],
            [5.0, 5.0],
            [5.0, 10.0],
            [0.0, 10.0],
        ])
        .unwrap();
        assert!(r.dentro([2.0, 8.0]) && !r.dentro([8.0, 8.0]));
        // La diagonal entra en el hueco y vuelve a salir.
        let t = r.rayas(&[[0.0, 7.5], [10.0, 7.5]]);
        assert_eq!(t.len(), 1);
        assert!(cerca(t[0][1][0], 5.0));
        // Un cuadrado relleno que lo tapa todo: queda el area de la L (75).
        let tri = r.triangulos(&[
            [-1.0, -1.0],
            [11.0, -1.0],
            [11.0, 11.0],
            [-1.0, -1.0],
            [11.0, 11.0],
            [-1.0, 11.0],
        ]);
        let area: f64 = tri
            .chunks_exact(3)
            .map(|t| cruz(t[0], t[1], t[2]).abs() / 2.0)
            .sum();
        assert!(cerca(area, 75.0), "{area}");
    }

    #[test]
    fn un_circulo_que_se_sale_queda_partido_en_arcos_exactos() {
        let r = Recorte::rectangulo(0.0, 0.0, 10.0, 10.0).unwrap();
        // Centrado en la esquina: solo su cuarto de dentro (de 0 a 90 grados).
        let a = r.arcos([0.0, 0.0], 5.0, 0.0, std::f64::consts::TAU);
        assert_eq!(a.len(), 1);
        assert!(
            cerca(a[0].0.rem_euclid(std::f64::consts::TAU), 0.0)
                && cerca(a[0].1, std::f64::consts::FRAC_PI_2),
            "{a:?}"
        );
        // Entero dentro: igual.
        assert_eq!(r.arcos([5.0, 5.0], 2.0, 1.0, 3.0), vec![(1.0, 3.0)]);
        // Centrado en el lado de abajo: la mitad de arriba, aunque empiece en 270 grados.
        let a = r.arcos(
            [5.0, 0.0],
            3.0,
            1.5 * std::f64::consts::PI,
            std::f64::consts::TAU,
        );
        assert_eq!(a.len(), 1);
        assert!(cerca(a[0].1, std::f64::consts::PI), "{a:?}");
    }

    #[test]
    fn las_letras_se_quedan_se_van_o_quedan_a_caballo() {
        let r = Recorte::rectangulo(0.0, 0.0, 10.0, 10.0).unwrap();
        assert_eq!(r.letra([2.0, 2.0], [1.0, 0.0, 0.0, 1.0]), Letra::Dentro);
        assert_eq!(r.letra([20.0, 2.0], [1.0, 0.0, 0.0, 1.0]), Letra::Fuera);
        assert_eq!(r.letra([9.5, 2.0], [1.0, 0.0, 0.0, 1.0]), Letra::ACaballo);
    }
}

//! Triangular un poligono plano con huecos: los huecos se unen al contorno
//! con un puente al vertice visible mas cercano por la derecha y luego se
//! cortan «orejas» (triangulos convexos sin otro vertice dentro). Siempre
//! termina: si no encuentra oreja (poligono degenerado) corta la que tenga.

use super::mat::V2;
use geometria_comun::orejas::{area2, dentro_o_borde, por_reflejos};

/// Mas vertices que esto en un solo poligono: abanico (raro y feo, pero no
/// se cuelga con un archivo hostil).
const MAXIMO_VERTICES: usize = 20_000;

fn area_firmada(p: &[V2], idx: &[u32]) -> f64 {
    let mut s = 0.0;
    for k in 0..idx.len() {
        let a = p[idx[k] as usize];
        let b = p[idx[(k + 1) % idx.len()] as usize];
        s += a[0] * b[1] - b[0] * a[1];
    }
    s * 0.5
}

/// Quita repetidos seguidos (y el cierre repetido).
fn limpiar(p: &[V2], idx: Vec<u32>, eps2: f64) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(idx.len());
    for i in idx {
        let q = p[i as usize];
        if !(q[0].is_finite() && q[1].is_finite()) {
            continue;
        }
        if let Some(&u) = out.last() {
            let a = p[u as usize];
            if (a[0] - q[0]).powi(2) + (a[1] - q[1]).powi(2) <= eps2 {
                continue;
            }
        }
        out.push(i);
    }
    while out.len() > 1 {
        let a = p[out[0] as usize];
        let b = p[*out.last().unwrap_or(&0) as usize];
        if (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) <= eps2 {
            out.pop();
        } else {
            break;
        }
    }
    out
}

/// Triangula. `puntos` son todos los vertices; `contorno` y cada hueco son
/// listas de indices en `puntos`. Devuelve triangulos en sentido antihorario.
pub fn triangular_indices(puntos: &[V2], contorno: &[u32], huecos: &[Vec<u32>]) -> Vec<[u32; 3]> {
    let (mut minx, mut miny, mut maxx, mut maxy) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &i in contorno {
        if let Some(q) = puntos.get(i as usize) {
            minx = minx.min(q[0]);
            miny = miny.min(q[1]);
            maxx = maxx.max(q[0]);
            maxy = maxy.max(q[1]);
        }
    }
    if contorno.iter().any(|&i| i as usize >= puntos.len())
        || huecos.iter().flatten().any(|&i| i as usize >= puntos.len())
    {
        return Vec::new();
    }
    let diag2 = (maxx - minx).powi(2) + (maxy - miny).powi(2);
    if !(diag2.is_finite() && diag2 > 0.0) {
        return Vec::new();
    }
    let eps2 = diag2 * 1e-20;
    let eps_area = diag2 * 1e-14;
    let mut exterior = limpiar(puntos, contorno.to_vec(), eps2);
    if exterior.len() < 3 {
        return Vec::new();
    }
    if area_firmada(puntos, &exterior) < 0.0 {
        exterior.reverse();
    }
    // Atajos: triangulo y cuadrilatero convexo sin huecos.
    if huecos.is_empty() {
        if exterior.len() == 3 {
            let q = |k: usize| puntos[exterior[k] as usize];
            if area2(q(0), q(1), q(2)) <= eps_area {
                return Vec::new();
            }
            return vec![[exterior[0], exterior[1], exterior[2]]];
        }
        if exterior.len() == 4 {
            let q = |k: usize| puntos[exterior[k] as usize];
            let convexo = (0..4).all(|k| area2(q(k), q((k + 1) % 4), q((k + 2) % 4)) > eps_area);
            if convexo {
                return vec![
                    [exterior[0], exterior[1], exterior[2]],
                    [exterior[0], exterior[2], exterior[3]],
                ];
            }
        }
    }
    let mut anillos: Vec<Vec<u32>> = huecos
        .iter()
        .map(|h| limpiar(puntos, h.clone(), eps2))
        .filter(|h| h.len() >= 3)
        .map(|mut h| {
            if area_firmada(puntos, &h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();
    let total = exterior.len() + anillos.iter().map(Vec::len).sum::<usize>();
    if total > MAXIMO_VERTICES {
        return abanico(&exterior);
    }
    // Los huecos de derecha a izquierda.
    anillos.sort_by(|a, b| {
        let mx = |h: &Vec<u32>| {
            h.iter()
                .map(|&i| puntos[i as usize][0])
                .fold(f64::MIN, f64::max)
        };
        mx(b).total_cmp(&mx(a))
    });
    let mut poli = exterior;
    for h in anillos {
        poli = puente(puntos, poli, &h);
    }
    por_reflejos(puntos, &poli, eps_area)
}

fn abanico(p: &[u32]) -> Vec<[u32; 3]> {
    (1..p.len().saturating_sub(1))
        .map(|k| [p[0], p[k], p[k + 1]])
        .collect()
}

/// Une el hueco `h` (horario) al poligono `poli` (antihorario).
fn puente(p: &[V2], poli: Vec<u32>, h: &[u32]) -> Vec<u32> {
    // El vertice del hueco mas a la derecha.
    let (km, m) = h.iter().enumerate().map(|(k, &i)| (k, p[i as usize])).fold(
        (0, [f64::MIN, 0.0]),
        |a, b| if b.1[0] > a.1[0] { b } else { a },
    );
    // La arista del poligono que corta el rayo hacia +x mas cerca.
    let n = poli.len();
    let mut mejor: Option<(f64, usize)> = None;
    for k in 0..n {
        let a = p[poli[k] as usize];
        let b = p[poli[(k + 1) % n] as usize];
        if (a[1] > m[1]) == (b[1] > m[1]) {
            continue;
        }
        let t = (m[1] - a[1]) / (b[1] - a[1]);
        let x = a[0] + t * (b[0] - a[0]);
        if x >= m[0] && mejor.is_none_or(|(bx, _)| x < bx) {
            mejor = Some((x, k));
        }
    }
    let destino = match mejor {
        Some((x, k)) => {
            let ia = k;
            let ib = (k + 1) % n;
            let pk = if p[poli[ia] as usize][0] > p[poli[ib] as usize][0] {
                ia
            } else {
                ib
            };
            let pp = p[poli[pk] as usize];
            let i_pt = [x, m[1]];
            // Si un vertice reflejo cae en el triangulo (M, I, P), se elige el de
            // menor angulo con +x.
            let mut elegido = pk;
            let mut mejor_ang = f64::MAX;
            for k in 0..n {
                if k == pk {
                    continue;
                }
                let q = p[poli[k] as usize];
                let prev = p[poli[(k + n - 1) % n] as usize];
                let next = p[poli[(k + 1) % n] as usize];
                let reflejo = area2(prev, q, next) <= 0.0;
                if !reflejo || !dentro_o_borde(m, i_pt, pp, q) {
                    continue;
                }
                let dx = q[0] - m[0];
                let dy = (q[1] - m[1]).abs();
                if dx <= 0.0 {
                    continue;
                }
                let ang = dy / dx;
                if ang < mejor_ang {
                    mejor_ang = ang;
                    elegido = k;
                }
            }
            elegido
        }
        None => {
            // Hueco fuera del contorno o datos raros: el vertice mas cercano.
            (0..n)
                .min_by(|&a, &b| {
                    let d = |k: usize| {
                        let q = p[poli[k] as usize];
                        (q[0] - m[0]).powi(2) + (q[1] - m[1]).powi(2)
                    };
                    d(a).total_cmp(&d(b))
                })
                .unwrap_or(0)
        }
    };
    let mut out = Vec::with_capacity(poli.len() + h.len() + 2);
    out.extend_from_slice(&poli[..=destino]);
    for k in 0..=h.len() {
        out.push(h[(km + k) % h.len()]);
    }
    out.push(poli[destino]);
    out.extend_from_slice(&poli[destino + 1..]);
    out
}

/// Atajo: un contorno y sus huecos como listas de puntos.
pub fn triangular(contorno: &[V2], huecos: &[Vec<V2>]) -> (Vec<V2>, Vec<[u32; 3]>) {
    let mut puntos = contorno.to_vec();
    let ext: Vec<u32> = (0..contorno.len() as u32).collect();
    let mut hs = Vec::new();
    for h in huecos {
        let ini = puntos.len() as u32;
        puntos.extend_from_slice(h);
        hs.push((ini..ini + h.len() as u32).collect());
    }
    let t = triangular_indices(&puntos, &ext, &hs);
    (puntos, t)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn area_t(p: &[V2], t: &[[u32; 3]]) -> f64 {
        t.iter()
            .map(|t| area2(p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]) * 0.5)
            .sum()
    }

    #[test]
    fn cuadrado_con_hueco() {
        let ext = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let hueco = vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [3.0, 7.0]];
        let (p, t) = triangular(&ext, &[hueco]);
        assert_eq!(t.len(), 8);
        assert!((area_t(&p, &t) - 84.0).abs() < 1e-9);
    }

    #[test]
    fn concavo_en_l_y_sentido_horario() {
        let l = [
            [0.0, 0.0],
            [0.0, 4.0],
            [1.0, 4.0],
            [1.0, 1.0],
            [3.0, 1.0],
            [3.0, 0.0],
        ];
        let (p, t) = triangular(&l, &[]);
        assert_eq!(t.len(), 4);
        assert!((area_t(&p, &t) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn dos_huecos_y_circulo() {
        let n = 64;
        let c: Vec<V2> = (0..n)
            .map(|k| {
                let a = k as f64 / n as f64 * std::f64::consts::TAU;
                [10.0 * a.cos(), 10.0 * a.sin()]
            })
            .collect();
        let h1 = vec![[-5.0, -1.0], [-3.0, -1.0], [-3.0, 1.0], [-5.0, 1.0]];
        let h2 = vec![[3.0, -1.0], [5.0, -1.0], [5.0, 1.0], [3.0, 1.0]];
        let (p, t) = triangular(&c, &[h1, h2]);
        assert_eq!(t.len(), n - 2 + 2 * 4);
        let area_c = 0.5 * n as f64 * 100.0 * (std::f64::consts::TAU / n as f64).sin();
        assert!((area_t(&p, &t) - (area_c - 8.0)).abs() < 1e-6);
    }

    #[test]
    fn degenerados_no_cuelgan() {
        assert!(triangular(&[[0.0, 0.0], [1.0, 1.0]], &[]).1.is_empty());
        assert!(
            triangular(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]], &[])
                .1
                .is_empty()
        );
        let raro = [
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [f64::NAN, 0.0],
        ];
        let _ = triangular(&raro, &[]);
        let _ = triangular(
            &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            &[vec![[5.0, 5.0], [6.0, 5.0], [6.0, 6.0]]],
        );
    }
}

//! **El atajo de los huecos**: un muro que es una caja y huecos que son
//! cajas alineadas con el y lo atraviesan de lado a lado (la ventana y la
//! puerta de casi todo muro) se restan en 2D, sin booleanas.
//!
//! Visto de frente (por el eje que los huecos atraviesan), el muro es un
//! rectangulo y cada hueco otro. Los bordes de todos parten el rectangulo
//! en una rejilla; las celdas que caen dentro de algun hueco se quitan y el
//! resto se extruye a lo grueso del muro: las caras de delante y de atras
//! son las celdas que quedan, las de los lados (los cantos del muro y los
//! derrames de cada hueco) son los lados de celda que dan a una celda
//! quitada o al borde. Como la rejilla es una sola, todas las caras
//! comparten sus vertices: la malla sale cerrada y sin juntas en T, con
//! huecos que se pisan, se tocan o tocan el borde (una puerta en el suelo).
//!
//! Lo demas (muros que no son una caja, huecos girados, que no atraviesan
//! o que no son cajas) va por las booleanas de siempre ([`super::csg`]).
//! Contra ellas, la prueba compara volumen, area y caja con miles de casos
//! al azar.

use super::malla::Constructor;
use super::mat::{self, V3};

/// Una caja orientada: la esquina `o`, tres ejes unitarios ortogonales y lo
/// que mide en cada uno.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Caja {
    o: V3,
    e: [V3; 3],
    l: [f64; 3],
}

/// Si `c` es (la superficie cerrada de) una caja: ocho vertices en las
/// esquinas de un paralelepipedo recto, caras en seis direcciones y el
/// volumen de la caja.
pub(crate) fn caja_de(c: &Constructor) -> Option<Caja> {
    if c.t.len() < 12 || c.p.len() < 8 {
        return None;
    }
    let caja = c.caja()?;
    let diag = mat::largo([caja[3] - caja[0], caja[4] - caja[1], caja[5] - caja[2]]);
    if !(diag.is_finite() && diag > 0.0) {
        return None;
    }
    let eps = diag * 1e-9;
    // Las direcciones de las caras: tres pares opuestos, ortogonales.
    let mut ejes: Vec<V3> = Vec::with_capacity(3);
    for t in &c.t {
        let (a, b, d) = (
            *c.p.get(t[0] as usize)?,
            *c.p.get(t[1] as usize)?,
            *c.p.get(t[2] as usize)?,
        );
        let n = mat::unitario(mat::cruz(mat::resta(b, a), mat::resta(d, a)))?;
        if ejes.iter().any(|e| mat::punto(*e, n).abs() > 1.0 - 1e-9) {
            continue;
        }
        if ejes.len() == 3 || ejes.iter().any(|e| mat::punto(*e, n).abs() > 1e-9) {
            return None;
        }
        ejes.push(n);
    }
    let [e0, e1, e2] = ejes[..] else {
        return None;
    };
    let e = [e0, e1, e2];
    // Cada vertice en una esquina; las ocho esquinas, usadas.
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for p in &c.p {
        for k in 0..3 {
            let x = mat::punto(*p, e[k]);
            lo[k] = lo[k].min(x);
            hi[k] = hi[k].max(x);
        }
    }
    let l = [0, 1, 2].map(|k| hi[k] - lo[k]);
    if l.iter().any(|x| !(*x > eps)) {
        return None;
    }
    let mut esquinas = 0u8;
    for p in &c.p {
        let mut bits = 0u8;
        for k in 0..3 {
            let x = mat::punto(*p, e[k]);
            if (x - hi[k]).abs() <= eps {
                bits |= 1 << k;
            } else if (x - lo[k]).abs() > eps {
                return None;
            }
        }
        esquinas |= 1 << bits;
    }
    if esquinas != 0xFF {
        return None;
    }
    // Cerrada y entera: el volumen es el de la caja (una cara de menos o
    // dada vuelta lo cambia).
    let v = volumen(c);
    let vc = l[0] * l[1] * l[2];
    if (v - vc).abs() > vc * 1e-9 {
        return None;
    }
    let o = mat::suma(
        mat::suma(mat::por(e[0], lo[0]), mat::por(e[1], lo[1])),
        mat::por(e[2], lo[2]),
    );
    Some(Caja { o, e, l })
}

/// El volumen encerrado (positivo si las caras miran afuera).
pub(crate) fn volumen(c: &Constructor) -> f64 {
    c.t.iter()
        .filter_map(|t| {
            let (a, b, d) = (
                c.p.get(t[0] as usize)?,
                c.p.get(t[1] as usize)?,
                c.p.get(t[2] as usize)?,
            );
            Some(mat::punto(*a, mat::cruz(*b, *d)) / 6.0)
        })
        .sum()
}

/// Un hueco en las coordenadas del muro: de `a` a `b` en cada eje.
#[derive(Debug, Clone, Copy)]
struct Tramo {
    a: [f64; 3],
    b: [f64; 3],
}

/// `muro` menos los `huecos`, por el atajo, si se puede. `None`: que vaya
/// por las booleanas.
pub(crate) fn restar(muro: &Constructor, huecos: &[&Constructor]) -> Option<Constructor> {
    let w = caja_de(muro)?;
    let eps = mat::largo(w.l) * 1e-9;
    let mut tramos: Vec<Tramo> = Vec::with_capacity(huecos.len());
    for h in huecos {
        let c = caja_de(h)?;
        // Alineado con el muro: cada eje del hueco es (±) uno del muro.
        for eh in c.e {
            if !w
                .e
                .iter()
                .any(|ew| mat::punto(*ew, eh).abs() >= 1.0 - 1e-12)
            {
                return None;
            }
        }
        // Sus esquinas en las coordenadas del muro.
        let mut a = [f64::MAX; 3];
        let mut b = [f64::MIN; 3];
        for s in 0..8u8 {
            let mut p = c.o;
            for k in 0..3 {
                if s & (1 << k) != 0 {
                    p = mat::suma(p, mat::por(c.e[k], c.l[k]));
                }
            }
            let q = mat::resta(p, w.o);
            for k in 0..3 {
                let x = mat::punto(q, w.e[k]);
                a[k] = a[k].min(x);
                b[k] = b[k].max(x);
            }
        }
        // Uno que no entra en el muro (o solo lo roza) no quita nada.
        if (0..3).any(|k| b[k] <= eps || a[k] >= w.l[k] - eps) {
            continue;
        }
        tramos.push(Tramo { a, b });
    }
    // El eje que todos atraviesan de lado a lado (el mas delgado si hay
    // varios).
    let t = (0..3)
        .filter(|&k| {
            tramos
                .iter()
                .all(|h| h.a[k] <= eps && h.b[k] >= w.l[k] - eps)
        })
        .min_by(|x, y| w.l[*x].total_cmp(&w.l[*y]))?;
    let (u, v) = match t {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    };
    // Los cortes de la rejilla (los que caen a menos de eps se juntan).
    let cortes = |k: usize| -> Vec<f64> {
        let mut c: Vec<f64> = vec![0.0, w.l[k]];
        for h in &tramos {
            c.push(h.a[k].clamp(0.0, w.l[k]));
            c.push(h.b[k].clamp(0.0, w.l[k]));
        }
        c.sort_by(f64::total_cmp);
        let mut out: Vec<f64> = Vec::with_capacity(c.len());
        for x in c {
            match out.last_mut() {
                Some(y) if x - *y <= eps => {
                    // Los bordes del muro mandan.
                    if x == w.l[k] {
                        *y = x;
                    }
                }
                _ => out.push(x),
            }
        }
        out
    };
    let (cu, cv) = (cortes(u), cortes(v));
    let (nu, nv) = (cu.len() - 1, cv.len() - 1);
    // Demasiada rejilla (cientos de huecos a distintas alturas): mejor las
    // booleanas, que no la llenan de celdas.
    if nu.saturating_mul(nv) > 20_000 {
        return None;
    }
    let mut queda = vec![true; nu * nv];
    for j in 0..nv {
        for i in 0..nu {
            let (mu, mv) = ((cu[i] + cu[i + 1]) / 2.0, (cv[j] + cv[j + 1]) / 2.0);
            queda[j * nu + i] = !tramos
                .iter()
                .any(|h| h.a[u] < mu && mu < h.b[u] && h.a[v] < mv && mv < h.b[v]);
        }
    }
    let punto = |x: f64, y: f64, z: f64| -> V3 {
        let mut p = w.o;
        p = mat::suma(p, mat::por(w.e[u], x));
        p = mat::suma(p, mat::por(w.e[v], y));
        mat::suma(p, mat::por(w.e[t], z))
    };
    let mut r = Constructor::default();
    // Un cuadrilatero plano mirando hacia `n`.
    let mut cuadro = |q: [V3; 4], n: V3| {
        let d = mat::cruz(mat::resta(q[1], q[0]), mat::resta(q[2], q[0]));
        if mat::punto(d, n) >= 0.0 {
            r.triangulo(q[0], q[1], q[2]);
            r.triangulo(q[0], q[2], q[3]);
        } else {
            r.triangulo(q[0], q[2], q[1]);
            r.triangulo(q[0], q[3], q[2]);
        }
    };
    let (eu, ev, et) = (w.e[u], w.e[v], w.e[t]);
    let (t0, t1) = (0.0, w.l[t]);
    let hay = |i: isize, j: isize| -> bool {
        i >= 0
            && j >= 0
            && (i as usize) < nu
            && (j as usize) < nv
            && queda[j as usize * nu + i as usize]
    };
    for j in 0..nv {
        for i in 0..nu {
            if !queda[j * nu + i] {
                continue;
            }
            let (x0, x1, y0, y1) = (cu[i], cu[i + 1], cv[j], cv[j + 1]);
            // Delante y detras.
            for (z, n) in [(t0, mat::por(et, -1.0)), (t1, et)] {
                cuadro(
                    [
                        punto(x0, y0, z),
                        punto(x1, y0, z),
                        punto(x1, y1, z),
                        punto(x0, y1, z),
                    ],
                    n,
                );
            }
            // Los lados que dan afuera o a un hueco.
            let (ii, jj) = (i as isize, j as isize);
            if !hay(ii - 1, jj) {
                cuadro(
                    [
                        punto(x0, y0, t0),
                        punto(x0, y1, t0),
                        punto(x0, y1, t1),
                        punto(x0, y0, t1),
                    ],
                    mat::por(eu, -1.0),
                );
            }
            if !hay(ii + 1, jj) {
                cuadro(
                    [
                        punto(x1, y0, t0),
                        punto(x1, y1, t0),
                        punto(x1, y1, t1),
                        punto(x1, y0, t1),
                    ],
                    eu,
                );
            }
            if !hay(ii, jj - 1) {
                cuadro(
                    [
                        punto(x0, y0, t0),
                        punto(x1, y0, t0),
                        punto(x1, y0, t1),
                        punto(x0, y0, t1),
                    ],
                    mat::por(ev, -1.0),
                );
            }
            if !hay(ii, jj + 1) {
                cuadro(
                    [
                        punto(x0, y1, t0),
                        punto(x1, y1, t0),
                        punto(x1, y1, t1),
                        punto(x0, y1, t1),
                    ],
                    ev,
                );
            }
        }
    }
    Some(r)
}

#[cfg(test)]
mod pruebas {
    use super::super::csg;
    use super::super::mat::M4;
    use super::*;

    fn area(c: &Constructor) -> f64 {
        c.t.iter()
            .map(|t| {
                let (a, b, d) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
                mat::largo(mat::cruz(mat::resta(b, a), mat::resta(d, a))) / 2.0
            })
            .sum()
    }

    /// Lados (soldados por posicion) que usa un solo triangulo.
    fn bordes_sueltos(c: &Constructor) -> usize {
        let k = |p: V3| p.map(|x| mat::redondear(x * 1e7));
        let mut lados: std::collections::HashMap<([i64; 3], [i64; 3]), u32> = Default::default();
        for t in &c.t {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (k(c.p[a as usize]), k(c.p[b as usize]));
                if a != b {
                    *lados.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        lados.values().filter(|n| **n == 1).count()
    }

    fn azar(s: &mut u64) -> f64 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 11) as f64 / (1u64 << 53) as f64
    }

    fn caja_en(m: &M4, min: V3, max: V3) -> Constructor {
        let c = [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0);
        let r = [0, 1, 2].map(|k| (max[k] - min[k]) / 2.0);
        let mut b = csg::caja_orientada(c, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], r);
        b.transformar(m);
        b
    }

    /// Lo mismo que las booleanas (volumen, area y caja) en miles de muros
    /// al azar: girados, con huecos que se pisan, se tocan, tocan el borde,
    /// salen por arriba o no tocan el muro. Y cerrado.
    #[test]
    fn como_las_booleanas() {
        let mut s = 0x9E37_79B9_7F4A_7C15u64;
        let mut atajos = 0;
        for caso in 0..1500 {
            let (ax, ay) = (azar(&mut s) * 6.3, azar(&mut s) * 6.3);
            let giro = M4::de_ejes(
                [ax.cos(), ax.sin(), 0.0],
                [-ax.sin() * ay.cos(), ax.cos() * ay.cos(), ay.sin()],
                mat::cruz(
                    [ax.cos(), ax.sin(), 0.0],
                    [-ax.sin() * ay.cos(), ax.cos() * ay.cos(), ay.sin()],
                ),
                [azar(&mut s) * 100.0, azar(&mut s) * 100.0, 3.0],
            );
            let largo = 1.0 + azar(&mut s) * 9.0;
            let alto = 2.0 + azar(&mut s) * 2.0;
            let grueso = 0.1 + azar(&mut s) * 0.3;
            let muro = caja_en(&giro, [0.0, 0.0, 0.0], [largo, grueso, alto]);
            let n = 1 + (azar(&mut s) * 6.0) as usize;
            let mut huecos = Vec::new();
            let mut rects: Vec<[f64; 4]> = Vec::new();
            for _ in 0..n {
                let x0 = azar(&mut s) * largo - 0.3;
                let z0 = if azar(&mut s) < 0.3 {
                    -0.1
                } else {
                    azar(&mut s) * alto
                };
                let (dx, dz) = (0.2 + azar(&mut s) * 1.5, 0.2 + azar(&mut s) * 2.0);
                // Algunos no atraviesan (van por las booleanas).
                let (y0, y1) = if caso % 9 == 0 {
                    (grueso * 0.3, grueso + 0.1)
                } else {
                    (-0.1, grueso + 0.1)
                };
                huecos.push(caja_en(&giro, [x0, y0, z0], [x0 + dx, y1, z0 + dz]));
                rects.push([
                    x0.max(0.0),
                    z0.max(0.0),
                    (x0 + dx).min(largo),
                    (z0 + dz).min(alto),
                ]);
            }
            let refs: Vec<&Constructor> = huecos.iter().collect();
            let Some(rapido) = restar(&muro, &refs) else {
                assert!(caso % 9 == 0, "caso {caso}: sin atajo");
                continue;
            };
            atajos += 1;
            let mut lento = muro.clone();
            for h in &huecos {
                lento = csg::operar(&lento, h, csg::Operacion::Resta, 1_000_000).unwrap();
            }
            // El volumen exacto: el del muro menos el de la union de los
            // huecos visto de frente (por compresion de coordenadas).
            let mut xs: Vec<f64> = rects.iter().flat_map(|r| [r[0], r[2]]).collect();
            let mut zs: Vec<f64> = rects.iter().flat_map(|r| [r[1], r[3]]).collect();
            xs.sort_by(f64::total_cmp);
            zs.sort_by(f64::total_cmp);
            let mut quitado = 0.0;
            for i in 0..xs.len() - 1 {
                for j in 0..zs.len() - 1 {
                    let (mx, mz) = ((xs[i] + xs[i + 1]) / 2.0, (zs[j] + zs[j + 1]) / 2.0);
                    if rects
                        .iter()
                        .any(|r| r[0] < mx && mx < r[2] && r[1] < mz && mz < r[3])
                    {
                        quitado += (xs[i + 1] - xs[i]) * (zs[j + 1] - zs[j]);
                    }
                }
            }
            let exacto = (largo * alto - quitado) * grueso;
            let (vr, vl) = (volumen(&rapido), volumen(&lento));
            assert!(
                (vr - exacto).abs() <= 1e-9 * (1.0 + exacto),
                "caso {caso}: volumen {vr} {exacto}"
            );
            // Las booleanas sueldan a una tolerancia (1e-9 de la diagonal):
            // con bordes de huecos casi juntos se apartan algo mas.
            assert!(
                (vl - exacto).abs() <= 1e-6 * (1.0 + exacto),
                "caso {caso}: volumen de las booleanas {vl} {exacto}"
            );
            // Las booleanas cierran las juntas en T con abanicos desde el
            // centro, con vertices que caen a una tolerancia de la recta: su
            // area se pasa en ~1e-8 (la del atajo es la exacta).
            let (ar, al) = (area(&rapido), area(&lento));
            assert!(
                (ar - al).abs() <= 1e-6 * (1.0 + al),
                "caso {caso}: area {ar} {al}"
            );
            match (rapido.caja(), lento.caja()) {
                (Some(a), Some(b)) => {
                    for k in 0..6 {
                        assert!(
                            (a[k] - b[k]).abs() <= 1e-9 * 100.0,
                            "caso {caso}: caja {a:?} {b:?}"
                        );
                    }
                }
                (a, b) => assert_eq!(a.is_none(), b.is_none(), "caso {caso}"),
            }
            assert_eq!(bordes_sueltos(&rapido), 0, "caso {caso}: abierto");
        }
        assert!(atajos > 1250, "{atajos}");
    }

    #[test]
    fn lo_que_no_es_caja_no_toma_el_atajo() {
        let muro = caja_en(&M4::IDENTIDAD, [0.0; 3], [4.0, 0.2, 3.0]);
        // Un hueco girado 10° en planta.
        let a = 10f64.to_radians();
        let g = M4::de_ejes(
            [a.cos(), a.sin(), 0.0],
            [-a.sin(), a.cos(), 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
        );
        let h = caja_en(&g, [0.0, -0.5, 0.0], [1.0, 0.7, 1.0]);
        assert!(restar(&muro, &[&h]).is_none());
        // Un muro en L.
        let mut l = muro.clone();
        l.agregar(&caja_en(&M4::IDENTIDAD, [0.0, 0.2, 0.0], [0.2, 3.0, 3.0]));
        let h = caja_en(&M4::IDENTIDAD, [1.0, -0.1, 1.0], [2.0, 0.3, 2.0]);
        assert!(restar(&l, &[&h]).is_none());
        // Una caja sin una cara.
        let mut abierta = muro.clone();
        abierta.t.truncate(10);
        assert!(caja_de(&abierta).is_none());
        // Y una puerta que si: hasta el suelo.
        let p = caja_en(&M4::IDENTIDAD, [1.0, -0.1, -0.1], [2.0, 0.3, 2.1]);
        let r = restar(&muro, &[&p]).unwrap();
        assert!((volumen(&r) - (4.0 * 0.2 * 3.0 - 1.0 * 0.2 * 2.1)).abs() < 1e-9);
        assert_eq!(bordes_sueltos(&r), 0);
    }
}

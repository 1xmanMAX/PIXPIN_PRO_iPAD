//! Curvas a rayas: arcos, arcos de polilinea (*bulge*), elipses y splines.
//! Se trocean una vez, al abrir, con las primitivas de `lector-cad`
//! (`lector_cad::teselar`) y **su regla**: la flecha de la cuerda va con el
//! radio de cada curva, no con lo que mide el plano.
//!
//! 10-nov-2026: antes la flecha era `max(r·0,002, lado del plano·5e-7)` y un
//! circulo pequeno en un plano grande (o con un objeto olvidado a kilometros,
//! que agranda el plano) salia con tres o cuatro lados: al acercarse, las
//! esquinas redondeadas y los circulos hechos con polilineas eran rombos.

use std::f64::consts::TAU;

/// La flecha de la cuerda como fraccion del radio: 71 lados en un circulo
/// entero. La libreria usa 0,005 (32 lados) porque quien la pinta vuelve a
/// trocear al acercarse; aqui se trocea una sola vez y se mira de muy cerca.
pub const FLECHA_RELATIVA: f64 = 1e-3;

/// Tope de trozos de un arco (un circulo entero pide 71).
const TROZOS_MAX: usize = 720;

/// Cuantos trozos para un arco de `barrido` radianes y radio `r`.
pub fn trozos(barrido: f64, r: f64) -> usize {
    lector_cad::geom::tramos_arco(r.abs(), barrido, r.abs() * FLECHA_RELATIVA, TROZOS_MAX)
}

/// Lo que barre un arco de `a0` a `a1`, contra reloj: entre 0 y una vuelta.
/// Los dos angulos iguales (o a una vuelta justa, con el error de escribirla
/// en el fichero) son la vuelta entera, no un arco de nada.
fn barrido(a0: f64, a1: f64) -> Option<f64> {
    let d = a1 - a0;
    if !d.is_finite() || !a0.is_finite() {
        return None;
    }
    let b = d.rem_euclid(TAU);
    Some(if b < 1e-9 { TAU } else { b })
}

/// Los puntos de un arco de radio `r`, con `n` trozos.
fn puntos_de_arco(c: [f64; 2], r: f64, a0: f64, b: f64, n: usize) -> Vec<[f64; 2]> {
    let n = n.max(1);
    (0..=n)
        .map(|i| {
            let (s, k) = (a0 + b * i as f64 / n as f64).sin_cos();
            [c[0] + r * k, c[1] + r * s]
        })
        .collect()
}

/// Un arco de `a0` a `a1` (radianes, contra reloj).
pub fn arco(c: [f64; 2], r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let r = r.abs();
    let Some(b) = barrido(a0, a1).filter(|_| r > 0.0 && r.is_finite()) else {
        return Vec::new();
    };
    puntos_de_arco(c, r, a0, b, trozos(b, r))
}

pub fn circulo(c: [f64; 2], r: f64) -> Vec<[f64; 2]> {
    let mut p = arco(c, r, 0.0, TAU);
    // Cerrado de verdad: el ultimo punto es el primero, sin el error del seno.
    if let (Some(a), Some(u)) = (p.first().copied(), p.last_mut()) {
        *u = a;
    }
    p
}

/// El tramo de polilinea de `p` a `q` con su `bulge` (tangente de un
/// cuarto del angulo; positivo = contra reloj), sin el punto `p`.
pub fn tramo_bulge(p: [f64; 2], q: [f64; 2], bulge: f64, salida: &mut Vec<[f64; 2]>) {
    let bulge = bulge.clamp(-1e6, 1e6);
    let cuerda = (q[0] - p[0]).hypot(q[1] - p[1]);
    if bulge.abs() < 1e-9 || cuerda < 1e-12 || !bulge.is_finite() || !cuerda.is_finite() {
        salida.push(q);
        return;
    }
    // El radio del arco: de el sale la flecha, como en la libreria.
    let r = cuerda * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
    lector_cad::teselar::tramo_bulto(p, q, bulge, r * FLECHA_RELATIVA, salida);
}

/// El circulo unidad de `t0` a `t1` (coseno y seno de cada punto), para una
/// elipse de razon `razon` entre sus ejes: cuanto mas aplastada, mas trozos,
/// que sus puntas doblan mucho mas que un circulo de su radio mayor.
pub fn circulo_unidad(razon: f64, t0: f64, t1: f64) -> Vec<[f64; 2]> {
    let k = if razon.is_finite() {
        razon.abs().clamp(0.05, 1.0)
    } else {
        1.0
    };
    let Some(b) = barrido(t0, t1) else {
        return Vec::new();
    };
    let n = lector_cad::geom::tramos_arco(1.0, b, FLECHA_RELATIVA * k, TROZOS_MAX * 4);
    puntos_de_arco([0.0, 0.0], 1.0, t0, b, n)
}

/// Una elipse (o un trozo): centro, semieje mayor como vector, razon del
/// menor y parametros de inicio y fin.
pub fn elipse(c: [f64; 2], mayor: [f64; 2], razon: f64, t0: f64, t1: f64) -> Vec<[f64; 2]> {
    let menor = [-mayor[1] * razon, mayor[0] * razon];
    circulo_unidad(razon, t0, t1)
        .into_iter()
        .map(|[k, s]| {
            [
                c[0] + mayor[0] * k + menor[0] * s,
                c[1] + mayor[1] * k + menor[1] * s,
            ]
        })
        .collect()
}

/// Una B-spline (racional si hay pesos), con `lector_cad::teselar::spline`:
/// trozos segun lo que mide su poligono de control y al menos cuatro por
/// polo.
pub fn spline(grado: usize, nudos: &[f64], control: &[[f64; 3]], pesos: &[f64]) -> Vec<[f64; 2]> {
    let n = control.len();
    if n < 2 {
        return Vec::new();
    }
    let p = grado.clamp(1, 10).min(n - 1);
    // Nudos que faltan o no cuadran: uniformes y anclados.
    let propios: Vec<f64>;
    let nudos: &[f64] = if nudos.len() == n + p + 1 {
        nudos
    } else {
        let mut k = vec![0.0; p + 1];
        for i in 1..(n - p) {
            k.push(i as f64);
        }
        k.extend(std::iter::repeat_n((n - p) as f64, p + 1));
        propios = k;
        &propios
    };
    let largo: f64 = control
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let tol = if largo.is_finite() && largo > 0.0 {
        largo * FLECHA_RELATIVA / 4.0
    } else {
        0.0
    };
    lector_cad::teselar::spline(p as u32, nudos, control, pesos, &[], tol)
        .into_iter()
        .map(|q| [q[0], q[1]])
        .collect()
}

/// Una curva suave por los puntos (spline solo con puntos de paso): Catmull-Rom.
pub fn por_puntos(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    const PASOS: usize = 16;
    let mut out = vec![pts[0]];
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        for s in 1..=PASOS {
            let t = s as f64 / PASOS as f64;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
        }
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn un_bulge_de_uno_es_medio_circulo_hacia_la_izquierda() {
        let mut v = Vec::new();
        tramo_bulge([0.0, 0.0], [2.0, 0.0], 1.0, &mut v);
        assert!(cerca(*v.last().unwrap(), [2.0, 0.0]));
        // Contra reloj de (0,0) a (2,0): el medio pasa por (1,-1).
        let medio = v[v.len() / 2 - 1];
        assert!((medio[1] + 1.0).abs() < 0.01, "{medio:?}");
        // Negativo: por arriba.
        let mut w = Vec::new();
        tramo_bulge([0.0, 0.0], [2.0, 0.0], -1.0, &mut w);
        assert!((w[w.len() / 2 - 1][1] - 1.0).abs() < 0.01);
        // Caso negativo: sin bulge, recto, un solo punto.
        let mut r = Vec::new();
        tramo_bulge([0.0, 0.0], [2.0, 0.0], 0.0, &mut r);
        assert_eq!(r, vec![[2.0, 0.0]]);
    }

    #[test]
    fn el_arco_va_contra_reloj_y_cruza_el_cero() {
        let a = arco([0.0, 0.0], 1.0, 350f64.to_radians(), 10f64.to_radians());
        assert!(cerca(
            a[0],
            [350f64.to_radians().cos(), 350f64.to_radians().sin()]
        ));
        assert!(a.iter().all(|p| p[0] > 0.9));
        assert!(circulo([0.0, 0.0], 5.0).len() > 50);
    }

    /// Lo que pedia el usuario (10-nov-2026): redondo sea cual sea el tamano
    /// del circulo y el del plano. Antes, uno de 1 mm en un plano de 5 km
    /// salia con cuatro lados.
    #[test]
    fn un_circulo_diminuto_tiene_los_mismos_lados_que_uno_enorme() {
        let n = |r: f64| circulo([8_285_000.0, 378_900.0], r).len() - 1;
        assert!(n(1e-3) >= 64, "{}", n(1e-3));
        assert_eq!(n(1e-3), n(5_000.0));
        // La esquina redondeada de una polilinea (un cuarto de vuelta): 18 trozos, no 1.
        let mut v = Vec::new();
        tramo_bulge(
            [0.0, 0.0],
            [0.002, 0.002],
            (std::f64::consts::FRAC_PI_8).tan(),
            &mut v,
        );
        assert!(v.len() >= 16, "{}", v.len());
        // Caso negativo: una recta sigue siendo un solo punto y un arco sin radio, nada.
        assert!(arco([0.0, 0.0], 0.0, 0.0, 1.0).is_empty());
        // El circulo cierra en su primer punto, exacto.
        let c = circulo([3.0, 4.0], 2.5);
        assert_eq!(c.first(), c.last());
    }

    #[test]
    fn la_elipse_aplastada_lleva_mas_trozos_en_las_puntas() {
        let redonda = elipse([0.0, 0.0], [2.0, 0.0], 1.0, 0.0, TAU).len();
        let aplastada = elipse([0.0, 0.0], [2.0, 0.0], 0.1, 0.0, TAU).len();
        assert!(aplastada > redonda * 2, "{aplastada} y {redonda}");
        let e = elipse([0.0, 0.0], [2.0, 0.0], 0.5, 0.0, TAU);
        assert!(cerca(e[0], [2.0, 0.0]));
        // Un cuarto de vuelta acaba en la punta del eje menor.
        let q = elipse(
            [0.0, 0.0],
            [2.0, 0.0],
            0.5,
            0.0,
            std::f64::consts::FRAC_PI_2,
        );
        let u = *q.last().unwrap();
        assert!(u[0].abs() < 1e-9 && (u[1] - 1.0).abs() < 1e-9, "{u:?}");
    }

    #[test]
    fn la_spline_pasa_por_sus_extremos() {
        let s = spline(
            3,
            &[0., 0., 0., 0., 1., 1., 1., 1.],
            &[[0., 0., 0.], [1., 2., 0.], [3., 2., 0.], [4., 0., 0.]],
            &[],
        );
        assert!(cerca(s[0], [0.0, 0.0]) && cerca(*s.last().unwrap(), [4.0, 0.0]));
        assert!(s.len() > 100, "{}", s.len());
        // Nudos que no cuadran: se inventan y sigue saliendo algo.
        assert!(spline(3, &[1.0], &[[0., 0., 0.], [1., 1., 0.], [2., 0., 0.]], &[]).len() > 8);
        // Caso negativo: con un solo polo no hay curva.
        assert!(spline(3, &[], &[[0., 0., 0.]], &[]).is_empty());
    }
}

//! Triangulacion de poligonos planos con agujeros (orejas, con puentes a
//! los agujeros). Propio; sin dependencias. Las caras de Revit suelen tener
//! pocas decenas de puntos, pero una losa de planta curva tiene miles: las
//! orejas recuerdan por que un vertice no lo era (ver [`orejas`]).

pub type P2 = [f64; 2];

fn area2(p: &[P2]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x0, y0) = (p[i][0], p[i][1]);
        let (x1, y1) = (p[(i + 1) % p.len()][0], p[(i + 1) % p.len()][1]);
        a += x0 * y1 - x1 * y0;
    }
    a
}

/// El area con signo (positiva en sentido antihorario).
pub fn area(p: &[P2]) -> f64 {
    area2(p) * 0.5
}

/// Si `q` cae dentro del poligono `p` (regla par-impar).
pub fn dentro_de(p: &[P2], q: P2) -> bool {
    let mut d = false;
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if q[0] < x {
                d = !d;
            }
        }
    }
    d
}

fn cruz(o: P2, a: P2, b: P2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Une los agujeros al contorno con puentes. `contorno` antihorario,
/// `agujeros` horarios. Devuelve los indices (en `pts`) del poligono simple.
///
/// De derecha a izquierda: el vertice mas a la derecha de cada agujero se
/// une al vertice **que de verdad ve** mas cercano del poligono. Ver es no
/// cruzar ningun lado: ni del poligono, ni de los agujeros que faltan por
/// unir, ni del propio agujero; no pasar por encima de otro vertice, y
/// entrar por dentro de la esquina (un vertice ya usado por otro puente esta
/// dos veces, y solo una de las dos esquinas mira al agujero).
///
/// Antes solo se miraban los lados del poligono: con varios agujeros en
/// fila (los huecos de una losa, los pasos de una viga) el puente
/// atravesaba un agujero vecino y la cara salia con cuñas encima.
fn puentear(pts: &[P2], contorno: Vec<usize>, mut agujeros: Vec<Vec<usize>>) -> Vec<usize> {
    let mut poli = contorno;
    let max_x = |a: &Vec<usize>| a.iter().map(|i| pts[*i][0]).fold(f64::MIN, f64::max);
    agujeros.retain(|h| !h.is_empty());
    agujeros.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    let d2 = |a: P2, b: P2| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    for n in 0..agujeros.len() {
        let h = &agujeros[n];
        // El de mas a la derecha (el primero, si hay varios).
        let mut hk = 0;
        for (k, &i) in h.iter().enumerate() {
            if pts[i][0] > pts[h[hk]][0] {
                hk = k;
            }
        }
        let hp = pts[h[hk]];
        let mut orden: Vec<usize> = (0..poli.len()).collect();
        orden.sort_by(|&a, &b| {
            d2(pts[poli[a]], hp)
                .total_cmp(&d2(pts[poli[b]], hp))
                .then(a.cmp(&b))
        });
        let se_ve = |k: usize, estricto: bool| -> bool {
            let p = pts[poli[k]];
            if p == hp {
                return false;
            }
            let m = poli.len();
            let (ant, sig) = (pts[poli[(k + m - 1) % m]], pts[poli[(k + 1) % m]]);
            if estricto && !en_la_esquina(ant, p, sig, hp) {
                return false;
            }
            let libre = |l: &[usize]| {
                (0..l.len())
                    .all(|e| !estorba(hp, p, pts[l[e]], pts[l[(e + 1) % l.len()]], estricto))
            };
            libre(&poli) && agujeros[n..].iter().all(|o| libre(o))
        };
        // Primero con todo el rigor; si no hay ninguno (datos rotos: lazos
        // que se tocan o se pisan), sin cruces propios al menos.
        let k = orden
            .iter()
            .copied()
            .find(|&k| se_ve(k, true))
            .or_else(|| orden.iter().copied().find(|&k| se_ve(k, false)))
            .or(orden.first().copied())
            .unwrap_or(0);
        let mut nuevo = Vec::with_capacity(poli.len() + h.len() + 2);
        nuevo.extend_from_slice(&poli[..=k]);
        for j in 0..=h.len() {
            nuevo.push(h[(hk + j) % h.len()]);
        }
        nuevo.push(poli[k]);
        nuevo.extend_from_slice(&poli[k + 1..]);
        poli = nuevo;
    }
    poli
}

/// Si `q` cae dentro de la esquina `ant → p → sig` de un poligono
/// antihorario (su interior queda a la izquierda).
fn en_la_esquina(ant: P2, p: P2, sig: P2, q: P2) -> bool {
    let (a, b) = (cruz(ant, p, q), cruz(p, sig, q));
    if cruz(ant, p, sig) >= 0.0 {
        a > 0.0 && b > 0.0
    } else {
        a > 0.0 || b > 0.0
    }
}

/// Si el lado `c–d` impide tender el puente `a–b`: lo cruza, o (con
/// `estricto`) uno de sus extremos cae sobre el puente sin ser `a` ni `b`.
fn estorba(a: P2, b: P2, c: P2, d: P2, estricto: bool) -> bool {
    let (d1, d2) = (cruz(c, d, a), cruz(c, d, b));
    let (d3, d4) = (cruz(a, b, c), cruz(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    if !estricto {
        return false;
    }
    // Un extremo del lado sobre el puente (sin contar sus dos puntas).
    let sobre = |q: P2, s: f64| {
        s == 0.0
            && q != a
            && q != b
            && (q[0] - a[0]) * (q[0] - b[0]) <= 0.0
            && (q[1] - a[1]) * (q[1] - b[1]) <= 0.0
    };
    if sobre(c, d3) || sobre(d, d4) {
        return true;
    }
    // Una punta del puente apoyada en mitad del lado: `a` es del agujero y
    // no deberia tocar nada; `b` es del poligono y sus dos lados la tienen
    // de extremo (no cuentan).
    let en_medio = |q: P2, s: f64| {
        s == 0.0
            && q != c
            && q != d
            && (q[0] - c[0]) * (q[0] - d[0]) <= 0.0
            && (q[1] - c[1]) * (q[1] - d[1]) <= 0.0
    };
    en_medio(a, d1) || en_medio(b, d2)
}

/// Triangula un contorno con agujeros. `lazos[0]` es el contorno; los demas,
/// agujeros (la orientacion se corrige aqui). Devuelve triangulos con
/// indices en `pts` (todos los puntos de todos los lazos, en orden).
pub fn triangular(pts: &[P2], lazos: &[Vec<usize>]) -> Vec<[usize; 3]> {
    triangular_con(pts, lazos, false)
}

/// Como [`triangular`], en los (u, v) de una cara curva: los puntos en fila
/// del borde dejan su triangulo (ver `geometria_comun::orejas::primera_curva`).
pub fn triangular_curva(pts: &[P2], lazos: &[Vec<usize>]) -> Vec<[usize; 3]> {
    triangular_con(pts, lazos, true)
}

fn triangular_con(pts: &[P2], lazos: &[Vec<usize>], curva: bool) -> Vec<[usize; 3]> {
    let Some(primero) = lazos.first() else {
        return Vec::new();
    };
    let orient = |l: &Vec<usize>, ccw: bool| -> Vec<usize> {
        let p: Vec<P2> = l.iter().map(|i| pts[*i]).collect();
        let mut l = l.clone();
        if (area2(&p) > 0.0) != ccw {
            l.reverse();
        }
        l
    };
    let contorno = orient(primero, true);
    let agujeros: Vec<Vec<usize>> = lazos[1..]
        .iter()
        .filter(|l| l.len() >= 3)
        .map(|l| orient(l, false))
        .collect();
    let poli = if agujeros.is_empty() {
        contorno
    } else {
        puentear(pts, contorno, agujeros)
    };
    if curva {
        geometria_comun::orejas::primera_curva(pts, &poli)
    } else {
        geometria_comun::orejas::primera(pts, &poli)
    }
}

/// Afina una triangulacion para una superficie curva en `u` (un cilindro):
/// las orejas dejan triangulos largos que en (u, v) valen, pero llevados a
/// la superficie cortan por dentro (una pata de mesa sale retorcida). Se
/// cambian diagonales mientras la nueva abarque menos en `u`: entre dos
/// arcos enfrentados queda una cremallera de triangulos angostos. Los lados
/// del contorno no se tocan. Siempre termina: cada cambio baja la suma de
/// lo que abarcan las diagonales, y ademas hay tope.
pub fn afinar_en_u(pts: &[P2], tris: &mut [[usize; 3]]) {
    use std::collections::HashMap;
    if tris.len() < 2 {
        return;
    }
    let clave = |a: usize, b: usize| (a.min(b), a.max(b));
    // Cada lado: los (hasta dos) triangulos que lo tienen.
    let mut lados: HashMap<(usize, usize), [usize; 2]> = HashMap::with_capacity(tris.len() * 3);
    let poner = |lados: &mut HashMap<(usize, usize), [usize; 2]>, k: (usize, usize), t: usize| {
        let e = lados.entry(k).or_insert([usize::MAX; 2]);
        if e[0] == usize::MAX {
            e[0] = t;
        } else if e[1] == usize::MAX {
            e[1] = t;
        } else {
            // Mas de dos (triangulacion rota): no se toca ese lado.
            e[0] = usize::MAX - 1;
        }
    };
    for (k, t) in tris.iter().enumerate() {
        for j in 0..3 {
            poner(&mut lados, clave(t[j], t[(j + 1) % 3]), k);
        }
    }
    let ancho = |a: usize, b: usize| (pts[a][0] - pts[b][0]).abs();
    // La pila, en el orden de los triangulos y no en el del mapa (que cambia
    // de una corrida a otra): el mismo archivo da siempre la misma malla.
    let mut pila: Vec<(usize, usize)> = Vec::with_capacity(tris.len() * 3);
    for t in tris.iter().rev() {
        for j in (0..3).rev() {
            pila.push(clave(t[j], t[(j + 1) % 3]));
        }
    }
    let mut tope = tris.len() * 64 + 256;
    while let Some((a, c)) = pila.pop() {
        if tope == 0 {
            break;
        }
        let Some(&[t0, t1]) = lados.get(&(a, c)) else {
            continue;
        };
        if t0 >= tris.len() || t1 >= tris.len() {
            continue;
        }
        let opuesto = |t: &[usize; 3]| t.iter().copied().find(|v| *v != a && *v != c);
        let (Some(b), Some(d)) = (opuesto(&tris[t0]), opuesto(&tris[t1])) else {
            continue;
        };
        if b == d || ancho(b, d) >= ancho(a, c) - 1e-12 {
            continue;
        }
        // El cuadrilatero a-b-c-d tiene que ser convexo (estricto) para que
        // la otra diagonal quede dentro: b y d a lados opuestos de a-c (lo
        // estan) y a y c a lados opuestos de b-d.
        let (sa, sc) = (cruz(pts[b], pts[d], pts[a]), cruz(pts[b], pts[d], pts[c]));
        if !((sa > 1e-14 && sc < -1e-14) || (sa < -1e-14 && sc > 1e-14)) {
            continue;
        }
        // El sentido de t0 (a→c o c→a) decide el de los nuevos.
        let va = (0..3).any(|j| tris[t0][j] == a && tris[t0][(j + 1) % 3] == c);
        let (n0, n1) = if va {
            ([a, d, b], [d, c, b])
        } else {
            ([a, b, d], [b, c, d])
        };
        if cruz(pts[n0[0]], pts[n0[1]], pts[n0[2]]) <= 0.0
            || cruz(pts[n1[0]], pts[n1[1]], pts[n1[2]]) <= 0.0
        {
            continue;
        }
        tope -= 1;
        tris[t0] = n0;
        tris[t1] = n1;
        lados.remove(&(a, c));
        lados.insert(clave(b, d), [t0, t1]);
        // Los cuatro lados de fuera: el que era de t1 y ahora es de t0 (y al
        // reves) se reapunta; todos vuelven a la pila.
        for (x, y, viejo, nuevo) in [(a, d, t1, t0), (b, c, t0, t1)] {
            if let Some(e) = lados.get_mut(&clave(x, y)) {
                for q in e.iter_mut() {
                    if *q == viejo {
                        *q = nuevo;
                    }
                }
            }
        }
        for k in [clave(a, b), clave(b, c), clave(c, d), clave(d, a)] {
            pila.push(k);
        }
    }
}

/// Refina una triangulacion para una superficie de doble curvatura (una
/// esfera, un toro): parte por la mitad los lados **interiores** que
/// abarcan mas de `limite` (medido como `|Δu|·peso[0]` o `|Δv|·peso[1]`, lo
/// que sea mayor), agregando el punto medio a `pts`. Los lados del contorno
/// no se tocan (los comparte la cara vecina). En cada pasada los lados se
/// marcan para toda la malla y cada triangulo se parte segun cuantos de los
/// suyos esten marcados, asi que la malla sigue casando. Con tope de
/// pasadas y de puntos nuevos.
pub fn refinar(
    pts: &mut Vec<P2>,
    tris: &mut Vec<[usize; 3]>,
    peso: [f64; 2],
    limite: f64,
    max_nuevos: usize,
) {
    use std::collections::HashMap;
    if limite.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) || tris.is_empty() {
        return;
    }
    let inicial = pts.len();
    let clave = |a: usize, b: usize| (a.min(b), a.max(b));
    for _ in 0..8 {
        let mut veces: HashMap<(usize, usize), u8> = HashMap::with_capacity(tris.len() * 3 / 2);
        for t in tris.iter() {
            for j in 0..3 {
                let e = veces.entry(clave(t[j], t[(j + 1) % 3])).or_insert(0);
                *e = e.saturating_add(1);
            }
        }
        // Los lados interiores demasiado largos, con su punto medio.
        let mut medio: HashMap<(usize, usize), usize> = HashMap::new();
        // En el orden de los triangulos (no en el del mapa, que cambia de una
        // corrida a otra): los puntos nuevos salen siempre con el mismo numero.
        for (a, b) in tris
            .iter()
            .flat_map(|t| [0, 1, 2].map(|j| clave(t[j], t[(j + 1) % 3])))
        {
            if veces.get(&(a, b)) != Some(&2) || medio.contains_key(&(a, b)) {
                continue;
            }
            let largo = ((pts[a][0] - pts[b][0]).abs() * peso[0])
                .max((pts[a][1] - pts[b][1]).abs() * peso[1]);
            if largo > limite && pts.len() - inicial < max_nuevos {
                pts.push([(pts[a][0] + pts[b][0]) / 2.0, (pts[a][1] + pts[b][1]) / 2.0]);
                medio.insert((a, b), pts.len() - 1);
            }
        }
        if medio.is_empty() {
            return;
        }
        let mut nuevos: Vec<[usize; 3]> = Vec::with_capacity(tris.len() * 2);
        for t in tris.iter() {
            let m = [0, 1, 2].map(|j| medio.get(&clave(t[j], t[(j + 1) % 3])).copied());
            match (m[0], m[1], m[2]) {
                (None, None, None) => nuevos.push(*t),
                (Some(x), Some(y), Some(z)) => {
                    nuevos.extend([[t[0], x, z], [x, t[1], y], [z, y, t[2]], [x, y, z]]);
                }
                _ => {
                    // Uno o dos: se gira para que el lado 0 este marcado y
                    // el 2 no.
                    let k = (0..3)
                        .find(|&k| m[k].is_some() && m[(k + 2) % 3].is_none())
                        .unwrap_or(0);
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let Some(x) = m[k] else {
                        nuevos.push(*t);
                        continue;
                    };
                    match m[(k + 1) % 3] {
                        Some(y) => nuevos.extend([[x, b, y], [a, x, y], [a, y, c]]),
                        None => nuevos.extend([[a, x, c], [x, b, c]]),
                    }
                }
            }
        }
        *tris = nuevos;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_rectangulo_con_puntos_arriba_y_abajo_queda_en_cremallera() {
        // Medio cilindro en (u, v): 8 tramos abajo (u crece) y arriba (u baja).
        let n = 8;
        let mut pts: Vec<P2> = (0..=n).map(|k| [k as f64 * 0.4, 0.0]).collect();
        pts.extend((0..=n).rev().map(|k| [k as f64 * 0.4, 1.0]));
        let idx: Vec<usize> = (0..pts.len()).collect();
        let mut t = triangular(&pts, &[idx]);
        assert_eq!(t.len(), 2 * n);
        afinar_en_u(&pts, &mut t);
        let a: f64 = t
            .iter()
            .map(|x| area(&[pts[x[0]], pts[x[1]], pts[x[2]]]))
            .sum();
        assert!((a - 3.2).abs() < 1e-9, "area {a}");
        for x in &t {
            assert!(area(&[pts[x[0]], pts[x[1]], pts[x[2]]]) > 0.0);
            let us: Vec<f64> = x.iter().map(|i| pts[*i][0]).collect();
            let ancho = us.iter().cloned().fold(f64::MIN, f64::max)
                - us.iter().cloned().fold(f64::MAX, f64::min);
            assert!(ancho < 0.4 + 1e-9, "un triangulo abarca {ancho}");
        }
    }

    #[test]
    fn refinar_parte_por_dentro_y_deja_el_contorno() {
        // Un cuadrado de 1 x 1 con 4 puntos por lado.
        let mut pts: Vec<P2> = Vec::new();
        for k in 0..4 {
            pts.push([k as f64 / 4.0, 0.0]);
        }
        for k in 0..4 {
            pts.push([1.0, k as f64 / 4.0]);
        }
        for k in 0..4 {
            pts.push([1.0 - k as f64 / 4.0, 1.0]);
        }
        for k in 0..4 {
            pts.push([0.0, 1.0 - k as f64 / 4.0]);
        }
        let n = pts.len();
        let mut t = triangular(&pts, &[(0..n).collect()]);
        refinar(&mut pts, &mut t, [1.0, 1.0], 0.3, 10_000);
        assert!(pts.len() > n);
        let a: f64 = t
            .iter()
            .map(|x| area(&[pts[x[0]], pts[x[1]], pts[x[2]]]))
            .sum();
        assert!((a - 1.0).abs() < 1e-9, "area {a}");
        let mut veces = std::collections::HashMap::new();
        for x in &t {
            assert!(area(&[pts[x[0]], pts[x[1]], pts[x[2]]]) > 0.0);
            for j in 0..3 {
                let (p, q) = (x[j], x[(j + 1) % 3]);
                *veces.entry((p.min(q), p.max(q))).or_insert(0) += 1;
            }
        }
        // Ningun lado interior pasa del limite; el contorno, intacto (16
        // lados con un solo triangulo, entre puntos del principio).
        let borde: Vec<_> = veces.iter().filter(|(_, v)| **v == 1).collect();
        assert_eq!(borde.len(), 16);
        assert!(borde.iter().all(|((p, q), _)| *p < n && *q < n));
        for ((p, q), v) in &veces {
            if *v == 2 {
                let l = (pts[*p][0] - pts[*q][0])
                    .abs()
                    .max((pts[*p][1] - pts[*q][1]).abs());
                assert!(l <= 0.3 + 1e-12, "{l}");
            }
        }
        // Con tope de puntos nuevos no pasa de ahi.
        let mut p2 = pts[..n].to_vec();
        let mut t2 = triangular(&p2, &[(0..n).collect()]);
        refinar(&mut p2, &mut t2, [1.0, 1.0], 1e-6, 50);
        assert!(p2.len() <= n + 50);
    }

    /// El mismo contorno da siempre la misma malla: los mapas de `std`
    /// cambian de orden de uno a otro (antes, el mismo Revit daba cada vez
    /// otros triangulos y otro numero de puntos).
    #[test]
    fn afinar_y_refinar_dan_siempre_lo_mismo() {
        // Bandas (cilindros desenrollados) con arcos de distinto numero de
        // puntos arriba y abajo, y una con un agujero: muchas diagonales que
        // cambiar y muchos lados que partir.
        let banda = |abajo: usize, arriba: usize| -> Vec<P2> {
            let mut p: Vec<P2> = (0..abajo)
                .map(|k| [k as f64 / (abajo - 1) as f64, 0.0])
                .collect();
            p.extend(
                (0..arriba)
                    .rev()
                    .map(|k| [k as f64 / (arriba - 1) as f64, 1.0]),
            );
            p
        };
        let correr = || {
            let mut todo = Vec::new();
            for (abajo, arriba) in [(24, 24), (31, 17), (9, 40), (64, 3)] {
                let mut pts = banda(abajo, arriba);
                let mut t = triangular(&pts, &[(0..pts.len()).collect()]);
                afinar_en_u(&pts, &mut t);
                let afinada = t.clone();
                refinar(&mut pts, &mut t, [1.0, 1.0], 0.2, 10_000);
                todo.push((pts, afinada, t));
            }
            todo
        };
        let primera = correr();
        assert!(
            primera
                .iter()
                .all(|(pts, _, t)| pts.len() > 40 && !t.is_empty())
        );
        for _ in 0..20 {
            assert!(correr() == primera);
        }
    }

    /// Lo que tiene que cumplir una cara triangulada: triangulos
    /// antihorarios cuya area suma la del contorno menos sus agujeros, y
    /// ninguno dentro de un agujero ni fuera del contorno.
    fn comprobar(pts: &[P2], lazos: &[Vec<usize>], que: &str) {
        let t = triangular(pts, lazos);
        let de = |l: &Vec<usize>| -> Vec<P2> { l.iter().map(|i| pts[*i]).collect() };
        let esperada =
            area(&de(&lazos[0])).abs() - lazos[1..].iter().map(|l| area(&de(l)).abs()).sum::<f64>();
        let mut suma = 0.0;
        for x in &t {
            let tri = [pts[x[0]], pts[x[1]], pts[x[2]]];
            let a = area(&tri);
            assert!(a > 0.0, "{que}: un triangulo al reves o sin area");
            suma += a;
            let g = [
                (tri[0][0] + tri[1][0] + tri[2][0]) / 3.0,
                (tri[0][1] + tri[1][1] + tri[2][1]) / 3.0,
            ];
            assert!(
                dentro_de(&de(&lazos[0]), g),
                "{que}: un triangulo fuera del contorno"
            );
            for h in &lazos[1..] {
                assert!(
                    !dentro_de(&de(h), g),
                    "{que}: un triangulo dentro de un agujero"
                );
            }
        }
        assert!(
            (suma - esperada).abs() <= 1e-9 * esperada.max(1.0),
            "{que}: los triangulos suman {suma} y la cara mide {esperada}"
        );
    }

    /// Una losa con sus huecos en filas y columnas (pasos de instalaciones,
    /// pilares): el puente de un hueco no puede atravesar el de al lado.
    /// Antes solo se miraba el contorno y la losa salia con cuñas encima.
    #[test]
    fn huecos_en_fila_y_en_columna() {
        for (nx, ny) in [(1, 5), (5, 1), (3, 5), (6, 4), (9, 9)] {
            let (w, h) = (nx as f64 * 4.0 + 2.0, ny as f64 * 4.0 + 2.0);
            // El contorno con una entrante (una losa con muesca) y muchos
            // puntos por lado.
            let mut pts: Vec<P2> = Vec::new();
            for k in 0..12 {
                pts.push([w * k as f64 / 12.0, 0.0]);
            }
            pts.extend([
                [w, 0.0],
                [w, h],
                [w * 0.6, h],
                [w * 0.6, h - 0.5],
                [w * 0.4, h - 0.5],
                [w * 0.4, h],
                [0.0, h],
            ]);
            let mut lazos = vec![(0..pts.len()).collect::<Vec<usize>>()];
            for i in 0..nx {
                for j in 0..ny {
                    let (x, y) = (2.0 + i as f64 * 4.0, 2.0 + j as f64 * 4.0);
                    let ini = pts.len();
                    // Unos al derecho y otros al reves: se corrige dentro.
                    let mut c = vec![[x, y], [x + 2.0, y], [x + 2.0, y + 2.0], [x, y + 2.0]];
                    if (i + j) % 2 == 0 {
                        c.reverse();
                    }
                    pts.extend(c);
                    lazos.push((ini..pts.len()).collect());
                }
            }
            comprobar(&pts, &lazos, &format!("{nx} x {ny} huecos"));
        }
    }

    /// Huecos de formas y tamaños al azar que no se tocan (una rejilla de
    /// celdas con un poligono dentro de cada una).
    #[test]
    fn huecos_al_azar() {
        let mut s = 0x2545_F491_4F6C_DD1Du64;
        let mut azar = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 53) as f64
        };
        for caso in 0..60 {
            let n = 2 + caso % 6;
            let lado = n as f64 * 10.0;
            let mut pts: Vec<P2> = vec![[0.0, 0.0], [lado, 0.0], [lado, lado], [0.0, lado]];
            let mut lazos = vec![vec![0, 1, 2, 3]];
            for i in 0..n {
                for j in 0..n {
                    if azar() < 0.25 {
                        continue;
                    }
                    let (cx, cy) = (5.0 + i as f64 * 10.0, 5.0 + j as f64 * 10.0);
                    let m = 3 + (azar() * 9.0) as usize;
                    let ini = pts.len();
                    for k in 0..m {
                        let a = k as f64 / m as f64 * std::f64::consts::TAU;
                        let r = 0.5 + 4.0 * azar();
                        pts.push([cx + r * a.cos(), cy + r * a.sin()]);
                    }
                    lazos.push((ini..pts.len()).collect());
                }
            }
            comprobar(&pts, &lazos, &format!("caso {caso}"));
        }
    }

    #[test]
    fn cuadrado_con_agujero() {
        let pts = vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [3.0, 3.0],
            [3.0, 1.0],
        ];
        let t = triangular(&pts, &[vec![0, 1, 2, 3], vec![4, 5, 6, 7]]);
        let a: f64 = t
            .iter()
            .map(|x| area(&[pts[x[0]], pts[x[1]], pts[x[2]]]).abs())
            .sum();
        assert!((a - 12.0).abs() < 1e-9, "area {a}");
        let t = triangular(&pts[..4], &[vec![3, 2, 1, 0]]);
        assert_eq!(t.len(), 2);
        // Entradas rotas: sin panico.
        let _ = triangular(&pts, &[vec![0, 0, 0], vec![1]]);
        let _ = triangular(&[], &[]);
        let _ = triangular(&[[0.0, 0.0]; 5], &[vec![0, 1, 2, 3, 4]]);
    }
}

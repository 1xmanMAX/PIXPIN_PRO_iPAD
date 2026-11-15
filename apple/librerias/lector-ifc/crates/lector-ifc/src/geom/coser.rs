//! **Coser** una malla que viene de fuera (un b-rep facetado, un modelo de
//! superficies, un conjunto de caras): los exportadores (Revit sobre todo)
//! triangulan cada cara por su cuenta y dos caras vecinas no siempre parten
//! su lado comun en los mismos puntos. La malla queda con rajas: un lado
//! largo de una cara frente a dos o tres cortos de la otra (una junta en T),
//! o un arco partido en tres frente al mismo arco partido en dos.
//!
//! Para un visor eso son bordes sueltos: los dibuja como aristas (rayitas
//! cortas a lo largo de una superficie lisa) y la malla, al no ser cerrada,
//! no se puede orientar por su volumen. Aqui:
//!
//! 1. se quitan los triangulos degenerados y los repetidos (el mismo
//!    triangulo dos veces, en el mismo sentido: Revit repite solidos enteros);
//! 2. cada lado suelto se parte en los vertices sueltos de enfrente que caen
//!    sobre el (o casi: a menos de una flecha de arco), de modo que los dos
//!    lados de la raja pasen por los mismos puntos.
//!
//! No se mueve ni se inventa ningun vertice: solo se parten triangulos. Todo
//! tiene tope: una malla con demasiados bordes sueltos se deja como viene.

use super::dispersion::{self, Conjunto, Mapa};
use super::malla::Constructor;
use super::mat::{self, V3};

/// Mas bordes sueltos que esto: no se cose (la malla es un colador).
const MAX_BORDES: usize = 400_000;
/// Comparaciones lado-vertice en total.
const MAX_PRUEBAS: usize = 120_000_000;

/// Lo que se hizo.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cosido {
    pub repetidos: usize,
    pub partidos: usize,
}

/// La clave de un punto tal como lo vera el visor (en f32).
#[cfg(test)]
fn clave(p: V3) -> [u32; 3] {
    p.map(|x| (x as f32 + 0.0).to_bits())
}

/// Cose la malla. `metros` es cuanto vale una unidad de la malla en metros
/// (para lo que se toma por redondeo del archivo: 0,02 mm).
pub(crate) fn coser(c: &mut Constructor, metros: f64) -> Cosido {
    let mut hecho = Cosido::default();
    if c.t.is_empty() {
        return hecho;
    }
    let (s, pos) = soldar(c);
    // 1. Fuera los degenerados y los repetidos.
    {
        let mut vistos: Conjunto<[u32; 3]> = dispersion::conjunto(c.t.len());
        let antes = c.t.len();
        let p = &c.p;
        c.t.retain(|t| {
            let v = [s[t[0] as usize], s[t[1] as usize], s[t[2] as usize]];
            if v[0] == v[1] || v[1] == v[2] || v[0] == v[2] {
                return false;
            }
            // Sin area (tres puntos en linea): no pinta nada, y su lado
            // largo tapa una junta en T que asi no se cose.
            let (a, b, d) = (p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]);
            let (ab, ad, bd) = (mat::resta(b, a), mat::resta(d, a), mat::resta(d, b));
            let n = mat::cruz(ab, ad);
            let largo2 = mat::punto(ab, ab)
                .max(mat::punto(ad, ad))
                .max(mat::punto(bd, bd));
            if mat::punto(n, n) <= largo2 * largo2 * 1e-18 {
                return false;
            }
            // El mismo ciclo empezando por el menor: conserva el sentido.
            let k = (0..3).min_by_key(|&k| v[k]).unwrap_or(0);
            vistos.insert([v[k], v[(k + 1) % 3], v[(k + 2) % 3]])
        });
        hecho.repetidos = antes - c.t.len();
    }
    hecho.partidos = partir_lados(c, &s, &pos, metros);
    if hecho.partidos > 0 {
        // Otra pasada: al partir un lado puede quedar a la vista otra junta.
        let (s, pos) = soldar(c);
        hecho.partidos += partir_lados(c, &s, &pos, metros);
    }
    hecho
}

/// Los vertices soldados por posicion: el id de cada uno y la posicion de
/// cada id. Dos puntos son el mismo si caen en la misma casilla de una
/// diezmillonesima de la malla: el mismo punto calculado por dos caminos
/// (un corte de una booleana) difiere en el ultimo decimal, y cerca de cero
/// eso son numeros distintos tambien en f32 (0 y -4,5e-13). Los puntos se
/// **ajustan** al primero de su casilla, para que quien reciba la malla los
/// vea iguales sin tolerancias.
fn soldar(c: &mut Constructor) -> (Vec<u32>, Vec<V3>) {
    let mut caja = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    for p in &c.p {
        for k in 0..3 {
            caja[k] = caja[k].min(p[k]);
            caja[k + 3] = caja[k + 3].max(p[k]);
        }
    }
    let diag = mat::largo([caja[3] - caja[0], caja[4] - caja[1], caja[5] - caja[2]]);
    let paso = if diag.is_finite() && diag > 0.0 {
        diag * 1e-7
    } else {
        1.0
    };
    let mut ids: Mapa<[i64; 3], u32> = dispersion::mapa(c.p.len() / 2);
    let mut pos: Vec<V3> = Vec::new();
    let mut s = Vec::with_capacity(c.p.len());
    for p in &mut c.p {
        // (Un punto no finito da una casilla cualquiera: no importa.)
        let k = p.map(|x| mat::redondear(x / paso));
        let id = *ids.entry(k).or_insert_with(|| {
            pos.push(*p);
            (pos.len() - 1) as u32
        });
        *p = pos[id as usize];
        s.push(id);
    }
    (s, pos)
}

/// Parte los lados sueltos en los vertices sueltos que caen sobre ellos.
/// Devuelve cuantos lados partio.
fn partir_lados(c: &mut Constructor, s: &[u32], pos: &[V3], metros: f64) -> usize {
    let lado = |t: &[u32; 3], j: usize| (s[t[j] as usize], s[t[(j + 1) % 3] as usize]);
    // Cada lado con su triangulo, ordenados: un lado suelto aparece una vez.
    // (Ordenar en vez de un mapa: mas rapido, y un archivo hostil no puede
    // hacerlo degenerar.)
    if c.t.len() > (u32::MAX / 4) as usize {
        return 0;
    }
    let mut lados: Vec<(u64, u32)> = Vec::with_capacity(c.t.len() * 3);
    for (k, t) in c.t.iter().enumerate() {
        for j in 0..3 {
            let (a, b) = lado(t, j);
            let clave = (u64::from(a.min(b)) << 32) | u64::from(a.max(b));
            lados.push((clave, (k as u32) * 4 + j as u32));
        }
    }
    lados.sort_unstable();
    // Los lados sueltos (triangulo, lado) y los pares de vecinos de borde.
    let mut sueltos: Vec<(u32, u8)> = Vec::new();
    let mut vecinos: Vec<(u32, u32)> = Vec::new();
    let mut i = 0;
    while i < lados.len() {
        let mut j = i + 1;
        while j < lados.len() && lados[j].0 == lados[i].0 {
            j += 1;
        }
        if j - i == 1 {
            let (clave, donde) = lados[i];
            let (a, b) = ((clave >> 32) as u32, clave as u32);
            sueltos.push((donde / 4, (donde % 4) as u8));
            vecinos.push((a, b));
            vecinos.push((b, a));
        }
        i = j;
    }
    drop(lados);
    if sueltos.is_empty() || sueltos.len() > MAX_BORDES {
        return 0;
    }
    vecinos.sort_unstable();
    let vecinos_de = |v: u32| -> &[(u32, u32)] {
        let ini = vecinos.partition_point(|x| x.0 < v);
        let fin = ini + vecinos[ini..].partition_point(|x| x.0 == v);
        &vecinos[ini..fin]
    };
    // Los vertices sueltos, su caja, y ordenados por el eje mas largo: para
    // cada lado se miran solo los que caen en su tramo de ese eje.
    let mut todos: Vec<u32> = vecinos.iter().map(|x| x.0).collect();
    todos.dedup();
    let mut caja = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    for &v in &todos {
        let p = pos[v as usize];
        for k in 0..3 {
            caja[k] = caja[k].min(p[k]);
            caja[k + 3] = caja[k + 3].max(p[k]);
        }
    }
    let diag = mat::largo([caja[3] - caja[0], caja[4] - caja[1], caja[5] - caja[2]]);
    if !(diag.is_finite() && diag > 0.0) {
        return 0;
    }
    let eje = (0..3)
        .max_by(|a, b| (caja[a + 3] - caja[*a]).total_cmp(&(caja[b + 3] - caja[*b])))
        .unwrap_or(0);
    todos.sort_unstable_by(|a, b| pos[*a as usize][eje].total_cmp(&pos[*b as usize][eje]));
    let coord: Vec<f64> = todos.iter().map(|v| pos[*v as usize][eje]).collect();
    // Lo exacto (una junta en T: el vertice esta sobre el lado, salvo el
    // redondeo del archivo) y lo que se admite como raja de un arco: hasta
    // una quinta parte del lado (la flecha de un arco de 90°).
    let justo = (diag * 1e-6).max(2e-5 / metros.max(1e-9));
    let mut pruebas = 0usize;
    // Los cortes: (triangulo, lado, t, vertice).
    let mut cortes: Vec<(u32, u8, f64, u32)> = Vec::new();
    for &(k, j) in &sueltos {
        let (a, b) = lado(&c.t[k as usize], j as usize);
        let (pa, pb) = (pos[a as usize], pos[b as usize]);
        let ab = mat::resta(pb, pa);
        let l2 = mat::punto(ab, ab);
        if !(l2 > 0.0) {
            continue;
        }
        let l = l2.sqrt();
        let tol = 0.2 * l;
        let (lo, hi) = (pa[eje].min(pb[eje]) - tol, pa[eje].max(pb[eje]) + tol);
        let ini = coord.partition_point(|x| *x < lo);
        if pruebas > MAX_PRUEBAS {
            break;
        }
        // Los otros dos ejes, para descartar pronto.
        let (e1, e2) = ((eje + 1) % 3, (eje + 2) % 3);
        let (lo1, hi1) = (pa[e1].min(pb[e1]) - tol, pa[e1].max(pb[e1]) + tol);
        let (lo2, hi2) = (pa[e2].min(pb[e2]) - tol, pa[e2].max(pb[e2]) + tol);
        for q in ini..todos.len() {
            if coord[q] > hi {
                break;
            }
            pruebas += 1;
            let v = todos[q];
            let pv = pos[v as usize];
            if pv[e1] < lo1 || pv[e1] > hi1 || pv[e2] < lo2 || pv[e2] > hi2 || v == a || v == b {
                continue;
            }
            let av = mat::resta(pv, pa);
            let t = mat::punto(av, ab) / l2;
            if !(t > 1e-9 && t < 1.0 - 1e-9) {
                continue;
            }
            let d = mat::largo(mat::resta(av, mat::por(ab, t)));
            if d > tol {
                continue;
            }
            // Ni pegado a un extremo (seria un triangulo sin area).
            if t * l <= d || (1.0 - t) * l <= d {
                continue;
            }
            if d > justo {
                // La raja de un arco: `v` se separa del lado como la flecha
                // de un arco, y su borde vuelve hacia la recta a los dos
                // lados (sus dos vecinos de borde quedan cerca de la recta y
                // menos separados que el, o del otro lado). Dos bordes que
                // solo corren paralelos (las dos caras de una lamina) no
                // cumplen: sus vecinos estan igual de lejos.
                let fuera = mat::por(mat::resta(av, mat::por(ab, t)), 1.0 / d);
                let cerca = vecinos_de(v)
                    .iter()
                    .filter(|x| {
                        let an = mat::resta(pos[x.1 as usize], pa);
                        let tn = mat::punto(an, ab) / l2;
                        let sep = mat::resta(an, mat::por(ab, tn));
                        mat::largo(sep) <= 2.0 * tol && mat::punto(sep, fuera) <= 0.5 * d
                    })
                    .count();
                if cerca < 2 {
                    continue;
                }
            }
            cortes.push((k, j, t, v));
        }
    }
    if cortes.is_empty() {
        return 0;
    }
    // Rehacer los triangulos cortados.
    let mut partidos = 0usize;
    let mut nuevos: Vec<[u32; 3]> = Vec::new();
    let mut quitar: Vec<u32> = Vec::new();
    cortes.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.total_cmp(&y.2)));
    let mut ini = 0;
    while ini < cortes.len() {
        let k = cortes[ini].0;
        let fin = ini + cortes[ini..].partition_point(|x| x.0 == k);
        let mut l: Vec<(u8, f64, u32)> = cortes[ini..fin].iter().map(|x| (x.1, x.2, x.3)).collect();
        ini = fin;
        let t = c.t[k as usize];
        let n0 = c.n[t[0] as usize];
        let (p0, p1, p2) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
        let Some(nt) = mat::unitario(mat::cruz(mat::resta(p1, p0), mat::resta(p2, p0))) else {
            continue;
        };
        l.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
        l.dedup_by(|x, y| x.0 == y.0 && x.2 == y.2);
        // El contorno con los vertices metidos: (indice en c.p, es nuevo).
        let base = c.p.len() as u32;
        let mut contorno: Vec<u32> = Vec::with_capacity(3 + l.len());
        let mut puntos_nuevos: Vec<V3> = Vec::with_capacity(l.len());
        let mut lados_cortados = 0;
        for j in 0..3u8 {
            contorno.push(t[j as usize]);
            let mut alguno = false;
            for x in l.iter().filter(|x| x.0 == j) {
                contorno.push(base + puntos_nuevos.len() as u32);
                puntos_nuevos.push(pos[x.2 as usize]);
                alguno = true;
            }
            lados_cortados += usize::from(alguno);
        }
        let punto = |i: u32| -> V3 {
            if i >= base {
                puntos_nuevos[(i - base) as usize]
            } else {
                c.p[i as usize]
            }
        };
        let mut tris: Vec<[u32; 3]> = Vec::with_capacity(contorno.len());
        let mut centro: Option<V3> = None;
        if lados_cortados == 1 {
            // Abanico desde el vertice de enfrente del lado cortado.
            let j = l[0].0 as usize;
            let apice = t[(j + 2) % 3];
            let ini = contorno.iter().position(|&i| i == t[j]).unwrap_or(0);
            let m = contorno.len();
            let cadena: Vec<u32> = (0..m)
                .map(|q| contorno[(ini + q) % m])
                .take_while(|&i| i != apice)
                .collect();
            for w in cadena.windows(2) {
                tris.push([w[0], w[1], apice]);
            }
        } else {
            let m = contorno.len() as f64;
            let cc = contorno
                .iter()
                .fold([0.0; 3], |a, &i| mat::suma(a, punto(i)))
                .map(|x| x / m);
            centro = Some(cc);
            let ic = base + puntos_nuevos.len() as u32;
            for q in 0..contorno.len() {
                tris.push([contorno[q], contorno[(q + 1) % contorno.len()], ic]);
            }
        }
        let punto2 = |i: u32| -> V3 {
            match centro {
                Some(cc) if i == base + puntos_nuevos.len() as u32 => cc,
                _ => punto(i),
            }
        };
        // Ninguno puede quedar del reves ni sin area: si pasa, el triangulo
        // se deja como estaba.
        let bien = tris.iter().all(|x| {
            let (a, b, d) = (punto2(x[0]), punto2(x[1]), punto2(x[2]));
            let n = mat::cruz(mat::resta(b, a), mat::resta(d, a));
            mat::punto(n, nt) > 0.0
        });
        if !bien {
            continue;
        }
        c.p.extend_from_slice(&puntos_nuevos);
        c.n.extend(std::iter::repeat_n(n0, puntos_nuevos.len()));
        if let Some(cc) = centro {
            c.p.push(cc);
            c.n.push(n0);
        }
        nuevos.extend(tris);
        quitar.push(k);
        partidos += lados_cortados;
    }
    if quitar.is_empty() {
        return 0;
    }
    quitar.sort_unstable();
    let mut q = 0usize;
    let mut k = 0u32;
    c.t.retain(|_| {
        let fuera = q < quitar.len() && quitar[q] == k;
        if fuera {
            q += 1;
        }
        k += 1;
        !fuera
    });
    c.t.extend(nuevos);
    partidos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn bordes_sueltos(c: &Constructor) -> usize {
        let mut n: std::collections::HashMap<([u32; 3], [u32; 3]), u32> = Default::default();
        for t in &c.t {
            for j in 0..3 {
                let (a, b) = (
                    clave(c.p[t[j] as usize]),
                    clave(c.p[t[(j + 1) % 3] as usize]),
                );
                *n.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        n.values().filter(|&&v| v != 2).count()
    }

    /// Un cubo con una cara partida en dos por la mitad de un lado (una
    /// junta en T con la cara vecina).
    fn cubo_con_junta() -> Constructor {
        let mut c = Constructor::default();
        let v = |x: f64, y: f64, z: f64| [x, y, z];
        // Abajo y arriba.
        c.cara(
            &[v(0., 0., 0.), v(0., 1., 0.), v(1., 1., 0.), v(1., 0., 0.)],
            &[],
        );
        c.cara(
            &[v(0., 0., 1.), v(1., 0., 1.), v(1., 1., 1.), v(0., 1., 1.)],
            &[],
        );
        // El frente (y = 0), en dos mitades: mete el punto (0.5, 0, 1).
        c.cara(
            &[v(0., 0., 0.), v(0.5, 0., 0.), v(0.5, 0., 1.), v(0., 0., 1.)],
            &[],
        );
        c.cara(
            &[v(0.5, 0., 0.), v(1., 0., 0.), v(1., 0., 1.), v(0.5, 0., 1.)],
            &[],
        );
        c.cara(
            &[v(1., 0., 0.), v(1., 1., 0.), v(1., 1., 1.), v(1., 0., 1.)],
            &[],
        );
        c.cara(
            &[v(1., 1., 0.), v(0., 1., 0.), v(0., 1., 1.), v(1., 1., 1.)],
            &[],
        );
        c.cara(
            &[v(0., 1., 0.), v(0., 0., 0.), v(0., 0., 1.), v(0., 1., 1.)],
            &[],
        );
        c
    }

    #[test]
    fn una_junta_en_t_se_cose() {
        let mut c = cubo_con_junta();
        assert!(bordes_sueltos(&c) > 0);
        let h = coser(&mut c, 1.0);
        assert!(h.partidos >= 2, "{h:?}");
        assert_eq!(bordes_sueltos(&c), 0);
        assert!((super::super::solidos::volumen(&c) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn los_triangulos_repetidos_se_quitan_y_los_opuestos_no() {
        let mut c = Constructor::default();
        let (a, b, d) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        c.triangulo(a, b, d);
        c.triangulo(b, d, a); // el mismo, empezando por otro vertice
        c.triangulo(a, d, b); // la otra cara de la lamina
        let h = coser(&mut c, 1.0);
        assert_eq!(h.repetidos, 1);
        assert_eq!(c.t.len(), 2);
    }

    #[test]
    fn un_arco_partido_distinto_a_cada_lado_se_cose() {
        // Dos bandas de un cilindro de radio 1: la de abajo parte el arco de
        // 60° en dos; la de arriba, en tres.
        let p = |g: f64, z: f64| [g.to_radians().cos(), g.to_radians().sin(), z];
        let mut c = Constructor::default();
        for (a, b) in [(0.0, 30.0), (30.0, 60.0)] {
            c.cara(&[p(a, 0.0), p(b, 0.0), p(b, 1.0), p(a, 1.0)], &[]);
        }
        for (a, b) in [(0.0, 20.0), (20.0, 40.0), (40.0, 60.0)] {
            c.cara(&[p(a, 1.0), p(b, 1.0), p(b, 2.0), p(a, 2.0)], &[]);
        }
        let antes = bordes_sueltos(&c);
        coser(&mut c, 1.0);
        // Quedan solo los lados de fuera (abajo 2, arriba 3 y dos en cada
        // costado): la raja del medio, cosida.
        let despues = bordes_sueltos(&c);
        assert!(despues < antes, "{antes} -> {despues}");
        assert_eq!(despues, 2 + 3 + 4);
    }

    #[test]
    fn dos_laminas_separadas_no_se_cosen() {
        // Dos cuadrados paralelos a 5 cm, de 1 m: sus bordes corren juntos
        // pero no son una raja.
        let mut c = Constructor::default();
        c.cara(
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            &[],
        );
        c.cara(
            &[
                [0.2, 0.0, 0.05],
                [0.8, 0.0, 0.05],
                [0.8, 0.9, 0.05],
                [0.2, 0.9, 0.05],
            ],
            &[],
        );
        let h = coser(&mut c, 1.0);
        assert_eq!(h, Cosido::default());
    }
}

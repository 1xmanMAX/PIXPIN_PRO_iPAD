//! **Orejas**: triangular un poligono simple (los huecos ya unidos con
//! puentes) cortando triangulos convexos sin otro vertice dentro.
//!
//! Hay dos, la de cada lector, que dan triangulos distintos (otra
//! tolerancia, otro orden de corte) y no se mezclan: cambiar una por otra
//! cambiaria las mallas que ya se guardan.
//!
//! - [`por_reflejos`] (`lector-ifc`): sigue alrededor del poligono y prueba
//!   cada oreja solo contra los reflejos (con rejilla si son muchos).
//! - [`primera`] (`lector-rvt`): en cada vuelta, la primera oreja desde el
//!   principio, recordando por que un vertice no lo era.

/// Un punto del plano.
pub type V2 = [f64; 2];
/// Un punto del plano (el nombre de `lector-rvt`).
pub type P2 = [f64; 2];

/// El doble del area con signo de `a, b, c` (positiva antihoraria).
#[inline]
pub fn area2(a: V2, b: V2, c: V2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// `q` en el triangulo `a, b, c` o en su borde (sin tolerancia, con
/// cualquier sentido).
pub fn dentro_o_borde(a: V2, b: V2, c: V2, q: V2) -> bool {
    let s = area2(a, b, c);
    let (d1, d2, d3) = (area2(a, b, q), area2(b, c, q), area2(c, a, q));
    if s >= 0.0 {
        d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
    } else {
        d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0
    }
}

fn mismo(a: V2, b: V2) -> bool {
    a[0] == b[0] && a[1] == b[1]
}

/// Con mas reflejos que esto, se buscan por una rejilla.
const REFLEJOS_REJILLA: usize = 48;

/// Corta orejas probando cada una solo contra los vertices reflejos que
/// quedan (con rejilla si son muchos; ver [`Reflejos`]). Es la de
/// `lector-ifc`: un triangulo con area menor que `eps_area` es colineal y
/// su vertice sobra; sin oreja limpia, se corta la que toque. Indices en
/// `p`; todo en sentido antihorario.
pub fn por_reflejos(p: &[V2], poli: &[u32], eps_area: f64) -> Vec<[u32; 3]> {
    orejas_con(p, poli, eps_area, REFLEJOS_REJILLA)
}

/// Los vertices reflejos que quedan, para preguntar cuales caen en un
/// triangulo. Solo un reflejo puede estorbar a una oreja; uno convexo no
/// vuelve a ser reflejo salvo con datos raros (puntos repetidos, cortes
/// forzados), asi que el conjunto casi solo se achica: se borra perezoso
/// (quien pregunta mira si sigue vivo y reflejo).
///
/// Con pocos, una lista. Con muchos (un contorno muy concavo: un peine, una
/// estrella, una planta con miles de entrantes), una rejilla fija de cubos
/// sobre la caja del poligono: cada oreja mira solo los cubos que toca su
/// caja. Que vertices estorban no depende de en que orden se miren, asi que
/// el resultado es el mismo con las dos.
struct Reflejos {
    lista: Vec<usize>,
    rejilla: Option<Rejilla>,
}

/// Cubos en filas (CSR): `ini[c]..ini[c + 1]` en `ids`. Los que se vuelven
/// reflejos despues van en `extra`.
struct Rejilla {
    o: V2,
    inv: V2,
    nx: usize,
    ny: usize,
    ini: Vec<u32>,
    ids: Vec<u32>,
    extra: Vec<usize>,
}

impl Rejilla {
    fn nueva(pts: &[V2], ids: &[usize]) -> Option<Rejilla> {
        let mut caja = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in pts {
            if !(q[0].is_finite() && q[1].is_finite()) {
                return None;
            }
            caja = [
                caja[0].min(q[0]),
                caja[1].min(q[1]),
                caja[2].max(q[0]),
                caja[3].max(q[1]),
            ];
        }
        let (w, h) = (caja[2] - caja[0], caja[3] - caja[1]);
        if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
            return None;
        }
        // Del orden de un reflejo por cubo, con la forma de la caja.
        let n = ids.len().max(1) as f64;
        let lado = (w * h / n).sqrt();
        // Sin pasarse de cubos con una caja muy alargada.
        let tope = 4 * ids.len() + 16;
        let nx = ((w / lado).ceil() as usize).clamp(1, tope);
        let ny = ((h / lado).ceil() as usize).clamp(1, (tope / nx).max(1));
        let mut r = Rejilla {
            o: [caja[0], caja[1]],
            inv: [nx as f64 / w, ny as f64 / h],
            nx,
            ny,
            ini: vec![0; nx * ny + 1],
            ids: vec![0; ids.len()],
            extra: Vec::new(),
        };
        for &k in ids {
            let c = r.celda(pts[k]);
            r.ini[c + 1] += 1;
        }
        for c in 0..nx * ny {
            r.ini[c + 1] += r.ini[c];
        }
        let mut pos = r.ini.clone();
        for &k in ids {
            let c = r.celda(pts[k]);
            r.ids[pos[c] as usize] = k as u32;
            pos[c] += 1;
        }
        Some(r)
    }

    /// La columna y la fila de `q` (fuera de la caja, la del borde).
    #[inline]
    fn cx(&self, x: f64) -> usize {
        (((x - self.o[0]) * self.inv[0]) as usize).min(self.nx - 1)
    }
    #[inline]
    fn cy(&self, y: f64) -> usize {
        (((y - self.o[1]) * self.inv[1]) as usize).min(self.ny - 1)
    }
    #[inline]
    fn celda(&self, q: V2) -> usize {
        self.cy(q[1]) * self.nx + self.cx(q[0])
    }
}

impl Reflejos {
    fn nuevos(pts: &[V2], reflejo: &[bool], umbral: usize) -> Reflejos {
        let lista: Vec<usize> = (0..reflejo.len()).filter(|&k| reflejo[k]).collect();
        let rejilla = if lista.len() > umbral {
            Rejilla::nueva(pts, &lista)
        } else {
            None
        };
        Reflejos {
            lista: if rejilla.is_some() { Vec::new() } else { lista },
            rejilla,
        }
    }

    /// `k` paso a ser reflejo.
    fn agregar(&mut self, k: usize) {
        match &mut self.rejilla {
            Some(r) => r.extra.push(k),
            None => self.lista.push(k),
        }
    }

    /// Quita lo muerto si la lista crecio de mas.
    fn limpiar(&mut self, vigente: impl Fn(usize) -> bool, quedan: usize) {
        let l = match &mut self.rejilla {
            Some(r) => &mut r.extra,
            None => &mut self.lista,
        };
        if l.len() > 2 * quedan.max(8) {
            l.retain(|&k| vigente(k));
            l.sort_unstable();
            l.dedup();
        }
    }

    /// Algun `k` con `estorba(k)` que pueda caer en la caja de `t`.
    fn alguno(&self, t: [V2; 3], mut estorba: impl FnMut(usize) -> bool) -> bool {
        let Some(r) = &self.rejilla else {
            return self.lista.iter().any(|&k| estorba(k));
        };
        if r.extra.iter().any(|&k| estorba(k)) {
            return true;
        }
        let (x0, x1) = (
            t[0][0].min(t[1][0]).min(t[2][0]),
            t[0][0].max(t[1][0]).max(t[2][0]),
        );
        let (y0, y1) = (
            t[0][1].min(t[1][1]).min(t[2][1]),
            t[0][1].max(t[1][1]).max(t[2][1]),
        );
        // Un triangulo con un punto no finito no tiene nada dentro.
        if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) {
            return false;
        }
        let (c0, c1) = (r.cx(x0), r.cx(x1));
        for fila in r.cy(y0)..=r.cy(y1) {
            let base = fila * r.nx;
            let (a, b) = (r.ini[base + c0] as usize, r.ini[base + c1 + 1] as usize);
            if r.ids[a..b].iter().any(|&k| estorba(k as usize)) {
                return true;
            }
        }
        false
    }
}

fn orejas_con(p: &[V2], poli: &[u32], eps_area: f64, umbral: usize) -> Vec<[u32; 3]> {
    let n = poli.len();
    if n < 3 {
        return Vec::new();
    }
    let mut prev: Vec<usize> = (0..n).map(|k| (k + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|k| (k + 1) % n).collect();
    let mut vivo = vec![true; n];
    let mut quedan = n;
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let pt = |k: usize| p[poli[k] as usize];
    let es_reflejo =
        |prev: &[usize], next: &[usize], k: usize| area2(pt(prev[k]), pt(k), pt(next[k])) <= 0.0;
    let mut reflejo: Vec<bool> = (0..n).map(|k| es_reflejo(&prev, &next, k)).collect();
    let pts: Vec<V2> = (0..n).map(pt).collect();
    let mut reflejos = Reflejos::nuevos(&pts, &reflejo, umbral);
    let mut i = 0;
    let mut fallos = 0;
    while quedan > 3 {
        let (a, b, c) = (prev[i], i, next[i]);
        let ar = area2(pt(a), pt(b), pt(c));
        let mut cortar = false;
        if ar.abs() <= eps_area {
            // Colineal: el vertice sobra (sin triangulo).
            vivo[b] = false;
            next[a] = c;
            prev[c] = a;
            quedan -= 1;
            for k in [a, c] {
                let r = es_reflejo(&prev, &next, k);
                if r && !reflejo[k] {
                    reflejos.agregar(k);
                }
                reflejo[k] = r;
            }
            i = a;
            fallos = 0;
            continue;
        }
        if ar > 0.0 {
            let (pa, pb, pc) = (pt(a), pt(b), pt(c));
            reflejos.limpiar(|k| vivo[k] && reflejo[k], quedan);
            // Solo los reflejos pueden estorbar.
            cortar = !reflejos.alguno([pa, pb, pc], |k| {
                if !vivo[k] || !reflejo[k] || k == a || k == b || k == c {
                    return false;
                }
                let q = pts[k];
                !mismo(q, pa) && !mismo(q, pb) && !mismo(q, pc) && dentro_o_borde(pa, pb, pc, q)
            });
        }
        if !cortar && fallos > quedan {
            // No queda ninguna oreja limpia: se corta esta igual.
            cortar = true;
        }
        if cortar {
            if ar > 0.0 || fallos > quedan {
                out.push([poli[a], poli[b], poli[c]]);
            }
            vivo[b] = false;
            next[a] = c;
            prev[c] = a;
            quedan -= 1;
            for k in [a, c] {
                let r = es_reflejo(&prev, &next, k);
                if r && !reflejo[k] {
                    reflejos.agregar(k);
                }
                reflejo[k] = r;
            }
            i = c;
            fallos = 0;
        } else {
            i = next[i];
            fallos += 1;
        }
    }
    let k = (0..n).find(|&k| vivo[k]).unwrap_or(0);
    let (a, b, c) = (k, next[k], next[next[k]]);
    if area2(pt(a), pt(b), pt(c)).abs() > eps_area {
        out.push([poli[a], poli[b], poli[c]]);
    }
    // Todo en sentido antihorario.
    for t in &mut out {
        if area2(p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]) < 0.0 {
            t.swap(1, 2);
        }
    }
    out
}

fn cruz(o: P2, a: P2, b: P2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}
/// Si el vertice del sitio `j` (en `q`, con sus vecinos en `qa` y `qs`)
/// impide cortar la oreja `a, b, c` (antihoraria).
///
/// Lo impide si cae **dentro** o sobre la diagonal `c–a`. Sobre los lados
/// `a–b` y `b–c`, o justo en una esquina (los dos extremos de un puente a un
/// agujero estan dos veces en el poligono, con las mismas coordenadas),
/// depende de por donde sigue el poligono desde el: lo impide solo si uno
/// de sus dos lados entra en el triangulo.
///
/// Antes un vertice con las coordenadas de una esquina no contaba nunca: la
/// oreja se cortaba aunque el agujero colgara de esa esquina hacia dentro, y
/// la cara salia con triangulos encima del agujero.
fn impide(q: P2, qa: P2, qs: P2, a: P2, b: P2, c: P2) -> bool {
    // «Sobre el lado» con holgura: tras cortar orejas a lo largo de una
    // misma recta (el ala de un perfil), un vertice que estaba justo en ella
    // queda a 1e-15 de un lado o del otro, y lo que cuenta es por donde
    // sigue el poligono desde el.
    const EPS: f64 = 1e-12;
    let s = [cruz(a, b, q), cruz(b, c, q), cruz(c, a, q)];
    if s[0] < -EPS || s[1] < -EPS || s[2] < -EPS {
        return false;
    }
    if s[0] > EPS && s[1] > EPS && s[2] > EPS {
        return true;
    }
    // Sobre la diagonal `c–a` (sin ser una de sus puntas): la diagonal
    // pasaria por encima de un vertice. Aunque no pise nada, ese vertice es
    // de la cara vecina (los puntos de un arco en el borde de un cilindro) y
    // la junta quedaria en T.
    if s[2] <= EPS && q != a && q != c {
        return true;
    }
    // En el borde: `q + t·(v - q)` queda dentro para un `t` pequeño si va a
    // la izquierda de cada lado sobre el que esta `q`.
    let lados = [(a, b), (b, c), (c, a)];
    let entra = |v: P2| {
        (0..3).all(|k| {
            s[k] > EPS || {
                let (p0, p1) = lados[k];
                (p1[0] - p0[0]) * (v[1] - q[1]) - (p1[1] - p0[1]) * (v[0] - q[0]) > EPS
            }
        })
    };
    entra(qa) || entra(qs)
}

/// Lo que se sabe de un vertice que no es oreja: con que vecinos se miro y
/// que lo impide (otro vertice, con los vecinos que tenia; o nada si es
/// reflejo). Mientras nada de eso cambie, sigue sin ser oreja: no hace falta
/// volver a mirarlo.
#[derive(Clone, Copy)]
struct Visto {
    prev: usize,
    next: usize,
    estorba: Option<(usize, usize, usize)>,
}

/// Corta orejas: en cada vuelta, la primera desde el principio del
/// poligono. Un vertice que no era oreja se salta mientras siga lo que lo
/// impedia, y los vertices quitados salen de una lista enlazada en vez de
/// mover el resto. Es la de `lector-rvt` (las caras de Revit): `poli` ya
/// antihorario; puede traer puentes a sus agujeros (vertices repetidos).
///
/// Los triangulos cubren el poligono sin pisarse: su area suma la del
/// contorno (ver las pruebas).
pub fn primera(pts: &[P2], poli: &[usize]) -> Vec<[usize; 3]> {
    primera_con(pts, poli, false)
}

/// Como [`primera`], para una cara curva triangulada en sus (u, v): un
/// vertice colineal **entre** sus dos vecinos no sobra sin mas, deja su
/// triangulo (sin area en (u, v), pero no en la superficie). Los puntos de
/// un arco del borde de una rampa helicoidal estan en fila en (u, v); sin
/// su triangulo la cara iba por la cuerda y la losa quedaba abierta entre el
/// arco y la cuerda (13-nov-2026: el corte de la rampa del aparcamiento de
/// las muestras salia con rayas sueltas y los arcos de sus muros rotos).
pub fn primera_curva(pts: &[P2], poli: &[usize]) -> Vec<[usize; 3]> {
    primera_con(pts, poli, true)
}

fn primera_con(pts: &[P2], poli: &[usize], curva: bool) -> Vec<[usize; 3]> {
    let n0 = poli.len();
    let mut out = Vec::with_capacity(n0.saturating_sub(2));
    if n0 < 3 {
        return out;
    }
    let mut prev: Vec<usize> = (0..n0).map(|k| (k + n0 - 1) % n0).collect();
    let mut next: Vec<usize> = (0..n0).map(|k| (k + 1) % n0).collect();
    let mut vivo = vec![true; n0];
    let mut visto: Vec<Option<Visto>> = vec![None; n0];
    let mut cabeza = 0usize;
    let mut n = n0;
    let mut guardia = 0usize;
    fn quitar(
        k: usize,
        prev: &mut [usize],
        next: &mut [usize],
        vivo: &mut [bool],
        cabeza: &mut usize,
    ) {
        vivo[k] = false;
        let (p, q) = (prev[k], next[k]);
        next[p] = q;
        prev[q] = p;
        if *cabeza == k {
            *cabeza = q;
        }
    }
    let pt = |k: usize| pts[poli[k]];
    // El tope va con los vertices del principio: cada vuelta quita uno o
    // termina. Antes se comparaba con los que **quedaban** (`n * n + 16`), y
    // con 36 puntos o mas se llegaba antes de acabar: la cara perdia su
    // ultimo trozo (un perfil en I se quedaba sin un cuadrilatero; una losa
    // de cien puntos, sin un octogono).
    while n > 3 && guardia < n0 + 16 {
        guardia += 1;
        let mut cortado = false;
        let mut k = cabeza;
        let vivos = n;
        for _ in 0..vivos {
            let (a_, c_) = (prev[k], next[k]);
            if let Some(v) = visto[k]
                && v.prev == a_
                && v.next == c_
                && v.estorba
                    .is_none_or(|(j, ja, js)| vivo[j] && prev[j] == ja && next[j] == js)
            {
                k = c_;
                continue;
            }
            let (a, b, c) = (pt(a_), pt(k), pt(c_));
            let cv = cruz(a, b, c);
            if cv <= 1e-14 {
                // Sin area (colineal, o una punta que va y vuelve por el
                // mismo sitio: lo que queda de un puente): el vertice sobra.
                if cv.abs() <= 1e-14 {
                    // En una cara curva, el de en medio de una fila deja su
                    // triangulo (no la punta de un puente: va y vuelve).
                    let entre = (a[0] - b[0]) * (c[0] - b[0]) + (a[1] - b[1]) * (c[1] - b[1]) < 0.0;
                    if curva
                        && entre
                        && poli[a_] != poli[k]
                        && poli[k] != poli[c_]
                        && poli[a_] != poli[c_]
                    {
                        out.push([poli[a_], poli[k], poli[c_]]);
                    }
                    quitar(k, &mut prev, &mut next, &mut vivo, &mut cabeza);
                    n -= 1;
                    cortado = true;
                    break;
                }
                visto[k] = Some(Visto {
                    prev: a_,
                    next: c_,
                    estorba: None,
                });
                k = c_;
                continue;
            }
            // El primero (en el orden del poligono) que lo impide.
            let mut estorba = None;
            let mut j = cabeza;
            for _ in 0..n {
                if j != a_ && j != k && j != c_ && impide(pt(j), pt(prev[j]), pt(next[j]), a, b, c)
                {
                    estorba = Some((j, prev[j], next[j]));
                    break;
                }
                j = next[j];
            }
            if estorba.is_none() {
                out.push([poli[a_], poli[k], poli[c_]]);
                quitar(k, &mut prev, &mut next, &mut vivo, &mut cabeza);
                n -= 1;
                cortado = true;
                break;
            }
            visto[k] = Some(Visto {
                prev: a_,
                next: c_,
                estorba,
            });
            k = c_;
        }
        if !cortado {
            // Sin orejas limpias (un poligono que se pisa): se corta la
            // esquina convexa con menos metido dentro, la mas chica si
            // empatan, y se sigue. Antes se cerraba con un abanico desde el
            // primer vertice, que cruzaba la cara entera.
            let mut mejor: Option<(usize, usize, f64)> = None;
            let mut k = cabeza;
            for _ in 0..n {
                let (a, b, c) = (pt(prev[k]), pt(k), pt(next[k]));
                let cv = cruz(a, b, c);
                if cv > 1e-14 {
                    let mut dentro = 0usize;
                    let mut j = cabeza;
                    for _ in 0..n {
                        let q = pt(j);
                        if cruz(a, b, q) > 0.0 && cruz(b, c, q) > 0.0 && cruz(c, a, q) > 0.0 {
                            dentro += 1;
                        }
                        j = next[j];
                    }
                    if mejor.is_none_or(|m| (dentro, cv) < (m.1, m.2)) {
                        mejor = Some((k, dentro, cv));
                    }
                }
                k = next[k];
            }
            let Some((k, _, _)) = mejor else {
                // Ni una esquina convexa: lo que queda no tiene area util.
                return out;
            };
            out.push([poli[prev[k]], poli[k], poli[next[k]]]);
            quitar(k, &mut prev, &mut next, &mut vivo, &mut cabeza);
            n -= 1;
        }
    }
    let (a, b, c) = (cabeza, next[cabeza], next[next[cabeza]]);
    if n == 3 && cruz(pt(a), pt(b), pt(c)) > 1e-14 {
        out.push([poli[a], poli[b], poli[c]]);
    } else if n == 3
        && curva
        && poli[a] != poli[b]
        && poli[b] != poli[c]
        && poli[a] != poli[c]
        && cruz(pt(a), pt(b), pt(c)).abs() <= 1e-14
    {
        // Los tres ultimos en fila: en la superficie, un triangulo.
        out.push([poli[a], poli[b], poli[c]]);
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un generador sin dependencias (xorshift).
    fn azar(s: &mut u64) -> f64 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Contornos muy concavos (estrellas con puntas al azar, peines, con
    /// puntos repetidos y colineales): con rejilla y con lista salen los
    /// mismos triangulos.
    #[test]
    fn rejilla_igual_que_lista() {
        let mut s = 0x9E37_79B9_7F4A_7C15u64;
        for caso in 0..300 {
            let n = 8 + (azar(&mut s) * 600.0) as usize;
            let mut pts: Vec<V2> = Vec::with_capacity(n);
            match caso % 3 {
                0 => {
                    for k in 0..n {
                        let a = k as f64 / n as f64 * std::f64::consts::TAU;
                        let r = if k % 2 == 0 {
                            10.0
                        } else {
                            1.0 + 8.0 * azar(&mut s)
                        };
                        pts.push([r * a.cos(), r * a.sin()]);
                    }
                }
                1 => {
                    // Un peine: dientes de alto al azar sobre una base.
                    let d = n / 4;
                    for k in 0..d {
                        let x = k as f64;
                        let h = 1.0 + 5.0 * azar(&mut s);
                        pts.extend([[x, 0.5], [x, h], [x + 0.5, h], [x + 0.5, 0.5]]);
                    }
                    pts.push([d as f64, 0.0]);
                    pts.push([0.0, 0.0]);
                    pts.reverse();
                }
                _ => {
                    for k in 0..n {
                        let a = k as f64 / n as f64 * std::f64::consts::TAU;
                        let r = 2.0 + 8.0 * azar(&mut s);
                        // Puntos repetidos de vez en cuando.
                        let r = if k % 17 == 3 { 5.0 } else { r };
                        pts.push([
                            (r * a.cos() * 64.0).round() / 64.0,
                            (r * a.sin() * 64.0).round() / 64.0,
                        ]);
                        if k % 29 == 5 {
                            pts.push(pts[pts.len() - 1]);
                        }
                    }
                }
            }
            let poli: Vec<u32> = (0..pts.len() as u32).collect();
            let lista = orejas_con(&pts, &poli, 1e-12, usize::MAX);
            let rejilla = orejas_con(&pts, &poli, 1e-12, 0);
            assert_eq!(lista, rejilla, "caso {caso}");
        }
    }

    fn area_de(pts: &[P2], poli: &[usize]) -> f64 {
        (0..poli.len())
            .map(|k| {
                let (a, b) = (pts[poli[k]], pts[poli[(k + 1) % poli.len()]]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    }

    /// Los triangulos cubren el poligono sin pisarse: todos antihorarios y
    /// su area suma la del contorno.
    fn comprobar(pts: &[P2], poli: &[usize], que: &str) {
        let t = primera(pts, poli);
        let mut suma = 0.0;
        for x in &t {
            let a = cruz(pts[x[0]], pts[x[1]], pts[x[2]]) / 2.0;
            assert!(a > 0.0, "{que}: un triangulo al reves o sin area ({a})");
            suma += a;
        }
        let area = area_de(pts, poli);
        assert!(
            (suma - area).abs() <= 1e-9 * area.abs().max(1.0),
            "{que}: los triangulos suman {suma} y el contorno mide {area}"
        );
    }

    /// Estrellas y peines de muchos puntos. Con 36 o mas, el tope de vueltas
    /// (que se comparaba con los vertices que quedaban) cortaba antes de
    /// acabar y la cara perdia su ultimo trozo.
    #[test]
    fn primera_cubre_el_contorno_entero() {
        let mut s = 0x2545_F491_4F6C_DD1Du64;
        for caso in 0..300 {
            let n = 3 + (azar(&mut s) * 400.0) as usize;
            let mut pts: Vec<P2> = Vec::new();
            if caso % 3 == 0 {
                // Un peine: dientes de alto al azar sobre una base (muchos
                // lados sobre la misma recta).
                let d = (n / 4).max(1);
                for k in 0..d {
                    let x = k as f64;
                    let h = 1.0 + (azar(&mut s) * 5.0).round();
                    pts.extend([[x, 0.5], [x, h], [x + 0.5, h], [x + 0.5, 0.5]]);
                }
                pts.push([d as f64, 0.0]);
                pts.push([0.0, 0.0]);
                pts.reverse();
            } else {
                for k in 0..n {
                    let a = k as f64 / n as f64 * std::f64::consts::TAU;
                    let r = if caso % 3 == 1 {
                        2.0 + 8.0 * azar(&mut s)
                    } else {
                        10.0 - (k % 2) as f64 * 7.0 * azar(&mut s)
                    };
                    pts.push([r * a.cos(), r * a.sin()]);
                }
            }
            let poli: Vec<usize> = (0..pts.len()).collect();
            comprobar(&pts, &poli, &format!("caso {caso} ({} puntos)", pts.len()));
        }
    }

    /// Un perfil en I con sus acuerdos (36 puntos): justo donde el tope de
    /// antes dejaba un cuadrilatero sin triangular.
    #[test]
    fn un_perfil_en_i_de_36_puntos_queda_entero() {
        let (ala, alma, alto, ancho, r) = (0.03, 0.02, 0.54, 1.0, 0.025);
        let mut pts: Vec<P2> = Vec::new();
        // Un cuarto (arriba a la derecha) y sus espejos.
        let mut cuarto: Vec<P2> = vec![[alma / 2.0, alto / 2.0 - ala - r]];
        for k in 1..7 {
            let a = k as f64 / 7.0 * std::f64::consts::FRAC_PI_2;
            cuarto.push([
                alma / 2.0 + r - r * a.cos(),
                alto / 2.0 - ala - r + r * a.sin(),
            ]);
        }
        cuarto.push([alma / 2.0 + r, alto / 2.0 - ala]);
        cuarto.push([ancho / 2.0, alto / 2.0 - ala]);
        cuarto.push([ancho / 2.0, alto / 2.0]);
        pts.extend(cuarto.iter().copied());
        pts.extend(cuarto.iter().rev().map(|p| [-p[0], p[1]]));
        pts.extend(cuarto.iter().map(|p| [-p[0], -p[1]]));
        pts.extend(cuarto.iter().rev().map(|p| [p[0], -p[1]]));
        assert!(pts.len() >= 36);
        let poli: Vec<usize> = (0..pts.len()).collect();
        comprobar(&pts, &poli, "perfil en I");
    }

    /// Un cuadrado con un agujero ya unido por un puente: los dos extremos
    /// del puente estan dos veces. Una oreja en la esquina del puente no
    /// vale si el agujero cuelga de ella hacia dentro.
    #[test]
    fn un_puente_no_deja_triangulos_sobre_el_agujero() {
        let pts: Vec<P2> = vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
            // El agujero, horario.
            [3.0, 3.0],
            [3.0, 1.0],
            [1.0, 1.0],
            [1.0, 3.0],
        ];
        // Por cada esquina del contorno y cada vertice del agujero que se
        // vean, el puente entre ellos.
        for (c, h) in [(2, 4), (1, 5), (0, 6), (3, 7)] {
            let mut poli: Vec<usize> = (0..=c).collect();
            poli.extend((0..=4).map(|j| 4 + (h - 4 + j) % 4));
            poli.extend(c..4);
            let t = primera(&pts, &poli);
            let suma: f64 = t
                .iter()
                .map(|x| cruz(pts[x[0]], pts[x[1]], pts[x[2]]) / 2.0)
                .sum();
            assert!((suma - 12.0).abs() < 1e-9, "puente {c}-{h}: {suma}");
            for x in &t {
                let g = [
                    (pts[x[0]][0] + pts[x[1]][0] + pts[x[2]][0]) / 3.0,
                    (pts[x[0]][1] + pts[x[1]][1] + pts[x[2]][1]) / 3.0,
                ];
                assert!(
                    !(g[0] > 1.0 && g[0] < 3.0 && g[1] > 1.0 && g[1] < 3.0),
                    "puente {c}-{h}: un triangulo dentro del agujero"
                );
            }
        }
    }

    /// Entradas rotas (se cruzan, puntos repetidos, todo en una recta): sin
    /// panico, sin colgarse y con indices validos.
    #[test]
    fn primera_aguanta_poligonos_rotos() {
        let mut s = 0x9E37_79B9_7F4A_7C15u64;
        for caso in 0..200 {
            let n = 3 + (azar(&mut s) * 80.0) as usize;
            let mut pts: Vec<P2> = (0..n)
                .map(|_| [(azar(&mut s) * 8.0).round(), (azar(&mut s) * 8.0).round()])
                .collect();
            if caso % 4 == 0 {
                for p in &mut pts {
                    p[1] = 0.0;
                }
            }
            let poli: Vec<usize> = (0..n).collect();
            let t = primera(&pts, &poli);
            assert!(t.len() <= n);
            assert!(t.iter().flatten().all(|i| *i < n));
        }
    }

    #[test]
    fn en_una_cara_curva_los_puntos_en_fila_dejan_su_triangulo() {
        // El cuadrado (u, v) de una reglada: abajo cuatro puntos en fila (un arco en la superficie), arriba dos.
        let pts: Vec<P2> = vec![
            [0.0, 0.0],
            [1.0 / 3.0, 0.0],
            [2.0 / 3.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
        ];
        let poli: Vec<usize> = (0..pts.len()).collect();
        let curva = primera_curva(&pts, &poli);
        // Todos los puntos del borde en algun triangulo: ninguno se salta por ir en fila.
        for k in 0..pts.len() {
            assert!(
                curva.iter().any(|t| t.contains(&k)),
                "el punto {k} se quedo fuera"
            );
        }
        let area: f64 = curva
            .iter()
            .map(|t| cruz(pts[t[0]], pts[t[1]], pts[t[2]]).abs() / 2.0)
            .sum();
        assert!((area - 1.0).abs() < 1e-12);
        // Un triangulo con un punto en mitad de un lado: en una cara curva, dos triangulos; en una plana, la de
        // siempre lo quita (caso negativo: alli no hay superficie que cubrir y no deja ninguno sin area).
        let t: Vec<P2> = vec![[0.5, 0.0], [1.0, 0.0], [0.0, 1.0], [0.0, 0.0]];
        let pt: Vec<usize> = (0..t.len()).collect();
        assert_eq!(primera_curva(&t, &pt).len(), 2);
        let plana = primera(&t, &pt);
        assert_eq!(plana.len(), 1);
        assert!(
            plana
                .iter()
                .all(|q| cruz(t[q[0]], t[q[1]], t[q[2]]).abs() > 1e-14)
        );
    }
}

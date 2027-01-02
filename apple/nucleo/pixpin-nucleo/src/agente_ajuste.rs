//! **Que la marca quede centrada en lo que señala** (el usuario, 2-ene-2027:
//! «lo que quiere resaltar está dentro, pero en un ladito… y lo que está en
//! diagonal, también en diagonal»).
//!
//! El modelo dice mas o menos donde, mirando una foto; aqui se mira la foto de
//! verdad: que hay dibujado en ese sitio, su caja justa y su inclinacion. Un
//! numero, una ecuacion o una cota quedan en el centro y con el aire igual por
//! todos lados, aunque el modelo se desviara un poco.

use pindesk_codec::ImagenRgba;

/// Una caja que puede estar girada: su centro, lo que mide a lo largo y a lo
/// ancho, y lo que gira (radianes, en el sentido de las agujas; y hacia abajo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ajustada {
    pub cx: f64,
    pub cy: f64,
    pub largo: f64,
    pub ancho: f64,
    pub giro: f64,
}

impl Ajustada {
    pub fn de_caja([x, y, w, h]: [f64; 4]) -> Ajustada {
        Ajustada { cx: x + w / 2.0, cy: y + h / 2.0, largo: w, ancho: h, giro: 0.0 }
    }

    /// Las esquinas, empezando por la de arriba a la izquierda y como las agujas.
    pub fn esquinas(&self) -> [(f64, f64); 4] {
        let (s, c) = self.giro.sin_cos();
        let (a, b) = (self.largo / 2.0, self.ancho / 2.0);
        [(-a, -b), (a, -b), (a, b), (-a, b)].map(|(x, y)| (self.cx + x * c - y * s, self.cy + x * s + y * c))
    }
}

/// Lo mas que se mira alrededor, en proporcion al lado de la caja.
const ALREDEDOR: f64 = 0.45;
/// Cuanto tiene que cambiar un color del fondo para ser dibujo (suma de RGB).
const CONTRASTE: i32 = 96;
/// Si casi todo es dibujo (una foto), no hay nada que buscar.
const DEMASIADO: f64 = 0.55;
/// Lo mayor que se analiza de lado: mas no da mas precision que se note.
const LADO: f64 = 900.0;

/// Un trozo de dibujo unido.
#[derive(Debug, Clone)]
struct Mancha {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    puntos: Vec<(i32, i32)>,
    dentro: usize,
}

/// **Ajusta `caja`** (`x, y, ancho, alto` en pixeles de `img`) a lo dibujado.
/// `None`: no hay nada claro; se queda como la dijo el modelo.
pub fn ajustar(img: &ImagenRgba, caja: [f64; 4]) -> Option<Ajustada> {
    let [x, y, w, h] = caja;
    if !(w > 2.0 && h > 2.0) || img.ancho == 0 || img.alto == 0 {
        return None;
    }
    // Casi toda la pantalla: es la figura entera, no algo concreto.
    if w * h > 0.5 * img.ancho as f64 * img.alto as f64 {
        return None;
    }
    let margen = (w.min(h) * ALREDEDOR).max(w.max(h) * 0.08).clamp(8.0, 160.0);
    // A los lados, mas: una ecuacion cortada se completa.
    let lados = margen.max((w * 0.5).min(400.0));
    let (ox, oy) = ((x - lados).max(0.0).floor(), (y - margen).max(0.0).floor());
    let (fx, fy) = ((x + w + lados).min(img.ancho as f64), (y + h + margen).min(img.alto as f64));
    if fx - ox < 4.0 || fy - oy < 4.0 {
        return None;
    }
    let paso = ((fx - ox).max(fy - oy) / LADO).max(1.0);
    let (an, al) = (((fx - ox) / paso) as usize, ((fy - oy) / paso) as usize);
    let color = |i: usize, j: usize| {
        let (px, py) = ((ox + i as f64 * paso) as usize, (oy + j as f64 * paso) as usize);
        let k = (py.min(img.alto as usize - 1) * img.ancho as usize + px.min(img.ancho as usize - 1)) * 4;
        [img.pixeles[k] as i32, img.pixeles[k + 1] as i32, img.pixeles[k + 2] as i32]
    };
    // El fondo: el color que mas se repite.
    let mut cuantos = std::collections::HashMap::<[i32; 3], (usize, [i32; 3])>::new();
    for j in (0..al).step_by(2) {
        for i in (0..an).step_by(2) {
            let c = color(i, j);
            let e = cuantos.entry(c.map(|v| v / 24)).or_default();
            e.0 += 1;
            (0..3).for_each(|n| e.1[n] += c[n]);
        }
    }
    let (n, suma) = cuantos.values().max_by_key(|v| v.0).copied()?;
    let fondo = suma.map(|v| v / n as i32);
    let mut tinta = vec![false; an * al];
    let mut total = 0;
    for j in 0..al {
        for i in 0..an {
            let c = color(i, j);
            if (0..3).map(|n| (c[n] - fondo[n]).abs()).sum::<i32>() > CONTRASTE {
                tinta[j * an + i] = true;
                total += 1;
            }
        }
    }
    if total == 0 || total as f64 > DEMASIADO * (an * al) as f64 {
        return None;
    }
    // La caja del modelo, en lo que se analiza.
    let (bx0, by0) = ((x - ox) / paso, (y - oy) / paso);
    let (bx1, by1) = (bx0 + w / paso, by0 + h / paso);
    let en_la_caja = |i: i32, j: i32| (i as f64) >= bx0 && (i as f64) <= bx1 && (j as f64) >= by0 && (j as f64) <= by1;
    let manchas = unir_manchas(&mut tinta, an, al, &en_la_caja);
    let (bw, bh) = (bx1 - bx0, by1 - by0);
    // Lo que sigue mucho mas alla (un eje, el marco de una tabla, la curva
    // entera) no es lo señalado, salvo que casi no haya otra cosa.
    let larga = |m: &Mancha| {
        let borde = m.x0 <= 0 || m.y0 <= 0 || m.x1 >= an as i32 - 1 || m.y1 >= al as i32 - 1;
        let (mw, mh) = ((m.x1 - m.x0) as f64, (m.y1 - m.y0) as f64);
        (mw > bw * 1.5 || mh > bh * 1.9 || borde) && m.dentro * 10 < m.puntos.len() * 9
    };
    let suya = |m: &Mancha| {
        let (cx, cy) = ((m.x0 + m.x1) as f64 / 2.0, (m.y0 + m.y1) as f64 / 2.0);
        m.dentro * 2 >= m.puntos.len() || (m.dentro > 0 && cx >= bx0 && cx <= bx1 && cy >= by0 && cy <= by1)
    };
    let dentro: usize = manchas.iter().map(|m| m.dentro).sum();
    if dentro == 0 {
        return None;
    }
    let de_largas: usize = manchas.iter().filter(|m| larga(m)).map(|m| m.dentro).sum();
    let con_largas = de_largas * 2 >= dentro;
    let mut elegida: Vec<bool> = manchas.iter().map(|m| !larga(m) && suya(m)).collect();
    // **Entera**: la letra o el numero que la caja corto por un lado, y lo que
    // va pegado a el (la misma palabra, la misma cifra).
    loop {
        let Some(u) = union(manchas.iter().zip(&elegida).filter(|(_, e)| **e).map(|(m, _)| m)) else { break };
        let alto = (u.3 - u.1).max(1) as f64;
        let mut mas = false;
        for (k, m) in manchas.iter().enumerate() {
            if elegida[k] || larga(m) {
                continue;
            }
            let hueco = (m.x0 - u.2).max(u.0 - m.x1).max(0) as f64;
            let juntas = (m.y1.min(u.3) - m.y0.max(u.1)) as f64 / (m.y1 - m.y0).max(1) as f64;
            let pegada = hueco < alto.min(bh) * 0.16 && juntas > 0.5 && ((m.y1 - m.y0) as f64) < alto * 1.3;
            if pegada || m.dentro * 5 >= m.puntos.len() {
                elegida[k] = true;
                mas = true;
            }
        }
        if !mas {
            break;
        }
    }
    completar_el_renglon(&manchas, &mut elegida, &larga, an as i32, bw);
    let mut puntos: Vec<(f64, f64)> = Vec::new();
    for (m, e) in manchas.iter().zip(&elegida) {
        if *e {
            puntos.extend(m.puntos.iter().map(|p| (p.0 as f64, p.1 as f64)));
        } else if con_largas && larga(m) {
            puntos.extend(m.puntos.iter().filter(|p| en_la_caja(p.0, p.1)).map(|p| (p.0 as f64, p.1 as f64)));
        }
    }
    if puntos.len() < 4 {
        return None;
    }
    // Una barra sola de algo que va todo unido (una armadura, un eje).
    let suyas: Vec<&Mancha> = manchas.iter().zip(&elegida).filter(|(_, e)| **e).map(|(m, _)| m).collect();
    let sigue_fuera = match suyas.as_slice() {
        [] => true,
        [m] => m.dentro < m.puntos.len() && (m.x0 as f64) < bx0 + bw * 0.5 && (m.x1 as f64) > bx1 + bw * 0.2,
        _ => false,
    };
    let barra = sigue_fuera.then(|| {
        let p: Vec<(f64, f64)> = puntos.iter().filter(|p| en_la_caja(p.0 as i32, p.1 as i32)).copied().collect();
        barra_sola(&p)
    });
    let r = barra.flatten().unwrap_or_else(|| caja_justa(&puntos));
    let r = Ajustada { cx: ox + (r.cx + 0.5) * paso, cy: oy + (r.cy + 0.5) * paso, largo: (r.largo + 1.0) * paso, ancho: (r.ancho + 1.0) * paso, giro: r.giro };
    // Una motita, o algo que ya no es de ahi: mejor lo que dijo el modelo.
    let lejos = (r.cx - (x + w / 2.0)).abs() > w * 0.5 + margen || (r.cy - (y + h / 2.0)).abs() > h * 0.5 + margen;
    if lejos || r.largo.max(r.ancho) < w.max(h) * 0.12 {
        return None;
    }
    Some(r)
}

/// **La ecuacion entera**, si la caja la corto por un lado: lo que sigue en su
/// renglon. Si el renglon no acaba ahi cerca es un parrafo, y se queda con lo
/// señalado.
fn completar_el_renglon(m: &[Mancha], elegida: &mut [bool], larga: &dyn Fn(&Mancha) -> bool, an: i32, bw: f64) {
    let Some(u0) = union(m.iter().zip(elegida.iter()).filter(|(_, e)| **e).map(|(m, _)| m)) else { return };
    let alto = (u0.3 - u0.1).max(1);
    for a_la_derecha in [true, false] {
        let (mut u, mut suyas) = (u0, Vec::new());
        loop {
            let cerca = (0..m.len()).find(|&k| {
                let q = &m[k];
                let hueco = if a_la_derecha { q.x0 - u.2 } else { u.0 - q.x1 };
                let en_medio = (q.y0 + q.y1) / 2;
                !elegida[k] && !suyas.contains(&k) && !larga(q) && hueco >= -alto / 4 && hueco < alto * 7 / 10
                    && en_medio > u0.1 - alto / 4 && en_medio < u0.3 + alto / 4 && q.y1 - q.y0 < alto * 3 / 2
            });
            let Some(k) = cerca else { break };
            (u.0, u.2) = (u.0.min(m[k].x0), u.2.max(m[k].x1));
            suyas.push(k);
        }
        let acaba = if a_la_derecha { an - 1 - u.2 > alto * 7 / 10 } else { u.0 > alto * 7 / 10 };
        if acaba && ((u.2 - u.0) as f64) < bw * 1.6 {
            suyas.into_iter().for_each(|k| elegida[k] = true);
        }
    }
}

/// La raya recta que mas pesa, si es casi todo lo que hay.
fn barra_sola(puntos: &[(f64, f64)]) -> Option<Ajustada> {
    let salto = (puntos.len() / 3_000).max(1);
    let p: Vec<(f64, f64)> = puntos.iter().step_by(salto).copied().collect();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (x, y) in &p {
        (x0, x1, y0, y1) = (x0.min(*x), x1.max(*x), y0.min(*y), y1.max(*y));
    }
    let diagonal = (x1 - x0).hypot(y1 - y0);
    let banda = (diagonal * 0.05).max(6.0);
    let mut mejor = (0, 0.0, 0.0);
    for k in 0..120 {
        let g = (k as f64 * 1.5 - 90.0).to_radians();
        let (s, c) = g.sin_cos();
        let mut b: Vec<f64> = p.iter().map(|(x, y)| -x * s + y * c).collect();
        b.sort_by(f64::total_cmp);
        let mut i = 0;
        for j in 0..b.len() {
            while b[j] - b[i] > banda {
                i += 1;
            }
            if j - i + 1 > mejor.0 {
                mejor = (j - i + 1, g, (b[i] + b[j]) / 2.0);
            }
        }
    }
    let (n, g, medio) = mejor;
    if n * 100 < p.len() * 58 {
        return None;
    }
    let (s, c) = g.sin_cos();
    let suyos: Vec<(f64, f64)> = p.iter().filter(|(x, y)| (-x * s + y * c - medio).abs() <= banda / 2.0).copied().collect();
    // Su eje de verdad: por el medio de la barra, no por el de la banda.
    let k = suyos.len() as f64;
    let (mx, my) = (suyos.iter().map(|p| p.0).sum::<f64>() / k, suyos.iter().map(|p| p.1).sum::<f64>() / k);
    let (sxx, syy, sxy) = suyos.iter().fold((0.0, 0.0, 0.0), |r, (x, y)| (r.0 + (x - mx).powi(2), r.1 + (y - my).powi(2), r.2 + (x - mx) * (y - my)));
    let g = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let (s, c) = g.sin_cos();
    let medio = -mx * s + my * c;
    let (a0, a1) = suyos.iter().map(|(x, y)| x * c + y * s).fold((f64::MAX, f64::MIN), |r, a| (r.0.min(a), r.1.max(a)));
    let (a, largo) = ((a0 + a1) / 2.0, a1 - a0);
    (largo > banda * 6.0).then(|| Ajustada { cx: a * c - medio * s, cy: a * s + medio * c, largo, ancho: banda, giro: g })
}

fn union<'a>(v: impl Iterator<Item = &'a Mancha>) -> Option<(i32, i32, i32, i32)> {
    v.map(|m| (m.x0, m.y0, m.x1, m.y1)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

/// Las manchas de dibujo (vecinos en las ocho direcciones).
fn unir_manchas(tinta: &mut [bool], an: usize, al: usize, dentro: &dyn Fn(i32, i32) -> bool) -> Vec<Mancha> {
    let mut v = Vec::new();
    let mut pila = Vec::new();
    for s in 0..an * al {
        if !tinta[s] {
            continue;
        }
        tinta[s] = false;
        pila.push(s);
        let mut m = Mancha { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN, puntos: Vec::new(), dentro: 0 };
        while let Some(k) = pila.pop() {
            let (i, j) = ((k % an) as i32, (k / an) as i32);
            (m.x0, m.y0, m.x1, m.y1) = (m.x0.min(i), m.y0.min(j), m.x1.max(i), m.y1.max(j));
            m.dentro += dentro(i, j) as usize;
            m.puntos.push((i, j));
            for (di, dj) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (a, b) = (i + di, j + dj);
                if a >= 0 && b >= 0 && a < an as i32 && b < al as i32 {
                    let q = b as usize * an + a as usize;
                    if tinta[q] {
                        tinta[q] = false;
                        pila.push(q);
                    }
                }
            }
        }
        if m.puntos.len() > 2 {
            v.push(m);
        }
    }
    v
}

/// La caja mas justa de unos puntos: derecha, o girada si girandola ahorra
/// mucho sitio (una barra, una cota o un rotulo en diagonal).
fn caja_justa(puntos: &[(f64, f64)]) -> Ajustada {
    let salto = (puntos.len() / 6_000).max(1);
    let p: Vec<(f64, f64)> = puntos.iter().step_by(salto).copied().collect();
    let medir = |g: f64| {
        let (s, c) = g.sin_cos();
        let (mut a0, mut a1, mut b0, mut b1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (x, y) in &p {
            let (a, b) = (x * c + y * s, -x * s + y * c);
            (a0, a1, b0, b1) = (a0.min(a), a1.max(a), b0.min(b), b1.max(b));
        }
        let (a, b) = ((a0 + a1) / 2.0, (b0 + b1) / 2.0);
        Ajustada { cx: a * c - b * s, cy: a * s + b * c, largo: a1 - a0, ancho: b1 - b0, giro: g }
    };
    let area = |r: &Ajustada| (r.largo + 2.0) * (r.ancho + 2.0);
    let derecha = medir(0.0);
    let menor = |v: &mut dyn Iterator<Item = f64>| v.map(|g| medir(g.to_radians())).min_by(|a, b| area(a).total_cmp(&area(b))).unwrap_or(derecha);
    let basto = menor(&mut (-44..45).map(|k| k as f64 * 2.0));
    let mejor = menor(&mut (-8..9).map(|k| basto.giro.to_degrees() + k as f64 * 0.25));
    let (corto, largo) = (mejor.largo.min(mejor.ancho), mejor.largo.max(mejor.ancho));
    if area(&mejor) > area(&derecha) * 0.7 || largo < corto * 1.8 {
        return derecha;
    }
    // A lo largo, siempre el lado largo: el subrayado va por debajo de el.
    if mejor.largo >= mejor.ancho {
        return mejor;
    }
    let g = if mejor.giro > 0.0 { mejor.giro - std::f64::consts::FRAC_PI_2 } else { mejor.giro + std::f64::consts::FRAC_PI_2 };
    Ajustada { largo: mejor.ancho, ancho: mejor.largo, giro: g, ..mejor }
}

/// **Una linea sobre algo alargado** (una barra, una cota): si debajo hay algo
/// asi y va hacia el mismo lado, por su eje.
pub fn ajustar_linea(img: &ImagenRgba, [x0, y0, x1, y1]: [f64; 4]) -> Option<[f64; 4]> {
    let largo = (x1 - x0).hypot(y1 - y0);
    if largo < 12.0 {
        return None;
    }
    let aire = (largo * 0.06).clamp(6.0, 24.0);
    let caja = [x0.min(x1) - aire, y0.min(y1) - aire, (x1 - x0).abs() + 2.0 * aire, (y1 - y0).abs() + 2.0 * aire];
    let r = ajustar(img, caja)?;
    let suyo = (y1 - y0).atan2(x1 - x0);
    let mut d = (suyo - r.giro).rem_euclid(std::f64::consts::PI);
    if d > std::f64::consts::FRAC_PI_2 {
        d = std::f64::consts::PI - d;
    }
    if r.largo < r.ancho * 5.0 || d > 0.2 || !(0.6..1.5).contains(&(r.largo / largo)) {
        return None;
    }
    let (s, c) = r.giro.sin_cos();
    let (a, b) = ((r.cx - c * r.largo / 2.0, r.cy - s * r.largo / 2.0), (r.cx + c * r.largo / 2.0, r.cy + s * r.largo / 2.0));
    // En el sentido en que la dijo (una flecha).
    let (p, q) = if (x1 - x0) * c + (y1 - y0) * s >= 0.0 { (a, b) } else { (b, a) };
    Some([p.0, p.1, q.0, q.1])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hoja(w: u32, h: u32) -> ImagenRgba {
        ImagenRgba { ancho: w, alto: h, pixeles: vec![255; (w * h * 4) as usize] }
    }

    fn pinta(i: &mut ImagenRgba, x0: i32, y0: i32, x1: i32, y1: i32) {
        for y in y0..y1 {
            for x in x0..x1 {
                let k = ((y * i.ancho as i32 + x) * 4) as usize;
                i.pixeles[k..k + 3].copy_from_slice(&[20, 20, 30]);
            }
        }
    }

    /// Cuatro cifras de 12x20 con hueco de 3, desde (200, 100).
    fn numero(i: &mut ImagenRgba) {
        (0..4).for_each(|k| pinta(i, 200 + k * 15, 100, 212 + k * 15, 120));
    }

    #[test]
    fn un_numero_queda_en_el_centro() {
        let mut i = hoja(600, 400);
        numero(&mut i);
        // Corrida a la izquierda y abajo, a la derecha cortando la ultima cifra…
        for c in [[180.0, 92.0, 90.0, 44.0], [188.0, 96.0, 66.0, 30.0], [205.0, 85.0, 80.0, 40.0]] {
            let r = ajustar(&i, c).unwrap();
            assert!((r.cx - 228.5).abs() < 1.5 && (r.cy - 110.0).abs() < 1.5, "{c:?} {r:?}");
            assert!((r.largo - 57.0).abs() < 3.0 && (r.ancho - 20.0).abs() < 3.0 && r.giro == 0.0, "{r:?}");
        }
    }

    #[test]
    fn el_borde_de_la_tabla_y_el_numero_de_al_lado_no_entran() {
        let mut i = hoja(600, 400);
        numero(&mut i);
        pinta(&mut i, 0, 128, 600, 130);
        pinta(&mut i, 190, 0, 192, 400);
        pinta(&mut i, 300, 100, 312, 120);
        let r = ajustar(&i, [186.0, 90.0, 84.0, 44.0]).unwrap();
        assert!((r.cx - 228.5).abs() < 2.0 && (r.cy - 110.0).abs() < 2.0, "{r:?}");
    }

    #[test]
    fn lo_que_va_en_diagonal_se_marca_en_diagonal() {
        let mut i = hoja(600, 600);
        for k in 0..300 {
            let (x, y) = (150 + k, 400 - k * 2 / 3);
            pinta(&mut i, x, y, x + 6, y + 8);
        }
        let r = ajustar(&i, [140.0, 190.0, 330.0, 230.0]).unwrap();
        assert!((r.giro + (2.0f64 / 3.0).atan()).abs() < 0.06, "{r:?}");
        assert!(r.largo > 330.0 && r.ancho < 30.0, "estrecha: {r:?}");
        assert!((r.cx - 302.0).abs() < 6.0 && (r.cy - 304.0).abs() < 6.0);
        // Y una linea dicha a ojo cae en su eje, hacia el mismo lado.
        let l = ajustar_linea(&i, [455.0, 190.0, 160.0, 410.0]).unwrap();
        assert!(l[0] > l[2] && (l[0] - 452.0).abs() < 12.0 && (l[3] - 404.0).abs() < 12.0, "{l:?}");
    }

    #[test]
    fn una_ecuacion_cortada_se_completa_y_un_parrafo_no() {
        let mut i = hoja(900, 400);
        // Signos sueltos de 14x24 cada 26.
        (0..8).for_each(|k| pinta(&mut i, 300 + k * 26, 100, 314 + k * 26, 124));
        let r = ajustar(&i, [285.0, 90.0, 160.0, 44.0]).unwrap();
        assert!((r.cx - 398.0).abs() < 2.0 && (r.largo - 196.0).abs() < 4.0, "{r:?}");
        let mut i = hoja(900, 400);
        (0..32).for_each(|k| pinta(&mut i, 20 + k * 26, 100, 34 + k * 26, 124));
        let r = ajustar(&i, [404.0, 90.0, 110.0, 44.0]).unwrap();
        assert!(r.largo < 130.0, "{r:?}");
    }

    #[test]
    fn una_barra_de_una_armadura_se_marca_sola() {
        let mut i = hoja(900, 600);
        for k in 0..400 {
            pinta(&mut i, 100 + k / 2, 500 - k, 107 + k / 2, 506 - k);
            pinta(&mut i, 100 + k, 500, 102 + k, 504);
        }
        let r = ajustar(&i, [90.0, 90.0, 225.0, 420.0]).unwrap();
        assert!((r.giro.abs() - 2.0f64.atan()).abs() < 0.03 && r.ancho < 40.0 && r.largo > 400.0, "{r:?}");
    }

    #[test]
    fn sin_nada_claro_se_queda_como_estaba() {
        let mut i = hoja(600, 400);
        assert!(ajustar(&i, [100.0, 100.0, 80.0, 40.0]).is_none());
        numero(&mut i);
        assert!(ajustar(&i, [400.0, 300.0, 80.0, 40.0]).is_none());
        assert!(ajustar(&i, [0.0, 0.0, 590.0, 390.0]).is_none(), "la figura entera");
        let k: Vec<u8> = (0..600u32 * 400).flat_map(|n| [(n * 37 % 251) as u8, (n * 91 % 241) as u8, (n * 13 % 239) as u8, 255]).collect();
        assert!(ajustar(&ImagenRgba { ancho: 600, alto: 400, pixeles: k }, [100.0, 100.0, 80.0, 40.0]).is_none(), "una foto");
        assert!(ajustar(&i, [590.0, 390.0, 80.0, 40.0]).is_none() && ajustar(&i, [1.0, 1.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn el_pico_de_una_curva_no_se_va_a_otra_parte() {
        let mut i = hoja(800, 400);
        for x in 20..780 {
            let y = 350 - (300.0 * (-((x as f64 - 400.0) / 120.0).powi(2)).exp()) as i32;
            pinta(&mut i, x, y, x + 3, y + 4);
        }
        let r = ajustar(&i, [350.0, 30.0, 100.0, 60.0]).unwrap();
        assert!((r.cx - 401.0).abs() < 12.0 && r.cy < 95.0, "{r:?}");
    }
}

//! **De glifos sueltos a texto que se lee**: renglones, palabras con su caja, párrafos y el orden de lectura.
//!
//! 1. Los glifos se agrupan por dirección (derechos, girados 90°, boca abajo, 270°) y cada grupo se trabaja en un
//!    marco donde el texto va de izquierda a derecha y los renglones bajan.
//! 2. **Renglones**: por la línea base (con tolerancia según la letra) y, dentro, partidos donde hay un hueco grande
//!    (columnas, celdas). Los glifos repetidos encima de sí mismos (negrita falsa) se quitan.
//! 3. **Palabras**: en los espacios que trae el PDF y en los huecos que pasan de lo normal entre letras de ese
//!    renglón (así una letra espaciada no se parte en letras sueltas).
//! 4. **Párrafos**: renglones seguidos, de letra parecida y alineados (por la izquierda, la derecha o el centro).
//! 5. **Orden de lectura**: cortes X-Y sobre los párrafos, primero por columnas (una franja blanca de arriba abajo) y
//!    si no, por franjas horizontales; si no hay corte, de arriba abajo y de izquierda a derecha.
//! 6. **Guiones de partición**: «presu-» al final de un renglón y «puesto» al principio del siguiente del mismo
//!    párrafo se unen en el texto corrido (en los renglones se deja como se ve).

use super::interprete::{GlifoEnPagina, ABAJO, ARRIBA};

#[derive(Clone, Debug)]
pub struct Palabra {
    pub texto: String,
    /// `[x0, y0, x1, y1]` en la vista (puntos desde arriba a la izquierda).
    pub caja: [f64; 4],
}

#[derive(Clone, Debug)]
pub struct Linea {
    pub texto: String,
    pub caja: [f64; 4],
    pub tam: f64,
    pub negrita: bool,
    pub palabras: Vec<Palabra>,
    /// El párrafo al que pertenece (en orden de lectura).
    pub bloque: usize,
    /// Si acaba en un guion de partición que se une con el renglón siguiente.
    pub guion: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TextoDePagina {
    pub ancho: f64,
    pub alto: f64,
    pub lineas: Vec<Linea>,
}

impl TextoDePagina {
    /// El texto seguido, en orden de lectura: los renglones de un párrafo con espacios (y los partidos con guion,
    /// unidos), los párrafos con una línea en blanco.
    pub fn texto_corrido(&self) -> String {
        let mut s = String::new();
        for (i, l) in self.lineas.iter().enumerate() {
            if i > 0 {
                let ant = &self.lineas[i - 1];
                if ant.guion {
                    // nada: la palabra sigue
                } else if ant.bloque == l.bloque {
                    s.push('\n');
                } else {
                    s.push_str("\n\n");
                }
            }
            if l.guion {
                let t = l.texto.trim_end();
                let mut c = t.chars();
                c.next_back();
                s.push_str(c.as_str());
            } else {
                s.push_str(&l.texto);
            }
        }
        s
    }
}

#[derive(Clone, Copy)]
struct G<'a> {
    texto: &'a str,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    base: f64,
    tam: f64,
    negrita: bool,
    blanco: bool,
}

#[derive(Clone)]
struct Seg<'a> {
    glifos: Vec<G<'a>>,
    x0: f64,
    x1: f64,
    base: f64,
    tam: f64,
}

impl Seg<'_> {
    fn nucleo(&self) -> (f64, f64) {
        (self.base - 0.6 * self.tam, self.base + 0.1 * self.tam)
    }
}

/// El marco canónico de cada dirección: el texto avanza hacia +X y los renglones siguientes van hacia +Y.
fn a_canon(dir: u8, x: f64, y: f64) -> (f64, f64) {
    match dir {
        1 => (y, -x),
        2 => (-x, -y),
        3 => (-y, x),
        _ => (x, y),
    }
}

fn de_canon(dir: u8, x: f64, y: f64) -> (f64, f64) {
    match dir {
        1 => (-y, x),
        2 => (-x, -y),
        3 => (y, -x),
        _ => (x, y),
    }
}

fn caja_de_canon(dir: u8, c: [f64; 4]) -> [f64; 4] {
    let a = de_canon(dir, c[0], c[1]);
    let b = de_canon(dir, c[2], c[3]);
    [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
}

fn mediana(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[v.len() / 2]
}

/// Compone la página a partir de sus glifos.
pub fn componer(glifos: &[GlifoEnPagina], ancho: f64, alto: f64) -> TextoDePagina {
    let mut lineas: Vec<Linea> = Vec::new();
    let mut bloque_base = 0usize;
    for dir in 0..4u8 {
        let grupo: Vec<G<'_>> = glifos
            .iter()
            .filter(|g| g.dir == dir)
            .map(|g| {
                let a = a_canon(dir, g.x0, g.y0);
                let b = a_canon(dir, g.x1, g.y1);
                let (bx, by) = a_canon(dir, g.ox, g.oy);
                let _ = bx;
                G {
                    texto: g.texto.as_str(),
                    x0: a.0.min(b.0),
                    x1: a.0.max(b.0),
                    y0: a.1.min(b.1),
                    y1: a.1.max(b.1),
                    base: by,
                    tam: g.tam,
                    negrita: g.negrita,
                    blanco: g.texto.chars().all(char::is_whitespace),
                }
            })
            .collect();
        if grupo.is_empty() {
            continue;
        }
        let (mut ls, nb) = componer_grupo(grupo, dir, bloque_base);
        bloque_base += nb;
        lineas.append(&mut ls);
    }
    TextoDePagina { ancho, alto, lineas }
}

fn componer_grupo<'a>(mut gs: Vec<G<'a>>, dir: u8, bloque_base: usize) -> (Vec<Linea>, usize) {
    // 1. Fuera los repetidos (la negrita falsa dibuja el mismo glifo dos o tres veces casi en el mismo sitio).
    let mut limpios: Vec<G<'a>> = Vec::with_capacity(gs.len());
    for g in gs.drain(..) {
        let repetido = limpios.iter().rev().take(8).any(|h| {
            h.texto == g.texto && (h.x0 - g.x0).abs() < 0.15 * g.tam && (h.base - g.base).abs() < 0.15 * g.tam && !g.blanco
        });
        if !repetido {
            limpios.push(g);
        }
    }
    // 2. Renglones: por la línea base y, dentro, por huecos grandes.
    let mut orden: Vec<usize> = (0..limpios.len()).collect();
    orden.sort_by(|&a, &b| limpios[a].base.partial_cmp(&limpios[b].base).unwrap_or(std::cmp::Ordering::Equal));
    let mut bandas: Vec<Vec<usize>> = Vec::new();
    let mut base_banda = f64::NEG_INFINITY;
    let mut tam_banda = 0.0f64;
    for &i in &orden {
        let g = &limpios[i];
        if !bandas.is_empty() && g.base - base_banda <= 0.35 * tam_banda.min(g.tam).max(0.1) {
            bandas.last_mut().unwrap().push(i);
        } else {
            bandas.push(vec![i]);
            base_banda = g.base;
            tam_banda = g.tam;
        }
    }
    let mut segs: Vec<Seg> = Vec::new();
    for banda in bandas {
        let mut b = banda;
        b.sort_by(|&a, &c| limpios[a].x0.partial_cmp(&limpios[c].x0).unwrap_or(std::cmp::Ordering::Equal));
        let mut actual: Vec<G<'a>> = Vec::new();
        let mut fin = f64::NEG_INFINITY;
        for i in b {
            let g = limpios[i];
            if !actual.is_empty() && g.x0 - fin > 1.3 * g.tam.max(actual.last().unwrap().tam) {
                segs.push(cerrar_seg(std::mem::take(&mut actual)));
                fin = f64::NEG_INFINITY;
            }
            if !g.blanco {
                fin = fin.max(g.x1);
            } else if fin == f64::NEG_INFINITY {
                fin = g.x1;
            }
            actual.push(g);
        }
        if !actual.is_empty() {
            segs.push(cerrar_seg(actual));
        }
    }
    // Fuera los que solo tienen blancos.
    segs.retain(|s| s.glifos.iter().any(|g| !g.blanco));
    // Los índices y superíndices pequeños, al renglón que tocan.
    juntar_pequenos(&mut segs);
    if segs.is_empty() {
        return (Vec::new(), 0);
    }
    // 4. Párrafos (unión de renglones seguidos).
    let n = segs.len();
    let mut padre: Vec<usize> = (0..n).collect();
    fn raiz(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let mut por_base: Vec<usize> = (0..n).collect();
    por_base.sort_by(|&a, &b| segs[a].base.partial_cmp(&segs[b].base).unwrap_or(std::cmp::Ordering::Equal));
    for (k, &i) in por_base.iter().enumerate() {
        // El primero de debajo que encaje con este (en cada columna, el siguiente renglón).
        for &j in por_base[k + 1..].iter() {
            let (a, b) = (&segs[i], &segs[j]);
            let dy = b.base - a.base;
            let t = a.tam.max(b.tam);
            if dy > 1.9 * t {
                break;
            }
            if dy < 0.3 * t {
                continue;
            }
            let ratio = a.tam.max(b.tam) / a.tam.min(b.tam).max(1e-6);
            if ratio > 1.25 {
                continue;
            }
            let solape = a.x1.min(b.x1) - a.x0.max(b.x0);
            if solape <= 0.0 {
                continue;
            }
            let alineados = (a.x0 - b.x0).abs() < 2.5 * t || (a.x1 - b.x1).abs() < 2.5 * t || ((a.x0 + a.x1) - (b.x0 + b.x1)).abs() < 3.0 * t;
            if alineados {
                let (ra, rb) = (raiz(&mut padre, i), raiz(&mut padre, j));
                if ra != rb {
                    padre[rb] = ra;
                }
            }
        }
    }
    let mut grupos: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for i in 0..n {
        let r = raiz(&mut padre, i);
        grupos.entry(r).or_default().push(i);
    }
    struct Bloque {
        segs: Vec<usize>,
        caja: [f64; 4],
        tam: f64,
    }
    let mut bloques: Vec<Bloque> = grupos
        .into_values()
        .map(|mut v| {
            v.sort_by(|&a, &b| {
                segs[a].base.partial_cmp(&segs[b].base).unwrap_or(std::cmp::Ordering::Equal).then(segs[a].x0.partial_cmp(&segs[b].x0).unwrap_or(std::cmp::Ordering::Equal))
            });
            let mut caja = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
            let mut tams = Vec::new();
            for &s in &v {
                let (y0, y1) = segs[s].nucleo();
                caja[0] = caja[0].min(segs[s].x0);
                caja[1] = caja[1].min(y0);
                caja[2] = caja[2].max(segs[s].x1);
                caja[3] = caja[3].max(y1);
                tams.push(segs[s].tam);
            }
            let tam = mediana(&mut tams);
            Bloque { segs: v, caja, tam }
        })
        .collect();
    // 5. Orden de lectura: cortes X-Y.
    let mut todos: Vec<f64> = bloques.iter().map(|b| b.tam).collect();
    let med = mediana(&mut todos).max(1.0);
    let mut idx: Vec<usize> = (0..bloques.len()).collect();
    let mut orden_bloques = Vec::with_capacity(bloques.len());
    let cajas: Vec<[f64; 4]> = bloques.iter().map(|b| b.caja).collect();
    xy(&cajas, &mut idx, med, &mut orden_bloques, 0);
    // 6. Los renglones, en ese orden.
    let mut out = Vec::new();
    for (nb, &b) in orden_bloques.iter().enumerate() {
        let bl = std::mem::take(&mut bloques[b].segs);
        for s in bl {
            out.push(linea_de(&segs[s], dir, bloque_base + nb));
        }
    }
    // Guiones de partición.
    for i in 0..out.len().saturating_sub(1) {
        if out[i].bloque != out[i + 1].bloque {
            continue;
        }
        let t = out[i].texto.trim_end();
        let mut c = t.chars().rev();
        let ultimo = c.next();
        let penultimo = c.next();
        let siguiente = out[i + 1].texto.chars().next();
        if matches!(ultimo, Some('-') | Some('\u{ad}') | Some('\u{2010}'))
            && penultimo.is_some_and(|p| p.is_alphabetic())
            && siguiente.is_some_and(|s| s.is_lowercase())
        {
            out[i].guion = true;
        }
    }
    (out, orden_bloques.len())
}

fn cerrar_seg(g: Vec<G<'_>>) -> Seg<'_> {
    let tinta: Vec<&G<'_>> = g.iter().filter(|x| !x.blanco).collect();
    let x0 = tinta.iter().map(|x| x.x0).fold(f64::INFINITY, f64::min);
    let x1 = tinta.iter().map(|x| x.x1).fold(f64::NEG_INFINITY, f64::max);
    let mut tams: Vec<f64> = tinta.iter().map(|x| x.tam).collect();
    let tam = mediana(&mut tams);
    let mut bases: Vec<f64> = tinta.iter().filter(|x| x.tam >= 0.8 * tam).map(|x| x.base).collect();
    let base = if bases.is_empty() { g.first().map(|x| x.base).unwrap_or(0.0) } else { mediana(&mut bases) };
    Seg { glifos: g, x0, x1, base, tam }
}

/// Un trozo de letra pequeña (exponente, llamada de nota) que cae dentro del alto de un renglón de letra mayor y pegado
/// a él, se une a ese renglón.
fn juntar_pequenos(segs: &mut Vec<Seg>) {
    let mut i = 0;
    while i < segs.len() {
        let s = &segs[i];
        let mut destino = None;
        for (j, t) in segs.iter().enumerate() {
            if j == i || s.tam >= 0.85 * t.tam {
                continue;
            }
            let cy = (s.base - 0.35 * s.tam).clamp(f64::MIN, f64::MAX);
            let dentro = cy >= t.base - ARRIBA * t.tam && cy <= t.base + ABAJO * t.tam;
            let cerca = s.x0 <= t.x1 + 0.6 * t.tam && s.x1 >= t.x0 - 0.6 * t.tam;
            if dentro && cerca && (s.base - t.base).abs() > 0.05 * t.tam {
                destino = Some(j);
                break;
            }
        }
        if let Some(j) = destino {
            let s = segs.remove(i);
            let j = if j > i { j - 1 } else { j };
            let t = &mut segs[j];
            t.glifos.extend(s.glifos);
            t.glifos.sort_by(|a, b| a.x0.partial_cmp(&b.x0).unwrap_or(std::cmp::Ordering::Equal));
            t.x0 = t.x0.min(s.x0);
            t.x1 = t.x1.max(s.x1);
            continue;
        }
        i += 1;
        if segs.len() > 20_000 {
            break; // página patológica: sin este paso
        }
    }
}

fn linea_de(s: &Seg, dir: u8, bloque: usize) -> Linea {
    // Huecos normales entre letras de este renglón (para no partir una letra espaciada).
    let mut huecos: Vec<f64> = Vec::new();
    for w in s.glifos.windows(2) {
        if !w[0].blanco && !w[1].blanco {
            huecos.push(w[1].x0 - w[0].x1);
        }
    }
    let normal = mediana(&mut huecos).max(0.0);
    let umbral = (0.15 * s.tam).max(2.5 * normal).min(0.6 * s.tam);
    let mut palabras: Vec<Palabra> = Vec::new();
    let mut texto = String::new();
    let mut caja: Option<[f64; 4]> = None;
    let mut ultima: Option<&G<'_>> = None;
    let cerrar = |texto: &mut String, caja: &mut Option<[f64; 4]>, palabras: &mut Vec<Palabra>| {
        if let Some(c) = caja.take() {
            if !texto.is_empty() {
                palabras.push(Palabra { texto: std::mem::take(texto), caja: caja_de_canon(dir, c) });
            }
        }
        texto.clear();
    };
    for g in &s.glifos {
        if g.blanco {
            cerrar(&mut texto, &mut caja, &mut palabras);
            ultima = Some(g);
            continue;
        }
        if let Some(u) = ultima {
            if !u.blanco && g.x0 - u.x1 > umbral {
                cerrar(&mut texto, &mut caja, &mut palabras);
            }
        }
        // Un glifo que trae espacios dentro (un /ActualText «a b»): se parte ahí.
        if g.texto.contains(char::is_whitespace) {
            let partes: Vec<&str> = g.texto.split_whitespace().collect();
            let n = g.texto.chars().count().max(1) as f64;
            let mut k = 0usize;
            for (pi, p) in partes.iter().enumerate() {
                if pi > 0 {
                    cerrar(&mut texto, &mut caja, &mut palabras);
                }
                let ini = g.texto[k..].find(p).map(|x| x + k).unwrap_or(k);
                let c0 = g.texto[..ini].chars().count() as f64;
                let c1 = c0 + p.chars().count() as f64;
                k = ini + p.len();
                let xa = g.x0 + (g.x1 - g.x0) * c0 / n;
                let xb = g.x0 + (g.x1 - g.x0) * c1 / n;
                texto.push_str(p);
                caja = Some(match caja {
                    Some(c) => [c[0].min(xa), c[1].min(g.y0), c[2].max(xb), c[3].max(g.y1)],
                    None => [xa, g.y0, xb, g.y1],
                });
            }
            ultima = Some(g);
            continue;
        }
        texto.push_str(g.texto);
        caja = Some(match caja {
            Some(c) => [c[0].min(g.x0), c[1].min(g.y0), c[2].max(g.x1), c[3].max(g.y1)],
            None => [g.x0, g.y0, g.x1, g.y1],
        });
        ultima = Some(g);
    }
    cerrar(&mut texto, &mut caja, &mut palabras);
    let texto = palabras.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" ");
    let mut c = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in &palabras {
        c[0] = c[0].min(p.caja[0]);
        c[1] = c[1].min(p.caja[1]);
        c[2] = c[2].max(p.caja[2]);
        c[3] = c[3].max(p.caja[3]);
    }
    let gruesas = s.glifos.iter().filter(|g| !g.blanco && g.negrita).count();
    let finas = s.glifos.iter().filter(|g| !g.blanco && !g.negrita).count();
    Linea { texto, caja: c, tam: s.tam, negrita: gruesas > finas, palabras, bloque, guion: false }
}

/// Los cortes X-Y sobre las cajas `cajas[idx]` (en el marco canónico); deja el orden en `out`.
fn xy(cajas: &[[f64; 4]], idx: &mut [usize], med: f64, out: &mut Vec<usize>, prof: usize) {
    if idx.len() <= 1 || prof > 64 {
        if prof > 64 {
            orden_simple(cajas, idx);
        }
        out.extend_from_slice(idx);
        return;
    }
    // ¿Una franja vertical en blanco de arriba abajo (columnas)? Gana a las horizontales salvo que la mayor de
    // estas sea más ancha (dos cosas una encima de otra que por casualidad no se solapan en horizontal).
    let gy = mayor_hueco(cajas, idx, 1, 0.0).map(|g| g.0).unwrap_or(0.0);
    if let Some((gx, x)) = mayor_hueco(cajas, idx, 0, 0.5 * med).filter(|g| g.0 >= gy) {
        let _ = gx;
        let (izq, der): (Vec<usize>, Vec<usize>) = idx.iter().partition(|&&i| cajas[i][2] <= x);
        if !izq.is_empty() && !der.is_empty() {
            let (mut a, mut b) = (izq, der);
            xy(cajas, &mut a, med, out, prof + 1);
            xy(cajas, &mut b, med, out, prof + 1);
            return;
        }
    }
    // ¿Franjas horizontales?
    let mut cortes = huecos(cajas, idx, 1, 0.0);
    if !cortes.is_empty() {
        cortes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut franjas: Vec<Vec<usize>> = vec![Vec::new(); cortes.len() + 1];
        for &i in idx.iter() {
            let k = cortes.iter().take_while(|&&c| cajas[i][1] >= c).count();
            franjas[k].push(i);
        }
        for mut f in franjas {
            if f.len() == idx.len() {
                orden_simple(cajas, &mut f);
                out.extend_from_slice(&f);
                return;
            }
            if !f.is_empty() {
                xy(cajas, &mut f, med, out, prof + 1);
            }
        }
        return;
    }
    orden_simple(cajas, idx);
    out.extend_from_slice(idx);
}

fn orden_simple(cajas: &[[f64; 4]], idx: &mut [usize]) {
    idx.sort_by(|&a, &b| {
        cajas[a][1].partial_cmp(&cajas[b][1]).unwrap_or(std::cmp::Ordering::Equal).then(cajas[a][0].partial_cmp(&cajas[b][0]).unwrap_or(std::cmp::Ordering::Equal))
    });
}

/// Los huecos de la proyección sobre el eje `eje` (0 = x, 1 = y) más anchos que `minimo`: el centro de cada uno.
fn huecos(cajas: &[[f64; 4]], idx: &[usize], eje: usize, minimo: f64) -> Vec<f64> {
    let mut iv: Vec<(f64, f64)> = idx.iter().map(|&i| (cajas[i][eje], cajas[i][eje + 2])).collect();
    iv.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = Vec::new();
    let mut fin = f64::NEG_INFINITY;
    for (a, b) in iv {
        if fin > f64::NEG_INFINITY && a - fin > minimo {
            out.push((a + fin) / 2.0);
        }
        fin = fin.max(b);
    }
    out
}

fn mayor_hueco(cajas: &[[f64; 4]], idx: &[usize], eje: usize, minimo: f64) -> Option<(f64, f64)> {
    let mut iv: Vec<(f64, f64)> = idx.iter().map(|&i| (cajas[i][eje], cajas[i][eje + 2])).collect();
    iv.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut mejor: Option<(f64, f64)> = None;
    let mut fin = f64::NEG_INFINITY;
    for (a, b) in iv {
        if fin > f64::NEG_INFINITY && a - fin > minimo && mejor.is_none_or(|m| a - fin > m.0) {
            mejor = Some((a - fin, (a + fin) / 2.0));
        }
        fin = fin.max(b);
    }
    mejor
}

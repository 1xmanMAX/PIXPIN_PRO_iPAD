//! **El pintor**: de una [Lista] a los píxeles de una tesela, con `tiny-skia`.
//!
//! Cada orden se salta si su caja no toca la tesela (antes de rasterizar nada). Los recortes se convierten en máscaras
//! la primera vez que hacen falta en esta tesela (y si un recorte rectangular cubre la tesela entera, no hay máscara).
//! Los grupos de transparencia se pintan en una capa aparte y se componen con su alfa, su mezcla y su máscara suave.
//! Las líneas más finas que un píxel se pintan de un píxel (como los visores), con antialias.

use super::lista::*;
use crate::documento::Documento;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tiny_skia::{Color, FillRule, FilterQuality, Mask, MaskType, Paint, Path, Pixmap, PixmapMut, PixmapPaint, Shader, SpreadMode, Stroke, StrokeDash, Transform};

/// Las posiciones de un glifo guardado, por píxel (a 1/8 de píxel la diferencia con pintarlo exacto ya no se ve).
const SUB: f64 = 8.0;
/// Y las de las letras pequeñas (ver [Lienzo::glifo]).
const SUB_FINO: f64 = 16.0;

/// Hasta qué grosor (en píxeles) una línea se pinta como línea fina de un píxel (mucho más barata que trazar su
/// contorno; entre 1 y 1,5 px la diferencia no se ve, y en un plano son casi todas).
pub(crate) const UMBRAL_FINA: f64 = 1.5;

pub struct Lienzo<'a> {
    pub doc: &'a Documento,
    /// De la vista a los píxeles.
    pub disp: M,
    pub w: u32,
    pub h: u32,
    /// La tesela en la vista (para saltar lo que no cae).
    caja: [f64; 4],
    recortes: Vec<Option<Option<Option<Arc<Mask>>>>>,
    suaves: HashMap<usize, Option<Arc<Mask>>>,
    combinadas: HashMap<(Option<u32>, usize), Option<Arc<Mask>>>,
    cancelar: Option<&'a AtomicBool>,
    /// Un patrón sin color: todo se pinta de este.
    forzado: Option<[f32; 3]>,
    pub pintadas: usize,
    prof: usize,
    /// Lo que devuelve el índice espacial (se reutiliza entre consultas).
    candidatos: Vec<u32>,
    /// **Letras finas** (lo de una hoja entera, que luego se ve ampliada mientras llegan las teselas): posición a 1/16 de
    /// píxel. Las teselas, a 1/8 (ya se ven casi 1:1): menos posiciones que rasterizar. La cobertura es exacta en las dos
    /// ([super::cobertura]).
    pub fino: bool,
}

fn color(c: [f32; 4]) -> Color {
    Color::from_rgba(c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), c[3].clamp(0.0, 1.0)).unwrap_or(Color::BLACK)
}

fn multiplicar(a: &mut Mask, b: &Mask) {
    for (x, y) in a.data_mut().iter_mut().zip(b.data()) {
        *x = ((*x as u32 * *y as u32 + 127) / 255) as u8;
    }
}

impl<'a> Lienzo<'a> {
    pub fn nuevo(doc: &'a Documento, disp: M, w: u32, h: u32, cancelar: Option<&'a AtomicBool>) -> Self {
        let caja = match inversa(&disp) {
            Some(inv) => caja_de([0.0, 0.0, w as f64, h as f64], &inv),
            None => [0.0; 4],
        };
        Lienzo { doc, disp, w, h, caja, recortes: Vec::new(), suaves: HashMap::new(), combinadas: HashMap::new(), cancelar, forzado: None, pintadas: 0, prof: 0, candidatos: Vec::new(), fino: false }
    }

    fn cancelado(&self) -> bool {
        self.cancelar.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) || self.doc.cancelado()
    }

    fn toca(&self, c: &[f64; 4]) -> bool {
        c[2] >= self.caja[0] && c[0] <= self.caja[2] && c[3] >= self.caja[1] && c[1] <= self.caja[3] && c[2] >= c[0] && c[3] >= c[1]
    }

    /// La máscara de un recorte: `None` = no se ve nada; `Some(None)` = no recorta en esta tesela.
    fn recorte(&mut self, lista: &Lista, id: Option<u32>) -> Option<Option<Arc<Mask>>> {
        let Some(id) = id else { return Some(None) };
        let i = id as usize;
        if self.recortes.len() < lista.recortes.len() {
            self.recortes.resize(lista.recortes.len(), None);
        }
        if let Some(Some(r)) = self.recortes.get(i) {
            return r.clone();
        }
        let r = &lista.recortes[i];
        let r = if !self.toca(&r.caja) {
            None
        } else {
            match self.recorte(lista, r.padre) {
                None => None,
                Some(padre) => {
                    let t = mul(&r.ctm, &self.disp);
                    if !en_rango(&r.forma, &t, 0.0) || cubre_todo(&r.forma, &t, self.w, self.h) {
                        Some(padre)
                    } else {
                        let regla = if r.par_impar { FillRule::EvenOdd } else { FillRule::Winding };
                        match padre {
                            Some(p) => {
                                let mut m = (*p).clone();
                                m.intersect_path(&r.forma, regla, true, ts(&t));
                                Some(Some(Arc::new(m)))
                            }
                            None => {
                                let mut m = Mask::new(self.w, self.h)?;
                                m.fill_path(&r.forma, regla, true, ts(&t));
                                Some(Some(Arc::new(m)))
                            }
                        }
                    }
                }
            }
        };
        self.recortes[i] = Some(r.clone());
        r
    }

    fn suave(&mut self, m: &Arc<MascaraSuave>) -> Option<Arc<Mask>> {
        let k = Arc::as_ptr(m) as usize;
        if let Some(r) = self.suaves.get(&k) {
            return r.clone();
        }
        let r = (|| {
            if self.prof > 8 {
                return None;
            }
            let mut p = Pixmap::new(self.w, self.h)?;
            if m.luminosidad {
                p.fill(color([m.fondo[0], m.fondo[1], m.fondo[2], 1.0]));
            }
            let mut l = Lienzo::nuevo(self.doc, self.disp, self.w, self.h, self.cancelar);
            l.fino = self.fino;
            l.prof = self.prof + 1;
            l.pintar(&m.lista, &mut p.as_mut());
            let mut mask = Mask::from_pixmap(p.as_ref(), if m.luminosidad { MaskType::Luminance } else { MaskType::Alpha });
            if let Some(f) = &m.transferencia {
                let mut t = [0u8; 256];
                let mut o = Vec::new();
                for (i, x) in t.iter_mut().enumerate() {
                    f.evaluar(&[i as f64 / 255.0], &mut o);
                    *x = super::color::a8(o.first().copied().unwrap_or(i as f64 / 255.0) as f32);
                }
                mask.data_mut().iter_mut().for_each(|v| *v = t[*v as usize]);
            }
            Some(Arc::new(mask))
        })();
        self.suaves.insert(k, r.clone());
        r
    }

    /// La máscara de una orden (recorte × máscara suave). `None`: no se ve.
    fn mascara(&mut self, lista: &Lista, c: &Comun) -> Option<Option<Arc<Mask>>> {
        let rec = self.recorte(lista, c.recorte)?;
        let Some(sm) = &c.mascara else { return Some(rec) };
        let k = (c.recorte, Arc::as_ptr(sm) as usize);
        if let Some(r) = self.combinadas.get(&k) {
            return Some(r.clone());
        }
        let s = self.suave(sm);
        let r = match (rec, s) {
            (None, None) => None,
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (Some(a), Some(b)) => {
                let mut m = (*a).clone();
                multiplicar(&mut m, &b);
                Some(Arc::new(m))
            }
        };
        self.combinadas.insert(k, r.clone());
        Some(r)
    }

    /// La caja de una orden en píxeles, recortada a la tesela: `[x0, y0, x1, y1]`.
    fn en_pixeles(&self, c: &[f64; 4]) -> [i32; 4] {
        let d = caja_de(*c, &self.disp);
        [
            (d[0].floor() as i64).clamp(0, self.w as i64) as i32,
            (d[1].floor() as i64).clamp(0, self.h as i64) as i32,
            (d[2].ceil() as i64).clamp(0, self.w as i64) as i32,
            (d[3].ceil() as i64).clamp(0, self.h as i64) as i32,
        ]
    }

    pub fn pintar(&mut self, lista: &Lista, pm: &mut PixmapMut) {
        self.pintar_de(lista, 0, lista.ordenes.len(), pm);
    }

    fn pintar_de(&mut self, lista: &Lista, ini: usize, fin: usize, pm: &mut PixmapMut) {
        let fin = fin.min(lista.ordenes.len());
        // **Con índice espacial** (dic-2026): en un tramo largo, solo las órdenes cuya celda toca la tesela, en orden.
        if let Some(ix) = lista.indice(ini, fin) {
            if let Some(ix) = ix.get().and_then(|x| x.as_ref()) {
                let mut cands = std::mem::take(&mut self.candidatos);
                if ix.consultar(&self.caja, &mut cands) {
                    for (n, &k) in cands.iter().enumerate() {
                        if n % 128 == 127 && self.cancelado() {
                            break;
                        }
                        self.orden(lista, k as usize, pm);
                    }
                    cands.clear();
                    self.candidatos = cands;
                    return;
                }
                self.candidatos = cands;
            }
        }
        let mut i = ini;
        while i < fin {
            if i % 256 == 255 && self.cancelado() {
                return;
            }
            i = self.orden(lista, i, pm);
        }
    }

    /// Pinta la orden `i` (y, si abre un grupo, todo lo suyo) y devuelve la siguiente que toca mirar.
    fn orden(&mut self, lista: &Lista, i: usize, pm: &mut PixmapMut) -> usize {
        let o = &lista.ordenes[i];
        let mut i = i + 1;
        {
            if let Some(c) = o.caja() {
                if !self.toca(c) {
                    // (Lo de dentro de un grupo cae dentro de su caja: se salta entero, sea del modo que sea.)
                    if let Orden::Abrir { fin: f, .. } = o {
                        i = f + 1;
                    }
                    return i;
                }
            }
            match o {
                Orden::Rellenar { forma, ctm, par_impar, pintura, c, caja, glifo } => {
                    let Some(m) = self.mascara(lista, c) else { return i };
                    let regla = if *par_impar { FillRule::EvenOdd } else { FillRule::Winding };
                    let t = mul(ctm, &self.disp);
                    if *glifo && self.glifo(pm, forma, &t, pintura, c, m.as_deref()) {
                        return i;
                    }
                    self.pintar_forma(pm, forma, None, regla, &t, pintura, c, m.as_deref(), caja);
                }
                Orden::Trazar { forma, ctm, trazo, pintura, c, caja } => {
                    let Some(m) = self.mascara(lista, c) else { return i };
                    let t = mul(ctm, &self.disp);
                    self.pintar_forma(pm, forma, Some(trazo), FillRule::Winding, &t, pintura, c, m.as_deref(), caja);
                }
                Orden::Imagen { img, ctm, alfa, color: col, c, .. } => {
                    let Some(m) = self.mascara(lista, c) else { return i };
                    let t = mul(ctm, &self.disp);
                    self.imagen(pm, img, &t, *alfa, col.as_ref(), c, m.as_deref());
                }
                Orden::Sombra { sh, matriz, alfa, c, caja } => {
                    let Some(m) = self.mascara(lista, c) else { return i };
                    let region = self.en_pixeles(caja);
                    let t = mul(matriz, &self.disp);
                    if let Some((p, x, y)) = sh.pintar(&t, region, false) {
                        let pp = PixmapPaint { opacity: *alfa, blend_mode: c.mezcla, quality: FilterQuality::Nearest };
                        pm.draw_pixmap(x, y, p.as_ref(), &pp, Transform::identity(), m.as_deref());
                        self.pintadas += 1;
                    }
                }
                Orden::Abrir { modo: super::lista::modo_grupo::DIRECTO, .. } => {
                    // Sin capa: lo de dentro se pinta aquí mismo (el `Cerrar` no hace nada).
                }
                Orden::Abrir { alfa, c, fin: f, modo: super::lista::modo_grupo::NO_AISLADO, .. } => {
                    let f = *f;
                    let Some(m) = self.mascara(lista, c) else {
                        return f + 1;
                    };
                    // No aislado (11.4.8): lo de dentro se mezcla con una copia del fondo y luego el fondo se lleva
                    // hacia ese resultado según el alfa (y la máscara) del grupo.
                    let fondo = pm.as_ref().to_owned();
                    let mut capa = fondo.clone();
                    self.prof += 1;
                    self.pintar_de(lista, i, f, &mut capa.as_mut());
                    self.prof -= 1;
                    let a = (*alfa).clamp(0.0, 1.0);
                    let datos_m = m.as_deref().map(|mm| mm.data());
                    let dst = pm.data_mut();
                    for (k, (d, s)) in dst.chunks_exact_mut(4).zip(capa.data().chunks_exact(4)).enumerate() {
                        let t = a * datos_m.map(|x| x[k] as f32 / 255.0).unwrap_or(1.0);
                        if t <= 0.0 {
                            continue;
                        }
                        for j in 0..4 {
                            d[j] = (d[j] as f32 + (s[j] as f32 - d[j] as f32) * t).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                    self.pintadas += 1;
                    i = f + 1;
                }
                Orden::Abrir { alfa, c, fin: f, .. } => {
                    let f = *f;
                    let Some(m) = self.mascara(lista, c) else {
                        return f + 1;
                    };
                    if let Some(mut capa) = Pixmap::new(self.w, self.h) {
                        self.prof += 1;
                        self.pintar_de(lista, i, f, &mut capa.as_mut());
                        self.prof -= 1;
                        let pp = PixmapPaint { opacity: *alfa, blend_mode: c.mezcla, quality: FilterQuality::Nearest };
                        pm.draw_pixmap(0, 0, capa.as_ref(), &pp, Transform::identity(), m.as_deref());
                    }
                    i = f + 1;
                }
                Orden::Cerrar => {}
            }
        }
        i
    }

    /// Un glifo de la caché de glifos rasterizados (si se puede: sin giro, de color liso y no muy grande).
    fn glifo(&mut self, pm: &mut PixmapMut, forma: &Arc<Path>, t: &M, pintura: &Pintura, c: &Comun, m: Option<&Mask>) -> bool {
        let Pintura::Solido(col) = pintura else { return false };
        if t[1] != 0.0 || t[2] != 0.0 || !(t[0].is_finite() && t[3].is_finite() && t[4].is_finite() && t[5].is_finite()) {
            return false;
        }
        if t[4].abs() > LIMITE || t[5].abs() > LIMITE {
            return true; // fuera de todo: no se pinta
        }
        let col = match self.forzado {
            Some(f) => [f[0], f[1], f[2], col[3]],
            None => *col,
        };
        // La posición, a 1/SUB de píxel.
        // La escala, exacta (el mismo tamaño de letra da los mismos bits).
        let (qx, qy) = (t[0], t[3]);
        if qx == 0.0 || qy == 0.0 {
            return false;
        }
        // Se redondea la posición entera a 1/SUB y luego se parte en píxel + fracción (antes la fracción se redondeaba
        // sola y se quedaba en 7/8 cuando tocaba pasar al píxel siguiente: hasta 1/8 de píxel de error, que ampliado
        // se notaba como letras que «se mueven» entre la hoja y la tesela).
        // Las letras pequeñas (las de la hoja entera, que luego se ve ampliada mientras llegan las teselas) van a 1/16
        // de píxel: ahí un error de 1/16 se multiplica por el aumento. Las grandes, a 1/8 (más no se ve).
        let sub = if self.fino && (forma.bounds().height() as f64 * qy.abs()) <= 24.0 { SUB_FINO } else { SUB };
        let (qx_sub, qy_sub) = ((t[4] * sub).round(), (t[5] * sub).round());
        let (ix, iy) = ((qx_sub / sub).floor(), (qy_sub / sub).floor());
        let fx = (qx_sub - ix * sub).clamp(0.0, sub - 1.0) as u8;
        let fy = (qy_sub - iy * sub).clamp(0.0, sub - 1.0) as u8;
        // **Sin el color en la clave** (dic-2026): se guarda la cobertura (1 byte por píxel) y se colorea al componer. El
        // mismo glifo en otro color (enlaces, títulos, un plano con capas de colores) ya no se rasteriza otra vez, y la
        // caché ocupa la cuarta parte.
        let clave = ClaveGlifo { forma: Arc::as_ptr(forma) as usize, sx: qx.to_bits(), sy: qy.to_bits(), fx, fy, fino: self.fino };
        let cache = &self.doc.dibujo.glifos;
        let hecho = cache.lock().unwrap().buscar(&clave);
        let (px, ox, oy) = match hecho {
            Some((p, ox, oy)) => (p, ox as f64, oy as f64),
            None => {
                let tq = [qx, 0.0, 0.0, qy, fx as f64 / sub, fy as f64 / sub];
                let b = forma.bounds();
                let bb = caja_de([b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64], &tq);
                let (ox, oy) = (bb[0].floor() - 1.0, bb[1].floor() - 1.0);
                let (w, h) = ((bb[2].ceil() + 1.0 - ox) as i64, (bb[3].ceil() + 1.0 - oy) as i64);
                // Las letras grandes van como trayectos (no compensa guardarlas).
                if w <= 0 || h <= 0 || w > 160 || h > 160 {
                    return false;
                }
                let (w, h) = (w as u32, h as u32);
                // **La cobertura exacta** (dic-2026, ver [super::cobertura]): el área de cada píxel que tapa la forma, a
                // 1×. Es el límite del supersampling de caja que se hacía antes (máscara a 8× y promedio), sin su coste.
                let Some(datos) = super::cobertura::cobertura(forma, qx, qy, tq[4] - ox, tq[5] - oy, w, h) else { return false };
                let p = Cobertura { w, h, datos };
                let p = Arc::new(p);
                cache.lock().unwrap().poner(clave, (p.clone(), ox as f32, oy as f32));
                (p, ox, oy)
            }
        };
        let (gx, gy) = ((ix + ox) as i32, (iy + oy) as i32);
        let pre = premultiplicado(col);
        if m.is_none() && c.mezcla == tiny_skia::BlendMode::SourceOver {
            // Lo corriente (texto liso, sin recorte con máscara): se compone aquí mismo, sin montar la tubería.
            componer_directo(pm, &px, pre, gx, gy);
        } else {
            let Some(p) = px.coloreada(pre) else { return false };
            let pp = PixmapPaint { opacity: 1.0, blend_mode: c.mezcla, quality: FilterQuality::Nearest };
            pm.draw_pixmap(gx, gy, p.as_ref(), &pp, Transform::identity(), m);
        }
        self.pintadas += 1;
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_forma(&mut self, pm: &mut PixmapMut, forma: &Path, trazo: Option<&Trazo>, regla: FillRule, t: &M, pintura: &Pintura, c: &Comun, m: Option<&Mask>, caja: &[f64; 4]) {
        // Coordenadas fuera de toda medida (un PDF roto o malicioso): tiny-skia no está hecho para ellas.
        let medio = trazo.map(|tr| tr.ancho as f64 * escala_de(t)).unwrap_or(0.0);
        if !en_rango(forma, t, medio) || medio > 1.0e5 {
            return;
        }
        let tt = ts(t);
        // Una línea más fina que un píxel se pinta de un píxel, pero con la tinta que le toca (una de 0,3 px, a la mitad,
        // y entera desde 2/3 de píxel); la de grosor 0 («la más fina posible»), entera.
        let mut tenue = 1.0f32;
        let stroke = trazo.map(|tr| {
            let k = escala_de(t);
            let mut s = Stroke { width: tr.ancho, miter_limit: tr.inglete, line_cap: tr.cap, line_join: tr.join, dash: None };
            // Más fina que un píxel: un píxel (la línea de grosor 0 de PDF es «la más fina que se pueda»).
            let px = (tr.ancho as f64) * k;
            if px < UMBRAL_FINA {
                s.width = 0.0;
                if tr.ancho > 0.0 {
                    tenue = (px as f32 * 1.5).clamp(0.5, 1.0);
                }
            }
            if let Some((a, fase)) = &tr.guiones {
                let mut a = a.clone();
                if a.len() % 2 == 1 {
                    a.extend_from_within(..);
                }
                // Guiones de menos de una décima de píxel (o tantos que no se verían): la línea entera.
                let suma: f32 = a.iter().sum();
                let b = forma.bounds();
                let largo = ((b.width() + b.height()) as f64 * k).max(1.0);
                if a.iter().all(|x| *x >= 0.0 && x.is_finite()) && suma as f64 * k > 0.1 && largo / (suma as f64 * k) < 200_000.0 && fase.is_finite() {
                    s.dash = StrokeDash::new(a, *fase);
                }
            }
            s
        });
        match pintura {
            Pintura::Solido(col) => {
                let mut col = match self.forzado {
                    Some(f) => [f[0], f[1], f[2], col[3]],
                    None => *col,
                };
                col[3] *= tenue;
                let mut p = Paint::default();
                p.set_color(color(col));
                p.anti_alias = true;
                p.blend_mode = c.mezcla;
                // Una línea de un píxel horizontal o vertical, sin antialias: un píxel lleno (como los visores) y no
                // dos a medias cuando cae entre dos filas.
                if stroke.as_ref().map(|s| s.width == 0.0 && s.dash.is_none()).unwrap_or(false) && rectilinea(forma, t) {
                    // Cada tramo, un rectángulo de un píxel en la rejilla (con antialias da lo mismo que sin él, y
                    // las líneas sin antialias de tiny-skia fallan con máscara en el borde de la tesela).
                    if let Some(rs) = rects_de_linea(forma, t) {
                        // Lo más corriente en un plano (miles de líneas finas): color liso, normal y sin recorte con
                        // máscara. Entonces se escriben los píxeles aquí mismo, sin pasar por la tubería de tiny-skia
                        // (que para tramos de pocos píxeles cuesta más montarla que pintarlos).
                        if m.is_none() && c.mezcla == tiny_skia::BlendMode::SourceOver {
                            rellenar_directo(pm, &rs, col);
                        } else {
                            let mut pb = tiny_skia::PathBuilder::new();
                            for r in &rs {
                                if let Some(r) = tiny_skia::Rect::from_ltrb(r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32) {
                                    pb.push_rect(r);
                                }
                            }
                            if let Some(r) = pb.finish() {
                                pm.fill_path(&r, &p, FillRule::Winding, Transform::identity(), m);
                            }
                        }
                        self.pintadas += 1;
                        return;
                    }
                }
                // Una línea fina (de un píxel) de tramos rectos, lisa, normal y sin máscara: a mano (ver
                // `linea_fina_directa`), que en un plano son decenas de miles.
                if let Some(s) = &stroke {
                    if s.width == 0.0 && s.dash.is_none() && m.is_none() && c.mezcla == tiny_skia::BlendMode::SourceOver && linea_fina_directa(pm, forma, t, col) {
                        self.pintadas += 1;
                        return;
                    }
                }
                match &stroke {
                    Some(s) => pm.stroke_path(forma, &p, s, tt, m),
                    None => pm.fill_path(forma, &p, regla, tt, m),
                }
            }
            Pintura::Mosaico(mos, col, alfa) => {
                let Some((celda, sts)) = self.celda(mos, col.or(self.forzado)) else { return };
                // El sombreador va en el espacio del trayecto (tiny-skia le aplica la misma transformación).
                let Some(inv) = inversa(t) else { return };
                let sp = mul(&sts, &inv);
                if !sp.iter().all(|v| v.is_finite() && v.abs() < 1.0e9) {
                    return;
                }
                let mut p = Paint::default();
                p.shader = tiny_skia::Pattern::new(celda.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, *alfa, ts(&sp));
                p.anti_alias = true;
                p.blend_mode = c.mezcla;
                match &stroke {
                    Some(s) => pm.stroke_path(forma, &p, s, tt, m),
                    None => pm.fill_path(forma, &p, regla, tt, m),
                }
            }
            Pintura::Sombreado(sh, mm, alfa) => {
                // La forma como máscara (× la del recorte) y el sombreado debajo.
                let Some(mut mask) = Mask::new(self.w, self.h) else { return };
                match &stroke {
                    Some(s) => {
                        let res = tiny_skia::PathStroker::compute_resolution_scale(&tt);
                        let mut s = s.clone();
                        if s.width == 0.0 {
                            s.width = (1.0 / escala_de(t)) as f32;
                        }
                        if let Some(trazado) = forma.stroke(&s, res) {
                            mask.fill_path(&trazado, FillRule::Winding, true, tt);
                        }
                    }
                    None => mask.fill_path(forma, regla, true, tt),
                }
                if let Some(m) = m {
                    multiplicar(&mut mask, m);
                }
                let region = self.en_pixeles(caja);
                let t2 = mul(mm, &self.disp);
                if let Some((p, x, y)) = sh.pintar(&t2, region, true) {
                    let pp = PixmapPaint { opacity: *alfa, blend_mode: c.mezcla, quality: FilterQuality::Nearest };
                    pm.draw_pixmap(x, y, p.as_ref(), &pp, Transform::identity(), Some(&mask));
                }
            }
        }
        self.pintadas += 1;
    }

    /// La celda de un patrón de mosaico a la resolución de la tesela, y la transformación del sombreador.
    fn celda(&mut self, m: &Mosaico, col: Option<[f32; 3]>) -> Option<(Pixmap, M)> {
        if self.prof > 8 {
            return None;
        }
        let t = mul(&m.matriz, &self.disp);
        let (xs, ys) = (m.paso[0].abs().max(1e-6), m.paso[1].abs().max(1e-6));
        let k = escala_de(&t).max(1e-6);
        let mut cw = (xs * k).round().max(1.0);
        let mut ch = (ys * k).round().max(1.0);
        // No más de 2048 de lado ni 4 MP (si no, la celda se pinta a menos resolución).
        let tope = 2048.0f64;
        let r = (tope / cw).min(tope / ch).min(1.0).min((4.0e6 / (cw * ch)).sqrt());
        if r < 1.0 {
            cw = (cw * r).floor().max(1.0);
            ch = (ch * r).floor().max(1.0);
        }
        let (sx, sy) = (cw / xs, ch / ys);
        let mut p = Pixmap::new(cw as u32, ch as u32)?;
        let [bx0, by0, bx1, by1] = m.caja;
        let mut l = Lienzo::nuevo(self.doc, ID, cw as u32, ch as u32, self.cancelar);
        l.prof = self.prof + 1;
        l.forzado = if m.sin_color { col.or(Some([0.0; 3])) } else { self.forzado };
        // Lo que sobresale del paso se repite también (hasta un paso a cada lado).
        let rx = if bx1 - bx0 > xs + 1e-6 { 1 } else { 0 };
        let ry = if by1 - by0 > ys + 1e-6 { 1 } else { 0 };
        for i in -rx..=rx {
            for j in -ry..=ry {
                let disp = [sx, 0.0, 0.0, sy, (-bx0 + i as f64 * xs) * sx, (-by0 + j as f64 * ys) * sy];
                l.disp = disp;
                l.caja = inversa(&disp).map(|inv| caja_de([0.0, 0.0, cw, ch], &inv)).unwrap_or([0.0; 4]);
                l.recortes.clear();
                l.suaves.clear();
                l.combinadas.clear();
                l.pintar(&m.lista, &mut p.as_mut());
            }
        }
        let sts = mul(&[1.0 / sx, 0.0, 0.0, 1.0 / sy, bx0, by0], &t);
        Some((p, sts))
    }

    #[allow(clippy::too_many_arguments)]
    fn imagen(&mut self, pm: &mut PixmapMut, img: &super::imagen::ImagenPdf, t: &M, alfa: f32, col: Option<&Pintura>, c: &Comun, m: Option<&Mask>) {
        let k = escala_de(t);
        let cj = caja_de([0.0, 0.0, 1.0, 1.0], t);
        if !cj.iter().all(|v| v.is_finite() && v.abs() < LIMITE) || k < 1e-9 {
            return;
        }
        // Cuántos píxeles de pantalla toca un píxel de la imagen: de ahí, el nivel de detalle.
        let w0 = img.flujo.dicc.get(b"Width").or_else(|| img.flujo.dicc.get(b"W")).and_then(|o| self.doc.resolver(o).como_num()).unwrap_or(1.0).max(1.0);
        let h0 = img.flujo.dicc.get(b"Height").or_else(|| img.flujo.dicc.get(b"H")).and_then(|o| self.doc.resolver(o).como_num()).unwrap_or(1.0).max(1.0);
        let escala = k / (w0 * h0).sqrt();
        let px = match col {
            Some(Pintura::Solido(cc)) => {
                let cc = match self.forzado {
                    Some(f) => [f[0], f[1], f[2], cc[3]],
                    None => *cc,
                };
                img.coloreada(self.doc, cc, escala)
            }
            Some(_) => img.coloreada(self.doc, [0.0, 0.0, 0.0, 1.0], escala),
            None => img.pixeles(self.doc, escala),
        };
        let Some((p, _)) = px else { return };
        let (w, h) = (p.width() as f64, p.height() as f64);
        let mt = mul(&[1.0 / w, 0.0, 0.0, -1.0 / h, 0.0, 1.0], t);
        // Ampliada y sin /Interpolate: cada muestra es un cuadro nítido (como los visores); reducida, suavizada.
        let ampliada = (t[0] * t[0] + t[1] * t[1]).sqrt() / w > 1.5 && (t[2] * t[2] + t[3] * t[3]).sqrt() / h > 1.5;
        let calidad = if ampliada && !img.interpolar { FilterQuality::Nearest } else { FilterQuality::Bilinear };
        let opacidad = if col.is_some() { 1.0 } else { alfa };
        // Lo corriente (una foto o un escaneado sin girar, suavizada, sin máscara ni mezcla): directo, sin la tubería de
        // coma flotante de tiny-skia, que era el 37 % del tiempo de una hoja escaneada.
        let directa = opacidad >= 1.0 && m.is_none() && c.mezcla == tiny_skia::BlendMode::SourceOver;
        if !(directa && imagen_directa(pm, &p, &mt, calidad == FilterQuality::Nearest)) {
            let pp = PixmapPaint { opacity: opacidad, blend_mode: c.mezcla, quality: calidad };
            pm.draw_pixmap(0, 0, (*p).as_ref(), &pp, ts(&mt), m);
        }
        self.pintadas += 1;
    }
}

/// Hasta dónde (en píxeles, desde la tesela) se le da a tiny-skia un trayecto: más allá es un PDF roto o malicioso.
pub(crate) const LIMITE: f64 = 4.0e6;

/// Si el trayecto transformado tiene coordenadas razonables (finitas y a menos de [LIMITE]).
pub(crate) fn en_rango(p: &Path, t: &M, margen: f64) -> bool {
    if !t.iter().all(|v| v.is_finite()) {
        return false;
    }
    let b = p.bounds();
    let c = caja_de([b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64], t);
    c.iter().all(|v| v.is_finite() && v.abs() + margen < LIMITE)
}

/// **Un glifo ya rasterizado**: su cobertura (0–255, redondeada) por píxel, sin color.
pub(crate) struct Cobertura {
    w: u32,
    h: u32,
    datos: Vec<u8>,
}

impl Cobertura {
    /// En RGBA premultiplicado del color `pre` (lo raro: con mezcla o con máscara, para la tubería de tiny-skia).
    fn coloreada(&self, pre: [u32; 4]) -> Option<Pixmap> {
        let mut p = Pixmap::new(self.w, self.h)?;
        for (d, &cob) in p.data_mut().chunks_exact_mut(4).zip(&self.datos) {
            if cob != 0 {
                d.copy_from_slice(&tinta(pre, cob as u32));
            }
        }
        Some(p)
    }
}

/// El color premultiplicado, en 0–255 (para multiplicar una sola vez por la cobertura).
fn premultiplicado(col: [f32; 4]) -> [u32; 4] {
    let a = col[3].clamp(0.0, 1.0);
    [col[0].clamp(0.0, 1.0) * a, col[1].clamp(0.0, 1.0) * a, col[2].clamp(0.0, 1.0) * a, a].map(|v| (v * 255.0 + 0.5) as u32)
}

/// El píxel premultiplicado de `pre` con cobertura `cob` (0–255): `pre·cob/255` redondeado, sin dividir.
#[inline(always)]
fn tinta(pre: [u32; 4], cob: u32) -> [u8; 4] {
    pre.map(|c| {
        let v = c * cob + 128;
        ((v + (v >> 8)) >> 8).min(255) as u8
    })
}

/// **Una imagen sin girar, «fuente sobre destino»** (dic-2026, docs/rendimiento.md): lo mismo que `draw_pixmap` de
/// tiny-skia con `FilterQuality::Bilinear` (o `Nearest` con `cercano`: el píxel que contiene el centro) —muestra en el
/// centro de cada píxel de destino, bordes de la imagen repetidos, el rectángulo con antialias—, pero en enteros y sin
/// la tubería de coma flotante. `mt` lleva los píxeles de `src` al destino; false si no es una escala sin giro
/// (entonces, la tubería).
pub(crate) fn imagen_directa(pm: &mut PixmapMut, src: &Pixmap, mt: &M, cercano: bool) -> bool {
    let [sx, b, c, sy, tx, ty] = *mt;
    if b != 0.0 || c != 0.0 || !(sx.is_finite() && sy.is_finite() && tx.is_finite() && ty.is_finite()) || sx.abs() < 1e-9 || sy.abs() < 1e-9 {
        return false;
    }
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let (dw, dh) = (pm.width() as i64, pm.height() as i64);
    // El rectángulo de la imagen en el destino.
    let (x0, x1) = (tx.min(tx + sx * sw as f64), tx.max(tx + sx * sw as f64));
    let (y0, y1) = (ty.min(ty + sy * sh as f64), ty.max(ty + sy * sh as f64));
    let (cx0, cx1) = ((x0.floor() as i64).max(0), (x1.ceil() as i64).min(dw));
    let (cy0, cy1) = ((y0.floor() as i64).max(0), (y1.ceil() as i64).min(dh));
    if cx0 >= cx1 || cy0 >= cy1 {
        return true;
    }
    // Por columna: las dos muestras, el peso de la segunda (0–256) y cuánto del píxel tapa la imagen (0–256).
    let cubre = |p: i64, a: f64, z: f64| -> u32 { (((p as f64 + 1.0).min(z) - (p as f64).max(a)).clamp(0.0, 1.0) * 256.0).round() as u32 };
    let muestra = |p: i64, t: f64, s: f64, n: usize| -> (usize, usize, u32) {
        if cercano {
            let i = (((p as f64 + 0.5 - t) / s).floor()).clamp(0.0, n as f64 - 1.0) as usize;
            return (i, i, 0);
        }
        let u = (p as f64 + 0.5 - t) / s - 0.5;
        let i = u.floor();
        let f = ((u - i) * 256.0).round() as u32;
        let (i0, i1) = (i.clamp(0.0, n as f64 - 1.0) as usize, (i + 1.0).clamp(0.0, n as f64 - 1.0) as usize);
        if f >= 256 {
            (i1, i1, 0)
        } else {
            (i0, i1, f)
        }
    };
    let cols: Vec<(usize, usize, u32, u32)> = (cx0..cx1)
        .map(|x| {
            let (i0, i1, f) = muestra(x, tx, sx, sw);
            (i0 * 4, i1 * 4, f, cubre(x, x0, x1))
        })
        .collect();
    let s = src.data();
    let dd = pm.data_mut();
    for y in cy0..cy1 {
        let (j0, j1, fy) = muestra(y, ty, sy, sh);
        let cy = cubre(y, y0, y1);
        let (f0, f1) = (&s[j0 * sw * 4..(j0 + 1) * sw * 4], &s[j1 * sw * 4..(j1 + 1) * sw * 4]);
        let fila = &mut dd[(y * dw + cx0) as usize * 4..(y * dw + cx1) as usize * 4];
        for (&(i0, i1, fx, cx), d) in cols.iter().zip(fila.chunks_exact_mut(4)) {
            let cob = cx * cy; // 0–65536
            if cob == 0 {
                continue;
            }
            let mut px = [0u32; 4];
            if fx == 0 && fy == 0 {
                // El vecino más cercano (o una muestra justo en el centro): tal cual.
                for k in 0..4 {
                    px[k] = f0[i0 + k] as u32;
                }
            } else {
                let (wx1, wy1) = (fx, fy);
                let (wx0, wy0) = (256 - fx, 256 - fy);
                for k in 0..4 {
                    let arriba = f0[i0 + k] as u32 * wx0 + f0[i1 + k] as u32 * wx1;
                    let abajo = f1[i0 + k] as u32 * wx0 + f1[i1 + k] as u32 * wx1;
                    px[k] = (arriba * wy0 + abajo * wy1 + 32768) >> 16;
                }
            }
            if cob >= 65536 && px[3] == 255 {
                d[0] = px[0] as u8;
                d[1] = px[1] as u8;
                d[2] = px[2] as u8;
                d[3] = 255;
                continue;
            }
            // Premultiplicado: d = s·cob + d·(1 − a·cob).
            let a = (px[3] * cob + 32768) >> 16; // 0–255
            for k in 0..4 {
                let sk = (px[k] * cob + 32768) >> 16;
                let v = d[k] as u32 * (255 - a) + 128;
                d[k] = (sk + ((v + (v >> 8)) >> 8)).min(255) as u8;
            }
        }
    }
    true
}

/// «Fuente sobre destino» (premultiplicados) de un glifo del color `pre` en (`x`, `y`), recortado a la tesela. Da lo
/// mismo que colorearlo antes ([Cobertura::coloreada]) y componerlo.
fn componer_directo(pm: &mut PixmapMut, src: &Cobertura, pre: [u32; 4], x: i32, y: i32) {
    let (dw, dh) = (pm.width() as i32, pm.height() as i32);
    let (sw, sh) = (src.w as i32, src.h as i32);
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + sw).min(dw), (y + sh).min(dh));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let sd = &src.datos;
    let dd = pm.data_mut();
    for yy in y0..y1 {
        let so = ((yy - y) * sw + (x0 - x)) as usize;
        let d0 = ((yy * dw + x0) * 4) as usize;
        let n = (x1 - x0) as usize;
        // Sin saltos por píxel y vectorizado (dic-2026, [super::rapido]); el mismo resultado que colorear y componer.
        super::rapido::componer_cobertura(&sd[so..so + n], &mut dd[d0..d0 + n * 4], pre.map(|v| v.min(255) as u8));
    }
}

/// **La caché de glifos rasterizados** (dic-2026): dos generaciones en vez de vaciarla entera al llenarse. Lo que se usa
/// pasa a la nueva; cuando la nueva llega a la mitad del tope, la vieja se tira y la nueva pasa a vieja. Es un LRU
/// aproximado sin listas: al ampliar una zona con mucho texto ya no se rasteriza todo otra vez a cada tope.
pub(crate) struct CacheGlifos {
    nueva: HashMap<ClaveGlifo, (Arc<Cobertura>, f32, f32)>,
    vieja: HashMap<ClaveGlifo, (Arc<Cobertura>, f32, f32)>,
    bytes_nueva: usize,
    bytes_vieja: usize,
    pub(crate) tope: usize,
}

impl CacheGlifos {
    pub(crate) fn nueva(tope: usize) -> Self {
        CacheGlifos { nueva: HashMap::new(), vieja: HashMap::new(), bytes_nueva: 0, bytes_vieja: 0, tope }
    }

    fn peso(p: &Cobertura) -> usize {
        p.datos.len() + 64
    }

    pub(crate) fn buscar(&mut self, k: &ClaveGlifo) -> Option<(Arc<Cobertura>, f32, f32)> {
        if let Some(v) = self.nueva.get(k) {
            return Some(v.clone());
        }
        let v = self.vieja.remove(k)?;
        let tam = Self::peso(&v.0);
        self.bytes_vieja -= tam;
        self.poner(*k, v.clone());
        Some(v)
    }

    pub(crate) fn poner(&mut self, k: ClaveGlifo, v: (Arc<Cobertura>, f32, f32)) {
        let tam = Self::peso(&v.0);
        if let Some(antes) = self.nueva.insert(k, v) {
            self.bytes_nueva -= Self::peso(&antes.0);
        }
        self.bytes_nueva += tam;
        if self.bytes_nueva > self.tope / 2 {
            self.vieja = std::mem::take(&mut self.nueva);
            self.bytes_vieja = self.bytes_nueva;
            self.bytes_nueva = 0;
        }
    }

    pub(crate) fn memoria(&self) -> usize {
        self.bytes_nueva + self.bytes_vieja
    }

    pub(crate) fn vaciar(&mut self) {
        self.nueva.clear();
        self.vieja.clear();
        self.bytes_nueva = 0;
        self.bytes_vieja = 0;
    }
}

/// La clave de un glifo rasterizado.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaveGlifo {
    forma: usize,
    sx: u64,
    sy: u64,
    fx: u8,
    fy: u8,
    fino: bool,
}

/// Si todos los tramos de un trayecto son rectas horizontales o verticales una vez transformados (el salto entre dos
/// subtrayectos también cuenta: es conservador).
pub(crate) fn rectilinea(p: &Path, t: &M) -> bool {
    let giro = t[1].abs() < 1e-9 && t[2].abs() < 1e-9 || t[0].abs() < 1e-9 && t[3].abs() < 1e-9;
    if !giro || p.segments().any(|s| matches!(s, tiny_skia::PathSegment::QuadTo(..) | tiny_skia::PathSegment::CubicTo(..))) {
        return false;
    }
    p.points().windows(2).all(|w| (w[0].x - w[1].x).abs() <= 1e-4 || (w[0].y - w[1].y).abs() <= 1e-4)
}

/// Los tramos (horizontales o verticales) de una línea fina como rectángulos de un píxel en la rejilla.
pub(crate) fn rects_de_linea(p: &Path, t: &M) -> Option<Vec<[f64; 4]>> {
    let mut v: Vec<[f64; 4]> = Vec::new();
    let mut previo: Option<(f64, f64)> = None;
    let mut inicio: Option<(f64, f64)> = None;
    let tramo = |a: (f64, f64), b: (f64, f64), v: &mut Vec<[f64; 4]>| {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        let r = if (y1 - y0) <= (x1 - x0) {
            let y = y0.floor();
            [x0.floor(), y, x1.ceil().max(x0.floor() + 1.0), y + 1.0]
        } else {
            let x = x0.floor();
            [x, y0.floor(), x + 1.0, y1.ceil().max(y0.floor() + 1.0)]
        };
        if r.iter().all(|z| z.is_finite()) {
            v.push(r);
        }
    };
    for seg in p.segments() {
        match seg {
            tiny_skia::PathSegment::MoveTo(q) => {
                let a = aplicar(t, q.x as f64, q.y as f64);
                previo = Some(a);
                inicio = Some(a);
            }
            tiny_skia::PathSegment::LineTo(q) => {
                let b = aplicar(t, q.x as f64, q.y as f64);
                if let Some(a) = previo {
                    tramo(a, b, &mut v);
                }
                previo = Some(b);
            }
            tiny_skia::PathSegment::Close => {
                if let (Some(a), Some(b)) = (previo, inicio) {
                    tramo(a, b, &mut v);
                }
                previo = inicio;
            }
            _ => return None,
        }
    }
    (!v.is_empty()).then_some(v)
}

/// **Una línea de un píxel con antialias** (el algoritmo de Xiaolin Wu: cada columna —o fila, si es más vertical—
/// reparte la tinta entre los dos píxeles que cruza), compuesta «normal» a mano sobre el lienzo premultiplicado.
/// Solo trayectos de rectas (con curvas devuelve `false` y se pinta con tiny-skia).
fn linea_fina_directa(pm: &mut PixmapMut, forma: &Path, t: &M, col: [f32; 4]) -> bool {
    if forma.segments().any(|s| matches!(s, tiny_skia::PathSegment::QuadTo(..) | tiny_skia::PathSegment::CubicTo(..))) {
        return false;
    }
    let (w, h) = (pm.width() as i64, pm.height() as i64);
    let a = col[3].clamp(0.0, 1.0);
    let pre = [col[0].clamp(0.0, 1.0) * a, col[1].clamp(0.0, 1.0) * a, col[2].clamp(0.0, 1.0) * a, a];
    let datos = pm.data_mut();
    let mut poner = |x: i64, y: i64, cob: f32| {
        if x < 0 || y < 0 || x >= w || y >= h || cob <= 0.0 {
            return;
        }
        let o = ((y * w + x) * 4) as usize;
        let k = cob.min(1.0);
        let sa = pre[3] * k;
        for j in 0..4 {
            let s = pre[j] * k * 255.0;
            let d = datos[o + j] as f32;
            datos[o + j] = (s + d * (1.0 - sa) + 0.5).min(255.0) as u8;
        }
    };
    let mut tramo = |p0: (f64, f64), p1: (f64, f64)| {
        let (mut x0, mut y0, mut x1, mut y1) = (p0.0 - 0.5, p0.1 - 0.5, p1.0 - 0.5, p1.1 - 0.5);
        // Recorte burdo a la tesela (con margen): lo de fuera no se recorre.
        let (mx, my) = (w as f64 + 2.0, h as f64 + 2.0);
        if (x0 < -2.0 && x1 < -2.0) || (y0 < -2.0 && y1 < -2.0) || (x0 > mx && x1 > mx) || (y0 > my && y1 > my) {
            return;
        }
        let empinada = (y1 - y0).abs() > (x1 - x0).abs();
        if empinada {
            std::mem::swap(&mut x0, &mut y0);
            std::mem::swap(&mut x1, &mut y1);
        }
        if x0 > x1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
        }
        let dx = x1 - x0;
        let grad = if dx.abs() < 1e-9 { 0.0 } else { (y1 - y0) / dx };
        // La tinta por unidad de largo en la dirección principal (una línea a 45° no sale más clara).
        let tinta = (1.0 + grad * grad).sqrt().min(1.5) as f32;
        let lim = if empinada { (h, w) } else { (w, h) };
        let xa = x0.round().max(-1.0);
        let xb = x1.round().min(lim.0 as f64 + 1.0);
        if xb - xa > 1.0e6 {
            return;
        }
        // Los extremos, con la tinta de la parte del píxel que cubren.
        let mut x = xa;
        while x <= xb {
            let cubre = if x == xa && x == xb {
                (x1 - x0).abs().min(1.0)
            } else if x == xa {
                (xa + 0.5 - x0).clamp(0.0, 1.0)
            } else if x == xb {
                (x1 - (xb - 0.5)).clamp(0.0, 1.0)
            } else {
                1.0
            } as f32;
            let y = y0 + grad * (x - x0);
            let yi = y.floor();
            let f = (y - yi) as f32;
            let (c1, c2) = ((1.0 - f) * cubre * tinta, f * cubre * tinta);
            if empinada {
                poner(yi as i64, x as i64, c1);
                poner(yi as i64 + 1, x as i64, c2);
            } else {
                poner(x as i64, yi as i64, c1);
                poner(x as i64, yi as i64 + 1, c2);
            }
            x += 1.0;
        }
        let _ = lim.1;
    };
    let mut previo: Option<(f64, f64)> = None;
    let mut inicio: Option<(f64, f64)> = None;
    for seg in forma.segments() {
        match seg {
            tiny_skia::PathSegment::MoveTo(q) => {
                let a = aplicar(t, q.x as f64, q.y as f64);
                previo = Some(a);
                inicio = Some(a);
            }
            tiny_skia::PathSegment::LineTo(q) => {
                let b = aplicar(t, q.x as f64, q.y as f64);
                if let Some(a) = previo {
                    tramo(a, b);
                }
                previo = Some(b);
            }
            tiny_skia::PathSegment::Close => {
                if let (Some(a), Some(b)) = (previo, inicio) {
                    tramo(a, b);
                }
                previo = inicio;
            }
            _ => {}
        }
    }
    true
}

/// Rellena rectángulos de píxeles enteros con un color liso (RGBA sin premultiplicar), componiendo «normal» a mano
/// sobre el RGBA premultiplicado del lienzo.
fn rellenar_directo(pm: &mut PixmapMut, rects: &[[f64; 4]], col: [f32; 4]) {
    let (w, h) = (pm.width() as i64, pm.height() as i64);
    let a = col[3].clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let pre = [col[0].clamp(0.0, 1.0) * a, col[1].clamp(0.0, 1.0) * a, col[2].clamp(0.0, 1.0) * a, a].map(|v| (v * 255.0 + 0.5) as u32);
    let inv = 255 - pre[3];
    let datos = pm.data_mut();
    for r in rects {
        let x0 = (r[0] as i64).clamp(0, w);
        let x1 = (r[2] as i64).clamp(0, w);
        let y0 = (r[1] as i64).clamp(0, h);
        let y1 = (r[3] as i64).clamp(0, h);
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        for y in y0..y1 {
            let fila = &mut datos[((y * w + x0) * 4) as usize..((y * w + x1) * 4) as usize];
            if inv == 0 {
                let v = [pre[0] as u8, pre[1] as u8, pre[2] as u8, 255];
                for px in fila.chunks_exact_mut(4) {
                    px.copy_from_slice(&v);
                }
            } else {
                // `(x·inv + 127)/255` es el mismo redondeo que el `div255` de [super::rapido] (exacto en 0..=255·255).
                super::rapido::rellenar_fila(fila, pre.map(|v| v.min(255) as u8));
            }
        }
    }
}

/// Si un trayecto es un rectángulo alineado que cubre toda la tesela (entonces no recorta nada en ella).
pub(crate) fn cubre_todo(p: &Path, t: &M, w: u32, h: u32) -> bool {
    if t[1].abs() > 1e-9 || t[2].abs() > 1e-9 {
        return false;
    }
    let pts = p.points();
    if pts.len() < 4 || pts.len() > 5 {
        return false;
    }
    // Todos los puntos en dos x y dos y.
    let mut xs: Vec<f32> = pts.iter().map(|q| q.x).collect();
    let mut ys: Vec<f32> = pts.iter().map(|q| q.y).collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    xs.dedup();
    ys.dedup();
    if xs.len() != 2 || ys.len() != 2 {
        return false;
    }
    let b = caja_de([xs[0] as f64, ys[0] as f64, xs[1] as f64, ys[1] as f64], t);
    b[0] <= 0.0 && b[1] <= 0.0 && b[2] >= w as f64 && b[3] >= h as f64
}

#[allow(dead_code)]
fn sin_usar(_: Shader) {}

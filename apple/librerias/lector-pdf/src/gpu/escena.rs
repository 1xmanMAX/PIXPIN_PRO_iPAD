//! **De la lista de dibujo a una escena de vello** (dic-2026, fase 1 del dibujo por GPU): el mismo recorrido que
//! `pintor::Lienzo` (índice espacial, cajas, recortes, grupos) pero, en vez de rasterizar con tiny-skia, le da los
//! trayectos a un [Destino] de vello: `vello_hybrid::Scene` (la GPU compone los píxeles) o `vello_cpu::RenderContext`
//! (lo mismo en la CPU: pruebas sin GPU y banco).
//!
//! **Solo lo que sabe hacer igual que el pintor**: rellenos y trazos de color liso, glifos (como trayectos), recortes
//! (anidados), grupos aislados con alfa y grupos directos, con mezcla normal. Las mismas reglas del pintor para las
//! líneas finas: más finas que 1,5 px de pantalla, de un píxel con la tinta que les toca, y las horizontales y
//! verticales como rectángulos encajados en la rejilla (ver `pintor::rects_de_linea`). Lo demás (imágenes, sombreados,
//! mosaicos, máscaras suaves, grupos no aislados y modos de mezcla) da [Fallo::NoSoportado] y esa tesela la pinta el
//! pintor de siempre: así el resultado es el mismo con GPU o sin ella.
//!
//! Primero se recorre la tesela con [Mirar] (no construye nada) para saber si se puede; luego con el destino de verdad.

use crate::dibujo::lista::*;
use crate::dibujo::pintor::{cubre_todo, en_rango, rectilinea, rects_de_linea, LIMITE, UMBRAL_FINA};
use peniko::color::{AlphaColor, Srgb};
use peniko::kurbo::{Affine, BezPath, Cap, Join, Rect, Stroke};
use peniko::Fill;
use std::sync::atomic::{AtomicBool, Ordering};
use tiny_skia::{BlendMode, LineCap, LineJoin, Path, PathSegment};

/// Lo que recibe la escena (la API común de vello_hybrid y vello_cpu).
pub trait Destino {
    /// False: solo se mira si la tesela se puede traducir (no se construye nada).
    fn activo(&self) -> bool {
        true
    }
    fn transformar(&mut self, a: Affine);
    fn pintura(&mut self, c: AlphaColor<Srgb>);
    fn regla(&mut self, f: Fill);
    fn rellenar(&mut self, p: &BezPath);
    fn trazar(&mut self, p: &BezPath, s: &Stroke);
    fn rellenar_rect(&mut self, r: &Rect);
    /// Una capa de recorte con el trayecto (con la transformación y la regla de ahora).
    fn recorte(&mut self, p: &BezPath);
    /// Una capa aislada con este alfa (un grupo de transparencia).
    fn capa(&mut self, opacidad: f32);
    fn quitar(&mut self);
}

/// El destino que no construye nada: para mirar antes si la tesela se puede traducir entera.
pub struct Mirar;

impl Destino for Mirar {
    fn activo(&self) -> bool {
        false
    }
    fn transformar(&mut self, _: Affine) {}
    fn pintura(&mut self, _: AlphaColor<Srgb>) {}
    fn regla(&mut self, _: Fill) {}
    fn rellenar(&mut self, _: &BezPath) {}
    fn trazar(&mut self, _: &BezPath, _: &Stroke) {}
    fn rellenar_rect(&mut self, _: &Rect) {}
    fn recorte(&mut self, _: &BezPath) {}
    fn capa(&mut self, _: f32) {}
    fn quitar(&mut self) {}
}

/// Por qué una tesela no se traduce (y la pinta el pintor de siempre).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    NoSoportado(&'static str),
    Cancelado,
}

macro_rules! destino_vello {
    ($t:ty) => {
        impl Destino for $t {
            fn transformar(&mut self, a: Affine) {
                self.set_transform(a);
            }
            fn pintura(&mut self, c: AlphaColor<Srgb>) {
                self.set_paint(c);
            }
            fn regla(&mut self, f: Fill) {
                self.set_fill_rule(f);
            }
            fn rellenar(&mut self, p: &BezPath) {
                self.fill_path(p);
            }
            fn trazar(&mut self, p: &BezPath, s: &Stroke) {
                self.set_stroke(s.clone());
                self.stroke_path(p);
            }
            fn rellenar_rect(&mut self, r: &Rect) {
                self.fill_rect(r);
            }
            fn recorte(&mut self, p: &BezPath) {
                self.push_clip_layer(p);
            }
            fn capa(&mut self, opacidad: f32) {
                self.push_opacity_layer(opacidad);
            }
            fn quitar(&mut self) {
                self.pop_layer();
            }
        }
    };
}

#[cfg(feature = "gpu")]
destino_vello!(vello_hybrid::Scene);
#[cfg(feature = "vello-cpu")]
destino_vello!(vello_cpu::RenderContext);

/// La transformación de la lista (`[a b c d e f]`) en kurbo.
pub fn afin(m: &M) -> Affine {
    Affine::new(*m)
}

/// Un trayecto de tiny-skia como `BezPath` de kurbo (en su espacio, sin transformar).
pub fn camino(p: &Path) -> BezPath {
    let mut b = BezPath::new();
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(q) => b.move_to((q.x as f64, q.y as f64)),
            PathSegment::LineTo(q) => b.line_to((q.x as f64, q.y as f64)),
            PathSegment::QuadTo(a, q) => b.quad_to((a.x as f64, a.y as f64), (q.x as f64, q.y as f64)),
            PathSegment::CubicTo(a, c, q) => b.curve_to((a.x as f64, a.y as f64), (c.x as f64, c.y as f64), (q.x as f64, q.y as f64)),
            PathSegment::Close => b.close_path(),
        }
    }
    b
}

fn color(c: [f32; 4]) -> AlphaColor<Srgb> {
    AlphaColor::new([c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), c[3].clamp(0.0, 1.0)])
}

fn regla(par_impar: bool) -> Fill {
    if par_impar {
        Fill::EvenOdd
    } else {
        Fill::NonZero
    }
}

/// Los guiones que el pintor usaría (los mismos topes: ver `Lienzo::pintar_forma`), o `None` (línea entera).
fn guiones(tr: &Trazo, forma: &Path, k: f64) -> Option<(Vec<f64>, f64)> {
    let (a, fase) = tr.guiones.as_ref()?;
    let mut a = a.clone();
    if a.len() % 2 == 1 {
        a.extend_from_within(..);
    }
    let suma: f32 = a.iter().sum();
    let b = forma.bounds();
    let largo = ((b.width() + b.height()) as f64 * k).max(1.0);
    if a.iter().all(|x| *x >= 0.0 && x.is_finite()) && suma as f64 * k > 0.1 && largo / (suma as f64 * k) < 200_000.0 && fase.is_finite() && !a.is_empty() {
        Some((a.iter().map(|x| *x as f64).collect(), *fase as f64))
    } else {
        None
    }
}

/// **Traduce la lista de una tesela** a un [Destino]. `disp`: de la vista a los píxeles de la tesela (`w`×`h`).
pub struct Traductor<'a> {
    disp: M,
    w: u32,
    h: u32,
    caja: [f64; 4],
    cancelar: Option<&'a AtomicBool>,
    /// Los recortes puestos ahora, por nivel de grupo (sus índices, del de fuera al de dentro).
    pila: Vec<Vec<u32>>,
    candidatos: Vec<u32>,
    pub pintadas: usize,
}

type R<T> = Result<T, Fallo>;

impl<'a> Traductor<'a> {
    pub fn nuevo(disp: M, w: u32, h: u32, cancelar: Option<&'a AtomicBool>) -> Self {
        let caja = match inversa(&disp) {
            Some(inv) => caja_de([0.0, 0.0, w as f64, h as f64], &inv),
            None => [0.0; 4],
        };
        Traductor { disp, w, h, caja, cancelar, pila: vec![Vec::new()], candidatos: Vec::new(), pintadas: 0 }
    }

    fn cancelado(&self) -> bool {
        self.cancelar.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false)
    }

    fn toca(&self, c: &[f64; 4]) -> bool {
        c[2] >= self.caja[0] && c[0] <= self.caja[2] && c[3] >= self.caja[1] && c[1] <= self.caja[3] && c[2] >= c[0] && c[3] >= c[1]
    }

    /// Toda la lista, con el papel `fondo` debajo (RGBA sin premultiplicar) si lo hay.
    pub fn traducir<D: Destino>(&mut self, lista: &Lista, fondo: Option<[u8; 4]>, d: &mut D) -> R<()> {
        self.pila = vec![Vec::new()];
        self.pintadas = 0;
        if let (Some(f), true) = (fondo, d.activo()) {
            d.transformar(Affine::IDENTITY);
            d.pintura(AlphaColor::from_rgba8(f[0], f[1], f[2], f[3]));
            d.rellenar_rect(&Rect::new(0.0, 0.0, self.w as f64, self.h as f64));
        }
        let r = self.tramo(lista, 0, lista.ordenes.len(), d);
        let quedan = self.pila.pop().map(|v| v.len()).unwrap_or(0);
        if d.activo() {
            for _ in 0..quedan {
                d.quitar();
            }
        }
        r
    }

    fn tramo<D: Destino>(&mut self, lista: &Lista, ini: usize, fin: usize, d: &mut D) -> R<()> {
        let fin = fin.min(lista.ordenes.len());
        if let Some(ix) = lista.indice(ini, fin) {
            if let Some(ix) = ix.get().and_then(|x| x.as_ref()) {
                let mut cands = std::mem::take(&mut self.candidatos);
                if ix.consultar(&self.caja, &mut cands) {
                    let mut r = Ok(());
                    for (n, &k) in cands.iter().enumerate() {
                        if n % 128 == 127 && self.cancelado() {
                            r = Err(Fallo::Cancelado);
                            break;
                        }
                        if let Err(e) = self.orden(lista, k as usize, d) {
                            r = Err(e);
                            break;
                        }
                    }
                    cands.clear();
                    self.candidatos = cands;
                    return r;
                }
                self.candidatos = cands;
            }
        }
        let mut i = ini;
        while i < fin {
            if i % 256 == 255 && self.cancelado() {
                return Err(Fallo::Cancelado);
            }
            i = self.orden(lista, i, d)?;
        }
        Ok(())
    }

    /// Solo color liso, mezcla normal y sin máscara suave (lo demás, el pintor).
    fn comun(c: &Comun) -> R<()> {
        if c.mezcla != BlendMode::SourceOver {
            return Err(Fallo::NoSoportado("modo de mezcla"));
        }
        if c.mascara.is_some() {
            return Err(Fallo::NoSoportado("máscara suave"));
        }
        Ok(())
    }

    fn solido(p: &Pintura) -> R<[f32; 4]> {
        match p {
            Pintura::Solido(c) => Ok(*c),
            Pintura::Sombreado(..) => Err(Fallo::NoSoportado("relleno con sombreado")),
            Pintura::Mosaico(..) => Err(Fallo::NoSoportado("relleno con mosaico")),
        }
    }

    /// Pone los recortes de `id` (los que recortan algo en esta tesela). `false`: no se ve nada.
    fn recortar<D: Destino>(&mut self, lista: &Lista, id: Option<u32>, d: &mut D) -> R<bool> {
        let mut quiero: Vec<u32> = Vec::new();
        let mut actual = id;
        let mut vueltas = 0;
        while let Some(i) = actual {
            vueltas += 1;
            let Some(r) = lista.recortes.get(i as usize) else { return Err(Fallo::NoSoportado("recorte roto")) };
            if vueltas > 4096 {
                return Err(Fallo::NoSoportado("recorte roto"));
            }
            if !self.toca(&r.caja) {
                return Ok(false);
            }
            let t = mul(&r.ctm, &self.disp);
            if en_rango(&r.forma, &t, 0.0) && !cubre_todo(&r.forma, &t, self.w, self.h) {
                quiero.push(i);
            }
            actual = r.padre;
        }
        quiero.reverse();
        let pila = self.pila.last_mut().expect("siempre hay un nivel");
        let comun = pila.iter().zip(&quiero).take_while(|(a, b)| a == b).count();
        let quitar = pila.len() - comun;
        pila.truncate(comun);
        pila.extend_from_slice(&quiero[comun..]);
        if d.activo() {
            for _ in 0..quitar {
                d.quitar();
            }
            for &i in &quiero[comun..] {
                let r = &lista.recortes[i as usize];
                d.transformar(afin(&mul(&r.ctm, &self.disp)));
                d.regla(regla(r.par_impar));
                d.recorte(&camino(&r.forma));
            }
        }
        Ok(true)
    }

    fn orden<D: Destino>(&mut self, lista: &Lista, i: usize, d: &mut D) -> R<usize> {
        let o = &lista.ordenes[i];
        let sig = i + 1;
        if let Some(c) = o.caja() {
            if !self.toca(c) {
                if let Orden::Abrir { fin, .. } = o {
                    return Ok(fin + 1);
                }
                return Ok(sig);
            }
        }
        match o {
            Orden::Rellenar { forma, ctm, par_impar, pintura, c, glifo, .. } => {
                let col = Self::solido(pintura)?;
                Self::comun(c)?;
                let t = mul(ctm, &self.disp);
                if !en_rango(forma, &t, 0.0) || (*glifo && (t[4].abs() > LIMITE || t[5].abs() > LIMITE)) {
                    return Ok(sig);
                }
                if !self.recortar(lista, c.recorte, d)? {
                    return Ok(sig);
                }
                if d.activo() {
                    d.transformar(afin(&t));
                    d.regla(regla(*par_impar));
                    d.pintura(color(col));
                    d.rellenar(&camino(forma));
                }
                self.pintadas += 1;
            }
            Orden::Trazar { forma, ctm, trazo, pintura, c, .. } => {
                let mut col = Self::solido(pintura)?;
                Self::comun(c)?;
                let t = mul(ctm, &self.disp);
                let k = escala_de(&t);
                let medio = trazo.ancho as f64 * k;
                if !en_rango(forma, &t, medio) || medio > 1.0e5 || !(k > 0.0) {
                    return Ok(sig);
                }
                if !self.recortar(lista, c.recorte, d)? {
                    return Ok(sig);
                }
                let px = trazo.ancho as f64 * k;
                let dash = guiones(trazo, forma, k);
                if px < UMBRAL_FINA {
                    // Más fina que un píxel y medio: de un píxel, con la tinta que le toca (como el pintor).
                    if trazo.ancho > 0.0 {
                        col[3] *= (px as f32 * 1.5).clamp(0.5, 1.0);
                    }
                    if dash.is_none() && rectilinea(forma, &t) {
                        if let Some(rs) = rects_de_linea(forma, &t) {
                            if d.activo() {
                                d.transformar(Affine::IDENTITY);
                                d.pintura(color(col));
                                for r in &rs {
                                    d.rellenar_rect(&Rect::new(r[0], r[1], r[2], r[3]));
                                }
                            }
                            self.pintadas += 1;
                            return Ok(sig);
                        }
                    }
                    if d.activo() {
                        let mut s = Stroke::new(1.0 / k).with_caps(Cap::Butt).with_join(Join::Bevel);
                        if let Some((a, f)) = dash {
                            s = s.with_dashes(f, a);
                        }
                        d.transformar(afin(&t));
                        d.pintura(color(col));
                        d.trazar(&camino(forma), &s);
                    }
                } else if d.activo() {
                    let cap = match trazo.cap {
                        LineCap::Butt => Cap::Butt,
                        LineCap::Round => Cap::Round,
                        LineCap::Square => Cap::Square,
                    };
                    let join = match trazo.join {
                        LineJoin::Round => Join::Round,
                        LineJoin::Bevel => Join::Bevel,
                        _ => Join::Miter,
                    };
                    let mut s = Stroke::new(trazo.ancho as f64).with_caps(cap).with_join(join).with_miter_limit(trazo.inglete as f64);
                    if let Some((a, f)) = dash {
                        s = s.with_dashes(f, a);
                    }
                    d.transformar(afin(&t));
                    d.pintura(color(col));
                    d.trazar(&camino(forma), &s);
                }
                self.pintadas += 1;
            }
            Orden::Imagen { .. } => return Err(Fallo::NoSoportado("imagen")),
            Orden::Sombra { .. } => return Err(Fallo::NoSoportado("sombreado")),
            Orden::Abrir { modo: modo_grupo::DIRECTO, .. } => {}
            Orden::Abrir { modo: modo_grupo::NO_AISLADO, .. } => return Err(Fallo::NoSoportado("grupo no aislado")),
            Orden::Abrir { alfa, c, fin, .. } => {
                let fin = *fin;
                Self::comun(c)?;
                if !self.recortar(lista, c.recorte, d)? {
                    return Ok(fin + 1);
                }
                if d.activo() {
                    d.capa(alfa.clamp(0.0, 1.0));
                }
                self.pila.push(Vec::new());
                let r = self.tramo(lista, sig, fin, d);
                let dentro = self.pila.pop().map(|v| v.len()).unwrap_or(0);
                if d.activo() {
                    for _ in 0..dentro {
                        d.quitar();
                    }
                    d.quitar();
                }
                r?;
                self.pintadas += 1;
                return Ok(fin + 1);
            }
            Orden::Cerrar => {}
        }
        Ok(sig)
    }
}

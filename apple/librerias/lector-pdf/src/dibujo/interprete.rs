//! **El intérprete gráfico** (ISO 32000-1, 8.2–8.11 y 9.4): del flujo de contenido de una página a su
//! [Lista](super::lista::Lista) de dibujo.
//!
//! Estado gráfico completo (`q`/`Q`, `cm`, `w J j M d ri i gs` con ExtGState: `LW LC LJ ML D CA ca BM SMask Font`),
//! trayectos (`m l c v y h re`) y su pintura (`S s f F f* B B* b b* n`) con recortes (`W W*`), color en todos los
//! espacios (`CS cs SC SCN sc scn G g RG rg K k`) con patrones de mosaico y de sombreado, `sh`, XObjects de imagen y de
//! formulario (con grupos de transparencia), imágenes en línea (`BI ID EI`), texto (`BT ET Tc Tw Tz TL Tf Tr Ts Td
//! TD Tm T* Tj TJ ' "`, los ocho modos de `Tr` incluido el recorte), fuentes Type 3 (sus glifos como formularios,
//! `d0`/`d1`), contenido opcional (`BDC /OC`, `/OC` de los XObjects) y las apariencias de las anotaciones.

use super::color::Espacio;
use super::fuentes::FuenteDib;
use super::imagen::ImagenPdf;
use super::lista::modo_grupo;
use super::lista::*;
use super::sombreado::Sombreado;
use super::Cache;
use crate::documento::Documento;
use crate::lexico::{Lexico, Tok};
use crate::objeto::{Datos, Dicc, Flujo, Obj, Ref};
use crate::paginas::Pagina;
use std::collections::HashSet;
use std::sync::Arc;
use tiny_skia::{BlendMode, LineCap, LineJoin, Path, PathBuilder};

const MAX_OPERACIONES: usize = 40_000_000;
const MAX_ORDENES: usize = 6_000_000;
const MAX_PROF: usize = 14;
const INFINITA: [f64; 4] = [-1e9, -1e9, 1e9, 1e9];

#[derive(Clone)]
struct Estado {
    ctm: M,
    recorte: Option<u32>,
    caja_recorte: [f64; 4],
    relleno: ColorActual,
    trazo: ColorActual,
    ancho: f64,
    cap: LineCap,
    join: LineJoin,
    inglete: f64,
    guiones: Option<(Vec<f32>, f32)>,
    alfa_t: f32,
    alfa_r: f32,
    mezcla: BlendMode,
    mascara: Option<Arc<MascaraSuave>>,
    tc: f64,
    tw: f64,
    th: f64,
    tl: f64,
    fuente: Option<Arc<FuenteDib>>,
    tfs: f64,
    tr: i64,
    ts: f64,
    /// Dentro de un glifo Type 3 con `d1` o de un patrón sin color: los operadores de color no cuentan.
    sin_color: bool,
    /// Dentro de un grupo de borrado (`/K true`, 11.4.6.2): cada cosa reemplaza a las anteriores donde cae.
    borrado: bool,
}

fn color_inicial(e: Espacio) -> ColorActual {
    let valores = e.inicial();
    ColorActual { espacio: Arc::new(e), valores, patron: None }
}

impl Estado {
    fn nuevo(ctm: M, caja: [f64; 4]) -> Estado {
        Estado {
            ctm,
            recorte: None,
            caja_recorte: caja,
            relleno: color_inicial(Espacio::Gris),
            trazo: color_inicial(Espacio::Gris),
            ancho: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            inglete: 10.0,
            guiones: None,
            alfa_t: 1.0,
            alfa_r: 1.0,
            mezcla: BlendMode::SourceOver,
            mascara: None,
            tc: 0.0,
            tw: 0.0,
            th: 1.0,
            tl: 0.0,
            fuente: None,
            tfs: 0.0,
            tr: 0,
            ts: 0.0,
            sin_color: false,
            borrado: false,
        }
    }
}

/// Qué capas (OCG) se ven, según la configuración por defecto del documento (8.11.4.3).
pub struct Capas {
    apagadas: HashSet<u32>,
    base_apagada: bool,
    encendidas: HashSet<u32>,
}

impl Capas {
    pub fn leer(doc: &Documento) -> Capas {
        let mut c = Capas { apagadas: HashSet::new(), base_apagada: false, encendidas: HashSet::new() };
        let Some(cat) = doc.catalogo() else { return c };
        let Some(ocp) = cat.como_dicc().and_then(|d| doc.get(d, b"OCProperties")).and_then(|o| o.como_dicc().cloned()) else { return c };
        let Some(d) = doc.get(&ocp, b"D").and_then(|o| o.como_dicc().cloned()) else { return c };
        c.base_apagada = d.nombre(b"BaseState") == Some(b"OFF");
        let refs = |k: &[u8]| -> HashSet<u32> { d.get(k).map(|o| doc.resolver(o)).and_then(|o| o.como_lista().map(|l| l.iter().filter_map(|x| x.como_ref().map(|r| r.num)).collect())).unwrap_or_default() };
        c.apagadas = refs(b"OFF");
        c.encendidas = refs(b"ON");
        c
    }

    fn ocg(&self, n: u32) -> bool {
        if self.base_apagada {
            self.encendidas.contains(&n)
        } else {
            !self.apagadas.contains(&n)
        }
    }

    /// Si se ve lo marcado con este OCG u OCMD.
    pub fn visible(&self, doc: &Documento, o: &Obj) -> bool {
        if self.apagadas.is_empty() && !self.base_apagada {
            return true;
        }
        let r = o.como_ref();
        let v = doc.resolver(o);
        let Some(d) = v.como_dicc() else { return true };
        if d.nombre(b"Type") == Some(b"OCMD") {
            let ocgs: Vec<u32> = match d.get(b"OCGs") {
                Some(Obj::Ref(r)) => {
                    let refe = Obj::Ref(*r);
                    let x = doc.resolver(&refe);
                    match x.como_lista() {
                        Some(l) => l.iter().filter_map(|y| y.como_ref().map(|r| r.num)).collect(),
                        None => vec![r.num],
                    }
                }
                Some(Obj::Lista(l)) => l.iter().filter_map(|y| y.como_ref().map(|r| r.num)).collect(),
                _ => return true,
            };
            if ocgs.is_empty() {
                return true;
            }
            let vis: Vec<bool> = ocgs.iter().map(|&n| self.ocg(n)).collect();
            return match d.nombre(b"P").unwrap_or(b"AnyOn") {
                b"AllOn" => vis.iter().all(|&x| x),
                b"AnyOff" => vis.iter().any(|&x| !x),
                b"AllOff" => vis.iter().all(|&x| !x),
                _ => vis.iter().any(|&x| x),
            };
        }
        match r {
            Some(r) => self.ocg(r.num),
            None => true,
        }
    }
}

pub struct Interprete<'a> {
    doc: &'a Documento,
    cache: &'a Cache,
    pub lista: Lista,
    en_curso: HashSet<u32>,
    prof: usize,
    capas: &'a Capas,
    /// Topes duros de la página (ver [Cache::poner_topes_de_pagina]): al pasarlos se para con lo que haya y se avisa
    /// (`aviso::LIMITE`) en vez de colgar el teléfono o quedarse sin memoria.
    inicio: std::time::Instant,
    excedido: std::cell::Cell<bool>,
    /// El último estilo de trazo usado (se comparte mientras no cambie).
    ultimo_trazo: Option<Arc<Trazo>>,
}

fn nums(ops: &[Obj], k: usize) -> Option<[f64; 6]> {
    if ops.len() < k {
        return None;
    }
    let mut v = [0.0; 6];
    for (i, o) in ops[ops.len() - k..].iter().enumerate() {
        v[i] = o.como_num()?;
    }
    Some(v)
}

fn num(ops: &[Obj], i: usize) -> f64 {
    ops.get(i).and_then(|o| o.como_num()).unwrap_or(0.0)
}

/// De la página (puntos PDF) a la vista: origen arriba a la izquierda de la CropBox, ya girada.
pub fn matriz_de_pagina(p: &Pagina) -> M {
    let [x0, y0, x1, y1] = p.crop;
    match p.rotacion {
        90 => [0.0, 1.0, 1.0, 0.0, -y0, -x0],
        180 => [-1.0, 0.0, 0.0, 1.0, x1, -y0],
        270 => [0.0, -1.0, -1.0, 0.0, y1, x1],
        _ => [1.0, 0.0, 0.0, -1.0, -x0, y1],
    }
}

fn mezcla(n: &[u8]) -> BlendMode {
    match n {
        b"Multiply" => BlendMode::Multiply,
        b"Screen" => BlendMode::Screen,
        b"Overlay" => BlendMode::Overlay,
        b"Darken" => BlendMode::Darken,
        b"Lighten" => BlendMode::Lighten,
        b"ColorDodge" => BlendMode::ColorDodge,
        b"ColorBurn" => BlendMode::ColorBurn,
        b"HardLight" => BlendMode::HardLight,
        b"SoftLight" => BlendMode::SoftLight,
        b"Difference" => BlendMode::Difference,
        b"Exclusion" => BlendMode::Exclusion,
        b"Hue" => BlendMode::Hue,
        b"Saturation" => BlendMode::Saturation,
        b"Color" => BlendMode::Color,
        b"Luminosity" => BlendMode::Luminosity,
        _ => BlendMode::SourceOver,
    }
}

fn rect(pb: &mut PathBuilder, x: f64, y: f64, w: f64, h: f64) {
    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
    pb.move_to(x, y);
    pb.line_to(x + w, y);
    pb.line_to(x + w, y + h);
    pb.line_to(x, y + h);
    pb.close();
}

/// La caja de un trayecto en la vista.
fn caja_trayecto(p: &Path, ctm: &M) -> [f64; 4] {
    let b = p.bounds();
    caja_de([b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64], ctm)
}

impl<'a> Interprete<'a> {
    pub fn nuevo(doc: &'a Documento, cache: &'a Cache, capas: &'a Capas) -> Self {
        Interprete { doc, cache, lista: Lista::default(), en_curso: HashSet::new(), prof: 0, capas, inicio: std::time::Instant::now(), excedido: std::cell::Cell::new(false), ultimo_trazo: None }
    }

    fn parar(&self) -> bool {
        if self.excedido.get() {
            return true;
        }
        // El tiempo y la memoria, cada tanto (mirar el reloj en cada operador costaría).
        if self.lista.operaciones & 1023 == 0 {
            let (ms, bytes) = self.cache.topes_de_pagina();
            if self.inicio.elapsed().as_millis() as u64 > ms || self.lista.memoria > bytes {
                self.excedido.set(true);
                return true;
            }
        }
        self.lista.operaciones > MAX_OPERACIONES || self.lista.ordenes.len() > MAX_ORDENES || self.doc.cancelado()
    }

    /// La página entera: su contenido y las apariencias de sus anotaciones.
    pub fn pagina(&mut self, p: &Pagina, anotaciones: bool) -> crate::error::Resultado<()> {
        let contenido = crate::texto::interprete::contenido_de(self.doc, p)?;
        let base = matriz_de_pagina(p);
        let (w, h) = p.tamano();
        let caja = [0.0, 0.0, w, h];
        let recursos = p.recursos.as_deref().and_then(|r| self.doc.resolver(r).como_dicc().cloned());
        let mut st = Estado::nuevo(base, caja);
        self.ejecutar(&contenido, recursos.as_ref(), &mut st, base);
        if anotaciones {
            self.anotaciones(p, base, caja);
        }
        if self.lista.operaciones > MAX_OPERACIONES || self.lista.ordenes.len() > MAX_ORDENES || self.excedido.get() {
            self.lista.avisos |= aviso::LIMITE;
        }
        // **Sin holgura** (dic-2026): los vectores crecen al doble, así que hasta la mitad de lo reservado quedaba vacío
        // mientras la lista estaba en la caché (14 MB en un plano de 190 000 órdenes).
        self.lista.ordenes.shrink_to_fit();
        self.lista.recortes.shrink_to_fit();
        self.lista.glifos.shrink_to_fit();
        Ok(())
    }

    fn anotaciones(&mut self, p: &Pagina, base: M, caja: [f64; 4]) {
        let doc = self.doc;
        let Some(annots) = doc.get(p.diccionario(), b"Annots") else { return };
        let l: Vec<Obj> = annots.como_lista().map(|l| l.to_vec()).unwrap_or_default();
        let acroform = doc.catalogo().and_then(|c| c.como_dicc().and_then(|c| doc.get(c, b"AcroForm")).and_then(|a| a.como_dicc().cloned()));
        let necesita = acroform.as_ref().and_then(|a| doc.get(a, b"NeedAppearances")).and_then(|o| o.como_bool()).unwrap_or(false);
        for a in l.iter().take(5000) {
            let v = doc.resolver(a);
            let Some(d) = v.como_dicc() else { continue };
            let flags = doc.get(d, b"F").and_then(|o| o.como_entero()).unwrap_or(0);
            // Invisible (1) con tipo desconocido, Hidden (2), NoView (32).
            if flags & 2 != 0 || flags & 32 != 0 {
                continue;
            }
            if d.nombre(b"Subtype") == Some(b"Popup") {
                continue;
            }
            if let Some(oc) = d.get(b"OC") {
                if !self.capas.visible(doc, oc) {
                    continue;
                }
            }
            let Some(r) = d.get(b"Rect").map(|o| doc.resolver(o)).and_then(|o| crate::objeto::rectangulo(&o)) else { continue };
            let ap = doc.get(d, b"AP").and_then(|o| o.como_dicc().cloned());
            // Sin apariencia (o un campo de texto con /NeedAppearances): la que pondría un visor (ver `apariencias`).
            let es_widget = d.nombre(b"Subtype") == Some(b"Widget");
            let rehacer = es_widget && necesita && !matches!(d.nombre(b"FT"), Some(b"Btn"));
            if ap.is_none() || rehacer {
                if let Some((contenido, rec)) = super::apariencias::generar(doc, d, acroform.as_ref()) {
                    let mut st = Estado::nuevo(base, caja);
                    self.ejecutar(&contenido, Some(&rec), &mut st, base);
                    continue;
                }
                if ap.is_none() {
                    continue;
                }
            }
            let Some(ap) = ap else { continue };
            let Some(n) = ap.get(b"N").cloned() else { continue };
            let nv = doc.resolver(&n);
            let flujo: Option<(Flujo, Option<Ref>)> = match &*nv {
                Obj::Flujo(f) => Some((f.clone(), n.como_ref())),
                Obj::Dicc(estados) => {
                    let ast = d.nombre(b"AS").map(|x| x.to_vec());
                    ast.and_then(|s| estados.get(&s).cloned()).and_then(|o| {
                        let r = o.como_ref();
                        doc.resolver(&o).como_flujo().cloned().map(|f| (f, r))
                    })
                }
                _ => None,
            };
            let Some((f, rf)) = flujo else { continue };
            // 12.5.5: la caja del formulario por su matriz, llevada al /Rect.
            let fm = self.matriz_de(&f.dicc).unwrap_or(ID);
            let bb = doc.get(&f.dicc, b"BBox").map(|o| o.clone()).and_then(|o| crate::objeto::rectangulo(&o)).unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let t = caja_de(bb, &fm);
            let (tw, th) = (t[2] - t[0], t[3] - t[1]);
            if tw.abs() < 1e-9 || th.abs() < 1e-9 {
                continue;
            }
            let a_m: M = [(r[2] - r[0]) / tw, 0.0, 0.0, (r[3] - r[1]) / th, r[0] - t[0] * (r[2] - r[0]) / tw, r[1] - t[1] * (r[3] - r[1]) / th];
            let ctm = mul(&a_m, &base);
            let mut st = Estado::nuevo(ctm, caja);
            self.formulario(&f, rf, None, &mut st, true);
        }
    }

    fn matriz_de(&self, d: &Dicc) -> Option<M> {
        let l = self.doc.get(d, b"Matrix")?;
        let v: Vec<f64> = l.como_lista()?.iter().filter_map(|x| self.doc.resolver(x).como_num()).collect();
        (v.len() >= 6).then(|| [v[0], v[1], v[2], v[3], v[4], v[5]])
    }

    /// Interpreta `datos` en una lista aparte (para máscaras suaves y patrones).
    fn sublista(&mut self, datos: &[u8], recursos: Option<&Dicc>, mut st: Estado, base: M) -> Lista {
        let ops_antes = self.lista.operaciones;
        let vieja = std::mem::take(&mut self.lista);
        self.lista.operaciones = ops_antes;
        self.ejecutar(datos, recursos, &mut st, base);
        let mut nueva = std::mem::replace(&mut self.lista, vieja);
        self.lista.operaciones = nueva.operaciones;
        self.lista.avisos |= nueva.avisos;
        nueva.operaciones = 0;
        nueva
    }

    fn empujar(&mut self, o: Orden) {
        self.lista.memoria += 96;
        self.lista.ordenes.push(o);
    }

    fn comun(&self, st: &Estado) -> Comun {
        // En un grupo de borrado, lo normal reemplaza (dentro de la cobertura) en vez de ponerse encima.
        let mezcla = if st.borrado && st.mezcla == BlendMode::SourceOver { BlendMode::Source } else { st.mezcla };
        Comun { recorte: st.recorte, mezcla, mascara: st.mascara.clone() }
    }

    fn pintura(&self, c: &ColorActual, alfa: f32) -> Option<Pintura> {
        match &c.patron {
            Some(PatronUsado::Mosaico(m)) => {
                let col = if m.sin_color {
                    match &*c.espacio {
                        Espacio::Patron(Some(b)) => b.a_rgb(&c.valores),
                        _ => Some([0.0; 3]),
                    }
                } else {
                    None
                };
                Some(Pintura::Mosaico(m.clone(), col, alfa))
            }
            Some(PatronUsado::Sombreado(s, mm)) => Some(Pintura::Sombreado(s.clone(), Box::new(*mm), alfa)),
            None => {
                if matches!(&*c.espacio, Espacio::Patron(_)) {
                    return None;
                }
                let rgb = c.espacio.a_rgb(&c.valores)?;
                Some(Pintura::Solido([rgb[0], rgb[1], rgb[2], alfa]))
            }
        }
    }

    fn rellenar(&mut self, forma: Arc<Path>, ctm: M, par: bool, st: &Estado, glifo: bool) {
        let caja = cortar(caja_trayecto(&forma, &ctm), st.caja_recorte);
        if vacia(&caja) && !(caja[2] >= caja[0] && caja[3] >= caja[1]) {
            return;
        }
        let Some(pintura) = self.pintura(&st.relleno, st.alfa_r) else { return };
        let c = self.comun(st);
        if !glifo {
            self.lista.memoria += forma.len() * 9;
        }
        self.empujar(Orden::Rellenar { forma, ctm, par_impar: par, pintura, c, caja, glifo });
    }

    fn trazar(&mut self, forma: Arc<Path>, ctm: M, st: &Estado, ancho: f64) {
        let mut caja = caja_trayecto(&forma, &ctm);
        let medio = (ancho * escala_de(&ctm)).max(1.0) * if st.join == LineJoin::Miter { st.inglete.min(10.0) } else { 1.0 } * 0.5 + 1.0;
        caja = [caja[0] - medio, caja[1] - medio, caja[2] + medio, caja[3] + medio];
        let caja = cortar(caja, st.caja_recorte);
        if vacia(&caja) {
            return;
        }
        let Some(pintura) = self.pintura(&st.trazo, st.alfa_t) else { return };
        let nuevo = Trazo { ancho: ancho as f32, cap: st.cap, join: st.join, inglete: st.inglete.max(1.0) as f32, guiones: st.guiones.clone() };
        // **El mismo trazo, compartido** (dic-2026): en un plano casi todos los trazos tienen el mismo grosor y estilo,
        // y cada uno guardaba el suyo (80 bytes más una asignación por línea).
        let trazo = match &self.ultimo_trazo {
            Some(t) if **t == nuevo => t.clone(),
            _ => {
                let t = Arc::new(nuevo);
                self.ultimo_trazo = Some(t.clone());
                t
            }
        };
        let c = self.comun(st);
        self.lista.memoria += forma.len() * 9;
        self.empujar(Orden::Trazar { forma, ctm, trazo, pintura, c, caja });
    }

    fn recortar(&mut self, forma: Arc<Path>, ctm: M, par: bool, st: &mut Estado) {
        let caja = cortar(caja_trayecto(&forma, &ctm), st.caja_recorte);
        let id = self.lista.recortes.len() as u32;
        self.lista.memoria += forma.len() * 9 + 64;
        self.lista.recortes.push(Recorte { padre: st.recorte, forma, ctm, par_impar: par, caja });
        st.recorte = Some(id);
        st.caja_recorte = if vacia(&caja) { [0.0, 0.0, 0.0, 0.0] } else { caja };
    }

    fn recurso(&self, recursos: Option<&Dicc>, tipo: &[u8], nombre: &[u8]) -> Option<Obj> {
        let r = recursos?;
        let d = self.doc.get(r, tipo)?;
        d.como_dicc()?.get(nombre).cloned()
    }

    fn fuente(&self, recursos: Option<&Dicc>, nombre: &[u8]) -> Option<Arc<FuenteDib>> {
        let o = self.recurso(recursos, b"Font", nombre)?;
        self.fuente_de(&o)
    }

    fn fuente_de(&self, o: &Obj) -> Option<Arc<FuenteDib>> {
        let doc = self.doc;
        let num = o.como_ref().map(|r| r.num);
        if let Some(n) = num {
            if let Some(f) = self.cache.fuentes.lock().unwrap().get(&n) {
                return Some(f.clone());
            }
        }
        let v = doc.resolver(o);
        let d = v.como_dicc()?;
        let metricas = match num.and_then(|n| doc.fuentes.lock().unwrap().get(&n).cloned()) {
            Some(m) => m,
            None => Arc::new(crate::texto::fuentes::Fuente::leer(doc, d)),
        };
        let f = Arc::new(FuenteDib::cargar(doc, d, metricas));
        if f.falta {
            // (se avisa al pintar)
        }
        if let Some(n) = num {
            let mut c = self.cache.fuentes.lock().unwrap();
            if c.len() > 1024 {
                c.clear();
            }
            c.insert(n, f.clone());
        }
        Some(f)
    }

    fn espacio(&self, o: &Obj, recursos: Option<&Dicc>) -> Option<Espacio> {
        Espacio::leer(self.doc, o, recursos)
    }

    fn poner_color(&mut self, c: &mut ColorActual, ops: &[Obj], recursos: Option<&Dicc>, base: &M) {
        let valores: Vec<f32> = ops.iter().filter_map(|o| o.como_num()).map(|v| v as f32).collect();
        if let Espacio::Patron(_) = &*c.espacio {
            if let Some(n) = ops.last().and_then(|o| o.como_nombre()) {
                c.patron = self.patron(n, recursos, base);
            }
            c.valores = valores;
            return;
        }
        c.patron = None;
        let n = c.espacio.componentes();
        if valores.len() >= n {
            c.valores = valores[valores.len() - n..].to_vec();
        } else if !valores.is_empty() {
            c.valores = valores;
        }
    }

    fn patron(&mut self, nombre: &[u8], recursos: Option<&Dicc>, base: &M) -> Option<PatronUsado> {
        let doc = self.doc;
        let o = self.recurso(recursos, b"Pattern", nombre)?;
        let clave = o.como_ref().map(|r| (r.num, base.map(|x| x.to_bits())));
        if let Some(k) = &clave {
            if let Some(p) = self.cache_patrones_get(k) {
                return Some(p);
            }
        }
        let v = doc.resolver(&o);
        let d = v.como_dicc()?.clone();
        let matriz = mul(&self.matriz_de(&d).unwrap_or(ID), base);
        let tipo = doc.get(&d, b"PatternType").and_then(|x| x.como_entero()).unwrap_or(1);
        let r = if tipo == 2 {
            let sh = Sombreado::leer(doc, d.get(b"Shading")?, recursos)?;
            Some(PatronUsado::Sombreado(Arc::new(sh), matriz))
        } else {
            let f = v.como_flujo()?;
            if self.prof > MAX_PROF {
                return None;
            }
            let datos = doc.datos_flujo(f).ok()?.datos;
            let caja = doc.get(&d, b"BBox").map(|x| x.clone()).and_then(|x| crate::objeto::rectangulo(&x))?;
            let xs = doc.get(&d, b"XStep").and_then(|x| x.como_num()).unwrap_or(caja[2] - caja[0]);
            let ys = doc.get(&d, b"YStep").and_then(|x| x.como_num()).unwrap_or(caja[3] - caja[1]);
            let sin_color = doc.get(&d, b"PaintType").and_then(|x| x.como_entero()) == Some(2);
            let rec = doc.get(&d, b"Resources").and_then(|x| x.como_dicc().cloned());
            let mut st = Estado::nuevo(ID, caja);
            st.sin_color = sin_color;
            if sin_color {
                st.relleno = ColorActual { espacio: Arc::new(Espacio::Gris), valores: vec![0.0], patron: None };
                st.trazo = st.relleno.clone();
            }
            self.prof += 1;
            let mut st2 = st.clone();
            let mut pb = PathBuilder::new();
            rect(&mut pb, caja[0], caja[1], caja[2] - caja[0], caja[3] - caja[1]);
            if let Some(p) = pb.finish() {
                let vieja = std::mem::take(&mut self.lista);
                self.recortar(Arc::new(p), ID, false, &mut st2);
                let recortes = std::mem::take(&mut self.lista.recortes);
                self.lista = vieja;
                // El recorte de la caja va dentro de la sublista.
                let mut l = self.sublista_con(&datos, rec.as_ref().or(recursos), st2, ID, recortes);
                l.memoria += 64;
                self.prof -= 1;
                Some(PatronUsado::Mosaico(Arc::new(Mosaico { lista: Arc::new(l), caja, paso: [xs, ys], matriz, sin_color })))
            } else {
                self.prof -= 1;
                None
            }
        };
        if let (Some(k), Some(p)) = (clave, &r) {
            self.cache.patrones.lock().unwrap().insert(k, p.clone());
        }
        r
    }

    fn cache_patrones_get(&self, k: &(u32, [u64; 6])) -> Option<PatronUsado> {
        self.cache.patrones.lock().unwrap().get(k).cloned()
    }

    fn sublista_con(&mut self, datos: &[u8], recursos: Option<&Dicc>, st: Estado, base: M, recortes: Vec<Recorte>) -> Lista {
        let ops_antes = self.lista.operaciones;
        let vieja = std::mem::take(&mut self.lista);
        self.lista.operaciones = ops_antes;
        self.lista.recortes = recortes;
        let mut st = st;
        self.ejecutar(datos, recursos, &mut st, base);
        let mut nueva = std::mem::replace(&mut self.lista, vieja);
        self.lista.operaciones = nueva.operaciones;
        self.lista.avisos |= nueva.avisos;
        nueva.operaciones = 0;
        nueva
    }

    fn gs(&mut self, nombre: &[u8], recursos: Option<&Dicc>, st: &mut Estado) {
        let doc = self.doc;
        let Some(o) = self.recurso(recursos, b"ExtGState", nombre) else { return };
        let v = doc.resolver(&o);
        let Some(d) = v.como_dicc() else { return };
        let d = d.clone();
        for (k, val) in d.0.iter() {
            let val = doc.resolver(val);
            match &k[..] {
                b"LW" => st.ancho = val.como_num().unwrap_or(st.ancho).max(0.0),
                b"LC" => st.cap = cap(val.como_entero().unwrap_or(0)),
                b"LJ" => st.join = join(val.como_entero().unwrap_or(0)),
                b"ML" => st.inglete = val.como_num().unwrap_or(10.0),
                b"D" => {
                    if let Some(l) = val.como_lista() {
                        let arr = l.first().map(|x| doc.resolver(x)).and_then(|x| x.como_lista().map(|a| a.iter().filter_map(|y| y.como_num()).map(|y| y as f32).collect::<Vec<_>>()));
                        let fase = l.get(1).and_then(|x| x.como_num()).unwrap_or(0.0) as f32;
                        st.guiones = arr.filter(|a| !a.is_empty()).map(|a| (a, fase));
                    }
                }
                b"CA" => st.alfa_t = val.como_num().unwrap_or(1.0).clamp(0.0, 1.0) as f32,
                b"ca" => st.alfa_r = val.como_num().unwrap_or(1.0).clamp(0.0, 1.0) as f32,
                b"BM" => {
                    st.mezcla = match &*val {
                        Obj::Nombre(n) => mezcla(n),
                        Obj::Lista(l) => l.first().and_then(|x| x.como_nombre()).map(mezcla).unwrap_or(BlendMode::SourceOver),
                        _ => BlendMode::SourceOver,
                    };
                    if st.mezcla == BlendMode::SourceOver {
                        // Normal/Compatible.
                    }
                }
                b"Font" => {
                    if let Some(l) = val.como_lista() {
                        if let Some(f) = l.first().and_then(|x| self.fuente_de(x)) {
                            st.fuente = Some(f);
                        }
                        st.tfs = l.get(1).and_then(|x| x.como_num()).unwrap_or(st.tfs);
                    }
                }
                b"SMask" => {
                    st.mascara = match &*val {
                        Obj::Dicc(m) => self.mascara_suave(m, st),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
    }

    fn mascara_suave(&mut self, m: &Dicc, st: &Estado) -> Option<Arc<MascaraSuave>> {
        let doc = self.doc;
        if self.prof > MAX_PROF {
            return None;
        }
        let g = m.get(b"G")?.clone();
        let gv = doc.resolver(&g);
        let f = gv.como_flujo()?.clone();
        if let Some(r) = g.como_ref() {
            if self.en_curso.contains(&r.num) {
                return None;
            }
        }
        let luminosidad = m.nombre(b"S") != Some(b"Alpha");
        let datos = doc.datos_flujo(&f).ok()?.datos;
        let ctm = mul(&self.matriz_de(&f.dicc).unwrap_or(ID), &st.ctm);
        let rec = doc.get(&f.dicc, b"Resources").and_then(|x| x.como_dicc().cloned());
        // El fondo (/BC), en el espacio del grupo.
        let espacio_g = doc.get(&f.dicc, b"Group").and_then(|g| g.como_dicc().and_then(|gd| gd.get(b"CS").cloned())).and_then(|cs| self.espacio(&cs, rec.as_ref()));
        let fondo = m
            .get(b"BC")
            .map(|o| doc.resolver(o))
            .and_then(|o| o.como_lista().map(|l| l.iter().filter_map(|x| x.como_num()).map(|x| x as f32).collect::<Vec<_>>()))
            .and_then(|v| espacio_g.as_ref().unwrap_or(&Espacio::Gris).a_rgb(&v))
            .unwrap_or([0.0; 3]);
        let transferencia = m.get(b"TR").filter(|t| doc.resolver(t).como_nombre().is_none()).and_then(|t| super::funcion::Funcion::leer(doc, t)).map(Arc::new);
        let mut s2 = Estado::nuevo(ctm, INFINITA);
        // La caja del grupo recorta.
        if let Some(bb) = doc.get(&f.dicc, b"BBox").map(|o| o.clone()).and_then(|o| crate::objeto::rectangulo(&o)) {
            let mut pb = PathBuilder::new();
            rect(&mut pb, bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]);
            if let Some(p) = pb.finish() {
                let vieja = std::mem::take(&mut self.lista);
                self.recortar(Arc::new(p), ctm, false, &mut s2);
                let recortes = std::mem::take(&mut self.lista.recortes);
                self.lista = vieja;
                if let Some(r) = g.como_ref() {
                    self.en_curso.insert(r.num);
                }
                self.prof += 1;
                let l = self.sublista_con(&datos, rec.as_ref(), s2, ctm, recortes);
                self.prof -= 1;
                if let Some(r) = g.como_ref() {
                    self.en_curso.remove(&r.num);
                }
                return Some(Arc::new(MascaraSuave { lista: Arc::new(l), luminosidad, fondo, transferencia }));
            }
        }
        self.prof += 1;
        let l = self.sublista(&datos, rec.as_ref(), s2, ctm);
        self.prof -= 1;
        Some(Arc::new(MascaraSuave { lista: Arc::new(l), luminosidad, fondo, transferencia }))
    }

    /// Un XObject de formulario (o la apariencia de una anotación).
    fn formulario(&mut self, f: &Flujo, r: Option<Ref>, recursos_padre: Option<&Dicc>, st: &mut Estado, anotacion: bool) {
        let doc = self.doc;
        if self.prof > MAX_PROF {
            return;
        }
        if let Some(r) = r {
            if self.en_curso.contains(&r.num) {
                return;
            }
        }
        let Ok(d) = doc.datos_flujo(f) else { return };
        let datos = d.datos;
        let mut s2 = st.clone();
        if let Some(m) = self.matriz_de(&f.dicc) {
            if !anotacion {
                s2.ctm = mul(&m, &st.ctm);
            } else {
                s2.ctm = mul(&m, &st.ctm);
            }
        }
        let rec_propios = doc.get(&f.dicc, b"Resources").and_then(|x| x.como_dicc().cloned());
        let rec = rec_propios.as_ref().or(recursos_padre);
        // ¿Grupo de transparencia que hace falta componer aparte?
        let grupo = doc.get(&f.dicc, b"Group").and_then(|g| g.como_dicc().cloned()).filter(|g| g.nombre(b"S") == Some(b"Transparency"));
        let aislado = grupo.as_ref().and_then(|g| doc.get(g, b"I")).and_then(|o| o.como_bool()).unwrap_or(false);
        let borrado = grupo.as_ref().and_then(|g| doc.get(g, b"K")).and_then(|o| o.como_bool()).unwrap_or(false);
        let con_efecto = st.alfa_r < 1.0 || st.mezcla != BlendMode::SourceOver || st.mascara.is_some();
        // Un grupo aislado o de borrado necesita su capa aunque no tenga efecto propio (si dentro algo mezcla); se
        // decide al acabar de interpretarlo.
        let aparte = grupo.is_some() && (con_efecto || aislado || borrado);
        if let Some(r) = r {
            self.en_curso.insert(r.num);
        }
        self.prof += 1;
        // La caja del formulario recorta.
        if let Some(bb) = doc.get(&f.dicc, b"BBox").map(|o| o.clone()).and_then(|o| crate::objeto::rectangulo(&o)) {
            let mut pb = PathBuilder::new();
            rect(&mut pb, bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]);
            if let Some(p) = pb.finish() {
                let ctm = s2.ctm;
                self.recortar(Arc::new(p), ctm, false, &mut s2);
            }
        }
        if aparte {
            let c = self.comun(st);
            let caja = s2.caja_recorte;
            let i = self.lista.ordenes.len();
            self.empujar(Orden::Abrir { alfa: st.alfa_r, c, caja, fin: 0, modo: modo_grupo::AISLADO });
            s2.alfa_r = 1.0;
            s2.alfa_t = 1.0;
            s2.mezcla = BlendMode::SourceOver;
            s2.mascara = None;
            s2.borrado = borrado;
            let base = s2.ctm;
            self.ejecutar(&datos, rec, &mut s2, base);
            let fin = self.lista.ordenes.len();
            self.empujar(Orden::Cerrar);
            // ¿Algo dentro mezcla con lo de debajo? (Si no, un grupo aislado sin efecto se pinta sin capa.)
            let mezcla_dentro = self.lista.ordenes[i + 1..fin].iter().any(|o| match o {
                Orden::Rellenar { c, .. } | Orden::Trazar { c, .. } | Orden::Imagen { c, .. } | Orden::Sombra { c, .. } | Orden::Abrir { c, .. } => c.mezcla != BlendMode::SourceOver && c.mezcla != BlendMode::Source,
                Orden::Cerrar => false,
            });
            let modo = if !con_efecto && !borrado && !(aislado && mezcla_dentro) {
                modo_grupo::DIRECTO
            } else if !aislado && !borrado && mezcla_dentro && st.mezcla == BlendMode::SourceOver {
                modo_grupo::NO_AISLADO
            } else {
                modo_grupo::AISLADO
            };
            if let Orden::Abrir { fin: f, modo: m, .. } = &mut self.lista.ordenes[i] {
                *f = fin;
                *m = modo;
            }
        } else {
            let base = s2.ctm;
            self.ejecutar(&datos, rec, &mut s2, base);
        }
        self.prof -= 1;
        if let Some(r) = r {
            self.en_curso.remove(&r.num);
        }
    }

    fn imagen(&mut self, f: Flujo, recursos: Option<&Dicc>, st: &Estado) {
        let doc = self.doc;
        let d = &f.dicc;
        let estencil = doc.get(d, b"ImageMask").or_else(|| doc.get(d, b"IM")).and_then(|o| o.como_bool()).unwrap_or(false);
        let interpolar = doc.get(d, b"Interpolate").or_else(|| doc.get(d, b"I")).and_then(|o| o.como_bool()).unwrap_or(false);
        let espacio = if estencil {
            None
        } else {
            d.get(b"ColorSpace").or_else(|| d.get(b"CS")).cloned().and_then(|o| self.espacio(&o, recursos)).map(Arc::new)
        };
        let caja = cortar(caja_de([0.0, 0.0, 1.0, 1.0], &st.ctm), st.caja_recorte);
        if vacia(&caja) {
            return;
        }
        let color = if estencil { self.pintura(&st.relleno, st.alfa_r) } else { None };
        if estencil && color.is_none() {
            return;
        }
        let img = Arc::new(ImagenPdf::nueva(f, espacio, estencil, interpolar));
        let c = self.comun(st);
        self.lista.memoria += 512;
        self.empujar(Orden::Imagen { img, ctm: st.ctm, alfa: st.alfa_r, color, c, caja });
    }

    fn xobject(&mut self, nombre: &[u8], recursos: Option<&Dicc>, st: &mut Estado) {
        let doc = self.doc;
        let Some(o) = self.recurso(recursos, b"XObject", nombre) else { return };
        let r = o.como_ref();
        let v = doc.resolver(&o);
        let Some(f) = v.como_flujo() else { return };
        if let Some(oc) = f.dicc.get(b"OC") {
            if !self.capas.visible(doc, oc) {
                return;
            }
        }
        match f.dicc.nombre(b"Subtype") {
            Some(b"Image") => {
                let f = f.clone();
                self.imagen(f, recursos, st);
            }
            Some(b"Form") | None => {
                let f = f.clone();
                self.formulario(&f, r, recursos, st, false);
            }
            _ => {}
        }
    }

    fn en_linea(&mut self, l: &mut Lexico, recursos: Option<&Dicc>, st: &Estado) {
        let mut d = Dicc::default();
        let mut clave: Option<Box<[u8]>> = None;
        loop {
            match l.token() {
                Some(Tok::Op(b"ID")) => break,
                Some(Tok::Obj(o)) => match clave.take() {
                    None => {
                        if let Obj::Nombre(n) = o {
                            clave = Some(n);
                        }
                    }
                    Some(k) => {
                        let k: &[u8] = match &k[..] {
                            b"BPC" => b"BitsPerComponent",
                            b"CS" => b"ColorSpace",
                            b"D" => b"Decode",
                            b"DP" => b"DecodeParms",
                            b"F" => b"Filter",
                            b"H" => b"Height",
                            b"IM" => b"ImageMask",
                            b"I" => b"Interpolate",
                            b"W" => b"Width",
                            otro => otro,
                        };
                        let v = match (k, o) {
                            (b"Filter", Obj::Nombre(n)) => Obj::Nombre(filtro_largo(&n).into()),
                            (b"Filter", Obj::Lista(v)) => Obj::Lista(v.into_iter().map(|x| match x {
                                Obj::Nombre(n) => Obj::Nombre(filtro_largo(&n).into()),
                                y => y,
                            }).collect()),
                            (_, o) => o,
                        };
                        d.poner(k, v);
                    }
                },
                Some(Tok::Op(_)) => {}
                None => return,
            }
        }
        // Un blanco tras ID.
        let b = l.b;
        let ini = (l.pos + 1).min(b.len());
        let doc = self.doc;
        let filtros = d.get(b"Filter").is_some();
        let w = d.get(b"Width").and_then(|o| o.como_entero()).unwrap_or(0).max(0) as usize;
        let h = d.get(b"Height").and_then(|o| o.como_entero()).unwrap_or(0).max(0) as usize;
        let im = d.get(b"ImageMask").and_then(|o| o.como_bool()).unwrap_or(false);
        let bpc = if im { 1 } else { d.get(b"BitsPerComponent").and_then(|o| o.como_entero()).unwrap_or(8).clamp(1, 16) as usize };
        let n = if im {
            1
        } else {
            d.get(b"ColorSpace").cloned().and_then(|cs| self.espacio(&cs, recursos)).map(|e| e.componentes()).unwrap_or(1)
        };
        let fin = if !filtros && w > 0 && h > 0 {
            let largo = (w * n * bpc).div_ceil(8).saturating_mul(h);
            (ini + largo).min(b.len())
        } else {
            buscar_ei(b, ini)
        };
        let datos: Arc<[u8]> = Arc::from(&b[ini..fin.max(ini)]);
        // Saltar hasta pasado EI.
        let mut p = fin;
        if let Some(k) = memchr::memmem::find(&b[p.min(b.len())..], b"EI") {
            if k < 16 {
                p += k + 2;
            }
        }
        l.pos = p.min(b.len());
        let _ = doc;
        let f = Flujo { dicc: d, datos: Datos::Propios(datos), de: None };
        self.imagen(f, recursos, st);
    }

    fn texto(&mut self, s: &[u8], st: &mut Estado, tm: &mut M, recursos: Option<&Dicc>, clip: &mut Option<PathBuilder>) {
        let Some(fuente) = st.fuente.clone() else { return };
        let mut glifos = Vec::new();
        fuente.metricas.glifos(s, |g| glifos.push(g));
        let vertical = fuente.metricas.vertical;
        let modo = st.tr;
        let rellena = matches!(modo, 0 | 2 | 4 | 6);
        let traza = matches!(modo, 1 | 2 | 5 | 6);
        let recorta = modo >= 4;
        let nombre_fuente: Arc<str> = Arc::from(fuente.metricas.nombre.as_str());
        for mut g in glifos {
            let desde = self.lista.ordenes.len();
            if self.parar() {
                return;
            }
            g.avance = fuente.avance(&g);
            let trm = mul(&[st.tfs * st.th, 0.0, 0.0, st.tfs, 0.0, st.ts], tm);
            let trm_ctm = mul(&trm, &st.ctm);
            let espacio = if g.bytes == 1 && g.codigo == 32 { st.tw } else { 0.0 };
            if let Some(t3) = &fuente.type3 {
                // Un glifo Type 3: su procedimiento como un formulario.
                let nombre = t3.nombres.get(g.codigo as usize).cloned().flatten();
                if let Some(proc_) = nombre.and_then(|n| t3.procs.get(&n).cloned()) {
                    let r = proc_.como_ref();
                    let pv = self.doc.resolver(&proc_);
                    if let Some(f) = pv.como_flujo() {
                        if self.prof <= MAX_PROF && r.map(|r| !self.en_curso.contains(&r.num)).unwrap_or(true) {
                            if let Ok(d) = self.doc.datos_flujo(f) {
                                let mut s2 = st.clone();
                                s2.ctm = mul(&t3.matriz, &trm_ctm);
                                s2.tr = 0;
                                if let Some(r) = r {
                                    self.en_curso.insert(r.num);
                                }
                                self.prof += 1;
                                let rec = t3.recursos.clone();
                                let base = s2.ctm;
                                self.ejecutar(&d.datos, rec.as_ref().or(recursos), &mut s2, base);
                                self.prof -= 1;
                                if let Some(r) = r {
                                    self.en_curso.remove(&r.num);
                                }
                            }
                        }
                    }
                }
            } else if modo != 3 && modo != 7 || recorta {
                if let Some(forma) = fuente.forma(&g) {
                    let mut m = mul(&fuente.matriz, &trm_ctm);
                    if vertical {
                        // El origen del glifo vertical (9.7.4.3): el vector de posición (vx, vy) de /W2 o /DW2.
                        let (vx, vy, _) = fuente.metricas.vertical_de(g.cid, (g.avance * 1000.0) as f32);
                        let des = mul(&[1.0, 0.0, 0.0, 1.0, -(vx as f64) * 0.001 * st.tfs, -(vy as f64) * 0.001 * st.tfs], &mul(tm, &st.ctm));
                        m = mul(&fuente.matriz, &mul(&[st.tfs * st.th, 0.0, 0.0, st.tfs, 0.0, st.ts], &des));
                    }
                    if rellena {
                        self.rellenar(forma.clone(), m, false, st, true);
                    }
                    if traza {
                        let k = escala_de(&mul(&fuente.matriz, &trm)).max(1e-9);
                        let ancho = st.ancho / k;
                        self.trazar(forma.clone(), m, st, ancho);
                    }
                    if recorta {
                        let pb = clip.get_or_insert_with(PathBuilder::new);
                        if let Some(p) = (*forma).clone().transform(ts(&m)) {
                            pb.push_path(&p);
                        }
                    }
                }
            }
            if self.lista.ordenes.len() > desde {
                // De qué letra son las órdenes que se acaban de poner (para «Tomar del PDF»).
                let o = aplicar(&trm_ctm, 0.0, 0.0);
                let f = if vertical { aplicar(&trm_ctm, 0.0, -g.avance) } else { aplicar(&trm_ctm, g.avance, 0.0) };
                self.lista.memoria += 64;
                self.lista.glifos.push(InfoGlifo {
                    desde: desde as u32,
                    hasta: self.lista.ordenes.len() as u32,
                    fuente: nombre_fuente.clone(),
                    codigo: g.codigo,
                    texto: g.texto.as_deref().map(Box::from),
                    tam: (escala_de(&trm_ctm) / st.th.abs().max(1e-6).sqrt()) as f32,
                    origen: [o.0 as f32, o.1 as f32],
                    fin: [f.0 as f32, f.1 as f32],
                });
            }
            if vertical {
                // El avance vertical (w1y, negativo hacia abajo) de /W2 o /DW2.
                let (_, _, w1y) = fuente.metricas.vertical_de(g.cid, (g.avance * 1000.0) as f32);
                let ty = w1y as f64 * 0.001 * st.tfs - st.tc - espacio;
                *tm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, ty], tm);
            } else {
                let tx = (g.avance * st.tfs + st.tc + espacio) * st.th;
                *tm = mul(&[1.0, 0.0, 0.0, 1.0, tx, 0.0], tm);
            }
        }
    }

    fn ejecutar(&mut self, datos: &[u8], recursos: Option<&Dicc>, st: &mut Estado, base: M) {
        let doc = self.doc;
        let mut l = Lexico::contenido(datos);
        let mut ops: Vec<Obj> = Vec::with_capacity(8);
        let mut pila: Vec<Estado> = Vec::new();
        let mut pb = PathBuilder::new();
        let mut recorte_pendiente: Option<bool> = None;
        let mut tm: M = ID;
        let mut tlm: M = ID;
        let mut clip_texto: Option<PathBuilder> = None;
        // Profundidad de marcas con contenido opcional oculto (y cuántas marcas hay abiertas).
        let mut marcas: Vec<bool> = Vec::new();
        let mut ocultas = 0usize;
        while let Some(t) = l.token() {
            let op = match t {
                Tok::Obj(o) => {
                    if ops.len() < 64 {
                        ops.push(o);
                    }
                    continue;
                }
                Tok::Op(op) => op,
            };
            self.lista.operaciones += 1;
            if self.lista.operaciones % 4096 == 0 && self.parar() {
                return;
            }
            let pintar = ocultas == 0;
            match op {
                b"q" => {
                    if pila.len() < 512 {
                        pila.push(st.clone());
                    }
                }
                b"Q" => {
                    if let Some(s) = pila.pop() {
                        *st = s;
                    }
                }
                b"cm" => {
                    if let Some(v) = nums(&ops, 6) {
                        st.ctm = mul(&v, &st.ctm);
                    }
                }
                b"w" => st.ancho = num(&ops, 0).max(0.0),
                b"J" => st.cap = cap(num(&ops, 0) as i64),
                b"j" => st.join = join(num(&ops, 0) as i64),
                b"M" => st.inglete = num(&ops, 0),
                b"d" => {
                    let arr = ops.first().and_then(|o| o.como_lista()).map(|a| a.iter().filter_map(|x| x.como_num()).map(|x| x as f32).collect::<Vec<_>>());
                    st.guiones = arr.filter(|a| !a.is_empty()).map(|a| (a, num(&ops, 1) as f32));
                }
                b"ri" | b"i" => {}
                b"gs" => {
                    if let Some(n) = ops.first().and_then(|o| o.como_nombre()) {
                        let n = n.to_vec();
                        self.gs(&n, recursos, st);
                    }
                }
                // Trayectos.
                b"m" => {
                    if let Some(v) = nums(&ops, 2) {
                        pb.move_to(v[0] as f32, v[1] as f32);
                    }
                }
                b"l" => {
                    if let Some(v) = nums(&ops, 2) {
                        if pb.is_empty() {
                            pb.move_to(v[0] as f32, v[1] as f32);
                        } else {
                            pb.line_to(v[0] as f32, v[1] as f32);
                        }
                    }
                }
                b"c" => {
                    if let Some(v) = nums(&ops, 6) {
                        if pb.is_empty() {
                            pb.move_to(v[0] as f32, v[1] as f32);
                        }
                        pb.cubic_to(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32, v[4] as f32, v[5] as f32);
                    }
                }
                b"v" => {
                    if let Some(v) = nums(&ops, 4) {
                        if let Some(p) = pb.last_point() {
                            pb.cubic_to(p.x, p.y, v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32);
                        }
                    }
                }
                b"y" => {
                    if let Some(v) = nums(&ops, 4) {
                        if pb.is_empty() {
                            pb.move_to(v[0] as f32, v[1] as f32);
                        }
                        pb.cubic_to(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32, v[2] as f32, v[3] as f32);
                    }
                }
                b"h" => pb.close(),
                b"re" => {
                    if let Some(v) = nums(&ops, 4) {
                        rect(&mut pb, v[0], v[1], v[2], v[3]);
                    }
                }
                b"W" => recorte_pendiente = Some(false),
                b"W*" => recorte_pendiente = Some(true),
                b"S" | b"s" | b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" | b"n" => {
                    if matches!(op, b"s" | b"b" | b"b*") {
                        pb.close();
                    }
                    let trayecto = std::mem::replace(&mut pb, PathBuilder::new()).finish().map(Arc::new);
                    if let Some(p) = trayecto {
                        if pintar {
                            let par = matches!(op, b"f*" | b"B*" | b"b*");
                            if matches!(op, b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*") {
                                self.rellenar(p.clone(), st.ctm, par, st, false);
                            }
                            if matches!(op, b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*") {
                                let ancho = st.ancho;
                                self.trazar(p.clone(), st.ctm, st, ancho);
                            }
                        }
                        if let Some(par) = recorte_pendiente.take() {
                            let ctm = st.ctm;
                            self.recortar(p, ctm, par, st);
                        }
                    } else if recorte_pendiente.take().is_some() {
                        // Recortar con un trayecto vacío: no queda nada visible.
                        st.caja_recorte = [0.0, 0.0, 0.0, 0.0];
                    }
                }
                // Color.
                b"CS" | b"cs" => {
                    if let Some(o) = ops.first() {
                        if !st.sin_color {
                            let e = self.espacio(o, recursos).unwrap_or(Espacio::Gris);
                            let c = color_inicial(e);
                            if op == b"CS" {
                                st.trazo = c;
                            } else {
                                st.relleno = c;
                            }
                        }
                    }
                }
                b"SC" | b"SCN" => {
                    if !st.sin_color {
                        let mut c = st.trazo.clone();
                        self.poner_color(&mut c, &ops, recursos, &base);
                        st.trazo = c;
                    }
                }
                b"sc" | b"scn" => {
                    if !st.sin_color {
                        let mut c = st.relleno.clone();
                        self.poner_color(&mut c, &ops, recursos, &base);
                        st.relleno = c;
                    }
                }
                b"G" | b"g" | b"RG" | b"rg" | b"K" | b"k" => {
                    if !st.sin_color {
                        let (e, n) = match op {
                            b"G" | b"g" => (Espacio::Gris, 1),
                            b"RG" | b"rg" => (Espacio::Rgb, 3),
                            _ => (Espacio::Cmyk, 4),
                        };
                        let valores = nums(&ops, n).map(|v| v[..n].iter().map(|&x| x as f32).collect()).unwrap_or_else(|| e.inicial());
                        let c = ColorActual { espacio: Arc::new(e), valores, patron: None };
                        if op[0].is_ascii_uppercase() {
                            st.trazo = c;
                        } else {
                            st.relleno = c;
                        }
                    }
                }
                b"sh" => {
                    if pintar {
                        if let Some(n) = ops.first().and_then(|o| o.como_nombre()) {
                            if let Some(o) = self.recurso(recursos, b"Shading", n) {
                                match Sombreado::leer(doc, &o, recursos) {
                                    Some(sh) => {
                                        let mut caja = st.caja_recorte;
                                        if let Some(bb) = sh.caja {
                                            caja = cortar(caja, caja_de(bb, &st.ctm));
                                        }
                                        if !vacia(&caja) {
                                            let c = self.comun(st);
                                            self.empujar(Orden::Sombra { sh: Arc::new(sh), matriz: st.ctm, alfa: st.alfa_r, c, caja });
                                        }
                                    }
                                    None => self.lista.avisos |= aviso::SOMBREADO,
                                }
                            }
                        }
                    }
                }
                b"Do" => {
                    if pintar {
                        if let Some(n) = ops.first().and_then(|o| o.como_nombre()) {
                            let n = n.to_vec();
                            self.xobject(&n, recursos, st);
                        }
                    }
                }
                b"BI" => {
                    if pintar {
                        self.en_linea(&mut l, recursos, st);
                    } else {
                        let mut s2 = st.clone();
                        s2.caja_recorte = [0.0; 4];
                        self.en_linea(&mut l, recursos, &s2);
                    }
                }
                // Texto.
                b"BT" => {
                    tm = ID;
                    tlm = ID;
                    clip_texto = None;
                }
                b"ET" => {
                    if let Some(pbt) = clip_texto.take() {
                        // El recorte del texto (Tr 4–7): lo que se pinte después, dentro de las letras.
                        match pbt.finish() {
                            Some(p) => self.recortar(Arc::new(p), ID, false, st),
                            None => st.caja_recorte = [0.0; 4],
                        }
                    }
                }
                b"Tc" => st.tc = num(&ops, 0),
                b"Tw" => st.tw = num(&ops, 0),
                b"Tz" => st.th = num(&ops, 0) / 100.0,
                b"TL" => st.tl = num(&ops, 0),
                b"Tr" => st.tr = num(&ops, 0) as i64,
                b"Ts" => st.ts = num(&ops, 0),
                b"Tf" => {
                    if let Some(n) = ops.first().and_then(|o| o.como_nombre()) {
                        let n = n.to_vec();
                        st.fuente = self.fuente(recursos, &n);
                        if st.fuente.as_ref().map(|f| f.falta).unwrap_or(false) {
                            self.lista.avisos |= aviso::FUENTE;
                        }
                    }
                    st.tfs = num(&ops, 1);
                }
                b"Td" | b"TD" => {
                    if let Some(v) = nums(&ops, 2) {
                        if op == b"TD" {
                            st.tl = -v[1];
                        }
                        tlm = mul(&[1.0, 0.0, 0.0, 1.0, v[0], v[1]], &tlm);
                        tm = tlm;
                    }
                }
                b"Tm" => {
                    if let Some(v) = nums(&ops, 6) {
                        tlm = v;
                        tm = tlm;
                    }
                }
                b"T*" => {
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -st.tl], &tlm);
                    tm = tlm;
                }
                b"Tj" | b"'" | b"\"" => {
                    if op == b"\"" {
                        st.tw = num(&ops, 0);
                        st.tc = num(&ops, 1);
                    }
                    if op != b"Tj" {
                        tlm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -st.tl], &tlm);
                        tm = tlm;
                    }
                    if let Some(s) = ops.last().and_then(|o| o.como_cadena()) {
                        let s = s.to_vec();
                        if pintar {
                            self.texto(&s, st, &mut tm, recursos, &mut clip_texto);
                        } else {
                            let mut s2 = st.clone();
                            s2.caja_recorte = [0.0; 4];
                            self.texto(&s, &mut s2, &mut tm, recursos, &mut None);
                        }
                    }
                }
                b"TJ" => {
                    if let Some(l2) = ops.first().and_then(|o| o.como_lista()) {
                        let l2 = l2.to_vec();
                        let mut s2 = st.clone();
                        if !pintar {
                            s2.caja_recorte = [0.0; 4];
                        }
                        let vertical = st.fuente.as_ref().map(|f| f.metricas.vertical).unwrap_or(false);
                        for x in &l2 {
                            match x {
                                Obj::Cadena(s) => self.texto(s, &mut s2, &mut tm, recursos, &mut clip_texto),
                                o => {
                                    if let Some(n) = o.como_num() {
                                        let d = -n / 1000.0 * st.tfs;
                                        tm = if vertical { mul(&[1.0, 0.0, 0.0, 1.0, 0.0, d], &tm) } else { mul(&[1.0, 0.0, 0.0, 1.0, d * st.th, 0.0], &tm) };
                                    }
                                }
                            }
                        }
                    }
                }
                b"d0" => {}
                b"d1" => st.sin_color = true,
                // Contenido marcado y opcional.
                b"BMC" => marcas.push(false),
                b"BDC" => {
                    let mut oculta = false;
                    if ops.first().and_then(|o| o.como_nombre()) == Some(b"OC") {
                        let prop = match ops.get(1) {
                            Some(Obj::Nombre(n)) => self.recurso(recursos, b"Properties", n),
                            Some(o @ Obj::Dicc(_)) => Some(o.clone()),
                            _ => None,
                        };
                        if let Some(p) = prop {
                            oculta = !self.capas.visible(doc, &p);
                        }
                    }
                    if oculta {
                        ocultas += 1;
                    }
                    marcas.push(oculta);
                }
                b"EMC" => {
                    if marcas.pop() == Some(true) {
                        ocultas = ocultas.saturating_sub(1);
                    }
                }
                _ => {}
            }
            ops.clear();
        }
    }
}

fn cap(v: i64) -> LineCap {
    match v {
        1 => LineCap::Round,
        2 => LineCap::Square,
        _ => LineCap::Butt,
    }
}

fn join(v: i64) -> LineJoin {
    match v {
        1 => LineJoin::Round,
        2 => LineJoin::Bevel,
        _ => LineJoin::Miter,
    }
}

fn filtro_largo(n: &[u8]) -> &[u8] {
    match n {
        b"AHx" => b"ASCIIHexDecode",
        b"A85" => b"ASCII85Decode",
        b"LZW" => b"LZWDecode",
        b"Fl" => b"FlateDecode",
        b"RL" => b"RunLengthDecode",
        b"CCF" => b"CCITTFaxDecode",
        b"DCT" => b"DCTDecode",
        otro => otro,
    }
}

/// Dónde acaban los datos de una imagen en línea: antes de un `EI` entre blancos seguido de algo que parezca un
/// operador (o el final).
fn buscar_ei(b: &[u8], desde: usize) -> usize {
    let mut p = desde;
    while p + 2 <= b.len() {
        match memchr::memchr(b'E', &b[p..]) {
            Some(k) => {
                let i = p + k;
                let antes = i == 0 || crate::lexico::es_blanco(b[i - 1]);
                let despues = b.get(i + 2).is_none_or(|&c| crate::lexico::es_blanco(c));
                if b.get(i + 1) == Some(&b'I') && antes && despues {
                    // Que lo que sigue sea texto de operadores (no más binario).
                    let resto = &b[(i + 2).min(b.len())..(i + 34).min(b.len())];
                    if resto.iter().all(|&c| c.is_ascii() && (c >= 0x20 || crate::lexico::es_blanco(c))) {
                        return i.saturating_sub(1).max(desde);
                    }
                }
                p = i + 1;
            }
            None => break,
        }
    }
    b.len()
}

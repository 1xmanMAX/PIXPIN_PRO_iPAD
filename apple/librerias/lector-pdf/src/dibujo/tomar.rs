//! # Tomar del PDF (dic-2026)
//!
//! El usuario: «todo elemento de un PDF lo dibujamos según su posición y fórmulas; una vez dibujados, ¿no podríamos
//! seleccionarlos y extraer elementos como fórmulas matemáticas, gráficas de funciones o imágenes?». Como la página ya
//! está interpretada en una [Lista] de dibujo (cada orden con su forma, su matriz, su pintura, su recorte y su caja, y
//! cada glifo con su fuente y su texto: [InfoGlifo]), **tomar** es consultar esa lista y volver a escribir lo elegido.
//!
//! - **Consultas** ([elementos], [en_punto], [en_region]): por punto (con la forma de verdad, no solo la caja), por
//!   rectángulo o por lazo (polígono). Cada [Elemento] dice qué es (trazado, glifo, imagen o sombreado), su caja (ya
//!   recortada), su pintura, su grosor, su matriz y, si es un glifo, su fuente, su código y su texto.
//! - **Agrupado al tocar** ([agrupar]): de un elemento a su grupo por proximidad y continuidad (ver la heurística en
//!   [agrupar] y en `docs/tomar.md`).
//! - **Exportar** la selección: [svg] (propio, el que la app guarda como figura vectorial), [pdf] (una página con solo
//!   eso; el texto como contornos y, si se pide, también como texto invisible), [png] (a cualquier escala, con fondo
//!   transparente), la imagen [original] a su resolución (JPEG tal cual o PNG) y el [texto] en orden de lectura.
//! - **Intervenir** ([Opciones]): recolorear todo a un color, quitar los rellenos blancos (fondos) y un grosor mínimo
//!   de línea.
//!
//! Todo es propio, escrito desde ISO 32000-1 (el PDF que se escribe) y desde la especificación de PNG (W3C) y SVG 1.1
//! (W3C), con la misma regla de sala limpia de `PROCEDENCIA.md`.

use super::lista::*;
use crate::documento::Documento;
use crate::error::{Error, Resultado};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use tiny_skia::{FillRule, Mask, Path, PathSegment, Pixmap, Stroke};

// ---------------------------------------------------------------------------------------------------------------
// Elementos

/// Qué es un elemento de la página.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clase {
    /// Un trayecto rellenado o trazado (líneas, curvas, rectángulos, barras de fracción, ejes...).
    Trazado,
    /// El dibujo de una letra.
    Glifo,
    /// Una imagen (XObject o en línea).
    Imagen,
    /// Un sombreado que llena su recorte (`sh`).
    Sombreado,
}

impl Clase {
    pub fn letra(self) -> char {
        match self {
            Clase::Trazado => 't',
            Clase::Glifo => 'g',
            Clase::Imagen => 'i',
            Clase::Sombreado => 's',
        }
    }
}

/// Un elemento de la lista de dibujo de una página: una orden que pinta algo.
#[derive(Clone, Debug)]
pub struct Elemento {
    /// Su índice en la lista de dibujo (lo que se pasa para exportar).
    pub orden: u32,
    pub clase: Clase,
    /// Su caja en la vista (puntos desde arriba a la izquierda), ya cortada con su recorte.
    pub caja: [f64; 4],
    /// El color liso de su relleno (RGBA 0–1), si se rellena de un color.
    pub relleno: Option<[f32; 4]>,
    /// El color liso de su trazo.
    pub trazo: Option<[f32; 4]>,
    /// El grosor del trazo en la vista (0: la línea más fina).
    pub grosor: f64,
    /// De su espacio a la vista.
    pub matriz: M,
    /// Su recorte (índice en `Lista::recortes`).
    pub recorte: Option<u32>,
    /// Si es un glifo: su índice en `Lista::glifos`.
    pub glifo: Option<u32>,
    /// Si es una imagen: su ancho y alto originales (muestras).
    pub muestras: Option<(u32, u32)>,
    /// Un relleno blanco (casi): un fondo, un tapón. No une grupos.
    pub blanco: bool,
    /// Ocupa casi toda la página (un marco, un fondo, una regla de lado a lado): no une grupos.
    pub grande: bool,
}

/// Lo que se sabe de una página para tomar de ella.
pub struct Pagina {
    pub lista: Arc<Lista>,
    pub ancho: f64,
    pub alto: f64,
    pub elementos: Vec<Elemento>,
    /// De orden a elemento (`u32::MAX`: no pinta).
    de_orden: Vec<u32>,
    /// Si la página es un escaneado: sin letras dibujadas y casi toda una imagen.
    pub escaneada: bool,
}

fn area(c: &[f64; 4]) -> f64 {
    (c[2] - c[0]).max(0.0) * (c[3] - c[1]).max(0.0)
}

fn union(a: [f64; 4], b: &[f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

const NINGUNA: [f64; 4] = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];

/// Los huecos entre dos cajas en x y en y (0 si se solapan en ese eje).
fn huecos(a: &[f64; 4], b: &[f64; 4]) -> (f64, f64) {
    ((b[0] - a[2]).max(a[0] - b[2]).max(0.0), (b[1] - a[3]).max(a[1] - b[3]).max(0.0))
}

fn hueco(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let (x, y) = huecos(a, b);
    x.max(y)
}

fn blanco(c: &[f32; 4]) -> bool {
    c[0] >= 0.94 && c[1] >= 0.94 && c[2] >= 0.94
}

fn solido(p: &Pintura) -> Option<[f32; 4]> {
    match p {
        Pintura::Solido(c) => Some(*c),
        _ => None,
    }
}

/// Los elementos de la página `i` (interpretándola si hace falta).
pub fn elementos(doc: &Documento, i: usize) -> Resultado<Pagina> {
    let lista = doc.lista_de_dibujo(i)?;
    let (ancho, alto) = doc.pagina(i).ok_or(Error::Formato("no existe esa página".into()))?.tamano();
    let mut glifo_de = vec![u32::MAX; lista.ordenes.len()];
    for (k, g) in lista.glifos.iter().enumerate() {
        for o in g.desde..g.hasta.min(lista.ordenes.len() as u32) {
            glifo_de[o as usize] = k as u32;
        }
    }
    let area_pag = (ancho * alto).max(1.0);
    let mut elementos = Vec::new();
    let mut de_orden = vec![u32::MAX; lista.ordenes.len()];
    let mut cubierta_img = 0.0;
    for (k, o) in lista.ordenes.iter().enumerate() {
        let (clase, caja, relleno, trazo, grosor, matriz, c, muestras) = match o {
            Orden::Rellenar { ctm, pintura, c, caja, .. } => {
                let cl = if glifo_de[k] != u32::MAX { Clase::Glifo } else if solido(pintura).is_some() { Clase::Trazado } else { Clase::Sombreado };
                (cl, *caja, solido(pintura), None, 0.0, *ctm, c, None)
            }
            Orden::Trazar { ctm, trazo, pintura, c, caja, .. } => {
                let cl = if glifo_de[k] != u32::MAX { Clase::Glifo } else if solido(pintura).is_some() { Clase::Trazado } else { Clase::Sombreado };
                (cl, *caja, None, solido(pintura), trazo.ancho as f64 * escala_de(ctm), *ctm, c, None)
            }
            Orden::Imagen { img, ctm, c, caja, color, .. } => {
                let w = img.flujo.dicc.get(b"Width").or_else(|| img.flujo.dicc.get(b"W")).and_then(|o| doc.resolver(o).como_num()).unwrap_or(0.0);
                let h = img.flujo.dicc.get(b"Height").or_else(|| img.flujo.dicc.get(b"H")).and_then(|o| doc.resolver(o).como_num()).unwrap_or(0.0);
                let col = color.as_ref().and_then(solido);
                (Clase::Imagen, *caja, col, None, 0.0, *ctm, c, Some((w.max(0.0) as u32, h.max(0.0) as u32)))
            }
            Orden::Sombra { matriz, c, caja, .. } => (Clase::Sombreado, *caja, None, None, 0.0, *matriz, c, None),
            Orden::Abrir { .. } | Orden::Cerrar => continue,
        };
        if !caja.iter().all(|v| v.is_finite()) || caja[2] < caja[0] || caja[3] < caja[1] {
            continue;
        }
        let a = area(&caja);
        if clase == Clase::Imagen {
            cubierta_img += area(&cortar(caja, [0.0, 0.0, ancho, alto]));
        }
        let es_blanco = clase == Clase::Trazado && relleno.map(|c| blanco(&c)).unwrap_or(false);
        let grande = a >= 0.45 * area_pag || (caja[2] - caja[0]) >= 0.85 * ancho && (caja[3] - caja[1]) >= 0.85 * alto;
        de_orden[k] = elementos.len() as u32;
        elementos.push(Elemento {
            orden: k as u32,
            clase,
            caja,
            relleno,
            trazo,
            grosor,
            matriz,
            recorte: c.recorte,
            glifo: (glifo_de[k] != u32::MAX).then_some(glifo_de[k]),
            muestras,
            blanco: es_blanco,
            grande,
        });
    }
    let escaneada = lista.glifos.is_empty() && cubierta_img >= 0.6 * area_pag;
    Ok(Pagina { lista, ancho, alto, elementos, de_orden, escaneada })
}

impl Pagina {
    pub fn elemento_de_orden(&self, o: u32) -> Option<&Elemento> {
        self.de_orden.get(o as usize).filter(|&&k| k != u32::MAX).map(|&k| &self.elementos[k as usize])
    }

    pub fn glifo(&self, e: &Elemento) -> Option<&InfoGlifo> {
        e.glifo.and_then(|g| self.lista.glifos.get(g as usize))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Las letras: matemáticas, neutras o de texto

/// Si el nombre de la fuente es de una fuente matemática (Computer Modern de matemáticas, AMS, STIX, Cambria Math,
/// Latin Modern Math, XITS, Asana, Symbol, MT Extra...).
pub fn fuente_matematica(nombre: &str) -> bool {
    // Sin el prefijo de subconjunto «ABCDEF+».
    let n = nombre.rsplit('+').next().unwrap_or(nombre).to_ascii_lowercase();
    const PREFIJOS: [&str; 14] = ["cmmi", "cmsy", "cmex", "cmbsy", "cmmib", "msam", "msbm", "eufm", "eufb", "rsfs", "lmmath", "esint", "wasy", "stmary"];
    if PREFIJOS.iter().any(|p| n.starts_with(p)) {
        return true;
    }
    const DENTRO: [&str; 10] = ["math", "stix", "xits", "symbol", "mtextra", "mt extra", "euclid", "lucidanewmath", "mathematicalpi", "asana"];
    DENTRO.iter().any(|p| n.contains(p)) || n.starts_with("txsy") || n.starts_with("pxsy") || n.starts_with("txex") || n.starts_with("pxex")
}

/// Un carácter de matemáticas: griego, operadores, flechas, letras matemáticas de Unicode...
pub fn caracter_matematico(c: char) -> bool {
    let u = c as u32;
    matches!(u,
        0x0391..=0x03C9 | 0x03D0..=0x03F6 // griego
        | 0x2032..=0x2037 // primas
        | 0x2100..=0x214F // letras de tipo (ℝ, ℕ, ℓ...)
        | 0x2190..=0x22FF // flechas y operadores
        | 0x2308..=0x230B | 0x239B..=0x23B3 // techos, suelos y trozos de paréntesis grandes
        | 0x27C0..=0x27EF | 0x2980..=0x2AFF // misceláneos y suplementarios
        | 0x1D400..=0x1D7FF // letras matemáticas
    ) || "=+<>^|~±×÷·∞√∫∑∏∂∇∈∉∀∃".contains(c)
}

/// Neutro: cifras, signos y paréntesis (lo mismo en una fórmula que en el texto).
fn caracter_neutro(c: char) -> bool {
    c.is_ascii_digit() || "()[]{}.,;:!?/*-–—'\"%&@#$_\\".contains(c) || c == '\u{2212}'
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Letra {
    /// De matemáticas (por su fuente o por su carácter).
    Mat,
    /// Cifra o signo.
    Neutra,
    /// Letra de texto.
    Texto,
    /// Sin texto conocido ni fuente matemática.
    Otra,
}

fn tipo_de_letra(g: &InfoGlifo) -> Letra {
    let c = g.texto.as_deref().and_then(|t| t.chars().next());
    if fuente_matematica(&g.fuente) {
        // En una fuente de matemáticas, las cifras siguen siendo neutras.
        return if c.map(|c| c.is_ascii_digit()).unwrap_or(false) { Letra::Neutra } else { Letra::Mat };
    }
    match c {
        Some(c) if caracter_matematico(c) => Letra::Mat,
        Some(c) if caracter_neutro(c) => Letra::Neutra,
        Some(c) if c.is_alphabetic() => Letra::Texto,
        Some(_) => Letra::Neutra,
        None => Letra::Otra,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Una rejilla para buscar vecinos

struct Rejilla {
    x0: f64,
    y0: f64,
    lado: f64,
    nx: usize,
    ny: usize,
    celdas: Vec<Vec<u32>>,
}

impl Rejilla {
    fn nueva(p: &Pagina) -> Rejilla {
        let n = p.elementos.len().max(1);
        let lado = ((p.ancho * p.alto) / n as f64).sqrt().clamp(4.0, 200.0);
        let nx = ((p.ancho / lado).ceil() as usize).clamp(1, 512);
        let ny = ((p.alto / lado).ceil() as usize).clamp(1, 512);
        let mut r = Rejilla { x0: 0.0, y0: 0.0, lado, nx, ny, celdas: vec![Vec::new(); nx * ny] };
        for (k, e) in p.elementos.iter().enumerate() {
            if e.grande {
                continue;
            }
            let (a, b, c, d) = r.rango(&e.caja);
            for y in b..=d {
                for x in a..=c {
                    r.celdas[y * nx + x].push(k as u32);
                }
            }
        }
        r
    }

    fn rango(&self, c: &[f64; 4]) -> (usize, usize, usize, usize) {
        let f = |v: f64, o: f64, n: usize| (((v - o) / self.lado).floor().max(0.0) as usize).min(n - 1);
        (f(c[0], self.x0, self.nx), f(c[1], self.y0, self.ny), f(c[2], self.x0, self.nx), f(c[3], self.y0, self.ny))
    }

    fn cerca(&self, c: &[f64; 4], d: f64, fuera: &mut Vec<u32>) {
        fuera.clear();
        let (a, b, cc, dd) = self.rango(&[c[0] - d, c[1] - d, c[2] + d, c[3] + d]);
        for y in b..=dd {
            for x in a..=cc {
                fuera.extend_from_slice(&self.celdas[y * self.nx + x]);
            }
        }
        fuera.sort_unstable();
        fuera.dedup();
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Tocar un punto

/// Si la orden `o` pinta cerca de (x, y) (a `tol` puntos), con su forma de verdad: los trayectos se rasterizan en un
/// cuadradito de 8×8 alrededor del punto; las letras y los sombreados, por su caja; las imágenes, por su cuadrilátero.
fn toca(o: &Orden, e: &Elemento, x: f64, y: f64, tol: f64) -> bool {
    let c = &e.caja;
    if x < c[0] - tol || x > c[2] + tol || y < c[1] - tol || y > c[3] + tol {
        return false;
    }
    const N: u32 = 8;
    let k = N as f64 / (2.0 * tol.max(0.05));
    let disp: M = [k, 0.0, 0.0, k, -(x - tol) * k, -(y - tol) * k];
    match o {
        _ if e.clase == Clase::Glifo || e.clase == Clase::Sombreado => true,
        Orden::Imagen { ctm, .. } => match inversa(ctm) {
            Some(inv) => {
                let (u, v) = aplicar(&inv, x, y);
                let m = tol / escala_de(ctm).max(1e-9);
                (-m..=1.0 + m).contains(&u) && (-m..=1.0 + m).contains(&v)
            }
            None => true,
        },
        Orden::Rellenar { forma, ctm, par_impar, .. } => {
            let Some(mut m) = Mask::new(N, N) else { return true };
            let regla = if *par_impar { FillRule::EvenOdd } else { FillRule::Winding };
            m.fill_path(forma, regla, true, ts(&mul(ctm, &disp)));
            m.data().iter().any(|&v| v > 0)
        }
        Orden::Trazar { forma, ctm, trazo, .. } => {
            let esc = escala_de(ctm).max(1e-9);
            // Al menos un píxel de la máscara de ancho (una línea fina se toca igual).
            let w = (trazo.ancho as f64).max(1.5 / (k * esc));
            let st = Stroke { width: w as f32, line_cap: trazo.cap, line_join: trazo.join, miter_limit: trazo.inglete, dash: None };
            let Some(contorno) = forma.stroke(&st, (k * esc) as f32) else { return false };
            let Some(mut m) = Mask::new(N, N) else { return true };
            m.fill_path(&contorno, FillRule::Winding, true, ts(&mul(ctm, &disp)));
            m.data().iter().any(|&v| v > 0)
        }
        _ => true,
    }
}

/// Los elementos que pintan en (x, y) a `tol` puntos, **el de más arriba primero** (índices en `p.elementos`).
pub fn en_punto(p: &Pagina, x: f64, y: f64, tol: f64) -> Vec<u32> {
    let mut v: Vec<u32> = p
        .elementos
        .iter()
        .enumerate()
        .filter(|(_, e)| toca(&p.lista.ordenes[e.orden as usize], e, x, y, tol))
        .map(|(k, _)| k as u32)
        .collect();
    v.reverse();
    v
}

// ---------------------------------------------------------------------------------------------------------------
// La selección

/// Lo que parece la selección (para el título del panel y qué ofrecer).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    Formula,
    Grafica,
    Imagen,
    Texto,
    Dibujo,
    Mezcla,
    Vacia,
}

impl Tipo {
    pub fn nombre(self) -> &'static str {
        match self {
            Tipo::Formula => "formula",
            Tipo::Grafica => "grafica",
            Tipo::Imagen => "imagen",
            Tipo::Texto => "texto",
            Tipo::Dibujo => "dibujo",
            Tipo::Mezcla => "mezcla",
            Tipo::Vacia => "vacia",
        }
    }
}

/// Lo elegido de una página: las órdenes (en orden de pintado) y, si se eligió con un lazo o un rectángulo en un
/// escaneado, el recorte (un polígono en la vista) que se aplica a todo al exportar.
#[derive(Clone, Debug)]
pub struct Seleccion {
    pub pagina: usize,
    pub ordenes: Vec<u32>,
    pub recorte: Option<Vec<[f64; 2]>>,
    pub caja: [f64; 4],
    pub tipo: Tipo,
    pub escaneada: bool,
    /// El nivel de agrupado con el que se hizo (al tocar), o -1.
    pub nivel: i32,
}

fn tipo_de(p: &Pagina, ks: &[u32]) -> Tipo {
    let (mut img, mut gl, mut mat, mut tr) = (0usize, 0usize, 0usize, 0usize);
    let mut vistos = std::collections::HashSet::new();
    for &k in ks {
        let e = &p.elementos[k as usize];
        match e.clase {
            Clase::Imagen => img += 1,
            Clase::Trazado | Clase::Sombreado => {
                if !e.blanco {
                    tr += 1
                }
            }
            Clase::Glifo => {
                if let Some(g) = e.glifo {
                    if vistos.insert(g) {
                        gl += 1;
                        if tipo_de_letra(&p.lista.glifos[g as usize]) == Letra::Mat {
                            mat += 1;
                        }
                    }
                }
            }
        }
    }
    match () {
        _ if img + gl + tr == 0 => Tipo::Vacia,
        _ if img > 0 && gl == 0 && tr == 0 => Tipo::Imagen,
        _ if img == 0 && gl > 0 && mat > 0 && tr <= gl / 2 + 2 => Tipo::Formula,
        _ if tr >= 3 && img == 0 => Tipo::Grafica,
        _ if gl > 0 && tr == 0 && img == 0 => Tipo::Texto,
        _ if tr > 0 && gl == 0 && img == 0 => Tipo::Dibujo,
        _ => Tipo::Mezcla,
    }
}

fn seleccion(p: &Pagina, pagina: usize, mut ks: Vec<u32>, recorte: Option<Vec<[f64; 2]>>, nivel: i32) -> Seleccion {
    ks.sort_unstable_by_key(|&k| p.elementos[k as usize].orden);
    ks.dedup();
    let mut caja = NINGUNA;
    for &k in &ks {
        caja = union(caja, &p.elementos[k as usize].caja);
    }
    if let Some(r) = &recorte {
        caja = cortar(caja, caja_poligono(r));
    }
    if vacia(&caja) && caja[2] < caja[0] {
        caja = [0.0; 4];
    }
    let tipo = tipo_de(p, &ks);
    Seleccion { pagina, ordenes: ks.iter().map(|&k| p.elementos[k as usize].orden).collect(), recorte, caja, tipo, escaneada: p.escaneada, nivel }
}

fn caja_poligono(r: &[[f64; 2]]) -> [f64; 4] {
    r.iter().fold(NINGUNA, |c, q| [c[0].min(q[0]), c[1].min(q[1]), c[2].max(q[0]), c[3].max(q[1])])
}

fn dentro(pol: &[[f64; 2]], x: f64, y: f64) -> bool {
    // Par-impar (rayo hacia la derecha).
    let mut d = false;
    let n = pol.len();
    for i in 0..n {
        let (a, b) = (pol[i], pol[(i + n - 1) % n]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            d = !d;
        }
    }
    d
}

/// **Elegir con un rectángulo o un lazo** (`poligono`, en la vista; un rectángulo son sus 4 esquinas): entra lo que
/// tiene el centro dentro y no es mucho más grande que lo rodeado (un fondo de página con el centro dentro no entra).
/// En un escaneado, la imagen se toma recortada al lazo.
pub fn en_region(p: &Pagina, pagina: usize, poligono: &[[f64; 2]]) -> Seleccion {
    if poligono.len() < 3 {
        return seleccion(p, pagina, Vec::new(), None, -1);
    }
    let bb = caja_poligono(poligono);
    let tope = 1.5 * area(&bb);
    let mut ks = Vec::new();
    let mut parcial = false;
    for (k, e) in p.elementos.iter().enumerate() {
        let (cx, cy) = ((e.caja[0] + e.caja[2]) * 0.5, (e.caja[1] + e.caja[3]) * 0.5);
        if dentro(poligono, cx, cy) && area(&e.caja) <= tope {
            ks.push(k as u32);
        } else if p.escaneada && e.clase == Clase::Imagen && !vacia(&cortar(e.caja, bb)) {
            // Un escaneado: la imagen, recortada a lo rodeado.
            ks.push(k as u32);
            parcial = true;
        }
    }
    let recorte = (p.escaneada || parcial).then(|| poligono.to_vec());
    seleccion(p, pagina, ks, recorte, -1)
}

// ---------------------------------------------------------------------------------------------------------------
// El agrupado

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Modo {
    Formula,
    Grafica,
    Texto,
}

/// Lo que se sabe de cada glifo para agrupar: su tipo, su cuerpo, su línea base y su palabra.
struct Letras {
    tipo: Vec<Letra>,
    /// Por glifo: la palabra (letras de texto seguidas en la misma línea) y cuántas letras tiene.
    palabra: Vec<u32>,
    largo: Vec<u32>,
}

fn letras(p: &Pagina) -> Letras {
    let g = &p.lista.glifos;
    let tipo: Vec<Letra> = g.iter().map(tipo_de_letra).collect();
    // Las palabras: cada letra de texto se une a la siguiente de la lista si va justo detrás en la misma línea (en el
    // orden del contenido, que es casi siempre el de escritura).
    let mut padre: Vec<u32> = (0..g.len() as u32).collect();
    fn raiz(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    for k in 1..g.len() {
        let (a, b) = (&g[k - 1], &g[k]);
        if tipo[k - 1] != Letra::Texto || tipo[k] != Letra::Texto {
            continue;
        }
        let em = a.tam.max(b.tam).max(0.1);
        let mismo_renglon = (a.origen[1] - b.origen[1]).abs() < 0.2 * em;
        let pegada = (b.origen[0] - a.fin[0]).abs() < 0.12 * em;
        if mismo_renglon && pegada {
            let (ra, rb) = (raiz(&mut padre, k as u32 - 1), raiz(&mut padre, k as u32));
            padre[rb as usize] = ra;
        }
    }
    let palabra: Vec<u32> = (0..g.len() as u32).map(|k| raiz(&mut padre, k)).collect();
    let mut cuenta: HashMap<u32, u32> = HashMap::new();
    for &w in &palabra {
        *cuenta.entry(w).or_default() += 1;
    }
    let largo = palabra.iter().map(|w| cuenta[w]).collect();
    Letras { tipo, palabra, largo }
}

fn em_de(p: &Pagina, e: &Elemento) -> f64 {
    p.glifo(e).map(|g| g.tam as f64).filter(|t| *t > 0.1).unwrap_or((e.caja[3] - e.caja[1]).max(1.0))
}

/// Si `b` se une al grupo desde `a`.
fn enlaza(p: &Pagina, l: &Letras, a: &Elemento, b: &Elemento, modo: Modo, k: f64, nivel: i32) -> bool {
    let (hx, hy) = huecos(&a.caja, &b.caja);
    let d = hx.max(hy);
    let diag = (p.ancho * p.ancho + p.alto * p.alto).sqrt();
    match (a.clase, b.clase) {
        (Clase::Glifo, Clase::Glifo) => {
            let (Some(ga), Some(gb)) = (a.glifo, b.glifo) else { return false };
            if ga == gb {
                return true;
            }
            let (ia, ib) = (&p.lista.glifos[ga as usize], &p.lista.glifos[gb as usize]);
            let em = (ia.tam.max(ib.tam) as f64).max(0.5);
            let mismo_renglon = ((ia.origen[1] - ib.origen[1]).abs() as f64) < 0.35 * em;
            if modo == Modo::Texto {
                if mismo_renglon && hx <= 0.6 * em * k && hy <= 0.1 * em {
                    return true;
                }
                // Más amplio: el párrafo (los renglones de arriba y de abajo).
                return nivel >= 2 && hx <= 0.1 * em && hy <= 0.8 * em * (k / 2.2);
            }
            let (ta, tb) = (l.tipo[ga as usize], l.tipo[gb as usize]);
            if tb == Letra::Texto && nivel < 3 {
                // Una palabra larga es texto, no fórmula (sí «sin», «log», «lim», «max»...).
                if l.largo[gb as usize] >= 4 {
                    return false;
                }
                // A una letra de texto solo se llega desde su palabra o pegada a algo de la fórmula (sin espacio
                // de palabra entre medias), o encima/debajo (los índices de un «lim»).
                let misma = l.palabra[ga as usize] == l.palabra[gb as usize];
                let pegada = mismo_renglon && hx <= 0.25 * em * k.min(1.5) && hy == 0.0;
                let apilada = hx == 0.0 && hy <= 0.45 * em * k;
                return misma || (ta != Letra::Texto && (pegada || apilada));
            }
            if ta == Letra::Texto && nivel < 3 && !(mismo_renglon && hx <= 0.25 * em * k.min(1.5) || hx == 0.0 && hy <= 0.45 * em * k) {
                return false;
            }
            d <= 0.45 * em * k
        }
        (Clase::Glifo, _) | (_, Clase::Glifo) => {
            let (g, t) = if a.clase == Clase::Glifo { (a, b) } else { (b, a) };
            if t.clase == Clase::Imagen && nivel < 3 {
                return false;
            }
            if modo == Modo::Texto && nivel < 2 {
                return false;
            }
            let em = em_de(p, g);
            // Un trayecto que no se parece a nada de una fórmula (más de 8 cuerpos de largo) no se une en una fórmula.
            let lado = (t.caja[2] - t.caja[0]).max(t.caja[3] - t.caja[1]);
            if modo == Modo::Formula && lado > 8.0 * em * k {
                return false;
            }
            // Desde una letra de texto (un rótulo) no se salta a otro trayecto lejano.
            let f = if modo == Modo::Grafica { 0.9 } else { 0.45 };
            d <= f * em * k
        }
        (Clase::Imagen, _) | (_, Clase::Imagen) => nivel >= 3 && d <= k * 1.5,
        _ => modo != Modo::Texto && d <= k * 1.5f64.max(0.002 * diag),
    }
}

/// **El agrupado al tocar** (la heurística, propia):
///
/// 1. **La semilla**: lo que pinta de verdad bajo el dedo (forma rasterizada en un cuadradito, no solo la caja), el
///    de más arriba que no sea un fondo (un relleno blanco o algo que ocupa casi toda la página); si nada pinta bajo
///    el dedo, el más pequeño cuya caja lo contiene, y si no, el más cercano a `3·tol`. Una imagen vale de semilla
///    aunque ocupe la página (un escaneado).
/// 2. **El modo**, por la semilla: una letra de matemáticas (por su fuente —CMMI, CMSY, CMEX, MSAM, STIX, Cambria
///    Math, Symbol…— o por su carácter: griego, operadores, flechas), una cifra o un signo, o una letra de texto pegada
///    a ellas → **fórmula**; otra letra → **texto** (el renglón); un trayecto → **gráfica**, salvo que sea pequeño
///    (≤ 40 pt) y tenga letras a medio cuerpo (una barra de fracción, una raíz) → fórmula; una imagen → la imagen.
/// 3. **Crecer** por vecinos (una rejilla de la página), uniendo según el modo:
///    - letra con letra en una fórmula: a ≤ 0,45 cuerpos; una letra de texto solo si su palabra tiene ≤ 3 letras
///      («sin», «log», «lim») y va pegada (≤ 0,25 cuerpos en el renglón, menos que un espacio entre palabras) o
///      apilada; una palabra de 4 letras o más es texto y corta;
///    - letra con trazado: a ≤ 0,45 cuerpos en una fórmula (barras, raíces, paréntesis dibujados, que no pasen de 8
///      cuerpos de largo) y a ≤ 0,9 en una gráfica (rótulos de los ejes y de las marcas);
///    - trazado con trazado (continuidad): a ≤ max(1,5 pt, 0,2 % de la diagonal de la página): ejes, curvas, marcas,
///      rejilla y leyenda que se tocan;
///    - en el modo texto, el renglón (letras a ≤ 0,6 cuerpos en la misma línea base).
///
///    Lo que es un fondo o casi toda la página no une nada (si no, todo sería un grupo).
/// 4. Si una «fórmula» acabó con 3 trazados largos (más de 4 cuerpos), era una gráfica: se repite en ese modo.
/// 5. Se añade lo que quede dentro de la caja del grupo (el fondo blanco de una gráfica, una marca suelta).
///
/// `nivel`: 0 solo el elemento; 1 el grupo; 2 más amplio (distancias ×2,2; en texto, el párrafo); 3 el bloque
/// (×5, y se unen también imágenes y palabras).
pub fn agrupar(p: &Pagina, pagina: usize, x: f64, y: f64, tol: f64, nivel: i32) -> Option<Seleccion> {
    let tol = tol.max(0.5);
    let tocados = en_punto(p, x, y, tol);
    let fondo = |e: &Elemento| (e.grande && e.clase != Clase::Imagen) || e.blanco;
    let semilla = tocados
        .iter()
        .copied()
        .find(|&k| !fondo(&p.elementos[k as usize]))
        .or_else(|| {
            // Bajo el dedo no pinta nada: el más pequeño cuya caja lo contiene.
            p.elementos
                .iter()
                .enumerate()
                .filter(|(_, e)| !fondo(e) && e.caja[0] <= x && x <= e.caja[2] && e.caja[1] <= y && y <= e.caja[3])
                .min_by(|a, b| area(&a.1.caja).total_cmp(&area(&b.1.caja)))
                .map(|(k, _)| k as u32)
        })
        .or_else(|| {
            let q = [x, y, x, y];
            p.elementos
                .iter()
                .enumerate()
                .filter(|(_, e)| !fondo(e))
                .map(|(k, e)| (k, hueco(&e.caja, &q)))
                .filter(|(_, d)| *d <= 3.0 * tol)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(k, _)| k as u32)
        })
        .or_else(|| tocados.first().copied())?;
    let s = &p.elementos[semilla as usize];
    if nivel <= 0 || (s.clase == Clase::Imagen && nivel < 3) {
        // Un elemento solo, o una imagen: entera (con lo que la tapa encima, no).
        let mut ks = vec![semilla];
        // Un glifo de varias órdenes (Type 3, relleno y trazo): todas.
        if let Some(g) = s.glifo {
            ks.extend(p.elementos.iter().enumerate().filter(|(_, e)| e.glifo == Some(g)).map(|(k, _)| k as u32));
        }
        return Some(seleccion(p, pagina, ks, None, nivel.max(0)));
    }
    let l = letras(p);
    let rejilla = Rejilla::nueva(p);
    let modo = match s.clase {
        Clase::Glifo => {
            let g = s.glifo.unwrap_or(0) as usize;
            match l.tipo.get(g) {
                Some(Letra::Mat) | Some(Letra::Neutra) | Some(Letra::Otra) => Modo::Formula,
                _ => {
                    // Una letra de texto: ¿pegada a algo de matemáticas («sin x», «dx»)? Entonces es de una fórmula.
                    let em = em_de(p, s);
                    let mut c = Vec::new();
                    rejilla.cerca(&s.caja, 0.3 * em, &mut c);
                    let junto_a_mat = l.largo[g] <= 3
                        && c.iter().any(|&k| {
                            let e = &p.elementos[k as usize];
                            e.glifo.map(|h| l.tipo[h as usize] == Letra::Mat).unwrap_or(false) && hueco(&e.caja, &s.caja) <= 0.3 * em
                        });
                    if junto_a_mat {
                        Modo::Formula
                    } else {
                        Modo::Texto
                    }
                }
            }
        }
        _ => {
            let lado = (s.caja[2] - s.caja[0]).max(s.caja[3] - s.caja[1]);
            let mut c = Vec::new();
            rejilla.cerca(&s.caja, 6.0, &mut c);
            let letras_cerca = c.iter().any(|&k| {
                let e = &p.elementos[k as usize];
                e.clase == Clase::Glifo && hueco(&e.caja, &s.caja) <= 0.5 * em_de(p, e)
            });
            if lado <= 40.0 && letras_cerca {
                Modo::Formula
            } else {
                Modo::Grafica
            }
        }
    };
    let k = match nivel {
        1 => 1.0,
        2 => 2.2,
        _ => 5.0,
    };
    let crecer = |modo: Modo| -> Vec<u32> {
        let mut en = vec![false; p.elementos.len()];
        en[semilla as usize] = true;
        let mut cola = vec![semilla];
        let mut grupo = vec![semilla];
        let mut cand = Vec::new();
        while let Some(a) = cola.pop() {
            if grupo.len() > 50_000 {
                break;
            }
            let ea = &p.elementos[a as usize];
            let alcance = match ea.clase {
                Clase::Glifo => em_de(p, ea) * 0.9 * k,
                _ => (k * 1.5f64.max(0.002 * (p.ancho + p.alto))).max(0.9 * k * 24.0),
            };
            rejilla.cerca(&ea.caja, alcance, &mut cand);
            for &b in &cand {
                if en[b as usize] {
                    continue;
                }
                let eb = &p.elementos[b as usize];
                if fondo(eb) {
                    continue;
                }
                if enlaza(p, &l, ea, eb, modo, k, nivel) {
                    en[b as usize] = true;
                    cola.push(b);
                    grupo.push(b);
                }
            }
        }
        grupo
    };
    let mut grupo = crecer(modo);
    if modo == Modo::Formula {
        let em = em_de(p, s);
        let largos = grupo
            .iter()
            .filter(|&&g| {
                let e = &p.elementos[g as usize];
                e.clase == Clase::Trazado && (e.caja[2] - e.caja[0]).max(e.caja[3] - e.caja[1]) > 4.0 * em
            })
            .count();
        if largos >= 3 {
            grupo = crecer(Modo::Grafica);
        }
    }
    // Lo que queda dentro de la caja del grupo (no lo grande).
    let mut caja = NINGUNA;
    for &g in &grupo {
        caja = union(caja, &p.elementos[g as usize].caja);
    }
    let mut en: std::collections::HashSet<u32> = grupo.iter().copied().collect();
    let holgura = 0.5;
    let mut c = Vec::new();
    rejilla.cerca(&caja, 0.0, &mut c);
    for &b in &c {
        let e = &p.elementos[b as usize];
        if !en.contains(&b)
            && !e.grande
            && e.caja[0] >= caja[0] - holgura
            && e.caja[1] >= caja[1] - holgura
            && e.caja[2] <= caja[2] + holgura
            && e.caja[3] <= caja[3] + holgura
        {
            en.insert(b);
            grupo.push(b);
        }
    }
    Some(seleccion(p, pagina, grupo, None, nivel))
}

// ---------------------------------------------------------------------------------------------------------------
// Intervenir y exportar

/// Lo que se cambia al exportar.
#[derive(Clone, Debug, Default)]
pub struct Opciones {
    /// Todo de este color (RGB 0–1), con su transparencia. Las fotos no se recolorean (sí las máscaras de esténcil).
    pub color: Option<[f32; 3]>,
    /// Quitar los rellenos blancos (fondos y tapones), que sobre un fondo oscuro serían cuadros blancos.
    pub sin_blanco: bool,
    /// Grosor mínimo de las líneas, en puntos (0: como están).
    pub grosor_min: f64,
    /// Además de los contornos de las letras, su texto (invisible, para buscar y copiar en el SVG y el PDF).
    pub texto: bool,
}

fn recolor(p: &Pintura, o: &Opciones) -> Pintura {
    match (o.color, p) {
        (Some(c), Pintura::Solido(v)) => Pintura::Solido([c[0], c[1], c[2], v[3]]),
        (Some(c), Pintura::Sombreado(_, _, a)) | (Some(c), Pintura::Mosaico(_, _, a)) => Pintura::Solido([c[0], c[1], c[2], *a]),
        _ => p.clone(),
    }
}

fn se_queda(o: &Orden, op: &Opciones, glifo: bool) -> bool {
    match o {
        Orden::Rellenar { pintura: Pintura::Solido(c), .. } if op.sin_blanco && !glifo => !blanco(c),
        Orden::Abrir { .. } | Orden::Cerrar => false,
        _ => true,
    }
}

/// Las órdenes de `ordenes` que existen y pintan, una vez, en orden de pintado.
fn validas(l: &Lista, ordenes: &[u32]) -> Vec<u32> {
    let mut v: Vec<u32> = ordenes.iter().copied().filter(|&o| (o as usize) < l.ordenes.len()).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn es_glifo(l: &Lista, o: u32) -> bool {
    // Los glifos van en orden: búsqueda binaria por `desde`.
    let i = l.glifos.partition_point(|g| g.hasta <= o);
    l.glifos.get(i).map(|g| g.desde <= o && o < g.hasta).unwrap_or(false)
}

/// **Una lista nueva con solo lo elegido** (con las opciones aplicadas y el recorte de la selección como recorte de
/// todo): la misma pintura de la página, para el PNG y para lo que el SVG o el PDF no saben escribir.
fn sublista(l: &Lista, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, op: &Opciones) -> Lista {
    let mut nueva = Lista::default();
    for r in &l.recortes {
        nueva.recortes.push(Recorte { padre: r.padre, forma: r.forma.clone(), ctm: r.ctm, par_impar: r.par_impar, caja: r.caja });
    }
    let raiz = recorte.and_then(|pol| {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(pol[0][0] as f32, pol[0][1] as f32);
        for q in &pol[1..] {
            pb.line_to(q[0] as f32, q[1] as f32);
        }
        pb.close();
        let forma = pb.finish()?;
        let id = nueva.recortes.len() as u32;
        let caja = caja_poligono(pol);
        nueva.recortes.push(Recorte { padre: None, forma: Arc::new(forma), ctm: ID, par_impar: true, caja });
        for r in nueva.recortes.iter_mut().take(id as usize) {
            if r.padre.is_none() {
                r.padre = Some(id);
                r.caja = cortar(r.caja, caja);
            }
        }
        Some(id)
    });
    let cc = |c: &Comun| Comun { recorte: c.recorte.or(raiz), mezcla: c.mezcla, mascara: c.mascara.clone() };
    for o in validas(l, ordenes) {
        let orden = &l.ordenes[o as usize];
        let glifo = es_glifo(l, o);
        if !se_queda(orden, op, glifo) {
            continue;
        }
        let nueva_orden = match orden {
            Orden::Rellenar { forma, ctm, par_impar, pintura, c, caja, glifo } => {
                Orden::Rellenar { forma: forma.clone(), ctm: *ctm, par_impar: *par_impar, pintura: recolor(pintura, op), c: cc(c), caja: *caja, glifo: *glifo }
            }
            Orden::Trazar { forma, ctm, trazo, pintura, c, caja } => {
                let mut t = (**trazo).clone();
                if op.grosor_min > 0.0 {
                    t.ancho = t.ancho.max((op.grosor_min / escala_de(ctm).max(1e-9)) as f32);
                }
                Orden::Trazar { forma: forma.clone(), ctm: *ctm, trazo: Arc::new(t), pintura: recolor(pintura, op), c: cc(c), caja: *caja }
            }
            Orden::Imagen { img, ctm, alfa, color, c, caja } => {
                Orden::Imagen { img: img.clone(), ctm: *ctm, alfa: *alfa, color: color.as_ref().map(|p| recolor(p, op)), c: cc(c), caja: *caja }
            }
            Orden::Sombra { sh, matriz, alfa, c, caja } => match op.color {
                // Recoloreado: el recorte que llena, de ese color.
                Some(col) => {
                    let Some(rid) = c.recorte.or(raiz) else { continue };
                    let r = &nueva.recortes[rid as usize];
                    Orden::Rellenar { forma: r.forma.clone(), ctm: r.ctm, par_impar: r.par_impar, pintura: Pintura::Solido([col[0], col[1], col[2], *alfa]), c: cc(c), caja: *caja, glifo: false }
                }
                None => Orden::Sombra { sh: sh.clone(), matriz: *matriz, alfa: *alfa, c: cc(c), caja: *caja },
            },
            Orden::Abrir { .. } | Orden::Cerrar => continue,
        };
        nueva.ordenes.push(nueva_orden);
    }
    nueva
}

/// La caja de lo que se exporta: la de las órdenes (con el recorte de la selección), con un margen de `margen`.
fn caja_de_seleccion(l: &Lista, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, op: &Opciones, margen: f64) -> Option<[f64; 4]> {
    let mut c = NINGUNA;
    for o in validas(l, ordenes) {
        let orden = &l.ordenes[o as usize];
        if !se_queda(orden, op, es_glifo(l, o)) {
            continue;
        }
        if let Some(k) = orden.caja() {
            let mut k = *k;
            if let Orden::Trazar { ctm, trazo, .. } = orden {
                // Con el grosor mínimo, la línea engorda.
                let m = (op.grosor_min - trazo.ancho as f64 * escala_de(ctm)).max(0.0) * 0.5;
                k = [k[0] - m, k[1] - m, k[2] + m, k[3] + m];
            }
            c = union(c, &k);
        }
    }
    if let Some(r) = recorte {
        c = cortar(c, caja_poligono(r));
    }
    if !(c[2] > c[0] && c[3] > c[1]) || !c.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some([c[0] - margen, c[1] - margen, c[2] + margen, c[3] + margen])
}

/// La caja (en la vista de la página) que ocupa lo exportado: la página del PDF, el `viewBox` del SVG y el PNG.
pub fn caja_exportada(doc: &Documento, pagina: usize, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, op: &Opciones) -> Resultado<[f64; 4]> {
    let l = doc.lista_de_dibujo(pagina)?;
    caja_de_seleccion(&l, ordenes, recorte, op, 0.5).ok_or(Error::Formato("no hay nada elegido".into()))
}

/// **PNG** de lo elegido a `escala` píxeles por punto, con fondo transparente. Devuelve (ancho, alto, PNG).
pub fn png(doc: &Documento, pagina: usize, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, escala: f64, op: &Opciones) -> Resultado<(u32, u32, Vec<u8>)> {
    let (w, h, px) = rgba(doc, pagina, ordenes, recorte, escala, op)?;
    Ok((w, h, codificar_png(w, h, &px, true)))
}

/// Lo elegido pintado en RGBA **premultiplicado** (la caja con un margen de medio punto), a `escala` px/pt.
pub fn rgba(doc: &Documento, pagina: usize, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, escala: f64, op: &Opciones) -> Resultado<(u32, u32, Vec<u8>)> {
    let l = doc.lista_de_dibujo(pagina)?;
    let caja = caja_de_seleccion(&l, ordenes, recorte, op, 0.5).ok_or(Error::Formato("no hay nada elegido".into()))?;
    let sub = sublista(&l, ordenes, recorte, op);
    pintar_lista(doc, &sub, caja, escala)
}

fn pintar_lista(doc: &Documento, sub: &Lista, caja: [f64; 4], escala: f64) -> Resultado<(u32, u32, Vec<u8>)> {
    // Un tope de 64 MP (y 16 384 de lado): a más, se reduce la escala.
    let (cw, ch) = (caja[2] - caja[0], caja[3] - caja[1]);
    let mut s = escala.clamp(0.01, 400.0);
    let tope = 64.0e6;
    if cw * ch * s * s > tope {
        s = (tope / (cw * ch)).sqrt();
    }
    s = s.min(16_384.0 / cw.max(ch));
    let w = ((cw * s).ceil() as u32).max(1);
    let h = ((ch * s).ceil() as u32).max(1);
    let mut p = Pixmap::new(w, h).ok_or(Error::Formato("demasiado grande".into()))?;
    {
        let mut pm = p.as_mut();
        let mut lz = super::pintor::Lienzo::nuevo(doc, [s, 0.0, 0.0, s, -caja[0] * s, -caja[1] * s], w, h, None);
        lz.pintar(sub, &mut pm);
    }
    Ok((w, h, p.take()))
}

// ---- PNG propio (W3C PNG: IHDR, IDAT con zlib, IEND)

fn crc32(datos: &[&[u8]]) -> u32 {
    static TABLA: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLA.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, v) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *v = c;
        }
        t
    });
    let mut c = 0xFFFF_FFFFu32;
    for d in datos {
        for &b in *d {
            c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
    }
    c ^ 0xFFFF_FFFF
}

fn trozo(out: &mut Vec<u8>, tipo: &[u8; 4], datos: &[u8]) {
    out.extend_from_slice(&(datos.len() as u32).to_be_bytes());
    out.extend_from_slice(tipo);
    out.extend_from_slice(datos);
    out.extend_from_slice(&crc32(&[tipo, datos]).to_be_bytes());
}

/// El nivel de Flate de los flujos de contenido del PDF de «Tomar» (vectores y texto): el 3 los deja un 8 % más grandes.
const NIVEL_FLATE: u8 = 6;

/// El nivel de Flate de **los píxeles** (el PNG y las imágenes del PDF), ya con sus filtros de fila. Medido en
/// `docs/compresion.md`: con filtros, el 3 sale más pequeño **y más rápido** que lo de antes (nivel 6 sin filtros) en
/// fotos, capturas, escaneados y texto pintado; el 6 gana otro 1–3 % tardando el doble y el 9, nada o peor (miniz).
const NIVEL_FLATE_PIXELES: u8 = 3;

/// **Los filtros de fila de PNG** (W3C PNG 2.ª ed., §9.2), que son también los predictores PNG de Flate en PDF
/// (`/Predictor 15`, ISO 32000-1 7.4.4.4). `crudo` son filas de `ancho` bytes sin filtrar y `bpp` los bytes por píxel;
/// sale cada fila precedida de su tipo de filtro. **Cuál, por fila**: el que deja **menos valores de byte distintos**
/// (y, a igualdad, la menor suma de los bytes vistos con signo, la heurística de §12.8 de la especificación). Medido en
/// `docs/compresion.md`: la de §12.8 sola empeora lo que tiene mucha transparencia (una gráfica sobre fondo
/// transparente, +43 %); esta queda la mejor o casi en todo lo probado y nunca peor que sin filtro, porque «ninguno»
/// también es candidato. Escrita aquí desde la especificación.
pub fn filtrar_filas_png(crudo: &[u8], ancho: usize, bpp: usize) -> Vec<u8> {
    if ancho == 0 {
        return Vec::new();
    }
    let filas = crudo.len() / ancho;
    let mut out = Vec::with_capacity((ancho + 1) * filas);
    let cero = vec![0u8; ancho];
    let mut cand: [Vec<u8>; 5] = std::array::from_fn(|_| vec![0u8; ancho]);
    let bpp = bpp.clamp(1, ancho);
    for f in 0..filas {
        let x = &crudo[f * ancho..(f + 1) * ancho];
        let arriba = if f > 0 { &crudo[(f - 1) * ancho..f * ancho] } else { &cero[..] };
        // Un bucle sencillo por filtro (el compilador los vectoriza); los `bpp` primeros bytes no tienen vecino a la
        // izquierda (a = c = 0).
        let [ninguno, sub, up, media, pa] = &mut cand;
        ninguno.copy_from_slice(x);
        for i in 0..bpp {
            sub[i] = x[i];
            up[i] = x[i].wrapping_sub(arriba[i]);
            media[i] = x[i].wrapping_sub(arriba[i] >> 1);
            pa[i] = x[i].wrapping_sub(arriba[i]);
        }
        for i in bpp..ancho {
            sub[i] = x[i].wrapping_sub(x[i - bpp]);
        }
        for i in bpp..ancho {
            up[i] = x[i].wrapping_sub(arriba[i]);
        }
        for i in bpp..ancho {
            media[i] = x[i].wrapping_sub(((x[i - bpp] as u16 + arriba[i] as u16) >> 1) as u8);
        }
        for i in bpp..ancho {
            pa[i] = x[i].wrapping_sub(paeth(x[i - bpp], arriba[i], arriba[i - bpp]));
        }
        let mut mejor = (u32::MAX, u64::MAX, 0usize);
        for (k, c) in cand.iter().enumerate() {
            let mut visto = [0u8; 256];
            let mut suma = 0u64;
            for &v in c.iter() {
                visto[v as usize] = 1;
                suma += (v as i8).unsigned_abs() as u64;
            }
            let distintos = visto.iter().map(|&v| v as u32).sum::<u32>();
            if (distintos, suma) < (mejor.0, mejor.1) {
                mejor = (distintos, suma, k);
            }
        }
        out.push(mejor.2 as u8);
        out.extend_from_slice(&cand[mejor.2]);
    }
    out
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Un PNG de 8 bits de `w`×`h` desde RGBA (premultiplicado si `premult`). Sin alfa si todo es opaco y en gris si todo
/// es gris (un tercio de los bytes que filtrar y comprimir); cada fila, con su filtro ([`filtrar_filas_png`]).
pub fn codificar_png(w: u32, h: u32, px: &[u8], premult: bool) -> Vec<u8> {
    let opaco = px.chunks_exact(4).all(|p| p[3] == 255);
    let des = |v: u8, a: u32| if premult && a > 0 && a < 255 { ((v as u32 * 255 + a / 2) / a).min(255) as u8 } else { v };
    // El gris se mira ya sin premultiplicar: lo que va al archivo.
    let gris = px.chunks_exact(4).all(|p| {
        let a = p[3] as u32;
        let (r, g, b) = (des(p[0], a), des(p[1], a), des(p[2], a));
        r == g && g == b
    });
    let n = match (gris, opaco) {
        (true, true) => 1,
        (true, false) => 2,
        (false, true) => 3,
        (false, false) => 4,
    };
    let mut crudo = Vec::with_capacity(w as usize * n * h as usize);
    for fila in px.chunks_exact(w as usize * 4).take(h as usize) {
        for p in fila.chunks_exact(4) {
            let a = p[3] as u32;
            let (r, g, b) = (des(p[0], a), des(p[1], a), des(p[2], a));
            if gris {
                crudo.push(r);
            } else {
                crudo.extend_from_slice(&[r, g, b]);
            }
            if !opaco {
                crudo.push(p[3]);
            }
        }
    }
    let filtrado = filtrar_filas_png(&crudo, w as usize * n, n);
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&filtrado, NIVEL_FLATE_PIXELES);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    let tipo = match n {
        1 => 0,
        2 => 4,
        3 => 2,
        _ => 6,
    };
    ihdr.extend_from_slice(&[8, tipo, 0, 0, 0]);
    trozo(&mut out, b"IHDR", &ihdr);
    trozo(&mut out, b"IDAT", &z);
    trozo(&mut out, b"IEND", &[]);
    out
}

// ---- La imagen original

/// La imagen de la orden `orden` **a su resolución original**: el JPEG tal cual si lo es (en gris o RGB), y si no un
/// PNG de lo decodificado (con su transparencia). Devuelve (bytes, tipo MIME, ancho, alto).
pub fn original(doc: &Documento, pagina: usize, orden: u32) -> Resultado<(Vec<u8>, &'static str, u32, u32)> {
    let l = doc.lista_de_dibujo(pagina)?;
    let Some(Orden::Imagen { img, color, .. }) = l.ordenes.get(orden as usize) else {
        return Err(Error::Formato("no es una imagen".into()));
    };
    let d = &img.flujo.dicc;
    let w = d.get(b"Width").or_else(|| d.get(b"W")).and_then(|o| doc.resolver(o).como_num()).unwrap_or(0.0) as u32;
    let h = d.get(b"Height").or_else(|| d.get(b"H")).and_then(|o| doc.resolver(o).como_num()).unwrap_or(0.0) as u32;
    let sin_mascaras = !(d.contiene(b"SMask") || d.contiene(b"Mask") || d.contiene(b"Decode") || d.contiene(b"D"));
    let espacio_simple = matches!(img.espacio.as_deref(), Some(super::color::Espacio::Gris) | Some(super::color::Espacio::Rgb));
    if !img.esténcil && sin_mascaras && espacio_simple {
        if let Ok(dec) = doc.datos_flujo(&img.flujo) {
            if dec.crudo.as_deref() == Some("DCTDecode") && dec.datos.starts_with(&[0xFF, 0xD8]) {
                return Ok((dec.datos, "image/jpeg", w, h));
            }
        }
    }
    let mut av = 0;
    let mut p = super::imagen::decodificar(doc, &img.flujo, img.espacio.as_deref(), img.esténcil, &mut av).ok_or(Error::Formato("no se pudo decodificar la imagen".into()))?;
    if img.esténcil {
        // Un esténcil: del color con que se pinta.
        let c = color.as_ref().and_then(solido).unwrap_or([0.0, 0.0, 0.0, 1.0]);
        for px in p.data_mut().chunks_exact_mut(4) {
            let a = px[3] as f32 / 255.0;
            px[0] = (c[0] * a * 255.0).round() as u8;
            px[1] = (c[1] * a * 255.0).round() as u8;
            px[2] = (c[2] * a * 255.0).round() as u8;
        }
    }
    let (pw, ph) = (p.width(), p.height());
    Ok((codificar_png(pw, ph, p.data(), true), "image/png", pw, ph))
}

// ---- El texto

/// **El texto de lo elegido en orden de lectura**: las letras por renglones (las que comparten línea base, de arriba
/// abajo), cada renglón de izquierda a derecha, con un espacio donde el hueco pasa de 0,25 cuerpos. Sin letras con
/// texto (un escaneado), las palabras de la capa de texto (o de OCR) de la página cuyo centro cae dentro.
pub fn texto(doc: &Documento, pagina: usize, ordenes: &[u32], recorte: Option<&[[f64; 2]]>) -> Resultado<String> {
    let l = doc.lista_de_dibujo(pagina)?;
    let v = validas(&l, ordenes);
    let mut gs: Vec<&InfoGlifo> = Vec::new();
    let mut k = 0usize;
    for g in &l.glifos {
        while k < v.len() && v[k] < g.desde {
            k += 1;
        }
        if k < v.len() && v[k] < g.hasta && g.texto.is_some() {
            if let Some(r) = recorte {
                if !dentro(r, g.origen[0] as f64, g.origen[1] as f64 - 0.3 * g.tam as f64) {
                    continue;
                }
            }
            gs.push(g);
        }
    }
    if gs.is_empty() {
        let caja = caja_de_seleccion(&l, ordenes, recorte, &Opciones::default(), 0.0);
        let Some(c) = caja else { return Ok(String::new()) };
        let t = doc.texto_de_pagina(pagina)?;
        let mut out = String::new();
        for ln in &t.lineas {
            let mut renglon = Vec::new();
            for p in &ln.palabras {
                let (cx, cy) = ((p.caja[0] + p.caja[2]) * 0.5, (p.caja[1] + p.caja[3]) * 0.5);
                if cx >= c[0] && cx <= c[2] && cy >= c[1] && cy <= c[3] && recorte.map(|r| dentro(r, cx, cy)).unwrap_or(true) {
                    renglon.push(p.texto.as_str());
                }
            }
            if !renglon.is_empty() {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&renglon.join(" "));
            }
        }
        return Ok(out);
    }
    Ok(ordenar_texto(&gs))
}

fn ordenar_texto(gs: &[&InfoGlifo]) -> String {
    // Renglones: por la línea base, con una tolerancia de medio cuerpo (los índices y exponentes se quedan en el suyo
    // si están a más; en una fórmula apilada salen como renglones aparte, de arriba abajo).
    let mut orden: Vec<&InfoGlifo> = gs.to_vec();
    orden.sort_by(|a, b| a.origen[1].total_cmp(&b.origen[1]));
    let mut renglones: Vec<(f32, f32, Vec<&InfoGlifo>)> = Vec::new();
    for g in orden {
        let tam = g.tam.max(0.5);
        match renglones.last_mut() {
            Some((base, t, v)) if (g.origen[1] - *base).abs() <= 0.5 * t.max(tam) => {
                v.push(g);
                *t = t.max(tam);
            }
            _ => renglones.push((g.origen[1], tam, vec![g])),
        }
    }
    let mut out = String::new();
    for (i, (_, _, mut v)) in renglones.into_iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        v.sort_by(|a, b| a.origen[0].total_cmp(&b.origen[0]));
        let mut fin_ant: Option<f32> = None;
        for g in v {
            if let Some(f) = fin_ant {
                if g.origen[0] - f > 0.25 * g.tam.max(0.5) && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            if let Some(t) = &g.texto {
                out.push_str(t);
            }
            fin_ant = Some(g.fin[0].max(g.origen[0]));
        }
    }
    out
}

// ---- Escribir trayectos

fn n(v: f64, o: &mut String) {
    if !v.is_finite() {
        o.push('0');
        return;
    }
    let r = (v * 10_000.0).round() / 10_000.0;
    if r == r.trunc() && r.abs() < 1e15 {
        let _ = write!(o, "{}", r as i64);
    } else {
        let s = format!("{r:.4}");
        o.push_str(s.trim_end_matches('0').trim_end_matches('.'));
    }
}

/// Más decimales, para las matrices (una letra va en unidades de 1/1000 de cuerpo).
fn nm(v: f64, o: &mut String) {
    if !v.is_finite() {
        o.push('0');
        return;
    }
    let s = format!("{:.7}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    o.push_str(if s == "-0" { "0" } else { s });
}

fn matriz_txt(m: &M, sep: char, o: &mut String) {
    for (i, v) in m.iter().enumerate() {
        if i > 0 {
            o.push(sep);
        }
        nm(*v, o);
    }
}

/// El trayecto como `d` de SVG (M L Q C Z).
fn d_svg(p: &Path, o: &mut String) {
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(a) => {
                o.push('M');
                n(a.x as f64, o);
                o.push(' ');
                n(a.y as f64, o);
            }
            PathSegment::LineTo(a) => {
                o.push('L');
                n(a.x as f64, o);
                o.push(' ');
                n(a.y as f64, o);
            }
            PathSegment::QuadTo(a, b) => {
                o.push('Q');
                for (i, q) in [a, b].iter().enumerate() {
                    if i > 0 {
                        o.push(' ');
                    }
                    n(q.x as f64, o);
                    o.push(' ');
                    n(q.y as f64, o);
                }
            }
            PathSegment::CubicTo(a, b, c) => {
                o.push('C');
                for (i, q) in [a, b, c].iter().enumerate() {
                    if i > 0 {
                        o.push(' ');
                    }
                    n(q.x as f64, o);
                    o.push(' ');
                    n(q.y as f64, o);
                }
            }
            PathSegment::Close => o.push('Z'),
        }
    }
}

/// El trayecto en operadores de PDF (m l c h), con las cuadráticas pasadas a cúbicas (exacto).
fn d_pdf(p: &Path, o: &mut String) {
    let (mut cx, mut cy) = (0.0f64, 0.0f64);
    let (mut ix, mut iy) = (0.0f64, 0.0f64);
    let par = |x: f64, y: f64, o: &mut String| {
        n(x, o);
        o.push(' ');
        n(y, o);
        o.push(' ');
    };
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(a) => {
                par(a.x as f64, a.y as f64, o);
                o.push_str("m\n");
                (cx, cy) = (a.x as f64, a.y as f64);
                (ix, iy) = (cx, cy);
            }
            PathSegment::LineTo(a) => {
                par(a.x as f64, a.y as f64, o);
                o.push_str("l\n");
                (cx, cy) = (a.x as f64, a.y as f64);
            }
            PathSegment::QuadTo(q, a) => {
                let (qx, qy, ax, ay) = (q.x as f64, q.y as f64, a.x as f64, a.y as f64);
                par(cx + 2.0 / 3.0 * (qx - cx), cy + 2.0 / 3.0 * (qy - cy), o);
                par(ax + 2.0 / 3.0 * (qx - ax), ay + 2.0 / 3.0 * (qy - ay), o);
                par(ax, ay, o);
                o.push_str("c\n");
                (cx, cy) = (ax, ay);
            }
            PathSegment::CubicTo(a, b, c) => {
                par(a.x as f64, a.y as f64, o);
                par(b.x as f64, b.y as f64, o);
                par(c.x as f64, c.y as f64, o);
                o.push_str("c\n");
                (cx, cy) = (c.x as f64, c.y as f64);
            }
            PathSegment::Close => {
                o.push_str("h\n");
                (cx, cy) = (ix, iy);
            }
        }
    }
}

fn hex(c: &[f32; 4]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

/// La caja sin recortar de una orden (para saber si su recorte rectangular la deja entera).
fn caja_sin_recorte(o: &Orden) -> Option<[f64; 4]> {
    match o {
        Orden::Rellenar { forma, ctm, .. } => {
            let b = forma.bounds();
            Some(caja_de([b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64], ctm))
        }
        Orden::Trazar { forma, ctm, trazo, .. } => {
            let b = forma.bounds();
            let c = caja_de([b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64], ctm);
            let m = (trazo.ancho as f64 * escala_de(ctm)).max(1.0) * trazo.inglete.max(1.0) as f64 * 0.5 + 0.5;
            Some([c[0] - m, c[1] - m, c[2] + m, c[3] + m])
        }
        Orden::Imagen { ctm, .. } => Some(caja_de([0.0, 0.0, 1.0, 1.0], ctm)),
        _ => None,
    }
}

/// Si el recorte es un rectángulo derecho en la vista; devuelve su caja.
fn rect_derecho(r: &Recorte) -> Option<[f64; 4]> {
    let mut pts = Vec::new();
    for s in r.forma.segments() {
        match s {
            PathSegment::MoveTo(a) | PathSegment::LineTo(a) => pts.push(aplicar(&r.ctm, a.x as f64, a.y as f64)),
            PathSegment::Close => {}
            _ => return None,
        }
        if pts.len() > 6 {
            return None;
        }
    }
    let b = pts.iter().fold(NINGUNA, |c, p| [c[0].min(p.0), c[1].min(p.1), c[2].max(p.0), c[3].max(p.1)]);
    let borde = |p: &(f64, f64)| ((p.0 - b[0]).abs() < 0.01 || (p.0 - b[2]).abs() < 0.01) && ((p.1 - b[1]).abs() < 0.01 || (p.1 - b[3]).abs() < 0.01);
    (pts.len() >= 4 && pts.iter().all(borde)).then_some(b)
}

/// Los recortes que de verdad recortan a una orden, del de fuera al de dentro (un rectángulo que la deja entera, no).
fn cadena_de_recortes(l: &Lista, o: &Orden, c: &Comun) -> Vec<u32> {
    let sin = caja_sin_recorte(o);
    let mut v = Vec::new();
    let mut r = c.recorte;
    let mut vueltas = 0;
    while let Some(id) = r {
        vueltas += 1;
        if vueltas > 256 {
            break;
        }
        let Some(rec) = l.recortes.get(id as usize) else { break };
        let sobra = match (sin, rect_derecho(rec)) {
            (Some(s), Some(b)) => s[0] >= b[0] - 0.01 && s[1] >= b[1] - 0.01 && s[2] <= b[2] + 0.01 && s[3] <= b[3] + 0.01,
            _ => false,
        };
        if !sobra {
            v.push(id);
        }
        r = rec.padre;
    }
    v.reverse();
    v
}

fn comun(o: &Orden) -> Option<&Comun> {
    match o {
        Orden::Rellenar { c, .. } | Orden::Trazar { c, .. } | Orden::Imagen { c, .. } | Orden::Sombra { c, .. } => Some(c),
        _ => None,
    }
}

/// Lo que el SVG o el PDF no escriben en vectores (un sombreado, un patrón, algo con máscara suave): pintado aparte a
/// 4 px/pt (como mucho 4 MP) y puesto como imagen en su caja.
fn rasterizar_orden(doc: &Documento, l: &Lista, o: u32, op: &Opciones) -> Option<([f64; 4], u32, u32, Vec<u8>)> {
    let caja = l.ordenes.get(o as usize)?.caja().copied()?;
    let caja = [caja[0] - 0.5, caja[1] - 0.5, caja[2] + 0.5, caja[3] + 0.5];
    let a = area(&caja).max(1e-6);
    let s = 4.0f64.min((4.0e6 / a).sqrt());
    let sub = sublista(l, &[o], None, op);
    let (w, h, px) = pintar_lista(doc, &sub, caja, s).ok()?;
    let cw = w as f64 / s;
    let ch = h as f64 / s;
    Some(([caja[0], caja[1], caja[0] + cw, caja[1] + ch], w, h, px))
}

/// Si una orden se escribe en vectores (pintura lisa, sin máscara suave).
fn vectorial(o: &Orden, op: &Opciones) -> bool {
    match o {
        Orden::Rellenar { pintura, c, .. } | Orden::Trazar { pintura, c, .. } => {
            c.mascara.is_none() && (matches!(pintura, Pintura::Solido(_)) || op.color.is_some())
        }
        Orden::Imagen { c, .. } => c.mascara.is_none(),
        Orden::Sombra { .. } => op.color.is_some(),
        _ => false,
    }
}

/// Una imagen para incrustar: ancho, alto, RGBA premultiplicado (vacío si va el JPEG) y el JPEG tal cual, si lo es.
type Incrustada = (u32, u32, Vec<u8>, Option<Vec<u8>>);

/// La imagen de una orden `Imagen` para incrustar.
fn imagen_para_incrustar(doc: &Documento, l: &Lista, o: u32, op: &Opciones) -> Option<Incrustada> {
    let Some(Orden::Imagen { img, color, .. }) = l.ordenes.get(o as usize) else { return None };
    let d = &img.flujo.dicc;
    let sin_mascaras = !(d.contiene(b"SMask") || d.contiene(b"Mask") || d.contiene(b"Decode") || d.contiene(b"D"));
    let espacio_simple = matches!(img.espacio.as_deref(), Some(super::color::Espacio::Gris) | Some(super::color::Espacio::Rgb));
    if !img.esténcil && sin_mascaras && espacio_simple {
        if let Ok(dec) = doc.datos_flujo(&img.flujo) {
            if dec.crudo.as_deref() == Some("DCTDecode") && dec.datos.starts_with(&[0xFF, 0xD8]) {
                let w = d.get(b"Width").or_else(|| d.get(b"W")).and_then(|x| doc.resolver(x).como_num()).unwrap_or(1.0) as u32;
                let h = d.get(b"Height").or_else(|| d.get(b"H")).and_then(|x| doc.resolver(x).como_num()).unwrap_or(1.0) as u32;
                return Some((w, h, Vec::new(), Some(dec.datos)));
            }
        }
    }
    let mut av = 0;
    let mut p = super::imagen::decodificar(doc, &img.flujo, img.espacio.as_deref(), img.esténcil, &mut av)?;
    if img.esténcil {
        let c = color.as_ref().map(|p| recolor(p, op)).as_ref().and_then(solido).unwrap_or([0.0, 0.0, 0.0, 1.0]);
        for px in p.data_mut().chunks_exact_mut(4) {
            let a = px[3] as f32 / 255.0 * c[3];
            px[3] = (a * 255.0).round() as u8;
            px[0] = (c[0] * a * 255.0).round() as u8;
            px[1] = (c[1] * a * 255.0).round() as u8;
            px[2] = (c[2] * a * 255.0).round() as u8;
        }
    }
    Some((p.width(), p.height(), p.take(), None))
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(v >> 18) as usize & 63] as char);
        o.push(T[(v >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(v >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[v as usize & 63] as char } else { '=' });
    }
    o
}

fn xml(s: &str, o: &mut String) {
    for c in s.chars() {
        match c {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
}

fn cap_txt(c: tiny_skia::LineCap) -> (&'static str, i32) {
    match c {
        tiny_skia::LineCap::Butt => ("butt", 0),
        tiny_skia::LineCap::Round => ("round", 1),
        tiny_skia::LineCap::Square => ("square", 2),
    }
}

fn join_txt(j: tiny_skia::LineJoin) -> (&'static str, i32) {
    match j {
        tiny_skia::LineJoin::Miter | tiny_skia::LineJoin::MiterClip => ("miter", 0),
        tiny_skia::LineJoin::Round => ("round", 1),
        tiny_skia::LineJoin::Bevel => ("bevel", 2),
    }
}

/// El grosor que se escribe de un trazo (en su espacio): con el mínimo pedido; una línea de grosor 0 (la más fina del
/// aparato) pasa a 0,3 pt en el SVG, que no sabe de «lo más fino».
fn ancho_trazo(t: &Trazo, ctm: &M, op: &Opciones, svg: bool) -> f64 {
    let esc = escala_de(ctm).max(1e-9);
    let mut w = t.ancho as f64;
    if op.grosor_min > 0.0 {
        w = w.max(op.grosor_min / esc);
    }
    if svg && w * esc < 1e-6 {
        w = 0.3 / esc;
    }
    w
}

// ---------------------------------------------------------------------------------------------------------------
// SVG

/// **El SVG propio de lo elegido** (SVG 1.1, el subconjunto que la app sabe pintar en vectores: `path` con
/// `transform="matrix(…)"`, relleno o trazo lisos, `clipPath` anidados con `clip-path` e `image` en `data:`). La
/// unidad es el punto; el `viewBox` es la caja de lo elegido en la vista de la página (con medio punto de margen).
pub fn svg(doc: &Documento, pagina: usize, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, op: &Opciones) -> Resultado<String> {
    let l = doc.lista_de_dibujo(pagina)?;
    let caja = caja_de_seleccion(&l, ordenes, recorte, op, 0.5).ok_or(Error::Formato("no hay nada elegido".into()))?;
    let (w, h) = (caja[2] - caja[0], caja[3] - caja[1]);
    let mut defs = String::new();
    let mut cuerpo = String::new();
    let mut ids: HashMap<Vec<u32>, String> = HashMap::new();
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" version=\"1.1\" data-pindesk=\"tomar-1\" width=\"");
    n(w, &mut s);
    s.push_str("pt\" height=\"");
    n(h, &mut s);
    s.push_str("pt\" viewBox=\"");
    for (i, v) in [caja[0], caja[1], w, h].iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        n(*v, &mut s);
    }
    s.push_str("\">\n");
    if let Some(r) = recorte {
        defs.push_str("<clipPath id=\"sel\" clipPathUnits=\"userSpaceOnUse\"><path clip-rule=\"evenodd\" d=\"");
        for (i, q) in r.iter().enumerate() {
            defs.push(if i == 0 { 'M' } else { 'L' });
            n(q[0], &mut defs);
            defs.push(' ');
            n(q[1], &mut defs);
        }
        defs.push_str("Z\"/></clipPath>\n");
        cuerpo.push_str("<g clip-path=\"url(#sel)\">\n");
    }
    let mut clip_de = |cadena: &[u32], defs: &mut String| -> Option<String> {
        if cadena.is_empty() {
            return None;
        }
        let mut padre: Option<String> = None;
        for k in 1..=cadena.len() {
            let clave = cadena[..k].to_vec();
            if let Some(id) = ids.get(&clave) {
                padre = Some(id.clone());
                continue;
            }
            let id = format!("c{}", ids.len());
            let r = &l.recortes[cadena[k - 1] as usize];
            let _ = write!(defs, "<clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\"");
            if let Some(p) = &padre {
                let _ = write!(defs, " clip-path=\"url(#{p})\"");
            }
            defs.push_str("><path");
            if r.par_impar {
                defs.push_str(" clip-rule=\"evenodd\"");
            }
            defs.push_str(" transform=\"matrix(");
            matriz_txt(&r.ctm, ' ', defs);
            defs.push_str(")\" d=\"");
            d_svg(&r.forma, defs);
            defs.push_str("\"/></clipPath>\n");
            ids.insert(clave, id.clone());
            padre = Some(id);
        }
        padre
    };
    for o in validas(&l, ordenes) {
        let orden = &l.ordenes[o as usize];
        let glifo = es_glifo(&l, o);
        if !se_queda(orden, op, glifo) {
            continue;
        }
        let Some(c) = comun(orden) else { continue };
        if !vectorial(orden, op) {
            if let Some((k, pw, ph, px)) = rasterizar_orden(doc, &l, o, op) {
                let png = codificar_png(pw, ph, &px, true);
                cuerpo.push_str("<image preserveAspectRatio=\"none\" x=\"");
                n(k[0], &mut cuerpo);
                cuerpo.push_str("\" y=\"");
                n(k[1], &mut cuerpo);
                cuerpo.push_str("\" width=\"");
                n(k[2] - k[0], &mut cuerpo);
                cuerpo.push_str("\" height=\"");
                n(k[3] - k[1], &mut cuerpo);
                let b = base64(&png);
                let _ = writeln!(cuerpo, "\" xlink:href=\"data:image/png;base64,{b}\" href=\"data:image/png;base64,{b}\"/>");
            }
            continue;
        }
        let cadena = cadena_de_recortes(&l, orden, c);
        let clip = clip_de(&cadena, &mut defs);
        let clip_attr = clip.map(|id| format!(" clip-path=\"url(#{id})\"")).unwrap_or_default();
        match orden {
            Orden::Rellenar { forma, ctm, par_impar, pintura, .. } => {
                let col = solido(&recolor(pintura, op)).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                let _ = write!(cuerpo, "<path{clip_attr} fill=\"{}\"", hex(&col));
                if col[3] < 0.999 {
                    cuerpo.push_str(" fill-opacity=\"");
                    n(col[3] as f64, &mut cuerpo);
                    cuerpo.push('"');
                }
                if *par_impar {
                    cuerpo.push_str(" fill-rule=\"evenodd\"");
                }
                cuerpo.push_str(" transform=\"matrix(");
                matriz_txt(ctm, ' ', &mut cuerpo);
                cuerpo.push_str(")\" d=\"");
                d_svg(forma, &mut cuerpo);
                cuerpo.push_str("\"/>\n");
            }
            Orden::Trazar { forma, ctm, trazo, pintura, .. } => {
                let col = solido(&recolor(pintura, op)).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                let _ = write!(cuerpo, "<path{clip_attr} fill=\"none\" stroke=\"{}\"", hex(&col));
                if col[3] < 0.999 {
                    cuerpo.push_str(" stroke-opacity=\"");
                    n(col[3] as f64, &mut cuerpo);
                    cuerpo.push('"');
                }
                cuerpo.push_str(" stroke-width=\"");
                nm(ancho_trazo(trazo, ctm, op, true), &mut cuerpo);
                let _ = write!(cuerpo, "\" stroke-linecap=\"{}\" stroke-linejoin=\"{}\" stroke-miterlimit=\"", cap_txt(trazo.cap).0, join_txt(trazo.join).0);
                n(trazo.inglete as f64, &mut cuerpo);
                cuerpo.push('"');
                if let Some((g, fase)) = &trazo.guiones {
                    if !g.is_empty() && g.iter().any(|v| *v > 0.0) {
                        cuerpo.push_str(" stroke-dasharray=\"");
                        for (i, v) in g.iter().enumerate() {
                            if i > 0 {
                                cuerpo.push(' ');
                            }
                            nm(*v as f64, &mut cuerpo);
                        }
                        cuerpo.push_str("\" stroke-dashoffset=\"");
                        nm(*fase as f64, &mut cuerpo);
                        cuerpo.push('"');
                    }
                }
                cuerpo.push_str(" transform=\"matrix(");
                matriz_txt(ctm, ' ', &mut cuerpo);
                cuerpo.push_str(")\" d=\"");
                d_svg(forma, &mut cuerpo);
                cuerpo.push_str("\"/>\n");
            }
            Orden::Imagen { ctm, alfa, color, .. } => {
                let Some((iw, ih, px, jpeg)) = imagen_para_incrustar(doc, &l, o, op) else { continue };
                let (mime, datos) = match jpeg {
                    Some(j) => ("image/jpeg", j),
                    None => ("image/png", codificar_png(iw, ih, &px, true)),
                };
                // La imagen ocupa el cuadrado unidad con su primera fila arriba (y = 1 en su espacio).
                let m = mul(&[1.0, 0.0, 0.0, -1.0, 0.0, 1.0], ctm);
                let _ = write!(cuerpo, "<image{clip_attr} preserveAspectRatio=\"none\" width=\"1\" height=\"1\"");
                if color.is_none() && *alfa < 0.999 {
                    cuerpo.push_str(" opacity=\"");
                    n(*alfa as f64, &mut cuerpo);
                    cuerpo.push('"');
                }
                cuerpo.push_str(" transform=\"matrix(");
                matriz_txt(&m, ' ', &mut cuerpo);
                let b = base64(&datos);
                let _ = writeln!(cuerpo, ")\" xlink:href=\"data:{mime};base64,{b}\" href=\"data:{mime};base64,{b}\"/>");
            }
            Orden::Sombra { alfa, .. } => {
                // Recoloreado: el recorte que llena, de ese color (sin recorte no hay forma: se salta).
                let Some(col) = op.color else { continue };
                let Some(&ultimo) = cadena.last() else { continue };
                let r = &l.recortes[ultimo as usize];
                let _ = write!(cuerpo, "<path fill=\"{}\"", hex(&[col[0], col[1], col[2], 1.0]));
                if *alfa < 0.999 {
                    cuerpo.push_str(" fill-opacity=\"");
                    n(*alfa as f64, &mut cuerpo);
                    cuerpo.push('"');
                }
                cuerpo.push_str(" transform=\"matrix(");
                matriz_txt(&r.ctm, ' ', &mut cuerpo);
                cuerpo.push_str(")\" d=\"");
                d_svg(&r.forma, &mut cuerpo);
                cuerpo.push_str("\"/>\n");
            }
            _ => {}
        }
    }
    if op.texto {
        // El texto, invisible, sobre sus letras (para buscar y copiar en un visor de SVG).
        let v = validas(&l, ordenes);
        cuerpo.push_str("<g fill-opacity=\"0\" font-family=\"sans-serif\">\n");
        for g in &l.glifos {
            let Some(t) = &g.texto else { continue };
            if v.binary_search(&g.desde).is_err() {
                continue;
            }
            cuerpo.push_str("<text x=\"");
            n(g.origen[0] as f64, &mut cuerpo);
            cuerpo.push_str("\" y=\"");
            n(g.origen[1] as f64, &mut cuerpo);
            cuerpo.push_str("\" font-size=\"");
            n(g.tam as f64, &mut cuerpo);
            cuerpo.push_str("\">");
            xml(t, &mut cuerpo);
            cuerpo.push_str("</text>\n");
        }
        cuerpo.push_str("</g>\n");
    }
    if recorte.is_some() {
        cuerpo.push_str("</g>\n");
    }
    if !defs.is_empty() {
        s.push_str("<defs>\n");
        s.push_str(&defs);
        s.push_str("</defs>\n");
    }
    s.push_str(&cuerpo);
    s.push_str("</svg>\n");
    Ok(s)
}

// ---------------------------------------------------------------------------------------------------------------
// PDF de una página

struct EscritorPdf {
    objetos: Vec<Vec<u8>>,
}

impl EscritorPdf {
    fn reservar(&mut self) -> usize {
        self.objetos.push(Vec::new());
        self.objetos.len()
    }
    fn poner(&mut self, num: usize, cuerpo: Vec<u8>) {
        self.objetos[num - 1] = cuerpo;
    }
    fn flujo(&mut self, dicc: &str, datos: &[u8]) -> usize {
        let z = miniz_oxide::deflate::compress_to_vec_zlib(datos, NIVEL_FLATE);
        self.crudo(&format!("{dicc}/Filter/FlateDecode"), &z)
    }
    /// Una imagen de `w` columnas y `colores` componentes de 8 bits con Flate y los predictores PNG (`/Predictor 15`):
    /// lo mismo que un PNG por dentro, que entiende cualquier lector de PDF desde la 1.2.
    fn flujo_imagen(&mut self, dicc: &str, datos: &[u8], w: u32, colores: usize) -> usize {
        let filtrado = filtrar_filas_png(datos, w as usize * colores, colores);
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&filtrado, NIVEL_FLATE_PIXELES);
        self.crudo(&format!("{dicc}/Filter/FlateDecode/DecodeParms<</Predictor 15/Colors {colores}/BitsPerComponent 8/Columns {w}>>"), &z)
    }
    fn crudo(&mut self, dicc: &str, datos: &[u8]) -> usize {
        let mut b = format!("<<{dicc}/Length {}>>\nstream\n", datos.len()).into_bytes();
        b.extend_from_slice(datos);
        b.extend_from_slice(b"\nendstream");
        let k = self.reservar();
        self.poner(k, b);
        k
    }
    fn terminar(self, raiz: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut ofs = Vec::new();
        for (i, o) in self.objetos.iter().enumerate() {
            ofs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let x = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", self.objetos.len() + 1).as_bytes());
        for o in ofs {
            out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<</Size {}/Root {raiz} 0 R>>\nstartxref\n{x}\n%%EOF\n", self.objetos.len() + 1).as_bytes());
        out
    }
}

fn winansi(c: char) -> u8 {
    let u = c as u32;
    match u {
        0x20..=0x7E | 0xA0..=0xFF => u as u8,
        0x20AC => 0x80,
        0x2013 => 0x96,
        0x2014 => 0x97,
        0x2018 => 0x91,
        0x2019 => 0x92,
        0x201C => 0x93,
        0x201D => 0x94,
        0x2022 => 0x95,
        0x2026 => 0x85,
        _ => b'?',
    }
}

/// **Un PDF de una página con solo lo elegido**: la página mide la caja de lo elegido (con medio punto de margen) y
/// cada cosa va con su matriz, su pintura, su grosor y sus recortes, en vectores; las letras, como sus contornos (lo
/// que se ve es exactamente lo de la página aunque no se tenga la fuente) y, con `op.texto`, además su texto
/// invisible (modo 3) en Helvetica para buscar y copiar. Las imágenes, a su resolución.
pub fn pdf(doc: &Documento, pagina: usize, ordenes: &[u32], recorte: Option<&[[f64; 2]]>, op: &Opciones) -> Resultado<Vec<u8>> {
    let l = doc.lista_de_dibujo(pagina)?;
    let caja = caja_de_seleccion(&l, ordenes, recorte, op, 0.5).ok_or(Error::Formato("no hay nada elegido".into()))?;
    let (w, h) = (caja[2] - caja[0], caja[3] - caja[1]);
    let mut pdf = EscritorPdf { objetos: Vec::new() };
    let catalogo = pdf.reservar();
    let paginas = pdf.reservar();
    let hoja = pdf.reservar();
    let mut c = String::new();
    // De la vista (y hacia abajo, desde la esquina de la caja) al espacio del PDF (y hacia arriba).
    c.push_str("1 0 0 -1 ");
    n(-caja[0], &mut c);
    c.push(' ');
    n(caja[3], &mut c);
    c.push_str(" cm\n");
    if let Some(r) = recorte {
        for (i, q) in r.iter().enumerate() {
            n(q[0], &mut c);
            c.push(' ');
            n(q[1], &mut c);
            c.push_str(if i == 0 { " m\n" } else { " l\n" });
        }
        c.push_str("h W* n\n");
    }
    let mut estados: Vec<(f32, bool)> = Vec::new();
    let mut gs = |a: f32, trazo: bool, c: &mut String| {
        if a >= 0.999 {
            return;
        }
        let k = estados.iter().position(|e| (e.0 - a).abs() < 1e-4 && e.1 == trazo).unwrap_or_else(|| {
            estados.push((a, trazo));
            estados.len() - 1
        });
        let _ = writeln!(c, "/G{k} gs");
    };
    let mut imagenes: Vec<usize> = Vec::new();
    for o in validas(&l, ordenes) {
        let orden = &l.ordenes[o as usize];
        if !se_queda(orden, op, es_glifo(&l, o)) {
            continue;
        }
        let Some(cm) = comun(orden) else { continue };
        if !vectorial(orden, op) {
            if let Some((k, pw, ph, px)) = rasterizar_orden(doc, &l, o, op) {
                let im = imagen_pdf(&mut pdf, pw, ph, &px, None);
                imagenes.push(im);
                c.push_str("q ");
                n(k[2] - k[0], &mut c);
                c.push_str(" 0 0 ");
                n(-(k[3] - k[1]), &mut c);
                c.push(' ');
                n(k[0], &mut c);
                c.push(' ');
                n(k[3], &mut c);
                let _ = writeln!(c, " cm /Im{} Do Q", imagenes.len() - 1);
            }
            continue;
        }
        c.push_str("q\n");
        for id in cadena_de_recortes(&l, orden, cm) {
            let r = &l.recortes[id as usize];
            if let Some(p) = (*r.forma).clone().transform(ts(&r.ctm)) {
                d_pdf(&p, &mut c);
                c.push_str(if r.par_impar { "W* n\n" } else { "W n\n" });
            }
        }
        match orden {
            Orden::Rellenar { forma, ctm, par_impar, pintura, .. } => {
                let col = solido(&recolor(pintura, op)).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                gs(col[3], false, &mut c);
                let _ = writeln!(c, "{} {} {} rg", col[0], col[1], col[2]);
                matriz_txt(ctm, ' ', &mut c);
                c.push_str(" cm\n");
                d_pdf(forma, &mut c);
                c.push_str(if *par_impar { "f*\n" } else { "f\n" });
            }
            Orden::Trazar { forma, ctm, trazo, pintura, .. } => {
                let col = solido(&recolor(pintura, op)).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                gs(col[3], true, &mut c);
                let _ = writeln!(c, "{} {} {} RG", col[0], col[1], col[2]);
                matriz_txt(ctm, ' ', &mut c);
                c.push_str(" cm\n");
                nm(ancho_trazo(trazo, ctm, op, false), &mut c);
                let _ = write!(c, " w {} J {} j ", cap_txt(trazo.cap).1, join_txt(trazo.join).1);
                n(trazo.inglete as f64, &mut c);
                c.push_str(" M\n");
                if let Some((g, fase)) = &trazo.guiones {
                    c.push('[');
                    for v in g {
                        nm(*v as f64, &mut c);
                        c.push(' ');
                    }
                    c.push_str("] ");
                    nm(*fase as f64, &mut c);
                    c.push_str(" d\n");
                }
                d_pdf(forma, &mut c);
                c.push_str("S\n");
            }
            Orden::Imagen { ctm, alfa, color, .. } => {
                if let Some((iw, ih, px, jpeg)) = imagen_para_incrustar(doc, &l, o, op) {
                    let im = imagen_pdf(&mut pdf, iw, ih, &px, jpeg.as_deref());
                    imagenes.push(im);
                    if color.is_none() {
                        gs(*alfa, false, &mut c);
                    }
                    matriz_txt(ctm, ' ', &mut c);
                    let _ = writeln!(c, " cm /Im{} Do", imagenes.len() - 1);
                }
            }
            Orden::Sombra { alfa, .. } => {
                if let Some(col) = op.color {
                    gs(*alfa, false, &mut c);
                    // Lo que llena el sombreado es su recorte (ya puesto): un rectángulo enorme de ese color.
                    let _ = writeln!(c, "{} {} {} rg -100000 -100000 200000 200000 re f", col[0], col[1], col[2]);
                }
            }
            _ => {}
        }
        c.push_str("Q\n");
    }
    let mut fuente = None;
    if op.texto {
        let v = validas(&l, ordenes);
        let mut t = String::new();
        for g in &l.glifos {
            let Some(tx) = &g.texto else { continue };
            if v.binary_search(&g.desde).is_err() {
                continue;
            }
            t.push_str("BT 3 Tr /F1 1 Tf ");
            n(g.tam as f64, &mut t);
            t.push_str(" 0 0 ");
            n(-(g.tam as f64), &mut t);
            t.push(' ');
            n(g.origen[0] as f64, &mut t);
            t.push(' ');
            n(g.origen[1] as f64, &mut t);
            t.push_str(" Tm <");
            for ch in tx.chars() {
                let _ = write!(t, "{:02X}", winansi(ch));
            }
            t.push_str("> Tj ET\n");
        }
        if !t.is_empty() {
            c.push_str(&t);
            let k = pdf.reservar();
            pdf.poner(k, b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_vec());
            fuente = Some(k);
        }
    }
    let contenido = pdf.flujo("", c.as_bytes());
    let mut rec = String::from("<<");
    if !imagenes.is_empty() {
        rec.push_str("/XObject<<");
        for (i, k) in imagenes.iter().enumerate() {
            let _ = write!(rec, "/Im{i} {k} 0 R");
        }
        rec.push_str(">>");
    }
    if !estados.is_empty() {
        rec.push_str("/ExtGState<<");
        for (i, (a, trazo)) in estados.iter().enumerate() {
            let _ = write!(rec, "/G{i}<</{} {a}>>", if *trazo { "CA" } else { "ca" });
        }
        rec.push_str(">>");
    }
    if let Some(f) = fuente {
        let _ = write!(rec, "/Font<</F1 {f} 0 R>>");
    }
    rec.push_str(">>");
    let mut mb = String::new();
    n(w, &mut mb);
    mb.push(' ');
    n(h, &mut mb);
    pdf.poner(hoja, format!("<</Type/Page/Parent {paginas} 0 R/MediaBox[0 0 {mb}]/Resources{rec}/Contents {contenido} 0 R>>").into_bytes());
    pdf.poner(paginas, format!("<</Type/Pages/Kids[{hoja} 0 R]/Count 1>>").into_bytes());
    pdf.poner(catalogo, format!("<</Type/Catalog/Pages {paginas} 0 R>>").into_bytes());
    Ok(pdf.terminar(catalogo))
}

/// Un XObject de imagen: el JPEG tal cual, o RGB con Flate y su transparencia como /SMask.
fn imagen_pdf(pdf: &mut EscritorPdf, w: u32, h: u32, px: &[u8], jpeg: Option<&[u8]>) -> usize {
    if let Some(j) = jpeg {
        // Gris o RGB: lo dice el propio JPEG (número de componentes del SOF); por defecto RGB.
        let comps = componentes_jpeg(j).unwrap_or(3);
        let cs = if comps == 1 { "DeviceGray" } else { "DeviceRGB" };
        return pdf.crudo(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/BitsPerComponent 8/ColorSpace/{cs}/Filter/DCTDecode"), j);
    }
    let opaco = px.chunks_exact(4).all(|p| p[3] == 255);
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    let mut alfa = Vec::new();
    for p in px.chunks_exact(4) {
        let a = p[3] as u32;
        let des = |v: u8| if a > 0 && a < 255 { ((v as u32 * 255 + a / 2) / a).min(255) as u8 } else { v };
        rgb.extend_from_slice(&[des(p[0]), des(p[1]), des(p[2])]);
        if !opaco {
            alfa.push(p[3]);
        }
    }
    let smask = (!opaco).then(|| pdf.flujo_imagen(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/BitsPerComponent 8/ColorSpace/DeviceGray"), &alfa, w, 1));
    let extra = smask.map(|k| format!("/SMask {k} 0 R")).unwrap_or_default();
    // Gris de verdad (R = G = B en todos): DeviceGray, un tercio de los bytes.
    if rgb.chunks_exact(3).all(|p| p[0] == p[1] && p[1] == p[2]) {
        let gris: Vec<u8> = rgb.chunks_exact(3).map(|p| p[0]).collect();
        return pdf.flujo_imagen(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/BitsPerComponent 8/ColorSpace/DeviceGray{extra}"), &gris, w, 1);
    }
    pdf.flujo_imagen(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/BitsPerComponent 8/ColorSpace/DeviceRGB{extra}"), &rgb, w, 3)
}

fn componentes_jpeg(j: &[u8]) -> Option<u8> {
    let mut i = 2;
    while i + 9 < j.len() {
        if j[i] != 0xFF {
            return None;
        }
        let m = j[i + 1];
        let largo = u16::from_be_bytes([j[i + 2], j[i + 3]]) as usize;
        if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC {
            return j.get(i + 9).copied();
        }
        i += 2 + largo;
    }
    None
}

// ---------------------------------------------------------------------------------------------------------------
// JSON para la app

/// La selección en JSON: `{"p":página,"t":"formula","n":nivel,"e":escaneada,"c":[caja],"o":[órdenes],"b":[[x0,y0,x1,y1,
/// clase]...],"img":orden de la imagen si es una sola,"r":[[x,y]...] recorte}`. Las cajas de los elementos (hasta
/// 4000) sirven para resaltar el contorno.
pub fn seleccion_json(p: &Pagina, s: &Seleccion) -> String {
    let mut o = String::new();
    let _ = write!(o, "{{\"p\":{},\"t\":\"{}\",\"n\":{},\"e\":{},\"w\":", s.pagina, s.tipo.nombre(), s.nivel, s.escaneada);
    crate::json::num(p.ancho, &mut o);
    o.push_str(",\"h\":");
    crate::json::num(p.alto, &mut o);
    o.push_str(",\"c\":[");
    for (i, v) in s.caja.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        crate::json::num(*v, &mut o);
    }
    o.push_str("],\"o\":[");
    for (i, v) in s.ordenes.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        let _ = write!(o, "{v}");
    }
    o.push_str("],\"b\":[");
    for (i, k) in s.ordenes.iter().take(4000).enumerate() {
        let Some(e) = p.elemento_de_orden(*k) else { continue };
        if i > 0 {
            o.push(',');
        }
        o.push('[');
        for v in e.caja {
            crate::json::num(v, &mut o);
            o.push(',');
        }
        let _ = write!(o, "\"{}\"]", e.clase.letra());
    }
    o.push(']');
    let imagenes: Vec<&Elemento> = s.ordenes.iter().filter_map(|k| p.elemento_de_orden(*k)).filter(|e| e.clase == Clase::Imagen).collect();
    if imagenes.len() == 1 {
        let e = imagenes[0];
        let (w, h) = e.muestras.unwrap_or((0, 0));
        let _ = write!(o, ",\"img\":{},\"iw\":{w},\"ih\":{h}", e.orden);
    }
    if let Some(r) = &s.recorte {
        o.push_str(",\"r\":[");
        for (i, q) in r.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push('[');
            crate::json::num(q[0], &mut o);
            o.push(',');
            crate::json::num(q[1], &mut o);
            o.push(']');
        }
        o.push(']');
    }
    o.push('}');
    o
}

/// Los elementos que tocan `caja` con todo su detalle, en JSON (la consulta «qué hay aquí»): `[{"o":orden,"k":clase,
/// "c":[caja],"m":[matriz],"f":"#relleno","s":"#trazo","a":alfa,"w":grosor,"r":recorte,"g":{"f":fuente,"c":código,
/// "u":texto,"t":cuerpo,"x":x,"y":y},"i":[ancho,alto]}...]`, hasta `max`.
pub fn elementos_json(p: &Pagina, caja: [f64; 4], max: usize) -> String {
    let mut o = String::from("[");
    let mut n_ = 0;
    for e in &p.elementos {
        if n_ >= max {
            break;
        }
        if vacia(&cortar(e.caja, caja)) && !(e.caja[0] <= caja[2] && e.caja[2] >= caja[0] && e.caja[1] <= caja[3] && e.caja[3] >= caja[1]) {
            continue;
        }
        if n_ > 0 {
            o.push(',');
        }
        n_ += 1;
        let _ = write!(o, "{{\"o\":{},\"k\":\"{}\",\"c\":[", e.orden, e.clase.letra());
        for (i, v) in e.caja.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            crate::json::num(*v, &mut o);
        }
        o.push_str("],\"m\":[");
        for (i, v) in e.matriz.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            crate::json::num(*v, &mut o);
        }
        o.push(']');
        if let Some(c) = e.relleno {
            let _ = write!(o, ",\"f\":\"{}\",\"a\":", hex(&c));
            crate::json::num(c[3] as f64, &mut o);
        }
        if let Some(c) = e.trazo {
            let _ = write!(o, ",\"s\":\"{}\",\"w\":", hex(&c));
            crate::json::num(e.grosor, &mut o);
        }
        if let Some(r) = e.recorte {
            let _ = write!(o, ",\"r\":{r}");
        }
        if let Some(g) = p.glifo(e) {
            o.push_str(",\"g\":{\"f\":");
            crate::json::cadena(&g.fuente, &mut o);
            let _ = write!(o, ",\"c\":{}", g.codigo);
            if let Some(t) = &g.texto {
                o.push_str(",\"u\":");
                crate::json::cadena(t, &mut o);
            }
            o.push_str(",\"t\":");
            crate::json::num(g.tam as f64, &mut o);
            o.push_str(",\"x\":");
            crate::json::num(g.origen[0] as f64, &mut o);
            o.push_str(",\"y\":");
            crate::json::num(g.origen[1] as f64, &mut o);
            let _ = write!(o, ",\"m\":{}}}", fuente_matematica(&g.fuente) || g.texto.as_deref().and_then(|t| t.chars().next()).map(caracter_matematico).unwrap_or(false));
        }
        if let Some((w, h)) = e.muestras {
            let _ = write!(o, ",\"i\":[{w},{h}]");
        }
        o.push('}');
    }
    o.push(']');
    o
}

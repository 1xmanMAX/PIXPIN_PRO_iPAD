//! **Ver con precision y señalar por coordenadas** (Android `f581008e`,
//! `VistaPrecisa`, 17-nov-2026, el dueño: «le pido que mire la pegatina del
//! procesador y dice que no la encuentra; si yo acerco, la encuentra»). Dos
//! causas y su arreglo:
//!
//! 1. **La captura iba pequeña** (1024 de lado mayor, `captura_reciente`)
//!    cuando DeepSeek reduce el a unos 1300×1300 (≤ 1024 tokens por imagen)
//!    y Claude acepta hasta 2576 px de lado y ~3,75 Mpx. Ahora va a la
//!    medida de lo que el modelo usa de verdad ([`Presupuesto`],
//!    [`medidas`]), con una rejilla de letras y numeros encima si se pide
//!    ([`Rejilla`], [`pintar_rejilla`]).
//! 2. **No podia acercarse**: ahora pide una zona (`acercar`) y le llega a
//!    alta resolucion —repintada de la hoja del PDF si se puede, si no de la
//!    pantalla a su resolucion de verdad— con el mapa de sus pixeles a los
//!    de la captura ([`Zona`]); y marca en la capa de anotaciones **por
//!    coordenadas** de la captura o de la zona (`marcar_en_imagen`), que se
//!    llevan a las de la hoja con el encaje del lector guardado al mirar
//!    ([`Encaje`], [`caja_en_capa`]).
//!
//! Todo lo de aqui es puro (lo prueba Linux): las medidas, los mapas afines,
//! la rejilla, el registro de lo mirado y lo pedido. Lo de Windows (la foto
//! de la ventana, la hoja repintada) lo pone la app ([`crate::App::mirar`],
//! [`crate::App::de_cerca`]).

use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::Dicho;
use crate::app::{App, DeCerca};
use crate::ejecutar::{Agente, Hecho};

// ------------------------------------------------------------------ medidas

/// **Lo que un modelo aprovecha de una imagen**: su lado mayor como mucho y
/// sus pixeles en total.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Presupuesto {
    pub nombre: &'static str,
    pub lado: u32,
    pub pixeles: u64,
}

/// DeepSeek: reduce a unos 1300×1300 (1,69 Mpx) y cobra 1024 tokens como
/// mucho: mandar mas es mandar bytes de mas.
pub const DEEPSEEK: Presupuesto = Presupuesto {
    nombre: "DeepSeek",
    lado: 4096,
    pixeles: 1300 * 1300,
};

/// Claude (Sonnet y Opus 5.5): hasta 2576 px de lado y ~3,75 Mpx; una
/// captura del tamaño de 1080p (2,07 Mpx, unos 2800 tokens) es lo que
/// Anthropic aconseja para pantallas: todo legible sin pagar el tope.
pub const CLAUDE: Presupuesto = Presupuesto {
    nombre: "Claude",
    lado: 2576,
    pixeles: 1920 * 1080,
};

impl Default for Presupuesto {
    fn default() -> Presupuesto {
        CLAUDE
    }
}

impl Presupuesto {
    /// El de un modelo: DeepSeek o, si no, Claude.
    pub fn de(deepseek: bool) -> Presupuesto {
        if deepseek { DEEPSEEK } else { CLAUDE }
    }

    /// Lo de una de varias a la vez (los cuadrantes): menos, para no gastar
    /// de mas. DeepSeek cobra lo mismo hasta su tope.
    pub fn de_una_de_varias(self) -> Presupuesto {
        if self == CLAUDE {
            Presupuesto {
                pixeles: 1_200_000,
                ..self
            }
        } else {
            self
        }
    }

    /// Los tokens que cuesta mas o menos una imagen (Claude: px/750;
    /// DeepSeek: tope 1024).
    pub fn tokens(self, ancho: u32, alto: u32) -> u32 {
        let px = ancho as u64 * alto as u64;
        if self == DEEPSEEK {
            (px / 1650).min(1024) as u32
        } else {
            (px / 750) as u32
        }
    }
}

/// **Las medidas de una imagen** de `ancho` × `alto` para `p`: reducida
/// (nunca agrandada) hasta que quepa en su lado y en sus pixeles. Da el
/// ancho, el alto y la escala.
pub fn medidas(ancho: u32, alto: u32, p: Presupuesto) -> (u32, u32, f64) {
    let (w, h) = (ancho.max(1) as f64, alto.max(1) as f64);
    let k = (p.lado as f64 / w.max(h))
        .min((p.pixeles as f64 / (w * h)).sqrt())
        .min(1.0);
    (((w * k) as u32).max(1), ((h * k) as u32).max(1), k)
}

/// **Lo que mide una zona** de `ancho` × `alto` px para verla de cerca: lo
/// mas grande que quepa en `p`, sin pasar de `max_aumento` veces (mas no da
/// mas detalle) ni bajar de su tamaño.
pub fn medidas_de_zona(ancho: f64, alto: f64, p: Presupuesto, max_aumento: f64) -> (u32, u32) {
    let (w, h) = (ancho.max(1.0), alto.max(1.0));
    let k = max_aumento
        .min(p.lado as f64 / w.max(h))
        .min((p.pixeles as f64 / (w * h)).sqrt())
        .max(1.0);
    (
        ((w * k).round() as u32).max(1),
        ((h * k).round() as u32).max(1),
    )
}

// ------------------------------------------------------------------ cajas y mapas

/// Una caja `x0, y0, x1, y1` (en pixeles o en unidades de la capa).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Caja {
    pub fn nueva(x0: f64, y0: f64, x1: f64, y1: f64) -> Caja {
        Caja {
            x0: x0.min(x1),
            y0: y0.min(y1),
            x1: x0.max(x1),
            y1: y0.max(y1),
        }
    }

    pub fn ancho(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn alto(&self) -> f64 {
        self.y1 - self.y0
    }

    pub fn centro(&self) -> (f64, f64) {
        ((self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0)
    }

    /// La parte comun con `o`, si la hay.
    pub fn interseccion(&self, o: &Caja) -> Option<Caja> {
        let c = Caja {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        };
        (c.x1 > c.x0 && c.y1 > c.y0).then_some(c)
    }

    /// Para el modelo: «x 120–380, y 40–96».
    pub fn texto(&self) -> String {
        format!(
            "x {}–{}, y {}–{}",
            n(self.x0),
            n(self.x1),
            n(self.y0),
            n(self.y1)
        )
    }
}

/// Un numero para el modelo: entero si casi lo es (o si es grande), con un
/// decimal si no.
pub fn n(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 || v.abs() >= 100.0 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

/// **Un mapa afin**: `x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`. Lleva la
/// capa a la ventana (aumento, desplazamiento, la hoja en su sitio), la zona
/// a la captura, la captura a la ventana…
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapaAfin {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl MapaAfin {
    pub const IDENTIDAD: MapaAfin = MapaAfin {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn escalar(k: f64) -> MapaAfin {
        MapaAfin {
            a: k,
            d: k,
            ..MapaAfin::IDENTIDAD
        }
    }

    pub fn mover(dx: f64, dy: f64) -> MapaAfin {
        MapaAfin {
            tx: dx,
            ty: dy,
            ..MapaAfin::IDENTIDAD
        }
    }

    /// Un giro de `grados` (en el sentido de las agujas, con la y hacia
    /// abajo) alrededor de (`cx`, `cy`).
    pub fn girar(grados: f64, cx: f64, cy: f64) -> MapaAfin {
        let r = grados.to_radians();
        let (si, co) = r.sin_cos();
        MapaAfin::mover(-cx, -cy)
            .luego(MapaAfin {
                a: co,
                b: si,
                c: -si,
                d: co,
                tx: 0.0,
                ty: 0.0,
            })
            .luego(MapaAfin::mover(cx, cy))
    }

    /// El que lleva la caja `de` a la caja `a` (sin girar).
    pub fn de_cajas(de: Caja, a: Caja) -> MapaAfin {
        let kx = a.ancho() / de.ancho().abs().max(1e-12);
        let ky = a.alto() / de.alto().abs().max(1e-12);
        MapaAfin {
            a: kx,
            b: 0.0,
            c: 0.0,
            d: ky,
            tx: a.x0 - de.x0 * kx,
            ty: a.y0 - de.y0 * ky,
        }
    }

    pub fn aplicar(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.tx,
            self.b * x + self.d * y + self.ty,
        )
    }

    pub fn determinante(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// Cuanto agranda (la raiz del area).
    pub fn escala(&self) -> f64 {
        self.determinante().abs().sqrt()
    }

    /// La vuelta; `None` si no se puede (aplasta todo en una raya).
    pub fn inversa(&self) -> Option<MapaAfin> {
        let det = self.determinante();
        if det.abs() < 1e-12 {
            return None;
        }
        let (ia, ib, ic, id) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(MapaAfin {
            a: ia,
            b: ib,
            c: ic,
            d: id,
            tx: -(ia * self.tx + ic * self.ty),
            ty: -(ib * self.tx + id * self.ty),
        })
    }

    /// Primero este y luego `o`.
    pub fn luego(&self, o: MapaAfin) -> MapaAfin {
        MapaAfin {
            a: o.a * self.a + o.c * self.b,
            b: o.b * self.a + o.d * self.b,
            c: o.a * self.c + o.c * self.d,
            d: o.b * self.c + o.d * self.d,
            tx: o.a * self.tx + o.c * self.ty + o.tx,
            ty: o.b * self.tx + o.d * self.ty + o.ty,
        }
    }

    /// La caja que cubre `k` llevada por el mapa (con giro, la que la
    /// abarca).
    pub fn caja(&self, k: Caja) -> Caja {
        let p = [
            self.aplicar(k.x0, k.y0),
            self.aplicar(k.x1, k.y0),
            self.aplicar(k.x0, k.y1),
            self.aplicar(k.x1, k.y1),
        ];
        Caja {
            x0: p.iter().map(|q| q.0).fold(f64::MAX, f64::min),
            y0: p.iter().map(|q| q.1).fold(f64::MAX, f64::min),
            x1: p.iter().map(|q| q.0).fold(f64::MIN, f64::max),
            y1: p.iter().map(|q| q.1).fold(f64::MIN, f64::max),
        }
    }
}

/// **Donde cae en la ventana una parte de la capa**: la hoja `parte` (desde
/// 0) del documento `documento`, su caja en unidades de la capa (la hoja
/// entera) y el mapa de esas unidades a los pixeles de la ventana.
#[derive(Debug, Clone, PartialEq)]
pub struct Encaje {
    pub documento: Option<String>,
    pub parte: Option<usize>,
    pub caja: Caja,
    pub a_ventana: MapaAfin,
}

impl Encaje {
    pub fn contiene(&self, x: f64, y: f64) -> bool {
        x >= self.caja.x0 && x <= self.caja.x1 && y >= self.caja.y0 && y <= self.caja.y1
    }
}

// ------------------------------------------------------------------ la rejilla

/// Las columnas de la rejilla en el lado corto.
pub const COLUMNAS: u32 = 8;

/// **La rejilla** que se pinta encima de la captura (con `rejilla: true`):
/// columnas con letras (A, B, C…) y filas con numeros, de celdas cuadradas.
/// Asi el modelo dice «la pegatina esta en C7» y [`Rejilla::celda`] da su
/// caja exacta en pixeles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rejilla {
    pub ancho: u32,
    pub alto: u32,
    pub columnas: u32,
    pub filas: u32,
    pub celda_ancho: f64,
    pub celda_alto: f64,
}

/// La rejilla para una imagen de `ancho` × `alto`: celdas cuadradas,
/// [`COLUMNAS`] en el lado corto (26 columnas y 99 filas como mucho).
pub fn rejilla(ancho: u32, alto: u32) -> Rejilla {
    let lado = ancho.min(alto).max(1) as f64 / COLUMNAS as f64;
    let columnas = ((ancho as f64 / lado - 0.01).ceil() as u32).clamp(1, 26);
    let filas = ((alto as f64 / lado - 0.01).ceil() as u32).clamp(1, 99);
    Rejilla {
        ancho,
        alto,
        columnas,
        filas,
        celda_ancho: ancho as f64 / columnas as f64,
        celda_alto: alto as f64 / filas as f64,
    }
}

impl Rejilla {
    pub fn letra(i: u32) -> char {
        (b'A' + i.min(25) as u8) as char
    }

    fn leer(&self, t: &str) -> Option<(u32, u32)> {
        let mut cs = t.chars();
        let l = cs.next()?.to_ascii_uppercase();
        if !l.is_ascii_uppercase() {
            return None;
        }
        let num: String = cs.collect();
        if num.is_empty() || num.len() > 2 || !num.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let c = l as u32 - 'A' as u32;
        let f = num.parse::<u32>().ok()?.checked_sub(1)?;
        (c < self.columnas && f < self.filas).then_some((c, f))
    }

    /// La caja de «C4» o de «B2:D5» (sin mirar mayusculas), en pixeles de la
    /// imagen; `None` si no existe.
    pub fn celda(&self, nombre: &str) -> Option<Caja> {
        let partes: Vec<&str> = nombre
            .split([':', '-'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        if partes.is_empty() || partes.len() > 2 {
            return None;
        }
        let cs: Vec<(u32, u32)> = partes.iter().map(|p| self.leer(p)).collect::<Option<_>>()?;
        let c0 = cs.iter().map(|c| c.0).min()?;
        let c1 = cs.iter().map(|c| c.0).max()?;
        let f0 = cs.iter().map(|c| c.1).min()?;
        let f1 = cs.iter().map(|c| c.1).max()?;
        Some(Caja {
            x0: c0 as f64 * self.celda_ancho,
            y0: f0 as f64 * self.celda_alto,
            x1: (self.ancho as f64).min((c1 + 1) as f64 * self.celda_ancho),
            y1: (self.alto as f64).min((f1 + 1) as f64 * self.celda_alto),
        })
    }

    /// Lo que se le dice al modelo de ella.
    pub fn texto(&self) -> String {
        format!(
            "Rejilla encima: columnas A–{} (de {} px) y filas 1–{} (de {} px); la celda B3 va de x {} a {}, y de {} a {}. Puedes pedir acercar o marcar con «celda» (C7, o B2:D4).",
            Rejilla::letra(self.columnas - 1),
            n(self.celda_ancho),
            self.filas,
            n(self.celda_alto),
            n(self.celda_ancho),
            n(2.0 * self.celda_ancho),
            n(2.0 * self.celda_alto),
            n(3.0 * self.celda_alto)
        )
    }
}

/// Las letras y cifras de 3×5 puntos con que se rotula la rejilla (cada
/// renglon, de izquierda a derecha, en los tres bits de abajo).
fn glifo(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [7, 4, 4, 4, 7],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [7, 4, 5, 5, 7],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 7],
        'K' => [5, 6, 4, 6, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [7, 5, 5, 5, 7],
        'P' => [7, 5, 7, 4, 4],
        'Q' => [7, 5, 5, 7, 1],
        'R' => [6, 5, 6, 5, 5],
        'S' => [7, 4, 7, 1, 7],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        _ => [0; 5],
    }
}

/// **Pinta la rejilla** en una imagen RGBA de `ancho` × `alto`: rayas finas
/// y, en la esquina de cada celda, su nombre (A1, B1…) sobre un fondo
/// blanco, para que se lea sobre cualquier cosa.
pub fn pintar_rejilla(rgba: &mut [u8], ancho: u32, alto: u32, r: &Rejilla) {
    let (w, h) = (ancho as usize, alto as usize);
    if rgba.len() < w * h * 4 {
        return;
    }
    let mezclar = |rgba: &mut [u8], x: usize, y: usize, c: [u8; 3], a: u16| {
        if x >= w || y >= h {
            return;
        }
        let i = (y * w + x) * 4;
        for k in 0..3 {
            let v = (rgba[i + k] as u16 * (255 - a) + c[k] as u16 * a) / 255;
            rgba[i + k] = v as u8;
        }
    };
    const RAYA: [u8; 3] = [230, 30, 90];
    for c in 1..r.columnas {
        let x = (c as f64 * r.celda_ancho).round() as usize;
        for y in 0..h {
            mezclar(rgba, x, y, RAYA, 150);
        }
    }
    for f in 1..r.filas {
        let y = (f as f64 * r.celda_alto).round() as usize;
        for x in 0..w {
            mezclar(rgba, x, y, RAYA, 150);
        }
    }
    // Los rotulos: el punto de la letra a 2 px (3 en imagenes grandes).
    let punto = if ancho.max(alto) > 1600 { 3 } else { 2 };
    for f in 0..r.filas {
        for c in 0..r.columnas {
            let nombre = format!("{}{}", Rejilla::letra(c), f + 1);
            let x0 = (c as f64 * r.celda_ancho).round() as usize + 2;
            let y0 = (f as f64 * r.celda_alto).round() as usize + 2;
            let largo = nombre.chars().count();
            let (fw, fh) = (largo * 4 * punto + punto, 6 * punto + punto);
            for y in y0..y0 + fh {
                for x in x0..x0 + fw {
                    mezclar(rgba, x, y, [255, 255, 255], 200);
                }
            }
            for (k, ch) in nombre.chars().enumerate() {
                let g = glifo(ch);
                for (fila, bits) in g.iter().enumerate() {
                    for col in 0..3 {
                        if bits & (4 >> col) == 0 {
                            continue;
                        }
                        let px = x0 + punto + (k * 4 + col) * punto;
                        let py = y0 + punto + fila * punto;
                        for dy in 0..punto {
                            for dx in 0..punto {
                                mezclar(rgba, px + dx, py + dy, RAYA, 255);
                            }
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ lo mirado

/// **Una captura** de la ventana de delante: sus medidas, cuantos pixeles
/// de captura hay por pixel de la ventana (`escala`), los encajes de la capa
/// en ese momento (vacio sin un lector delante), su rejilla y la clave con
/// la que la app guarda la foto entera (para acercar de la pantalla).
#[derive(Debug, Clone, PartialEq)]
pub struct Captura {
    pub id: String,
    pub ancho: u32,
    pub alto: u32,
    pub escala: f64,
    pub ventana: (u32, u32),
    pub encajes: Vec<Encaje>,
    pub rejilla: Option<Rejilla>,
    pub titulo: String,
    pub clave: u64,
}

impl Captura {
    /// De sus pixeles a los de la ventana.
    pub fn a_ventana(&self) -> MapaAfin {
        MapaAfin::escalar(1.0 / self.escala.max(1e-9))
    }

    /// Lo que la captura enseña de la capa, en una frase para el modelo (o
    /// vacio sin capa).
    pub fn texto_de_los_encajes(&self) -> String {
        if self.encajes.is_empty() {
            return String::new();
        }
        let l: Vec<String> = self
            .encajes
            .iter()
            .map(|e| {
                let k = e
                    .a_ventana
                    .luego(MapaAfin::escalar(self.escala))
                    .caja(e.caja);
                let que = match e.parte {
                    Some(p) => format!("la página {}", p + 1),
                    None => "el documento".into(),
                };
                format!("{que} ocupa {}", k.texto())
            })
            .collect();
        format!(" En la captura, {}.", l.join("; "))
    }
}

/// **Una zona vista de cerca**: sus medidas, el mapa de sus pixeles a los de
/// la captura, su nivel (1: de la captura; 2: de otra zona…) y de donde
/// salio.
#[derive(Debug, Clone, PartialEq)]
pub struct Zona {
    pub id: String,
    pub ancho: u32,
    pub alto: u32,
    pub a_captura: MapaAfin,
    pub captura: String,
    pub nivel: u32,
    pub fuente: String,
}

impl Zona {
    /// Lo que enseña, en pixeles de la captura.
    pub fn en_captura(&self) -> Caja {
        self.a_captura
            .caja(Caja::nueva(0.0, 0.0, self.ancho as f64, self.alto as f64))
    }

    /// Cuanto se acerco respecto a la captura.
    pub fn aumento(&self) -> f64 {
        1.0 / self.a_captura.escala().max(1e-12)
    }
}

/// Lo mas que se acerca una zona dentro de otra (captura → zona → zona →
/// zona).
pub const NIVELES: u32 = 3;
/// Las zonas que se recuerdan.
const MAX_ZONAS: usize = 24;
/// Las capturas que se recuerdan (las zonas de una olvidada no valen).
const MAX_CAPTURAS: usize = 4;

/// **Lo mirado en este rato**: las capturas (la ultima, la de ahora) y las
/// zonas acercadas. Vive en el agente, entre un pedido y otro.
#[derive(Debug, Default)]
pub struct Registro {
    capturas: VecDeque<Captura>,
    zonas: VecDeque<Zona>,
    cuenta_capturas: u32,
    cuenta_zonas: u32,
}

/// Lo que se apunta de una captura nueva (todo menos su id).
#[derive(Debug, Clone, PartialEq)]
pub struct NuevaCaptura {
    pub ancho: u32,
    pub alto: u32,
    pub escala: f64,
    pub ventana: (u32, u32),
    pub encajes: Vec<Encaje>,
    pub rejilla: Option<Rejilla>,
    pub titulo: String,
    pub clave: u64,
}

/// **De donde son unas coordenadas**: su mapa a la captura, la captura, sus
/// medidas y su nivel (0 la captura).
#[derive(Debug, Clone, PartialEq)]
pub struct Origen {
    pub a_captura: MapaAfin,
    pub captura: Captura,
    pub ancho: u32,
    pub alto: u32,
    pub rejilla: Option<Rejilla>,
    pub nivel: u32,
    pub nombre: String,
}

impl Registro {
    /// Apunta una captura nueva (las zonas de las de antes siguen valiendo
    /// con su captura mientras se recuerde).
    pub fn nueva_captura(&mut self, c: NuevaCaptura) -> Captura {
        self.cuenta_capturas += 1;
        let cap = Captura {
            id: format!("C{}", self.cuenta_capturas),
            ancho: c.ancho,
            alto: c.alto,
            escala: c.escala,
            ventana: c.ventana,
            encajes: c.encajes,
            rejilla: c.rejilla,
            titulo: c.titulo,
            clave: c.clave,
        };
        self.capturas.push_back(cap.clone());
        while self.capturas.len() > MAX_CAPTURAS {
            self.capturas.pop_front();
        }
        cap
    }

    pub fn ultima(&self) -> Option<&Captura> {
        self.capturas.back()
    }

    fn captura(&self, id: &str) -> Option<&Captura> {
        self.capturas.iter().find(|c| c.id == id)
    }

    pub fn nueva_zona(
        &mut self,
        ancho: u32,
        alto: u32,
        a_captura: MapaAfin,
        captura: &str,
        nivel: u32,
        fuente: String,
    ) -> Zona {
        self.cuenta_zonas += 1;
        let z = Zona {
            id: format!("Z{}", self.cuenta_zonas),
            ancho,
            alto,
            a_captura,
            captura: captura.to_string(),
            nivel,
            fuente,
        };
        self.zonas.push_back(z.clone());
        while self.zonas.len() > MAX_ZONAS {
            self.zonas.pop_front();
        }
        z
    }

    pub fn zona(&self, id: &str) -> Option<&Zona> {
        let id = id.trim().to_ascii_uppercase();
        self.zonas.iter().find(|z| z.id == id)
    }

    /// **De donde son unas coordenadas** (`desde`: «captura», vacio, «zona:Z2»
    /// o «Z2»). El `Err` dice al modelo que hacer.
    pub fn origen(&self, desde: Option<&str>) -> Result<Origen, String> {
        let d = desde.unwrap_or("").trim().to_lowercase();
        let id_zona = if let Some(r) = d.strip_prefix("zona:").or_else(|| d.strip_prefix("zona ")) {
            Some(r.trim().to_string())
        } else if d.len() > 1 && d.starts_with('z') && d[1..].chars().all(|c| c.is_ascii_digit()) {
            Some(d.clone())
        } else {
            None
        };
        if let Some(id) = id_zona {
            let z = self.zona(&id).ok_or_else(|| {
                format!(
                    "no hay ninguna zona «{}»: usa una que te dio acercar",
                    id.to_uppercase()
                )
            })?;
            let c = self.captura(&z.captura).ok_or_else(|| {
                "esa zona es de una captura ya olvidada: vuelve a mirar con ver_pantalla"
                    .to_string()
            })?;
            return Ok(Origen {
                a_captura: z.a_captura,
                captura: c.clone(),
                ancho: z.ancho,
                alto: z.alto,
                rejilla: None,
                nivel: z.nivel,
                nombre: format!("la zona {}", z.id),
            });
        }
        let c = self
            .ultima()
            .ok_or("aún no miraste la pantalla: pide antes ver_pantalla")?;
        Ok(Origen {
            a_captura: MapaAfin::IDENTIDAD,
            captura: c.clone(),
            ancho: c.ancho,
            alto: c.alto,
            rejilla: c.rejilla,
            nivel: 0,
            nombre: "la captura".into(),
        })
    }
}

/// Lo que se pide de una zona: una celda de la rejilla, `x, y, ancho, alto`,
/// un circulo `cx, cy, radio` o un punto y un aumento.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pedida {
    pub celda: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub ancho: Option<f64>,
    pub alto: Option<f64>,
    pub cx: Option<f64>,
    pub cy: Option<f64>,
    pub radio: Option<f64>,
    pub aumento: Option<f64>,
}

/// **La caja que se pide** en las coordenadas de `o`: la celda de su
/// rejilla, o `x, y, ancho, alto`, o un circulo `cx, cy, radio`; con solo un
/// punto, lo que se ve de `o` a ese aumento (de serie 2), centrado.
pub fn caja_pedida(o: &Origen, p: &Pedida) -> Result<Caja, String> {
    if let Some(nombre) = p.celda.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        let r = o.rejilla.unwrap_or_else(|| rejilla(o.ancho, o.alto));
        return r.celda(nombre).ok_or_else(|| {
            format!(
                "la celda «{nombre}» no existe: columnas A–{}, filas 1–{}",
                Rejilla::letra(r.columnas - 1),
                r.filas
            )
        });
    }
    if let (Some(radio), Some(cx), Some(cy)) = (p.radio, p.cx, p.cy) {
        if radio <= 0.0 {
            return Err("el radio tiene que ser mayor que 0".into());
        }
        return Ok(Caja::nueva(cx - radio, cy - radio, cx + radio, cy + radio));
    }
    if let (Some(x), Some(y), Some(w)) = (p.x, p.y, p.ancho.filter(|w| *w > 0.0)) {
        let h = p.alto.filter(|h| *h > 0.0).unwrap_or(w);
        return Ok(Caja::nueva(x, y, x + w, y + h));
    }
    if let (Some(px), Some(py)) = (p.cx.or(p.x), p.cy.or(p.y)) {
        let k = p.aumento.unwrap_or(2.0).clamp(1.0, 8.0);
        let (w, h) = (o.ancho as f64 / k, o.alto as f64 / k);
        return Ok(Caja::nueva(
            px - w / 2.0,
            py - h / 2.0,
            px + w / 2.0,
            py + h / 2.0,
        ));
    }
    Err(format!(
        "di qué zona: «celda» (C4 o B2:D5), o x, y, ancho, alto, o cx, cy, radio (en píxeles de {})",
        o.nombre
    ))
}

/// `k` metida en la imagen de `ancho` × `alto` (corrida hacia dentro si se
/// sale y recortada si es mas grande).
pub fn dentro(k: Caja, ancho: u32, alto: u32) -> Caja {
    let (aw, ah) = (ancho as f64, alto as f64);
    let w = k.ancho().min(aw);
    let h = k.alto().min(ah);
    let x0 = k.x0.clamp(0.0, (aw - w).max(0.0));
    let y0 = k.y0.clamp(0.0, (ah - h).max(0.0));
    Caja::nueva(x0, y0, x0 + w, y0 + h)
}

/// **Los cuatro cuadrantes** de una imagen, con un solape (en fraccion)
/// para no partir nada por la mitad.
pub fn cuadrantes(ancho: u32, alto: u32, solape: f64) -> [(&'static str, Caja); 4] {
    let (aw, ah) = (ancho as f64, alto as f64);
    let (w, h) = (aw / 2.0, ah / 2.0);
    let (sx, sy) = (aw * solape / 2.0, ah * solape / 2.0);
    [
        (
            "arriba a la izquierda",
            Caja::nueva(0.0, 0.0, w + sx, h + sy),
        ),
        ("arriba a la derecha", Caja::nueva(w - sx, 0.0, aw, h + sy)),
        ("abajo a la izquierda", Caja::nueva(0.0, h - sy, w + sx, ah)),
        ("abajo a la derecha", Caja::nueva(w - sx, h - sy, aw, ah)),
    ]
}

/// **De la captura a la capa**: el encaje bajo el punto (`x`, `y` en pixeles
/// de la captura) y el punto en la capa. Un poco fuera de la hoja (en su
/// margen, a menos de un 3 % de su tamaño) vale la mas cercana. `None` si
/// cae fuera del documento.
pub fn a_capa(c: &Captura, x: f64, y: f64) -> Option<(&Encaje, (f64, f64))> {
    let (vx, vy) = c.a_ventana().aplicar(x, y);
    let mut mejor: Option<(&Encaje, (f64, f64), f64)> = None;
    for e in &c.encajes {
        let Some(inv) = e.a_ventana.inversa() else {
            continue;
        };
        let p = inv.aplicar(vx, vy);
        if e.contiene(p.0, p.1) {
            return Some((e, p));
        }
        let dx = (e.caja.x0 - p.0).max(p.0 - e.caja.x1).max(0.0) / e.caja.ancho().max(1e-9);
        let dy = (e.caja.y0 - p.1).max(p.1 - e.caja.y1).max(0.0) / e.caja.alto().max(1e-9);
        let dd = dx.max(dy);
        if dd < 0.03 && mejor.as_ref().is_none_or(|m| dd < m.2) {
            mejor = Some((e, p, dd));
        }
    }
    mejor.map(|(e, p, _)| (e, p))
}

/// **Una caja de la captura en la capa**: la parte bajo su centro y la caja
/// que cubre alli.
pub fn caja_en_capa(c: &Captura, k: Caja) -> Option<(Encaje, Caja)> {
    let (cx, cy) = k.centro();
    let (e, _) = a_capa(c, cx, cy)?;
    let m = c.a_ventana().luego(e.a_ventana.inversa()?);
    Some((e.clone(), m.caja(k)))
}

// ------------------------------------------------------------------ las acciones

/// **Lo que se le dice al modelo** de como mirar (detras de las reglas del
/// agente, solo si ve imagenes).
pub const REGLAS: &str = "- Para un texto del documento, localizar_en_documento y anotar_documento. Para algo que se ve (una foto, una pegatina, un símbolo, un dibujo): ver_pantalla (rejilla=true si te ayuda a situarte), acercar a la zona y marcar_en_imagen con los píxeles de esa imagen.\n\
- Antes de decir que algo pequeño no está, mira de cerca con acercar_cuadrantes o acercar.\n";

/// La calidad del JPEG de una zona (mas que la captura: es para leer lo
/// pequeño).
pub const CALIDAD_ZONA: u8 = 80;
/// Lo mas que se agranda repintando del documento (dentro de una zona se
/// sigue ganando detalle) y de la pantalla (respecto a sus pixeles de
/// verdad: mas no da mas).
pub const AUMENTO_DE_LA_FUENTE: f64 = 12.0;
pub const AUMENTO_DE_LA_PANTALLA: f64 = 3.0;

/// **Lo que se le dice al modelo de una captura**: su id, sus medidas, su
/// sistema de coordenadas, donde caen las hojas y su rejilla.
pub fn texto_de_la_captura(c: &Captura) -> String {
    let mut t = format!(
        "Captura {} de la ventana «{}» ({}×{} px; 0,0 arriba a la izquierda; la ventana mide {}×{}). Para ver algo pequeño de cerca: acercar con píxeles de esta imagen; para señalar algo que ves: marcar_en_imagen con esos píxeles.",
        c.id, c.titulo, c.ancho, c.alto, c.ventana.0, c.ventana.1
    );
    t.push_str(&c.texto_de_los_encajes());
    if let Some(r) = &c.rejilla {
        t.push(' ');
        t.push_str(&r.texto());
    }
    t
}

/// **Mira la ventana de delante** para el modelo: la foto a la medida de
/// `p` (con la rejilla encima si se pide), en JPEG, y lo que se apunta de
/// ella. La usan `ver_pantalla` y la foto que va con el pedido.
pub fn preparar(
    app: &mut dyn App,
    p: Presupuesto,
    con_rejilla: bool,
) -> Result<(Vec<u8>, String, NuevaCaptura), String> {
    let m = app.mirar(p)?;
    let mut rgba = m.rgba;
    let r = con_rejilla.then(|| rejilla(m.ancho, m.alto));
    if let Some(r) = &r {
        pintar_rejilla(&mut rgba, m.ancho, m.alto, r);
    }
    let (bytes, mime) = app.jpeg(&rgba, m.ancho, m.alto)?;
    Ok((
        bytes,
        mime,
        NuevaCaptura {
            ancho: m.ancho,
            alto: m.alto,
            escala: m.ancho as f64 / m.ventana.0.max(1) as f64,
            ventana: m.ventana,
            encajes: m.encajes,
            rejilla: r,
            titulo: m.titulo,
            clave: m.clave,
        },
    ))
}

fn num(a: &Value, k: &str) -> Option<f64> {
    match a.get(k)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
    .filter(|v: &f64| v.is_finite())
}

fn cadena<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn pedida(a: &Value) -> Pedida {
    Pedida {
        celda: cadena(a, "celda").map(str::to_string),
        x: num(a, "x"),
        y: num(a, "y"),
        ancho: num(a, "ancho"),
        alto: num(a, "alto"),
        cx: num(a, "cx"),
        cy: num(a, "cy"),
        radio: num(a, "radio"),
        aumento: num(a, "aumento"),
    }
}

fn error(e: impl Into<String>) -> Hecho {
    let e = e.into();
    Hecho::mal(e.clone(), Dicho::con("agente-no-pude", &[("motivo", &e)]))
}

/// Una zona hecha: su registro y su imagen.
struct Hecha {
    zona: Zona,
    imagen: (Vec<u8>, String),
}

/// La forma que dice el modelo, normalizada.
pub fn forma(t: Option<&str>) -> Result<&'static str, String> {
    Ok(match crate::texto::llano(t.unwrap_or("")).as_str() {
        "" | "circulo" | "circle" | "rodear" | "elipse" | "ovalo" => "circulo",
        "rectangulo" | "rect" | "recuadro" | "caja" | "cuadro" | "box" | "rectangle" => {
            "rectangulo"
        }
        "resaltar" | "resaltado" | "highlight" | "subrayar" => "resaltar",
        "flecha" | "arrow" | "senalar" => "flecha",
        "nota" | "note" | "texto" | "rotulo" | "etiqueta" => "nota",
        _ => {
            return Err(format!(
                "forma «{}» desconocida: usa circulo, rectangulo, resaltar, flecha o nota",
                t.unwrap_or("")
            ));
        }
    })
}

/// **Los argumentos de `anotar_documento`** para marcar `en_capa` (en
/// unidades de la hoja `e`) con `forma`: la zona y los puntos en fracciones
/// de la hoja. `flecha`: la cola y la punta, en la capa.
pub fn para_anotar(
    forma: &str,
    e: &Encaje,
    en_capa: Caja,
    flecha: Option<((f64, f64), (f64, f64))>,
    texto: Option<&str>,
    color: Option<&str>,
) -> Result<Value, String> {
    let documento = e
        .documento
        .as_deref()
        .ok_or("esa parte de la pantalla no es un documento con capa de anotaciones")?;
    let (w, h) = (e.caja.ancho().max(1e-9), e.caja.alto().max(1e-9));
    let fx = |x: f64| ((x - e.caja.x0) / w).clamp(0.0, 1.0);
    let fy = |y: f64| ((y - e.caja.y0) / h).clamp(0.0, 1.0);
    let (x0, y0, x1, y1) = (
        fx(en_capa.x0),
        fy(en_capa.y0),
        fx(en_capa.x1),
        fy(en_capa.y1),
    );
    let redondo = |v: f64| (v * 10_000.0).round() / 10_000.0;
    let zona = json!([
        redondo(x0),
        redondo(y0),
        redondo((x1 - x0).max(0.001)),
        redondo((y1 - y0).max(0.001))
    ]);
    let mut a = json!({
        "archivo": documento,
        "pagina": e.parte.unwrap_or(0) + 1,
        "tipo": match forma {
            "circulo" => "encerrar",
            "rectangulo" => "marco",
            "resaltar" => "resaltar",
            "flecha" => "flecha",
            _ => "nota",
        },
        "zona": zona,
    });
    if forma == "flecha" {
        let ((ax, ay), (bx, by)) = flecha.unwrap_or_else(|| {
            // Sin cola dicha: de arriba a la izquierda hacia lo señalado.
            let largo = en_capa.ancho().max(en_capa.alto()).max(w * 0.08) * 1.2;
            let punta = (en_capa.x0, (en_capa.y0 + en_capa.y1) / 2.0);
            ((punta.0 - largo * 0.8, punta.1 - largo * 0.6), punta)
        });
        a["puntos"] = json!([
            redondo(fx(ax)),
            redondo(fy(ay)),
            redondo(fx(bx)),
            redondo(fy(by))
        ]);
    }
    if let Some(t) = texto.filter(|t| !t.trim().is_empty()) {
        a["nota"] = json!(t.trim());
        if forma == "nota" {
            a["texto"] = json!(t.trim());
        }
    } else if forma == "nota" {
        a["nota"] = json!("nota");
        a["texto"] = json!("nota");
    }
    if let Some(c) = color {
        a["color"] = json!(c);
    }
    Ok(a)
}

impl Agente {
    /// **`ver_pantalla`**: la captura a la medida del modelo, apuntada.
    pub(crate) fn ver_pantalla(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let rejilla = args
            .get("rejilla")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match preparar(app, self.presupuesto, rejilla) {
            Ok((bytes, mime, nueva)) => {
                let c = self.vistas.nueva_captura(nueva);
                let mut h = Hecho::bien(texto_de_la_captura(&c), Dicho::solo("agente-mirando"));
                h.imagenes.push((bytes, mime));
                h
            }
            Err(e) => error(e),
        }
    }

    /// **Acerca `k0`** (en pixeles de `o`) a la medida `p`: del documento si
    /// cae en una hoja, si no de la pantalla.
    fn zona_de_cerca(
        &mut self,
        app: &mut dyn App,
        o: &Origen,
        k0: Caja,
        p: Presupuesto,
    ) -> Result<Hecha, String> {
        if o.nivel >= NIVELES {
            return Err(format!(
                "ya estás a {NIVELES} niveles de acercar: marca con lo que ves o vuelve a la captura"
            ));
        }
        let k = dentro(k0, o.ancho, o.alto);
        if k.ancho() < 2.0 || k.alto() < 2.0 {
            return Err("la zona es demasiado pequeña (menos de 2 px)".into());
        }
        let c = &o.captura;
        let en_captura = o.a_captura.caja(k);
        let en_ventana = c.a_ventana().caja(en_captura);
        // Lo que ya ve el modelo por pixel de la captura (dentro de una zona,
        // mas): el aumento cuenta desde ahi.
        let por_pixel =
            (k.ancho() * k.alto() / (en_captura.ancho() * en_captura.alto()).max(1e-9)).sqrt();
        let en_capa = caja_en_capa(c, en_captura)
            .and_then(|(e, enc)| enc.interseccion(&e.caja).map(|r| (e, r)))
            .filter(|(e, _)| e.documento.is_some());
        let (w, h) = match &en_capa {
            Some(_) => medidas_de_zona(
                en_captura.ancho() * por_pixel,
                en_captura.alto() * por_pixel,
                p,
                AUMENTO_DE_LA_FUENTE,
            ),
            None => medidas_de_zona(
                en_ventana.ancho(),
                en_ventana.alto(),
                p,
                AUMENTO_DE_LA_PANTALLA,
            ),
        };
        let img = app.de_cerca(&DeCerca {
            clave: c.clave,
            en_ventana,
            ancho: w,
            alto: h,
            en_capa,
        })?;
        let a_captura = MapaAfin::de_cajas(
            Caja::nueva(0.0, 0.0, img.ancho as f64, img.alto as f64),
            img.en_ventana,
        )
        .luego(MapaAfin::escalar(c.escala));
        let zona = self.vistas.nueva_zona(
            img.ancho,
            img.alto,
            a_captura,
            &c.id,
            o.nivel + 1,
            img.fuente,
        );
        Ok(Hecha {
            zona,
            imagen: (img.bytes, img.mime),
        })
    }

    /// **`acercar`**: una zona de cerca.
    pub(crate) fn acercar(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let o = match self.vistas.origen(cadena(args, "desde")) {
            Ok(o) => o,
            Err(e) => return error(e),
        };
        let k = match caja_pedida(&o, &pedida(args)) {
            Ok(k) => k,
            Err(e) => return error(e),
        };
        match self.zona_de_cerca(app, &o, k, self.presupuesto) {
            Ok(h) => {
                let z = &h.zona;
                let siguiente = if z.nivel < NIVELES {
                    format!(" Para acercar más: acercar con desde=\"zona:{}\".", z.id)
                } else {
                    " (Es el último nivel de acercar.)".into()
                };
                let t = format!(
                    "Zona {} ({}×{} px; 0,0 arriba a la izquierda), {}: enseña {} de la captura {}{}, ×{}. Para marcar algo que ves aquí: marcar_en_imagen con desde=\"zona:{}\" y píxeles de esta imagen.{siguiente}",
                    z.id,
                    z.ancho,
                    z.alto,
                    z.fuente,
                    z.en_captura().texto(),
                    z.captura,
                    if o.nivel > 0 {
                        format!(" (dentro de {})", o.nombre)
                    } else {
                        String::new()
                    },
                    n(z.aumento()),
                    z.id
                );
                let mut hecho = Hecho::bien(t, Dicho::solo("agente-mirando"));
                hecho.imagenes.push(h.imagen);
                hecho
            }
            Err(e) => error(e),
        }
    }

    /// **`acercar_cuadrantes`**: los cuatro cuartos de cerca, en un
    /// resultado.
    pub(crate) fn acercar_cuadrantes(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let o = match self.vistas.origen(cadena(args, "desde")) {
            Ok(o) => o,
            Err(e) => return error(e),
        };
        let p = self.presupuesto.de_una_de_varias();
        let mut partes = Vec::new();
        for (nombre, k) in cuadrantes(o.ancho, o.alto, 0.08) {
            match self.zona_de_cerca(app, &o, k, p) {
                Ok(h) => partes.push((nombre, h)),
                Err(e) => return error(e),
            }
        }
        let lista: Vec<String> = partes
            .iter()
            .map(|(nombre, h)| {
                let z = &h.zona;
                format!(
                    "{} {nombre} ({}×{} px, {} de la captura {}, ×{})",
                    z.id,
                    z.ancho,
                    z.alto,
                    z.en_captura().texto(),
                    z.captura,
                    n(z.aumento())
                )
            })
            .collect();
        let t = format!(
            "Cuatro zonas de {}, en este orden: {}. Para marcar algo que ves en una: marcar_en_imagen con desde=\"zona:<su id>\" y píxeles de esa imagen; para acercar más: acercar con ese desde.",
            o.nombre,
            lista.join("; ")
        );
        let mut hecho = Hecho::bien(t, Dicho::solo("agente-mirando"));
        hecho.imagenes = partes.into_iter().map(|(_, h)| h.imagen).collect();
        hecho
    }

    /// **`marcar_en_imagen`**: lo señalado en la captura o en una zona, en
    /// la capa de anotaciones del documento (con `anotar_documento`).
    pub(crate) fn marcar_en_imagen(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        match self.que_marcar_con(args, &|c, k| app.ajustar(c, k)) {
            Ok(a) => match app.hacer(crate::app::Peticion::Herramienta {
                nombre: "anotar_documento".into(),
                args: a,
                confirmado: false,
            }) {
                Ok(t) => Hecho::bien(
                    format!("{t}. Compruébalo con ver_pantalla o acercar."),
                    Dicho::con("agente-texto", &[("texto", &t)]),
                ),
                Err(e) => Hecho::fallo(&e),
            },
            Err(e) => error(e),
        }
    }

    /// Los argumentos de `anotar_documento` para lo que pide `marcar_en_imagen`.
    pub fn que_marcar(&self, args: &Value) -> Result<Value, String> {
        self.que_marcar_con(args, &|_, _| None)
    }

    /// Lo mismo, centrado en lo que hay dibujado ([`crate::app::App::ajustar`]).
    pub fn que_marcar_con(&self, args: &Value, ajustar: &dyn Fn(u64, Caja) -> Option<(Caja, f64)>) -> Result<Value, String> {
        let f = forma(cadena(args, "forma"))?;
        let o = self.vistas.origen(cadena(args, "desde"))?;
        if o.captura.encajes.is_empty() {
            return Err("en lo que miraste no se ve ninguna hoja: si hay un documento o un lienzo delante usa dibujar (con «caja» en fracciones de lo que se ve) o anotar_documento con el texto".into());
        }
        let mut p = pedida(args);
        p.aumento = None;
        let punta = num(args, "x2").zip(num(args, "y2"));
        let en_origen = if p.celda.is_some()
            || p.radio.is_some()
            || p.ancho.is_some_and(|w| w > 0.0)
        {
            caja_pedida(&o, &p)?
        } else if let (true, Some((x2, y2)), Some(x), Some(y)) = (f == "flecha", punta, p.x, p.y) {
            Caja::nueva(x.min(x2), y.min(y2), x.max(x2) + 0.01, y.max(y2) + 0.01)
        } else if let (Some(qx), Some(qy)) = (p.cx.or(p.x), p.cy.or(p.y)) {
            // Solo un punto: una caja pequeña alrededor (el 2 % de la imagen).
            let r = o.ancho.max(o.alto) as f64 * 0.02;
            Caja::nueva(qx - r, qy - r, qx + r, qy + r)
        } else {
            return Err(format!(
                "di dónde: x, y, ancho, alto; o cx, cy, radio; o una celda (en píxeles de {})",
                o.nombre
            ));
        };
        let mut en_captura = o.a_captura.caja(en_origen);
        let mut giro = 0.0;
        if matches!(f, "circulo" | "rectangulo" | "resaltar") {
            let a_foto = o.captura.a_ventana();
            if let Some(((k, g), vuelta)) = ajustar(o.captura.clave, a_foto.caja(en_captura)).zip(a_foto.inversa()) {
                (en_captura, giro) = (vuelta.caja(k), g);
            }
        }
        let (e, en_capa) = caja_en_capa(&o.captura, en_captura).ok_or_else(|| {
            format!(
                "ese sitio ({} de la captura) no cae sobre el documento",
                en_captura.texto()
            )
        })?;
        let a_capa = o.a_captura.luego(o.captura.a_ventana()).luego(
            e.a_ventana
                .inversa()
                .ok_or("la hoja no tiene sitio en la ventana")?,
        );
        let flecha = match (f, punta, p.x, p.y) {
            ("flecha", Some((x2, y2)), Some(x), Some(y)) => {
                Some((a_capa.aplicar(x, y), a_capa.aplicar(x2, y2)))
            }
            _ => None,
        };
        let mut a = para_anotar(
            f,
            &e,
            en_capa,
            flecha,
            cadena(args, "texto"),
            cadena(args, "color"),
        )?;
        if giro != 0.0 {
            a["giro"] = json!(giro);
        }
        Ok(a)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn las_medidas_van_a_lo_que_aprovecha_cada_modelo() {
        // Una pantalla 1920×1080: Claude la deja entera; DeepSeek, a 1,69 Mpx.
        assert_eq!(medidas(1920, 1080, CLAUDE), (1920, 1080, 1.0));
        let (w, h, k) = medidas(1920, 1080, DEEPSEEK);
        assert!((w as u64 * h as u64) <= DEEPSEEK.pixeles && k < 1.0);
        assert!(w > 1024, "mas grande que la de antes: {w}");
        // Un 4K con Claude: hasta 1080p de pixeles; nunca se agranda.
        let (w, h, _) = medidas(3840, 2160, CLAUDE);
        assert!((w as u64 * h as u64) <= CLAUDE.pixeles && w <= CLAUDE.lado);
        assert_eq!(medidas(800, 600, CLAUDE), (800, 600, 1.0));
        // Una zona pequeña se agranda lo que cabe, sin pasar del aumento.
        assert_eq!(medidas_de_zona(100.0, 50.0, CLAUDE, 4.0), (400, 200));
        let (w, h) = medidas_de_zona(1000.0, 1000.0, DEEPSEEK, 12.0);
        assert!(w as u64 * h as u64 <= DEEPSEEK.pixeles + 2700);
        assert_eq!(
            medidas_de_zona(5000.0, 10.0, CLAUDE, 3.0).0,
            5000,
            "nunca menos de su tamaño"
        );
        assert!(CLAUDE.de_una_de_varias().pixeles < CLAUDE.pixeles);
        assert_eq!(DEEPSEEK.de_una_de_varias(), DEEPSEEK);
        assert_eq!(DEEPSEEK.tokens(4000, 4000), 1024);
        assert_eq!(Presupuesto::de(true), DEEPSEEK);
    }

    #[test]
    fn los_mapas_van_y_vuelven_con_aumento_desplazamiento_y_giro() {
        let m = MapaAfin::escalar(2.5)
            .luego(MapaAfin::mover(-30.0, 12.0))
            .luego(MapaAfin::girar(90.0, 50.0, 50.0));
        let inv = m.inversa().unwrap();
        for (x, y) in [(0.0, 0.0), (10.0, 20.0), (-7.5, 300.0)] {
            let (a, b) = m.aplicar(x, y);
            let (x2, y2) = inv.aplicar(a, b);
            assert!(cerca(x, x2) && cerca(y, y2), "{x},{y} → {x2},{y2}");
        }
        assert!(cerca(m.escala(), 2.5));
        let k = MapaAfin::de_cajas(
            Caja::nueva(0.0, 0.0, 100.0, 50.0),
            Caja::nueva(10.0, 20.0, 30.0, 30.0),
        );
        assert_eq!(k.aplicar(100.0, 50.0), (30.0, 30.0));
        // Caso negativo: un mapa que aplasta no se invierte.
        assert!(MapaAfin::escalar(0.0).inversa().is_none());
    }

    #[test]
    fn la_rejilla_nombra_sus_celdas() {
        let r = rejilla(1600, 900);
        assert_eq!(r.filas, 8);
        assert_eq!(r.columnas, 15);
        let c = r.celda("b3").unwrap();
        assert!(cerca(c.x0, r.celda_ancho) && cerca(c.y1, 3.0 * r.celda_alto));
        let rango = r.celda("B2:D4").unwrap();
        assert!(cerca(rango.x1, 4.0 * r.celda_ancho));
        // Casos negativos: fuera de la rejilla o mal escrita.
        assert_eq!(r.celda("Z1"), None);
        assert_eq!(r.celda("A99"), None);
        assert_eq!(r.celda("3B"), None);
        assert!(r.texto().contains("columnas A–O"));
        // Pintada: cambia pixeles, en las rayas y los rotulos.
        let (w, h) = (800u32, 450u32);
        let mut img = vec![255u8; (w * h * 4) as usize];
        let r = rejilla(w, h);
        pintar_rejilla(&mut img, w, h, &r);
        let x = r.celda_ancho.round() as usize;
        let i = (255 * w as usize + x) * 4;
        assert!(img[i + 1] < 200, "la raya de la columna B se ve");
        assert!(
            img.chunks(4).any(|p| p[0] > 200 && p[1] < 60),
            "y algun rotulo"
        );
        // Una imagen corta (sin sitio) no revienta.
        pintar_rejilla(&mut [0u8; 4], 10, 10, &r);
    }

    /// Una captura de una ventana de 2000×1200 a la mitad (1000×600), con dos
    /// hojas de 1400×1980 a 0,25 px por unidad, la segunda debajo.
    fn mirado() -> (Registro, Captura) {
        let mut r = Registro::default();
        let hoja = |i: usize, y: f64| Encaje {
            documento: Some("C:/x.pdf".into()),
            parte: Some(i),
            caja: Caja::nueva(0.0, 0.0, 1400.0, 1980.0),
            a_ventana: MapaAfin::escalar(0.25).luego(MapaAfin::mover(800.0, y)),
        };
        let c = r.nueva_captura(NuevaCaptura {
            ancho: 1000,
            alto: 600,
            escala: 0.5,
            ventana: (2000, 1200),
            encajes: vec![hoja(0, -200.0), hoja(1, 320.0)],
            rejilla: None,
            titulo: "x.pdf".into(),
            clave: 7,
        });
        (r, c)
    }

    #[test]
    fn de_la_captura_a_la_hoja_en_su_sitio() {
        let (r, c) = mirado();
        assert_eq!(c.id, "C1");
        // El pixel (450, 100) de la captura es (900, 200) de la ventana: la
        // hoja 1, en (400, 1600) de su capa.
        let (e, p) = a_capa(&c, 450.0, 100.0).unwrap();
        assert_eq!(e.parte, Some(0));
        assert!(cerca(p.0, 400.0) && cerca(p.1, 1600.0), "{p:?}");
        // Mas abajo, la segunda.
        let (e, _) = a_capa(&c, 450.0, 300.0).unwrap();
        assert_eq!(e.parte, Some(1));
        // Una caja de la captura, en la capa.
        let (e, k) = caja_en_capa(&c, Caja::nueva(450.0, 300.0, 460.0, 310.0)).unwrap();
        assert_eq!(e.parte, Some(1));
        assert!(cerca(k.ancho(), 80.0) && cerca(k.x0, 400.0), "{k:?}");
        // Casos negativos: fuera del documento no cae en ninguna hoja.
        assert!(a_capa(&c, 10.0, 10.0).is_none());
        assert!(c.texto_de_los_encajes().contains("la página 2 ocupa"));
        // Origen: la captura, o una zona por su id.
        let o = r.origen(None).unwrap();
        assert_eq!((o.ancho, o.nivel), (1000, 0));
        assert!(r.origen(Some("zona:Z9")).unwrap_err().contains("Z9"));
        assert!(
            Registro::default()
                .origen(None)
                .unwrap_err()
                .contains("ver_pantalla")
        );
    }

    #[test]
    fn las_zonas_dentro_de_zonas_guardan_su_mapa_a_la_captura() {
        let (mut r, c) = mirado();
        let o = r.origen(Some("captura")).unwrap();
        // Lo pedido de varias formas.
        let k = caja_pedida(
            &o,
            &Pedida {
                x: Some(400.0),
                y: Some(100.0),
                ancho: Some(100.0),
                alto: Some(50.0),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(k, Caja::nueva(400.0, 100.0, 500.0, 150.0));
        let circulo = caja_pedida(
            &o,
            &Pedida {
                cx: Some(50.0),
                cy: Some(60.0),
                radio: Some(10.0),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(circulo, Caja::nueva(40.0, 50.0, 60.0, 70.0));
        let punto = caja_pedida(
            &o,
            &Pedida {
                x: Some(500.0),
                y: Some(300.0),
                aumento: Some(4.0),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(cerca(punto.ancho(), 250.0) && cerca(punto.centro().0, 500.0));
        assert!(caja_pedida(&o, &Pedida::default()).is_err());
        let celda = caja_pedida(
            &o,
            &Pedida {
                celda: Some("A1".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(cerca(celda.x0, 0.0) && celda.x1 > 0.0);
        // Metida en la imagen: corrida hacia dentro.
        assert_eq!(
            dentro(Caja::nueva(950.0, -20.0, 1050.0, 30.0), 1000, 600),
            Caja::nueva(900.0, 0.0, 1000.0, 50.0)
        );
        // Una zona de 400×200 que enseña esa caja de 100×50: ×4.
        let z = r.nueva_zona(
            400,
            200,
            MapaAfin::de_cajas(Caja::nueva(0.0, 0.0, 400.0, 200.0), k),
            &c.id,
            1,
            "de la pantalla".into(),
        );
        assert_eq!(z.id, "Z1");
        assert!(cerca(z.aumento(), 4.0));
        assert_eq!(z.en_captura(), k);
        // Y dentro de ella, otra: su mapa va a la captura pasando por Z1.
        let o2 = r.origen(Some("Z1")).unwrap();
        assert_eq!(o2.nivel, 1);
        let sub = Caja::nueva(100.0, 50.0, 200.0, 100.0);
        let a_cap =
            MapaAfin::de_cajas(Caja::nueva(0.0, 0.0, 400.0, 200.0), sub).luego(o2.a_captura);
        let z2 = r.nueva_zona(400, 200, a_cap, &c.id, 2, "de la pantalla".into());
        assert!(cerca(z2.aumento(), 16.0));
        assert_eq!(z2.en_captura(), Caja::nueva(425.0, 112.5, 450.0, 125.0));
        // Los cuadrantes cubren la imagen con su solape.
        let q = cuadrantes(1000, 600, 0.08);
        assert_eq!(q[0].1.x0, 0.0);
        assert_eq!(q[3].1.x1, 1000.0);
        assert!(q[0].1.x1 > q[1].1.x0, "se solapan");
    }

    #[test]
    fn se_olvidan_las_capturas_viejas_y_sus_zonas() {
        let (mut r, c) = mirado();
        r.nueva_zona(10, 10, MapaAfin::IDENTIDAD, &c.id, 1, String::new());
        for _ in 0..MAX_CAPTURAS {
            r.nueva_captura(NuevaCaptura {
                ancho: 10,
                alto: 10,
                escala: 1.0,
                ventana: (10, 10),
                encajes: Vec::new(),
                rejilla: None,
                titulo: String::new(),
                clave: 0,
            });
        }
        assert!(r.origen(Some("Z1")).unwrap_err().contains("olvidada"));
        assert_eq!(r.ultima().unwrap().id, format!("C{}", MAX_CAPTURAS + 1));
    }
}

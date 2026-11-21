//! **El perfil (la elevacion) de una linea o de unos puntos** (Android
//! 0.239, `PerfilDelReplanteo.kt`; el usuario: «la posibilidad de ver los
//! puntos pero en elevacion, para ver, si un grupo de puntos que conecto,
//! que pendientes tiene en porcentaje»).
//!
//! - En horizontal, la **progresiva**: la distancia en planta acumulada a lo
//!   largo de la linea (`0+012.50`); en vertical, la **cota** Z.
//! - Cada **tramo**: distancia horizontal, desnivel y **pendiente en %** con
//!   signo en el sentido de la linea (+ sube, − baja). Un tramo con un punto
//!   **sin Z** no se inventa: queda «sin Z» y no entra en las cuentas. Un
//!   tramo sin distancia horizontal (dos puntos en la misma vertical) no
//!   tiene pendiente: es **vertical** (infinita) o nulo.
//! - De toda la linea: longitud en planta y real (3D), desnivel, subida y
//!   bajada acumuladas, **pendiente media** (ponderada por la distancia
//!   horizontal: Σ desnivel / Σ horizontal de los tramos con Z) y
//!   **pendiente total** (del primero al ultimo con cota), cota maxima y
//!   minima.
//! - La **exageracion vertical** (1×, 2×, 5×, 10× o automatica) y los
//!   **umbrales** de color (suave / moderada / fuerte), que se guardan por
//!   linea ([`Guardado`]) y viajan en el `.replanteo.json`.
//!
//! Ver `docs/replanteo-que-viaja.md` (§ 6).

use crate::cuentas;
use crate::puntos::Punto;

/// Menos que esto (en metros) es «la misma vertical».
const CERO: f64 = 1e-9;

/// Un punto del perfil y su progresiva (metros en planta desde el primero).
#[derive(Debug, Clone, PartialEq)]
pub struct Vertice {
    pub punto: Punto,
    pub progresiva: f64,
    pub indice: usize,
}

impl Vertice {
    pub fn cota(&self) -> Option<f64> {
        self.punto.cota
    }
}

/// Que tiene un tramo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Normal,
    SinZ,
    Vertical,
    Nulo,
}

/// Un tramo, de `desde` a `hasta` en el sentido del perfil. `pendiente` en %
/// (`None` sin Z o sin distancia horizontal); `desnivel`, `None` sin Z;
/// `real`, la distancia en 3D (`None` sin Z).
#[derive(Debug, Clone, PartialEq)]
pub struct Tramo {
    pub desde: Vertice,
    pub hasta: Vertice,
    pub horizontal: f64,
    pub azimut: f64,
    pub desnivel: Option<f64>,
    pub estado: Estado,
    pub pendiente: Option<f64>,
    pub real: Option<f64>,
}

impl Tramo {
    pub fn nuevo(desde: Vertice, hasta: Vertice) -> Tramo {
        let horizontal = cuentas::distancia(&desde.punto, &hasta.punto);
        let azimut = cuentas::azimut_entre(&desde.punto, &hasta.punto);
        let desnivel = cuentas::desnivel(&desde.punto, &hasta.punto);
        let estado = match desnivel {
            None => Estado::SinZ,
            Some(d) if horizontal < CERO => {
                if d.abs() < CERO {
                    Estado::Nulo
                } else {
                    Estado::Vertical
                }
            }
            Some(_) => Estado::Normal,
        };
        let pendiente = match (estado, desnivel) {
            (Estado::Normal, Some(d)) => Some(d / horizontal * 100.0),
            _ => None,
        };
        let real = desnivel.map(|d| horizontal.hypot(d));
        Tramo {
            desde,
            hasta,
            horizontal,
            azimut,
            desnivel,
            estado,
            pendiente,
            real,
        }
    }
}

/// El primero con el valor mas alto (`maxByOrNull` de Kotlin).
fn el_mayor<'a>(v: impl Iterator<Item = (&'a Vertice, f64)>, mayor: bool) -> Option<&'a Vertice> {
    let mut mejor: Option<(&Vertice, f64)> = None;
    for (x, c) in v {
        let gana = match mejor {
            None => true,
            Some((_, m)) => {
                if mayor {
                    c > m
                } else {
                    c < m
                }
            }
        };
        if gana {
            mejor = Some((x, c));
        }
    }
    mejor.map(|(x, _)| x)
}

/// **El perfil entero**: sus vertices en orden (el primero repetido al final
/// si la linea es cerrada) y sus tramos.
#[derive(Debug, Clone, PartialEq)]
pub struct Perfil {
    pub vertices: Vec<Vertice>,
    pub cerrada: bool,
    pub tramos: Vec<Tramo>,
}

impl Perfil {
    pub fn nuevo(vertices: Vec<Vertice>, cerrada: bool) -> Perfil {
        let tramos = vertices
            .windows(2)
            .map(|w| Tramo::nuevo(w[0].clone(), w[1].clone()))
            .collect();
        Perfil {
            vertices,
            cerrada,
            tramos,
        }
    }

    /// Lo largo en planta.
    pub fn planta(&self) -> f64 {
        self.vertices.last().map(|v| v.progresiva).unwrap_or(0.0)
    }

    /// Lo largo en 3D de los tramos con Z.
    pub fn real(&self) -> f64 {
        self.tramos.iter().map(|t| t.real.unwrap_or(0.0)).sum()
    }

    /// Lo largo en planta de los tramos sin Z (que no estan en [`Perfil::real`]).
    pub fn planta_sin_z(&self) -> f64 {
        self.tramos
            .iter()
            .filter(|t| t.estado == Estado::SinZ)
            .map(|t| t.horizontal)
            .sum()
    }

    pub fn con_cota(&self) -> Vec<&Vertice> {
        self.vertices
            .iter()
            .filter(|v| v.cota().is_some())
            .collect()
    }

    pub fn maxima(&self) -> Option<&Vertice> {
        el_mayor(
            self.vertices
                .iter()
                .filter_map(|v| v.cota().map(|c| (v, c))),
            true,
        )
    }

    pub fn minima(&self) -> Option<&Vertice> {
        el_mayor(
            self.vertices
                .iter()
                .filter_map(|v| v.cota().map(|c| (v, c))),
            false,
        )
    }

    /// Lo que sube, sumado tramo a tramo (los con Z).
    pub fn subida(&self) -> f64 {
        self.tramos
            .iter()
            .map(|t| t.desnivel.unwrap_or(0.0).max(0.0))
            .sum()
    }

    /// Lo que baja (negativo).
    pub fn bajada(&self) -> f64 {
        self.tramos
            .iter()
            .map(|t| t.desnivel.unwrap_or(0.0).min(0.0))
            .sum()
    }

    /// Del primero al ultimo con cota (`None` si no hay dos).
    pub fn desnivel(&self) -> Option<f64> {
        let c = self.con_cota();
        if c.len() < 2 {
            return None;
        }
        Some(c[c.len() - 1].cota()? - c[0].cota()?)
    }

    /// **La pendiente media**, ponderada por la distancia horizontal:
    /// Σ desnivel / Σ horizontal de los tramos con pendiente (los sin Z,
    /// verticales o nulos fuera), en %. `None` si no hay ninguno.
    pub fn media(&self) -> Option<f64> {
        let buenos: Vec<&Tramo> = self
            .tramos
            .iter()
            .filter(|t| t.estado == Estado::Normal)
            .collect();
        let h: f64 = buenos.iter().map(|t| t.horizontal).sum();
        if h < CERO {
            return None;
        }
        let d: f64 = buenos.iter().map(|t| t.desnivel.unwrap_or(0.0)).sum();
        Some(d / h * 100.0)
    }

    /// **La pendiente total**: el desnivel del primero al ultimo con cota
    /// sobre la progresiva entre ellos, en %.
    pub fn total(&self) -> Option<f64> {
        let c = self.con_cota();
        if c.len() < 2 {
            return None;
        }
        let (a, b) = (c[0], c[c.len() - 1]);
        let h = b.progresiva - a.progresiva;
        if h < CERO {
            return None;
        }
        Some((b.cota()? - a.cota()?) / h * 100.0)
    }

    /// Los trozos seguidos con cota (un punto sin Z corta), para dibujar el
    /// terreno.
    pub fn trozos_con_z(&self) -> Vec<Vec<&Vertice>> {
        let mut r: Vec<Vec<&Vertice>> = Vec::new();
        let mut abierto = false;
        for v in &self.vertices {
            if v.cota().is_none() {
                abierto = false;
                continue;
            }
            if !abierto {
                r.push(Vec::new());
                abierto = true;
            }
            if let Some(t) = r.last_mut() {
                t.push(v);
            }
        }
        r
    }

    /// El mismo perfil al reves (las progresivas desde el otro extremo).
    pub fn invertido(&self) -> Perfil {
        let ps: Vec<Punto> = self
            .vertices
            .iter()
            .rev()
            .map(|v| v.punto.clone())
            .collect();
        let p = de(&ps, false);
        Perfil {
            cerrada: self.cerrada,
            ..p
        }
    }

    pub fn primero(&self) -> Option<&Punto> {
        self.vertices.first().map(|v| &v.punto)
    }

    pub fn ultimo(&self) -> Option<&Punto> {
        self.vertices.last().map(|v| &v.punto)
    }
}

/// **El perfil de `puntos`** en ese orden; `cerrada`, con el tramo de vuelta
/// al primero (de tres puntos o mas). Dos seguidos iguales (el mismo nombre)
/// cuentan una vez.
pub fn de(puntos: &[Punto], cerrada: bool) -> Perfil {
    let mut limpios: Vec<&Punto> = Vec::new();
    for p in puntos {
        if limpios.last().map(|l| &l.nombre) != Some(&p.nombre) {
            limpios.push(p);
        }
    }
    let cierra = cerrada && limpios.len() > 2;
    if cierra {
        limpios.push(limpios[0]);
    }
    let mut acumulada = 0.0;
    let mut vs = Vec::with_capacity(limpios.len());
    for (i, p) in limpios.iter().enumerate() {
        if i > 0 {
            acumulada += cuentas::distancia(limpios[i - 1], p);
        }
        vs.push(Vertice {
            punto: (*p).clone(),
            progresiva: acumulada,
            indice: i,
        });
    }
    Perfil::nuevo(vs, cierra)
}

// ------------------------------------------------------------- lo que se guarda

/// Exageracion automatica: la que hace que el perfil llene el sitio que hay.
pub const AUTO: f64 = 0.0;

/// Las exageraciones que se eligen con un toque (y [`AUTO`]).
pub const EXAGERACIONES: [f64; 4] = [1.0, 2.0, 5.0, 10.0];

pub const SUAVE: f64 = 5.0;
pub const FUERTE: f64 = 10.0;

/// **Lo que se recuerda de un perfil** (por linea, o del archivo para los
/// demas): la exageracion ([`AUTO`] o la elegida), si se mira al reves y los
/// umbrales de color en % (`suave`: por debajo, suave; `fuerte`: desde ahi,
/// fuerte; en medio, moderada).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guardado {
    pub exageracion: f64,
    pub invertido: bool,
    pub suave: f64,
    pub fuerte: f64,
}

impl Default for Guardado {
    fn default() -> Self {
        Guardado {
            exageracion: AUTO,
            invertido: false,
            suave: SUAVE,
            fuerte: FUERTE,
        }
    }
}

/// Como de fuerte es una pendiente, para su color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Suave,
    Moderada,
    Fuerte,
    SinZ,
}

pub fn clase(t: &Tramo, g: &Guardado) -> Clase {
    match t.estado {
        Estado::SinZ => Clase::SinZ,
        Estado::Vertical => Clase::Fuerte,
        Estado::Nulo => Clase::Suave,
        Estado::Normal => {
            let p = t.pendiente.unwrap_or(0.0).abs();
            if p < g.suave {
                Clase::Suave
            } else if p < g.fuerte {
                Clase::Moderada
            } else {
                Clase::Fuerte
            }
        }
    }
}

/// Unos umbrales escritos a mano, si tienen sentido (los dos ≥ 0 y el suave
/// menor que el fuerte).
pub fn umbrales(suave: &str, fuerte: &str) -> Option<(f64, f64)> {
    let leer = |t: &str| t.trim().replace(',', ".").parse::<f64>().ok();
    let s = leer(suave)?;
    let f = leer(fuerte)?;
    if s < 0.0 || f <= s || !s.is_finite() || !f.is_finite() {
        return None;
    }
    Some((s, f))
}

/// **La exageracion automatica**: la que pone el desnivel en el 60 % del
/// alto con el largo en el 90 % del ancho, redondeada hacia abajo a 1, 2 o 5
/// por una potencia de diez; entre 1 y 1000. Sin desnivel, 1.
pub fn exageracion_auto(largo: f64, rango_z: f64, ancho: f64, alto: f64) -> f64 {
    // Con un NaN tambien sale 1.
    if !(largo > CERO && rango_z > CERO && ancho > 0.0 && alto > 0.0) {
        return 1.0;
    }
    let v = (alto * 0.6 / rango_z) / (ancho * 0.9 / largo);
    if v <= 1.0 {
        return 1.0;
    }
    let e = v.log10().floor();
    let base = 10f64.powf(e);
    let f = v / base;
    let m = if f >= 5.0 {
        5.0
    } else if f >= 2.0 {
        2.0
    } else {
        1.0
    };
    (m * base).clamp(1.0, 1000.0)
}

/// Lo util de `ancho` × `alto` con `margenes` (izquierda, arriba, derecha y
/// abajo), al menos 40 px.
fn util(ancho: f32, alto: f32, margenes: [f32; 4]) -> (f64, f64) {
    (
        f64::from((ancho - margenes[0] - margenes[2]).max(40.0)),
        f64::from((alto - margenes[1] - margenes[3]).max(40.0)),
    )
}

fn rango_de_cotas(p: &Perfil) -> (f64, f64) {
    let cotas: Vec<f64> = p.vertices.iter().filter_map(Vertice::cota).collect();
    if cotas.is_empty() {
        return (0.0, 0.0);
    }
    (
        cotas.iter().copied().fold(f64::INFINITY, f64::min),
        cotas.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    )
}

/// La exageracion con que se ve `p` en `ancho` × `alto` pixeles con
/// `margenes`: `g`, o la automatica si es [`AUTO`].
pub fn exageracion_de(p: &Perfil, g: f64, ancho: f32, alto: f32, margenes: [f32; 4]) -> f64 {
    if g != AUTO {
        return g;
    }
    let (w, h) = util(ancho, alto, margenes);
    let (z0, z1) = rango_de_cotas(p);
    exageracion_auto(p.planta().max(1.0), z1 - z0, w, h)
}

/// El texto de una exageracion: «×5», «×2.5».
pub fn texto_de_exageracion(v: f64) -> String {
    if v == v.floor() {
        format!("×{}", v as i64)
    } else {
        let t = format!("{v:.2}");
        format!("×{}", t.trim_end_matches('0').trim_end_matches('.'))
    }
}

// ------------------------------------------------------------- los textos

/// **La progresiva** a la manera de obra: `0+012.50`, `1+250.00`
/// (kilometros + metros).
pub fn progresiva(m: f64, decimales: usize) -> String {
    let potencia = 10f64.powi(decimales as i32);
    let total = (m.abs() * potencia).round() as i64;
    let mil = (1000.0 * potencia) as i64;
    let km = total / mil;
    let resto = (total - km * mil) as f64 / potencia;
    let signo = if m < 0.0 && total > 0 { "-" } else { "" };
    let metros = if decimales == 0 {
        format!("{:03}", resto as i64)
    } else {
        format!("{resto:0ancho$.decimales$}", ancho = 4 + decimales)
    };
    format!("{signo}{km}+{metros}")
}

/// Una pendiente en %, con signo siempre: `+2.50 %`, `-12.00 %`.
pub fn texto_de_pendiente(p: f64, decimales: usize) -> String {
    cuentas::con_signo(p, decimales) + " %"
}

/// La pendiente de un tramo como se escribe: la cifra, `+∞`/`-∞` vertical,
/// `None` sin Z o sin distancia.
pub fn texto_del_tramo(t: &Tramo, decimales: usize) -> Option<String> {
    match t.estado {
        Estado::Normal => Some(texto_de_pendiente(t.pendiente?, decimales)),
        Estado::Vertical => Some(format!("{} %", if t.desnivel? > 0.0 { "+∞" } else { "-∞" })),
        _ => None,
    }
}

/// **Un tramo en una linea**: «A1 → A2 · 10.000 m · 45°00'00" · ΔZ +1.250 ·
/// +12.50 %» (o `sin_z`, o la pendiente infinita con `vertical`). Lo de la
/// ficha de una linea y la lista de tramos del perfil.
pub fn texto_de_tramo(t: &Tramo, decimales: usize, sin_z: &str, vertical: &str) -> String {
    let mut s = format!(
        "{} → {} · {} m",
        t.desde.punto.nombre,
        t.hasta.punto.nombre,
        cuentas::metros(t.horizontal, decimales)
    );
    if t.horizontal > 0.0 {
        s.push_str(" · ");
        s.push_str(&cuentas::dms(t.azimut, 0));
    }
    if let Some(d) = t.desnivel {
        s.push_str(" · ΔZ ");
        s.push_str(&cuentas::con_signo(d, decimales));
    }
    s.push_str(" · ");
    match t.estado {
        Estado::SinZ => s.push_str(sin_z),
        Estado::Vertical => {
            s.push_str(&texto_del_tramo(t, 2).unwrap_or_default());
            s.push_str(&format!(" ({vertical})"));
        }
        Estado::Nulo => s.push('—'),
        Estado::Normal => s.push_str(&texto_del_tramo(t, 2).unwrap_or_default()),
    }
    s
}

/// El sentido: «A1 → A4».
pub fn sentido(p: &Perfil) -> String {
    format!(
        "{} → {}",
        p.primero().map(|x| x.nombre.as_str()).unwrap_or(""),
        p.ultimo().map(|x| x.nombre.as_str()).unwrap_or("")
    )
}

/// Un umbral como se escribe: «5», «2.5».
pub fn texto_de_umbral(v: f64) -> String {
    if v == v.floor() {
        (v as i64).to_string()
    } else {
        let t = cuentas::metros(v, 2);
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn campo(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// **El perfil en CSV**: una fila por punto con su progresiva (`0+012.50` y
/// en metros), su cota y lo del tramo que llega a el: distancia horizontal,
/// desnivel y pendiente en % (vacios en el primero). `sin_z` y `vertical`:
/// el texto de la nota para esos tramos (en el idioma de la app). Con
/// cabecera, comas y punto decimal.
pub fn csv(p: &Perfil, decimales: usize, sin_z: &str, vertical: &str) -> String {
    let mut s =
        String::from("Punto,Progresiva,Acumulada,Cota,Distancia,Desnivel,Pendiente_%,Nota\n");
    let m = |v: f64| cuentas::metros(v, decimales);
    for v in &p.vertices {
        let t = v.indice.checked_sub(1).and_then(|i| p.tramos.get(i));
        let nota = match t.map(|t| t.estado) {
            Some(Estado::SinZ) => sin_z,
            Some(Estado::Vertical) => vertical,
            _ => "",
        };
        let cota = v
            .punto
            .texto_cota
            .clone()
            .or_else(|| v.cota().map(m))
            .unwrap_or_default();
        let fila = [
            campo(&v.punto.nombre),
            progresiva(v.progresiva, decimales),
            m(v.progresiva),
            cota,
            t.map(|t| m(t.horizontal)).unwrap_or_default(),
            t.and_then(|t| t.desnivel)
                .map(|d| cuentas::con_signo(d, decimales))
                .unwrap_or_default(),
            t.and_then(|t| t.pendiente)
                .map(|x| cuentas::con_signo(x, 2))
                .unwrap_or_default(),
            campo(nota),
        ];
        s.push_str(&fila.join(","));
        s.push('\n');
    }
    s
}

// ------------------------------------------------------------- el encuadre

/// **El encuadre del perfil** en la pantalla: el centro (progresiva, cota),
/// la escala horizontal en pixeles por metro y la `exageracion` (la vertical
/// es escala × exageracion). `ancho` y `alto` en pixeles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encuadre {
    pub centro_x: f64,
    pub centro_z: f64,
    pub escala: f64,
    pub exageracion: f64,
    pub ancho: f32,
    pub alto: f32,
    pub listo: bool,
}

impl Default for Encuadre {
    fn default() -> Self {
        Encuadre {
            centro_x: 0.0,
            centro_z: 0.0,
            escala: 1.0,
            exageracion: 1.0,
            ancho: 0.0,
            alto: 0.0,
            listo: false,
        }
    }
}

impl Encuadre {
    pub fn x(&self, progresiva: f64) -> f32 {
        ((progresiva - self.centro_x) * self.escala + f64::from(self.ancho / 2.0)) as f32
    }

    pub fn y(&self, cota: f64) -> f32 {
        (f64::from(self.alto / 2.0) - (cota - self.centro_z) * self.escala * self.exageracion)
            as f32
    }

    pub fn progresiva(&self, x: f32) -> f64 {
        self.centro_x + f64::from(x - self.ancho / 2.0) / self.escala
    }

    pub fn cota(&self, y: f32) -> f64 {
        self.centro_z + f64::from(self.alto / 2.0 - y) / (self.escala * self.exageracion)
    }

    /// Todo `p` a la vista con la exageracion `g` ([`AUTO`]: la que llena el
    /// sitio). `margenes`: izquierda, arriba, derecha y abajo en pixeles.
    pub fn encuadrar(&mut self, p: &Perfil, g: f64, margenes: [f32; 4]) {
        if self.ancho <= 0.0 || self.alto <= 0.0 {
            return;
        }
        let (w, h) = util(self.ancho, self.alto, margenes);
        let largo = p.planta().max(1.0);
        let (z0, z1) = rango_de_cotas(p);
        let rango = z1 - z0;
        self.exageracion = exageracion_de(p, g, self.ancho, self.alto, margenes);
        self.escala = (w / largo).min(if rango > CERO {
            h / (rango * self.exageracion)
        } else {
            w / largo
        });
        // El centro del trozo util (los margenes no son iguales).
        self.centro_x = largo / 2.0 - f64::from((margenes[0] - margenes[2]) / 2.0) / self.escala;
        self.centro_z = (z0 + z1) / 2.0
            + f64::from((margenes[1] - margenes[3]) / 2.0) / (self.escala * self.exageracion);
        self.listo = true;
    }

    /// Acerca `factor` veces dejando quieto el sitio (`fx`, `fy`) de la
    /// pantalla.
    pub fn acercar(&mut self, factor: f32, fx: f32, fy: f32) {
        let (px, pz) = (self.progresiva(fx), self.cota(fy));
        self.escala = (self.escala * f64::from(factor)).clamp(1e-4, 1e5);
        self.centro_x += px - self.progresiva(fx);
        self.centro_z += pz - self.cota(fy);
    }

    pub fn mover(&mut self, dx: f32, dy: f32) {
        self.centro_x -= f64::from(dx) / self.escala;
        self.centro_z += f64::from(dy) / (self.escala * self.exageracion);
    }

    /// El vertice mas cercano a (`sx`, `sy`) a menos de `radio` pixeles (los
    /// sin Z, a media altura).
    pub fn cercano<'a>(&self, p: &'a Perfil, sx: f32, sy: f32, radio: f32) -> Option<&'a Vertice> {
        let mut mejor: Option<(&Vertice, f64)> = None;
        for v in &p.vertices {
            let y = v.cota().map(|c| self.y(c)).unwrap_or(self.alto / 2.0);
            let d = f64::from(self.x(v.progresiva) - sx).hypot(f64::from(y - sy));
            if mejor.is_none_or(|(_, m)| d < m) {
                mejor = Some((v, d));
            }
        }
        mejor
            .filter(|(_, d)| *d <= f64::from(radio))
            .map(|(v, _)| v)
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    //! `PerfilDelReplanteoTest.kt` (lo del avance y el DXF, en
    //! `avance::pruebas`).
    use super::*;

    pub(crate) fn p(n: &str, norte: f64, este: f64, cota: Option<f64>) -> Punto {
        Punto {
            nombre: n.into(),
            norte,
            este,
            cota,
            descripcion: String::new(),
            texto_norte: format!("{norte:?}"),
            texto_este: format!("{este:?}"),
            texto_cota: cota.map(|c| format!("{c:?}")),
            linea: 0,
            tomado: false,
        }
    }

    // Inventados: A → B sube 1.5 m en 30 m (+5 %), B → C baja 2 m en 40 m
    // (−5 %), D encima de C (vertical), E sin cota y F otra vez con cota.
    pub(crate) fn a() -> Punto {
        p("A", 1000.0, 2000.0, Some(100.0))
    }
    pub(crate) fn b() -> Punto {
        p("B", 1000.0, 2030.0, Some(101.5))
    }
    pub(crate) fn c() -> Punto {
        p("C", 1040.0, 2030.0, Some(99.5))
    }
    pub(crate) fn d() -> Punto {
        p("D", 1040.0, 2030.0, Some(101.0))
    }
    pub(crate) fn e() -> Punto {
        p("E", 1040.0, 2060.0, None)
    }
    fn f() -> Punto {
        p("F", 1040.0, 2080.0, Some(102.0))
    }

    fn cerca(x: f64, y: f64, tol: f64) {
        assert!((x - y).abs() <= tol, "{x} != {y}");
    }

    fn nombres(p: &Perfil) -> Vec<&str> {
        p.vertices.iter().map(|v| v.punto.nombre.as_str()).collect()
    }

    #[test]
    fn progresivas_pendiente_con_signo_y_longitud_3d() {
        let pf = de(&[a(), b(), c()], false);
        let pr: Vec<f64> = pf.vertices.iter().map(|v| v.progresiva).collect();
        assert_eq!(pr, [0.0, 30.0, 70.0]);
        let t: Vec<String> = pf
            .vertices
            .iter()
            .map(|v| progresiva(v.progresiva, 2))
            .collect();
        assert_eq!(t, ["0+000.00", "0+030.00", "0+070.00"]);
        cerca(pf.tramos[0].pendiente.unwrap(), 5.0, 1e-12);
        cerca(pf.tramos[1].pendiente.unwrap(), -5.0, 1e-12);
        cerca(pf.tramos[0].desnivel.unwrap(), 1.5, 1e-12);
        cerca(pf.planta(), 70.0, 1e-12);
        cerca(pf.real(), 30f64.hypot(1.5) + 40f64.hypot(2.0), 1e-12);
        cerca(pf.desnivel().unwrap(), -0.5, 1e-12);
        cerca(pf.media().unwrap(), -0.5 / 70.0 * 100.0, 1e-12);
        cerca(pf.total().unwrap(), -0.5 / 70.0 * 100.0, 1e-12);
        assert_eq!(pf.maxima().unwrap().punto.nombre, "B");
        assert_eq!(pf.minima().unwrap().punto.nombre, "C");
        cerca(pf.subida(), 1.5, 1e-12);
        cerca(pf.bajada(), -2.0, 1e-12);
        assert_eq!(
            texto_del_tramo(&pf.tramos[0], 2).as_deref(),
            Some("+5.00 %")
        );
        assert_eq!(
            texto_del_tramo(&pf.tramos[1], 2).as_deref(),
            Some("-5.00 %")
        );
    }

    #[test]
    fn la_pendiente_media_se_pondera_por_la_distancia_horizontal() {
        // +10 % en 100 m y −10 % en 10 m: la media simple seria 0; la
        // ponderada, 9 m / 110 m.
        let pf = de(
            &[
                p("X", 0.0, 0.0, Some(0.0)),
                p("Y", 0.0, 100.0, Some(10.0)),
                p("Z", 0.0, 110.0, Some(9.0)),
            ],
            false,
        );
        cerca(pf.tramos[0].pendiente.unwrap(), 10.0, 1e-12);
        cerca(pf.tramos[1].pendiente.unwrap(), -10.0, 1e-12);
        cerca(pf.media().unwrap(), 9.0 / 110.0 * 100.0, 1e-12);
    }

    #[test]
    fn tramos_sin_z_y_verticales_no_se_inventan() {
        let pf = de(&[a(), b(), c(), d(), e(), f()], false);
        let est: Vec<Estado> = pf.tramos.iter().map(|t| t.estado).collect();
        assert_eq!(
            est,
            [
                Estado::Normal,
                Estado::Normal,
                Estado::Vertical,
                Estado::SinZ,
                Estado::SinZ
            ]
        );
        let vertical = &pf.tramos[2];
        assert_eq!(vertical.horizontal, 0.0);
        assert!(
            vertical.pendiente.is_none(),
            "sin distancia horizontal no hay pendiente"
        );
        cerca(vertical.desnivel.unwrap(), 1.5, 1e-12);
        assert_eq!(texto_del_tramo(vertical, 2).as_deref(), Some("+∞ %"));
        assert!(
            pf.tramos[3..]
                .iter()
                .all(|t| t.pendiente.is_none() && t.desnivel.is_none() && t.real.is_none())
        );
        assert!(texto_del_tramo(&pf.tramos[3], 2).is_none());
        // Las cuentas saltan lo sin Z (y lo vertical, en la media).
        cerca(pf.planta(), 120.0, 1e-12);
        cerca(pf.planta_sin_z(), 50.0, 1e-12);
        cerca(pf.real(), 30f64.hypot(1.5) + 40f64.hypot(2.0) + 1.5, 1e-12);
        cerca(pf.media().unwrap(), -0.5 / 70.0 * 100.0, 1e-12);
        // Del primero al ultimo con cota.
        cerca(pf.total().unwrap(), 2.0 / 120.0 * 100.0, 1e-12);
        cerca(pf.subida(), 3.0, 1e-12);
        // Mismo sitio y misma cota: nulo, sin pendiente.
        let a2 = p("A'", 1000.0, 2000.0, Some(100.0));
        let nulo = de(&[a(), a2.clone()], false).tramos[0].clone();
        assert_eq!(nulo.estado, Estado::Nulo);
        assert!(nulo.pendiente.is_none());
        assert!(de(&[a(), a2], false).media().is_none());
        // Todo sin Z: nada que contar.
        let sin_z = de(&[p("1", 0.0, 0.0, None), p("2", 0.0, 10.0, None)], false);
        assert!(sin_z.media().is_none() && sin_z.total().is_none() && sin_z.maxima().is_none());
        assert_eq!(sin_z.real(), 0.0);
    }

    #[test]
    fn invertir_el_sentido_cambia_el_signo_y_las_progresivas() {
        let pf = de(&[a(), b(), c()], false).invertido();
        assert_eq!(nombres(&pf), ["C", "B", "A"]);
        let pr: Vec<f64> = pf.vertices.iter().map(|v| v.progresiva).collect();
        assert_eq!(pr, [0.0, 40.0, 70.0]);
        cerca(pf.tramos[0].pendiente.unwrap(), 5.0, 1e-12);
        cerca(pf.tramos[1].pendiente.unwrap(), -5.0, 1e-12);
        cerca(pf.media().unwrap(), 0.5 / 70.0 * 100.0, 1e-12);
        assert_eq!(nombres(&pf.invertido()), ["A", "B", "C"]);
    }

    #[test]
    fn cerrada_repetidos_seguidos_y_progresivas_largas() {
        let t = de(&[a(), b(), b(), c()], true);
        assert_eq!(nombres(&t), ["A", "B", "C", "A"]);
        cerca(t.planta(), 70.0 + 50.0, 1e-12);
        cerca(t.total().unwrap(), 0.0, 1e-12);
        assert!(t.invertido().cerrada);
        assert_eq!(nombres(&t.invertido()), ["A", "C", "B", "A"]);
        assert_eq!(progresiva(1250.5, 2), "1+250.50");
        assert_eq!(progresiva(999.999, 2), "1+000.00");
        assert_eq!(progresiva(12.5, 0), "0+013");
        assert_eq!(progresiva(12.5, 3), "0+012.500");
    }

    #[test]
    fn colores_por_umbrales_y_exageracion() {
        let g = Guardado::default();
        let tr = |z: f64| {
            de(
                &[p("1", 0.0, 0.0, Some(0.0)), p("2", 0.0, 100.0, Some(z))],
                false,
            )
            .tramos[0]
                .clone()
        };
        assert_eq!(clase(&tr(4.99), &g), Clase::Suave);
        assert_eq!(clase(&tr(-5.0), &g), Clase::Moderada);
        assert_eq!(clase(&tr(12.0), &g), Clase::Fuerte);
        let otros = Guardado {
            suave: 15.0,
            fuerte: 30.0,
            ..g
        };
        assert_eq!(clase(&tr(12.0), &otros), Clase::Suave);
        assert_eq!(clase(&de(&[a(), e()], false).tramos[0], &g), Clase::SinZ);
        assert_eq!(umbrales("2", "8,0"), Some((2.0, 8.0)));
        assert_eq!(umbrales("8", "2"), None, "el suave por debajo del fuerte");
        assert_eq!(umbrales("x", "2"), None);
        // 2 m de desnivel en 100 m, en 1000 × 500: (300 / 2) / (900 / 100) =
        // 16,7 → 10.
        assert_eq!(exageracion_auto(100.0, 2.0, 1000.0, 500.0), 10.0);
        assert_eq!(exageracion_auto(100.0, 0.0, 1000.0, 500.0), 1.0);
        assert_eq!(exageracion_auto(10.0, 50.0, 1000.0, 500.0), 1.0);
        assert_eq!(texto_de_exageracion(5.0), "×5");
        assert_eq!(texto_de_exageracion(2.5), "×2.5");
        assert_eq!(texto_de_umbral(5.0), "5");
        assert_eq!(texto_de_umbral(2.5), "2.5");
    }

    #[test]
    fn el_encuadre_pone_todo_a_la_vista_y_la_exageracion_estira_la_vertical() {
        let pf = de(&[a(), b(), c()], false);
        let mut enc = Encuadre {
            ancho: 1000.0,
            alto: 500.0,
            ..Default::default()
        };
        let m = [60.0, 40.0, 20.0, 30.0];
        enc.encuadrar(&pf, 5.0, m);
        assert_eq!(enc.exageracion, 5.0);
        for v in &pf.vertices {
            assert!((59.0..=981.0).contains(&enc.x(v.progresiva)));
            assert!((39.0..=471.0).contains(&enc.y(v.cota().unwrap())));
        }
        // La pendiente en pantalla es la real por la exageracion.
        let dx = enc.x(30.0) - enc.x(0.0);
        let dy = enc.y(100.0) - enc.y(101.5);
        cerca(f64::from(dy / dx), 0.05 * 5.0, 1e-6);
        assert_eq!(
            enc.cercano(&pf, enc.x(30.0) + 3.0, enc.y(101.5) - 3.0, 20.0)
                .unwrap()
                .punto
                .nombre,
            "B"
        );
        // Caso negativo: lejos de todo, ninguno.
        assert!(enc.cercano(&pf, enc.x(15.0), 5.0, 20.0).is_none());
        enc.encuadrar(&pf, AUTO, m);
        assert_eq!(enc.exageracion, exageracion_de(&pf, AUTO, 1000.0, 500.0, m));
        assert!(enc.exageracion > 1.0);
        // Acercar deja quieto el sitio del raton.
        let antes = (enc.progresiva(300.0), enc.cota(200.0));
        enc.acercar(2.0, 300.0, 200.0);
        cerca(enc.progresiva(300.0), antes.0, 1e-9);
        cerca(enc.cota(200.0), antes.1, 1e-9);
    }

    #[test]
    fn el_perfil_en_csv() {
        let g = p("G, esquina", 1040.0, 2060.0, Some(103.0));
        let csv_ = csv(&de(&[a(), b(), e(), g, d()], false), 3, "sin Z", "vertical");
        assert_eq!(
            csv_,
            "Punto,Progresiva,Acumulada,Cota,Distancia,Desnivel,Pendiente_%,Nota\n\
             A,0+000.000,0.000,100.0,,,,\n\
             B,0+030.000,30.000,101.5,30.000,+1.500,+5.00,\n\
             E,0+080.000,80.000,,50.000,,,sin Z\n\
             \"G, esquina\",0+080.000,80.000,103.0,0.000,,,sin Z\n\
             D,0+110.000,110.000,101.0,30.000,-2.000,-6.67,\n"
        );
        let vertical = csv(&de(&[c(), d()], false), 3, "sin Z", "vert.");
        let fila = vertical.lines().nth(2).unwrap();
        assert!(fila.ends_with(",0.000,+1.500,,vert."), "{fila}");
    }

    #[test]
    fn el_texto_de_un_tramo() {
        let pf = de(&[a(), b(), c(), d(), e()], false);
        assert_eq!(
            texto_de_tramo(&pf.tramos[0], 3, "sin Z", "vertical"),
            "A → B · 30.000 m · 90°00'00\" · ΔZ +1.500 · +5.00 %"
        );
        assert_eq!(
            texto_de_tramo(&pf.tramos[2], 3, "sin Z", "vertical"),
            "C → D · 0.000 m · ΔZ +1.500 · +∞ % (vertical)"
        );
        assert!(texto_de_tramo(&pf.tramos[3], 3, "sin Z", "vertical").ends_with(" · sin Z"));
        assert_eq!(sentido(&pf), "A → E");
    }
}

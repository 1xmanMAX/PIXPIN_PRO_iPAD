//! **El modo paseo del visor 3D** (10-nov-2026, `Paseo.kt` de Android
//! v0.203). El usuario: «un modo como Minecraft, en creativo, para recorrer
//! el modelo como si fuera una construccion; mido 1,8 m». Todo en cuentas
//! puras: la ventana solo le da los mandos y el tiempo, y pinta lo que sale.
//!
//! Dos modos ([`Modo`]):
//! - **Fantasma**: vuela libre, sin gravedad y sin chocar con nada; adelante
//!   es hacia donde se mira.
//! - **Creativo**: anda (con gravedad, sube peldanos de hasta [`PASO`]) o
//!   vuela (sin gravedad, en horizontal como en los juegos de bloques), pero
//!   **nunca atraviesa nada**: el cuerpo es una capsula de [`RADIO`] de
//!   radio y de alto los ojos mas [`CABEZA`], resbala por las paredes, no
//!   sube por un techo ni baja por una losa. El movimiento se parte en trozos
//!   de menos de medio radio, asi ni corriendo se cuela por una pared fina.
//!
//! Las medidas van en metros y se pasan a unidades del modelo con
//! [`Reglas::unidades_por_metro`]. La camara ([`CamaraDePaseo`]) da la
//! matriz como la de la orbita del visor de Windows: por filas (`p * M`) y
//! con la profundidad de Direct3D (0 cerca, 1 lejos).

use crate::choques::{RejillaDeChoques, SopaDeTriangulos};

/// Lo de jugar: el campo de vision, el ojo de pez curvo, el ojo sin saltos,
/// el balanceo, la brujula y el rotulo de la mira.
pub mod juego;

/// Mirar con el raton capturado, como en un juego (sin clic ni arrastrar).
pub mod raton;

/// Lo que se pisa y lo que se choca: una [`RejillaDeChoques`], o lo que
/// digan las pruebas.
pub trait Mundo {
    fn suelo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64>;
    /// Como [`Mundo::suelo`], pero solo lo que es suelo de verdad
    /// ([`es_suelo`]): ni la mesa ni lo alto de un muro.
    fn suelo_firme(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        self.suelo(x, y, z_desde)
    }
    fn techo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64>;
    fn empujar(&self, x: f64, y: f64, alturas: &[f64], r: f64) -> (f64, f64);
}

/// Una rejilla con lo que es suelo de verdad (por elemento) para
/// [`Mundo::suelo_firme`].
pub struct ConFirmes<'a, S> {
    pub rejilla: &'a RejillaDeChoques<S>,
    pub firme: &'a dyn Fn(u32) -> bool,
}

impl<S: SopaDeTriangulos> Mundo for ConFirmes<'_, S> {
    fn suelo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        self.rejilla.suelo(x, y, z_desde)
    }
    fn suelo_firme(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        self.rejilla.suelo_de(x, y, z_desde, Some(self.firme))
    }
    fn techo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        self.rejilla.techo(x, y, z_desde)
    }
    fn empujar(&self, x: f64, y: f64, alturas: &[f64], r: f64) -> (f64, f64) {
        self.rejilla.empujar(x, y, alturas, r)
    }
}

impl<S: SopaDeTriangulos> Mundo for RejillaDeChoques<S> {
    fn suelo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        RejillaDeChoques::suelo(self, x, y, z_desde)
    }
    fn techo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        RejillaDeChoques::techo(self, x, y, z_desde)
    }
    fn empujar(&self, x: f64, y: f64, alturas: &[f64], r: f64) -> (f64, f64) {
        RejillaDeChoques::empujar(self, x, y, alturas, r)
    }
}

/// Fantasma o creativo (ver el modulo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Modo {
    Fantasma,
    #[default]
    Creativo,
}

impl Modo {
    /// El otro modo.
    pub fn otro(self) -> Modo {
        match self {
            Modo::Fantasma => Modo::Creativo,
            Modo::Creativo => Modo::Fantasma,
        }
    }
}

/// Donde esta quien pasea: los pies en (x, y, `pies`), hacia donde mira
/// (`rumbo` desde +X, contra el reloj; `cabeceo` sobre el horizonte) y como
/// se mueve.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cuerpo {
    pub x: f64,
    pub y: f64,
    pub pies: f64,
    pub rumbo: f64,
    pub cabeceo: f64,
    pub vz: f64,
    pub volando: bool,
    pub en_suelo: bool,
    /// Agachado (Android 878b8546): los ojos [`AGACHADO`] mas abajo,
    /// despacio y sin caerse de los bordes.
    pub agachado: bool,
}

/// Los mandos de este momento: `avance` y `lado` (-1..1; lado +1 es la
/// derecha), subir (saltar, o subir volando), bajar (volando) y, como en los
/// juegos de bloques, correr y agacharse (andando: mas bajo, despacio y sin
/// caerse de un borde).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mandos {
    pub avance: f64,
    pub lado: f64,
    pub subir: bool,
    pub bajar: bool,
    pub correr: bool,
    pub agachar: bool,
}

impl Mandos {
    pub fn quieto(&self) -> bool {
        self.avance == 0.0 && self.lado == 0.0 && !self.subir && !self.bajar
    }
}

/// Las reglas del paseo: `ojos` en metros; `suelo_minimo`, el terreno de
/// todo el modelo (unidades), por si debajo no hay nada.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reglas {
    pub unidades_por_metro: f64,
    pub ojos: f64,
    pub modo: Modo,
    pub suelo_minimo: f64,
}

impl Reglas {
    pub fn nuevas(unidades_por_metro: f64) -> Reglas {
        Reglas {
            unidades_por_metro,
            ojos: altura_de_ojos::POR_DEFECTO,
            modo: Modo::Creativo,
            suelo_minimo: f64::NEG_INFINITY,
        }
    }

    /// Lo que mide el cuerpo, en unidades del modelo.
    pub fn alto(&self) -> f64 {
        (self.ojos + CABEZA) * self.unidades_por_metro
    }

    /// Las mismas reglas con el cuerpo agachado (o no): los ojos, y con
    /// ellos la coronilla, [`AGACHADO`] mas abajo.
    pub fn con(&self, agachado: bool) -> Reglas {
        if agachado {
            Reglas {
                ojos: self.ojos - AGACHADO,
                ..*self
            }
        } else {
            *self
        }
    }
}

/// Las velocidades (m/s), como en Android desde el 12-nov-2026: andar es lo
/// que antes era correr; corriendo, [`CORRER`] veces mas; agachado,
/// [`SIGILO`] veces.
pub const ANDAR: f64 = 3.0;
pub const VOLAR: f64 = 8.0;
pub const SUBIR: f64 = 6.0;
pub const CORRER: f64 = 1.5;
pub const SIGILO: f64 = 0.3;
/// Lo que bajan los ojos (y la coronilla) al agacharse, en metros.
pub const AGACHADO: f64 = 0.35;
/// Mas abajo que esto (m) bajo el terreno del modelo no hay suelos: es un
/// punto suelto, y no se cae hasta el.
pub const PROFUNDO: f64 = 50.0;
/// Hasta donde (m) se busca alrededor un sitio donde empezar de pie.
pub const BUSCAR_SITIO: f64 = 2.0;
pub const GRAVEDAD: f64 = 9.81;
pub const SALTO: f64 = 0.55;
pub const PASO: f64 = 0.35;
pub const RADIO: f64 = 0.3;
pub const CABEZA: f64 = 0.1;
/// El pie: cuatro puntos a esta distancia del centro, ademas del centro (no
/// se cae por la junta de dos losas).
pub const PIE: f64 = 0.12;
/// Lo mas que se cae (m/s): de un tejado no se atraviesa el suelo.
pub const CAIDA_MAX: f64 = 40.0;
/// El cabeceo, entre +-89 grados (12-dic-2026, el raton de juego: casi
/// a los pies y casi al cielo, sin darse la vuelta).
pub const CABECEO_MAX: f64 = 89.0 * std::f64::consts::PI / 180.0;

const PUNTOS_DEL_PIE: [(f64, f64); 5] =
    [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];

fn punto(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cruz(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// **La camara del paseo**: el ojo en `ojo` mirando a `rumbo` y `cabeceo`.
/// Campo de vision de 70 grados ([`CamaraDePaseo::FOV`]) y el plano cercano
/// a `cerca` (unos centimetros: pegado a una pared no se corta).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamaraDePaseo {
    pub ojo: [f64; 3],
    pub rumbo: f64,
    pub cabeceo: f64,
    pub cerca: f64,
    pub lejos: f64,
    /// El campo de vision vertical, en radianes ([`juego::CampoDeVision`]).
    pub campo: f64,
}

impl CamaraDePaseo {
    /// El campo vertical si no se dice otro: el natural de una pantalla
    /// cuadrada (Android 1dfc436e; antes 70).
    pub const FOV: f64 = 60.0 * std::f64::consts::PI / 180.0;

    fn adelante(&self) -> [f64; 3] {
        let c = self.cabeceo.cos();
        [
            c * self.rumbo.cos(),
            c * self.rumbo.sin(),
            self.cabeceo.sin(),
        ]
    }

    /// Derecha, arriba y adelante de la pantalla.
    pub fn ejes(&self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let f = self.adelante();
        let r = [self.rumbo.sin(), -self.rumbo.cos(), 0.0];
        (r, cruz(r, f), f)
    }

    /// De mundo (relativo al origen del modelo) a recorte, en filas
    /// (`p * M`), con la profundidad de 0 (cerca) a 1 (lejos).
    pub fn matriz(&self, ancho: u32, alto: u32) -> [[f32; 4]; 4] {
        let (r, u, f) = self.ejes();
        let e = self.ojo;
        let cerca = self.cerca.max(1e-6);
        let lejos = self.lejos.max(cerca * 10.0);
        let campo = if self.campo > 0.01 && self.campo < 3.1 {
            self.campo
        } else {
            Self::FOV
        };
        let ys = 1.0 / (campo / 2.0).tan();
        let xs = ys * alto.max(1) as f64 / ancho.max(1) as f64;
        let q = lejos / (lejos - cerca);
        let v = [
            [r[0], u[0], f[0], 0.0],
            [r[1], u[1], f[1], 0.0],
            [r[2], u[2], f[2], 0.0],
            [-punto(r, e), -punto(u, e), -punto(f, e), 1.0],
        ];
        let p = [
            [xs, 0.0, 0.0, 0.0],
            [0.0, ys, 0.0, 0.0],
            [0.0, 0.0, q, 1.0],
            [0.0, 0.0, -cerca * q, 0.0],
        ];
        let mut m = [[0f32; 4]; 4];
        for (i, fila) in m.iter_mut().enumerate() {
            for (j, c) in fila.iter_mut().enumerate() {
                *c = (0..4).map(|k| v[i][k] * p[k][j]).sum::<f64>() as f32;
            }
        }
        m
    }
}

/// El ojo: los pies mas la altura de los ojos (agachado, mas abajo).
pub fn ojo(c: &Cuerpo, reglas: &Reglas) -> [f64; 3] {
    [
        c.x,
        c.y,
        c.pies + reglas.con(c.agachado).ojos * reglas.unidades_por_metro,
    ]
}

/// La camara de este cuerpo. `centro` y `radio`: los del modelo, para el
/// plano lejano (que se vea entero aunque el fantasma salga fuera).
pub fn camara(c: &Cuerpo, reglas: &Reglas, centro: [f64; 3], radio: f64) -> CamaraDePaseo {
    camara_con(c, reglas, centro, radio, CamaraDePaseo::FOV, None)
}

/// [`camara`] con su `campo` vertical (radianes) y el ojo que se ensena, si
/// no es el del cuerpo tal cual (suavizado en una escalera, con el balanceo
/// de andar).
pub fn camara_con(
    c: &Cuerpo,
    reglas: &Reglas,
    centro: [f64; 3],
    radio: f64,
    campo: f64,
    ojo_mostrado: Option<[f64; 3]>,
) -> CamaraDePaseo {
    let o = ojo_mostrado.unwrap_or_else(|| ojo(c, reglas));
    let d = [o[0] - centro[0], o[1] - centro[1], o[2] - centro[2]];
    let lejos = punto(d, d).sqrt() + radio * 1.2 + 10.0 * reglas.unidades_por_metro;
    let cerca = (0.05 * reglas.unidades_por_metro).max(lejos * 1e-5);
    CamaraDePaseo {
        ojo: o,
        rumbo: c.rumbo,
        cabeceo: c.cabeceo,
        cerca,
        lejos,
        campo,
    }
}

/// Las alturas de las esferas del cuerpo, de encima de un peldano a la
/// coronilla.
pub fn alturas_del_cuerpo(pies: f64, reglas: &Reglas) -> Vec<f64> {
    let e = reglas.unidades_por_metro;
    let r = RADIO * e;
    let abajo = pies + PASO * e + r;
    let arriba = pies + reglas.alto() - r;
    if arriba <= abajo {
        return vec![abajo];
    }
    let n = (((arriba - abajo) / r).ceil() as usize).max(1);
    (0..=n)
        .map(|i| abajo + (arriba - abajo) * i as f64 / n as f64)
        .collect()
}

/// Lo mas alto bajo el pie (el centro y cuatro puntos alrededor) sin pasar
/// de `z_desde`; **si debajo no hay nada** (o solo algo absurdamente hondo,
/// [`PROFUNDO`]), el terreno de todo el modelo, que nunca levanta: como mucho
/// deja donde estan los pies (Android 1dfc436e: en un sotano se andaba por el
/// aire).
pub fn suelo_bajo(m: &dyn Mundo, x: f64, y: f64, z_desde: f64, reglas: &Reglas) -> Option<f64> {
    suelo_bajo_con(m, x, y, z_desde, reglas, z_desde)
}

/// [`suelo_bajo`] con donde estan los `pies`.
pub fn suelo_bajo_con(
    m: &dyn Mundo,
    x: f64,
    y: f64,
    z_desde: f64,
    reglas: &Reglas,
    pies: f64,
) -> Option<f64> {
    let pie = PIE * reglas.unidades_por_metro;
    let mut mejor: Option<f64> = None;
    for (dx, dy) in PUNTOS_DEL_PIE {
        if let Some(z) = m.suelo(x + dx * pie, y + dy * pie, z_desde)
            && mejor.is_none_or(|b| z > b)
        {
            mejor = Some(z);
        }
    }
    let minimo = reglas.suelo_minimo;
    if minimo.is_finite() && mejor.is_none_or(|b| b < minimo - PROFUNDO * reglas.unidades_por_metro)
    {
        let red = minimo.min(pies);
        if red <= z_desde {
            mejor = Some(red);
        }
    }
    mejor
}

/// Si en (x, y) hay algo que pisar a menos de un peldano por debajo de
/// `pies` (para no caerse agachado).
fn hay_suelo_cerca(m: &dyn Mundo, x: f64, y: f64, pies: f64, reglas: &Reglas) -> bool {
    let e = reglas.unidades_por_metro;
    suelo_bajo_con(m, x, y, pies + 1e-4 * e, reglas, pies)
        .is_some_and(|s| pies - s <= (PASO + 0.05) * e)
}

/// Lo mas bajo sobre la cabeza (en un circulo algo menor que el cuerpo).
pub fn techo_sobre(m: &dyn Mundo, x: f64, y: f64, z_desde: f64, reglas: &Reglas) -> Option<f64> {
    let r = RADIO * 0.7 * reglas.unidades_por_metro;
    let mut mejor: Option<f64> = None;
    for (dx, dy) in PUNTOS_DEL_PIE {
        if let Some(z) = m.techo(x + dx * r, y + dy * r, z_desde)
            && mejor.is_none_or(|b| z < b)
        {
            mejor = Some(z);
        }
    }
    mejor
}

/// **Un paso de tiempo** (`dt0` segundos). Sin `mundo` (aun no esta la
/// rejilla) no hay gravedad ni choques. Como en los juegos de bloques
/// (Android 878b8546 y 5eddc8ea): correr, agacharse (mas bajo, despacio y sin
/// caerse de un borde; para levantarse tiene que caber la cabeza) y bajar
/// una escalera sin saltitos.
pub fn paso(
    c0: &Cuerpo,
    mandos: &Mandos,
    dt0: f64,
    reglas0: &Reglas,
    mundo: Option<&dyn Mundo>,
) -> Cuerpo {
    let dt = if dt0.is_finite() {
        dt0.clamp(0.0, 0.1)
    } else {
        0.0
    };
    if dt <= 0.0 {
        return *c0;
    }
    let e = reglas0.unidades_por_metro;
    let (mut avance, mut lado) = (mandos.avance.clamp(-1.0, 1.0), mandos.lado.clamp(-1.0, 1.0));
    let largo = (avance * avance + lado * lado).sqrt();
    if largo > 1.0 {
        avance /= largo;
        lado /= largo;
    }
    let (fx, fy) = (c0.rumbo.cos(), c0.rumbo.sin());
    let (rx, ry) = (c0.rumbo.sin(), -c0.rumbo.cos());
    let vert = f64::from(u8::from(mandos.subir)) - f64::from(u8::from(mandos.bajar));
    let v_vert = SUBIR * e;

    let mundo = match mundo {
        Some(m) if reglas0.modo == Modo::Creativo => m,
        _ => {
            // Fantasma: hacia donde se mira (con el cabeceo), sin nada que pare.
            let v = VOLAR * if mandos.correr { CORRER } else { 1.0 } * e * dt;
            let (cc, sc) = (c0.cabeceo.cos(), c0.cabeceo.sin());
            return Cuerpo {
                x: c0.x + (fx * cc * avance + rx * lado) * v,
                y: c0.y + (fy * cc * avance + ry * lado) * v,
                pies: c0.pies + sc * avance * v + vert * v_vert * dt,
                vz: 0.0,
                volando: true,
                en_suelo: false,
                agachado: false,
                ..*c0
            };
        }
    };

    // Creativo. Agachado: solo andando; y para levantarse tiene que caber la
    // cabeza (bajo una mesa se sigue agachado).
    let holgura = 1e-4 * e;
    let mut agachado = mandos.agachar && !c0.volando;
    if !agachado
        && c0.agachado
        && !c0.volando
        && let Some(t) = techo_sobre(
            mundo,
            c0.x,
            c0.y,
            c0.pies + reglas0.con(true).alto() - holgura,
            reglas0,
        )
        && c0.pies + reglas0.alto() > t
    {
        agachado = true;
    }
    let reglas = &reglas0.con(agachado);
    let ritmo = if agachado {
        SIGILO
    } else if mandos.correr {
        CORRER
    } else {
        1.0
    };
    let vel = if c0.volando { VOLAR } else { ANDAR } * ritmo * e;
    let hx = (fx * avance + rx * lado) * vel * dt;
    let hy = (fy * avance + ry * lado) * vel * dt;
    let mut vz = c0.vz;
    let mut volando = c0.volando;
    if volando {
        vz = vert * v_vert;
    } else {
        if mandos.subir && c0.en_suelo {
            vz = (2.0 * GRAVEDAD * SALTO).sqrt() * e;
        }
        vz = (vz - GRAVEDAD * e * dt).max(-CAIDA_MAX * e);
    }
    let dz = vz * dt;
    let r = RADIO * e;
    let paso_max = PASO * e;
    let alto = reglas.alto();
    let trozos = ((hx.hypot(hy).max(dz.abs()) / (r * 0.5)).ceil() as usize).clamp(1, 200);
    let (mut x, mut y, mut pies) = (c0.x, c0.y, c0.pies);
    let mut en_suelo = false;
    let n = trozos as f64;
    // Lo pisado al empezar cada trozo: agachado, de ahi no se sale a un hueco
    // mas hondo que un peldano.
    let mut apoyado = c0.en_suelo && !volando && vz <= 0.0;
    for _ in 0..trozos {
        // 1. De lado: el cuerpo, sacado de las paredes (resbala por ellas).
        if hx != 0.0 || hy != 0.0 {
            let (mut nx, mut ny) =
                mundo.empujar(x + hx / n, y + hy / n, &alturas_del_cuerpo(pies, reglas), r);
            // Un peldano (o una rampa) delante: se sube si cabe la cabeza; si
            // no, no se pasa.
            let mut nuevos_pies = pies;
            if let Some(s) = suelo_bajo_con(mundo, nx, ny, pies + paso_max, reglas, pies)
                && s > pies
            {
                nuevos_pies = s;
            }
            if let Some(t) = techo_sobre(mundo, nx, ny, pies + alto - holgura, reglas)
                && nuevos_pies + alto > t
            {
                nx = x;
                ny = y;
                nuevos_pies = pies;
            }
            // Agachado no se cae de un borde: se prueba a ir solo en x o solo
            // en y (se resbala a lo largo del borde); si tampoco, quieto.
            if agachado
                && apoyado
                && (nx != x || ny != y)
                && !hay_suelo_cerca(mundo, nx, ny, nuevos_pies, reglas)
            {
                if nx != x && hay_suelo_cerca(mundo, nx, y, pies, reglas) {
                    ny = y;
                } else if ny != y && hay_suelo_cerca(mundo, x, ny, pies, reglas) {
                    nx = x;
                } else {
                    nx = x;
                    ny = y;
                }
                nuevos_pies = pies;
            }
            x = nx;
            y = ny;
            pies = nuevos_pies;
        }
        // 2. Arriba y abajo: lo pisado para y el techo tambien (los rayos no
        // se saltan nada).
        let z = pies + dz / n;
        if (dz < 0.0 || !volando)
            && let Some(s) = suelo_bajo_con(mundo, x, y, pies + holgura, reglas, pies)
            && z <= s
        {
            pies = s;
            vz = 0.0;
            en_suelo = true;
            apoyado = !volando;
            // Volando, al bajar hasta el suelo se aterriza y se anda (como en
            // los juegos de bloques).
            if volando && mandos.bajar {
                volando = false;
            }
            continue;
        }
        if dz > 0.0
            && let Some(t) = techo_sobre(mundo, x, y, pies + alto - holgura, reglas)
            && z + alto > t
        {
            pies = pies.max(t - alto - holgura);
            vz = 0.0;
            continue;
        }
        pies = z;
        if dz != 0.0 {
            apoyado = false;
        }
    }
    if !volando && !en_suelo {
        let s = suelo_bajo_con(mundo, x, y, pies + holgura, reglas, pies);
        en_suelo = s.is_some_and(|s| pies - s <= holgura * 2.0);
        // **Bajar una escalera sin dar saltitos**: si se venia pisando y no
        // se salto, un peldano (o una rampa) hacia abajo se baja pegado al
        // suelo, en vez de caer un instante en cada uno.
        if let Some(s) = s
            && !en_suelo
            && c0.en_suelo
            && c0.vz <= 0.0
            && vz <= 0.0
            && pies - s <= (PASO + 0.05) * e
        {
            pies = s;
            vz = 0.0;
            en_suelo = true;
        }
    }
    Cuerpo {
        x,
        y,
        pies,
        vz,
        volando,
        en_suelo,
        agachado: agachado && !volando,
        ..*c0
    }
}

/// Mirar con el raton: `d_rumbo` y `d_cabeceo` en radianes, el cabeceo
/// entre +-89 grados ([`CABECEO_MAX`]).
pub fn mirar(c: &Cuerpo, d_rumbo: f64, d_cabeceo: f64) -> Cuerpo {
    Cuerpo {
        rumbo: c.rumbo + d_rumbo,
        cabeceo: (c.cabeceo + d_cabeceo).clamp(-CABECEO_MAX, CABECEO_MAX),
        ..*c
    }
}

/// Volar o andar (en creativo).
pub fn alternar_vuelo(c: &Cuerpo) -> Cuerpo {
    Cuerpo {
        volando: !c.volando,
        vz: 0.0,
        agachado: false,
        ..*c
    }
}

/// Cambiar de modo: el creativo empieza volando (que no se caiga de golpe
/// donde lo dejo el fantasma).
pub fn con_modo(c: &Cuerpo, modo: Modo) -> Cuerpo {
    Cuerpo {
        volando: modo == Modo::Creativo || c.volando,
        vz: 0.0,
        ..*c
    }
}

/// **Por donde se empieza**: bajo el centro de lo que se ve (`objetivo`), en
/// el suelo que haya bajo el (sin pasar de la caja de seccion si la hay), o
/// en el nivel mas alto por debajo, o en lo mas bajo del modelo; mirando
/// hacia donde miraba la orbita (`rumbo_de_la_orbita`), en horizontal. El
/// suelo es **uno en el que se cabe de pie** ([`donde_empezar`], Android
/// 1dfc436e: antes era a menudo la cara de abajo de la losa de arriba, un
/// falso techo, una mesa o lo alto de un muro).
pub fn empezar(
    objetivo: [f64; 3],
    rumbo_de_la_orbita: f64,
    caja: [f32; 6],
    seccion: Option<[f32; 6]>,
    mundo: Option<&dyn Mundo>,
    reglas: &Reglas,
    niveles_locales: &[f64],
) -> Cuerpo {
    let x = objetivo[0].clamp(caja[0] as f64, (caja[3] as f64).max(caja[0] as f64));
    let y = objetivo[1].clamp(caja[1] as f64, (caja[4] as f64).max(caja[1] as f64));
    let e = reglas.unidades_por_metro;
    // Desde un peldano por encima del centro de la vista (con la altura de
    // los ojos, un centro a media planta alcanzaba la losa de arriba).
    let mut desde = objetivo[2] + PASO * e;
    if let Some(s) = seccion {
        desde = desde.min(s[5] as f64);
    }
    let sitio = mundo.and_then(|m| donde_empezar(m, x, y, desde, reglas));
    let suelo = sitio
        .map(|s| s[2])
        .or_else(|| {
            niveles_locales
                .iter()
                .copied()
                .filter(|n| *n <= desde && *n >= caja[2] as f64 - e && *n <= caja[5] as f64 + e)
                .fold(None, |a: Option<f64>, n| Some(a.map_or(n, |a| a.max(n))))
        })
        .unwrap_or(caja[2] as f64);
    // La orbita mira hacia (-cos rumbo, -sin rumbo): el paseo, igual.
    let rumbo = (-rumbo_de_la_orbita.sin()).atan2(-rumbo_de_la_orbita.cos());
    Cuerpo {
        x: sitio.map_or(x, |s| s[0]),
        y: sitio.map_or(y, |s| s[1]),
        pies: suelo,
        rumbo,
        cabeceo: 0.0,
        vz: 0.0,
        volando: reglas.modo == Modo::Fantasma,
        en_suelo: true,
        agachado: false,
    }
}

/// **Un sitio donde se cabe de pie** cerca de (x, y), bajando desde
/// `desde`: (x, y, pies) o `None` si no hay nada debajo. El punto pedido y
/// luego anillos alrededor (hasta [`BUSCAR_SITIO`] m); en cada uno, de arriba
/// abajo, el primer suelo de verdad ([`Mundo::suelo_firme`]) con el techo a
/// mas de la altura del cuerpo y sin una pared metida en el. Si no hay, lo
/// primero bajo el punto en que quepa la cabeza; y si tampoco, lo primero.
pub fn donde_empezar(
    m: &dyn Mundo,
    x: f64,
    y: f64,
    desde: f64,
    reglas: &Reglas,
) -> Option<[f64; 3]> {
    let e = reglas.unidades_por_metro;
    let holgura = 1e-4 * e;
    let bajar = |px: f64, py: f64, firme: bool| -> Option<f64> {
        let mut z = desde;
        for _ in 0..64 {
            let s = if firme {
                m.suelo_firme(px, py, z)
            } else {
                m.suelo(px, py, z)
            }?;
            match techo_sobre(m, px, py, s + holgura, reglas) {
                Some(t) if t - s < reglas.alto() => z = s - holgura,
                _ => return Some(s),
            }
        }
        None
    };
    let r = RADIO * e;
    for anillo in 0..=((BUSCAR_SITIO / 0.5) as usize) {
        let n = if anillo == 0 { 1 } else { 8 };
        for k in 0..n {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            let (px, py) = (
                x + a.cos() * anillo as f64 * 0.5 * e,
                y + a.sin() * anillo as f64 * 0.5 * e,
            );
            let Some(s) = bajar(px, py, true) else {
                continue;
            };
            let q = m.empujar(px, py, &alturas_del_cuerpo(s, reglas), r);
            if (q.0 - px).abs() + (q.1 - py).abs() > r * 0.05 {
                continue;
            }
            return Some([px, py, s]);
        }
    }
    let s = bajar(x, y, false).or_else(|| m.suelo(x, y, desde))?;
    Some([x, y, s])
}

/// **Lo que es suelo de verdad** por su clase, para empezar el paseo:
/// losas, cubiertas, escaleras, rampas, pavimentos, cimientos y terreno; y lo
/// que no dice que es (un DWG, un «proxy»). Los muebles, los muros o las
/// vigas no: se puede subir a ellos andando, pero no se empieza encima.
pub fn es_suelo(tipo: &str) -> bool {
    let t = tipo.to_ascii_lowercase();
    if !t.starts_with("ifc") {
        return true;
    }
    [
        "ifcslab",
        "ifcroof",
        "ifcstair",
        "ifcramp",
        "ifccovering",
        "ifcfooting",
        "ifcsite",
        "ifcgeographic",
        "ifccivil",
        "ifcpavement",
        "ifccourse",
        "ifckerb",
        "ifcearthworks",
        "ifcbridge",
        "ifcbuildingelementproxy",
        "ifcproxy",
    ]
    .iter()
    .any(|p| t.starts_with(p))
}

/// **Lo que el cuerpo atraviesa siempre** por su clase: los espacios y los
/// vanos (volumenes que no son construccion) y las **puertas**, que en el
/// modelo estan cerradas y dejarian cada habitacion sin entrada.
pub fn atraviesa(tipo: &str) -> bool {
    let t = tipo.to_ascii_lowercase();
    [
        "ifcspace",
        "ifcopening",
        "ifcvirtual",
        "ifczone",
        "ifcspatialzone",
        "ifcannotation",
        "ifcdoor",
    ]
    .iter()
    .any(|p| t.starts_with(p))
}

/// **Cuantas unidades del modelo son un metro**. `metros` es lo que mide
/// una unidad (1 en IFC y Revit, 0,3048 en pies); un DWG no lo dice (0): si
/// el modelo mide mas de 2 km se toma por milimetros, si no por metros.
pub fn unidades_por_metro(metros: f32, caja: [f32; 6]) -> f64 {
    if metros > 0.0 && metros.is_finite() {
        return 1.0 / metros as f64;
    }
    let mayor = (caja[3] - caja[0])
        .max(caja[4] - caja[1])
        .max(caja[5] - caja[2]);
    if mayor > 2000.0 { 1000.0 } else { 1.0 }
}

/// **La altura de los ojos** del paseo: de 1,5 a 2 m, de 5 en 5 cm; 1,7 si
/// no se eligio.
pub mod altura_de_ojos {
    pub const POR_DEFECTO: f64 = 1.7;
    pub const MINIMA: f64 = 1.5;
    pub const MAXIMA: f64 = 2.0;
    pub const PASO: f64 = 0.05;
    /// Las de un toque en Android; 1,8 (la del usuario) va destacada.
    pub const RAPIDAS: [f64; 4] = [1.6, 1.7, 1.8, 1.9];
    pub const DESTACADA: f64 = 1.8;

    pub fn ajustar(m: f64) -> f64 {
        if !m.is_finite() {
            return POR_DEFECTO;
        }
        let r = (m.clamp(MINIMA, MAXIMA) / PASO).round() * PASO;
        ((r * 100.0).round() / 100.0).clamp(MINIMA, MAXIMA)
    }

    pub fn mas(m: f64) -> f64 {
        ajustar(m + PASO)
    }

    pub fn menos(m: f64) -> f64 {
        ajustar(m - PASO)
    }
}

/// **Dos toques seguidos** (menos de `ventana_ms`): en creativo, la barra
/// espaciadora dos veces empieza o deja de volar.
#[derive(Debug, Clone, Copy)]
pub struct DobleToque {
    ventana_ms: u64,
    ultimo: Option<u64>,
}

impl DobleToque {
    pub fn nuevo(ventana_ms: u64) -> DobleToque {
        DobleToque {
            ventana_ms,
            ultimo: None,
        }
    }

    /// Un toque a `ahora_ms`: si es el segundo de un doble.
    pub fn toca(&mut self, ahora_ms: u64) -> bool {
        let doble = self
            .ultimo
            .is_some_and(|u| ahora_ms >= u && ahora_ms - u <= self.ventana_ms);
        self.ultimo = if doble { None } else { Some(ahora_ms) };
        doble
    }
}

impl Default for DobleToque {
    fn default() -> Self {
        DobleToque::nuevo(300)
    }
}

#[cfg(test)]
mod pruebas;

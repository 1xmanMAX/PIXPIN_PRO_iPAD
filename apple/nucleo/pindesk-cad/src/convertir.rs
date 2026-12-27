//! **Del DWG a rayas y triangulos** ([`Modelo`]): se recorre el espacio
//! modelo, se despliegan los bloques (con su punto base, escala, giro y
//! filas y columnas de MINSERT), se trocean las curvas y se resuelven los
//! colores (por capa, por bloque, el 7 que cambia con el fondo).
//!
//! El plano lo lee `lector-cad` (la libreria propia); aqui se hace lo de
//! PinDesk, a partir de la especificacion DXF: el sistema de coordenadas del
//! objeto (OCS) con su eje arbitrario, la capa «0» que hereda la del bloque,
//! los colores *ByBlock*. El punto base de cada bloque ya viene en
//! [`lector_cad::Bloque::base`].
//!
//! Con las reglas del teselado de la libreria (`lector_cad::teselar`), como
//! Android desde el 10-nov-2026 (`herramientas/pixpin-cad-android`, 94d8548:
//! rayas que «se agrietaban» y detalles que desaparecian al mover el plano):
//!
//! - las curvas se trocean segun su radio, no segun lo que mide el plano
//!   ([`crate::teselar`]);
//! - las rayas seguidas que se tocan y se pintan igual se unen en una sola
//!   (una curva explotada en rectas sueltas ya no se va trozo a trozo);
//! - las polilineas con ancho las trocea la libreria: unidas en inglete, sin
//!   la cuna que quedaba en cada esquina, y con el ancho que cambia (flechas);
//! - los solidos, superficies y MESH sin dibujo de reserva se ven en planta
//!   en alambre.

use std::collections::{HashMap, HashSet};

use lector_cad::modelo::{
    Atributo, Borde, Entidad, Forma, GROSOR_POR_BLOQUE, Grosor, P3, Sombreado, TipoPolilinea,
};
use lector_cad::{Color, Dibujo};

use crate::modelo::{Constructor, Modelo};
use crate::teselar;
use crate::texto::Textos;

/// Una matriz afin 3D (3x4, por filas) en `f64`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Afin {
    pub m: [[f64; 4]; 3],
}

impl Afin {
    pub const IDENTIDAD: Afin = Afin {
        m: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
    };

    pub fn traslacion(x: f64, y: f64, z: f64) -> Afin {
        let mut a = Afin::IDENTIDAD;
        a.m[0][3] = x;
        a.m[1][3] = y;
        a.m[2][3] = z;
        a
    }

    /// De una matriz de `lector-cad` (la misma forma: 3x4 por filas).
    pub fn de_matriz(r: &lector_cad::geom::Matriz) -> Afin {
        Afin { m: r.0 }
    }

    pub fn giro_z(ang: f64) -> Afin {
        let (s, c) = ang.sin_cos();
        Afin {
            m: [[c, -s, 0., 0.], [s, c, 0., 0.], [0., 0., 1., 0.]],
        }
    }

    pub fn escala(x: f64, y: f64, z: f64) -> Afin {
        Afin {
            m: [[x, 0., 0., 0.], [0., y, 0., 0.], [0., 0., z, 0.]],
        }
    }

    /// `self · o` (primero `o`).
    pub fn por(&self, o: &Afin) -> Afin {
        let mut r = Afin::IDENTIDAD;
        for i in 0..3 {
            for j in 0..4 {
                let mut v = if j == 3 { self.m[i][3] } else { 0.0 };
                for k in 0..3 {
                    v += self.m[i][k] * o.m[k][j];
                }
                r.m[i][j] = v;
            }
        }
        r
    }

    pub fn punto(&self, x: f64, y: f64, z: f64) -> [f64; 2] {
        [
            self.m[0][0] * x + self.m[0][1] * y + self.m[0][2] * z + self.m[0][3],
            self.m[1][0] * x + self.m[1][1] * y + self.m[1][2] * z + self.m[1][3],
        ]
    }

    pub fn p3(&self, v: &P3) -> [f64; 2] {
        self.punto(v[0], v[1], v[2])
    }

    /// Cuanto agranda (para el tamano de lo dibujado y el de los textos).
    pub fn escala_media(&self) -> f64 {
        let a = (self.m[0][0] * self.m[0][0] + self.m[1][0] * self.m[1][0]).sqrt();
        let b = (self.m[0][1] * self.m[0][1] + self.m[1][1] * self.m[1][1]).sqrt();
        ((a * b).sqrt()).max(1e-300)
    }
}

/// **El volteo de un TEXT** (DXF 71): 2 al reves (espejo en x), 4 cabeza
/// abajo (espejo en y), alrededor de su punto de justificacion y en su giro,
/// como AutoCAD. Va en el sistema del texto (OCS). Como PinDesk Android v0.111.
pub fn volteo_de_texto(
    flags: i16,
    ins: [f64; 3],
    alineado: Option<[f64; 3]>,
    h: u8,
    v: u8,
    giro: f64,
) -> Afin {
    let fx = if flags & 2 != 0 { -1.0 } else { 1.0 };
    let fy = if flags & 4 != 0 { -1.0 } else { 1.0 };
    if fx > 0.0 && fy > 0.0 {
        return Afin::IDENTIDAD;
    }
    let a = match alineado {
        Some(a) if h != 0 || v != 0 => a,
        _ => ins,
    };
    Afin::traslacion(a[0], a[1], a[2])
        .por(&Afin::giro_z(giro))
        .por(&Afin::escala(fx, fy, 1.0))
        .por(&Afin::giro_z(-giro))
        .por(&Afin::traslacion(-a[0], -a[1], -a[2]))
}

/// El OCS de una entidad con su `normal` (eje arbitrario de AutoCAD).
pub fn ocs(normal: &P3) -> Afin {
    Afin::de_matriz(&lector_cad::geom::ocs(*normal))
}

// --------------------------------------------------------------- colores

/// RGBA empaquetado como lo lee `R8G8B8A8_UNORM`.
pub fn rgba(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16 | 0xff00_0000
}

/// De `0xRRGGBB` (lo de `lector-cad`) a [`rgba`].
pub fn de_rgb(c: u32) -> u32 {
    rgba((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// El color 7 (blanco en fondo oscuro, negro en claro): alfa 0.
pub const COLOR_7: u32 = 0x00ff_ffff;

/// Como se apunta en `sin_dibujar` un objeto guardado sin su dibujo de
/// reserva (solo la caja): «sin dibujo: AeccDbSurfaceTin (AeccLand130)».
pub const PROXY_SIN_DIBUJO: &str = "sin dibujo: ";

/// Un color concreto (indice o RGB) como RGBA; `None` si es por capa o por
/// bloque.
pub(crate) fn de_color(c: &Color) -> Option<u32> {
    match c {
        Color::Indice(7) => Some(COLOR_7),
        Color::Indice(i) => Some(de_rgb(lector_cad::color::aci_a_rgb(*i))),
        Color::Rgb(v) => Some(de_rgb(*v)),
        Color::PorCapa | Color::PorBloque => None,
    }
}

// ---------------------------------------------------------------- recorrer

/// Lo heredado al entrar en un bloque.
#[derive(Clone)]
struct Contexto {
    m: Afin,
    /// La capa del INSERT (su indice), para lo que esta en la capa «0».
    capa: Option<u32>,
    /// El color del INSERT ya resuelto, para lo *ByBlock*.
    color: u32,
    /// El grosor del INSERT ya resuelto (centesimas de mm; [`GROSOR_NORMAL`]),
    /// para lo *ByBlock*. Solo lo mira la conversion por capas.
    grosor: i16,
    profundidad: u32,
}

/// El grosor «por defecto» de AutoCAD (una raya fina).
pub const GROSOR_NORMAL: i16 = lector_cad::modelo::GROSOR_NORMAL;

/// **La conversion por capas** (para exportar a HTML, 13-oct-2026): un
/// [`Constructor`] por cada capa y grosor, para poder encender y apagar las
/// capas en la pagina y pintar cada raya con su grosor. El visor no la usa:
/// a la tarjeta le da igual de que capa es cada raya.
struct PorCapas {
    actual: (String, i16),
    aparcados: std::collections::HashMap<(String, i16), Constructor>,
    imagenes: Vec<ImagenDelPlano>,
}

/// Un trozo del plano: lo de una capa con un grosor.
#[derive(Debug, Clone, PartialEq)]
pub struct Grupo {
    pub capa: String,
    /// Centesimas de milimetro ([`GROSOR_NORMAL`]: el de por defecto).
    pub grosor: i16,
    /// Si la capa esta encendida en el plano (apagada o congelada: no).
    pub encendida: bool,
    pub modelo: Modelo,
}

/// Una imagen puesta en el plano (IMAGE): el fichero que dice y donde cae.
/// Las rayas se convierten; la imagen la lee quien exporta.
#[derive(Debug, Clone, PartialEq)]
pub struct ImagenDelPlano {
    pub capa: String,
    /// La ruta tal como la guarda el plano (puede ser relativa a el).
    pub ruta: String,
    /// La esquina de abajo a la izquierda y los lados (ancho y alto
    /// enteros), en el plano.
    pub esquina: [f64; 2],
    pub u: [f64; 2],
    pub v: [f64; 2],
}

/// El plano partido por capas, con sus imagenes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanoPorCapas {
    pub grupos: Vec<Grupo>,
    pub imagenes: Vec<ImagenDelPlano>,
}

/// Lo que da la conversion, ademas del modelo.
#[derive(Debug, Default, Clone)]
pub struct Cuentas {
    pub entidades: usize,
    pub letras: usize,
    /// Vertices por tipo de entidad (para medir).
    pub vertices_por_tipo: std::collections::BTreeMap<String, usize>,
}

pub struct Convertidor<'d> {
    doc: &'d Dibujo,
    /// `Some`: la conversion por capas (ver [`PorCapas`]).
    por_capas: Option<PorCapas>,
    c: Constructor,
    pub cuentas: Cuentas,
    textos: Textos,
    /// Los bloques que se estan desplegando (para no entrar en bucle).
    abiertos: HashSet<usize>,
    /// Los bloques por nombre (AutoCAD no distingue mayusculas): un plano
    /// con miles de INSERT no busca uno a uno entre miles de bloques.
    bloques: Bloques<'d>,
    /// El indice de la capa «0», la que hereda la del INSERT.
    capa_cero: Option<u32>,
    copias_minsert: usize,
    /// `Some`: ademas de dibujar, apunta cada texto con su sitio (ver
    /// [`textos_del_fichero`]).
    recogidos: Option<Vec<TextoDelPlano>>,
    /// La ultima raya, sin soltar todavia: si la siguiente empieza donde
    /// esta acaba y es del mismo color, se le une (ver [`Convertidor::linea`]).
    pendiente: Option<(Vec<[f64; 2]>, u32)>,
    /// Un vector de trabajo para [`Convertidor::linea`] (se reutiliza).
    libre: Vec<[f64; 2]>,
    /// Un plano de una sola entidad, para pedirle a la libreria el troceado
    /// de una polilinea con ancho (ver [`Convertidor::ancha`]).
    mini: Option<Dibujo>,
    /// Las aristas de cada solido ya sacadas (un bloque con solidos puesto
    /// cien veces no lee cien veces su ACIS). La clave es la entidad.
    alambres: HashMap<usize, std::rc::Rc<Vec<Vec<P3>>>>,
    /// Los vertices por tipo mientras se convierte (sin una cadena nueva
    /// por entidad); al acabar pasan a [`Cuentas::vertices_por_tipo`].
    por_tipo: HashMap<&'d str, usize>,
    /// La fuente de cada estilo de texto ya buscada (ver
    /// [`Convertidor::fuente_de`]).
    fuente_de_estilo: HashMap<String, String>,
    /// La clave de cada familia TrueType ya buscada, sin y con negrita
    /// (buscarla mira las carpetas de letras del usuario cada vez).
    familias: HashMap<String, [Option<Option<String>>; 2]>,
    /// Las capas que no se dibujan aunque esten encendidas: las inutilizadas
    /// en la ventana grafica que se esta dibujando (Android 0.237, ver
    /// [`crate::presentaciones`]).
    capas_fuera: HashSet<u32>,
}

/// **Los bloques por nombre**, sin distinguir mayusculas (el primero si
/// hay dos iguales). Casi todos los INSERT escriben el nombre igual que su
/// bloque: se buscan tal cual, sin pasar a minusculas (una cadena nueva)
/// en cada uno; los demas, en minusculas.
pub(crate) struct Bloques<'d> {
    exacto: HashMap<&'d str, usize>,
    minus: HashMap<String, usize>,
}

impl<'d> Bloques<'d> {
    pub(crate) fn nuevo(doc: &'d Dibujo) -> Bloques<'d> {
        let mut minus: HashMap<String, usize> = HashMap::with_capacity(doc.bloques.len());
        for (i, b) in doc.bloques.iter().enumerate() {
            minus.entry(b.nombre.to_lowercase()).or_insert(i);
        }
        let mut exacto: HashMap<&'d str, usize> = HashMap::with_capacity(doc.bloques.len());
        for b in &doc.bloques {
            if let Some(&i) = minus.get(&b.nombre.to_lowercase()) {
                exacto.entry(b.nombre.as_str()).or_insert(i);
            }
        }
        Bloques { exacto, minus }
    }

    pub(crate) fn get(&self, nombre: &str) -> Option<usize> {
        if let Some(&i) = self.exacto.get(nombre) {
            return Some(i);
        }
        self.minus.get(&nombre.to_lowercase()).copied()
    }
}

/// Mas puntos que estos no se juntan en una raya (como la libreria).
const PUNTOS_UNIDOS_MAX: usize = 2048;

/// **Un texto del plano y donde esta**, en coordenadas del dibujo (las de
/// AutoCAD, las mismas que `PINDESK_CAD_VISTA`). Para que el asistente
/// encuentre «JR. ANTISUYO» y lleve ahi el visor (14-oct-2026).
#[derive(Debug, Clone, PartialEq)]
pub struct TextoDelPlano {
    pub texto: String,
    /// El punto de insercion.
    pub x: f64,
    pub y: f64,
    /// El alto de la letra, ya escalado por los bloques.
    pub alto: f64,
    /// Su recuadro, girado como el: abajo a la izquierda, abajo a la derecha,
    /// arriba a la derecha y arriba a la izquierda segun se lee. Vacio si no se
    /// pudo medir (sin letra).
    pub recuadro: Vec<[f64; 2]>,
}

/// El recuadro que encierra unas tiras de texto, en el sentido en que se lee la
/// primera.
fn recuadro_de(tiras: &[[[f64; 2]; 4]]) -> Vec<[f64; 2]> {
    let Some(t) = tiras.first() else { return Vec::new() };
    let (dx, dy) = (t[1][0] - t[0][0], t[1][1] - t[0][1]);
    let l = dx.hypot(dy);
    if !(l > 0.0) || !l.is_finite() {
        return Vec::new();
    }
    let (ux, uy) = (dx / l, dy / l);
    // Hacia arriba de las letras (en un bloque en espejo, al otro lado).
    let arriba = (t[3][0] - t[0][0]) * -uy + (t[3][1] - t[0][1]) * ux;
    let (vx, vy) = if arriba < 0.0 { (uy, -ux) } else { (-uy, ux) };
    let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in tiras.iter().flatten() {
        let q = [p[0] * ux + p[1] * uy, p[0] * vx + p[1] * vy];
        for k in 0..2 {
            a[k] = a[k].min(q[k]);
            b[k] = b[k].max(q[k]);
        }
    }
    [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]]
        .iter()
        .map(|q| [q[0] * ux + q[1] * vx, q[0] * uy + q[1] * vy])
        .collect()
}

const PROFUNDIDAD_MAX: u32 = 32;
const MINSERT_MAX: usize = 20_000;
const Z: P3 = [0.0, 0.0, 1.0];

/// La capa de un plano sin capas (no pasa: `lector-cad` siempre pone la 0).
static CAPA_CERO: std::sync::LazyLock<lector_cad::Capa> =
    std::sync::LazyLock::new(lector_cad::Capa::cero);

impl<'d> Convertidor<'d> {
    pub fn nuevo(doc: &'d Dibujo) -> Self {
        let bloques = Bloques::nuevo(doc);
        Self {
            doc,
            c: Constructor::nuevo(),
            cuentas: Cuentas::default(),
            textos: Textos::nuevo(),
            abiertos: HashSet::new(),
            bloques,
            capa_cero: doc
                .capas
                .iter()
                .position(|c| c.nombre == "0")
                .map(|i| i as u32),
            copias_minsert: 0,
            por_capas: None,
            recogidos: None,
            pendiente: None,
            libre: Vec::new(),
            mini: None,
            alambres: HashMap::new(),
            por_tipo: HashMap::new(),
            fuente_de_estilo: HashMap::new(),
            familias: HashMap::new(),
            capas_fuera: HashSet::new(),
        }
    }

    /// Para [`Convertidor::convertir_por_capas`]: tambien lo de las capas
    /// apagadas, que en la pagina se pueden encender.
    pub fn por_capas(doc: &'d Dibujo) -> Self {
        let mut c = Self::nuevo(doc);
        c.por_capas = Some(PorCapas {
            actual: ("0".into(), GROSOR_NORMAL),
            aparcados: Default::default(),
            imagenes: Vec::new(),
        });
        c
    }

    /// **El plano partido por capas y grosores**, cada trozo con su modelo
    /// (cada uno con su origen). Ordenados por capa y grosor.
    pub fn convertir_por_capas(mut self) -> PlanoPorCapas {
        if self.por_capas.is_none() {
            self.por_capas = Some(PorCapas {
                actual: ("0".into(), GROSOR_NORMAL),
                aparcados: Default::default(),
                imagenes: Vec::new(),
            });
        }
        self.recorrer();
        let Some(pc) = self.por_capas.take() else {
            return PlanoPorCapas::default();
        };
        let unidades = self.c.unidades;
        let doc = self.doc;
        let mut todos: Vec<((String, i16), Constructor)> = pc.aparcados.into_iter().collect();
        todos.push((pc.actual, self.c));
        let mut grupos: Vec<Grupo> = todos
            .into_iter()
            .map(|((capa, grosor), mut c)| {
                c.unidades = unidades;
                let encendida = doc.capa(&capa).is_none_or(|l| l.visible());
                Grupo {
                    capa,
                    grosor,
                    encendida,
                    modelo: c.terminar(),
                }
            })
            .filter(|g| !g.modelo.vacio())
            .collect();
        grupos.sort_by(|a, b| {
            a.capa
                .to_lowercase()
                .cmp(&b.capa.to_lowercase())
                .then(a.grosor.cmp(&b.grosor))
        });
        PlanoPorCapas {
            grupos,
            imagenes: pc.imagenes,
        }
    }

    /// Pasa a dibujar en el constructor de `clave` (la conversion por capas)
    /// y dice cual habia.
    fn cambiar_a(&mut self, clave: (String, i16)) -> Option<(String, i16)> {
        if self.por_capas.as_ref()?.actual == clave {
            return None;
        }
        // La raya a medias es de la capa que se deja.
        self.soltar();
        let pc = self.por_capas.as_mut()?;
        let nuevo = pc
            .aparcados
            .remove(&clave)
            .unwrap_or_else(Constructor::nuevo);
        let viejo = std::mem::replace(&mut self.c, nuevo);
        let antes = std::mem::replace(&mut pc.actual, clave);
        pc.aparcados.insert(antes.clone(), viejo);
        Some(antes)
    }

    /// La capa de un indice (la primera si no vale).
    fn capa(&self, i: u32) -> &'d lector_cad::Capa {
        let d = self.doc;
        d.capas
            .get(i as usize)
            .or_else(|| d.capas.first())
            .unwrap_or(&CAPA_CERO)
    }

    /// El grosor de una entidad, en centesimas de mm.
    fn grosor_de(&self, g: Grosor, capa: u32, del_bloque: i16) -> i16 {
        match g {
            GROSOR_POR_BLOQUE => del_bloque,
            GROSOR_NORMAL => GROSOR_NORMAL,
            v if v >= 0 => v,
            // Por capa (o un negativo raro).
            _ => match self.capa(capa).grosor {
                v if v >= 0 => v,
                _ => GROSOR_NORMAL,
            },
        }
    }

    /// El espacio modelo; si esta vacio, el papel.
    pub fn convertir(mut self) -> (Modelo, Cuentas) {
        self.recorrer();
        let mut cuentas = std::mem::take(&mut self.cuentas);
        for (t, n) in self.por_tipo.drain() {
            *cuentas.vertices_por_tipo.entry(t.to_string()).or_default() += n;
        }
        (self.c.terminar(), cuentas)
    }

    /// **Para las presentaciones** (Android 0.237, [`crate::presentaciones`]):
    /// dibuja `entidades` con la matriz `m` (del modelo al papel, en una
    /// ventana grafica), sin lo de las capas `fuera` y, con `zona`, sin lo
    /// que segun su caja (`cajas`, en el sistema de `entidades`) cae fuera de
    /// ella. Lo dibujado va al constructor, que lo recorta si tiene recorte.
    pub(crate) fn dibujar_con(
        &mut self,
        entidades: &'d [Entidad],
        cajas: &[Option<lector_cad::geom::Caja>],
        zona: Option<[f64; 4]>,
        m: Afin,
        fuera: HashSet<u32>,
        con_cogo: bool,
    ) {
        self.soltar();
        self.capas_fuera = fuera;
        self.copias_minsert = 0;
        let raiz = Contexto {
            m,
            capa: None,
            color: COLOR_7,
            grosor: GROSOR_NORMAL,
            profundidad: 0,
        };
        for (i, e) in entidades.iter().enumerate() {
            if self.c.lleno() {
                break;
            }
            if let (Some(z), Some(Some(c))) = (zona, cajas.get(i))
                && (c.min[0] > z[2] || c.max[0] < z[0] || c.min[1] > z[3] || c.max[1] < z[1])
            {
                continue;
            }
            self.entidad(e, &raiz);
        }
        // Los puntos COGO van con el modelo (ver [`Convertidor::puntos_cogo`]).
        if con_cogo {
            self.puntos_cogo(&m);
        }
        self.soltar();
        self.capas_fuera.clear();
    }

    /// El constructor, para lo que las presentaciones ponen aparte (la
    /// lamina, el marco de las ventanas, el recorte). La raya a medias se
    /// suelta antes.
    pub(crate) fn constructor(&mut self) -> &mut Constructor {
        self.soltar();
        &mut self.c
    }

    /// Lo dibujado con [`Convertidor::dibujar_con`], terminado.
    pub(crate) fn terminar_dibujado(mut self) -> (Modelo, Cuentas) {
        self.soltar();
        let mut cuentas = std::mem::take(&mut self.cuentas);
        for (t, n) in self.por_tipo.drain() {
            *cuentas.vertices_por_tipo.entry(t.to_string()).or_default() += n;
        }
        (self.c.terminar(), cuentas)
    }

    fn recorrer(&mut self) {
        let raiz = Contexto {
            m: Afin::IDENTIDAD,
            capa: None,
            color: COLOR_7,
            grosor: GROSOR_NORMAL,
            profundidad: 0,
        };
        // Las curvas se trocean por su radio ([`crate::teselar`]), no por lo
        // que mide el plano: un objeto olvidado a kilometros agrandaba la
        // cabecera y los circulos pequenos salian con cuatro lados.
        self.c.unidades = self.doc.cabecera.insunits.max(0) as u32;
        let doc = self.doc;
        let entidades = doc.modelo();
        let espacio: &[Entidad] = if entidades.iter().any(dibujable) {
            entidades
        } else {
            doc.bloque("*Paper_Space")
                .map_or(&[], |b| b.entidades.as_slice())
        };
        for e in espacio {
            if self.c.lleno() {
                break;
            }
            self.entidad(e, &raiz);
        }
        // Los puntos COGO de Civil 3D, en el espacio modelo (no al exportar
        // por capas ni en los textos para el asistente, como Android).
        if std::ptr::eq(espacio.as_ptr(), entidades.as_ptr())
            && self.por_capas.is_none()
            && self.recogidos.is_none()
        {
            self.puntos_cogo(&Afin::IDENTIDAD);
        }
        // La ultima raya a medias.
        self.soltar();
    }

    /// **Los puntos COGO de Civil 3D** (Android 0.236): una cruz y su numero
    /// en cada uno. Sus entidades no traen dibujo (Civil 3D los guarda sin el
    /// si `PROXYGRAPHICS` es 0) y lo que importa, donde estan, va en el nodo
    /// de puntos que lee `lector-cad`. El tamano, segun lo juntos que estan:
    /// unos 2,5 m en un levantamiento de un pueblo. `m`: del modelo a donde
    /// se dibuja (en una presentacion, al papel por su ventana).
    fn puntos_cogo(&mut self, m: &Afin) {
        let doc = self.doc;
        let p = &doc.puntos_cogo;
        if p.is_empty() {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for q in p {
            x0 = x0.min(q.x);
            y0 = y0.min(q.y);
            x1 = x1.max(q.x);
            y1 = y1.max(q.y);
        }
        let diag = (x1 - x0).hypot(y1 - y0);
        let lado = if diag > 0.0 {
            (diag / (p.len() as f64).sqrt() * 0.08).clamp(diag * 1e-4, diag * 0.02)
        } else {
            1.0
        };
        let color = rgba(255, 64, 200);
        for q in p {
            if self.c.lleno() {
                break;
            }
            let r = lado / 2.0;
            self.linea(
                &[m.punto(q.x - r, q.y, 0.0), m.punto(q.x + r, q.y, 0.0)],
                color,
            );
            self.linea(
                &[m.punto(q.x, q.y - r, 0.0), m.punto(q.x, q.y + r, 0.0)],
                color,
            );
            let ins = [q.x + r * 0.6, q.y + r * 0.6, 0.0];
            self.texto_simple(
                &q.numero.to_string(),
                &ins,
                None,
                lado * 0.55,
                0.0,
                1.0,
                0.0,
                "",
                0,
                0,
                &[0.0, 0.0, 1.0],
                color,
                m,
                0,
            );
        }
        self.soltar();
    }

    fn capa_visible(&self, capa: u32) -> bool {
        // Por capas va todo: en la pagina las apagadas se pueden encender.
        (self.por_capas.is_some() || self.capa(capa).visible()) && !self.capas_fuera.contains(&capa)
    }

    /// La capa efectiva (la «0» hereda la del INSERT).
    fn capa_efectiva(&self, capa: u32, cx: &Contexto) -> u32 {
        match cx.capa {
            Some(c) if Some(capa) == self.capa_cero => c,
            _ => capa,
        }
    }

    /// La capa efectiva y el color de una entidad.
    fn estilo(&self, e: &Entidad, cx: &Contexto) -> Option<(u32, u32)> {
        if e.invisible {
            return None;
        }
        let capa = self.capa_efectiva(e.capa, cx);
        if !self.capa_visible(capa) {
            return None;
        }
        Some((capa, self.color_de(&e.color, capa, cx.color)))
    }

    /// Una raya. **Si empieza donde acaba la anterior y es del mismo color,
    /// se le une** (la regla `unir_trazos` de la libreria): una curva
    /// explotada en rectas sueltas, o el contorno de una pieza dibujado raya a
    /// raya, queda como una polilinea. Cada trozo suelto era una pieza
    /// diminuta que el visor quitaba por su tamano al alejarse o al mover el
    /// plano: la raya se «agrietaba». Fuera los puntos repetidos o no finitos;
    /// una raya de largo cero no pinta nada.
    fn linea(&mut self, pts: &[[f64; 2]], color: u32) {
        // En el vector de trabajo (sin pedir memoria por raya).
        let mut p = std::mem::take(&mut self.libre);
        p.clear();
        p.extend(
            pts.iter()
                .copied()
                .filter(|q| q[0].is_finite() && q[1].is_finite()),
        );
        p.dedup();
        if p.len() < 2 {
            self.libre = p;
            return;
        }
        if let Some((u, c)) = &mut self.pendiente
            && *c == color
            && u.len() + p.len() <= PUNTOS_UNIDOS_MAX
            && u.last() == p.first()
            // Ni cerrar sobre lo cerrado ni volver por donde vino (dos rectas iguales).
            && u.first() != u.last()
            && p.first() != p.last()
            && u.get(u.len() - 2) != p.get(1)
        {
            u.extend_from_slice(&p[1..]);
            self.libre = p;
            return;
        }
        self.soltar();
        self.pendiente = Some((p, color));
    }

    /// Pasa al modelo la raya que estaba a medias.
    fn soltar(&mut self) {
        if let Some((p, color)) = self.pendiente.take() {
            self.c.polilinea(&p, color, None);
            if p.capacity() > self.libre.capacity() {
                self.libre = p;
            }
        }
    }

    /// Los vertices puestos, con los de la raya a medias.
    fn vertices(&self) -> usize {
        self.c.vertices() + self.pendiente.as_ref().map_or(0, |(p, _)| p.len())
    }

    fn entidad(&mut self, e: &'d Entidad, cx: &Contexto) {
        let Some((capa, color)) = self.estilo(e, cx) else {
            return;
        };
        self.cuentas.entidades += 1;
        if self.por_capas.is_some() {
            // Cada cosa a lo de su capa y su grosor, y lo de despues (los
            // atributos de un INSERT, la entidad siguiente) a lo de antes.
            let grosor = self.grosor_de(e.grosor, capa, cx.grosor);
            let cx = &Contexto {
                grosor,
                ..cx.clone()
            };
            let antes = self.cambiar_a((self.capa(capa).nombre.clone(), grosor));
            self.entidad_sin_medir(e, cx, capa, color);
            if let Some(a) = antes {
                self.cambiar_a(a);
            }
            return;
        }
        let antes = self.vertices();
        self.entidad_sin_medir(e, cx, capa, color);
        if !matches!(e.forma, Forma::Insercion { .. } | Forma::Cota(_)) {
            *self.por_tipo.entry(e.tipo()).or_default() += self.vertices().saturating_sub(antes);
        }
    }

    fn entidad_sin_medir(&mut self, e: &'d Entidad, cx: &Contexto, capa: u32, color: u32) {
        let m = cx.m;
        match &e.forma {
            Forma::Linea { a, b } => {
                let pts = [m.p3(a), m.p3(b)];
                self.linea(&pts, color);
            }
            Forma::Punto { p, .. } => {
                // Un punto: una cruz diminuta, que de cerca se ve.
                let c = m.p3(p);
                let r = 1e-3 * m.escala_media();
                self.c
                    .polilinea(&[[c[0] - r, c[1]], [c[0] + r, c[1]]], color, Some(r));
                self.c
                    .polilinea(&[[c[0], c[1] - r], [c[0], c[1] + r]], color, Some(r));
            }
            Forma::Circulo {
                centro,
                radio,
                normal,
            } => {
                let t = m.por(&ocs(normal));
                let z = centro[2];
                if let Some((c, r, _)) = como_circulo(
                    &t,
                    [centro[0], centro[1], z],
                    *radio,
                    0.0,
                    std::f64::consts::TAU,
                ) {
                    self.c.arco(c, r, 0.0, std::f64::consts::TAU, color);
                    return;
                }
                let pts: Vec<_> = teselar::circulo([centro[0], centro[1]], *radio)
                    .into_iter()
                    .map(|p| t.punto(p[0], p[1], z))
                    .collect();
                self.linea(&pts, color);
            }
            Forma::Arco {
                centro,
                radio,
                inicio,
                fin,
                normal,
            } => {
                let t = m.por(&ocs(normal));
                let z = centro[2];
                let barrido = barrido_de(*inicio, *fin);
                if let Some((c, r, ini)) =
                    como_circulo(&t, [centro[0], centro[1], z], *radio, *inicio, barrido)
                {
                    self.c.arco(c, r, ini, barrido, color);
                    return;
                }
                let pts: Vec<_> = teselar::arco([centro[0], centro[1]], *radio, *inicio, *fin)
                    .into_iter()
                    .map(|p| t.punto(p[0], p[1], z))
                    .collect();
                self.linea(&pts, color);
            }
            Forma::Elipse(fv) => {
                let lector_cad::modelo::Elipse {
                    centro,
                    eje,
                    razon,
                    inicio,
                    fin,
                    normal,
                } = &**fv;
                // En WCS: el eje menor sale de la normal por el mayor.
                let (n, a) = (normal, eje);
                let menor = [
                    n[1] * a[2] - n[2] * a[1],
                    n[2] * a[0] - n[0] * a[2],
                    n[0] * a[1] - n[1] * a[0],
                ];
                let r = *razon;
                // Mas trozos cuanto mas aplastada (sus puntas doblan mas).
                let pts: Vec<_> = teselar::circulo_unidad(r, *inicio, *fin)
                    .into_iter()
                    .map(|p| {
                        let (k, s) = (p[0], p[1]);
                        m.punto(
                            centro[0] + a[0] * k + menor[0] * r * s,
                            centro[1] + a[1] * k + menor[1] * r * s,
                            centro[2] + a[2] * k + menor[2] * r * s,
                        )
                    })
                    .collect();
                self.linea(&pts, color);
            }
            Forma::Polilinea {
                tipo: TipoPolilinea::D3,
                vertices,
                cerrada,
                ..
            } => {
                let mut pts: Vec<_> = vertices.iter().map(|v| m.p3(&v.p)).collect();
                if *cerrada && pts.len() > 2 {
                    pts.push(pts[0]);
                }
                self.linea(&pts, color);
            }
            Forma::Polilinea {
                tipo,
                vertices,
                cerrada,
                elevacion,
                ancho_constante,
                normal,
            } => {
                let t = m.por(&ocs(normal));
                let z = *elevacion;
                // Con ancho (el de toda ella o el de algun vertice): una banda
                // rellena, la de la libreria (tambien las 2D antiguas, con el
                // ancho de cada vertice).
                let con_ancho = *ancho_constante > 0.0
                    || vertices
                        .iter()
                        .any(|v| v.ancho_ini > 0.0 || v.ancho_fin > 0.0);
                if con_ancho
                    && vertices.len() >= 2
                    && self.ancha(*tipo, vertices, *cerrada, *ancho_constante, &t, z, color)
                {
                    return;
                }
                let v: Vec<([f64; 2], f64)> = vertices
                    .iter()
                    .map(|v| ([v.p[0], v.p[1]], v.bulto))
                    .collect();
                let pts: Vec<_> = polilinea_2d(&v, *cerrada)
                    .into_iter()
                    .map(|q| t.punto(q[0], q[1], z))
                    .collect();
                self.linea(&pts, color);
            }
            Forma::Spline(fv) => {
                let lector_cad::modelo::Spline {
                    grado,
                    nudos,
                    control,
                    pesos,
                    ajuste,
                    ..
                } = &**fv;
                let pts = if control.len() >= 2 {
                    // De Boor da x,y; la z se pierde: el plano se ve desde arriba.
                    teselar::spline((*grado).max(1) as usize, nudos, control, pesos)
                } else {
                    let fp: Vec<[f64; 2]> = ajuste.iter().map(|c| [c[0], c[1]]).collect();
                    teselar::por_puntos(&fp)
                };
                let pts: Vec<_> = pts.into_iter().map(|q| m.punto(q[0], q[1], 0.0)).collect();
                self.linea(&pts, color);
            }
            Forma::Solido(fv) => {
                let lector_cad::modelo::Solido { esquinas, normal } = &**fv;
                let t = m.por(&ocs(normal));
                let p: Vec<[f64; 2]> = esquinas.iter().map(|v| t.p3(v)).collect();
                // El orden de un SOLID es 1-2-4-3.
                self.c
                    .triangulos(&[p[0], p[1], p[2], p[1], p[3], p[2]], color, None);
            }
            Forma::Cara3d(fv) => {
                let lector_cad::modelo::Cara3d { esquinas, .. } = &**fv;
                let p: Vec<[f64; 2]> = esquinas
                    .iter()
                    .chain(std::iter::once(&esquinas[0]))
                    .map(|v| m.p3(v))
                    .collect();
                self.linea(&p, color);
            }
            Forma::Lider {
                vertices, flecha, ..
            } => {
                let pts: Vec<_> = vertices.iter().map(|v| m.p3(v)).collect();
                self.linea(&pts, color);
                if *flecha && pts.len() >= 2 {
                    self.flecha(
                        pts[1],
                        pts[0],
                        tamano_de_flecha(self.doc) * m.escala_media(),
                        color,
                    );
                }
            }
            Forma::LiderM(ml) => {
                for linea in &ml.lineas {
                    let pts: Vec<_> = linea.iter().map(|v| m.p3(v)).collect();
                    self.linea(&pts, color);
                }
                if let Some(texto) = ml.texto.as_deref().filter(|t| !t.is_empty()) {
                    self.texto_mtext(
                        texto,
                        "",
                        &ml.pos_texto,
                        ml.alto_texto,
                        0.0,
                        None,
                        1,
                        0.0,
                        1.0,
                        &Z,
                        color,
                        &m,
                    );
                }
            }
            Forma::Insercion { .. } => self.insertar(e, capa, color, cx),
            Forma::Cota(d) => {
                if !d.bloque.is_empty() {
                    let hijo = Contexto {
                        m,
                        capa: Some(capa),
                        color,
                        grosor: cx.grosor,
                        profundidad: cx.profundidad + 1,
                    };
                    if let Some(i) = self.indice_bloque(&d.bloque) {
                        self.bloque(i, &hijo);
                    }
                }
            }
            Forma::Sombreado(h) => self.sombreado(h, color, &m),
            Forma::Texto(t) => {
                self.texto_simple(
                    &t.texto,
                    &t.pos,
                    t.alineado.as_ref(),
                    t.alto,
                    t.giro,
                    t.factor_ancho,
                    t.oblicuo,
                    &t.estilo,
                    t.alin_h,
                    t.alin_v,
                    &t.normal,
                    color,
                    &m,
                    t.volteo as i16,
                );
            }
            Forma::TextoM(t) => {
                self.texto_mtext(
                    &t.texto,
                    &t.estilo,
                    &t.pos,
                    t.alto,
                    t.giro,
                    t.direccion.as_ref(),
                    t.adjunto,
                    t.ancho,
                    t.interlineado,
                    &t.normal,
                    color,
                    &m,
                );
            }
            Forma::Atributo(a) => self.atributo(a, color, &m),
            Forma::DefAtributo(_) | Forma::Ventana(_) => {}
            // Los objetos de otras aplicaciones (Civil 3D...), los ACIS
            // (3DSOLID, REGION...) y la MESH: su dibujo de reserva; y los que
            // son 3D y no lo traen (los solidos de un DXF, casi siempre), en
            // alambre.
            Forma::Desconocida { tipo, grafico } => {
                match grafico.as_deref().and_then(crate::proxy::leer) {
                    Some(crate::proxy::Reserva::Dibujo(prims)) if !prims.is_empty() => {
                        self.reserva(&prims, color, &m)
                    }
                    // Un punto COGO sin dibujo: se pinta con los del nodo de
                    // puntos (ver [`Convertidor::puntos_cogo`]).
                    _ if tipo == "AECC_COGO_POINT" && !self.doc.puntos_cogo.is_empty() => {}
                    _ if self.alambre(e, color, &m) => {}
                    // Un dibujo de reserva vacio se dice como no dibujado.
                    Some(crate::proxy::Reserva::Dibujo(_)) => self.c.no_dibujado(tipo),
                    Some(crate::proxy::Reserva::SoloCaja(clase)) => {
                        self.c.no_dibujado(&format!("{PROXY_SIN_DIBUJO}{clase}"))
                    }
                    None => self.c.no_dibujado(tipo),
                }
            }
            Forma::Malla { vertices, caras } => {
                let v: Vec<[f64; 2]> = vertices.iter().map(|q| m.p3(q)).collect();
                for f in caras {
                    // Indices desde 1 (0: no hay); negativo: arista invisible.
                    let idx: Vec<i32> = f.iter().copied().filter(|&i| i != 0).collect();
                    for k in 0..idx.len() {
                        let (a, b) = (idx[k], idx[(k + 1) % idx.len()]);
                        if a <= 0 {
                            continue;
                        }
                        if let (Some(pa), Some(pb)) =
                            (v.get(a as usize - 1), v.get(b.unsigned_abs() as usize - 1))
                        {
                            self.linea(&[*pa, *pb], color);
                        }
                    }
                }
            }
            // Una imagen: por capas se apunta, para que quien exporta la lea.
            Forma::Imagen(im) if self.por_capas.is_some() => {
                let lector_cad::modelo::Imagen {
                    ruta,
                    pos,
                    u,
                    v,
                    tamano,
                } = &**im;
                let o = m.p3(pos);
                let (w, h) = (tamano[0].max(0.0), tamano[1].max(0.0));
                let lado = |v: &P3, n: f64| {
                    let a = m.punto(v[0] * n, v[1] * n, v[2] * n);
                    let z = m.punto(0.0, 0.0, 0.0);
                    [a[0] - z[0], a[1] - z[1]]
                };
                let (u, v) = (lado(u, w), lado(v, h));
                let nombre_capa = &self.capa(capa).nombre;
                if let Some(pc) = self.por_capas.as_mut()
                    && w > 0.0
                    && h > 0.0
                    && !ruta.trim().is_empty()
                {
                    pc.imagenes.push(ImagenDelPlano {
                        capa: nombre_capa.clone(),
                        ruta: ruta.clone(),
                        esquina: o,
                        u,
                        v,
                    });
                }
            }
            Forma::Imagen { .. } | Forma::Rayo { .. } | Forma::LineaX { .. } => {
                self.c.no_dibujado(e.tipo())
            }
        }
    }

    /// El dibujo de reserva de un objeto desconocido, visto desde arriba.
    fn reserva(&mut self, prims: &[crate::proxy::Primitiva], color: u32, m: &Afin) {
        use crate::proxy::Primitiva;
        for p in prims {
            match p {
                Primitiva::Raya { puntos, color: c } => {
                    let pts: Vec<[f64; 2]> =
                        puntos.iter().map(|q| m.punto(q[0], q[1], q[2])).collect();
                    self.linea(&pts, c.unwrap_or(color));
                }
                Primitiva::Caras { puntos, color: c } => {
                    let pts: Vec<[f64; 2]> =
                        puntos.iter().map(|q| m.punto(q[0], q[1], q[2])).collect();
                    self.c.triangulos(&pts, c.unwrap_or(color), None);
                }
                Primitiva::Texto {
                    pos,
                    dir,
                    alto,
                    ancho,
                    texto,
                    color: c,
                } => {
                    let giro = dir[1].atan2(dir[0]);
                    let ancho = if *ancho > 0.0 { *ancho } else { 1.0 };
                    self.texto_simple(
                        texto,
                        pos,
                        None,
                        *alto,
                        giro,
                        ancho,
                        0.0,
                        "",
                        0,
                        0,
                        &Z,
                        c.unwrap_or(color),
                        m,
                        0,
                    );
                }
            }
        }
    }

    fn atributo(&mut self, a: &Atributo, color: u32, m: &Afin) {
        if a.invisible || a.texto.texto.is_empty() {
            return;
        }
        if let Some(mt) = &a.mtext {
            self.texto_mtext(
                &mt.texto,
                &mt.estilo,
                &mt.pos,
                mt.alto,
                mt.giro,
                mt.direccion.as_ref(),
                mt.adjunto,
                mt.ancho,
                mt.interlineado,
                &mt.normal,
                color,
                m,
            );
            return;
        }
        let t = &a.texto;
        self.texto_simple(
            &t.texto,
            &t.pos,
            t.alineado.as_ref(),
            t.alto,
            t.giro,
            t.factor_ancho,
            t.oblicuo,
            &t.estilo,
            t.alin_h,
            t.alin_v,
            &t.normal,
            color,
            m,
            0,
        );
    }

    fn indice_bloque(&self, nombre: &str) -> Option<usize> {
        self.bloques.get(nombre)
    }

    fn insertar(&mut self, e: &'d Entidad, capa: u32, color: u32, cx: &Contexto) {
        let Forma::Insercion(ins) = &e.forma else {
            return;
        };
        let lector_cad::modelo::Insercion {
            bloque,
            pos,
            escala,
            giro,
            normal,
            columnas,
            filas,
            esp_columnas,
            esp_filas,
            atributos,
        } = &**ins;
        // Los atributos van en el sistema de quien contiene al INSERT.
        for at in atributos {
            let Forma::Atributo(a) = &at.forma else {
                continue;
            };
            if !at.invisible && self.capa_visible(self.capa_efectiva(at.capa, cx)) {
                let c = self.color_de(&at.color, capa, color);
                self.atributo(a, c, &cx.m);
            }
        }
        let Some(i) = self.indice_bloque(bloque) else {
            return;
        };
        if cx.profundidad >= PROFUNDIDAD_MAX || self.abiertos.contains(&i) {
            return;
        }
        let base = self.doc.bloques[i].base;
        let (filas, cols) = ((*filas).max(1) as usize, (*columnas).max(1) as usize);
        let mut copias = filas * cols;
        if copias > 1 {
            self.copias_minsert += copias;
            if self.copias_minsert > MINSERT_MAX {
                copias = 1;
            }
        }
        let comun =
            cx.m.por(&ocs(normal))
                .por(&Afin::traslacion(pos[0], pos[1], pos[2]))
                .por(&Afin::giro_z(*giro));
        let escala = Afin::escala(escala[0], escala[1], escala[2])
            .por(&Afin::traslacion(-base[0], -base[1], -base[2]));
        for k in 0..copias {
            let (f, c) = (k / cols, k % cols);
            let m = comun
                .por(&Afin::traslacion(
                    c as f64 * esp_columnas,
                    f as f64 * esp_filas,
                    0.0,
                ))
                .por(&escala);
            let hijo = Contexto {
                m,
                capa: Some(capa),
                color,
                grosor: cx.grosor,
                profundidad: cx.profundidad + 1,
            };
            self.bloque(i, &hijo);
        }
    }

    /// Un color: el del INSERT si es *ByBlock*, el de la capa si es por
    /// capa, o el suyo.
    fn color_de(&self, c: &Color, capa: u32, del_bloque: u32) -> u32 {
        match c {
            Color::PorBloque => del_bloque,
            Color::PorCapa => de_color(&self.capa(capa).color).unwrap_or(COLOR_7),
            c => de_color(c).unwrap_or(COLOR_7),
        }
    }

    fn bloque(&mut self, i: usize, cx: &Contexto) {
        let doc = self.doc;
        let Some(b) = doc.bloques.get(i) else {
            return;
        };
        self.abiertos.insert(i);
        for e in &b.entidades {
            if self.c.lleno() {
                break;
            }
            self.entidad(e, cx);
        }
        self.abiertos.remove(&i);
    }

    /// **Un solido, una superficie o un MESH visto desde arriba, en alambre**
    /// (sus aristas, `tres_d::aristas_de_entidad`), cuando no trae dibujo de
    /// reserva: antes no se veia nada en planta. Dice si pinto algo.
    fn alambre(&mut self, e: &'d Entidad, color: u32, m: &Afin) -> bool {
        if !matches!(
            e.tres_d.as_deref(),
            Some(lector_cad::Geom3d::Acis(_) | lector_cad::Geom3d::Subd(_))
        ) {
            return false;
        }
        let clave = e as *const Entidad as usize;
        let aristas = match self.alambres.get(&clave) {
            Some(a) => a.clone(),
            None => {
                // Un ACIS roto no tumba el plano: se queda sin dibujar.
                let a = std::panic::catch_unwind(|| lector_cad::tres_d::aristas_de_entidad(e, 0.0))
                    .unwrap_or_default();
                let a = std::rc::Rc::new(a);
                self.alambres.insert(clave, a.clone());
                a
            }
        };
        if aristas.is_empty() {
            return false;
        }
        for a in aristas.iter() {
            let pts: Vec<[f64; 2]> = a.iter().map(|q| m.p3(q)).collect();
            self.linea(&pts, color);
        }
        true
    }

    /// **Una polilinea con ancho**, troceada por la libreria
    /// (`lector_cad::teselar`, un plano de esa sola entidad): un poligono por
    /// tramo —el arco entero, no una pieza por cuerda—, unidos en inglete y
    /// con el ancho que cambia a lo largo de un tramo (las flechas). Antes era
    /// un rectangulo por cuerda, sin unir: en cada esquina quedaba una cuna
    /// sin pintar. Va en su plano (`t` lo lleva al del dibujo) y sale como
    /// una sola pieza, para que no se vaya tramo a tramo al alejarse. Dice si
    /// pinto algo (si no, queda la raya de su eje).
    #[allow(clippy::too_many_arguments)]
    fn ancha(
        &mut self,
        tipo: TipoPolilinea,
        vertices: &lector_cad::Vertices,
        cerrada: bool,
        ancho_constante: f64,
        t: &Afin,
        z: f64,
        color: u32,
    ) -> bool {
        let mut mini = self.mini.take().unwrap_or_else(|| {
            let mut d = Dibujo::default();
            d.capas.push(lector_cad::Capa::cero());
            d.bloques.push(lector_cad::Bloque {
                nombre: "*Model_Space".into(),
                ..Default::default()
            });
            d
        });
        let plana = Forma::Polilinea {
            tipo,
            vertices: vertices
                .iter()
                .map(|v| lector_cad::Vertice {
                    p: [v.p[0], v.p[1], 0.0],
                    ..v
                })
                .collect(),
            cerrada,
            elevacion: 0.0,
            ancho_constante,
            normal: lector_cad::Z,
        };
        let o = lector_cad::teselar::OpcionesTeselado {
            tolerancia_relativa: teselar::FLECHA_RELATIVA,
            unir_trazos: false,
            ..Default::default()
        };
        let tes = match mini.bloques.first_mut() {
            Some(b) => {
                b.entidades.clear();
                b.entidades.push(Entidad::nueva(plana));
                lector_cad::teselar::teselar(&mini, &o)
            }
            None => Default::default(),
        };
        self.mini = Some(mini);
        let (mut puntos, mut indices): (Vec<[f64; 2]>, Vec<u32>) = (Vec::new(), Vec::new());
        let mut rayas: Vec<Vec<[f64; 2]>> = Vec::new();
        for (_, e, tp) in tes.recorrer() {
            let pts: Vec<[f64; 2]> = tp.iter().map(|q| t.punto(q[0], q[1], z)).collect();
            if !e.relleno {
                rayas.push(pts);
                continue;
            }
            let base = puntos.len() as u32;
            if convexo(tp) {
                // Lo normal (un tramo recto): un abanico, sin pasar por lyon.
                indices
                    .extend((1..pts.len() as u32 - 1).flat_map(|k| [base, base + k, base + k + 1]));
                puntos.extend(pts);
            } else {
                let (p, i) = crate::relleno::rellenar(&[pts]);
                indices.extend(i.iter().map(|k| base + k));
                puntos.extend(p);
            }
        }
        if indices.is_empty() && rayas.is_empty() {
            return false;
        }
        self.c.malla(&puntos, &indices, color, None);
        // Los tramos sin ancho de una polilinea que lo tiene en otros.
        for r in rayas {
            self.linea(&r, color);
        }
        true
    }

    fn flecha(&mut self, desde: [f64; 2], punta: [f64; 2], largo: f64, color: u32) {
        let (dx, dy) = (punta[0] - desde[0], punta[1] - desde[1]);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-12 || !(largo > 0.0) {
            return;
        }
        let (ux, uy) = (dx / l, dy / l);
        let base = [punta[0] - ux * largo, punta[1] - uy * largo];
        let a = largo / 6.0;
        self.c.triangulos(
            &[
                punta,
                [base[0] - uy * a, base[1] + ux * a],
                [base[0] + uy * a, base[1] - ux * a],
            ],
            color,
            None,
        );
    }

    // ----------------------------------------------------------- sombreados

    fn sombreado(&mut self, h: &Sombreado, color: u32, m: &Afin) {
        let t = m.por(&ocs(&h.normal));
        let z = h.elevacion;
        let anillos = anillos_de(h);
        if anillos.is_empty() {
            return;
        }
        let a_mundo = |p: &[f64; 2]| t.punto(p[0], p[1], z);
        if h.solido || h.lineas.is_empty() {
            let (p, i) = crate::relleno::rellenar(&anillos);
            let p: Vec<[f64; 2]> = p.iter().map(a_mundo).collect();
            self.c.malla(&p, &i, color, None);
            return;
        }
        // Con patron: el contorno relleno; las rayas las pinta la tarjeta.
        let (p, i) = crate::relleno::rellenar(&anillos);
        let p: Vec<[f64; 2]> = p.iter().map(a_mundo).collect();
        let al_plano = [
            t.m[0][0],
            t.m[0][1],
            t.m[1][0],
            t.m[1][1],
            t.m[0][2] * z + t.m[0][3],
            t.m[1][2] * z + t.m[1][3],
        ];
        let familias: Vec<crate::modelo::FamiliaPlano> = h
            .lineas
            .iter()
            .map(|f| crate::modelo::FamiliaPlano {
                angulo: f.angulo,
                base: f.base,
                desplazamiento: f.desplazamiento,
                trazos: f.trazos.clone(),
            })
            .collect();
        self.c.trama(&p, &i, color, al_plano, &familias);
    }

    // ---------------------------------------------------------------- textos

    #[allow(clippy::too_many_arguments)]
    fn texto_simple(
        &mut self,
        valor: &str,
        ins: &P3,
        alineado: Option<&P3>,
        alto: f64,
        giro: f64,
        ancho: f64,
        oblicuo: f64,
        estilo: &str,
        h: u8,
        v: u8,
        normal: &P3,
        color: u32,
        m: &Afin,
        volteo: i16,
    ) {
        let texto = crate::texto::texto_plano(valor);
        self.cuentas.letras += texto.chars().count();
        let t = m.por(&ocs(normal)).por(&volteo_de_texto(
            volteo,
            *ins,
            alineado.copied(),
            h,
            v,
            giro,
        ));
        if let Some(r) = self.recogidos.as_mut()
            && !texto.trim().is_empty()
        {
            let p = t.p3(ins);
            r.push(TextoDelPlano {
                texto: texto.trim().to_string(),
                x: p[0],
                y: p[1],
                alto: alto * t.escala_media(),
                recuadro: Vec::new(),
            });
            self.textos.tiras = Some(Vec::new());
        }
        let fuente = self.fuente_de(estilo);
        self.textos.simple(
            &mut self.c,
            &texto,
            *ins,
            alineado.copied(),
            alto,
            giro,
            ancho,
            oblicuo,
            h,
            v,
            &fuente,
            color,
            &t,
        );
        self.apuntar_recuadro();
    }

    #[allow(clippy::too_many_arguments)]
    fn texto_mtext(
        &mut self,
        valor: &str,
        estilo: &str,
        ins: &P3,
        alto: f64,
        giro: f64,
        dir_x: Option<&P3>,
        ap: u8,
        caja: f64,
        interlineado: f64,
        normal: &P3,
        color: u32,
        m: &Afin,
    ) {
        let mut lineas = {
            let familias = &mut self.familias;
            crate::texto::parrafos_de_mtext_con(valor, &mut |f, negrita| {
                clave_de_familia_recordada(familias, f, negrita)
            })
        };
        // El ancho de letra del estilo vale para todo el MTEXT salvo un \W.
        let ancho_estilo = self.estilo_de_texto(estilo).map_or(1.0, |s| s.factor_ancho);
        if ancho_estilo > 0.0 && (ancho_estilo - 1.0).abs() > 1e-6 {
            for t in lineas.iter_mut().flatten() {
                t.ancho.get_or_insert(ancho_estilo);
            }
        }
        self.cuentas.letras += lineas
            .iter()
            .flatten()
            .map(|l| l.texto.chars().count())
            .sum::<usize>();
        let (t, giro) = match dir_x {
            // La direccion del eje x va en WCS: el giro sale de ella.
            Some(d) if d[0].abs() + d[1].abs() > 1e-12 => (*m, d[1].atan2(d[0])),
            _ => (m.por(&ocs(normal)), giro),
        };
        if let Some(r) = self.recogidos.as_mut() {
            let junto: Vec<String> = lineas
                .iter()
                .map(|l| l.iter().map(|t| t.texto.as_str()).collect::<String>())
                .filter(|l| !l.trim().is_empty())
                .collect();
            if !junto.is_empty() {
                let p = t.p3(ins);
                r.push(TextoDelPlano {
                    texto: junto.join(" ").trim().to_string(),
                    x: p[0],
                    y: p[1],
                    alto: alto * t.escala_media(),
                    recuadro: Vec::new(),
                });
                self.textos.tiras = Some(Vec::new());
            }
        }
        let fuente = self.fuente_de(estilo);
        self.textos.multilinea(
            &mut self.c,
            &lineas,
            *ins,
            alto,
            giro,
            ap,
            caja,
            interlineado,
            &fuente,
            color,
            &t,
        );
        self.apuntar_recuadro();
    }

    /// Tras escribir un texto recogido, su recuadro.
    fn apuntar_recuadro(&mut self) {
        if let Some(tiras) = self.textos.tiras.take()
            && let Some(t) = self.recogidos.as_mut().and_then(|r| r.last_mut())
        {
            t.recuadro = recuadro_de(&tiras);
        }
    }

    fn estilo_de_texto(&self, estilo: &str) -> Option<&'d lector_cad::EstiloTexto> {
        self.doc.estilo(if estilo.is_empty() {
            "Standard"
        } else {
            estilo
        })
    }

    /// La fuente de un estilo: su SHX, o su TrueType por el nombre de la
    /// familia (el registro de Windows dice que fichero es), o su fichero.
    /// Se busca una vez por estilo.
    fn fuente_de(&mut self, estilo: &str) -> String {
        if let Some(f) = self.fuente_de_estilo.get(estilo) {
            return f.clone();
        }
        let f = self.buscar_fuente_de(estilo);
        self.fuente_de_estilo.insert(estilo.to_string(), f.clone());
        f
    }

    fn buscar_fuente_de(&mut self, estilo: &str) -> String {
        let Some(s) = self.estilo_de_texto(estilo) else {
            return String::new();
        };
        let f = s.fuente.trim().to_lowercase();
        if f.ends_with(".shx") {
            return f;
        }
        if let Some(familia) = s.familia_ttf.as_deref().filter(|t| !t.trim().is_empty())
            && let Some(k) = clave_de_familia_recordada(&mut self.familias, familia, false)
        {
            return k;
        }
        if !f.is_empty()
            && !f.contains('.')
            && let Some(k) = clave_de_familia_recordada(&mut self.familias, &f, false)
        {
            return k;
        }
        s.fuente.clone()
    }
}

/// [`crate::texto::clave_de_familia`] recordada en `memo`.
fn clave_de_familia_recordada(
    memo: &mut HashMap<String, [Option<Option<String>>; 2]>,
    familia: &str,
    negrita: bool,
) -> Option<String> {
    let i = usize::from(negrita);
    if let Some(Some(k)) = memo.get(familia).map(|m| &m[i]) {
        return k.clone();
    }
    let k = crate::texto::clave_de_familia(familia, negrita);
    memo.entry(familia.to_string()).or_default()[i] = Some(k.clone());
    k
}

/// Lo que barre un arco de `inicio` a `fin` (antihorario), entre 0 y una
/// vuelta. Sin bucles: con un angulo enorme sumar vueltas no terminaria.
fn barrido_de(inicio: f64, fin: f64) -> f64 {
    let b = (fin - inicio).rem_euclid(std::f64::consts::TAU);
    if b > 0.0 && b.is_finite() {
        b
    } else {
        std::f64::consts::TAU
    }
}

/// El largo de la flecha de un LEADER: `$DIMASZ` por `$DIMSCALE`, como el
/// estilo de cota de por defecto (los LEADER de 2000 en adelante no lo
/// guardan en la entidad).
fn tamano_de_flecha(d: &Dibujo) -> f64 {
    let c = &d.cabecera;
    let escala = if c.dimscale > 0.0 && c.dimscale.is_finite() {
        c.dimscale
    } else {
        1.0
    };
    if c.dimasz > 0.0 && c.dimasz.is_finite() {
        c.dimasz * escala
    } else {
        0.0
    }
}

/// Si un poligono es convexo (todas sus esquinas giran hacia el mismo lado).
fn convexo(p: &[[f64; 2]]) -> bool {
    let n = p.len();
    if n < 3 {
        return false;
    }
    let mut signo = 0.0f64;
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let x = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if x != 0.0 {
            if signo != 0.0 && x.signum() != signo {
                return false;
            }
            signo = x.signum();
        }
    }
    signo != 0.0
}

/// Los contornos de un sombreado (en su plano, sin los huecos de los
/// textos), cada uno troceado.
pub(crate) fn anillos_de(h: &Sombreado) -> Vec<Vec<[f64; 2]>> {
    let mut anillos: Vec<Vec<[f64; 2]>> = Vec::new();
    for camino in &h.contornos {
        if camino.flags & 8 != 0 {
            continue; // el hueco de un texto
        }
        let mut a: Vec<[f64; 2]> = Vec::new();
        for borde in &camino.bordes {
            match borde {
                Borde::Linea { a: p, b: q } => {
                    a.push(*p);
                    a.push(*q);
                }
                Borde::Arco {
                    centro,
                    radio,
                    inicio,
                    fin,
                    antihorario,
                } => {
                    // En sentido horario los angulos del fichero van reflejados.
                    let mut p = if *antihorario {
                        teselar::arco(*centro, *radio, *inicio, *fin)
                    } else {
                        let mut v = teselar::arco(*centro, *radio, -*fin, -*inicio);
                        v.reverse();
                        v
                    };
                    a.append(&mut p);
                }
                Borde::Elipse {
                    centro,
                    eje,
                    razon,
                    inicio,
                    fin,
                    antihorario,
                } => {
                    let mut p = if *antihorario {
                        teselar::elipse(*centro, *eje, *razon, *inicio, *fin)
                    } else {
                        let mut v = teselar::elipse(*centro, *eje, *razon, -*fin, -*inicio);
                        v.reverse();
                        v
                    };
                    a.append(&mut p);
                }
                Borde::Spline {
                    grado,
                    nudos,
                    control,
                    pesos,
                } => {
                    if control.len() >= 2 {
                        let cp: Vec<[f64; 3]> = control.iter().map(|c| [c[0], c[1], 0.0]).collect();
                        let mut p = teselar::spline((*grado).max(1) as usize, nudos, &cp, pesos);
                        a.append(&mut p);
                    }
                }
                Borde::Polilinea { vertices, cerrada } => {
                    let v: Vec<([f64; 2], f64)> =
                        vertices.iter().map(|v| ([v[0], v[1]], v[2])).collect();
                    a.extend(polilinea_2d(&v, *cerrada));
                }
            }
        }
        a.dedup();
        if a.len() >= 3 && a.len() < 200_000 {
            anillos.push(a);
        }
    }
    anillos
}

/// Si `t` lleva un circulo a un circulo (giro, escala igual en los dos ejes,
/// espejo), su centro, su radio y donde empieza el arco en el plano. Si no
/// (escala distinta en x e y, o inclinado en 3D), `None`: se trocea.
fn como_circulo(
    t: &Afin,
    centro: [f64; 3],
    radio: f64,
    inicio: f64,
    barrido: f64,
) -> Option<([f64; 2], f64, f64)> {
    let (a, b, c, d) = (t.m[0][0], t.m[0][1], t.m[1][0], t.m[1][1]);
    let s = (a * a + c * c).sqrt();
    if !(s > 0.0) || !s.is_finite() {
        return None;
    }
    let tol = s * 1e-6;
    let giro = (a - d).abs() < tol && (b + c).abs() < tol;
    let espejo = (a + d).abs() < tol && (b - c).abs() < tol;
    if !giro && !espejo {
        return None;
    }
    let psi = c.atan2(a);
    let inicio_plano = if giro {
        inicio + psi
    } else {
        psi - (inicio + barrido)
    };
    let cen = t.punto(centro[0], centro[1], centro[2]);
    Some((cen, radio * s, inicio_plano))
}

fn dibujable(e: &Entidad) -> bool {
    !matches!(e.forma, Forma::Ventana(_))
}

/// Un color resuelto sin convertidor (como [`Convertidor::color_de`]): el
/// del INSERT si es *ByBlock*, el de la capa si es por capa, o el suyo.
pub(crate) fn color_resuelto(doc: &Dibujo, c: &Color, capa: u32, del_bloque: u32) -> u32 {
    match c {
        Color::PorBloque => del_bloque,
        Color::PorCapa => doc
            .capas
            .get(capa as usize)
            .and_then(|l| de_color(&l.color))
            .unwrap_or(COLOR_7),
        c => de_color(c).unwrap_or(COLOR_7),
    }
}

/// Los puntos de una polilinea 2D con sus *bulges*.
pub fn polilinea_2d(v: &[([f64; 2], f64)], cerrada: bool) -> Vec<[f64; 2]> {
    if v.is_empty() {
        return Vec::new();
    }
    let mut out = vec![v[0].0];
    let n = v.len();
    let tramos = if cerrada { n } else { n - 1 };
    for i in 0..tramos {
        let (p, b) = v[i];
        let q = v[(i + 1) % n].0;
        teselar::tramo_bulge(p, q, b, &mut out);
    }
    out
}

/// Abre y convierte por capas (para exportar). Bloquea: proceso aparte.
pub fn convertir_fichero_por_capas(ruta: &std::path::Path) -> Result<PlanoPorCapas, String> {
    let doc = crate::leer::leer(ruta)?;
    Ok(Convertidor::por_capas(&doc).convertir_por_capas())
}

/// **Los textos del plano con su sitio** (TEXT, MTEXT y atributos, tambien
/// los de dentro de los bloques, ya colocados). Recorre el plano como al
/// dibujarlo, asi que cae donde se ve. Bloquea: proceso aparte, como leer.
pub fn textos_del_fichero(ruta: &std::path::Path) -> Result<Vec<TextoDelPlano>, String> {
    let doc = crate::leer::leer(ruta)?;
    let mut c = Convertidor::nuevo(&doc);
    c.recogidos = Some(Vec::new());
    c.recorrer();
    Ok(c.recogidos.take().unwrap_or_default())
}

/// Abre y convierte. Bloquea: hilo o proceso aparte. Si el plano tiene algo
/// en 3D, lo apunta en `sin_dibujar` (`3d: 3DSOLID`...,
/// [`crate::convertir3d::CON_3D`]): el visor ofrece entonces verlo en 3D.
pub fn convertir_fichero(ruta: &std::path::Path) -> Result<(Modelo, Cuentas), String> {
    convertir_fichero_con_civil(ruta).map(|(m, c, _)| (m, c))
}

/// Como [`convertir_fichero`], y con lo de Civil 3D y la georreferencia
/// ([`crate::civil::LoCivil`], lo que va al lado del plano leido) y las
/// presentaciones del plano en [`Modelo::presentaciones`].
pub fn convertir_fichero_con_civil(
    ruta: &std::path::Path,
) -> Result<(Modelo, Cuentas, Option<crate::civil::LoCivil>), String> {
    let doc = crate::leer::leer(ruta)?;
    let civil = crate::civil::LoCivil::de_dibujo(&doc);
    let (mut m, c) = Convertidor::nuevo(&doc).convertir();
    // Las presentaciones con algo (Android 0.237): para las pestañas del visor.
    m.presentaciones = crate::presentaciones::nombres(&doc);
    for (tipo, n) in crate::convertir3d::lo_que_tiene_3d(&doc) {
        m.sin_dibujar
            .push((format!("{}{tipo}", crate::convertir3d::CON_3D), n));
    }
    Ok((m, c, civil))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_matriz_del_insert_resta_el_punto_base_y_gira() {
        // Bloque con base (1,0), insertado en (10,0) girado 90 y escala 2.
        let m = Afin::traslacion(10.0, 0.0, 0.0)
            .por(&Afin::giro_z(std::f64::consts::FRAC_PI_2))
            .por(&Afin::escala(2.0, 2.0, 1.0))
            .por(&Afin::traslacion(-1.0, 0.0, 0.0));
        let p = m.punto(1.0, 0.0, 0.0);
        assert!((p[0] - 10.0).abs() < 1e-9 && p[1].abs() < 1e-9);
        let q = m.punto(2.0, 0.0, 0.0);
        assert!((q[0] - 10.0).abs() < 1e-9 && (q[1] - 2.0).abs() < 1e-9);
    }

    #[test]
    fn el_recuadro_de_un_texto_va_girado_como_el() {
        // Dos renglones a 90 grados: se lee hacia arriba y las letras miran a
        // la izquierda.
        let r = recuadro_de(&[
            [[0.0, 0.0], [0.0, 10.0], [-2.0, 10.0], [-2.0, 0.0]],
            [[3.0, 0.0], [3.0, 14.0], [1.0, 14.0], [1.0, 0.0]],
        ]);
        let espero = [[3.0, 0.0], [3.0, 14.0], [-2.0, 14.0], [-2.0, 0.0]];
        for (a, b) in r.iter().zip(espero) {
            assert!((a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9, "{r:?}");
        }
        assert_eq!(r.len(), 4);
        assert!(recuadro_de(&[]).is_empty());
    }

    #[test]
    fn la_normal_hacia_abajo_da_la_vuelta_a_x() {
        let t = ocs(&[0.0, 0.0, -1.0]);
        let p = t.punto(1.0, 0.0, 0.0);
        assert!((p[0] + 1.0).abs() < 1e-9);
        // Caso negativo: la normal de siempre no cambia nada.
        assert_eq!(ocs(&[0.0, 0.0, 1.0]), Afin::IDENTIDAD);
    }

    #[test]
    fn un_circulo_girado_o_en_espejo_sigue_siendo_circulo_y_estirado_no() {
        let (c, r, a) = como_circulo(
            &Afin::giro_z(1.0).por(&Afin::escala(2.0, 2.0, 1.0)),
            [1.0, 0.0, 0.0],
            3.0,
            0.5,
            1.0,
        )
        .unwrap();
        assert!((r - 6.0).abs() < 1e-9 && (a - 1.5).abs() < 1e-9);
        assert!((c[0] - 2.0 * 1f64.cos()).abs() < 1e-9);
        // En espejo (x -> -x): un arco de 0 a 90 queda de 90 a 180.
        let (_, _, a) = como_circulo(
            &Afin::escala(-1.0, 1.0, 1.0),
            [0.0; 3],
            1.0,
            0.0,
            std::f64::consts::FRAC_PI_2,
        )
        .unwrap();
        assert!((a - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{a}");
        // Caso negativo: estirado no es un circulo.
        assert!(como_circulo(&Afin::escala(2.0, 1.0, 1.0), [0.0; 3], 1.0, 0.0, 1.0).is_none());
    }

    #[test]
    fn el_color_7_cambia_con_el_fondo_y_los_demas_no() {
        assert_eq!(de_color(&Color::Indice(7)), Some(COLOR_7));
        assert_eq!(de_color(&Color::Indice(1)), Some(rgba(255, 0, 0)));
        assert_eq!(
            de_color(&Color::Rgb(0x10_20_30)),
            Some(rgba(0x10, 0x20, 0x30))
        );
        assert_eq!(de_color(&Color::PorCapa), None);
    }

    #[test]
    fn el_barrido_de_un_arco_da_la_vuelta_y_no_se_cuelga() {
        let b = barrido_de(1.5 * std::f64::consts::PI, 0.5 * std::f64::consts::PI);
        assert!((b - std::f64::consts::PI).abs() < 1e-9);
        assert!((barrido_de(1.0, 1.0) - std::f64::consts::TAU).abs() < 1e-12);
        // Caso negativo: un angulo absurdo no cuelga y da una vuelta.
        assert!(barrido_de(0.0, f64::NAN) == std::f64::consts::TAU);
        assert!(barrido_de(0.0, 1e300).is_finite());
    }

    /// Un plano con estas entidades en el espacio modelo.
    fn plano(entidades: Vec<Entidad>) -> Dibujo {
        let mut d = Dibujo::default();
        d.capas.push(lector_cad::Capa::cero());
        d.bloques.push(lector_cad::Bloque {
            nombre: "*Model_Space".into(),
            entidades,
            ..Default::default()
        });
        d
    }

    fn recta(a: [f64; 2], b: [f64; 2]) -> Entidad {
        Entidad::nueva(Forma::Linea {
            a: [a[0], a[1], 0.0],
            b: [b[0], b[1], 0.0],
        })
    }

    fn tiras(m: &Modelo) -> usize {
        m.lineas
            .iter()
            .filter(|i| **i == crate::modelo::CORTE)
            .count()
    }

    #[test]
    fn las_rectas_seguidas_que_se_tocan_son_una_sola_raya() {
        // Un arco explotado en 40 rectas de 1 cm en un plano de 100 m: suelta,
        // cada una era una pieza diminuta que se iba al alejarse.
        let mut e: Vec<Entidad> = (0..40)
            .map(|i| {
                let p = |k: i32| [(k as f64 * 0.04).cos(), (k as f64 * 0.04).sin()];
                recta(p(i), p(i + 1))
            })
            .collect();
        e.push(recta([0.0, 0.0], [100.0, 0.0]));
        let (m, _) = Convertidor::nuevo(&plano(e)).convertir();
        assert_eq!(tiras(&m), 2, "el arco y la recta larga");
        assert_eq!(m.vertices.len(), 41 + 2);
        // El arco entero mide casi un metro: va en un tramo de ese tamano, no en 40 de un centimetro.
        assert!(
            m.tramos_lineas.iter().all(|t| t.tamano >= 0.5),
            "{:?}",
            m.tramos_lineas
        );
        // Casos negativos: otro color no se une; ni una recta que vuelve por donde vino; ni lo que no se toca.
        let mut roja = recta([1.0, 0.0], [2.0, 0.0]);
        roja.color = Color::Indice(1);
        let e = vec![
            recta([0.0, 0.0], [1.0, 0.0]),
            roja,
            recta([5.0, 0.0], [6.0, 0.0]),
            recta([6.0, 0.0], [5.0, 0.0]),
            recta([7.0, 0.0], [7.0, 0.0]),
        ];
        let (m, _) = Convertidor::nuevo(&plano(e)).convertir();
        assert_eq!(tiras(&m), 4, "la de largo cero no pinta nada");
    }

    #[test]
    fn el_circulo_de_una_polilinea_es_redondo_aunque_el_plano_sea_enorme() {
        // Un circulo de 5 mm de radio hecho con dos medias vueltas (como los
        // hace AutoCAD con DONUT) en un plano con un objeto olvidado a 340 km:
        // la tolerancia de antes (la del plano) lo dejaba en cuatro lados.
        let v = |x: f64| lector_cad::Vertice {
            p: [x, 0.0, 0.0],
            bulto: 1.0,
            ..Default::default()
        };
        let circulo = Entidad::nueva(Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: vec![v(-0.005), v(0.005)].into(),
            cerrada: true,
            elevacion: 0.0,
            ancho_constante: 0.0,
            normal: lector_cad::Z,
        });
        let mut d = plano(vec![circulo, recta([340_000.0, 0.0], [340_001.0, 0.0])]);
        d.cabecera.ext_min = Some([-1.0, -1.0, 0.0]);
        d.cabecera.ext_max = Some([340_001.0, 1.0, 0.0]);
        let (m, _) = Convertidor::nuevo(&d).convertir();
        assert!(m.vertices.len() - 2 >= 64, "{} vertices", m.vertices.len());
        // Todos a 5 mm del centro (con lo que da un f32 a 170 km del origen no
        // se puede medir: se mira en un plano sin lo lejano).
        let (m, _) = Convertidor::nuevo(&plano(vec![d.modelo()[0].clone()])).convertir();
        for p in &m.vertices {
            let r =
                ((p.x as f64 + m.origen[0]).powi(2) + (p.y as f64 + m.origen[1]).powi(2)).sqrt();
            assert!((r - 0.005).abs() < 1e-6, "{r}");
        }
    }

    #[test]
    fn la_polilinea_ancha_va_unida_en_inglete_y_en_una_pieza() {
        // Una L de 10 x 10 con 2 de ancho: su area es 2·(10 + 10) = 40 con el
        // inglete; con un rectangulo por tramo, sin unir, faltaba la cuna de
        // la esquina (y lo solapado se pintaba dos veces).
        let v = |x: f64, y: f64| lector_cad::Vertice {
            p: [x, y, 0.0],
            ..Default::default()
        };
        let ele = Entidad::nueva(Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0)].into(),
            cerrada: false,
            elevacion: 0.0,
            ancho_constante: 2.0,
            normal: lector_cad::Z,
        });
        let (m, _) = Convertidor::nuevo(&plano(vec![ele.clone()])).convertir();
        let area: f64 = m
            .triangulos
            .chunks_exact(3)
            .map(|t| {
                let p = |i: u32| {
                    (
                        m.vertices[i as usize].x as f64,
                        m.vertices[i as usize].y as f64,
                    )
                };
                let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
                ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() / 2.0
            })
            .sum();
        assert!((area - 40.0).abs() < 1e-3, "area {area}");
        // La punta de fuera de la esquina, (11, -1), esta pintada.
        assert!(
            m.vertices
                .iter()
                .any(|p| (p.x as f64 + m.origen[0] - 11.0).abs() < 1e-4
                    && (p.y as f64 + m.origen[1] + 1.0).abs() < 1e-4)
        );
        // Una sola pieza: no se va tramo a tramo al alejarse.
        assert_eq!(m.tramos_triangulos.len(), 1);
        assert!(m.lineas.is_empty());
        // Caso negativo: sin ancho es una raya, sin relleno.
        let mut fina = ele;
        if let Forma::Polilinea {
            ancho_constante, ..
        } = &mut fina.forma
        {
            *ancho_constante = 0.0;
        }
        let (m, _) = Convertidor::nuevo(&plano(vec![fina])).convertir();
        assert!(m.triangulos.is_empty() && tiras(&m) == 1);
    }

    #[test]
    #[ignore = "convierte los planos de muestra de E:/pindesk-cad/muestras"]
    fn convierte_las_muestras() {
        for e in std::fs::read_dir("E:/pindesk-cad/muestras")
            .unwrap()
            .flatten()
        {
            let t = std::time::Instant::now();
            match convertir_fichero(&e.path()) {
                Ok((m, c)) => println!(
                    "{:?}: {:?} entidades={} letras={} vertices={} lineas={} tri={} tramos={}+{} sin_dibujar={:?}
   {:?}",
                    e.file_name(),
                    t.elapsed(),
                    c.entidades,
                    c.letras,
                    m.bytes_gpu() / 1_000_000,
                    m.lineas.len(),
                    m.triangulos.len() / 3,
                    m.tramos_lineas.len(),
                    m.tramos_triangulos.len(),
                    m.sin_dibujar,
                    c.vertices_por_tipo
                ),
                Err(err) => println!("{:?}: ERROR {err}", e.file_name()),
            }
        }
    }
}

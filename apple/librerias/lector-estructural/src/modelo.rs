//! **El modelo de cálculo, igual para todos los programas**: nudos, barras, áreas, apoyos, pisos, secciones,
//! materiales, cargas y las tablas que trae el archivo. Las coordenadas van **en las unidades del archivo** y con
//! **Z hacia arriba** (cada lector gira lo suyo: STAAD y OpenSees en 2D tienen Y arriba); [`Unidades::a_metros`]
//! dice cuánto es una unidad de longitud en metros.

use crate::unidades::Unidades;

/// De qué programa y archivo sale el modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    /// SAP2000 en texto: `.s2k` y su copia `.$2k` (tablas `TABLE: "..."`).
    Sap2000,
    /// ETABS en texto: `.e2k` y su copia `.$et` (secciones `$ ...`).
    Etabs,
    /// ETABS (u otro de CSI) exportado como tablas (`TABLE:`) en vez de `.e2k`.
    EtabsTablas,
    /// SAFE en texto: `.f2k` (tablas).
    Safe,
    /// CSiBridge en texto: `.b2k` y `.$br` (tablas, como SAP2000).
    CsiBridge,
    /// STAAD.Pro: `.std`.
    Staad,
    /// OpenSees en Tcl: `.tcl`.
    OpenSees,
    /// Robot Structural Analysis en texto: `.str` (`ROBOT97`).
    Robot,
}

impl Formato {
    /// El nombre del programa, para decirlo.
    pub fn programa(self) -> &'static str {
        match self {
            Formato::Sap2000 => "SAP2000",
            Formato::Etabs | Formato::EtabsTablas => "ETABS",
            Formato::Safe => "SAFE",
            Formato::CsiBridge => "CSiBridge",
            Formato::Staad => "STAAD.Pro",
            Formato::OpenSees => "OpenSees",
            Formato::Robot => "Robot Structural Analysis",
        }
    }
}

/// Un nudo (joint / point / node).
#[derive(Debug, Clone, PartialEq)]
pub struct Nudo {
    pub nombre: String,
    /// En unidades del archivo, Z arriba.
    pub p: [f64; 3],
    /// El piso en que está (índice en [`ModeloEstructural::pisos`]), si el archivo lo dice.
    pub piso: Option<usize>,
}

/// Qué es una barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoBarra {
    Viga,
    Columna,
    Arriostre,
    /// Una barra sin más (lo que no dice el archivo y no se decide por su dirección).
    Barra,
    /// Un enlace (link): aisladores, amortiguadores, muelles entre dos nudos.
    Enlace,
    Cable,
    Tendon,
}

/// Una barra (frame / line / member / element de dos nudos).
#[derive(Debug, Clone, PartialEq)]
pub struct Barra {
    pub nombre: String,
    pub i: usize,
    pub j: usize,
    pub tipo: TipoBarra,
    /// Si el tipo lo dijo el archivo (ETABS) o se sacó de su dirección (SAP2000, STAAD…).
    pub tipo_del_archivo: bool,
    pub seccion: Option<String>,
    /// El material asignado aparte del de la sección (casi nunca).
    pub material: Option<String>,
    pub piso: Option<usize>,
    /// El giro de la sección sobre su eje (grados).
    pub angulo: f64,
    /// El punto de inserción de CSI (1–11; 10, el centroide, si no se dice).
    pub punto_cardinal: u8,
}

/// Qué es un área.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoArea {
    Losa,
    Muro,
    Rampa,
    /// Un área sin más (shell, plate, membrane).
    Area,
}

/// Un área (shell / area / floor / wall / plate) de tres o más nudos.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub nombre: String,
    pub nudos: Vec<usize>,
    pub tipo: TipoArea,
    pub tipo_del_archivo: bool,
    pub seccion: Option<String>,
    pub piso: Option<usize>,
    /// El espesor, en unidades del archivo (si lo da la sección o el elemento).
    pub espesor: Option<f64>,
}

/// Un sólido (8 nudos, de SAP2000).
#[derive(Debug, Clone, PartialEq)]
pub struct Solido {
    pub nombre: String,
    pub nudos: Vec<usize>,
}

/// Un apoyo: qué desplazamientos (UX, UY, UZ) y giros (RX, RY, RZ) están impedidos.
#[derive(Debug, Clone, PartialEq)]
pub struct Apoyo {
    pub nudo: usize,
    pub impedidos: [bool; 6],
    /// Si además (o en vez) hay un muelle.
    pub muelle: bool,
}

impl Apoyo {
    /// Cómo se llama el apoyo.
    pub fn clase(&self) -> ClaseDeApoyo {
        let r = &self.impedidos;
        if r.iter().all(|x| *x) {
            ClaseDeApoyo::Empotrado
        } else if r[0] && r[1] && r[2] {
            ClaseDeApoyo::Articulado
        } else if r.iter().any(|x| *x) {
            ClaseDeApoyo::Deslizante
        } else {
            ClaseDeApoyo::Muelle
        }
    }

    /// Lo impedido, como lo escribe CSI («UX UY UZ RX»).
    pub fn texto(&self) -> String {
        const N: [&str; 6] = ["UX", "UY", "UZ", "RX", "RY", "RZ"];
        let v: Vec<&str> = N
            .iter()
            .zip(self.impedidos)
            .filter(|(_, b)| *b)
            .map(|(n, _)| *n)
            .collect();
        v.join(" ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaseDeApoyo {
    Empotrado,
    Articulado,
    /// Algo impedido pero no las tres traslaciones (un rodillo, un deslizadero).
    Deslizante,
    /// Solo muelles.
    Muelle,
}

/// La forma de una sección, con sus medidas en unidades del archivo. `h` es el canto (a lo largo del eje local
/// 2 de CSI, «t3»), `b` el ancho (eje local 3, «t2»).
#[derive(Debug, Clone, PartialEq)]
pub enum Forma {
    Rectangular {
        h: f64,
        b: f64,
    },
    Circular {
        d: f64,
    },
    Tubo {
        d: f64,
        t: f64,
    },
    Cajon {
        h: f64,
        b: f64,
        tf: f64,
        tw: f64,
    },
    I {
        h: f64,
        b: f64,
        tf: f64,
        tw: f64,
        bb: f64,
        tfb: f64,
    },
    T {
        h: f64,
        b: f64,
        tf: f64,
        tw: f64,
    },
    Canal {
        h: f64,
        b: f64,
        tf: f64,
        tw: f64,
    },
    Angulo {
        h: f64,
        b: f64,
        tf: f64,
        tw: f64,
    },
    /// Sin medidas que dibujar: se dibuja como una barra fina.
    Desconocida,
}

impl Forma {
    /// El canto y el ancho que ocupa (0 si no se sabe).
    pub fn caja(&self) -> (f64, f64) {
        match *self {
            Forma::Rectangular { h, b }
            | Forma::Cajon { h, b, .. }
            | Forma::T { h, b, .. }
            | Forma::Canal { h, b, .. }
            | Forma::Angulo { h, b, .. } => (h, b),
            Forma::I { h, b, bb, .. } => (h, b.max(bb)),
            Forma::Circular { d } | Forma::Tubo { d, .. } => (d, d),
            Forma::Desconocida => (0.0, 0.0),
        }
    }

    /// Si sus medidas son razonables (positivas y finitas).
    pub fn valida(&self) -> bool {
        let (h, b) = self.caja();
        h.is_finite() && b.is_finite() && h > 0.0 && b > 0.0
    }
}

/// Una sección de barra.
#[derive(Debug, Clone, PartialEq)]
pub struct Seccion {
    pub nombre: String,
    pub material: Option<String>,
    pub forma: Forma,
    /// La forma como la dice el archivo («Concrete Rectangular», «I/Wide Flange», «TABLE ST W6X9»).
    pub forma_texto: String,
    /// Si las medidas salen del nombre del perfil (W14X342, IPE300) y no del archivo: son aproximadas.
    pub aproximada: bool,
    /// El resto de lo que dice el archivo (área, inercias…), tal cual.
    pub propiedades: Vec<(String, String)>,
}

/// Una sección de área (losa, muro, shell).
#[derive(Debug, Clone, PartialEq)]
pub struct SeccionDeArea {
    pub nombre: String,
    pub material: Option<String>,
    pub espesor: Option<f64>,
    /// «Slab», «Wall», «Deck», «Shell-Thin»…
    pub tipo: Option<String>,
    pub propiedades: Vec<(String, String)>,
}

/// Un material.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub nombre: String,
    /// «Steel», «Concrete», «Rebar», «Aluminum»…
    pub tipo: Option<String>,
    pub propiedades: Vec<(String, String)>,
}

impl Material {
    /// La clase del material, para el color.
    pub fn clase(&self) -> ClaseDeMaterial {
        clase_de_material(self.tipo.as_deref().unwrap_or(&self.nombre))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaseDeMaterial {
    Hormigon,
    Acero,
    Madera,
    Aluminio,
    Albanileria,
    Otro,
}

/// La clase de un material por su tipo o su nombre («Concrete», «STEEL», «A992Fy50», «4000Psi», «C30/37»).
pub fn clase_de_material(texto: &str) -> ClaseDeMaterial {
    let t = texto.to_ascii_lowercase();
    if t.contains("concre")
        || t.contains("conc")
        || t.contains("hormig")
        || t.contains("psi")
        || t.starts_with("c2")
        || t.starts_with("c3")
        || t.starts_with("c4")
        || t.starts_with("fc")
    {
        ClaseDeMaterial::Hormigon
    } else if t.contains("steel")
        || t.contains("acero")
        || t.starts_with('a') && t.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
        || t.contains("rebar")
        || t.contains("tendon")
        || t.starts_with('s') && t.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
    {
        ClaseDeMaterial::Acero
    } else if t.contains("wood") || t.contains("timber") || t.contains("madera") {
        ClaseDeMaterial::Madera
    } else if t.contains("alum") {
        ClaseDeMaterial::Aluminio
    } else if t.contains("mason") || t.contains("brick") || t.contains("albañ") {
        ClaseDeMaterial::Albanileria
    } else {
        ClaseDeMaterial::Otro
    }
}

/// Un piso (Story de ETABS): su cota, en unidades del archivo.
#[derive(Debug, Clone, PartialEq)]
pub struct Piso {
    pub nombre: String,
    pub cota: f64,
    /// Si es un nivel sacado de las cotas del modelo (SAP2000, STAAD) y no un piso del archivo.
    pub deducido: bool,
}

/// Sobre qué cae una carga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sobre {
    Nudo(usize),
    Barra(usize),
    Area(usize),
}

/// Una carga sobre un elemento: su patrón (o caso) y lo que dice, en texto.
#[derive(Debug, Clone, PartialEq)]
pub struct Carga {
    pub patron: String,
    pub sobre: Sobre,
    pub texto: String,
}

/// Una tabla del archivo (patrones, casos, combinaciones, cargas, resultados…): sus columnas y sus filas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tabla {
    pub nombre: String,
    /// «carga», «caso», «combinacion», «resultado», «definicion»…
    pub clase: String,
    pub columnas: Vec<String>,
    pub filas: Vec<Vec<String>>,
}

impl Tabla {
    pub fn nueva(nombre: &str, clase: &str, columnas: &[&str]) -> Tabla {
        Tabla {
            nombre: nombre.into(),
            clase: clase.into(),
            columnas: columnas.iter().map(|c| c.to_string()).collect(),
            filas: Vec::new(),
        }
    }
}

/// Un eje de la rejilla, en planta (unidades del archivo).
#[derive(Debug, Clone, PartialEq)]
pub struct Eje {
    pub nombre: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
}

/// **El modelo leído.**
#[derive(Debug, Clone, PartialEq)]
pub struct ModeloEstructural {
    pub formato: Formato,
    /// El programa y su versión como los dice el archivo («ETABS 17.0.1»).
    pub programa: Option<String>,
    pub titulo: Option<String>,
    pub unidades: Unidades,
    pub nudos: Vec<Nudo>,
    pub barras: Vec<Barra>,
    pub areas: Vec<Area>,
    pub solidos: Vec<Solido>,
    pub apoyos: Vec<Apoyo>,
    pub secciones: Vec<Seccion>,
    pub secciones_de_area: Vec<SeccionDeArea>,
    pub materiales: Vec<Material>,
    /// De abajo arriba.
    pub pisos: Vec<Piso>,
    pub ejes: Vec<Eje>,
    pub cargas: Vec<Carga>,
    /// Las tablas del archivo que no son geometría: patrones, casos, combinaciones, cargas y resultados.
    pub tablas: Vec<Tabla>,
    /// Lo que no se pudo leer o se leyó a medias, en español.
    pub avisos: Vec<String>,
    /// Si el archivo tiene la Y hacia arriba (STAAD, OpenSees en 2D…): sus coordenadas se giraron a Z arriba con
    /// `(x, y, z) → (x, −z, y)`; [`ModeloEstructural::como_en_el_archivo`] las deshace para enseñarlas.
    pub y_arriba: bool,
}

impl ModeloEstructural {
    pub fn nuevo(formato: Formato) -> ModeloEstructural {
        ModeloEstructural {
            formato,
            programa: None,
            titulo: None,
            unidades: Unidades::desconocidas(),
            nudos: Vec::new(),
            barras: Vec::new(),
            areas: Vec::new(),
            solidos: Vec::new(),
            apoyos: Vec::new(),
            secciones: Vec::new(),
            secciones_de_area: Vec::new(),
            materiales: Vec::new(),
            pisos: Vec::new(),
            ejes: Vec::new(),
            cargas: Vec::new(),
            tablas: Vec::new(),
            avisos: Vec::new(),
            y_arriba: false,
        }
    }

    /// Un punto del modelo (Z arriba) como lo escribe el archivo.
    pub fn como_en_el_archivo(&self, p: [f64; 3]) -> [f64; 3] {
        if self.y_arriba {
            [p[0], p[2], -p[1]]
        } else {
            p
        }
    }

    pub fn seccion(&self, nombre: &str) -> Option<&Seccion> {
        self.secciones
            .iter()
            .find(|s| s.nombre.eq_ignore_ascii_case(nombre))
    }

    pub fn seccion_de_area(&self, nombre: &str) -> Option<&SeccionDeArea> {
        self.secciones_de_area
            .iter()
            .find(|s| s.nombre.eq_ignore_ascii_case(nombre))
    }

    pub fn material(&self, nombre: &str) -> Option<&Material> {
        self.materiales
            .iter()
            .find(|s| s.nombre.eq_ignore_ascii_case(nombre))
    }

    /// El material de una barra: el suyo, o el de su sección.
    pub fn material_de_barra<'a>(&'a self, b: &'a Barra) -> Option<&'a str> {
        b.material
            .as_deref()
            .filter(|m| !m.eq_ignore_ascii_case("default"))
            .or_else(|| {
                b.seccion
                    .as_deref()
                    .and_then(|s| self.seccion(s))
                    .and_then(|s| s.material.as_deref())
            })
    }

    /// El material de un área: el de su sección.
    pub fn material_de_area<'a>(&'a self, a: &'a Area) -> Option<&'a str> {
        a.seccion
            .as_deref()
            .and_then(|s| self.seccion_de_area(s))
            .and_then(|s| s.material.as_deref())
    }

    /// La longitud de una barra, en unidades del archivo.
    pub fn longitud(&self, b: &Barra) -> f64 {
        match (self.nudos.get(b.i), self.nudos.get(b.j)) {
            (Some(p), Some(q)) => distancia(p.p, q.p),
            _ => 0.0,
        }
    }

    /// Si no hay nada que dibujar.
    pub fn vacio(&self) -> bool {
        self.barras.is_empty()
            && self.areas.is_empty()
            && self.solidos.is_empty()
            && self.apoyos.is_empty()
    }

    /// Las cargas de un elemento.
    pub fn cargas_de(&self, s: Sobre) -> impl Iterator<Item = &Carga> {
        self.cargas.iter().filter(move |c| c.sobre == s)
    }
}

pub fn distancia(p: [f64; 3], q: [f64; 3]) -> f64 {
    ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt()
}

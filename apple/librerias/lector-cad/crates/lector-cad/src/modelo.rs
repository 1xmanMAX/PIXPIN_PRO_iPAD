//! **El modelo del plano**, igual venga de un DWG o de un DXF.
//!
//! Todo lo que se dibuja vive en un [`Bloque`]: el espacio modelo es el
//! bloque `*Model_Space`, cada presentacion tiene el suyo (`*Paper_Space`,
//! `*Paper_Space0`...) y el resto son las definiciones que usan los INSERT y
//! las cotas. Las coordenadas van tal cual las guarda el fichero: las de
//! LWPOLYLINE, CIRCLE, ARC, TEXT, SOLID... en el sistema de la entidad (OCS,
//! con su `normal`); LINE, ELLIPSE, SPLINE, 3DFACE y los puntos de las cotas
//! en coordenadas del mundo (WCS). [`crate::geom::Ocs`] hace el paso.

use crate::color::Color;
use crate::geom::Caja;

/// Un punto o vector 3D.
pub type P3 = [f64; 3];
/// Un punto o vector 2D.
pub type P2 = [f64; 2];

/// La normal por defecto (eje Z).
pub const Z: P3 = [0.0, 0.0, 1.0];

#[cfg(feature = "serde")]
use serde::Serialize;

/// De que fichero salio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Formato {
    #[default]
    Dwg,
    DxfAscii,
    DxfBinario,
}

/// La version (la de AutoCAD que fijo el formato).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Version {
    /// DXF anterior a R13 (AC1009 y antes).
    R12,
    /// AC1012.
    R13,
    /// AC1014.
    R14,
    /// AC1015.
    R2000,
    /// AC1018.
    R2004,
    /// AC1021.
    R2007,
    /// AC1024.
    R2010,
    /// AC1027.
    R2013,
    /// AC1032.
    #[default]
    R2018,
}

impl Version {
    /// De la cadena de version (`AC1032`...). `None` si no se conoce.
    pub fn de_codigo(c: &str) -> Option<Version> {
        Some(match c {
            "AC1006" | "AC1009" | "AC1004" | "AC1003" | "AC1002" => Version::R12,
            "AC1012" => Version::R13,
            "AC1014" => Version::R14,
            "AC1015" => Version::R2000,
            "AC1018" => Version::R2004,
            "AC1021" => Version::R2007,
            "AC1024" => Version::R2010,
            "AC1027" => Version::R2013,
            "AC1032" => Version::R2018,
            _ => return None,
        })
    }

    /// El codigo `ACxxxx`.
    pub fn codigo(self) -> &'static str {
        match self {
            Version::R12 => "AC1009",
            Version::R13 => "AC1012",
            Version::R14 => "AC1014",
            Version::R2000 => "AC1015",
            Version::R2004 => "AC1018",
            Version::R2007 => "AC1021",
            Version::R2010 => "AC1024",
            Version::R2013 => "AC1027",
            Version::R2018 => "AC1032",
        }
    }

    /// El nombre comercial («2018+»...).
    pub fn nombre(self) -> &'static str {
        match self {
            Version::R12 => "R12",
            Version::R13 => "R13",
            Version::R14 => "R14",
            Version::R2000 => "2000",
            Version::R2004 => "2004",
            Version::R2007 => "2007",
            Version::R2010 => "2010",
            Version::R2013 => "2013",
            Version::R2018 => "2018+",
        }
    }
}

/// Las variables de cabecera que interesan para ver el plano.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Cabecera {
    /// `$INSUNITS`: 0 sin unidad, 1 pulgadas, 2 pies, 4 mm, 5 cm, 6 m...
    pub insunits: i16,
    /// `$LUNITS`: formato de las unidades lineales (2 decimal...).
    pub lunits: i16,
    /// `$MEASUREMENT`: 0 imperial, 1 metrico (si viene).
    pub medicion: Option<i16>,
    /// `$EXTMIN`/`$EXTMAX` del espacio modelo (`None` si no vienen o son
    /// los de un plano vacio, ±1e20).
    pub ext_min: Option<P3>,
    pub ext_max: Option<P3>,
    /// `$PEXTMIN`/`$PEXTMAX` del espacio papel.
    pub pext_min: Option<P3>,
    pub pext_max: Option<P3>,
    /// `$LIMMIN`/`$LIMMAX`.
    pub lim_min: P2,
    pub lim_max: P2,
    /// `$INSBASE`.
    pub base: P3,
    /// `$LTSCALE`.
    pub ltscale: f64,
    /// `$TEXTSIZE`.
    pub textsize: f64,
    /// `$DIMSCALE`.
    pub dimscale: f64,
    /// `$DIMASZ`: el tamano de las flechas de las cotas y de los LEADER
    /// (los de R2000+ no lo guardan en la entidad: sale del estilo de cota).
    pub dimasz: f64,
    /// `$ANGBASE` (radianes) y `$ANGDIR` (1 = horario).
    pub angbase: f64,
    pub angdir: i16,
    /// `$PDMODE`/`$PDSIZE`: como se dibujan los POINT.
    pub pdmode: i16,
    pub pdsize: f64,
    /// `$DWGCODEPAGE` (`ANSI_1252`...), la de los textos de antes de 2007.
    pub codepage: String,
    /// `$CLAYER`.
    pub capa_actual: String,
    /// `$TILEMODE`: 1 si se trabajaba en el modelo.
    pub tilemode: i16,
}

impl Default for Cabecera {
    fn default() -> Self {
        Cabecera {
            insunits: 0,
            lunits: 2,
            medicion: None,
            ext_min: None,
            ext_max: None,
            pext_min: None,
            pext_max: None,
            lim_min: [0.0, 0.0],
            lim_max: [12.0, 9.0],
            base: [0.0; 3],
            ltscale: 1.0,
            textsize: 2.5,
            dimscale: 1.0,
            dimasz: 0.18,
            angbase: 0.0,
            angdir: 0,
            pdmode: 0,
            pdsize: 0.0,
            codepage: String::new(),
            capa_actual: "0".into(),
            tilemode: 1,
        }
    }
}

/// El grosor de linea en centesimas de milimetro (`$LWDEFAULT`...).
/// Los negativos son especiales: [`GROSOR_POR_CAPA`], [`GROSOR_POR_BLOQUE`],
/// [`GROSOR_NORMAL`].
pub type Grosor = i16;
pub const GROSOR_POR_CAPA: Grosor = -1;
pub const GROSOR_POR_BLOQUE: Grosor = -2;
pub const GROSOR_NORMAL: Grosor = -3;

/// Una capa.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Capa {
    pub nombre: String,
    /// Siempre un color real (indice o RGB), nunca «por capa».
    pub color: Color,
    pub tipo_linea: String,
    pub encendida: bool,
    pub congelada: bool,
    pub bloqueada: bool,
    pub imprimible: bool,
    pub grosor: Grosor,
    pub handle: u64,
}

impl Capa {
    /// La capa «0» como la crea AutoCAD.
    pub fn cero() -> Capa {
        Capa {
            nombre: "0".into(),
            color: Color::Indice(7),
            tipo_linea: "Continuous".into(),
            encendida: true,
            congelada: false,
            bloqueada: false,
            imprimible: true,
            grosor: GROSOR_NORMAL,
            handle: 0,
        }
    }

    /// Si lo de esta capa se ve.
    pub fn visible(&self) -> bool {
        self.encendida && !self.congelada
    }
}

/// Un tipo de linea.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct TipoLinea {
    pub nombre: String,
    pub descripcion: String,
    /// Largo del patron (suma de los valores absolutos de los trazos).
    pub largo: f64,
    /// Trazos: positivo raya, negativo hueco, 0 punto.
    pub trazos: Vec<f64>,
    pub handle: u64,
}

/// Un estilo de texto.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct EstiloTexto {
    pub nombre: String,
    /// El fichero de la fuente: `txt.shx`, `romans.shx`, `arial.ttf`...
    pub fuente: String,
    /// La fuente grande (asiatica) SHX, si tiene.
    pub fuente_grande: String,
    /// El nombre de la familia TrueType (de los datos extendidos «ACAD»),
    /// p. ej. «Arial», cuando el estilo usa una fuente de Windows.
    pub familia_ttf: Option<String>,
    /// Si la fuente es TrueType/OpenType (y no SHX).
    pub es_ttf: bool,
    /// Alto fijo (0 = variable).
    pub alto: f64,
    pub factor_ancho: f64,
    /// Inclinacion en radianes.
    pub oblicuo: f64,
    /// Bandera 4 de la tabla: es un fichero de formas, no de letras.
    pub es_forma: bool,
    pub handle: u64,
}

/// Un bloque (o un espacio: modelo o papel).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bloque {
    pub nombre: String,
    pub base: P3,
    /// Anonimo (`*U12`, `*D3`...).
    pub anonimo: bool,
    /// Referencia externa (xref): su contenido no esta en este fichero.
    pub es_xref: bool,
    pub ruta_xref: String,
    /// Las entidades en el orden del fichero.
    pub entidades: Vec<Entidad>,
    /// La caja de cada entidad de [`Bloque::entidades`] (en el sistema del
    /// bloque; la de un INSERT, la de su bloque transformada), si se leyo
    /// con `Opciones::cajas`; si no, vacio. Ver [`Bloque::caja`].
    pub cajas: Vec<Option<Caja>>,
    pub handle: u64,
}

impl Bloque {
    /// La caja de la entidad `i` (ver [`Bloque::cajas`]).
    pub fn caja(&self, i: usize) -> Option<Caja> {
        self.cajas.get(i).copied().flatten()
    }

    /// Si es el espacio modelo.
    pub fn es_modelo(&self) -> bool {
        self.nombre.eq_ignore_ascii_case("*Model_Space")
    }
    /// Si es un espacio papel (`*Paper_Space`, `*Paper_Space0`...).
    pub fn es_papel(&self) -> bool {
        self.nombre
            .get(..12)
            .is_some_and(|p| p.eq_ignore_ascii_case("*Paper_Space"))
    }
}

/// Una presentacion (pestana de AutoCAD).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Presentacion {
    pub nombre: String,
    pub orden: i32,
    /// Nombre del bloque con su contenido (`*Model_Space`, `*Paper_Space`...).
    pub bloque: String,
    pub lim_min: P2,
    pub lim_max: P2,
    pub ext_min: P3,
    pub ext_max: P3,
    /// El papel de su configuracion de impresion, si la trae (Android,
    /// 18-nov-2026: para dibujar la lamina; ver PROCEDENCIA.md).
    pub papel: Option<Papel>,
}

/// El papel de una presentacion (lo de AcDbPlotSettings: DXF 40-47, 72, 73).
/// Las medidas, en milimetros, como vienen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Papel {
    pub ancho: f64,
    pub alto: f64,
    /// Margenes sin imprimir: izquierda, abajo, derecha, arriba.
    pub margenes: [f64; 4],
    /// Donde cae el origen de la presentacion respecto a la zona imprimible.
    pub origen: P2,
    /// 0 pulgadas, 1 mm, 2 pixeles (DXF 72).
    pub unidades: i16,
    /// 0, 1, 2, 3: 0, 90, 180 y 270 grados (DXF 73).
    pub giro: i16,
}

/// Como se pide el tipo de linea de una entidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RefTipoLinea {
    #[default]
    PorCapa,
    PorBloque,
    /// Por nombre (puede ser «Continuous»): su indice en
    /// [`Dibujo::nombres_tipo_linea`] (ver [`Dibujo::nombre_tipo_linea`]).
    /// Un indice y no una cadena por entidad.
    Nombre(u32),
}

/// Una entidad: lo comun a todas y su forma. Pequena (136 bytes): un plano
/// de un millon de entidades cabe en un movil; las formas grandes y raras
/// van en una caja y la caja de cada entidad, aparte ([`Bloque::cajas`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Entidad {
    pub handle: u64,
    /// Indice en [`Dibujo::capas`].
    pub capa: u32,
    pub color: Color,
    pub tipo_linea: RefTipoLinea,
    pub escala_tipo_linea: f64,
    pub grosor: Grosor,
    pub invisible: bool,
    /// Transparencia 0 (opaco) a 255, si se fija en la entidad.
    pub transparencia: Option<u8>,
    pub forma: Forma,
    /// Lo que hace falta para verla en 3D y no cabe en `forma`: el espesor
    /// (39) de las entidades planas, los datos ACIS de 3DSOLID, REGION,
    /// BODY y las superficies, y la malla de un MESH (ver [`Geom3d`]).
    /// Esas entidades siguen como [`Forma::Desconocida`] en 2D.
    pub tres_d: Option<Box<Geom3d>>,
}

impl Entidad {
    /// Una entidad nueva en la capa 0, por capa.
    pub fn nueva(forma: Forma) -> Entidad {
        Entidad {
            handle: 0,
            capa: 0,
            color: Color::PorCapa,
            tipo_linea: RefTipoLinea::PorCapa,
            escala_tipo_linea: 1.0,
            grosor: GROSOR_POR_CAPA,
            invisible: false,
            transparencia: None,
            forma,
            tres_d: None,
        }
    }

    /// El espesor (39) y la direccion de extrusion: la del 210 de la
    /// entidad o, si no se guardo, la normal de su forma.
    pub fn espesor(&self) -> (f64, P3) {
        let normal = match &self.forma {
            Forma::Circulo { normal, .. }
            | Forma::Arco { normal, .. }
            | Forma::Polilinea { normal, .. } => *normal,
            Forma::Solido(s) => s.normal,
            Forma::Elipse(x) => x.normal,
            Forma::Texto(t) => t.normal,
            _ => Z,
        };
        match self.tres_d.as_deref() {
            Some(Geom3d::Espesor { espesor, extrusion }) => (*espesor, *extrusion),
            _ => (0.0, normal),
        }
    }

    /// El nombre DXF del tipo (`LINE`, `LWPOLYLINE`...).
    pub fn tipo(&self) -> &str {
        self.forma.tipo()
    }
}

/// Los datos 3D de una entidad (ver [`Entidad::tres_d`]).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Geom3d {
    /// Espesor (39) y extrusion (210) de LINE, POINT, CIRCLE, ARC,
    /// LWPOLYLINE, POLYLINE 2D, SOLID y TRACE: se extruyen en 3D.
    Espesor { espesor: f64, extrusion: P3 },
    /// El modelo ACIS de un 3DSOLID, REGION, BODY o superficie
    /// (`crate::acis` lo interpreta y `crate::tres_d` lo tesela).
    Acis(DatosAcis),
    /// Una malla de subdivision (MESH).
    Subd(MallaSubd),
}

/// Los datos ACIS tal cual: texto SAT ya descifrado o binario SAB.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct DatosAcis {
    /// SAB (binario, 2013+) en vez de SAT (texto).
    pub binario: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub bytes: Vec<u8>,
}

/// Una malla de subdivision (MESH): la caja de control y sus pliegues.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct MallaSubd {
    /// Nivel de suavizado pedido en el plano (91): 0 = la caja tal cual.
    pub nivel: u32,
    pub vertices: Vec<P3>,
    /// Cada cara, sus vertices (indices desde 0).
    pub caras: Vec<Vec<u32>>,
    /// Aristas (pares de vertices) y su pliegue (-1 = siempre afilada).
    pub aristas: Vec<[u32; 2]>,
    pub pliegues: Vec<f64>,
}

/// Un vertice de polilinea (x, y en OCS para las 2D; x, y, z en WCS para las 3D).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Vertice {
    pub p: P3,
    /// Tangente del cuarto del angulo del arco hasta el siguiente vertice
    /// (0 = recta; positivo, en sentido antihorario).
    pub bulto: f64,
    pub ancho_ini: f64,
    pub ancho_fin: f64,
}

/// **Los vertices de una polilinea, apretados**: los x, y; y solo si hace
/// falta (alguno no es cero), aparte, los z, los bultos y los anchos. Una
/// LWPOLYLINE sin arcos ni anchos son 16 bytes por vertice (48 con
/// [`Vertice`]). Se recorren como [`Vertice`] ([`Vertices::iter`]).
#[derive(Debug, Clone, Default)]
pub struct Vertices {
    xy: Vec<P2>,
    extra: Option<Box<VerticesExtra>>,
}

/// Lo que no siempre tiene una polilinea (cada vector, vacio o tan largo
/// como `xy`).
#[derive(Debug, Clone, Default, PartialEq)]
struct VerticesExtra {
    z: Vec<f64>,
    bultos: Vec<f64>,
    anchos: Vec<[f64; 2]>,
}

/// Si un valor no es el cero de siempre (un -0,0 se guarda: se lee igual).
fn no_cero(x: f64) -> bool {
    x.to_bits() != 0
}

impl Vertices {
    pub fn new() -> Vertices {
        Vertices::default()
    }

    pub fn with_capacity(n: usize) -> Vertices {
        Vertices {
            xy: Vec::with_capacity(n),
            extra: None,
        }
    }

    pub fn len(&self) -> usize {
        self.xy.len()
    }

    pub fn is_empty(&self) -> bool {
        self.xy.is_empty()
    }

    /// El vertice `i`.
    pub fn get(&self, i: usize) -> Option<Vertice> {
        let p = self.xy.get(i)?;
        let (z, bulto, ancho) = match &self.extra {
            Some(x) => (
                x.z.get(i).copied().unwrap_or(0.0),
                x.bultos.get(i).copied().unwrap_or(0.0),
                x.anchos.get(i).copied().unwrap_or([0.0; 2]),
            ),
            None => (0.0, 0.0, [0.0; 2]),
        };
        Some(Vertice {
            p: [p[0], p[1], z],
            bulto,
            ancho_ini: ancho[0],
            ancho_fin: ancho[1],
        })
    }

    pub fn first(&self) -> Option<Vertice> {
        self.get(0)
    }

    pub fn last(&self) -> Option<Vertice> {
        self.get(self.len().wrapping_sub(1))
    }

    /// Los x, y de cada vertice.
    pub fn xy(&self) -> &[P2] {
        &self.xy
    }

    /// El bulto del vertice `i` (0 = recta).
    pub fn bulto(&self, i: usize) -> f64 {
        self.extra
            .as_ref()
            .and_then(|x| x.bultos.get(i).copied())
            .unwrap_or(0.0)
    }

    /// Si algun tramo es un arco.
    pub fn tiene_bultos(&self) -> bool {
        self.extra
            .as_ref()
            .is_some_and(|x| x.bultos.iter().any(|b| *b != 0.0))
    }

    /// Si algun vertice tiene ancho propio.
    pub fn tiene_anchos(&self) -> bool {
        self.extra
            .as_ref()
            .is_some_and(|x| x.anchos.iter().any(|a| *a != [0.0; 2]))
    }

    /// Los vertices uno a uno.
    pub fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = Vertice> + DoubleEndedIterator + Clone + '_ {
        (0..self.len()).map(move |i| self.get(i).unwrap_or_default())
    }

    /// Todos como [`Vertice`].
    pub fn to_vec(&self) -> Vec<Vertice> {
        self.iter().collect()
    }

    pub fn push(&mut self, v: Vertice) {
        let n = self.xy.len();
        self.xy.push([v.p[0], v.p[1]]);
        let hace_falta =
            no_cero(v.p[2]) || no_cero(v.bulto) || no_cero(v.ancho_ini) || no_cero(v.ancho_fin);
        if !hace_falta && self.extra.is_none() {
            return;
        }
        let x = self.extra.get_or_insert_with(Default::default);
        let poner = |vec_len: usize, valor_no_cero: bool| vec_len > 0 || valor_no_cero;
        if poner(x.z.len(), no_cero(v.p[2])) {
            x.z.resize(n, 0.0);
            x.z.push(v.p[2]);
        }
        if poner(x.bultos.len(), no_cero(v.bulto)) {
            x.bultos.resize(n, 0.0);
            x.bultos.push(v.bulto);
        }
        if poner(x.anchos.len(), no_cero(v.ancho_ini) || no_cero(v.ancho_fin)) {
            x.anchos.resize(n, [0.0; 2]);
            x.anchos.push([v.ancho_ini, v.ancho_fin]);
        }
    }

    /// Cambia el vertice `i` (nada si no existe).
    pub fn set(&mut self, i: usize, v: Vertice) {
        if i >= self.len() {
            return;
        }
        let mut todos = self.to_vec();
        if let Some(x) = todos.get_mut(i) {
            *x = v;
        }
        *self = todos.into_iter().collect();
    }
}

impl PartialEq for Vertices {
    fn eq(&self, otro: &Vertices) -> bool {
        self.iter().eq(otro.iter())
    }
}

impl FromIterator<Vertice> for Vertices {
    fn from_iter<I: IntoIterator<Item = Vertice>>(it: I) -> Vertices {
        let it = it.into_iter();
        let mut v = Vertices::with_capacity(it.size_hint().0);
        for x in it {
            v.push(x);
        }
        v
    }
}

impl From<Vec<Vertice>> for Vertices {
    fn from(v: Vec<Vertice>) -> Vertices {
        Vertices::from(v.as_slice())
    }
}

impl From<&[Vertice]> for Vertices {
    /// De una vez, con cada vector de su tamano justo.
    fn from(v: &[Vertice]) -> Vertices {
        let xy = v.iter().map(|x| [x.p[0], x.p[1]]).collect();
        let con_z = v.iter().any(|x| no_cero(x.p[2]));
        let con_b = v.iter().any(|x| no_cero(x.bulto));
        let con_a = v
            .iter()
            .any(|x| no_cero(x.ancho_ini) || no_cero(x.ancho_fin));
        let extra = (con_z || con_b || con_a).then(|| {
            Box::new(VerticesExtra {
                z: if con_z {
                    v.iter().map(|x| x.p[2]).collect()
                } else {
                    Vec::new()
                },
                bultos: if con_b {
                    v.iter().map(|x| x.bulto).collect()
                } else {
                    Vec::new()
                },
                anchos: if con_a {
                    v.iter().map(|x| [x.ancho_ini, x.ancho_fin]).collect()
                } else {
                    Vec::new()
                },
            })
        });
        Vertices { xy, extra }
    }
}

/// Que clase de polilinea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum TipoPolilinea {
    /// LWPOLYLINE.
    #[default]
    Ligera,
    /// POLYLINE 2D (con elevacion y normal, como la ligera).
    D2,
    /// POLYLINE 3D (vertices en WCS).
    D3,
}

/// Un TEXT (o la parte de texto de un ATTRIB/ATTDEF).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Texto {
    /// El texto con los codigos de control de AutoCAD (`%%d`, `%%c`...).
    pub texto: String,
    /// Punto de insercion (OCS).
    pub pos: P3,
    /// Punto de alineacion (OCS), si la justificacion no es la izquierda.
    pub alineado: Option<P3>,
    pub alto: f64,
    /// Giro en radianes.
    pub giro: f64,
    pub factor_ancho: f64,
    /// Inclinacion en radianes.
    pub oblicuo: f64,
    pub estilo: String,
    /// 72: 0 izquierda, 1 centro, 2 derecha, 3 alineado, 4 medio, 5 ajustado.
    pub alin_h: u8,
    /// 73: 0 base, 1 abajo, 2 medio, 3 arriba.
    pub alin_v: u8,
    /// 71: 2 al reves, 4 cabeza abajo.
    pub volteo: u8,
    pub normal: P3,
}

/// Un MTEXT.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct TextoM {
    /// El texto con sus codigos de formato (`\P`, `{\fArial|b1;...}`...).
    pub texto: String,
    /// Punto de insercion (WCS).
    pub pos: P3,
    pub alto: f64,
    /// Ancho del rectangulo (0 = sin ajuste).
    pub ancho: f64,
    /// 71: 1 arriba-izq ... 9 abajo-der.
    pub adjunto: u8,
    /// La direccion del eje x del texto (WCS), si viene.
    pub direccion: Option<P3>,
    /// Giro en radianes (cuando no viene la direccion).
    pub giro: f64,
    pub interlineado: f64,
    pub estilo: String,
    pub normal: P3,
}

/// Un atributo de un INSERT (ATTRIB) o su definicion en el bloque (ATTDEF).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Atributo {
    pub etiqueta: String,
    /// Solo ATTDEF: lo que se le pregunta al usuario.
    pub pregunta: String,
    pub texto: Texto,
    pub invisible: bool,
    pub constante: bool,
    /// Si es de varias lineas, su MTEXT.
    pub mtext: Option<TextoM>,
}

/// Un trozo del contorno de un sombreado (coordenadas en el OCS del HATCH).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Borde {
    Linea {
        a: P2,
        b: P2,
    },
    Arco {
        centro: P2,
        radio: f64,
        inicio: f64,
        fin: f64,
        antihorario: bool,
    },
    Elipse {
        centro: P2,
        /// Fin del eje mayor relativo al centro.
        eje: P2,
        razon: f64,
        inicio: f64,
        fin: f64,
        antihorario: bool,
    },
    Spline {
        grado: u32,
        nudos: Vec<f64>,
        control: Vec<P2>,
        pesos: Vec<f64>,
    },
    /// Contorno polilinea: (x, y, bulto).
    Polilinea {
        vertices: Vec<[f64; 3]>,
        cerrada: bool,
    },
}

/// Un contorno (camino) de un sombreado.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Contorno {
    /// 92: 1 externo, 2 polilinea, 16 el mas exterior...
    pub flags: u32,
    pub bordes: Vec<Borde>,
}

/// Una linea de la definicion del patron de un sombreado.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct LineaPatron {
    pub angulo: f64,
    pub base: P2,
    pub desplazamiento: P2,
    pub trazos: Vec<f64>,
}

/// Un sombreado.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Sombreado {
    /// `SOLID`, `ANSI31`...
    pub patron: String,
    pub solido: bool,
    pub contornos: Vec<Contorno>,
    pub angulo: f64,
    pub escala: f64,
    /// Las lineas del patron (vacio si es solido).
    pub lineas: Vec<LineaPatron>,
    /// Nombre del degradado (`LINEAR`...), si es de degradado.
    pub degradado: Option<String>,
    pub elevacion: f64,
    pub normal: P3,
}

/// Una cota: lo que se ve es su bloque anonimo (`*D12`).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Cota {
    /// El bloque con su dibujo.
    pub bloque: String,
    /// 70 & 7: 0 lineal, 1 alineada, 2 angular, 3 diametro, 4 radio,
    /// 5 angular 3 puntos, 6 ordenada; 7 longitud de arco (ARC_DIMENSION),
    /// 8 radio grande (LARGE_RADIAL_DIMENSION).
    pub tipo: u8,
    pub estilo: String,
    /// El texto escrito por el usuario («<>» = la medida).
    pub texto: String,
    pub medida: Option<f64>,
    /// 10 (WCS).
    pub def: P3,
    /// 11: el medio del texto (OCS).
    pub medio_texto: P3,
    /// 13, 14, 15 (WCS).
    pub p13: P3,
    pub p14: P3,
    pub p15: P3,
    /// Giro de la cota lineal (50).
    pub giro: f64,
    pub normal: P3,
}

/// Una MLEADER (lo basico: sus lineas y su texto o bloque).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct LiderM {
    pub lineas: Vec<Vec<P3>>,
    pub texto: Option<String>,
    pub pos_texto: P3,
    pub alto_texto: f64,
    pub bloque: Option<String>,
    pub pos_bloque: P3,
    pub flecha: f64,
}

/// Una ventana del espacio papel.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Ventana {
    /// Centro en el papel.
    pub centro: P3,
    pub ancho: f64,
    pub alto: f64,
    /// Lo que mira del modelo (centro en el sistema de la vista y alto).
    pub centro_vista: P2,
    pub objetivo: P3,
    pub direccion: P3,
    pub alto_vista: f64,
    pub giro: f64,
    pub id: i32,
    /// 90: 0x20000 apagada... (como DXF).
    pub estado: u32,
    /// El handle de la entidad que la recorta (DXF 340; 0 si no hay).
    /// Android, 18-nov-2026 (ver PROCEDENCIA.md).
    pub recorte: u64,
    /// Los handles de las capas inutilizadas en esta ventana (DXF 341).
    pub capas_congeladas: Vec<u64>,
}

/// Una ELLIPSE (WCS).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Elipse {
    pub centro: P3,
    /// Fin del eje mayor relativo al centro (WCS).
    pub eje: P3,
    pub razon: f64,
    pub inicio: f64,
    pub fin: f64,
    pub normal: P3,
}

/// Una SPLINE (WCS).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Spline {
    pub grado: u32,
    pub nudos: Vec<f64>,
    pub control: Vec<P3>,
    pub pesos: Vec<f64>,
    pub ajuste: Vec<P3>,
    pub cerrada: bool,
    pub normal: P3,
}

/// Un INSERT (o MINSERT, con sus filas y columnas).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Insercion {
    pub bloque: String,
    pub pos: P3,
    pub escala: P3,
    pub giro: f64,
    pub normal: P3,
    pub columnas: u16,
    pub filas: u16,
    pub esp_columnas: f64,
    pub esp_filas: f64,
    /// Los ATTRIB (cada uno con su capa y color).
    pub atributos: Vec<Entidad>,
}

/// SOLID y TRACE: cuatro esquinas en orden 1-2-4-3 (OCS).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Solido {
    pub esquinas: [P3; 4],
    pub normal: P3,
}

/// Una 3DFACE (WCS).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Cara3d {
    pub esquinas: [P3; 4],
    pub invisibles: u8,
}

/// Una IMAGE.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Imagen {
    pub ruta: String,
    pub pos: P3,
    pub u: P3,
    pub v: P3,
    /// Tamano en pixeles.
    pub tamano: P2,
}

/// La geometria de una entidad. Las formas grandes (o raras) van en una
/// caja: la enumeracion mide lo de un arco (80 bytes). En JSON salen igual
/// que antes de ir en caja.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Forma {
    Linea {
        a: P3,
        b: P3,
    },
    Punto {
        p: P3,
        angulo: f64,
    },
    Circulo {
        centro: P3,
        radio: f64,
        normal: P3,
    },
    Arco {
        centro: P3,
        radio: f64,
        /// Radianes, antihorario en el OCS.
        inicio: f64,
        fin: f64,
        normal: P3,
    },
    Elipse(Box<Elipse>),
    Polilinea {
        tipo: TipoPolilinea,
        vertices: Vertices,
        cerrada: bool,
        elevacion: f64,
        ancho_constante: f64,
        normal: P3,
    },
    /// POLYLINE de caras (polyface) o de malla M x N (con sus caras ya hechas).
    Malla {
        vertices: Vec<P3>,
        /// Indices desde 1; negativo = arista invisible; 0 = no hay.
        caras: Vec<[i32; 4]>,
    },
    Spline(Box<Spline>),
    Texto(Box<Texto>),
    TextoM(Box<TextoM>),
    Insercion(Box<Insercion>),
    /// ATTRIB suelto (solo dentro de [`Insercion::atributos`]).
    Atributo(Box<Atributo>),
    /// ATTDEF (en las definiciones de bloque).
    DefAtributo(Box<Atributo>),
    Cota(Box<Cota>),
    Sombreado(Box<Sombreado>),
    /// SOLID y TRACE.
    Solido(Box<Solido>),
    /// 3DFACE (WCS).
    Cara3d(Box<Cara3d>),
    Lider {
        vertices: Vec<P3>,
        flecha: bool,
        estilo: String,
    },
    LiderM(Box<LiderM>),
    Ventana(Box<Ventana>),
    Imagen(Box<Imagen>),
    Rayo {
        origen: P3,
        dir: P3,
    },
    LineaX {
        origen: P3,
        dir: P3,
    },
    /// Algo que no se interpreta (REGION, 3DSOLID, objetos de Civil 3D...),
    /// con su dibujo de reserva (proxy) si lo trae.
    Desconocida {
        tipo: String,
        #[cfg_attr(feature = "serde", serde(skip))]
        grafico: Option<Vec<u8>>,
    },
}

impl Forma {
    /// El nombre DXF del tipo.
    pub fn tipo(&self) -> &str {
        match self {
            Forma::Linea { .. } => "LINE",
            Forma::Punto { .. } => "POINT",
            Forma::Circulo { .. } => "CIRCLE",
            Forma::Arco { .. } => "ARC",
            Forma::Elipse(_) => "ELLIPSE",
            Forma::Polilinea {
                tipo: TipoPolilinea::Ligera,
                ..
            } => "LWPOLYLINE",
            Forma::Polilinea { .. } | Forma::Malla { .. } => "POLYLINE",
            Forma::Spline(_) => "SPLINE",
            Forma::Texto(_) => "TEXT",
            Forma::TextoM(_) => "MTEXT",
            Forma::Insercion(_) => "INSERT",
            Forma::Atributo(_) => "ATTRIB",
            Forma::DefAtributo(_) => "ATTDEF",
            Forma::Cota(_) => "DIMENSION",
            Forma::Sombreado(_) => "HATCH",
            Forma::Solido(_) => "SOLID",
            Forma::Cara3d(_) => "3DFACE",
            Forma::Lider { .. } => "LEADER",
            Forma::LiderM(_) => "MULTILEADER",
            Forma::Ventana(_) => "VIEWPORT",
            Forma::Imagen(_) => "IMAGE",
            Forma::Rayo { .. } => "RAY",
            Forma::LineaX { .. } => "XLINE",
            Forma::Desconocida { tipo, .. } => tipo,
        }
    }
}

/// El plano entero.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dibujo {
    pub formato: Formato,
    pub version: Version,
    pub cabecera: Cabecera,
    /// La capa 0 siempre esta (indice 0 si el fichero no la trae antes).
    pub capas: Vec<Capa>,
    pub tipos_linea: Vec<TipoLinea>,
    pub estilos_texto: Vec<EstiloTexto>,
    /// Todos los bloques; el espacio modelo siempre existe.
    pub bloques: Vec<Bloque>,
    pub presentaciones: Vec<Presentacion>,
    /// Lo que no se pudo leer del todo (el plano se abre igual).
    pub avisos: Vec<String>,
    /// Los nombres de tipo de linea que piden las entidades
    /// ([`RefTipoLinea::Nombre`] es su indice aqui), cada uno una vez.
    pub nombres_tipo_linea: Vec<String>,
    /// El sistema de coordenadas del dibujo (GEODATA), si lo dice.
    pub geo: Option<GeoDatos>,
    /// Los puntos COGO de Civil 3D (de su `AECC_POINT_NODE`), por numero.
    pub puntos_cogo: Vec<PuntoCogo>,
}

/// El sistema de coordenadas de un dibujo georreferenciado (lo de su GEODATA).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct GeoDatos {
    /// El codigo CS-MAP (`UTM84-19S`, `SIRGAS2000.UTM-19S`, `LL84`...).
    pub sistema: String,
    pub descripcion: String,
    /// El datum (`WGS84`, `SIRGAS2000`, `PSAD56`...), si lo dice.
    pub datum: String,
}

/// Un punto COGO de Civil 3D: su numero y donde esta (unidades del dibujo).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct PuntoCogo {
    pub numero: i64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Dibujo {
    /// El nombre del tipo de linea que pide `r` (`None` si es por capa o
    /// por bloque, o si el indice no vale).
    pub fn nombre_tipo_linea(&self, r: RefTipoLinea) -> Option<&str> {
        match r {
            RefTipoLinea::Nombre(i) => self.nombres_tipo_linea.get(i as usize).map(String::as_str),
            _ => None,
        }
    }

    /// El [`RefTipoLinea::Nombre`] de `nombre` (se apunta si no estaba).
    pub fn ref_tipo_linea(&mut self, nombre: &str) -> RefTipoLinea {
        let i = match self.nombres_tipo_linea.iter().position(|n| n == nombre) {
            Some(i) => i,
            None => {
                self.nombres_tipo_linea.push(nombre.to_string());
                self.nombres_tipo_linea.len() - 1
            }
        };
        RefTipoLinea::Nombre(i as u32)
    }

    /// El indice del espacio modelo en [`Dibujo::bloques`].
    pub fn indice_modelo(&self) -> Option<usize> {
        self.bloques.iter().position(Bloque::es_modelo)
    }

    /// El espacio modelo.
    pub fn modelo(&self) -> &[Entidad] {
        self.indice_modelo()
            .and_then(|i| self.bloques.get(i))
            .map(|b| b.entidades.as_slice())
            .unwrap_or(&[])
    }

    /// Un bloque por nombre (sin distinguir mayusculas, como AutoCAD).
    pub fn bloque(&self, nombre: &str) -> Option<&Bloque> {
        self.bloques
            .iter()
            .find(|b| b.nombre.eq_ignore_ascii_case(nombre))
    }

    /// El indice de un bloque por nombre.
    pub fn indice_bloque(&self, nombre: &str) -> Option<usize> {
        self.bloques
            .iter()
            .position(|b| b.nombre.eq_ignore_ascii_case(nombre))
    }

    /// Una capa por nombre.
    pub fn capa(&self, nombre: &str) -> Option<&Capa> {
        self.capas
            .iter()
            .find(|c| c.nombre.eq_ignore_ascii_case(nombre))
    }

    /// La capa de una entidad (la 0 si el indice no vale).
    pub fn capa_de(&self, e: &Entidad) -> &Capa {
        self.capas
            .get(e.capa as usize)
            .or_else(|| self.capas.first())
            .unwrap_or(&CAPA_CERO)
    }

    /// Un estilo de texto por nombre.
    pub fn estilo(&self, nombre: &str) -> Option<&EstiloTexto> {
        self.estilos_texto
            .iter()
            .find(|c| c.nombre.eq_ignore_ascii_case(nombre))
    }

    /// Cuantas entidades hay de cada tipo en el espacio modelo.
    pub fn cuenta_por_tipo(&self) -> Vec<(String, usize)> {
        let mut v: Vec<(String, usize)> = Vec::new();
        for e in self.modelo() {
            match v.iter_mut().find(|(t, _)| t == e.tipo()) {
                Some(x) => x.1 += 1,
                None => v.push((e.tipo().to_string(), 1)),
            }
        }
        v.sort();
        v
    }
}

/// **Los bloques por nombre** en O(1), con lo mismo que da
/// [`Dibujo::indice_bloque`] (sin distinguir mayusculas ASCII, el primero
/// si hay dos iguales). Se hace una vez por pasada (cajas, teselado, 3D) en
/// vez de recorrer todos los bloques en cada INSERT: un plano con miles de
/// bloques anonimos y cientos de miles de INSERT pasaba de segundos a
/// minutos.
#[derive(Debug, Clone, Default)]
pub struct IndiceBloques {
    /// El nombre tal cual: casi todos los INSERT lo escriben igual que el
    /// bloque (sin pasar a minusculas en cada busqueda).
    exacto: crate::hash::Mapa<String, usize>,
    /// En minusculas ASCII, para los demas.
    minus: crate::hash::Mapa<String, usize>,
}

impl IndiceBloques {
    pub fn nuevo(d: &Dibujo) -> IndiceBloques {
        let n = d.bloques.len();
        let mut minus: crate::hash::Mapa<String, usize> =
            crate::hash::Mapa::with_capacity_and_hasher(n, Default::default());
        for (i, b) in d.bloques.iter().enumerate() {
            minus.entry(b.nombre.to_ascii_lowercase()).or_insert(i);
        }
        let mut exacto: crate::hash::Mapa<String, usize> =
            crate::hash::Mapa::with_capacity_and_hasher(n, Default::default());
        for b in &d.bloques {
            if let Some(&i) = minus.get(&b.nombre.to_ascii_lowercase()) {
                exacto.entry(b.nombre.clone()).or_insert(i);
            }
        }
        IndiceBloques { exacto, minus }
    }

    /// Como [`Dibujo::indice_bloque`].
    #[inline]
    pub fn get(&self, nombre: &str) -> Option<usize> {
        if let Some(&i) = self.exacto.get(nombre) {
            return Some(i);
        }
        self.minus.get(&nombre.to_ascii_lowercase()).copied()
    }
}

static CAPA_CERO: Capa = Capa {
    nombre: String::new(),
    color: Color::Indice(7),
    tipo_linea: String::new(),
    encendida: true,
    congelada: false,
    bloqueada: false,
    imprimible: true,
    grosor: GROSOR_NORMAL,
    handle: 0,
};

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una entidad pequena: un plano de cientos de miles de entidades cabe
    /// en un movil (las formas grandes y raras van en una caja).
    #[test]
    fn el_indice_de_bloques_da_lo_mismo_que_buscar() {
        let mut d = Dibujo::default();
        for n in [
            "*Model_Space",
            "Puerta",
            "PUERTA",
            "puerta",
            "Ñandú",
            "ñandú",
            "x",
        ] {
            d.bloques.push(Bloque {
                nombre: n.into(),
                ..Default::default()
            });
        }
        let ix = IndiceBloques::nuevo(&d);
        for q in [
            "*model_space",
            "Puerta",
            "PUERTA",
            "puerta",
            "pUeRtA",
            "Ñandú",
            "ñandú",
            "ÑANDÚ",
            "X",
            "",
            "no",
        ] {
            assert_eq!(ix.get(q), d.indice_bloque(q), "{q}");
        }
    }

    #[test]
    fn la_entidad_es_pequena() {
        assert!(std::mem::size_of::<Forma>() <= 80);
        assert!(std::mem::size_of::<Vertices>() <= 32);
        // 8 bytes mas por `tres_d` (un puntero: casi siempre `None`).
        assert!(std::mem::size_of::<Entidad>() <= 136);
        // El lector de DWG junta las entidades en su sitio (dwg::mover_a).
        assert_eq!(
            std::mem::size_of::<Option<Entidad>>(),
            std::mem::size_of::<Entidad>()
        );
    }
}

/// **El JSON de siempre** (lo que lee Android): con la caja de cada entidad
/// en la entidad y el nombre de su tipo de linea, aunque en memoria vayan
/// aparte ([`Bloque::cajas`], [`Dibujo::nombres_tipo_linea`]).
#[cfg(feature = "serde")]
mod json {
    use super::*;
    use serde::ser::{SerializeSeq, SerializeStruct, Serializer};
    use std::cell::RefCell;

    thread_local! {
        /// Los nombres de tipo de linea del plano que se esta escribiendo.
        static NOMBRES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// Escribe con los nombres de tipo de linea de `d` a mano (para una
    /// entidad suelta, como `lc_entity_json`).
    pub fn con_nombres<R>(d: &Dibujo, f: impl FnOnce() -> R) -> R {
        let antes = NOMBRES.with(|n| n.replace(d.nombres_tipo_linea.clone()));
        let r = f();
        NOMBRES.with(|n| n.replace(antes));
        r
    }

    impl Serialize for RefTipoLinea {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match *self {
                RefTipoLinea::PorCapa => s.serialize_unit_variant("RefTipoLinea", 0, "PorCapa"),
                RefTipoLinea::PorBloque => s.serialize_unit_variant("RefTipoLinea", 1, "PorBloque"),
                RefTipoLinea::Nombre(i) => NOMBRES.with(|n| {
                    let n = n.borrow();
                    let nombre = n.get(i as usize).map_or("", String::as_str);
                    s.serialize_newtype_variant("RefTipoLinea", 2, "Nombre", nombre)
                }),
            }
        }
    }

    impl Serialize for Vertices {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let mut q = s.serialize_seq(Some(self.len()))?;
            for v in self.iter() {
                q.serialize_element(&v)?;
            }
            q.end()
        }
    }

    /// Una entidad con su caja.
    struct ConCaja<'a>(&'a Entidad, Option<&'a Caja>);

    impl Serialize for ConCaja<'_> {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let e = self.0;
            let mut x = s.serialize_struct("Entidad", 11)?;
            x.serialize_field("handle", &e.handle)?;
            x.serialize_field("capa", &e.capa)?;
            x.serialize_field("color", &e.color)?;
            x.serialize_field("tipo_linea", &e.tipo_linea)?;
            x.serialize_field("escala_tipo_linea", &e.escala_tipo_linea)?;
            x.serialize_field("grosor", &e.grosor)?;
            x.serialize_field("invisible", &e.invisible)?;
            x.serialize_field("transparencia", &e.transparencia)?;
            x.serialize_field("caja", &self.1)?;
            x.serialize_field("forma", &e.forma)?;
            x.serialize_field("tres_d", &e.tres_d)?;
            x.end()
        }
    }

    impl Serialize for Entidad {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            ConCaja(self, None).serialize(s)
        }
    }

    struct Entidades<'a>(&'a Bloque);

    impl Serialize for Entidades<'_> {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let b = self.0;
            let mut q = s.serialize_seq(Some(b.entidades.len()))?;
            for (i, e) in b.entidades.iter().enumerate() {
                q.serialize_element(&ConCaja(e, b.cajas.get(i).and_then(Option::as_ref)))?;
            }
            q.end()
        }
    }

    impl Serialize for Bloque {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let mut x = s.serialize_struct("Bloque", 7)?;
            x.serialize_field("nombre", &self.nombre)?;
            x.serialize_field("base", &self.base)?;
            x.serialize_field("anonimo", &self.anonimo)?;
            x.serialize_field("es_xref", &self.es_xref)?;
            x.serialize_field("ruta_xref", &self.ruta_xref)?;
            x.serialize_field("entidades", &Entidades(self))?;
            x.serialize_field("handle", &self.handle)?;
            x.end()
        }
    }

    impl Serialize for Dibujo {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            con_nombres(self, || {
                let mut x = s.serialize_struct("Dibujo", 9)?;
                x.serialize_field("formato", &self.formato)?;
                x.serialize_field("version", &self.version)?;
                x.serialize_field("cabecera", &self.cabecera)?;
                x.serialize_field("capas", &self.capas)?;
                x.serialize_field("tipos_linea", &self.tipos_linea)?;
                x.serialize_field("estilos_texto", &self.estilos_texto)?;
                x.serialize_field("bloques", &self.bloques)?;
                x.serialize_field("presentaciones", &self.presentaciones)?;
                x.serialize_field("avisos", &self.avisos)?;
                x.end()
            })
        }
    }
}

#[cfg(feature = "serde")]
pub use json::con_nombres;

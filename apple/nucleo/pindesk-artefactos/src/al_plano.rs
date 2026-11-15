//! **Preguntar al plano y mirar una zona** (12-nov-2026, puerto de
//! `ia/AlPlano.kt`, `planos/ConsultaDelPlano.kt` y `planos/ZonaDelPlano.kt`
//! de Android v0.206, commits 13a9c28c, c24c5c7d y 75c98fd9): dos
//! herramientas del asistente para los planos DWG/DXF y los modelos
//! IFC/Revit del usuario, con **lo que leen los lectores propios de
//! PinDesk**, sin mandar el archivo a ningun sitio.
//!
//! - [`PREGUNTAR`] contesta con datos (textos, extension, capas, bloques,
//!   cotas, areas; en un modelo BIM, categorias, niveles y elementos),
//!   resumidos y con tope ([`MAX`]).
//! - [`MIRAR`] pinta una zona (de un plano o de una hoja de un PDF) en una
//!   imagen y se la ensena a la vision del modelo con el resultado (768 px
//!   para describir, 1280 para leer texto). Lo pinta la app.
//!
//! **La costura con la informacion del plano** ([`InfoDelPlano`]): hoy
//! Windows sabe de un plano sus textos con su sitio, su extension y sus
//! unidades (`pindesk_cad::convertir::textos_del_fichero` y el modelo del
//! visor). Lo demas (capas, bloques, cotas, areas: el `.pxinfo` de Android)
//! llega con la lectura completa del plano; quien la tenga implementa los
//! metodos que hoy devuelven `None` y estas consultas ya los contestan, sin
//! tocar nada mas. Mientras, lo que falta se le dice al modelo con la
//! alternativa (los textos y `mirar_zona`).
//!
//! Logica pura: la tabla, la validacion y las consultas (lo prueban las
//! pruebas de abajo); los archivos y el pintado, la app
//! (`asistente/planos.rs`).

use serde_json::{Map, Value, json};

use crate::{Esquema, cadena};

pub const PREGUNTAR: &str = "preguntar_al_plano";
pub const MIRAR: &str = "mirar_zona";
pub const NOMBRES: [&str; 2] = [PREGUNTAR, MIRAR];

/// Lo que cabe en el resultado (las consultas ya vienen con tope).
pub const LETRAS: usize = 7000;
/// Cuantos se listan por omision y como mucho.
pub const MAX_POR_DEFECTO: usize = 25;
pub const MAX: usize = 150;
/// El lado mayor de la imagen de `mirar_zona`: para describir y para leer.
pub const LADO_DESCRIBIR: u32 = 768;
pub const LADO_LEER: u32 = 1280;

pub const CONSULTAS: [&str; 10] = [
    "resumen",
    "capas",
    "bloques",
    "textos",
    "cotas",
    "areas",
    "extension",
    "categorias",
    "niveles",
    "elementos",
];

/// Las de un modelo BIM: sin nombrar archivo, se busca antes un IFC/Revit
/// que el plano 2D abierto (Android 75c98fd9).
pub const DEL_MODELO: [&str; 3] = ["categorias", "niveles", "elementos"];

/// Donde: todo el plano, lo que se ve en el visor, o la zona que eligio el
/// usuario en el («Preguntar al asistente sobre esta zona»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Donde {
    #[default]
    Todo,
    LoQueSeVe,
    ZonaElegida,
}

/// Una llamada validada.
#[derive(Debug, Clone, PartialEq)]
pub enum Pedido {
    Preguntar {
        archivo: Option<String>,
        que: String,
        buscar: Option<String>,
        capa: Option<String>,
        nivel: Option<String>,
        zona: Option<[f64; 4]>,
        donde: Donde,
        max: Option<usize>,
    },
    Mirar {
        archivo: Option<String>,
        zona: Option<[f64; 4]>,
        donde: Donde,
        centrar_en: Option<String>,
        pagina: Option<usize>,
        rango: Option<String>,
        hoja: Option<String>,
        leer: bool,
        vista3d: Option<String>,
    },
}

impl Pedido {
    pub fn archivo(&self) -> Option<&str> {
        match self {
            Pedido::Preguntar { archivo, .. } | Pedido::Mirar { archivo, .. } => archivo.as_deref(),
        }
    }
}

const ARCHIVO: &str = "El plano o modelo por su nombre («planta baja.dwg»); sin el, el abierto en el visor o el ultimo del chat";

fn texto(d: &str, max: usize) -> Value {
    json!({"type": "string", "description": d, "maxLength": max})
}

fn opciones(d: &str, o: &[&str]) -> Value {
    json!({"type": "string", "description": d, "enum": o})
}

fn zona_esquema() -> Value {
    json!({"type": "array", "minItems": 4, "maxItems": 4, "items": {"type": "number"},
        "description": "[x0, y0, x1, y1]: en un plano, en sus coordenadas (las que dan preguntar_al_plano y el visor); en un PDF, fracciones de la hoja de 0 a 1 desde arriba a la izquierda"})
}

const DONDES: [&str; 3] = ["todo", "lo_que_se_ve", "zona_elegida"];

/// **Las dos herramientas**, con los nombres, textos y esquemas de Android.
pub fn herramientas() -> Vec<Esquema> {
    vec![
        Esquema {
            nombre: PREGUNTAR,
            descripcion: "Contesta con los datos de un plano DWG/DXF o un modelo IFC/Revit del usuario, leidos en el equipo sin mandar \
el archivo: resumen; capas (entidades de cada una, visibles o no); bloques (cuantos de cada uno: «¿cuantas \
puertas hay?» → bloques con buscar «*puerta*»); textos («busca C-12»: donde esta; sin buscar, los textos mas \
repetidos); cotas (sus medidas); areas (de polilineas cerradas, circulos y sombreados, con perimetro y su \
unidad; con buscar = el rotulo de un local, el area del contorno que lo rodea); extension. En un modelo BIM: \
categorias, niveles y elementos (nombre, nivel, volumen, area). Devuelve resumen, los primeros y totales.",
            parametros: json!({"type": "object", "required": ["que"], "properties": {
                "que": opciones("Que preguntar", &CONSULTAS),
                "archivo": texto(ARCHIVO, 160),
                "buscar": texto("Nombre de bloque, texto, rotulo o elemento; admite * y ? («P-*», «*puerta*»)", 120),
                "capa": texto("Solo esta capa o capas («A-MUROS», «*mob*»); en un modelo BIM, la categoria («Muro»)", 120),
                "nivel": texto("Modelo BIM: solo este nivel o planta", 120),
                "zona": zona_esquema(),
                "donde": opciones("todo, lo_que_se_ve en el visor ahora, o la zona_elegida por el usuario en el visor", &DONDES),
                "max": {"type": "integer", "description": "Cuantos listar como mucho (25 por defecto, 150 como mucho)"},
            }}),
        },
        Esquema {
            nombre: MIRAR,
            descripcion: "Mira una zona con tu vision: la pinta en una imagen nitida y te la ensena con el resultado. Sirve para un plano \
DWG/DXF (una zona en sus coordenadas, lo_que_se_ve en el visor, la zona_elegida por el usuario, o centrar_en \
un texto como «C-12»), un modelo 3D (IFC, Revit; vista iso o planta, recortado a la zona), una hoja de un PDF \
(pagina y zona en fracciones) o un rango de una hoja de calculo («A1:F20»). Con para=leer sale con mas \
resolucion, para leer textos pequenos. No inventes lo que no se lea: acercate con una zona mas pequena.",
            parametros: json!({"type": "object", "required": [], "properties": {
                "archivo": texto(ARCHIVO, 160),
                "zona": zona_esquema(),
                "donde": opciones("todo (por defecto, lo que importa del plano), lo_que_se_ve en el visor ahora o la zona_elegida por el usuario", &DONDES),
                "centrar_en": texto("Plano: un texto que buscar y mirar a su alrededor («C-12», «COCINA»)", 120),
                "pagina": {"type": "integer", "description": "PDF: la hoja, desde 1"},
                "rango": texto("Hoja de calculo: el rango («A1:F20»)", 20),
                "hoja": texto("Hoja de calculo: el nombre de la hoja, si hay varias", 80),
                "para": opciones("describir (768 px) o leer texto pequeno (1280 px)", &["describir", "leer"]),
                "vista3d": opciones("Modelo 3D: iso (por defecto) o planta", &["iso", "planta"]),
            }}),
        },
    ]
}

/// Lo que se le dice al modelo ademas de las instrucciones de siempre.
pub const INSTRUCCIONES: &str = "Con planos DWG/DXF y modelos IFC/Revit del usuario: para datos (cuantos, cuales, donde, cuanto mide) usa \
preguntar_al_plano y contesta con sus numeros y unidades; para ver como es una parte, mirar_zona. Si el usuario eligio una \
zona en el visor, usa donde=zona_elegida. Las coordenadas que da una sirven en la otra.";

// ---------------------------------------------------------------------------
// Validar

fn texto_de(a: &Map<String, Value>, k: &str) -> Option<String> {
    cadena(a, k)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn entero(a: &Map<String, Value>, k: &str) -> Option<i64> {
    match a.get(k)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Minusculas sin tildes (para comparar lo que escribe el modelo).
pub fn llano(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            otro => otro,
        })
        .collect()
}

fn zona_de(a: &Map<String, Value>) -> Result<Option<[f64; 4]>, String> {
    let Some(v) = a.get("zona") else {
        return Ok(None);
    };
    let mal = || "«zona» tiene que ser [x0, y0, x1, y1] (cuatro numeros)".to_string();
    let numeros: Vec<Option<f64>> = match v {
        Value::Null => return Ok(None),
        Value::Array(l) => l.iter().map(|e| crate::numero(Some(e))).collect(),
        // «[1, 2, 3, 4]» o «1,2,3,4» escrito como texto.
        Value::String(t) => t
            .trim_matches(|c| c == '[' || c == ']' || c == ' ')
            .split([',', ';', ' '])
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
            .collect(),
        _ => return Err(mal()),
    };
    if numeros.is_empty() {
        return Ok(None);
    }
    if numeros.len() != 4 {
        return Err(mal());
    }
    let n: Vec<f64> = numeros
        .into_iter()
        .collect::<Option<_>>()
        .ok_or("«zona»: cada valor tiene que ser un numero")?;
    Ok(Some([
        n[0].min(n[2]),
        n[1].min(n[3]),
        n[0].max(n[2]),
        n[1].max(n[3]),
    ]))
}

fn donde_de(a: &Map<String, Value>) -> Result<Donde, String> {
    match cadena(a, "donde")
        .map(|d| llano(d.trim()).replace(' ', "_"))
        .as_deref()
    {
        None | Some("") | Some("todo") | Some("todo_el_plano") => Ok(Donde::Todo),
        Some("lo_que_se_ve") | Some("vista") | Some("pantalla") | Some("ahora") => {
            Ok(Donde::LoQueSeVe)
        }
        Some("zona_elegida") | Some("elegida") | Some("seleccion") | Some("la_zona") => {
            Ok(Donde::ZonaElegida)
        }
        Some(_) => Err(format!("«donde» tiene que ser {}", DONDES.join(", "))),
    }
}

/// **Valida una llamada** de las dos. `Err`: el motivo, para que el modelo
/// se corrija.
pub fn validar(nombre: &str, a: &Map<String, Value>) -> Result<Pedido, String> {
    match nombre.trim() {
        PREGUNTAR => {
            let que = cadena(a, "que")
                .map(|q| llano(q.trim()))
                .filter(|q| !q.is_empty())
                .ok_or_else(|| format!("falta «que»: {}", CONSULTAS.join(", ")))?;
            let que = match que.as_str() {
                "area" | "superficies" | "superficie" => "areas",
                "capa" | "layers" => "capas",
                "bloque" | "blocks" | "inserts" => "bloques",
                "texto" | "buscar" => "textos",
                "cota" | "dimensiones" | "medidas" => "cotas",
                "categoria" | "tipos" => "categorias",
                "nivel" | "plantas" | "pisos" => "niveles",
                "elemento" => "elementos",
                "extensiones" | "tamano" | "limites" => "extension",
                otro => otro,
            }
            .to_string();
            if !CONSULTAS.contains(&que.as_str()) {
                return Err(format!(
                    "«que» = «{que}» no existe; usa {}",
                    CONSULTAS.join(", ")
                ));
            }
            Ok(Pedido::Preguntar {
                archivo: texto_de(a, "archivo"),
                que,
                buscar: texto_de(a, "buscar"),
                capa: texto_de(a, "capa"),
                nivel: texto_de(a, "nivel"),
                zona: zona_de(a)?,
                donde: donde_de(a)?,
                max: entero(a, "max").map(|m| m.clamp(1, MAX as i64) as usize),
            })
        }
        MIRAR => {
            let para = cadena(a, "para").map(|p| llano(p.trim()));
            if let Some(p) = &para
                && !p.is_empty()
                && p != "describir"
                && p != "leer"
            {
                return Err("«para» tiene que ser describir o leer".into());
            }
            let vista3d = texto_de(a, "vista3d").map(|v| llano(&v));
            if let Some(v) = &vista3d
                && v != "iso"
                && v != "planta"
            {
                return Err("«vista3d» tiene que ser iso o planta".into());
            }
            let pagina = entero(a, "pagina");
            if pagina.is_some_and(|p| p < 1) {
                return Err("«pagina» empieza en 1".into());
            }
            Ok(Pedido::Mirar {
                archivo: texto_de(a, "archivo"),
                zona: zona_de(a)?,
                donde: donde_de(a)?,
                centrar_en: texto_de(a, "centrar_en"),
                pagina: pagina.map(|p| p as usize),
                rango: texto_de(a, "rango"),
                hoja: texto_de(a, "hoja"),
                leer: para.as_deref() == Some("leer"),
                vista3d,
            })
        }
        otro => Err(format!("«{otro}» no es una herramienta de los planos")),
    }
}

// ---------------------------------------------------------------------------
// La costura: lo que se sabe de un plano

/// Un texto del plano con su sitio (coordenadas del dibujo).
#[derive(Debug, Clone, PartialEq)]
pub struct TextoDelPlano {
    pub texto: String,
    pub x: f64,
    pub y: f64,
    pub alto: f64,
}

/// Una capa.
#[derive(Debug, Clone, PartialEq)]
pub struct Capa {
    pub nombre: String,
    pub visible: bool,
    /// Cuantas entidades tiene (con lo de dentro de los bloques).
    pub entidades: usize,
}

/// Un bloque puesto (INSERT).
#[derive(Debug, Clone, PartialEq)]
pub struct Puesto {
    pub bloque: String,
    pub capa: String,
    pub x: f64,
    pub y: f64,
}

/// Una cota con su medida.
#[derive(Debug, Clone, PartialEq)]
pub struct Cota {
    pub capa: String,
    pub x: f64,
    pub y: f64,
    pub medida: Option<f64>,
    pub texto: String,
}

/// Un contorno cerrado con su area (polilinea cerrada, circulo, sombreado).
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub capa: String,
    pub area: f64,
    pub perimetro: f64,
    pub caja: [f64; 4],
}

impl Area {
    fn contiene(&self, x: f64, y: f64) -> bool {
        (self.caja[0]..=self.caja[2]).contains(&x) && (self.caja[1]..=self.caja[3]).contains(&y)
    }
}

/// **Lo que se sabe de un plano**, para preguntarle. Lo que hoy da Windows
/// es obligatorio; lo demas (`None`: aun no se lee) lo dara la lectura
/// completa del plano cuando llegue, sin cambiar las consultas.
pub trait InfoDelPlano {
    /// `$INSUNITS`: 4 mm, 5 cm, 6 m… 0 sin decir.
    fn unidades(&self) -> u32;
    /// `[x0, y0, x1, y1]` de lo que importa, en coordenadas del dibujo.
    fn extension(&self) -> Option<[f64; 4]>;
    fn textos(&self) -> &[TextoDelPlano];
    fn capas(&self) -> Option<Vec<Capa>> {
        None
    }
    fn bloques(&self) -> Option<Vec<Puesto>> {
        None
    }
    fn cotas(&self) -> Option<Vec<Cota>> {
        None
    }
    fn areas(&self) -> Option<Vec<Area>> {
        None
    }
    /// Lo que el visor no dibuja, por tipo («3DSOLID» 4…).
    fn sin_dibujar(&self) -> Vec<(String, u32)> {
        Vec::new()
    }
}

/// Lo de hoy: los textos con su sitio, la extension y las unidades.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanoConTextos {
    pub unidades: u32,
    pub extension: Option<[f64; 4]>,
    pub textos: Vec<TextoDelPlano>,
    pub sin_dibujar: Vec<(String, u32)>,
}

impl InfoDelPlano for PlanoConTextos {
    fn unidades(&self) -> u32 {
        self.unidades
    }
    fn extension(&self) -> Option<[f64; 4]> {
        self.extension
    }
    fn textos(&self) -> &[TextoDelPlano] {
        &self.textos
    }
    fn sin_dibujar(&self) -> Vec<(String, u32)> {
        self.sin_dibujar.clone()
    }
}

// ---------------------------------------------------------------------------
// Las medidas

/// Un numero corto: sin ceros de mas («20», «2.5», «0.0125»).
pub fn n(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let s = if v.abs() >= 1000.0 {
        format!("{v:.1}")
    } else if v.abs() >= 1.0 {
        format!("{v:.3}")
    } else {
        format!("{v:.4}")
    };
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

/// Como se escribe la unidad de `$INSUNITS` («m», «mm»…; vacio sin decir).
pub fn sufijo(u: u32) -> &'static str {
    match u {
        1 => "in",
        2 => "ft",
        3 => "mi",
        4 => "mm",
        5 => "cm",
        6 => "m",
        7 => "km",
        10 => "yd",
        14 => "dm",
        _ => "",
    }
}

/// Metros por unidad de `$INSUNITS`, si lo dice.
pub fn metros_por_unidad(u: u32) -> Option<f64> {
    Some(match u {
        1 => 0.0254,
        2 => 0.3048,
        3 => 1609.344,
        4 => 0.001,
        5 => 0.01,
        6 => 1.0,
        7 => 1000.0,
        10 => 0.9144,
        14 => 0.1,
        _ => return None,
    })
}

/// Un largo con su unidad (y en metros si no lo esta).
pub fn largo(v: f64, u: u32) -> String {
    let s = sufijo(u);
    if s.is_empty() {
        return format!("{} (unidades del plano)", n(v));
    }
    match metros_por_unidad(u) {
        Some(m) if u != 6 => format!("{} {s} = {} m", n(v), n(v * m)),
        _ => format!("{} {s}", n(v)),
    }
}

/// Un area con su unidad (y en m² si no esta en metros).
pub fn area(v: f64, u: u32) -> String {
    let s = sufijo(u);
    if s.is_empty() {
        return format!("{} u²", n(v));
    }
    match metros_por_unidad(u) {
        Some(m) if u != 6 => format!("{} {s}² = {} m²", n(v), n(v * m * m)),
        _ => format!("{} {s}²", n(v)),
    }
}

fn xy(x: f64, y: f64) -> String {
    format!("({}, {})", n(x), n(y))
}

// ---------------------------------------------------------------------------
// Las consultas

/// **Si `texto` casa con lo que se busca**: con `*` y `?` como comodines
/// («P-*», «C-1?»), entero; sin ellos, que lo contenga. Sin tildes ni
/// mayusculas.
pub fn casa(texto: &str, patron: Option<&str>) -> bool {
    let Some(p) = patron.map(str::trim).filter(|p| !p.is_empty()) else {
        return true;
    };
    let (p, t) = (llano(p), llano(texto));
    if !p.contains(['*', '?']) {
        return t.contains(&p);
    }
    fn comodin(p: &[char], t: &[char]) -> bool {
        match p.split_first() {
            None => t.is_empty(),
            Some(('*', resto)) => (0..=t.len()).any(|i| comodin(resto, &t[i..])),
            Some(('?', resto)) => !t.is_empty() && comodin(resto, &t[1..]),
            Some((c, resto)) => t.first() == Some(c) && comodin(resto, &t[1..]),
        }
    }
    let (p, t): (Vec<char>, Vec<char>) = (p.chars().collect(), t.chars().collect());
    comodin(&p, &t)
}

fn en_zona(z: Option<[f64; 4]>, x: f64, y: f64) -> bool {
    z.is_none_or(|z| (z[0]..=z[2]).contains(&x) && (z[1]..=z[3]).contains(&y))
}

fn de_zona(z: Option<[f64; 4]>) -> String {
    z.map(|z| format!(" en la zona {}–{}", xy(z[0], z[1]), xy(z[2], z[3])))
        .unwrap_or_default()
}

fn mas(total: usize, dichos: usize) -> String {
    if total > dichos {
        format!(
            "\n… y {} mas (afina con «buscar», «capa» o «zona»).",
            total - dichos
        )
    } else {
        String::new()
    }
}

/// Las opciones de una consulta.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opciones {
    pub buscar: Option<String>,
    pub capa: Option<String>,
    pub zona: Option<[f64; 4]>,
    pub max: Option<usize>,
}

impl Opciones {
    fn max(&self) -> usize {
        self.max.unwrap_or(MAX_POR_DEFECTO).clamp(1, MAX)
    }
}

fn aun_no(que: &str) -> String {
    format!(
        "Este plano aun no da sus {que} en Windows (llegaran con la lectura completa del plano). Lo que si hay: \
el resumen, la extension y los textos con su sitio (que = textos, con buscar); y mirar_zona para verlo."
    )
}

/// **La respuesta a una pregunta sobre un plano**, ya con tope.
pub fn consultar_plano(info: &dyn InfoDelPlano, que: &str, o: &Opciones) -> String {
    let r = match que {
        "resumen" => resumen(info),
        "extension" => extension(info),
        "textos" => textos(info, o),
        "capas" => match info.capas() {
            Some(c) => capas(&c, o),
            None => aun_no("capas"),
        },
        "bloques" => match info.bloques() {
            Some(b) => bloques(&b, o),
            None => aun_no("bloques"),
        },
        "cotas" => match info.cotas() {
            Some(c) => cotas(&c, info.unidades(), o),
            None => aun_no("cotas"),
        },
        "areas" => match info.areas() {
            Some(a) => areas(&a, info, o),
            None => aun_no("areas"),
        },
        otro if DEL_MODELO.contains(&otro) => {
            "Esto es un plano 2D: categorias, niveles y elementos son de un modelo BIM (IFC o Revit). Nombra el modelo en «archivo» o pregunta al plano por textos o extension.".into()
        }
        otro => format!("«{otro}» no se le puede preguntar a un plano"),
    };
    recortar(r)
}

fn recortar(r: String) -> String {
    if r.chars().count() <= LETRAS {
        return r;
    }
    let mut s: String = r.chars().take(LETRAS).collect();
    s.push_str("\n… (cortado: afina con «buscar», «capa» o «zona»)");
    s
}

fn resumen(info: &dyn InfoDelPlano) -> String {
    let u = info.unidades();
    let mut s = format!(
        "Plano DWG/DXF, unidades: {}.\n",
        if sufijo(u).is_empty() {
            "sin decir"
        } else {
            sufijo(u)
        }
    );
    if let Some(c) = info.extension() {
        s.push_str(&format!(
            "Extension: {} a {}; {} × {}.\n",
            xy(c[0], c[1]),
            xy(c[2], c[3]),
            largo(c[2] - c[0], u),
            largo(c[3] - c[1], u)
        ));
    }
    if let Some(c) = info.capas() {
        s.push_str(&format!(
            "Capas: {} ({} visibles).\n",
            c.len(),
            c.iter().filter(|c| c.visible).count()
        ));
    }
    if let Some(b) = info.bloques() {
        s.push_str(&format!("Bloques puestos: {}.\n", b.len()));
    }
    let t = info.textos();
    s.push_str(&format!("Textos: {}", t.len()));
    let distintos = repetidos(t.iter());
    if !distintos.is_empty() {
        s.push_str("; los mas repetidos: ");
        s.push_str(
            &distintos
                .iter()
                .take(8)
                .map(|(t, k)| {
                    let corto: String = t.chars().take(40).collect();
                    if *k > 1 {
                        format!("«{corto}» ×{k}")
                    } else {
                        format!("«{corto}»")
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    s.push('.');
    let sin = info.sin_dibujar();
    if !sin.is_empty() {
        s.push_str(&format!(
            "\nSin dibujar en el visor: {}.",
            sin.iter()
                .map(|(t, k)| format!("{t} {k}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    s
}

fn extension(info: &dyn InfoDelPlano) -> String {
    let Some(c) = info.extension() else {
        return "El plano no tiene nada con posicion.".into();
    };
    let u = info.unidades();
    format!(
        "Extension del plano: de {} a {}. Ancho {}, alto {}. Centro {}.",
        xy(c[0], c[1]),
        xy(c[2], c[3]),
        largo(c[2] - c[0], u),
        largo(c[3] - c[1], u),
        xy((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0)
    )
}

/// Los textos distintos, de los mas repetidos a los que menos.
fn repetidos<'a>(t: impl Iterator<Item = &'a TextoDelPlano>) -> Vec<(String, usize)> {
    let mut m: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for x in t {
        let k = x.texto.trim();
        if !k.is_empty() {
            *m.entry(k).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = m.into_iter().map(|(k, n)| (k.to_string(), n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

fn textos(info: &dyn InfoDelPlano, o: &Opciones) -> String {
    let todos: Vec<&TextoDelPlano> = info
        .textos()
        .iter()
        .filter(|t| en_zona(o.zona, t.x, t.y) && casa(&t.texto, o.buscar.as_deref()))
        .collect();
    let max = o.max();
    if todos.is_empty() {
        return format!(
            "No hay textos{}{} (el plano tiene {} textos).",
            o.buscar
                .as_deref()
                .map(|b| format!(" que digan «{b}»"))
                .unwrap_or_default(),
            de_zona(o.zona),
            info.textos().len()
        );
    }
    let mut s = String::new();
    if o.buscar.is_none() {
        let distintos = repetidos(todos.iter().copied());
        s.push_str(&format!(
            "{} textos{}, {} distintos; los mas repetidos:\n",
            todos.len(),
            de_zona(o.zona),
            distintos.len()
        ));
        for (t, k) in distintos.iter().take(max) {
            let corto: String = t.chars().take(120).collect();
            s.push_str(&format!(
                "- «{corto}»{}\n",
                if *k > 1 {
                    format!(" ×{k}")
                } else {
                    String::new()
                }
            ));
        }
        s.push_str(&mas(distintos.len(), max));
    } else {
        s.push_str(&format!(
            "{} textos que casan con «{}»{} (x, y, alto de letra):\n",
            todos.len(),
            o.buscar.as_deref().unwrap_or(""),
            de_zona(o.zona)
        ));
        for t in todos.iter().take(max) {
            let corto: String = t.texto.chars().take(120).collect();
            s.push_str(&format!(
                "- «{corto}» en {}, alto {}\n",
                xy(t.x, t.y),
                n(t.alto)
            ));
        }
        s.push_str(&mas(todos.len(), max));
        if todos.len() == 1 {
            s.push_str("\nPara verlo: mirar_zona con centrar_en ese texto.");
        }
    }
    s.trim_end().to_string()
}

fn capas(c: &[Capa], o: &Opciones) -> String {
    let filtro = o.buscar.as_deref().or(o.capa.as_deref());
    let mut l: Vec<&Capa> = c.iter().filter(|c| casa(&c.nombre, filtro)).collect();
    if l.is_empty() {
        return format!(
            "Ninguna capa casa con «{}». Hay {}.",
            filtro.unwrap_or(""),
            c.len()
        );
    }
    l.sort_by_key(|c| std::cmp::Reverse(c.entidades));
    let max = o.max();
    let mut s = format!(
        "{} capas (de {}); entidades de cada una:\n",
        l.len(),
        c.len()
    );
    for c in l.iter().take(max) {
        s.push_str(&format!(
            "- {}: {} ({})\n",
            c.nombre,
            c.entidades,
            if c.visible { "visible" } else { "apagada" }
        ));
    }
    s.push_str(&mas(l.len(), max));
    s.trim_end().to_string()
}

fn bloques(b: &[Puesto], o: &Opciones) -> String {
    let puestos: Vec<&Puesto> = b
        .iter()
        .filter(|p| {
            casa(&p.bloque, o.buscar.as_deref())
                && casa(&p.capa, o.capa.as_deref())
                && en_zona(o.zona, p.x, p.y)
        })
        .collect();
    if puestos.is_empty() {
        return format!(
            "No hay bloques puestos{}{}.",
            o.buscar
                .as_deref()
                .map(|b| format!(" que casen con «{b}»"))
                .unwrap_or_default(),
            de_zona(o.zona)
        );
    }
    let mut m: std::collections::BTreeMap<&str, usize> = Default::default();
    for p in &puestos {
        *m.entry(p.bloque.as_str()).or_default() += 1;
    }
    let mut v: Vec<(&str, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let max = o.max();
    let mut s = format!(
        "{} bloques puestos{}, de {} bloques distintos:\n",
        puestos.len(),
        de_zona(o.zona),
        v.len()
    );
    for (b, k) in v.iter().take(max) {
        s.push_str(&format!("- {b}: {k}\n"));
    }
    s.push_str(&mas(v.len(), max));
    s.trim_end().to_string()
}

fn cotas(c: &[Cota], u: u32, o: &Opciones) -> String {
    let l: Vec<&Cota> = c
        .iter()
        .filter(|c| casa(&c.capa, o.capa.as_deref()) && en_zona(o.zona, c.x, c.y))
        .collect();
    if l.is_empty() {
        return format!("No hay cotas{}.", de_zona(o.zona));
    }
    let max = o.max();
    let mut s = format!("{} cotas{}:\n", l.len(), de_zona(o.zona));
    for c in l.iter().take(max) {
        let medida = c.medida.map(|m| largo(m, u)).unwrap_or_else(|| "?".into());
        let dice = if c.texto.trim().is_empty() {
            String::new()
        } else {
            format!(" (dice «{}»)", c.texto.trim())
        };
        s.push_str(&format!("- {medida}{dice} en {}\n", xy(c.x, c.y)));
    }
    s.push_str(&mas(l.len(), max));
    s.trim_end().to_string()
}

fn areas(a: &[Area], info: &dyn InfoDelPlano, o: &Opciones) -> String {
    let u = info.unidades();
    // Con un rotulo («COCINA»): el contorno mas pequeno que lo rodea.
    if let Some(b) = o.buscar.as_deref() {
        let rotulos: Vec<&TextoDelPlano> = info
            .textos()
            .iter()
            .filter(|t| casa(&t.texto, Some(b)))
            .collect();
        if rotulos.is_empty() {
            return format!("No hay ningun texto «{b}» en el plano para buscar su area.");
        }
        let mut s = String::new();
        for t in rotulos.iter().take(o.max()) {
            match a
                .iter()
                .filter(|x| x.contiene(t.x, t.y) && casa(&x.capa, o.capa.as_deref()))
                .min_by(|x, y| x.area.total_cmp(&y.area))
            {
                Some(x) => s.push_str(&format!(
                    "- «{}» en {}: {} (perimetro {}, capa {})\n",
                    t.texto,
                    xy(t.x, t.y),
                    area(x.area, u),
                    largo(x.perimetro, u),
                    x.capa
                )),
                None => s.push_str(&format!(
                    "- «{}» en {}: ningun contorno cerrado lo rodea\n",
                    t.texto,
                    xy(t.x, t.y)
                )),
            }
        }
        return s.trim_end().to_string();
    }
    let mut l: Vec<&Area> = a
        .iter()
        .filter(|x| {
            casa(&x.capa, o.capa.as_deref())
                && o.zona.is_none_or(|z| {
                    x.caja[0] >= z[0] && x.caja[1] >= z[1] && x.caja[2] <= z[2] && x.caja[3] <= z[3]
                })
        })
        .collect();
    if l.is_empty() {
        return format!("No hay contornos cerrados con area{}.", de_zona(o.zona));
    }
    l.sort_by(|x, y| y.area.total_cmp(&x.area));
    let total: f64 = l.iter().map(|x| x.area).sum();
    let max = o.max();
    let mut s = format!(
        "{} contornos cerrados{}, que suman {} (de mayor a menor):\n",
        l.len(),
        de_zona(o.zona),
        area(total, u)
    );
    for x in l.iter().take(max) {
        s.push_str(&format!(
            "- {} (perimetro {}, capa {}) en {}–{}\n",
            area(x.area, u),
            largo(x.perimetro, u),
            x.capa,
            xy(x.caja[0], x.caja[1]),
            xy(x.caja[2], x.caja[3])
        ));
    }
    s.push_str(&mas(l.len(), max));
    s.trim_end().to_string()
}

// ---------------------------------------------------------------------------
// Un modelo BIM

/// Un elemento de un modelo IFC/Revit.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementoBim {
    /// La clase IFC (`IfcWall`).
    pub tipo: String,
    pub nombre: String,
    pub nivel: Option<String>,
    pub volumen: f64,
    /// El area en planta.
    pub area: f64,
}

/// Lo que se sabe de un modelo BIM: sus elementos y sus niveles (nombre y
/// cota en metros, de abajo arriba).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModeloBim {
    pub elementos: Vec<ElementoBim>,
    pub niveles: Vec<(String, f64)>,
}

/// «IfcWallStandardCase» → «Muro» (lo que entiende el usuario), y si no se
/// conoce, la clase sin «Ifc».
pub fn categoria(tipo: &str) -> String {
    let t = tipo.trim();
    let base = t
        .strip_prefix("Ifc")
        .or_else(|| t.strip_prefix("IFC"))
        .unwrap_or(t);
    let b = base.to_lowercase();
    let nombre = if b.starts_with("wall") {
        "Muro"
    } else if b.starts_with("slab") {
        "Losa"
    } else if b.starts_with("door") {
        "Puerta"
    } else if b.starts_with("window") {
        "Ventana"
    } else if b.starts_with("column") {
        "Columna"
    } else if b.starts_with("beam") {
        "Viga"
    } else if b.starts_with("stair") {
        "Escalera"
    } else if b.starts_with("roof") {
        "Cubierta"
    } else if b.starts_with("railing") {
        "Baranda"
    } else if b.starts_with("furnish") || b.starts_with("furniture") {
        "Mobiliario"
    } else if b.starts_with("space") {
        "Espacio"
    } else if b.starts_with("covering") {
        "Revestimiento"
    } else if b.starts_with("curtainwall") {
        "Muro cortina"
    } else if b.starts_with("plate") {
        "Placa"
    } else if b.starts_with("member") {
        "Perfil"
    } else if b.starts_with("footing") {
        "Zapata"
    } else {
        return base.to_string();
    };
    nombre.to_string()
}

/// **La respuesta a una pregunta sobre un modelo BIM**, ya con tope.
/// `capa` filtra por categoria y `nivel` por nivel.
pub fn consultar_modelo(m: &ModeloBim, que: &str, o: &Opciones, nivel: Option<&str>) -> String {
    let filtrados: Vec<&ElementoBim> = m
        .elementos
        .iter()
        .filter(|e| {
            (casa(&e.tipo, o.capa.as_deref()) || casa(&categoria(&e.tipo), o.capa.as_deref()))
                && nivel.is_none_or(|n| e.nivel.as_deref().is_some_and(|x| casa(x, Some(n))))
                && (o.buscar.is_none()
                    || casa(&e.nombre, o.buscar.as_deref())
                    || casa(&e.tipo, o.buscar.as_deref()))
        })
        .collect();
    let max = o.max();
    let r = match que {
        "niveles" => {
            if m.niveles.is_empty() {
                "El modelo no tiene niveles.".to_string()
            } else {
                let mut s = format!("{} niveles (de abajo arriba):\n", m.niveles.len());
                for (nombre, cota) in m.niveles.iter().take(max) {
                    let k = m
                        .elementos
                        .iter()
                        .filter(|e| e.nivel.as_deref() == Some(nombre.as_str()))
                        .count();
                    s.push_str(&format!("- {nombre}: cota {} m, {k} elementos\n", n(*cota)));
                }
                s.push_str(&mas(m.niveles.len(), max));
                s.trim_end().to_string()
            }
        }
        "elementos" => {
            if filtrados.is_empty() {
                "No hay elementos que casen con eso.".to_string()
            } else {
                let mut s = format!("{} elementos:\n", filtrados.len());
                for e in filtrados.iter().take(max) {
                    s.push_str(&format!(
                        "- {} ({}){}: volumen {} m³, area en planta {} m²\n",
                        if e.nombre.trim().is_empty() {
                            "(sin nombre)"
                        } else {
                            e.nombre.trim()
                        },
                        categoria(&e.tipo),
                        e.nivel
                            .as_deref()
                            .map(|n| format!(", {n}"))
                            .unwrap_or_default(),
                        n(e.volumen),
                        n(e.area)
                    ));
                }
                s.push_str(&mas(filtrados.len(), max));
                s.trim_end().to_string()
            }
        }
        // Las categorias, y lo de un plano dicho de un modelo: el resumen.
        _ => {
            let mut por: std::collections::BTreeMap<String, (usize, f64, f64)> = Default::default();
            for e in &filtrados {
                let x = por.entry(categoria(&e.tipo)).or_default();
                x.0 += 1;
                x.1 += e.volumen;
                x.2 += e.area;
            }
            let mut v: Vec<(String, (usize, f64, f64))> = por.into_iter().collect();
            v.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
            let mut s = format!(
                "Modelo BIM: {} elementos{} en {} categorias, {} niveles:\n",
                filtrados.len(),
                nivel
                    .map(|n| format!(" del nivel «{n}»"))
                    .unwrap_or_default(),
                v.len(),
                m.niveles.len()
            );
            for (c, (k, vol, ar)) in v.iter().take(max) {
                s.push_str(&format!(
                    "- {c}: {k} (volumen {} m³, area en planta {} m²)\n",
                    n(*vol),
                    n(*ar)
                ));
            }
            s.push_str(&mas(v.len(), max));
            s.trim_end().to_string()
        }
    };
    recortar(r)
}

// ---------------------------------------------------------------------------
// Las zonas

/// **La zona alrededor de un texto** (`centrar_en`): el primero que casa,
/// con unas treinta letras de su alto alrededor (y nunca menos de un
/// vigesimo del plano).
pub fn zona_de_texto(info: &dyn InfoDelPlano, buscar: &str) -> Option<[f64; 4]> {
    let t = info
        .textos()
        .iter()
        .find(|t| casa(&t.texto, Some(buscar)))?;
    let minimo = info
        .extension()
        .map_or(1.0, |c| (c[2] - c[0]).max(c[3] - c[1]) / 20.0);
    let r = (t.alto.abs() * 30.0).max(minimo).max(1e-6);
    Some([t.x - r, t.y - r, t.x + r, t.y + r])
}

/// El tamano en pixeles de la imagen de una zona: el lado mayor, `lado`.
pub fn pixeles(zona: [f64; 4], lado: u32) -> (u32, u32) {
    let (w, h) = ((zona[2] - zona[0]).max(1e-9), (zona[3] - zona[1]).max(1e-9));
    if w >= h {
        (lado, ((lado as f64 * h / w).round() as u32).max(16))
    } else {
        (((lado as f64 * w / h).round() as u32).max(16), lado)
    }
}

/// Lo que se le dice al modelo con la imagen de una zona de un plano.
pub fn leyenda_de_zona(zona: [f64; 4], u: u32, archivo: &str) -> String {
    format!(
        "Va adjunta la zona de «{archivo}» de {} a {} ({} × {}), con la Y hacia arriba. Si algo no se lee, mira una zona mas pequena o usa para=leer; los datos exactos, con preguntar_al_plano y esta misma zona.",
        xy(zona[0], zona[1]),
        xy(zona[2], zona[3]),
        largo(zona[2] - zona[0], u),
        largo(zona[3] - zona[1], u)
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn args(j: &str) -> Map<String, Value> {
        match serde_json::from_str(j).unwrap() {
            Value::Object(o) => o,
            _ => unreachable!(),
        }
    }

    fn plano() -> PlanoConTextos {
        let t = |s: &str, x: f64, y: f64| TextoDelPlano {
            texto: s.into(),
            x,
            y,
            alto: 0.2,
        };
        PlanoConTextos {
            unidades: 6,
            extension: Some([0.0, 0.0, 20.0, 10.0]),
            textos: vec![
                t("COCINA", 3.0, 4.0),
                t("DORMITORIO", 12.0, 4.0),
                t("DORMITORIO", 16.0, 4.0),
                t("C-12", 18.0, 9.0),
                t("Baño", 8.0, 2.0),
            ],
            sin_dibujar: vec![("3d: 3DSOLID".into(), 2)],
        }
    }

    #[test]
    fn la_tabla_y_su_validacion() {
        let h = herramientas();
        assert_eq!(h.iter().map(|e| e.nombre).collect::<Vec<_>>(), NOMBRES);
        let Pedido::Preguntar {
            que,
            zona,
            donde,
            max,
            ..
        } = validar(
            PREGUNTAR,
            &args(r#"{"que":"Área","zona":"[10, 8, 0, 0]","donde":"zona elegida","max":900}"#),
        )
        .unwrap()
        else {
            panic!()
        };
        assert_eq!(que, "areas");
        assert_eq!(zona, Some([0.0, 0.0, 10.0, 8.0]), "ordenada");
        assert_eq!(donde, Donde::ZonaElegida);
        assert_eq!(max, Some(MAX));
        assert!(validar(PREGUNTAR, &args(r#"{"que":"colores"}"#)).is_err());
        assert!(validar(PREGUNTAR, &args(r#"{}"#)).is_err());
        assert!(validar(PREGUNTAR, &args(r#"{"que":"textos","zona":[1,2,3]}"#)).is_err());
        let Pedido::Mirar {
            leer,
            pagina,
            vista3d,
            ..
        } = validar(
            MIRAR,
            &args(r#"{"para":"leer","pagina":2,"vista3d":"planta"}"#),
        )
        .unwrap()
        else {
            panic!()
        };
        assert!(leer && pagina == Some(2) && vista3d.as_deref() == Some("planta"));
        assert!(validar(MIRAR, &args(r#"{"pagina":0}"#)).is_err());
        assert!(validar(MIRAR, &args(r#"{"donde":"luna"}"#)).is_err());
    }

    #[test]
    fn los_comodines_casan_sin_tildes() {
        assert!(casa("Puerta 80", Some("*puerta*")));
        assert!(casa("P-12", Some("P-*")));
        assert!(casa("C-12", Some("C-1?")));
        assert!(!casa("C-123", Some("C-1?")));
        assert!(casa("BAÑO", Some("bano")));
        assert!(casa("cualquiera", None));
        assert!(!casa("Cocina", Some("dorm")));
    }

    #[test]
    fn el_plano_contesta_lo_que_sabe() {
        let p = plano();
        let r = consultar_plano(&p, "resumen", &Opciones::default());
        assert!(
            r.contains("unidades: m") && r.contains("20 m × 10 m"),
            "{r}"
        );
        assert!(
            r.contains("«DORMITORIO» ×2") && r.contains("3DSOLID 2"),
            "{r}"
        );
        let r = consultar_plano(
            &p,
            "textos",
            &Opciones {
                buscar: Some("c-12".into()),
                ..Default::default()
            },
        );
        assert!(
            r.contains("«C-12» en (18, 9)") && r.contains("centrar_en"),
            "{r}"
        );
        let r = consultar_plano(
            &p,
            "textos",
            &Opciones {
                zona: Some([10.0, 0.0, 20.0, 5.0]),
                ..Default::default()
            },
        );
        assert!(
            r.starts_with("2 textos en la zona") && r.contains("×2"),
            "{r}"
        );
        // Lo que aun no se lee lo dice, con la alternativa.
        let r = consultar_plano(&p, "bloques", &Opciones::default());
        assert!(
            r.contains("aun no da sus bloques") && r.contains("mirar_zona"),
            "{r}"
        );
        assert!(consultar_plano(&p, "categorias", &Opciones::default()).contains("BIM"));
        assert!(consultar_plano(&p, "extension", &Opciones::default()).contains("Centro (10, 5)"));
    }

    /// La costura: un plano con la informacion completa contesta tambien
    /// las areas por su rotulo, las capas y los bloques.
    #[test]
    fn con_la_informacion_completa_contesta_todo() {
        struct Completo(PlanoConTextos);
        impl InfoDelPlano for Completo {
            fn unidades(&self) -> u32 {
                4
            }
            fn extension(&self) -> Option<[f64; 4]> {
                self.0.extension
            }
            fn textos(&self) -> &[TextoDelPlano] {
                &self.0.textos
            }
            fn areas(&self) -> Option<Vec<Area>> {
                Some(vec![
                    Area {
                        capa: "MUROS".into(),
                        area: 200_000_000.0,
                        perimetro: 60.0,
                        caja: [0.0, 0.0, 20.0, 10.0],
                    },
                    Area {
                        capa: "LOCALES".into(),
                        area: 12_000_000.0,
                        perimetro: 14_000.0,
                        caja: [0.0, 0.0, 6.0, 6.0],
                    },
                ])
            }
            fn bloques(&self) -> Option<Vec<Puesto>> {
                Some(vec![
                    Puesto {
                        bloque: "PUERTA-80".into(),
                        capa: "PUERTAS".into(),
                        x: 1.0,
                        y: 1.0,
                    },
                    Puesto {
                        bloque: "PUERTA-80".into(),
                        capa: "PUERTAS".into(),
                        x: 5.0,
                        y: 1.0,
                    },
                    Puesto {
                        bloque: "VENTANA".into(),
                        capa: "VENTANAS".into(),
                        x: 9.0,
                        y: 1.0,
                    },
                ])
            }
        }
        let p = Completo(plano());
        let r = consultar_plano(
            &p,
            "areas",
            &Opciones {
                buscar: Some("cocina".into()),
                ..Default::default()
            },
        );
        assert!(
            r.contains("12000000 mm² = 12 m²"),
            "el mas pequeno que la rodea: {r}"
        );
        let r = consultar_plano(
            &p,
            "bloques",
            &Opciones {
                buscar: Some("*puerta*".into()),
                ..Default::default()
            },
        );
        assert!(
            r.starts_with("2 bloques puestos") && r.contains("PUERTA-80: 2"),
            "{r}"
        );
        assert!(consultar_plano(&p, "capas", &Opciones::default()).contains("aun no da sus capas"));
    }

    #[test]
    fn el_modelo_bim_por_categorias_y_niveles() {
        let e = |t: &str, n: &str, nivel: &str| ElementoBim {
            tipo: t.into(),
            nombre: n.into(),
            nivel: Some(nivel.into()),
            volumen: 2.0,
            area: 1.5,
        };
        let m = ModeloBim {
            elementos: vec![
                e("IfcWallStandardCase", "Muro 1", "Planta baja"),
                e("IfcWall", "Muro 2", "Planta 1"),
                e("IfcDoor", "Puerta", "Planta baja"),
            ],
            niveles: vec![("Planta baja".into(), 0.0), ("Planta 1".into(), 3.0)],
        };
        let r = consultar_modelo(&m, "categorias", &Opciones::default(), None);
        assert!(
            r.contains("3 elementos en 2 categorias, 2 niveles") && r.contains("- Muro: 2"),
            "{r}"
        );
        let r = consultar_modelo(
            &m,
            "elementos",
            &Opciones {
                capa: Some("muro".into()),
                ..Default::default()
            },
            Some("planta 1"),
        );
        assert!(
            r.starts_with("1 elementos") && r.contains("Muro 2 (Muro), Planta 1"),
            "{r}"
        );
        let r = consultar_modelo(&m, "niveles", &Opciones::default(), None);
        assert!(r.contains("- Planta 1: cota 3 m, 1 elementos"), "{r}");
    }

    #[test]
    fn las_zonas_y_las_medidas() {
        let p = plano();
        let z = zona_de_texto(&p, "C-12").unwrap();
        assert_eq!(
            z,
            [12.0, 3.0, 24.0, 15.0],
            "treinta letras de alto alrededor"
        );
        assert!(zona_de_texto(&p, "NADA").is_none());
        assert_eq!(pixeles([0.0, 0.0, 20.0, 10.0], LADO_DESCRIBIR), (768, 384));
        assert_eq!(pixeles([0.0, 0.0, 1.0, 4.0], LADO_LEER), (320, 1280));
        assert_eq!(largo(2500.0, 4), "2500 mm = 2.5 m");
        assert_eq!(area(2.0, 6), "2 m²");
        assert_eq!(n(0.0125), "0.0125");
        assert!(
            leyenda_de_zona([17.0, 8.0, 19.0, 10.0], 6, "casa.dwg")
                .contains("«casa.dwg» de (17, 8) a (19, 10) (2 m × 2 m)")
        );
    }
}

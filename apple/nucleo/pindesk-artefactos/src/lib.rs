//! **El asistente que crea cosas** (7-nov-2026, puerto de `ia/Artefactos.kt`
//! de PinDesk Android v0.176.0, commit 79bad10b). El usuario: «que funcione
//! para crear miniapps en HTML, planos, PDF y más, como lo hace Claude o
//! Claude Code, con un comportamiento agéntico y resultados que se integren
//! con la app».
//!
//! Son las herramientas de un agente de código, adaptadas al chat: **crear**
//! un archivo entero ([`CREAR`]), **editarlo** cambiando trozos exactos por
//! otros, todo o nada ([`EDITAR`], [`editar`]), **leerlo** con sus números de
//! línea ([`LEER`], [`numerar`]), pasar HTML a **PDF** ([`PDF`]) y dibujar un
//! **plano** que sale como DXF ([`PLANO`], [`dxf`]). Lo creado entra al chat
//! como un adjunto más del asistente y se abre con los visores de siempre.
//!
//! Cada vez que se crea o se cambia algo, la respuesta al modelo lleva una
//! **revisión** ([`revisar`]): si el HTML salió cortado, si le falta el
//! viewport, si el JS no cierra… Así el modelo se corrige solo antes de
//! acabar: planear, hacer, comprobar y arreglar.
//!
//! Desde v0.180.0 de Android (commit da672680) tambien **ejecuta Python**
//! ([`PYTHON`], [`python`]: Pyodide en un navegador sin pantalla, con lo del
//! chat en `entrada/` y lo que guarda de vuelta al chat), **junta fotos en un
//! PDF** ([`JUNTAR`], [`juntar`]) y **ve lo que crea** ([`en_vivo`]: cada
//! miniapp, PDF, plano o grafico se abre y su captura va al modelo con el
//! resultado, para que lo arregle si se ve mal). El banco de pruebas del
//! agente de verdad (sus pedidos y como se califican) esta en [`banco`].
//!
//! Lógica pura, sin ventanas, disco ni red (portable): lo que escribe en el
//! chat, pasa el HTML a PDF, abre la miniapp y corre Python está en la app
//! (`asistente/artefactos.rs`) y en `pindesk-web`.

pub mod al_plano;
pub mod banco;
pub mod base64;
pub mod crear;
pub mod documento;
pub mod dxf;
pub mod editar;
pub mod en_vivo;
pub mod juntar;
pub mod python;
pub mod revisar;

use serde_json::{Map, Value, json};

pub use crear::{INSTRUCCIONES, pide_crear};
pub use editar::{Cambio, editar, numerar};
pub use revisar::{con_revision, llaves_desparejadas, revisar};

pub const CREAR: &str = "crear_archivo";
pub const EDITAR: &str = "editar_archivo";
pub const LEER: &str = "leer_archivo";
pub const PDF: &str = "crear_pdf";
pub const PLANO: &str = "crear_plano";
/// Python en el equipo (Pyodide): graficos, tablas, Excel, Word, PDF largos.
pub const PYTHON: &str = "ejecutar_python";
/// Fotos e imagenes del chat en un PDF.
pub const JUNTAR: &str = "juntar_en_pdf";
/// **Un Excel, Word, PowerPoint o PDF de verdad** (12-nov-2026, Android
/// v0.206), por el servidor de PinDesk con las skills de Claude
/// ([`documento`]). Solo se ofrece con la sesion de la cuenta y la funcion
/// abierta: lo decide la app.
pub const DOCUMENTO: &str = "crear_documento";
/// **Preguntar a una clase o reunion grabada** (12-nov-2026, Android
/// v0.206), con su memoria (`pindesk_proyecto::memoria_clase`), por el
/// servidor de PinDesk. Solo con sesion y la funcion abierta.
pub const CLASE: &str = "preguntar_a_la_clase";
/// Todas, por su nombre.
pub const NOMBRES: [&str; 9] = [
    CREAR, EDITAR, LEER, PDF, PLANO, PYTHON, JUNTAR, DOCUMENTO, CLASE,
];

/// Lo más largo que puede ser un archivo creado (letras).
pub const MAX_CONTENIDO: usize = 400_000;
/// Lo que se le devuelve al leer: hasta tantas letras de líneas numeradas.
pub const LETRAS_AL_LEER: usize = 12_000;
/// Los tokens de respuesta de una vuelta que puede crear: un HTML entero cabe.
pub const TOKENS_AL_CREAR: u32 = 16_000;
/// Las entidades de un plano, como mucho.
pub const MAX_ENTIDADES: usize = 2_000;
/// Lo más grande que se lee entero (bytes).
pub const MAX_AL_LEER: u64 = 3_000_000;

/// Los archivos de texto que se pueden crear (por la extensión).
pub const EXTENSIONES: &[&str] = &[
    "html", "htm", "svg", "md", "txt", "csv", "json", "js", "css", "xml", "ics", "py", "tsv",
    "yaml", "yml",
];

/// Si `nombre` es una de las de crear archivos, o de las de los planos
/// ([`al_plano`]: preguntar al plano y mirar una zona), que van por el mismo
/// camino (su resultado y su captura, al chat).
pub fn es_artefacto(nombre: &str) -> bool {
    NOMBRES.contains(&nombre.trim()) || al_plano::NOMBRES.contains(&nombre.trim())
}

/// Si un archivo del chat se puede leer o editar como texto (lo creable y los
/// planos DXF, que también son texto).
pub fn es_texto(nombre: &str) -> bool {
    let e = extension(nombre);
    EXTENSIONES.contains(&e.as_str()) || e == "dxf"
}

// ---------------------------------------------------------------------------
// Lo que pide el modelo

/// Una llamada ya validada.
#[derive(Debug, Clone, PartialEq)]
pub enum Pedido {
    Crear {
        nombre: String,
        contenido: String,
        descripcion: String,
    },
    Editar {
        nombre: String,
        cambios: Vec<Cambio>,
    },
    /// `nombre` `None`: la lista de archivos del chat.
    Leer {
        nombre: Option<String>,
        desde: usize,
        hasta: Option<usize>,
    },
    Pdf {
        nombre: String,
        html: String,
        papel: Papel,
        horizontal: bool,
    },
    Plano {
        nombre: String,
        plano: dxf::Plano,
    },
    /// Python en el equipo (Pyodide): `archivos` del chat van a `entrada/`;
    /// lo que guarde en su carpeta vuelve al chat.
    Python {
        codigo: String,
        archivos: Vec<String>,
        paquetes: Vec<String>,
    },
    /// Fotos e imagenes del chat en un PDF (`imagenes` vacio: las `ultimas`
    /// del chat).
    Juntar {
        nombre: String,
        titulo: String,
        imagenes: Vec<String>,
        ultimas: usize,
        por_hoja: usize,
        pies: Vec<String>,
        papel: Papel,
        horizontal: bool,
    },
    /// Un documento de Office o PDF hecho en la nube: `pedido` lo dice
    /// todo; `archivos` del chat (de texto) van de contexto.
    Documento {
        tipos: Vec<String>,
        pedido: String,
        nombre: Option<String>,
        archivos: Vec<String>,
    },
    /// Preguntar a un plano o modelo, o mirar una zona de el ([`al_plano`]).
    AlPlano(al_plano::Pedido),
    /// Una pregunta a una clase grabada (`clase` `None`: la ultima del
    /// chat), contestada con sus minutos.
    Clase {
        clase: Option<String>,
        pregunta: String,
    },
}

impl Pedido {
    /// La herramienta que lo pidio.
    pub fn herramienta(&self) -> &'static str {
        match self {
            Pedido::Crear { .. } => CREAR,
            Pedido::Editar { .. } => EDITAR,
            Pedido::Leer { .. } => LEER,
            Pedido::Pdf { .. } => PDF,
            Pedido::Plano { .. } => PLANO,
            Pedido::Python { .. } => PYTHON,
            Pedido::Juntar { .. } => JUNTAR,
            Pedido::Documento { .. } => DOCUMENTO,
            Pedido::Clase { .. } => CLASE,
            Pedido::AlPlano(al_plano::Pedido::Preguntar { .. }) => al_plano::PREGUNTAR,
            Pedido::AlPlano(al_plano::Pedido::Mirar { .. }) => al_plano::MIRAR,
        }
    }
}

/// El papel del PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    A4,
    Carta,
    A3,
    A5,
}

impl Papel {
    /// Ancho y alto en pulgadas, de pie (lo que pide WebView2).
    pub fn pulgadas(self) -> (f64, f64) {
        match self {
            Papel::A4 => (8.27, 11.69),
            Papel::Carta => (8.5, 11.0),
            Papel::A3 => (11.69, 16.54),
            Papel::A5 => (5.83, 8.27),
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Papel::A4 => "A4",
            Papel::Carta => "carta",
            Papel::A3 => "A3",
            Papel::A5 => "A5",
        }
    }
}

// ---------------------------------------------------------------------------
// Las herramientas, como se le describen al modelo

/// Una herramienta: nombre, descripción y JSON Schema de sus argumentos.
#[derive(Debug, Clone, PartialEq)]
pub struct Esquema {
    pub nombre: &'static str,
    pub descripcion: &'static str,
    pub parametros: Value,
}

fn texto(d: &str, max: Option<usize>) -> Value {
    let mut v = json!({"type": "string", "description": d});
    if let Some(m) = max {
        v["maxLength"] = json!(m);
    }
    v
}

fn objeto(props: Value, obligatorios: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": obligatorios})
}

fn punto() -> Value {
    json!({"type": "array", "description": "[x, y]", "minItems": 2, "maxItems": 2, "items": {"type": "number"}})
}

fn lista_de_textos(d: &str, max: usize) -> Value {
    json!({"type": "array", "description": d, "maxItems": max, "items": {"type": "string"}})
}

/// **Las siete herramientas**, en el orden de Android (Python y juntar
/// primero), con sus mismos nombres, textos y esquemas: los mismos pedidos
/// del modelo valen en las dos apps. Sus listas y textos llevan topes
/// propios y grandes: el agente no las acota (un HTML entero no cabe en 120
/// letras).
pub fn herramientas() -> Vec<Esquema> {
    vec![
        Esquema {
            nombre: PYTHON,
            descripcion: "Ejecuta Python 3 en el telefono (Pyodide) con numpy, pandas, matplotlib, scipy, Pillow, sympy y mas; otras \
librerias de Python puro con «paquetes» (fpdf2, python-docx, openpyxl, xlsxwriter, ezdxf…). Los «archivos» \
del chat que nombres estan en entrada/ (entrada/foto.jpg). Guarda lo que crees en la carpeta actual \
(plt.savefig('grafico.png'), pdf.output('informe.pdf')): cada archivo nuevo va al chat. Devuelve lo que \
imprimes y el error si falla (corrigelo y vuelve a llamar). Para graficos, tablas de datos, calculos, PDF \
con muchas paginas o imagenes, Excel, Word y planos con ezdxf.",
            parametros: objeto(
                json!({
                    "codigo": texto("El programa entero.", Some(python::MAX_CODIGO)),
                    "archivos": lista_de_textos("Archivos del chat que necesita (por su nombre)", 30),
                    "paquetes": lista_de_textos("Paquetes de Python puro que instalar antes (micropip)", 12),
                }),
                &["codigo"],
            ),
        },
        Esquema {
            nombre: JUNTAR,
            descripcion: "Junta fotos e imagenes del chat en un PDF (informes fotograficos, evidencias, catalogos): con titulo, \
1, 2, 4 o 6 por hoja y un pie bajo cada una. Sin «imagenes», las ultimas del chat. Funciona sin internet.",
            parametros: objeto(
                json!({
                    "nombre": texto("Nombre del PDF: «fotos-de-obra.pdf».", Some(80)),
                    "titulo": texto("Titulo en la primera hoja (opcional).", Some(120)),
                    "imagenes": lista_de_textos("Las imagenes del chat, por su nombre, en orden", 200),
                    "ultimas": {"type": "integer", "description": "Sin «imagenes»: cuantas de las ultimas (por defecto 12)"},
                    "por_hoja": {"type": "integer", "enum": juntar::POR_HOJA},
                    "pies": lista_de_textos("El pie de cada imagen, en el mismo orden", 200),
                    "papel": {"type": "string", "enum": ["A4", "carta", "A3"]},
                    "horizontal": {"type": "boolean"},
                }),
                &["nombre"],
            ),
        },
        Esquema {
            nombre: CREAR,
            descripcion: "Crea (o reemplaza entero) un archivo de texto y lo deja en el chat, donde se abre con su visor: una miniapp o \
pagina .html (un solo archivo con su CSS y JS dentro: calculadoras, juegos, formularios, presentaciones, simuladores), \
un .svg, un .md, un .csv, un .json, etc. El resultado trae una revision: si dice que algo falta o salio cortado, \
arreglalo con editar_archivo. Para cambiar parte de uno que ya existe usa editar_archivo, no lo vuelvas a crear.",
            parametros: objeto(
                json!({
                    "nombre": texto("Nombre con extension, corto y claro: «calculadora-de-notas.html».", Some(80)),
                    "contenido": texto("El archivo entero.", Some(MAX_CONTENIDO)),
                    "descripcion": texto("Una linea de lo que es (va en el chat).", Some(200)),
                }),
                &["nombre", "contenido"],
            ),
        },
        Esquema {
            nombre: EDITAR,
            descripcion: "Cambia un archivo del chat sustituyendo trozos EXACTOS por otros (como un editor de codigo). Cada «buscar» \
tiene que aparecer tal cual y una sola vez (pon lineas de alrededor para que sea unico) salvo con «todas». \
Los cambios van en orden; si uno falla, no se aplica ninguno. Sirve tambien para los .html y .md que el usuario adjunto.",
            parametros: objeto(
                json!({
                    "nombre": texto("El archivo, por su nombre en el chat.", Some(120)),
                    "cambios": {
                        "type": "array", "minItems": 1, "maxItems": 40,
                        "items": objeto(json!({
                            "buscar": texto("El texto exacto que hay ahora.", Some(40_000)),
                            "poner": texto("Lo que va en su lugar (vacio para borrarlo).", Some(120_000)),
                            "todas": {"type": "boolean", "description": "Cambiar todas las veces que aparece"},
                        }), &["buscar", "poner"]),
                    },
                }),
                &["nombre", "cambios"],
            ),
        },
        Esquema {
            nombre: LEER,
            descripcion: "Lee un archivo de texto del chat (.html, .md, .txt, .csv, .svg, .dxf…) con numeros de linea, para revisarlo \
antes de editarlo. Sin «nombre», lista los archivos del chat. Para lo escaneado o un PDF usa ocr.",
            parametros: objeto(
                json!({
                    "nombre": texto("El archivo, por su nombre en el chat.", Some(120)),
                    "desde": {"type": "integer", "description": "Primera linea (desde 1)"},
                    "hasta": {"type": "integer", "description": "Ultima linea"},
                }),
                &[],
            ),
        },
        Esquema {
            nombre: PDF,
            descripcion: "Crea un PDF a partir de HTML con su CSS (informes, apuntes, cartas, CV, fichas, examenes, facturas de \
ejemplo) y lo deja en el chat. Usa CSS de impresion: @page, page-break-before para hojas nuevas, tablas con bordes. \
Las imagenes, en data: o https.",
            parametros: objeto(
                json!({
                    "nombre": texto("Nombre del PDF: «informe-de-laboratorio.pdf».", Some(80)),
                    "html": texto("El documento HTML entero.", Some(MAX_CONTENIDO)),
                    "papel": {"type": "string", "enum": ["A4", "carta", "A3", "A5"]},
                    "horizontal": {"type": "boolean"},
                }),
                &["nombre", "html"],
            ),
        },
        Esquema {
            nombre: PLANO,
            // Las convenciones de una planta (12-nov-2026, Android v0.206).
            descripcion: "Dibuja un plano tecnico (plantas, cortes, detalles, terrenos) y lo deja en el chat como DXF, que se abre en \
el visor de planos y en cualquier programa de CAD; te devuelve sus medidas y una captura para revisarlo. \
Coordenadas reales en las «unidades» (por omision metros), X a la derecha, Y hacia ARRIBA, el (0,0) en la \
esquina exterior de abajo a la izquierda. Convenciones de una planta en metros: muros exteriores de 0.25-0.30 \
de grosor e interiores de 0.10-0.15, cada muro como «rectangulo» (esquina + tam) o dos lineas paralelas, \
que se tocan en las esquinas sin dejar rendijas; puertas de 0.80-0.90 (0.70 en banos) como hueco en el muro, \
con su hoja (linea) y su barrido («arco» de radio = ancho de la puerta, 90 grados, hacia dentro del ambiente); \
ventanas de 1.00-1.80 como hueco con dos o tres lineas paralelas dentro del muro; el nombre y el area de cada \
ambiente («Dormitorio 1 · 12.0 m2») con «texto» de altura 0.20-0.25 en su centro; «cota» para el largo y el \
ancho totales y los de cada ambiente, con «separacion» de 0.6-1.0 por fuera. Capas: MUROS, PUERTAS, VENTANAS, \
TEXTOS, COTAS (y MOBILIARIO si lo hay). Manda el plano entero en una llamada; para corregirlo, vuelve a \
mandarlo entero con el mismo nombre.",
            parametros: objeto(
                json!({
                    "nombre": texto("Nombre del plano: «planta-casa.dxf».", Some(80)),
                    "unidades": {"type": "string", "enum": ["m", "cm", "mm"]},
                    "capas": {
                        "type": "array", "maxItems": 60,
                        "items": objeto(json!({
                            "nombre": texto("Nombre de la capa", Some(40)),
                            "color": {"type": "integer", "description": "Color de AutoCAD 1-255 (1 rojo, 2 amarillo, 3 verde, 4 cian, 5 azul, 6 magenta, 7 blanco/negro, 8 gris)"},
                        }), &["nombre"]),
                    },
                    "entidades": {
                        "type": "array", "maxItems": MAX_ENTIDADES,
                        "items": objeto(json!({
                            "tipo": {"type": "string", "enum": dxf::TIPOS},
                            "capa": texto("La capa", Some(40)),
                            "puntos": {"type": "array", "items": punto(), "description": "linea: 2 puntos; polilinea: 2 o mas; cota: los 2 extremos"},
                            "cerrada": {"type": "boolean"},
                            "esquina": punto(),
                            "tam": punto(),
                            "centro": punto(),
                            "radio": {"type": "number"},
                            "desde": {"type": "number", "description": "Angulo inicial del arco, en grados"},
                            "hasta": {"type": "number", "description": "Angulo final del arco, en grados"},
                            "en": punto(),
                            "texto": texto("El texto (o el de la cota; vacio: la medida)", Some(200)),
                            "altura": {"type": "number", "description": "Altura de la letra"},
                            "separacion": {"type": "number", "description": "Cota: distancia de la linea de cota a lo medido"},
                        }), &["tipo"]),
                    },
                }),
                &["nombre", "entidades"],
            ),
        },
        Esquema {
            nombre: DOCUMENTO,
            descripcion: "Crea un archivo de Office o PDF de verdad (Excel .xlsx con formulas y formato, Word .docx, PowerPoint .pptx, \
PDF) en la nube de PinDesk, con las herramientas de documentos de Claude, y lo deja en el chat. Para \
«hazme un Excel con el presupuesto», «un PowerPoint de la clase», «un Word con el informe». En «pedido» \
pon TODO lo que debe llevar (datos, secciones, diapositivas, estilo): quien lo hace no ve el chat. Tarda \
1-3 minutos. Si contesta que la nube no esta disponible, hazlo con ejecutar_python (openpyxl, \
python-docx, python-pptx, fpdf2).",
            parametros: objeto(
                json!({
                    "tipo": {"type": "string", "enum": documento::TIPOS},
                    "pedido": texto("Lo que tiene que llevar el documento, completo y concreto.", Some(documento::MAX_PEDIDO)),
                    "nombre": texto("Nombre del archivo: «presupuesto-2027.xlsx».", Some(80)),
                    "archivos": lista_de_textos("Archivos de texto del chat que van de contexto (por su nombre)", 10),
                }),
                &["tipo", "pedido"],
            ),
        },
        Esquema {
            nombre: CLASE,
            descripcion: "Contesta una pregunta sobre una clase o reunion grabada y pasada a texto, con su memoria (resumen por \
secciones con minutos) y la transcripcion: «¿que dijo el profe del examen?», «¿en que minuto explico \
las derivadas?». Devuelve la respuesta con los minutos [m:ss] exactos. Sin «clase», la ultima del chat.",
            parametros: objeto(
                json!({
                    "pregunta": texto("La pregunta, con las palabras del usuario.", Some(2_000)),
                    "clase": texto("La grabacion por su nombre o fecha (opcional).", Some(120)),
                }),
                &["pregunta"],
            ),
        },
    ]
}

// ---------------------------------------------------------------------------
// Validar

pub(crate) fn cadena<'a>(a: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}

/// Los textos de una lista, recortados y sin los vacios (un numero vale por
/// su texto, como en Android).
fn textos(a: &Map<String, Value>, k: &str) -> Vec<String> {
    a.get(k)
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|v| match v {
                    Value::String(s) => Some(s.trim().to_string()),
                    Value::Number(n) => Some(n.to_string()),
                    Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                })
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn si_no(a: &Map<String, Value>, k: &str) -> bool {
    match a.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => matches!(s.trim().to_lowercase().as_str(), "si" | "sí" | "true"),
        _ => false,
    }
}

pub(crate) fn numero(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
    .filter(|n: &f64| n.is_finite())
}

fn entero(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// **Un nombre de archivo que vale**: sin carpetas ni signos raros, con
/// `extension` si se pide.
pub fn nombre_limpio(n: &str, extension: Option<&str>) -> String {
    let base = n.trim();
    let base = base.rsplit(['/', '\\']).next().unwrap_or(base);
    let mut s: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " ._()-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    if s.trim().is_empty() || s.starts_with('.') {
        s = format!("archivo{s}");
    }
    if let Some(e) = extension
        && !s.to_lowercase().ends_with(&format!(".{e}"))
    {
        let sin = match s.rfind('.') {
            Some(i) if i > 0 => &s[..i],
            _ => s.as_str(),
        };
        s = format!("{sin}.{e}");
    }
    s
}

/// La extensión en minúsculas, sin el punto («» si no tiene).
pub fn extension(n: &str) -> String {
    match n.rfind('.') {
        Some(i) => n[i + 1..].to_lowercase(),
        None => String::new(),
    }
}

/// **Valida una llamada** de una de las de crear. `Err`: el motivo, para que el
/// modelo se corrija.
pub fn validar(nombre: &str, a: &Map<String, Value>) -> Result<Pedido, String> {
    match nombre.trim() {
        CREAR => {
            let n = cadena(a, "nombre")
                .filter(|s| !s.trim().is_empty())
                .ok_or("falta «nombre» (con extension: «algo.html»)")?;
            let limpio = nombre_limpio(n, None);
            let ext = extension(&limpio);
            if ext == "pdf" {
                return Err("para un PDF usa crear_pdf con el HTML".into());
            }
            if ext == "dxf" {
                return Err("para un plano usa crear_plano".into());
            }
            if !EXTENSIONES.contains(&ext.as_str()) {
                return Err(format!(
                    "«{limpio}» no tiene una extension de texto que se pueda crear; usa una de: {}",
                    EXTENSIONES.join(", ")
                ));
            }
            let c = cadena(a, "contenido").ok_or("falta «contenido» (el archivo entero)")?;
            if c.trim().is_empty() {
                return Err("«contenido» esta vacio".into());
            }
            if c.chars().count() > MAX_CONTENIDO {
                return Err(format!(
                    "el archivo pasa de {MAX_CONTENIDO} letras: hazlo mas compacto"
                ));
            }
            Ok(Pedido::Crear {
                nombre: limpio,
                contenido: c.to_string(),
                descripcion: cadena(a, "descripcion")
                    .unwrap_or("")
                    .chars()
                    .take(200)
                    .collect(),
            })
        }
        EDITAR => {
            let n = cadena(a, "nombre")
                .filter(|s| !s.trim().is_empty())
                .ok_or("falta «nombre»")?;
            let lista = a
                .get("cambios")
                .and_then(Value::as_array)
                .ok_or("falta «cambios»: una lista de {buscar, poner}")?;
            if lista.is_empty() {
                return Err("«cambios» esta vacia".into());
            }
            let mut cambios = Vec::with_capacity(lista.len());
            for (i, e) in lista.iter().enumerate() {
                let o = e.as_object().ok_or_else(|| {
                    format!("cambios[{i}] tiene que ser un objeto {{buscar, poner}}")
                })?;
                let b = cadena(o, "buscar").ok_or_else(|| format!("falta cambios[{i}].buscar"))?;
                if b.is_empty() {
                    return Err(format!(
                        "cambios[{i}].buscar esta vacio: pon el texto exacto que se cambia"
                    ));
                }
                cambios.push(Cambio {
                    buscar: b.to_string(),
                    poner: cadena(o, "poner").unwrap_or("").to_string(),
                    todas: si_no(o, "todas"),
                });
            }
            Ok(Pedido::Editar {
                nombre: n.trim().to_string(),
                cambios,
            })
        }
        LEER => Ok(Pedido::Leer {
            nombre: cadena(a, "nombre")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            desde: entero(a.get("desde")).unwrap_or(1).max(1) as usize,
            hasta: entero(a.get("hasta")).map(|h| h.max(1) as usize),
        }),
        PDF => {
            let n = nombre_limpio(
                cadena(a, "nombre")
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("documento"),
                Some("pdf"),
            );
            let h = cadena(a, "html").ok_or("falta «html» (el documento entero)")?;
            if h.trim().is_empty() {
                return Err("«html» esta vacio".into());
            }
            if h.chars().count() > MAX_CONTENIDO {
                return Err(format!("el HTML pasa de {MAX_CONTENIDO} letras"));
            }
            let papel = match cadena(a, "papel")
                .map(|p| p.trim().to_lowercase())
                .as_deref()
            {
                None | Some("a4") | Some("") => Papel::A4,
                Some("carta") | Some("letter") => Papel::Carta,
                Some("a3") => Papel::A3,
                Some("a5") => Papel::A5,
                Some(_) => return Err("«papel» tiene que ser A4, carta, A3 o A5".into()),
            };
            Ok(Pedido::Pdf {
                nombre: n,
                html: h.to_string(),
                papel,
                horizontal: si_no(a, "horizontal"),
            })
        }
        PLANO => Ok(Pedido::Plano {
            nombre: nombre_limpio(
                cadena(a, "nombre")
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("plano"),
                Some("dxf"),
            ),
            plano: dxf::validar(a)?,
        }),
        PYTHON => {
            let c = cadena(a, "codigo").ok_or("falta «codigo» (el programa entero)")?;
            if c.trim().is_empty() {
                return Err("«codigo» esta vacio".into());
            }
            if c.chars().count() > python::MAX_CODIGO {
                return Err(format!(
                    "el programa pasa de {} letras: hazlo mas compacto",
                    python::MAX_CODIGO
                ));
            }
            Ok(Pedido::Python {
                codigo: c.to_string(),
                archivos: textos(a, "archivos"),
                // Lo que no es un nombre de paquete, fuera.
                paquetes: textos(a, "paquetes")
                    .into_iter()
                    .filter(|p| python::paquete_valido(p))
                    .collect(),
            })
        }
        JUNTAR => {
            let por_hoja = match entero(a.get("por_hoja")) {
                None => 1,
                Some(n) if n > 0 && juntar::POR_HOJA.contains(&(n as usize)) => n as usize,
                Some(_) => return Err("«por_hoja» tiene que ser 1, 2, 4 o 6".into()),
            };
            let papel = match cadena(a, "papel")
                .map(|p| p.trim().to_lowercase())
                .as_deref()
            {
                None | Some("a4") | Some("") => Papel::A4,
                Some("carta") | Some("letter") => Papel::Carta,
                Some("a3") => Papel::A3,
                Some(_) => return Err("«papel» tiene que ser A4, carta o A3".into()),
            };
            Ok(Pedido::Juntar {
                nombre: nombre_limpio(
                    cadena(a, "nombre")
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("fotos"),
                    Some("pdf"),
                ),
                titulo: cadena(a, "titulo")
                    .unwrap_or("")
                    .chars()
                    .take(120)
                    .collect(),
                imagenes: textos(a, "imagenes"),
                ultimas: entero(a.get("ultimas")).unwrap_or(12).clamp(1, 200) as usize,
                por_hoja,
                pies: textos(a, "pies"),
                papel,
                horizontal: si_no(a, "horizontal"),
            })
        }
        DOCUMENTO => {
            let n = cadena(a, "nombre").map(str::trim).filter(|s| !s.is_empty());
            let tipo = cadena(a, "tipo")
                .map(str::to_string)
                .or_else(|| n.map(extension))
                .map(|t| t.trim().trim_start_matches('.').to_lowercase())
                .map(|t| match t.as_str() {
                    "excel" => "xlsx".to_string(),
                    "word" => "docx".to_string(),
                    "powerpoint" | "ppt" => "pptx".to_string(),
                    _ => t,
                })
                .filter(|t| documento::TIPOS.contains(&t.as_str()))
                .ok_or_else(|| format!("«tipo» tiene que ser {}", documento::TIPOS.join(", ")))?;
            let pedido = cadena(a, "pedido").map(str::trim).unwrap_or("");
            if pedido.is_empty() {
                return Err("falta «pedido»: todo lo que debe llevar el documento".into());
            }
            if pedido.chars().count() > documento::MAX_PEDIDO {
                return Err(format!(
                    "«pedido» pasa de {} letras: resume",
                    documento::MAX_PEDIDO
                ));
            }
            Ok(Pedido::Documento {
                nombre: n.map(|n| nombre_limpio(n, Some(&tipo))),
                tipos: vec![tipo],
                pedido: pedido.to_string(),
                archivos: textos(a, "archivos").into_iter().take(10).collect(),
            })
        }
        otro if al_plano::NOMBRES.contains(&otro) => {
            al_plano::validar(otro, a).map(Pedido::AlPlano)
        }
        otro => Err(format!("la herramienta «{otro}» no es de crear archivos")),
    }
}

// ---------------------------------------------------------------------------
// Lo que se le cuenta al modelo

/// Los KB, por lo alto (como en Android: `bytes / 1024 + 1`).
pub fn kb(bytes: usize) -> usize {
    bytes / 1024 + 1
}

/// Cuantas líneas cuenta un texto (como `lines()` de Kotlin: «a\n» son 2).
pub fn lineas(t: &str) -> usize {
    t.split('\n').count()
}

/// El resultado de crear: qué se hizo y su revisión.
pub fn resultado_crear(nombre: &str, contenido: &str, reemplazado: bool) -> String {
    format!(
        "{} «{nombre}» en el chat ({} lineas, {} KB); el usuario lo abre con un clic. {}",
        if reemplazado { "Reemplazado" } else { "Creado" },
        lineas(contenido),
        kb(contenido.len()),
        con_revision(nombre, contenido)
    )
}

/// El resultado de editar.
pub fn resultado_editar(nombre: &str, despues: &str, hechos: usize) -> String {
    format!(
        "Cambiado «{nombre}»: {hechos} sustitucion(es); ahora tiene {} lineas. {}",
        lineas(despues),
        con_revision(nombre, despues)
    )
}

/// El resultado del PDF, con los avisos de su HTML (sin el del viewport: en
/// papel no hace falta).
#[allow(clippy::too_many_arguments)]
pub fn resultado_pdf(
    nombre: &str,
    hojas: usize,
    papel: Papel,
    horizontal: bool,
    bytes: usize,
    html: &str,
    reemplazado: bool,
    captura: bool,
) -> String {
    let avisos: Vec<String> = revisar("documento.html", html)
        .into_iter()
        .filter(|a| !a.contains("viewport"))
        .collect();
    let mut s = format!(
        "{} «{nombre}» en el chat: {hojas} hoja(s) {}{}, {} KB.",
        if reemplazado { "Reemplazado" } else { "Creado" },
        papel.nombre(),
        if horizontal { " horizontal" } else { "" },
        kb(bytes)
    );
    if captura {
        s.push_str(" Va adjunta la primera hoja: revisa que se vea bien.");
    }
    if !avisos.is_empty() {
        s.push_str(" Avisos del HTML (si salio mal, vuelve a crear_pdf corregido): ");
        s.push_str(&avisos.join("; "));
    }
    s
}

/// El resultado del plano: cuánto mide y qué lleva, para que lo compruebe
/// (y, con `captura`, que va adjunto como se ve).
pub fn resultado_plano(
    nombre: &str,
    plano: &dxf::Plano,
    reemplazado: bool,
    captura: bool,
) -> String {
    format!(
        "{} «{nombre}» en el chat (DXF, se abre en el visor de planos): {}. \
Comprueba que las medidas son las pedidas; para cambiarlo, vuelve a llamar a crear_plano con el plano entero corregido.{}",
        if reemplazado { "Reemplazado" } else { "Creado" },
        dxf::resumen(plano),
        if captura {
            format!(" {}", en_vivo::leyenda_del_plano(plano))
        } else {
            String::new()
        }
    )
}

/// **Las hojas de un PDF**, contadas por sus `/Type /Page` (sin los
/// `/Pages`). Para el resumen: si no se sabe, 0.
pub fn hojas_de_pdf(pdf: &[u8]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i + 5 <= pdf.len() {
        if &pdf[i..i + 5] == b"/Type" {
            let mut j = i + 5;
            while j < pdf.len() && (pdf[j] == b' ' || pdf[j] == b'\n' || pdf[j] == b'\r') {
                j += 1;
            }
            if pdf[j..].starts_with(b"/Page") && !pdf[j + 5..].starts_with(b"s") {
                n += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    n
}

#[cfg(test)]
mod pruebas;

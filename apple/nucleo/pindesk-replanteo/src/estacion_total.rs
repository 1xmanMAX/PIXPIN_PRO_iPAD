//! **Los archivos de la estacion total** (Android 0.257, `EstacionTotal.kt`;
//! el usuario, topografo en Chile: «añadele la opcion para ingresar puntos
//! de la estacion total»). Lee, mirando **lo que llevan dentro** (no solo la
//! extension):
//!
//! - **Leica GSI-8 y GSI-16** ([`leer_gsi`]): un bloque por linea, palabras
//!   de 16 o 24 caracteres (`WI` de dos cifras, cuatro de informacion —la
//!   ultima, la unidad—, el signo y el dato). Del punto: 11 (nombre), 71
//!   (codigo), 81/82/83 (E, N, H). Si solo trae observaciones —21 (Hz), 22
//!   (V cenital), 31 (distancia inclinada) o 32 (horizontal)— con la
//!   estacion en 84/85/86 y las alturas en 87 (prisma) y 88 (instrumento),
//!   se reducen a coordenadas tomando el Hz como azimut (el aparato
//!   orientado). Un bloque de codigo (41) vale para el punto siguiente.
//! - **Sokkia/Topcon SDR33** ([`leer_sdr`]): registros de ancho fijo
//!   (identificadores de 4 o de 16 caracteres). 08 (coordenadas), 02
//!   (estacion con su altura de instrumento), 03 (altura de prisma), 07
//!   (punto atras: azimut y lectura) y 09 (observacion: inclinada, cenital,
//!   horizontal), que se reduce si se conoce la estacion. La cabecera 00 dice
//!   si los angulos van en grados o en gon y el orden N-E o E-N.
//! - **Nikon RAW** ([`leer_nikon`]): registros con comas. Las coordenadas
//!   (UP, KI, CC, RE, CP: nombre, codigo, N, E, Z, codigo), la estacion (ST:
//!   estacion, atras, alturas, azimut y lectura atras) y las radiaciones (SS:
//!   punto, altura de prisma, inclinada, Hz, V, hora, codigo) con los angulos
//!   en `g.mmss` (o en gon si un comentario lo dice).
//! - **Trimble JobXML** ([`leer_jobxml`]): los `PointRecord` (o los de
//!   `Reductions`) con `Grid` o `ComputedGrid` (`North`, `East`,
//!   `Elevation`), su `Name` y su `Code`, sin los borrados.
//! - **DXF de puntos** ([`leer_dxf`]): las entidades POINT con el TEXT mas
//!   cercano como nombre (y el siguiente como codigo), y los bloques INSERT
//!   con atributos de nombre, codigo o cota.
//! - **Lo demas** (CSV o TXT con coma, punto y coma, tabulador o espacios, y
//!   el texto de coordenadas de Topcon GTS, `punto,N,E,Z,codigo`): el lector
//!   de siempre ([`puntos::leer_tabla`]), que deduce el orden de las columnas.
//!
//! Un punto sin codigo queda con el codigo vacio. Las lineas (o registros)
//! que no se entienden se cuentan y no tiran el archivo. Implementacion
//! propia, escrita desde la documentacion publica de cada formato.
//!
//! Y **exportar** ([`exportar`]) en PNEZD o PDENZ, lo que importan Civil 3D
//! y las estaciones.

use std::collections::HashMap;

use crate::avance;
use crate::puntos::{self, Punto};
use crate::radiacion::{self, Estacion};

/// El formato de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    Gsi8,
    Gsi16,
    Sdr33,
    Nikon,
    JobXml,
    Dxf,
    Texto,
}

impl Formato {
    /// Su nombre, que se enseña tal cual (nombres de producto).
    pub fn etiqueta(self) -> &'static str {
        match self {
            Formato::Gsi8 => "Leica GSI-8",
            Formato::Gsi16 => "Leica GSI-16",
            Formato::Sdr33 => "SDR33",
            Formato::Nikon => "Nikon RAW",
            Formato::JobXml => "Trimble JobXML",
            Formato::Dxf => "DXF",
            Formato::Texto => "CSV/TXT",
        }
    }
}

/// **Lo leido**: los puntos (con su linea del archivo), el formato, las
/// lineas o registros que no se entendieron (`omitidas`, desde 1) y cuantos
/// puntos salieron de **reducir observaciones** (`reducidos`). `detalle`: el
/// orden de las columnas de un CSV («PNEZD»...).
#[derive(Debug, Clone, PartialEq)]
pub struct Importado {
    pub formato: Formato,
    pub puntos: Vec<Punto>,
    pub omitidas: Vec<i64>,
    pub reducidos: usize,
    pub detalle: Option<String>,
}

impl Importado {
    fn de(formato: Formato, puntos: Vec<Punto>, omitidas: Vec<i64>, reducidos: usize) -> Self {
        Importado {
            formato,
            puntos,
            omitidas,
            reducidos,
            detalle: None,
        }
    }

    pub fn no_entendidas(&self) -> usize {
        self.omitidas.len()
    }

    /// «Leica GSI-16», «CSV/TXT PNEZD»...
    pub fn etiqueta(&self) -> String {
        match &self.detalle {
            Some(d) => format!("{} {d}", self.formato.etiqueta()),
            None => self.formato.etiqueta().to_string(),
        }
    }
}

/// Las extensiones de la estacion total (ademas de las de
/// [`puntos::EXTENSIONES`], que las incluye).
pub const EXTENSIONES: [&str; 5] = ["gsi", "sdr", "raw", "jxl", "gts"];

/// Si `texto` es de un formato de estacion (no un CSV ni un DXF): lo que lo
/// dice es su contenido.
pub fn es_de_estacion(texto: &str) -> bool {
    !matches!(detectar(texto), Formato::Texto | Formato::Dxf)
}

// ------------------------------------------------------------ detectar

/// `^\d{2}[0-9.]{4}[+-]\S+$`, la forma de una palabra de GSI.
fn es_palabra_gsi(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 8
        && b[..2].iter().all(u8::is_ascii_digit)
        && b[2..6].iter().all(|c| c.is_ascii_digit() || *c == b'.')
        && matches!(b[6], b'+' | b'-')
        && !s[7..].chars().any(char::is_whitespace)
}

/// Los registros de dos letras de Nikon.
const NIKON: [&str; 19] = [
    "CO", "ST", "SS", "F1", "F2", "UP", "KI", "CC", "RE", "CP", "MP", "BS", "LS", "SO", "CF", "JB",
    "MO", "CT", "PO",
];

fn es_registro_nikon(l: &str) -> bool {
    NIKON
        .iter()
        .any(|c| l.strip_prefix(c).is_some_and(|r| r.starts_with(',')))
}

/// `^(0[0-9]|1[0-3])[A-Z0-9 ]{2}`, el principio de un registro de SDR33.
fn es_registro_sdr(l: &str) -> bool {
    let b = l.as_bytes();
    b.len() >= 4
        && ((b[0] == b'0' && b[1].is_ascii_digit())
            || (b[0] == b'1' && (b'0'..=b'3').contains(&b[1])))
        && b[2..4]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b' ')
}

/// Los primeros `n` bytes de `t` sin partir una letra.
fn cabeza(t: &str, n: usize) -> &str {
    if t.len() <= n {
        return t;
    }
    let mut i = n;
    while !t.is_char_boundary(i) {
        i -= 1;
    }
    &t[..i]
}

/// **El formato de `texto`** por lo que lleva dentro; [`Formato::Texto`] si
/// no es de ninguno de la estacion.
pub fn detectar(texto: &str) -> Formato {
    let cab = cabeza(texto, 64 * 1024);
    let inicio = cab.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    if inicio.starts_with('<') {
        if cab.to_ascii_lowercase().contains("<jobfile") || cab.contains("<PointRecord") {
            return Formato::JobXml;
        }
        return Formato::Texto;
    }
    let mut lineas: Vec<&str> = cab
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .collect();
    if cab.len() < texto.len() {
        lineas.pop();
    }
    if lineas.is_empty() {
        return Formato::Texto;
    }
    if lineas.len() >= 2
        && lineas[0].trim() == "0"
        && lineas[1].trim().eq_ignore_ascii_case("SECTION")
    {
        return Formato::Dxf;
    }
    let muestra = &lineas[..lineas.len().min(40)];
    let n = muestra.len();
    // GSI: casi todas las lineas, palabras de GSI; la primera, de nombre
    // (11) o de codigo (41).
    let gsi = muestra.iter().filter(|l| es_linea_gsi(l)).count();
    if gsi * 10 >= n * 6 {
        let de16 = muestra
            .iter()
            .filter(|l| l.trim_start().starts_with('*'))
            .count();
        return if de16 * 2 >= gsi {
            Formato::Gsi16
        } else {
            Formato::Gsi8
        };
    }
    // SDR33: la cabecera lo dice, o casi todo son registros de ancho fijo
    // sin comas.
    if muestra[0].starts_with("00") && muestra[0].to_ascii_uppercase().contains("SDR") {
        return Formato::Sdr33;
    }
    let sdr = muestra
        .iter()
        .filter(|l| es_registro_sdr(l) && !l.contains([',', ';', '\t']))
        .count();
    if sdr * 10 >= n * 8
        && muestra
            .iter()
            .any(|l| l.starts_with("08") || l.starts_with("09") || l.starts_with("02"))
    {
        return Formato::Sdr33;
    }
    // Nikon: registros con comas de dos letras, con alguno de estacion,
    // radiacion o coordenadas.
    let nik = muestra
        .iter()
        .filter(|l| es_registro_nikon(l.trim()))
        .count();
    if nik * 10 >= n * 6
        && muestra.iter().any(|l| {
            ["ST,", "SS,", "UP,", "KI,", "CC,", "CP,"]
                .iter()
                .any(|c| l.trim().starts_with(c))
        })
    {
        return Formato::Nikon;
    }
    Formato::Texto
}

fn es_linea_gsi(l: &str) -> bool {
    let t = l.trim();
    let t = t.strip_prefix('*').unwrap_or(t);
    let Some(primera) = t.split_whitespace().next() else {
        return false;
    };
    es_palabra_gsi(primera) && (primera.starts_with("11") || primera.starts_with("41"))
}

/// **Lee `texto`** en su formato (el que diga [`detectar`]).
pub fn leer(texto: &str) -> Importado {
    leer_como(texto, detectar(texto))
}

/// Lee `texto` como `formato`.
pub fn leer_como(texto: &str, formato: Formato) -> Importado {
    match formato {
        Formato::Gsi8 | Formato::Gsi16 => leer_gsi(texto),
        Formato::Sdr33 => leer_sdr(texto),
        Formato::Nikon => leer_nikon(texto),
        Formato::JobXml => leer_jobxml(texto),
        Formato::Dxf => leer_dxf(texto),
        Formato::Texto => {
            let l = puntos::leer_tabla(texto, None);
            Importado {
                detalle: Some(l.formato.nombre()),
                ..Importado::de(Formato::Texto, l.puntos, l.omitidas, 0)
            }
        }
    }
}

/// Lee los bytes de un archivo (UTF-8 o windows-1252).
pub fn leer_bytes(bytes: &[u8]) -> Importado {
    leer(&crate::texto::texto_de(bytes))
}

// ------------------------------------------------------------ lo comun

#[allow(clippy::too_many_arguments)] // las cifras del punto, como en el movil
fn punto(
    nombre: &str,
    este: f64,
    norte: f64,
    cota: Option<f64>,
    codigo: &str,
    linea: i64,
    dec: usize,
) -> Punto {
    Punto {
        nombre: nombre.to_string(),
        norte,
        este,
        cota,
        descripcion: codigo.to_string(),
        texto_norte: radiacion::texto(norte, dec),
        texto_este: radiacion::texto(este, dec),
        texto_cota: cota.map(|z| radiacion::texto(z, dec)),
        linea,
        tomado: false,
    }
}

/// Un nombre con relleno de ceros a la izquierda (`0000A110` → `A110`,
/// `00000000` → `0`).
fn sin_ceros(s: &str) -> String {
    let t = s.trim().trim_start_matches('0');
    if !t.is_empty() {
        t.to_string()
    } else if s.trim().is_empty() {
        String::new()
    } else {
        "0".to_string()
    }
}

/// Un `toLongOrNull` de Kotlin.
fn entero(t: &str) -> Option<i64> {
    let t = t.trim();
    let cuerpo = t.strip_prefix(['+', '-']).unwrap_or(t);
    if cuerpo.is_empty() || !cuerpo.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse().ok()
}

// ------------------------------------------------------------ Leica GSI

#[derive(Debug, Clone)]
struct Palabra {
    wi: u32,
    info: String,
    signo: char,
    dato: String,
}

fn escala(u: char) -> f64 {
    match u {
        '6' | '7' => 1e-4,
        '8' => 1e-5,
        _ => 1e-3,
    }
}

impl Palabra {
    /// La unidad: la ultima cifra de la informacion.
    fn unidad(&self) -> char {
        self.info.chars().nth(3).unwrap_or('.')
    }

    /// El dato como cifra con su signo, sin escala.
    fn entero(&self) -> Option<i64> {
        entero(&self.dato).map(|n| if self.signo == '-' { -n } else { n })
    }

    /// Una distancia o coordenada en metros (o pies), por su unidad.
    fn metros(&self) -> Option<f64> {
        self.entero().map(|n| n as f64 * escala(self.unidad()))
    }

    /// Los decimales con que se escribe lo que viene en esta unidad.
    fn decimales(&self) -> usize {
        match self.unidad() {
            '6' | '7' => 4,
            '8' => 5,
            _ => 3,
        }
    }

    /// Un angulo, en grados.
    fn grados(&self) -> Option<f64> {
        let n = self.entero()? as f64;
        match self.unidad() {
            '2' => Some(n * 1e-5 * 0.9),            // 400 gon
            '4' => radiacion::de_gmmss(n * 1e-5),   // 360° g.mmss
            '5' => Some(n * 1e-4 * 360.0 / 6400.0), // milesimas
            _ => Some(n * 1e-5),                    // 360° decimal
        }
    }

    fn texto(&self) -> String {
        sin_ceros(&self.dato)
    }
}

fn palabra(s: &str) -> Option<Palabra> {
    if !es_palabra_gsi(s) {
        return None;
    }
    Some(Palabra {
        wi: s[..2].parse().ok()?,
        info: s[2..6].to_string(),
        signo: s.as_bytes()[6] as char,
        dato: s[7..].to_string(),
    })
}

/// Las palabras de una linea de GSI (de ancho fijo; si no casan, separadas
/// por espacios). `None` si no es de GSI.
fn palabras(linea: &str) -> Option<Vec<Palabra>> {
    let t = linea.trim();
    if t.is_empty() {
        return None;
    }
    let de16 = t.starts_with('*');
    let cuerpo: Vec<char> = t.strip_prefix('*').unwrap_or(t).chars().collect();
    let largo = if de16 { 23 } else { 15 };
    // De ancho fijo: cada palabra de `largo` caracteres y un espacio.
    let mut fijas = Vec::new();
    let mut i = 0;
    let mut bien = true;
    while i < cuerpo.len() {
        let fin = (i + largo).min(cuerpo.len());
        let trozo: String = cuerpo[i..fin].iter().collect();
        match palabra(trozo.trim()) {
            Some(p) => fijas.push(p),
            None => {
                bien = false;
                break;
            }
        }
        i = fin;
        while i < cuerpo.len() && cuerpo[i] == ' ' {
            i += 1;
        }
    }
    if bien && !fijas.is_empty() {
        return Some(fijas);
    }
    let cuerpo: String = cuerpo.into_iter().collect();
    let sueltas: Vec<Palabra> = cuerpo
        .split_whitespace()
        .map(palabra)
        .collect::<Option<_>>()?;
    (!sueltas.is_empty()).then_some(sueltas)
}

/// **Leica GSI-8 / GSI-16.** Cada linea, un bloque. Con 81/82 es un punto
/// con sus coordenadas; con 84/85 y sin medidas, la estacion (y se apunta
/// como punto); con 21 y 31 (o 32), una observacion que se reduce desde la
/// estacion (el Hz, como azimut). Las alturas (87, 88) se quedan de un
/// bloque al siguiente.
pub fn leer_gsi(texto: &str) -> Importado {
    let mut puntos: Vec<Punto> = Vec::new();
    let mut omitidas = Vec::new();
    let mut reducidos = 0;
    let mut estacion: Option<Estacion> = None;
    let mut altura_prisma = 0.0;
    let mut altura_instrumento = 0.0;
    let mut codigo_pendiente: Option<String> = None;
    let mut de16 = false;
    for (i, crudo) in texto.split('\n').enumerate() {
        let linea = crudo.trim_end_matches('\r');
        if linea.trim().is_empty() {
            continue;
        }
        let n = i as i64 + 1;
        let Some(ps) = palabras(linea) else {
            omitidas.push(n);
            continue;
        };
        if linea.trim_start().starts_with('*') {
            de16 = true;
        }
        let mut w: HashMap<u32, &Palabra> = HashMap::new();
        for p in &ps {
            w.insert(p.wi, p);
        }
        // Un bloque de codigo: vale para el punto que venga.
        if ps[0].wi == 41 {
            codigo_pendiente = w.get(&41).map(|p| p.texto()).filter(|t| t != "0");
            continue;
        }
        if let Some(h) = w.get(&87).and_then(|p| p.metros()) {
            altura_prisma = h;
        }
        if let Some(h) = w.get(&88).and_then(|p| p.metros()) {
            altura_instrumento = h;
        }
        let nombre = w
            .get(&11)
            .map(|p| p.texto())
            .unwrap_or_else(|| (puntos.len() + 1).to_string());
        let codigo = w
            .get(&71)
            .map(|p| p.texto())
            .or_else(|| codigo_pendiente.clone())
            .unwrap_or_default();
        let metros = |k: u32| w.get(&k).and_then(|p| p.metros());
        let (e, no) = (metros(81), metros(82));
        let medida = w.contains_key(&21) && (w.contains_key(&31) || w.contains_key(&32));
        if let (Some(e84), Some(e85)) = (metros(84), metros(85)) {
            estacion = Some(Estacion {
                este: e84,
                norte: e85,
                cota: metros(86),
                altura_instrumento,
            });
            if !medida && e.is_none() && !puntos.iter().any(|p| p.nombre == nombre) {
                let dec = w.get(&84).map_or(3, |p| p.decimales());
                puntos.push(punto(&nombre, e84, e85, metros(86), &codigo, n, dec));
                codigo_pendiente = None;
                continue;
            }
        }
        if let Some(est) = estacion.as_mut() {
            est.altura_instrumento = altura_instrumento;
        }
        if let (Some(e), Some(no)) = (e, no) {
            let dec = w.get(&81).map_or(3, |p| p.decimales());
            puntos.push(punto(&nombre, e, no, metros(83), &codigo, n, dec));
            codigo_pendiente = None;
            continue;
        }
        if let Some(est) = estacion.filter(|_| medida) {
            let hz = w.get(&21).and_then(|p| p.grados());
            let v = w.get(&22).and_then(|p| p.grados());
            let r = match hz {
                None => None,
                Some(hz) if w.contains_key(&31) && v.is_some() => Some(radiacion::radiar(
                    &est,
                    0.0,
                    0.0,
                    hz,
                    v.unwrap_or(90.0),
                    metros(31).unwrap_or(0.0),
                    altura_prisma,
                )),
                Some(hz) if w.contains_key(&32) => {
                    let dh = metros(32).unwrap_or(0.0);
                    let dz = metros(33).or_else(|| {
                        v.map(|z| z.to_radians().tan())
                            .filter(|t| t.abs() > 1e-12)
                            .map(|t| dh / t)
                    });
                    Some(radiacion::radiar_horizontal(
                        &est,
                        hz,
                        dh,
                        dz,
                        altura_prisma,
                    ))
                }
                Some(_) => None,
            };
            if let Some(r) = r {
                puntos.push(punto(&nombre, r.este, r.norte, r.cota, &codigo, n, 3));
                reducidos += 1;
                codigo_pendiente = None;
                continue;
            }
        }
        // Un bloque sin coordenadas ni medidas que se puedan reducir (solo
        // angulos, una medida sin estacion...).
        omitidas.push(n);
    }
    let f = if de16 { Formato::Gsi16 } else { Formato::Gsi8 };
    Importado::de(f, puntos, omitidas, reducidos)
}

// ------------------------------------------------------------ SDR33

fn decimales_de(t: &str) -> usize {
    match t.split_once('.') {
        Some((_, d)) => d.chars().take_while(char::is_ascii_digit).count().max(3),
        None => 3,
    }
}

/// Las seis cifras del final de la cabecera 00 (`(\d{6})\s*$`).
fn unidades_sdr(l: &str) -> Option<Vec<u8>> {
    let t = l.trim_end().as_bytes();
    if t.len() < 6 {
        return None;
    }
    let u = &t[t.len() - 6..];
    u.iter().all(u8::is_ascii_digit).then(|| u.to_vec())
}

/// **SDR33** (Sokkia; tambien lo escriben Topcon y otros). Los registros,
/// de ancho fijo: el tipo (2), la derivacion (2) y los campos, con
/// identificadores de 4 caracteres y cifras de 10, o de 16 y 16 (segun el
/// largo de la linea).
pub fn leer_sdr(texto: &str) -> Importado {
    let mut puntos: Vec<Punto> = Vec::new();
    let mut omitidas = Vec::new();
    let mut reducidos = 0;
    let mut gon = false;
    let mut este_norte = false;
    let mut estacion: Option<(String, Estacion)> = None;
    let mut altura_prisma = 0.0;
    // El azimut y la lectura del punto atras.
    let mut atras: Option<(f64, f64)> = None;
    let mut conocidos: HashMap<String, Punto> = HashMap::new();
    let todas: Vec<Vec<char>> = texto
        .split('\n')
        .map(|l| l.trim_end_matches('\r').chars().collect())
        .collect();
    // Los dos anchos: identificadores de 16 y cifras de 16, o de 4 y de 10.
    // Con 4, ningun registro de puntos pasa de 60 caracteres tras el tipo;
    // con 16, todos pasan de 64.
    let tipo_de = |l: &[char]| -> String { l.iter().take(2).collect() };
    let ancho16 = todas.iter().any(|l| {
        l.len() >= 4 && ["02", "07", "08", "09"].contains(&tipo_de(l).as_str()) && l.len() - 4 >= 64
    });
    let (id, num) = if ancho16 { (16, 16) } else { (4, 10) };
    for (i, l) in todas.iter().enumerate() {
        let linea: String = l.iter().collect();
        if linea.trim().is_empty() {
            continue;
        }
        let n = i as i64 + 1;
        if l.len() < 4 {
            omitidas.push(n);
            continue;
        }
        let tipo = tipo_de(l);
        let resto = &l[4..];
        let campo = |desde: usize, largo: usize| -> String {
            if desde >= resto.len() {
                return String::new();
            }
            resto[desde..resto.len().min(desde + largo)]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let cifra = |desde: usize| -> Option<f64> {
            let t = campo(desde, num);
            (!t.is_empty())
                .then(|| puntos::numero(&t, false).map(|v| v.0))
                .flatten()
        };
        let ang = |v: Option<f64>| v.map(|a| if gon { radiacion::de_gon(a) } else { a });
        match tipo.as_str() {
            "00" => {
                // Las unidades: seis cifras al final (angulo 1 grados / 2
                // gon; ...; el quinto, 1 N-E / 2 E-N).
                if let Some(u) = unidades_sdr(&linea) {
                    gon = u[0] == b'2';
                    este_norte = u[4] == b'2';
                }
            }
            "02" => {
                let nombre = sin_ceros(&campo(0, id));
                let (a, b) = (cifra(id), cifra(id + num));
                let z = cifra(id + 2 * num);
                let hi = cifra(id + 3 * num).unwrap_or(0.0);
                let codigo = campo(id + 4 * num, 16);
                let (no, e) = if este_norte { (b, a) } else { (a, b) };
                let conocido = conocidos.get(&nombre).cloned();
                let en = match (no, e) {
                    (Some(no), Some(e)) => Some((e, no, z)),
                    _ => conocido.as_ref().map(|p| (p.este, p.norte, p.cota)),
                };
                let Some((e, no, z)) = en else {
                    omitidas.push(n);
                    estacion = None;
                    continue;
                };
                estacion = Some((
                    nombre.clone(),
                    Estacion {
                        este: e,
                        norte: no,
                        cota: z,
                        altura_instrumento: hi,
                    },
                ));
                atras = None;
                if conocido.is_none() {
                    let p = punto(&nombre, e, no, z, &codigo, n, 3);
                    conocidos.insert(nombre, p.clone());
                    puntos.push(p);
                }
            }
            "03" => {
                let t: String = resto.iter().collect();
                if let Some(v) = puntos::numero(t.trim(), false) {
                    altura_prisma = v.0;
                }
            }
            "07" => {
                // Punto atras: estacion, atras, azimut y lectura horizontal.
                let az = ang(cifra(2 * id));
                let lectura = ang(cifra(2 * id + num));
                let bs = conocidos.get(&sin_ceros(&campo(id, id)));
                let est = estacion.as_ref().map(|e| e.1);
                let azimut = az.or_else(|| match (bs, est) {
                    (Some(b), Some(s)) => Some(radiacion::azimut(s.este, s.norte, b.este, b.norte)),
                    _ => None,
                });
                atras = azimut.map(|a| (a, lectura.unwrap_or(0.0)));
            }
            "08" => {
                let nombre = sin_ceros(&campo(0, id));
                let (a, b) = (cifra(id), cifra(id + num));
                let z = cifra(id + 2 * num);
                let codigo = campo(id + 3 * num, 16);
                let (no, e) = if este_norte { (b, a) } else { (a, b) };
                let (Some(no), Some(e)) = (no, e) else {
                    omitidas.push(n);
                    continue;
                };
                if nombre.is_empty() {
                    omitidas.push(n);
                    continue;
                }
                let dec = decimales_de(&campo(id, num)).min(4);
                let p = punto(&nombre, e, no, z, &codigo, n, dec);
                conocidos.insert(nombre, p.clone());
                puntos.push(p);
            }
            "09" => {
                let desde = sin_ceros(&campo(0, id));
                let hacia = sin_ceros(&campo(id, id));
                let di = cifra(2 * id);
                let v = ang(cifra(2 * id + num));
                let hz = ang(cifra(2 * id + 2 * num));
                let codigo = campo(2 * id + 3 * num, 16);
                let est = estacion
                    .as_ref()
                    .filter(|(n, _)| *n == desde || desde.is_empty())
                    .map(|e| e.1)
                    .or_else(|| {
                        conocidos.get(&desde).map(|p| Estacion {
                            este: p.este,
                            norte: p.norte,
                            cota: p.cota,
                            altura_instrumento: estacion
                                .as_ref()
                                .map_or(0.0, |e| e.1.altura_instrumento),
                        })
                    });
                let (Some(est), Some(di), Some(v), Some(hz)) = (est, di, v, hz) else {
                    omitidas.push(n);
                    continue;
                };
                if hacia.is_empty() {
                    omitidas.push(n);
                    continue;
                }
                let (az, lectura) = atras.unwrap_or((0.0, 0.0));
                let r = radiacion::radiar(&est, az, lectura, hz, v, di, altura_prisma);
                let p = punto(&hacia, r.este, r.norte, r.cota, &codigo, n, 3);
                conocidos.entry(hacia).or_insert_with(|| p.clone());
                puntos.push(p);
                reducidos += 1;
            }
            // Lo que no son puntos: el instrumento, la nota, el trabajo, la
            // escala...
            "01" | "04" | "05" | "06" | "10" | "11" | "12" | "13" => {}
            _ => omitidas.push(n),
        }
    }
    Importado::de(Formato::Sdr33, puntos, omitidas, reducidos)
}

// ------------------------------------------------------------ Nikon RAW

/// **Nikon RAW.** Coordenadas: `UP|KI|CC|RE|CP,punto,codigo?,N,E,Z,codigo`.
/// Estacion: `ST,estacion,,atras,,hi,azimut atras,lectura atras`.
/// Radiacion: `SS,punto,hp,inclinada,Hz,V,hora,codigo`. Los angulos, `g.mmss`
/// (o gon, o grados decimales, si un comentario `CO` lo dice).
pub fn leer_nikon(texto: &str) -> Importado {
    let mut puntos: Vec<Punto> = Vec::new();
    let mut omitidas = Vec::new();
    let mut reducidos = 0;
    // 0 g.mmss, 1 gon, 2 grados decimales.
    let mut unidad = 0;
    let mut conocidos: HashMap<String, Punto> = HashMap::new();
    let mut estacion: Option<Estacion> = None;
    let mut orientacion = (0.0, 0.0);
    for (i, crudo) in texto.split('\n').enumerate() {
        let l = crudo.trim();
        if l.is_empty() {
            continue;
        }
        let n = i as i64 + 1;
        let f = puntos::partir(l, Some(','));
        let de = |k: usize| f.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let cifra = |k: usize| {
            f.get(k)
                .filter(|s| !s.trim().is_empty())
                .and_then(|s| puntos::numero(s, false))
                .map(|v| v.0)
        };
        let ang = |k: usize| {
            cifra(k).and_then(|a| match unidad {
                1 => Some(radiacion::de_gon(a)),
                2 => Some(a),
                _ => radiacion::de_gmmss(a),
            })
        };
        match de(0).to_uppercase().as_str() {
            "CO" => {
                let t = l.to_uppercase();
                if t.contains("ANG") || t.contains("UNIT") {
                    if t.contains("GON") || t.contains("GRAD") {
                        unidad = 1;
                    } else if t.contains("DMS") || t.contains("DDD.MMSS") {
                        unidad = 0;
                    } else if t.contains("DEG") {
                        unidad = 2;
                    }
                }
            }
            "UP" | "KI" | "CC" | "RE" | "CP" | "MP" => {
                let nombre = de(1);
                let (Some(no), Some(e)) = (cifra(3), cifra(4)) else {
                    omitidas.push(n);
                    continue;
                };
                if nombre.is_empty() {
                    omitidas.push(n);
                    continue;
                }
                let codigo = f
                    .get(6)
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| f.get(2))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let p = punto(&nombre, e, no, cifra(5), &codigo, n, 3);
                conocidos.insert(nombre, p.clone());
                puntos.push(p);
            }
            "ST" => {
                let Some(est) = conocidos.get(&de(1)).cloned() else {
                    omitidas.push(n);
                    estacion = None;
                    continue;
                };
                estacion = Some(Estacion {
                    este: est.este,
                    norte: est.norte,
                    cota: est.cota,
                    altura_instrumento: cifra(5).unwrap_or(0.0),
                });
                let bs = conocidos.get(&de(3));
                let az = ang(6)
                    .or_else(|| bs.map(|b| radiacion::azimut(est.este, est.norte, b.este, b.norte)))
                    .unwrap_or(0.0);
                orientacion = (az, ang(7).unwrap_or(0.0));
            }
            "SS" => {
                let nombre = de(1);
                let hp = cifra(2).unwrap_or(0.0);
                let (Some(est), Some(di), Some(hz), Some(v)) = (estacion, cifra(3), ang(4), ang(5))
                else {
                    omitidas.push(n);
                    continue;
                };
                if nombre.is_empty() {
                    omitidas.push(n);
                    continue;
                }
                let r = radiacion::radiar(&est, orientacion.0, orientacion.1, hz, v, di, hp);
                let p = punto(&nombre, r.este, r.norte, r.cota, &de(7), n, 3);
                conocidos.entry(nombre).or_insert_with(|| p.clone());
                puntos.push(p);
                reducidos += 1;
            }
            // Las lecturas al punto atras, la linea, el replanteo, el
            // trabajo...: no son puntos nuevos.
            "F1" | "F2" | "BS" | "LS" | "SO" | "CF" | "JB" | "MO" | "CT" | "PO" => {}
            _ => omitidas.push(n),
        }
    }
    Importado::de(Formato::Nikon, puntos, omitidas, reducidos)
}

// ------------------------------------------------------------ Trimble JobXML

/// Un elemento de un XML, lo justo para JobXML: su nombre, sus hijos y su
/// texto (sin atributos).
#[derive(Debug, Default)]
struct Elemento {
    nombre: String,
    hijos: Vec<Elemento>,
    texto: String,
}

impl Elemento {
    fn hijo(&self, nombre: &str) -> Option<&Elemento> {
        self.hijos.iter().find(|h| h.nombre == nombre)
    }

    /// Todo el texto de dentro (`textContent`).
    fn contenido(&self) -> String {
        let mut s = self.texto.clone();
        for h in &self.hijos {
            s.push_str(&h.contenido());
        }
        s
    }

    fn texto_de(&self, nombre: &str) -> Option<String> {
        self.hijo(nombre).map(|h| h.contenido().trim().to_string())
    }

    /// Los descendientes llamados `nombre`, en el orden del documento.
    fn todos<'a>(&'a self, nombre: &str, v: &mut Vec<&'a Elemento>) {
        for h in &self.hijos {
            if h.nombre == nombre {
                v.push(h);
            }
            h.todos(nombre, v);
        }
    }
}

/// Las entidades de siempre (`&amp;`, `&#38;`...).
fn sin_entidades(t: &str) -> String {
    if !t.contains('&') {
        return t.to_string();
    }
    let mut s = String::new();
    let mut resto = t;
    while let Some(i) = resto.find('&') {
        s.push_str(&resto[..i]);
        let tras = &resto[i..];
        let Some(fin) = tras.find(';').filter(|f| *f <= 10) else {
            s.push('&');
            resto = &tras[1..];
            continue;
        };
        let nombre = &tras[1..fin];
        let c = match nombre {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => nombre
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| nombre.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                s.push(c);
                resto = &tras[fin + 1..];
            }
            None => {
                s.push('&');
                resto = &tras[1..];
            }
        }
    }
    s.push_str(resto);
    s
}

/// **Un XML a su arbol**, sin DOCTYPE (quien llama ya lo rechazo). `None`
/// si esta mal cerrado.
fn arbol_xml(t: &str) -> Option<Elemento> {
    let mut pila: Vec<Elemento> = vec![Elemento::default()];
    let mut resto = t;
    while !resto.is_empty() {
        let Some(i) = resto.find('<') else {
            pila.last_mut()?.texto.push_str(&sin_entidades(resto));
            break;
        };
        if i > 0 {
            pila.last_mut()?.texto.push_str(&sin_entidades(&resto[..i]));
        }
        resto = &resto[i..];
        if let Some(r) = resto.strip_prefix("<!--") {
            resto = &r[r.find("-->")? + 3..];
        } else if let Some(r) = resto.strip_prefix("<![CDATA[") {
            let f = r.find("]]>")?;
            pila.last_mut()?.texto.push_str(&r[..f]);
            resto = &r[f + 3..];
        } else if resto.starts_with("<?") || resto.starts_with("<!") {
            resto = &resto[resto.find('>')? + 1..];
        } else if let Some(r) = resto.strip_prefix("</") {
            let f = r.find('>')?;
            let nombre = r[..f].trim();
            let hecho = pila.pop()?;
            if hecho.nombre != nombre || pila.is_empty() {
                return None;
            }
            pila.last_mut()?.hijos.push(hecho);
            resto = &r[f + 1..];
        } else {
            // La etiqueta, saltando lo que va entre comillas.
            let b = resto.as_bytes();
            let mut k = 1;
            let mut comilla = 0u8;
            while k < b.len() {
                match b[k] {
                    q @ (b'"' | b'\'') if comilla == 0 => comilla = q,
                    q if q == comilla => comilla = 0,
                    b'>' if comilla == 0 => break,
                    _ => {}
                }
                k += 1;
            }
            if k >= b.len() {
                return None;
            }
            let dentro = &resto[1..k];
            let sola = dentro.ends_with('/');
            let dentro = dentro.strip_suffix('/').unwrap_or(dentro);
            let nombre = dentro
                .split(|c: char| c.is_whitespace())
                .next()
                .unwrap_or("")
                .to_string();
            if nombre.is_empty() {
                return None;
            }
            let e = Elemento {
                nombre,
                ..Default::default()
            };
            if sola {
                pila.last_mut()?.hijos.push(e);
            } else {
                pila.push(e);
            }
            resto = &resto[k + 1..];
        }
    }
    (pila.len() == 1).then(|| pila.pop()).flatten()
}

/// Un `toDoubleOrNull` para lo que trae el XML.
fn cifra_xml(t: Option<String>) -> Option<f64> {
    t?.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// **Trimble JobXML**: los puntos de `Reductions` (lo ya calculado) o, si
/// no los hay, los `PointRecord` con `Grid` o `ComputedGrid`. Sin los
/// borrados (`Deleted` = true). Un nombre repetido se queda con el ultimo.
pub fn leer_jobxml(texto: &str) -> Importado {
    let roto = || Importado::de(Formato::JobXml, Vec::new(), vec![1], 0);
    // Sin DOCTYPE ni entidades: un XML con ellos no es de un colector.
    let mayus = texto.to_ascii_uppercase();
    if mayus.contains("<!DOCTYPE") || mayus.contains("<!ENTITY") {
        return roto();
    }
    let Some(doc) = arbol_xml(texto.trim_start_matches('\u{feff}')) else {
        return roto();
    };
    let mut reducciones = Vec::new();
    doc.todos("Reductions", &mut reducciones);
    let mut elementos = Vec::new();
    if let Some(r) = reducciones.first() {
        r.todos("Point", &mut elementos);
    }
    if elementos.is_empty() {
        doc.todos("PointRecord", &mut elementos);
    }
    let mut por_nombre: Vec<Punto> = Vec::new();
    let mut omitidas = Vec::new();
    for (k, el) in elementos.iter().enumerate() {
        if el
            .texto_de("Deleted")
            .is_some_and(|d| d.eq_ignore_ascii_case("true"))
        {
            continue;
        }
        let nombre = el.texto_de("Name").unwrap_or_default();
        let grid = el.hijo("Grid").or_else(|| el.hijo("ComputedGrid"));
        let no = cifra_xml(grid.and_then(|g| g.texto_de("North")));
        let e = cifra_xml(grid.and_then(|g| g.texto_de("East")));
        let (Some(no), Some(e)) = (no, e) else {
            omitidas.push(k as i64 + 1);
            continue;
        };
        if nombre.is_empty() {
            omitidas.push(k as i64 + 1);
            continue;
        }
        let z = cifra_xml(grid.and_then(|g| g.texto_de("Elevation")));
        por_nombre.retain(|p| p.nombre != nombre);
        let codigo = el.texto_de("Code").unwrap_or_default();
        por_nombre.push(punto(&nombre, e, no, z, &codigo, k as i64 + 1, 4));
    }
    Importado::de(Formato::JobXml, por_nombre, omitidas, 0)
}

// ------------------------------------------------------------ DXF

struct Entidad {
    tipo: String,
    grupos: Vec<(i32, String)>,
}

impl Entidad {
    fn valor(&self, c: i32) -> Option<&str> {
        self.grupos.iter().find(|g| g.0 == c).map(|g| g.1.as_str())
    }

    fn cifra(&self, c: i32) -> Option<f64> {
        self.valor(c)?
            .trim()
            .parse()
            .ok()
            .filter(|v: &f64| v.is_finite())
    }
}

const TAG_NOMBRE: [&str; 12] = [
    "PNO",
    "PT",
    "PUNTO",
    "NUMERO",
    "NUM",
    "NAME",
    "NOMBRE",
    "POINT",
    "ID",
    "PNAME",
    "POINTNUMBER",
    "NRO",
];
const TAG_CODIGO: [&str; 8] = [
    "DESC",
    "CODE",
    "CODIGO",
    "DESCRIPCION",
    "COD",
    "DESCRIPTION",
    "RAWDESC",
    "FULLDESC",
];
const TAG_COTA: [&str; 6] = ["ELEV", "Z", "COTA", "ELEVATION", "ALTURA", "H"];

/// Quita los formatos de un MTEXT (`\P;`, `\fArial|b0;`) y las llaves.
fn sin_formato(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\'
            && c.get(i + 1).is_some_and(char::is_ascii_alphabetic)
            && let Some(f) = c[i + 2..].iter().position(|x| *x == ';')
        {
            i += f + 3;
            continue;
        }
        if c[i] != '{' && c[i] != '}' {
            out.push(c[i]);
        }
        i += 1;
    }
    out.trim().to_string()
}

/// **Un DXF de puntos** (texto, no binario): cada POINT, con el TEXT (o
/// MTEXT) mas cercano como nombre y el siguiente como codigo (un texto con
/// decimales es una cota y no se usa); y cada INSERT con atributos de nombre
/// (PNO, PUNTO, NAME...), codigo (DESC, CODE...) o cota (ELEV, Z...). Lo que
/// no tiene ni nombre se numera.
pub fn leer_dxf(texto: &str) -> Importado {
    let lineas: Vec<&str> = texto
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    let mut entidades: Vec<Entidad> = Vec::new();
    let mut actual = false;
    let mut malas = Vec::new();
    // Solo lo de la seccion ENTITIES: lo de los bloques (BLOCKS) es su
    // dibujo, no puntos sueltos.
    let mut seccion: Option<String> = None;
    let mut nombre_de_seccion = false;
    let mut i = 0;
    while i + 1 < lineas.len() {
        let Ok(c) = lineas[i].trim().parse::<i32>() else {
            if !lineas[i].trim().is_empty() {
                malas.push(i as i64 + 1);
            }
            i += 1;
            continue;
        };
        let v = lineas[i + 1];
        if c == 0 {
            let tipo = v.trim().to_uppercase();
            nombre_de_seccion = tipo == "SECTION";
            if tipo == "ENDSEC" {
                seccion = None;
            }
            actual = seccion.as_deref() == Some("ENTITIES");
            if actual {
                entidades.push(Entidad {
                    tipo,
                    grupos: Vec::new(),
                });
            }
        } else if c == 2 && nombre_de_seccion {
            seccion = Some(v.trim().to_uppercase());
            nombre_de_seccion = false;
        } else if actual && let Some(e) = entidades.last_mut() {
            e.grupos.push((c, v.to_string()));
        }
        i += 2;
    }
    struct Texto {
        x: f64,
        y: f64,
        t: String,
        alto: f64,
    }
    let textos: Vec<Texto> = entidades
        .iter()
        .filter(|t| t.tipo == "TEXT" || t.tipo == "MTEXT")
        .filter_map(|t| {
            let (x, y) = (t.cifra(10)?, t.cifra(20)?);
            let mut s: String = t
                .grupos
                .iter()
                .filter(|g| g.0 == 3)
                .map(|g| g.1.as_str())
                .collect();
            s.push_str(t.valor(1).unwrap_or(""));
            let s = sin_formato(&s);
            (!s.is_empty()).then(|| Texto {
                x,
                y,
                t: s,
                alto: t.cifra(40).unwrap_or(0.25),
            })
        })
        .collect();
    let es_cota = |s: &str| puntos::numero(s, true).is_some() && s.contains(['.', ',']);
    let mut puntos: Vec<Punto> = Vec::new();
    let mut k = 0;
    while k < entidades.len() {
        let en = &entidades[k];
        match en.tipo.as_str() {
            "POINT" => {
                if let (Some(x), Some(y)) = (en.cifra(10), en.cifra(20)) {
                    let mut cerca: Vec<(&Texto, f64)> = textos
                        .iter()
                        .filter(|t| !es_cota(&t.t))
                        .map(|t| (t, radiacion::distancia(x, y, t.x, t.y)))
                        .filter(|(t, d)| *d <= (4.0 * t.alto).max(1.5))
                        .collect();
                    cerca.sort_by(|a, b| a.1.total_cmp(&b.1));
                    let nombre = cerca
                        .first()
                        .map(|c| c.0.t.clone())
                        .unwrap_or_else(|| (puntos.len() + 1).to_string());
                    let codigo = cerca.get(1).map(|c| c.0.t.as_str()).unwrap_or("");
                    let z = en.cifra(30).filter(|z| *z != 0.0);
                    puntos.push(punto(&nombre, x, y, z, codigo, k as i64 + 1, 3));
                }
            }
            "INSERT" => {
                let (x, y) = (en.cifra(10), en.cifra(20));
                let mut atributos: Vec<(String, String)> = Vec::new();
                let mut j = k + 1;
                while j < entidades.len() && entidades[j].tipo == "ATTRIB" {
                    let a = &entidades[j];
                    if let (Some(tag), Some(v)) = (a.valor(2), a.valor(1)) {
                        atributos.push((tag.trim().to_uppercase(), v.trim().to_string()));
                    }
                    j += 1;
                }
                let de = |tags: &[&str]| {
                    atributos
                        .iter()
                        .find(|(t, _)| tags.contains(&t.as_str()))
                        .map(|(_, v)| v.clone())
                };
                let nombre = de(&TAG_NOMBRE);
                let codigo = de(&TAG_CODIGO);
                let cota = de(&TAG_COTA).and_then(|v| puntos::numero(&v, true).map(|n| n.0));
                if let (Some(x), Some(y)) = (x, y)
                    && (nombre.is_some() || codigo.is_some())
                {
                    // Si ya hay un POINT en el mismo sitio, este le pone el
                    // nombre y el codigo.
                    let igual = puntos
                        .iter()
                        .position(|p| (p.este - x).abs() < 1e-6 && (p.norte - y).abs() < 1e-6);
                    let z = en.cifra(30).filter(|z| *z != 0.0).or(cota);
                    let nombre = nombre.unwrap_or_else(|| (puntos.len() + 1).to_string());
                    let mut p = punto(
                        &nombre,
                        x,
                        y,
                        z,
                        codigo.as_deref().unwrap_or(""),
                        k as i64 + 1,
                        3,
                    );
                    match igual {
                        Some(g) => {
                            if p.cota.is_none() {
                                p.cota = puntos[g].cota;
                                p.texto_cota = puntos[g].texto_cota.clone();
                            }
                            puntos[g] = p;
                        }
                        None => puntos.push(p),
                    }
                }
                k = j - 1;
            }
            _ => {}
        }
        k += 1;
    }
    Importado::de(Formato::Dxf, puntos, malas, 0)
}

// ------------------------------------------------------------ exportar

/// El orden de las columnas al exportar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Pnezd,
    Pdenz,
}

/// **Los puntos en CSV** para compartir, sin cabecera y con comas (lo que
/// importan Civil 3D y las estaciones): PNEZD (nombre, norte, este, cota,
/// codigo; [`avance::exportar_pnezd`]) o PDENZ (nombre, codigo, este, norte,
/// cota). Las cifras como venian; una coma en el nombre pasa a `_` y en el
/// codigo a espacio.
pub fn exportar(puntos: &[Punto], orden: Orden) -> String {
    match orden {
        Orden::Pnezd => avance::exportar_pnezd(puntos),
        Orden::Pdenz => {
            let mut s = String::new();
            for p in puntos {
                s.push_str(&p.nombre.replace(',', "_"));
                s.push(',');
                s.push_str(&p.descripcion.replace([',', '\n'], " "));
                s.push(',');
                s.push_str(&p.texto_este);
                s.push(',');
                s.push_str(&p.texto_norte);
                s.push(',');
                s.push_str(p.texto_cota.as_deref().unwrap_or(""));
                s.push('\n');
            }
            s
        }
    }
}

#[cfg(test)]
#[path = "estacion_total_pruebas.rs"]
mod pruebas;

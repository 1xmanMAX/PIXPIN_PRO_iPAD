//! **Los puntos de replanteo de un archivo de Civil 3D** (Android 0.238,
//! `PuntosDeReplanteo.kt`; el usuario, topografo: «ver las coordenadas de
//! replanteo que se pasan a traves de Civil 3D; eso lo paso a la estacion
//! total, hago el replanteo, y me gustaria ver las coordenadas completas de
//! cada punto y sus etiquetas»).
//!
//! Lee los ficheros de puntos que exporta Civil 3D (y Trimble, Leica,
//! Topcon...): un punto por linea, con su nombre, dos coordenadas, la cota y
//! la descripcion, en los ordenes de siempre (**PNEZD**, **PENZD**,
//! **PNEZ**, **PENZ**, **NEZ**, **ENZ**, con o sin descripcion), separados
//! por comas, punto y coma, tabuladores, `|` o espacios, con o sin cabecera.
//! Salta las lineas vacias y los comentarios (`#`, `//`, `!`), quita las
//! comillas y acepta la coma decimal cuando el separador no es la coma. Las
//! lineas que no se entienden se cuentan ([`Leido::omitidas`]).
//!
//! **El orden de las dos coordenadas**: la cabecera si la hay; si no, por
//! las cifras (en UTM el norte pasa del millon y el este no); y si no se
//! sabe, norte primero, que es el PNEZD de Civil 3D. El usuario lo cambia
//! con el boton «N,E» ↔ «E,N» y se recuerda en el avance.

use std::io::Read;
use std::path::Path;

use pindesk_geom::civil::Sistema;

use crate::texto;

/// El orden de las dos coordenadas en el archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ejes {
    NE,
    EN,
}

impl Ejes {
    pub fn otro(self) -> Ejes {
        match self {
            Ejes::NE => Ejes::EN,
            Ejes::EN => Ejes::NE,
        }
    }

    /// Como se guarda en el avance (`"NE"`, `"EN"`).
    pub fn id(self) -> &'static str {
        match self {
            Ejes::NE => "NE",
            Ejes::EN => "EN",
        }
    }

    pub fn de_id(t: &str) -> Option<Ejes> {
        match t {
            "NE" => Some(Ejes::NE),
            "EN" => Some(Ejes::EN),
            _ => None,
        }
    }
}

/// **Un punto tal como viene**: sus cifras y su texto (lo que se ensena y
/// se copia, con la precision del archivo y punto decimal). `linea`: la del
/// archivo, desde 1 (los tomados, negativas).
#[derive(Debug, Clone, PartialEq)]
pub struct Punto {
    pub nombre: String,
    pub norte: f64,
    pub este: f64,
    pub cota: Option<f64>,
    pub descripcion: String,
    pub texto_norte: String,
    pub texto_este: String,
    pub texto_cota: Option<String>,
    pub linea: i64,
    /// Si es un punto tomado en campo y no del archivo.
    pub tomado: bool,
}

/// Como se leyo: el separador (`None`, espacios), que columnas hay y en
/// que orden, y si tenia cabecera.
#[derive(Debug, Clone, PartialEq)]
pub struct Formato {
    pub separador: Option<char>,
    pub con_nombre: bool,
    pub con_cota: bool,
    pub con_descripcion: bool,
    pub ejes: Ejes,
    pub cabecera: bool,
    /// Si el orden de los ejes lo dijo la cabecera o las cifras.
    pub ejes_seguros: bool,
}

impl Formato {
    /// «PNEZD», «PENZ», «NEZ»...
    pub fn nombre(&self) -> String {
        let mut s = String::new();
        if self.con_nombre {
            s.push('P');
        }
        s.push_str(if self.ejes == Ejes::NE { "NE" } else { "EN" });
        if self.con_cota {
            s.push('Z');
        }
        if self.con_descripcion {
            s.push('D');
        }
        s
    }

    /// Lo que dice el boton: «N,E» o «E,N».
    pub fn boton(&self) -> &'static str {
        if self.ejes == Ejes::NE { "N,E" } else { "E,N" }
    }

    fn de_nada(separador: Option<char>, ejes: Ejes) -> Formato {
        Formato {
            separador,
            con_nombre: true,
            con_cota: true,
            con_descripcion: true,
            ejes,
            cabecera: false,
            ejes_seguros: false,
        }
    }
}

/// Lo leido: los puntos, el formato, las lineas que no se entendieron
/// (desde 1) y el sistema si el archivo lo dice.
#[derive(Debug, Clone, PartialEq)]
pub struct Leido {
    pub puntos: Vec<Punto>,
    pub formato: Formato,
    pub omitidas: Vec<i64>,
    pub sistema: Option<Sistema>,
}

/// Las extensiones de los ficheros de puntos.
pub const EXTENSIONES: [&str; 12] = [
    "csv", "txt", "pnezd", "penzd", "pnez", "penz", "nez", "enz", "xyz", "pts", "asc", "prn",
];

/// La primera linea de un levantamiento nuevo (sin puntos del diseño): se
/// abre en el replanteo aunque este vacio.
pub const MARCA_DE_LEVANTAMIENTO: &str = "# PinDesk levantamiento";

/// Lo que se lee como mucho para decidir (256 KB).
const CABEZA: u64 = 256 * 1024;

pub fn es_extension(nombre: &str) -> bool {
    let ext = nombre
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    EXTENSIONES.contains(&ext.as_str())
}

/// **Si `archivo` parece un fichero de puntos**, por su nombre visible
/// `nombre` (el del mensaje) y lo que lleva dentro: lee como mucho el
/// principio. Lo usa quien decide que visor abre un `.csv` o un `.txt`: una
/// tabla normal sigue yendo a su sitio.
pub fn es_de_puntos(archivo: &Path, nombre: Option<&str>) -> bool {
    let propio = archivo
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let visible = nombre.filter(|n| n.contains('.')).unwrap_or(&propio);
    if !es_extension(visible) && !es_extension(&propio) {
        return false;
    }
    let Ok(meta) = std::fs::metadata(archivo) else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    let mut cabeza = Vec::new();
    let leido = std::fs::File::open(archivo)
        .and_then(|f| f.take(CABEZA).read_to_end(&mut cabeza))
        .is_ok();
    if !leido || cabeza.contains(&0) {
        return false;
    }
    let mut t = texto::texto_de(&cabeza);
    if (cabeza.len() as u64) < meta.len()
        && let Some(i) = t.rfind('\n')
    {
        t.truncate(i);
    }
    parece_de_puntos(&t)
}

/// Si `texto` es de puntos: al menos dos, casi todas las lineas de datos
/// leidas (el 80 %) y, sin una cabecera que lo diga, cifras de topografia
/// (alguna coordenada con decimales o de mas de 100). Un CSV de gastos con
/// nombre y tres importes enteros pequeños no pasa.
pub fn parece_de_puntos(texto: &str) -> bool {
    if es_levantamiento(texto) {
        return true;
    }
    let l = leer(texto, None);
    let n = l.puntos.len();
    if n < 2 {
        return false;
    }
    let datos = n + l.omitidas.len();
    if n * 5 < datos * 4 {
        return false;
    }
    if l.formato.cabecera && l.formato.ejes_seguros {
        return true;
    }
    let topograficos = l
        .puntos
        .iter()
        .filter(|p| {
            p.texto_norte.contains('.')
                || p.texto_este.contains('.')
                || p.norte.abs() >= 100.0
                || p.este.abs() >= 100.0
        })
        .count();
    topograficos * 2 >= n
}

/// Si es un levantamiento nuevo (su marca en las cinco primeras lineas).
pub fn es_levantamiento(texto: &str) -> bool {
    texto
        .split('\n')
        .flat_map(|l| l.split('\r'))
        .take(5)
        .any(|l| l.trim().eq_ignore_ascii_case(MARCA_DE_LEVANTAMIENTO))
}

/// Lee `archivo` entero (UTF-8 o windows-1252).
pub fn leer_archivo(archivo: &Path, ejes: Option<Ejes>) -> std::io::Result<Leido> {
    Ok(leer(&texto::texto_de(&std::fs::read(archivo)?), ejes))
}

/// **Lee los puntos de `texto`.** `ejes`: el orden elegido por el usuario
/// (si no, el que se deduce). Prueba los separadores posibles y se queda con
/// el que mas puntos lee.
pub fn leer(texto: &str, ejes: Option<Ejes>) -> Leido {
    let mut sistema: Option<Sistema> = None;
    let mut datos: Vec<(i64, String)> = Vec::new();
    for (i, crudo) in texto.split('\n').enumerate() {
        let t = crudo.trim_end_matches('\r').trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('#') || t.starts_with("//") || t.starts_with('!') {
            if sistema.is_none() {
                sistema = Sistema::de_id(t.trim_start_matches(['#', '/', '!', ' ']), None);
            }
            continue;
        }
        datos.push((i as i64 + 1, t.to_string()));
    }
    let candidatos: Vec<Option<char>> = [Some('\t'), Some(';'), Some(','), Some('|'), None]
        .into_iter()
        .filter(|s| match s {
            None => true,
            Some(c) => datos.iter().take(50).any(|(_, t)| t.contains(*c)),
        })
        .collect();
    let mut mejor: Option<Leido> = None;
    for s in candidatos {
        let l = con_separador(&datos, s, ejes, sistema);
        if mejor
            .as_ref()
            .is_none_or(|m| l.puntos.len() > m.puntos.len())
        {
            mejor = Some(l);
        }
    }
    mejor.unwrap_or_else(|| Leido {
        puntos: Vec::new(),
        formato: Formato::de_nada(Some(','), ejes.unwrap_or(Ejes::NE)),
        omitidas: Vec::new(),
        sistema,
    })
}

/// Donde esta cada cosa de un punto (`None` si no hay). `desc` es la
/// primera columna de la descripcion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Columnas {
    nombre: Option<usize>,
    primera: usize,
    segunda: usize,
    cota: Option<usize>,
    desc: Option<usize>,
}

fn con_separador(
    datos: &[(i64, String)],
    sep: Option<char>,
    elegidos: Option<Ejes>,
    sistema: Option<Sistema>,
) -> Leido {
    let vacio = |omitidas: Vec<i64>| Leido {
        puntos: Vec::new(),
        formato: Formato::de_nada(sep, elegidos.unwrap_or(Ejes::NE)),
        omitidas,
        sistema,
    };
    let filas: Vec<(i64, Vec<String>)> = datos.iter().map(|(n, t)| (*n, partir(t, sep))).collect();
    let Some(primera) = filas.first().map(|f| &f.1) else {
        return vacio(Vec::new());
    };
    let decimal_coma = sep != Some(',');
    let de_cabecera = columnas_de_cabecera(primera);
    let mut cabecera = de_cabecera.is_some();
    let cols;
    let mut ejes_de_aqui = None;
    if let Some((c, e)) = de_cabecera {
        cols = c;
        ejes_de_aqui = Some(e);
    } else {
        // La forma que mas se repite (a igualdad, la que salio antes).
        let mut cuentas: Vec<(Columnas, usize)> = Vec::new();
        for f in filas.iter().take(60) {
            if let Some(c) = forma_de(&f.1, decimal_coma) {
                match cuentas.iter_mut().find(|(x, _)| *x == c) {
                    Some(par) => par.1 += 1,
                    None => cuentas.push((c, 1)),
                }
            }
        }
        let mut mas: Option<(Columnas, usize)> = None;
        for (c, n) in cuentas {
            if mas.is_none_or(|(_, m)| n > m) {
                mas = Some((c, n));
            }
        }
        let Some((c, _)) = mas else {
            return vacio(filas.iter().map(|f| f.0).collect());
        };
        cols = c;
        // Una primera fila sin cifras donde van (una cabecera que no se
        // reconoce) no es un error: se salta.
        if forma_de(primera, decimal_coma).is_none()
            && primera
                .iter()
                .any(|c| !c.trim().is_empty() && numero(c, decimal_coma).is_none())
        {
            cabecera = true;
        }
    }
    let cuerpo = if cabecera { &filas[1..] } else { &filas[..] };
    let mut puntos = Vec::new();
    let mut omitidas = Vec::new();
    for (orden, (n, f)) in cuerpo.iter().enumerate() {
        match punto(f, cols, decimal_coma, *n, orden + 1, sep) {
            Some(p) => puntos.push(p),
            None => omitidas.push(*n),
        }
    }
    let deducidos = ejes_de_aqui.or_else(|| ejes_por_las_cifras(&puntos));
    let ejes = elegidos.or(deducidos).unwrap_or(Ejes::NE);
    let seguros = deducidos.is_some();
    // Se leyeron como «primera, segunda» = «norte, este»: si es al reves,
    // se cambian.
    if ejes == Ejes::EN {
        for p in &mut puntos {
            std::mem::swap(&mut p.norte, &mut p.este);
            std::mem::swap(&mut p.texto_norte, &mut p.texto_este);
        }
    }
    let formato = Formato {
        separador: sep,
        con_nombre: cols.nombre.is_some(),
        con_cota: cols.cota.is_some(),
        con_descripcion: cols.desc.is_some() && puntos.iter().any(|p| !p.descripcion.is_empty()),
        ejes,
        cabecera,
        ejes_seguros: seguros,
    };
    Leido {
        puntos,
        formato,
        omitidas,
        sistema,
    }
}

fn punto(
    f: &[String],
    c: Columnas,
    decimal_coma: bool,
    linea: i64,
    orden: usize,
    sep: Option<char>,
) -> Option<Punto> {
    let a = numero(f.get(c.primera)?, decimal_coma)?;
    let b = numero(f.get(c.segunda)?, decimal_coma)?;
    let z = match c
        .cota
        .and_then(|i| f.get(i))
        .filter(|t| !t.trim().is_empty())
    {
        Some(t) => Some(numero(t, decimal_coma)?),
        None => None,
    };
    let nombre = c
        .nombre
        .and_then(|i| f.get(i))
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| orden.to_string());
    let desc = c
        .desc
        .map(|i| {
            let union = match sep {
                None | Some('\t') => " ".to_string(),
                Some(s) => format!("{s} "),
            };
            let junto = f
                .iter()
                .skip(i)
                .map(|t| t.trim())
                .collect::<Vec<_>>()
                .join(&union);
            junto.trim().trim_matches([',', ';', ' ']).to_string()
        })
        .unwrap_or_default();
    Some(Punto {
        nombre,
        norte: a.0,
        este: b.0,
        cota: z.as_ref().map(|z| z.0),
        descripcion: desc,
        texto_norte: a.1,
        texto_este: b.1,
        texto_cota: z.map(|z| z.1),
        linea,
        tomado: false,
    })
}

/// **La forma de una fila sin cabecera**: cuantas cifras seguidas lleva y
/// donde.
/// - Empieza por un nombre: `P` y dos o tres cifras; lo demas, descripcion.
/// - Empieza por cifra: cuatro o mas seguidas son `PNEZ` (los numeros de
///   punto de Civil 3D); tres, `NEZ` (o `PNE` si la primera es entera y las
///   otras dos con decimales); dos, `NE`.
fn forma_de(f: &[String], decimal_coma: bool) -> Option<Columnas> {
    let num: Vec<bool> = f
        .iter()
        .map(|t| numero(t, decimal_coma).is_some())
        .collect();
    let seguidas = num.iter().take_while(|&&n| n).count();
    let col = |nombre, primera, segunda, cota, desc| Columnas {
        nombre,
        primera,
        segunda,
        cota,
        desc: Some(desc),
    };
    if !num.first().copied().unwrap_or(false) {
        if f.first().is_none_or(|t| t.trim().is_empty()) {
            return None;
        }
        let mut k = 0;
        while k + 1 < f.len() && num[k + 1] {
            k += 1;
        }
        return match k {
            3.. => Some(col(Some(0), 1, 2, Some(3), 4)),
            2 => Some(col(Some(0), 1, 2, None, 3)),
            _ => None,
        };
    }
    match seguidas {
        4.. => Some(col(Some(0), 1, 2, Some(3), 4)),
        3 => {
            let con_coma = |t: &str| t.contains('.') || (decimal_coma && t.contains(','));
            let entero = !con_coma(&f[0]);
            let con_decimales = con_coma(&f[1]) && con_coma(&f[2]);
            if entero && con_decimales && f.len() > 3 {
                Some(col(Some(0), 1, 2, None, 3))
            } else {
                Some(col(None, 0, 1, Some(2), 3))
            }
        }
        2 => Some(col(None, 0, 1, None, 2)),
        _ => None,
    }
}

// Los nombres de las columnas, sin acentos ni mayusculas ni signos.
const DE_NOMBRE: &[&str] = &[
    "p",
    "pt",
    "pto",
    "punto",
    "point",
    "pointnumber",
    "pointno",
    "pointname",
    "number",
    "num",
    "numero",
    "no",
    "nro",
    "id",
    "name",
    "nombre",
    "pnt",
    "estaca",
    "codpunto",
];
const DE_NORTE: &[&str] = &[
    "n",
    "norte",
    "north",
    "northing",
    "y",
    "coordn",
    "coordy",
    "coordenadan",
    "coordenaday",
    "nortey",
    "ny",
];
const DE_ESTE: &[&str] = &[
    "e",
    "este",
    "east",
    "easting",
    "x",
    "coorde",
    "coordx",
    "coordenadae",
    "coordenadax",
    "estex",
    "ex",
];
const DE_COTA: &[&str] = &[
    "z",
    "cota",
    "elev",
    "elevation",
    "elevacion",
    "h",
    "altura",
    "alt",
    "height",
    "zcota",
    "cotaz",
    "elevacionz",
];
const DE_DESC: &[&str] = &[
    "d",
    "desc",
    "descripcion",
    "description",
    "code",
    "codigo",
    "cod",
    "raw",
    "rawdescription",
    "fulldescription",
    "etiqueta",
    "label",
    "nota",
    "obs",
    "observacion",
    "observaciones",
    "rawdesc",
    "fulldesc",
    "descripcionbruta",
];

fn limpio(s: &str) -> String {
    texto::limpio(s, |c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// Si `f` es una cabecera que nombra el norte y el este: sus columnas y el
/// orden de los ejes.
fn columnas_de_cabecera(f: &[String]) -> Option<(Columnas, Ejes)> {
    let n: Vec<String> = f.iter().map(|t| limpio(t)).collect();
    let indice = |lista: &[&str]| n.iter().position(|t| lista.contains(&t.as_str()));
    let norte = indice(DE_NORTE)?;
    let este = indice(DE_ESTE)?;
    let nombre = indice(DE_NOMBRE);
    let cota = indice(DE_COTA);
    let desc = indice(DE_DESC).or_else(|| {
        let tras = [Some(norte), Some(este), cota, nombre]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or(0)
            + 1;
        (tras < f.len()).then_some(tras)
    });
    Some((
        Columnas {
            nombre,
            primera: norte.min(este),
            segunda: norte.max(este),
            cota,
            desc,
        },
        if norte < este { Ejes::NE } else { Ejes::EN },
    ))
}

/// **El orden por las cifras**, si se sabe: en UTM el norte pasa del millon
/// (de 1 000 000 a 10 000 000) y el este va de 100 000 a 1 000 000.
pub fn ejes_por_las_cifras(puntos: &[Punto]) -> Option<Ejes> {
    if puntos.is_empty() {
        return None;
    }
    let de_norte = |v: f64| (1_000_000.0..=10_000_000.0).contains(&v.abs());
    let de_este = |v: f64| (100_000.0..=999_999.999).contains(&v.abs());
    if puntos.iter().all(|p| de_norte(p.norte) && de_este(p.este)) {
        Some(Ejes::NE)
    } else if puntos.iter().all(|p| de_este(p.norte) && de_norte(p.este)) {
        Some(Ejes::EN)
    } else {
        None
    }
}

/// **Una cifra y su texto** con punto decimal (`"1002,500"` → `1002.5` y
/// `"1002.500"`). Con `decimal_coma`, la coma vale de decimal.
pub fn numero(s: &str, decimal_coma: bool) -> Option<(f64, String)> {
    let mut t = s.trim().to_string();
    if t.is_empty() || t.encode_utf16().count() > 40 {
        return None;
    }
    if decimal_coma && t.matches(',').count() == 1 && !t.contains('.') {
        t = t.replace(',', ".");
    }
    if !es_numero(&t) {
        return None;
    }
    let v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite())?;
    Some((v, t.strip_prefix('+').unwrap_or(&t).to_string()))
}

/// `[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?`, entero.
fn es_numero(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let cifras = |i: &mut usize| {
        let ini = *i;
        while b.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i - ini
    };
    let enteras = cifras(&mut i);
    if enteras > 0 {
        if b.get(i) == Some(&b'.') {
            i += 1;
            cifras(&mut i);
        }
    } else {
        if b.get(i) != Some(&b'.') {
            return false;
        }
        i += 1;
        if cifras(&mut i) == 0 {
            return false;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if cifras(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

/// **Parte una linea** por `sep` (`None`: espacios seguidos), quitando las
/// comillas (y `""` dentro de ellas).
pub fn partir(linea: &str, sep: Option<char>) -> Vec<String> {
    let c: Vec<char> = linea.chars().collect();
    let mut salida = Vec::new();
    let mut actual = String::new();
    let mut dentro = false;
    let mut hubo = false;
    let mut i = 0;
    let cerrar = |salida: &mut Vec<String>, actual: &mut String, hubo: &mut bool| {
        salida.push(actual.trim().to_string());
        actual.clear();
        *hubo = false;
    };
    while i < c.len() {
        let ch = c[i];
        if ch == '"' && dentro && c.get(i + 1) == Some(&'"') {
            actual.push('"');
            i += 1;
        } else if ch == '"' {
            dentro = !dentro;
            hubo = true;
        } else if !dentro && sep == Some(ch) {
            cerrar(&mut salida, &mut actual, &mut hubo);
        } else if !dentro && sep.is_none() && (ch == ' ' || ch == '\t') {
            if !actual.is_empty() || hubo {
                cerrar(&mut salida, &mut actual, &mut hubo);
            }
        } else {
            actual.push(ch);
        }
        i += 1;
    }
    if sep.is_some() || !actual.is_empty() || hubo {
        cerrar(&mut salida, &mut actual, &mut hubo);
    }
    salida
}

/// Los decimales con que vienen las coordenadas (los mas que haya, de 0 a
/// 6; sin puntos, 3), para escribir lo calculado igual.
pub fn decimales(puntos: &[Punto]) -> usize {
    let de = |t: &str| {
        t.split_once('.')
            .map(|(_, d)| d.chars().take_while(char::is_ascii_digit).count())
            .unwrap_or(0)
    };
    puntos
        .iter()
        .map(|p| de(&p.texto_norte).max(de(&p.texto_este)))
        .max()
        .map(|d| d.min(6))
        .unwrap_or(3)
}

#[cfg(test)]
mod pruebas {
    //! `PuntosDeReplanteoTest.kt`, tal cual: todos los ordenes de Civil 3D,
    //! los separadores, con y sin cabecera, la coma decimal, las comillas,
    //! las lineas que no se entienden y lo que no es de puntos.
    use super::*;

    const PNEZD: &str = "ST1,5000.000,3000.000,250.000,EST\nREF,5000.000,3020.000,250.500,BS\n\nA1,5010.000,3010.000,251.250,Replanteo\nA2,4990.000,3010.000,249.000,Replanteo";

    fn nombres(l: &Leido) -> Vec<&str> {
        l.puntos.iter().map(|p| p.nombre.as_str()).collect()
    }

    #[test]
    fn pnezd_con_comas_la_linea_vacia_no_cuenta() {
        let l = leer(PNEZD, None);
        assert_eq!(nombres(&l), ["ST1", "REF", "A1", "A2"]);
        assert_eq!(l.formato.nombre(), "PNEZD");
        assert_eq!(l.formato.separador, Some(','));
        assert!(!l.formato.cabecera);
        assert!(l.omitidas.is_empty());
        let a1 = &l.puntos[2];
        assert_eq!((a1.norte, a1.este, a1.cota), (5010.0, 3010.0, Some(251.25)));
        assert_eq!(a1.descripcion, "Replanteo");
        // El texto tal como viene, con su precision.
        assert_eq!(a1.texto_norte, "5010.000");
        assert_eq!(a1.texto_cota.as_deref(), Some("251.250"));
        assert_eq!(a1.linea, 4);
        assert!(parece_de_puntos(PNEZD));
    }

    #[test]
    fn el_orden_e_n_cambia_las_columnas_y_el_boton_lo_dice() {
        let l = leer(PNEZD, Some(Ejes::EN));
        assert_eq!(l.formato.nombre(), "PENZD");
        assert_eq!(l.formato.boton(), "E,N");
        assert_eq!(l.puntos[2].este, 5010.0);
        assert_eq!(l.puntos[2].norte, 3010.0);
        assert_eq!(l.puntos[2].texto_este, "5010.000");
    }

    #[test]
    fn punto_y_coma_con_coma_decimal_y_comillas() {
        let t = "\"P-1\";\"1000,125\";\"2000,5\";\"10,000\";\"Borde, de losa\"\n\"P-2\";1001,000;2001,000;11;Eje\n";
        let l = leer(t, None);
        assert_eq!(l.formato.separador, Some(';'));
        assert_eq!(l.puntos.len(), 2);
        assert_eq!(l.puntos[0].nombre, "P-1");
        assert!((l.puntos[0].norte - 1000.125).abs() < 1e-9);
        assert_eq!(l.puntos[0].texto_norte, "1000.125");
        assert_eq!(l.puntos[0].descripcion, "Borde, de losa");
        assert_eq!(l.puntos[1].cota, Some(11.0));
    }

    #[test]
    fn tabuladores_y_espacios() {
        let tab = "1\t100.5\t200.5\t3.0\tEje A\n2\t101.5\t201.5\t3.5\tEje B\n";
        let l = leer(tab, None);
        assert_eq!(l.formato.separador, Some('\t'));
        assert_eq!(nombres(&l), ["1", "2"]);
        assert_eq!(l.puntos[0].descripcion, "Eje A");
        let esp = "1   100.5  200.5   3.0  Eje de muro\n2 101.5 201.5 3.5 Eje\n";
        let e = leer(esp, None);
        assert_eq!(e.formato.separador, None);
        assert_eq!(e.puntos[0].descripcion, "Eje de muro");
        assert_eq!(e.puntos[1].este, 201.5);
    }

    #[test]
    fn nez_y_enz_sin_nombre_pnez_sin_descripcion() {
        let nez = "6250400.100,512300.200,120.5\n6250410.100,512310.200,121.5\n";
        let l = leer(nez, None);
        assert_eq!(l.formato.nombre(), "NEZ");
        assert_eq!(nombres(&l), ["1", "2"]);
        // En UTM el norte pasa del millon: el orden se sabe por las cifras.
        assert!(l.formato.ejes_seguros);
        let enz = "512300.200,6250400.100,120.5\n512310.200,6250410.100,121.5\n";
        let e = leer(enz, None);
        assert_eq!(e.formato.nombre(), "ENZ");
        assert!((e.puntos[0].norte - 6250400.1).abs() < 1e-6);
        assert!((e.puntos[0].este - 512300.2).abs() < 1e-6);
        let pnez = "10,1000.0,2000.0,50.0\n11,1001.0,2001.0,51.0\n";
        let p = leer(pnez, None);
        assert_eq!(p.formato.nombre(), "PNEZ");
        assert_eq!(p.puntos[0].nombre, "10");
    }

    #[test]
    fn con_cabecera_manda_la_cabecera() {
        let t = "Point Number,Easting,Northing,Elevation,Description\n7,300.0,400.0,5.0,Esquina\n8,310.0,410.0,5.5,Esquina\n";
        let l = leer(t, None);
        assert!(l.formato.cabecera);
        assert_eq!(l.formato.nombre(), "PENZD");
        assert_eq!((l.puntos[0].norte, l.puntos[0].este), (400.0, 300.0));
        assert_eq!(l.puntos[0].descripcion, "Esquina");
        assert!(parece_de_puntos(t));
        // X e Y: la X es el este.
        let xy = "id;x;y;z\nA;10,5;20,5;1\nB;11,5;21,5;2\n";
        let x = leer(xy, None);
        assert_eq!((x.puntos[0].norte, x.puntos[0].este), (20.5, 10.5));
        assert_eq!(x.formato.nombre(), "PENZ");
    }

    #[test]
    fn una_cabecera_que_no_se_reconoce_se_salta() {
        let t = "Mis puntos de la obra\nP1,1000.0,2000.0,10.0,Eje\nP2,1001.0,2001.0,10.0,Eje\n";
        let l = leer(t, None);
        assert_eq!(l.puntos.len(), 2);
        assert!(l.omitidas.is_empty());
    }

    #[test]
    fn las_lineas_rotas_se_cuentan_y_no_tiran_el_archivo_comentarios_y_sistema() {
        let t = "# Sistema: UTM84-19S\nP1,1000.0,2000.0,10.0,Eje\nP2,mal,2001.0,10.0,Eje\nP3,1002.0,2002.0,,Sin cota\nP4,1003.0,2003.0,11.0\n";
        let l = leer(t, None);
        assert_eq!(nombres(&l), ["P1", "P3", "P4"]);
        assert_eq!(l.omitidas, [3]);
        assert_eq!(l.puntos[1].cota, None);
        assert_eq!(l.puntos[1].descripcion, "Sin cota");
        assert_eq!(l.puntos[2].descripcion, "");
        assert_eq!(l.sistema.map(|s| s.id()).as_deref(), Some("WGS84.UTM-19S"));
    }

    #[test]
    fn lo_que_no_es_de_puntos_no_lo_parece() {
        assert!(
            !parece_de_puntos(
                "Fecha,Concepto,Importe\n2026-01-02,Cemento,120\n2026-01-03,Arena,40\n"
            ),
            "una tabla de gastos"
        );
        assert!(
            !parece_de_puntos("Manzanas,1,2,3\nPeras,4,5,6\nUvas,7,8,9\n"),
            "tres importes pequeños"
        );
        assert!(
            !parece_de_puntos("P1,1000.0,2000.0,10.0\n"),
            "un solo punto"
        );
        assert!(
            !parece_de_puntos("Hola, esto es una nota.\nNada más.\n"),
            "texto"
        );
        assert!(!parece_de_puntos(""), "vacio");
    }

    #[test]
    fn es_de_puntos_mira_la_extension_y_lo_de_dentro() {
        let dir =
            std::env::temp_dir().join(format!("pindesk-replanteo-puntos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let csv = dir.join("replanteo.csv");
        std::fs::write(&csv, PNEZD).unwrap();
        assert!(es_de_puntos(&csv, None));
        let sin_ext = dir.join("adjunto.bin");
        std::fs::write(&sin_ext, PNEZD).unwrap();
        assert!(!es_de_puntos(&sin_ext, None));
        assert!(
            es_de_puntos(&sin_ext, Some("puntos.txt")),
            "el nombre del mensaje manda"
        );
        let gastos = dir.join("gastos.csv");
        std::fs::write(&gastos, "Fecha,Importe\n2026-01-02,120\n").unwrap();
        assert!(!es_de_puntos(&gastos, None));
        // Windows-1252 (Civil 3D en español): la «ó» se lee bien.
        let win = dir.join("win.txt");
        std::fs::write(
            &win,
            b"P1,1000.0,2000.0,10.0,Estaci\xf3n\nP2,1001.0,2001.0,10.0,Eje\n",
        )
        .unwrap();
        assert_eq!(
            leer_archivo(&win, None).unwrap().puntos[0].descripcion,
            "Estación"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn numeros_y_partir() {
        assert_eq!(numero("1,5", true), Some((1.5, "1.5".into())));
        assert_eq!(numero("1,5", false), None);
        assert_eq!(numero("-.25", true), Some((-0.25, "-.25".into())));
        assert_eq!(numero("1.000,5", true), None);
        assert_eq!(numero("abc", true), None);
        assert_eq!(
            partir("a,\"b, c\",\"d \"\"e\"\"\"", Some(',')),
            ["a", "b, c", "d \"e\""]
        );
        assert_eq!(partir("a,,c", Some(',')), ["a", "", "c"]);
        assert_eq!(decimales(&leer(PNEZD, None).puntos), 3);
    }
}

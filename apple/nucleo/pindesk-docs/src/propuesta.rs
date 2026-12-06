//! **Los cambios que propone el agente en un documento** (Android
//! `PropuestaDeCambios.kt`, `d7efdc36`; el dueno: «que lo pueda editar y
//! devolverlo y yo aceptar la mejora»).
//!
//! El agente **no toca el archivo**: aqui se hace **una copia con los
//! cambios** y una lista legible de lo que cambia («B3: «120» → «150»»). La
//! pildora la ensena con **Aceptar / Rechazar** y, al aceptar, la copia entra
//! como **una version nueva** en el mismo chat («Presupuesto
//! (revisado).xlsx», [`nombre_revisado`]): el original sigue igual.
//!
//! Lo que se puede cambiar (lo que PinDesk sabe escribir):
//!
//! - **Hojas de calculo**: `.xlsx` (las celdas, en su hoja; el resto del
//!   libro y el estilo de cada celda se conservan) y `.csv` / `.tsv`. Un
//!   valor que empieza por «=» se queda como texto: no se escriben formulas.
//! - **Textos**: `.docx` (dentro de un parrafo, sin tocar el formato de lo
//!   que no cambia), `.txt` y `.md`: «buscar» → «poner», y cada «buscar» tiene
//!   que estar tal cual en el texto.
//! - **Un DWG, un Revit, un IFC, un PDF**: no ([`por_que_no`]): solo se
//!   analizan.
//!
//! Los cambios llegan del modelo como renglones ([`leer_cambios`]):
//! `B3 = 150`, `Hoja2!C4 = Pagado` o `texto de ahora => texto nuevo`.
//!
//! Puro: sin Windows. Lee y escribe ficheros, nada mas.

use std::io::{Read, Write};
use std::path::Path;

/// Un cambio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cambio {
    /// Una celda de una hoja (`None`: la primera).
    Celda {
        hoja: Option<String>,
        celda: String,
        valor: String,
    },
    /// Un trozo de texto por otro.
    Texto { buscar: String, poner: String },
}

/// Las extensiones de hoja de calculo que se cambian.
pub const HOJAS: &[&str] = &["xlsx", "xlsm", "csv", "tsv"];
/// Y las de texto.
pub const TEXTOS: &[&str] = &["docx", "txt", "md", "markdown"];

/// Si `ext` (en minusculas, sin punto) se puede cambiar.
pub fn se_cambia(ext: &str) -> bool {
    HOJAS.contains(&ext) || TEXTOS.contains(&ext)
}

/// **Lo que se le dice al modelo** de un tipo que no se cambia.
pub fn por_que_no(ext: &str) -> String {
    match ext {
        "dwg" | "dxf" => "un plano DWG/DXF no se puede editar desde PinDesk: solo analizarlo. Di al usuario qué cambiarías y que lo haga en AutoCAD.".into(),
        "rvt" | "rfa" | "ifc" => "un modelo Revit/IFC no se puede editar desde PinDesk: solo analizarlo. Di qué cambiarías y que lo haga en Revit.".into(),
        "s2k" | "$2k" | "e2k" | "$et" | "f2k" | "$sf" | "b2k" | "$br" | "std" | "tcl" | "str" | "sdb" | "edb" | "fdb" | "bdb" | "sbk" | "ebk" | "fbk" | "bbk" | "rtd" | "c3e" | "cyp" | "db1" => "un modelo de cálculo de estructuras (SAP2000, ETABS, SAFE, CSiBridge, STAAD.Pro, OpenSees, Robot, CYPECAD, Tekla) no se puede editar desde PinDesk: solo analizarlo. Di qué cambiarías y que lo haga en su programa.".into(),
        "pdf" => "un PDF no se edita así: analízalo y di qué cambiarías.".into(),
        otro => format!("«.{otro}» no se puede editar desde aquí (sí: xlsx, csv, tsv, docx, txt, md)."),
    }
}

/// **El nombre de la version nueva**: «Presupuesto.xlsx» → «Presupuesto
/// (revisado).xlsx».
pub fn nombre_revisado(nombre: &str) -> String {
    match nombre.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => format!("{base} (revisado).{ext}"),
        _ => format!("{nombre} (revisado)"),
    }
}

/// **Los cambios dichos en renglones**: `B3 = 150`, `Hoja2!C4 = Pagado`
/// (celdas) o `lo de ahora => lo nuevo` (textos). Lo que no se entiende se
/// salta.
pub fn leer_cambios(renglones: &[String]) -> Vec<Cambio> {
    let mut v = Vec::new();
    for r in renglones {
        if let Some((a, b)) = r.split_once("=>") {
            let buscar = a.trim();
            if !buscar.is_empty() {
                v.push(Cambio::Texto {
                    buscar: buscar.to_string(),
                    poner: b.trim().to_string(),
                });
            }
            continue;
        }
        let Some((a, b)) = r.split_once('=') else {
            continue;
        };
        let a = a.trim();
        let (hoja, celda) = match a.rsplit_once('!') {
            Some((h, c)) => (
                Some(h.trim().trim_matches('\'').to_string()).filter(|h| !h.is_empty()),
                c.trim(),
            ),
            None => (None, a),
        };
        if columna_y_fila(celda).is_some() {
            v.push(Cambio::Celda {
                hoja,
                celda: celda.to_ascii_uppercase(),
                valor: b.trim().to_string(),
            });
        }
    }
    v
}

/// «B3» → (columna 1, fila 2), desde 0.
pub fn columna_y_fila(celda: &str) -> Option<(usize, usize)> {
    let c = celda.trim().trim_start_matches('$');
    let letras: String = c.chars().take_while(char::is_ascii_alphabetic).collect();
    let resto = c[letras.len()..].trim_start_matches('$');
    if letras.is_empty() || letras.len() > 3 || resto.is_empty() {
        return None;
    }
    if !resto.chars().all(|x| x.is_ascii_digit()) {
        return None;
    }
    let mut col = 0usize;
    for l in letras.to_ascii_uppercase().bytes() {
        col = col * 26 + (l - b'A' + 1) as usize;
    }
    let fila: usize = resto.parse().ok()?;
    if fila == 0 {
        return None;
    }
    Some((col - 1, fila - 1))
}

fn nombre_columna(mut c: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (c % 26) as u8);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

fn recortar(t: &str, n: usize) -> String {
    let mut r: String = t.chars().take(n).collect();
    if t.chars().count() > n {
        r.push('…');
    }
    r
}

fn antes_despues(a: &str, b: &str) -> String {
    format!("«{}» → «{}»", recortar(a, 120), recortar(b, 120))
}

/// **Hace la copia con los cambios**: lee `original` (cuyo nombre para el
/// usuario es `nombre`), escribe `copia` y devuelve lo que cambia, dicho
/// para una persona. `Err` si el tipo no se cambia, si no hay cambios o si
/// alguno no se puede hacer (con el motivo, para el modelo).
pub fn proponer(
    original: &Path,
    nombre: &str,
    cambios: &[Cambio],
    copia: &Path,
) -> Result<Vec<String>, String> {
    let ext = nombre
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !se_cambia(&ext) {
        return Err(por_que_no(&ext));
    }
    if cambios.is_empty() {
        return Err(
            "no hay cambios: di qué celdas («B3 = 150») o qué textos («antes => después»)".into(),
        );
    }
    let celdas: Vec<&Cambio> = cambios
        .iter()
        .filter(|c| matches!(c, Cambio::Celda { .. }))
        .collect();
    let textos: Vec<(&str, &str)> = cambios
        .iter()
        .filter_map(|c| match c {
            Cambio::Texto { buscar, poner } => Some((buscar.as_str(), poner.as_str())),
            Cambio::Celda { .. } => None,
        })
        .collect();
    let dichos = match ext.as_str() {
        "xlsx" | "xlsm" => {
            if celdas.is_empty() {
                return Err("en un Excel se cambian celdas («B3 = 150»)".into());
            }
            xlsx(original, copia, &celdas)?
        }
        "csv" | "tsv" => {
            if celdas.is_empty() {
                return Err("en un CSV se cambian celdas («B3 = 150»)".into());
            }
            let t = std::fs::read_to_string(original).map_err(|e| e.to_string())?;
            let sep = if ext == "tsv" { '\t' } else { separador_de(&t) };
            let (nuevo, d) = csv(&t, sep, &celdas)?;
            std::fs::write(copia, nuevo).map_err(|e| e.to_string())?;
            d
        }
        "docx" => {
            if textos.is_empty() {
                return Err("en un Word se cambia texto («antes => después»)".into());
            }
            docx(original, copia, &textos)?
        }
        _ => {
            if textos.is_empty() {
                return Err("en un texto se cambia texto («antes => después»)".into());
            }
            let t = std::fs::read_to_string(original).map_err(|e| e.to_string())?;
            let (nuevo, d) = texto(&t, &textos)?;
            std::fs::write(copia, nuevo).map_err(|e| e.to_string())?;
            d
        }
    };
    if dichos.is_empty() {
        let _ = std::fs::remove_file(copia);
        return Err("los cambios no cambian nada".into());
    }
    Ok(dichos)
}

// ------------------------------------------------------------------ textos

/// **Reemplazos en un texto**: cada «buscar» tiene que estar (se cambia la
/// primera vez que sale).
pub fn texto(t: &str, cambios: &[(&str, &str)]) -> Result<(String, Vec<String>), String> {
    let mut r = t.to_string();
    let mut dichos = Vec::new();
    for (buscar, poner) in cambios {
        let Some(i) = r.find(buscar) else {
            return Err(format!(
                "no está «{}» en el texto (cópialo tal cual)",
                recortar(buscar, 80)
            ));
        };
        r.replace_range(i..i + buscar.len(), poner);
        dichos.push(antes_despues(buscar, poner));
    }
    Ok((r, dichos))
}

// ------------------------------------------------------------------ CSV

/// El separador de un CSV: el que mas sale en la primera linea entre `;`,
/// `,` y el tabulador.
pub fn separador_de(t: &str) -> char {
    let primera = t.lines().next().unwrap_or("");
    [';', ',', '\t']
        .into_iter()
        .max_by_key(|s| primera.matches(*s).count())
        .filter(|s| primera.contains(*s))
        .unwrap_or(',')
}

/// Las filas de un CSV, con sus comillas.
fn filas_csv(t: &str, sep: char) -> Vec<Vec<String>> {
    let mut filas = Vec::new();
    let mut fila = Vec::new();
    let mut campo = String::new();
    let mut comillas = false;
    let mut cs = t.chars().peekable();
    while let Some(c) = cs.next() {
        if comillas {
            if c == '"' {
                if cs.peek() == Some(&'"') {
                    campo.push('"');
                    cs.next();
                } else {
                    comillas = false;
                }
            } else {
                campo.push(c);
            }
        } else if c == '"' {
            comillas = true;
        } else if c == sep {
            fila.push(std::mem::take(&mut campo));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && cs.peek() == Some(&'\n') {
                cs.next();
            }
            fila.push(std::mem::take(&mut campo));
            filas.push(std::mem::take(&mut fila));
        } else {
            campo.push(c);
        }
    }
    if !campo.is_empty() || !fila.is_empty() {
        fila.push(campo);
        filas.push(fila);
    }
    filas
}

fn campo_csv(c: &str, sep: char) -> String {
    if c.contains(sep) || c.contains('"') || c.contains('\n') || c.contains('\r') {
        format!("\"{}\"", c.replace('"', "\"\""))
    } else {
        c.to_string()
    }
}

/// **Celdas en un CSV**: la fila o la columna que falte se anade.
pub fn csv(t: &str, sep: char, celdas: &[&Cambio]) -> Result<(String, Vec<String>), String> {
    let mut filas = filas_csv(t, sep);
    let mut dichos = Vec::new();
    for c in celdas {
        let Cambio::Celda { celda, valor, .. } = c else {
            continue;
        };
        let (col, fila) =
            columna_y_fila(celda).ok_or_else(|| format!("«{celda}» no es una celda"))?;
        while filas.len() <= fila {
            filas.push(Vec::new());
        }
        let f = &mut filas[fila];
        while f.len() <= col {
            f.push(String::new());
        }
        if f[col] != *valor {
            dichos.push(format!("{celda}: {}", antes_despues(&f[col], valor)));
            f[col] = valor.clone();
        }
    }
    let salto = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let mut r = filas
        .iter()
        .map(|f| {
            f.iter()
                .map(|c| campo_csv(c, sep))
                .collect::<Vec<_>>()
                .join(&sep.to_string())
        })
        .collect::<Vec<_>>()
        .join(salto);
    if t.ends_with('\n') {
        r.push_str(salto);
    }
    Ok((r, dichos))
}

// ------------------------------------------------------------------ XML

fn escapar(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn desescapar(t: &str) -> String {
    let mut r = String::with_capacity(t.len());
    let mut resto = t;
    while let Some(i) = resto.find('&') {
        r.push_str(&resto[..i]);
        let tras = &resto[i..];
        let Some(fin) = tras.find(';') else {
            r.push_str(tras);
            return r;
        };
        let ent = &tras[1..fin];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16)
                .ok()
                .and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                r.push(c);
                resto = &tras[fin + 1..];
            }
            None => {
                r.push('&');
                resto = &tras[1..];
            }
        }
    }
    r.push_str(resto);
    r
}

/// El valor de un atributo dentro de una etiqueta de apertura.
fn atributo<'a>(etiqueta: &'a str, nombre: &str) -> Option<&'a str> {
    let mut desde = 0;
    while let Some(i) = etiqueta[desde..].find(nombre) {
        let i = desde + i;
        let antes_ok = i == 0
            || etiqueta[..i]
                .chars()
                .last()
                .is_some_and(char::is_whitespace);
        let tras = &etiqueta[i + nombre.len()..];
        if antes_ok && let Some(t) = tras.strip_prefix("=\"") {
            return t.find('"').map(|f| &t[..f]);
        }
        desde = i + nombre.len();
    }
    None
}

/// Donde empieza la proxima etiqueta `<nombre` de verdad (no `<nombreX`).
fn buscar_etiqueta(xml: &str, desde: usize, nombre: &str) -> Option<usize> {
    let mut d = desde;
    let abre = format!("<{nombre}");
    while let Some(i) = xml[d..].find(&abre) {
        let i = d + i;
        let sig = xml[i + abre.len()..].chars().next();
        if matches!(sig, Some(' ' | '>' | '/' | '\t' | '\n' | '\r')) {
            return Some(i);
        }
        d = i + abre.len();
    }
    None
}

/// Un elemento `<nombre …>…</nombre>` o `<nombre …/>` que empieza en `i`:
/// donde acaba la apertura, donde acaba todo y si se cierra solo.
fn elemento(xml: &str, i: usize, nombre: &str) -> Option<(usize, usize, bool)> {
    let fin_abre = i + xml[i..].find('>')? + 1;
    if xml[..fin_abre].ends_with("/>") {
        return Some((fin_abre, fin_abre, true));
    }
    let cierre = format!("</{nombre}>");
    let fin = fin_abre + xml[fin_abre..].find(&cierre)? + cierre.len();
    Some((fin_abre, fin, false))
}

// ------------------------------------------------------------------ ZIP

/// Lee las entradas de un ZIP: (nombre, bytes).
fn leer_zip(ruta: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let f = std::fs::File::open(ruta).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("no es un ZIP válido: {e}"))?;
    let mut v = Vec::new();
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let mut b = Vec::new();
        e.read_to_end(&mut b).map_err(|e| e.to_string())?;
        v.push((e.name().to_string(), b));
    }
    Ok(v)
}

fn escribir_zip(ruta: &Path, entradas: &[(String, Vec<u8>)]) -> Result<(), String> {
    let f = std::fs::File::create(ruta).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let o = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (n, b) in entradas {
        z.start_file(n.as_str(), o).map_err(|e| e.to_string())?;
        z.write_all(b).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn texto_de(entradas: &[(String, Vec<u8>)], nombre: &str) -> Option<String> {
    entradas
        .iter()
        .find(|(n, _)| n == nombre)
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
}

fn poner_entrada(entradas: &mut [(String, Vec<u8>)], nombre: &str, t: String) {
    if let Some(e) = entradas.iter_mut().find(|(n, _)| n == nombre) {
        e.1 = t.into_bytes();
    }
}

// ------------------------------------------------------------------ XLSX

/// Las hojas del libro: (nombre, ruta dentro del ZIP), en orden.
fn hojas_del_libro(entradas: &[(String, Vec<u8>)]) -> Result<Vec<(String, String)>, String> {
    let libro = texto_de(entradas, "xl/workbook.xml").ok_or("al Excel le falta el libro")?;
    let rels = texto_de(entradas, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let mut v = Vec::new();
    let mut d = 0;
    while let Some(i) = buscar_etiqueta(&libro, d, "sheet") {
        let fin = i + libro[i..].find('>').ok_or("libro roto")? + 1;
        let etiqueta = &libro[i..fin];
        d = fin;
        let nombre = desescapar(atributo(etiqueta, "name").unwrap_or(""));
        let Some(id) = atributo(etiqueta, "r:id") else {
            continue;
        };
        // Su destino en las relaciones.
        let mut dr = 0;
        while let Some(j) = buscar_etiqueta(&rels, dr, "Relationship") {
            let fj = j + rels[j..].find('>').unwrap_or(0) + 1;
            let r = &rels[j..fj];
            dr = fj;
            if atributo(r, "Id") == Some(id)
                && let Some(t) = atributo(r, "Target")
            {
                let ruta = match t.strip_prefix('/') {
                    Some(abs) => abs.to_string(),
                    None => format!("xl/{t}"),
                };
                v.push((nombre.clone(), ruta));
                break;
            }
        }
    }
    if v.is_empty() {
        return Err("el Excel no tiene hojas".into());
    }
    Ok(v)
}

/// El texto que se ve de una celda (para decir que habia): su valor en
/// linea, o el numero, o el indice del texto compartido.
fn valor_visto(celda: &str, compartidos: &[String]) -> String {
    let abre_fin = celda.find('>').unwrap_or(celda.len());
    let etiqueta = &celda[..abre_fin];
    let tipo = atributo(etiqueta, "t").unwrap_or("");
    let interior = |nombre: &str| -> Option<String> {
        let i = buscar_etiqueta(celda, 0, nombre)?;
        let (fa, f, solo) = elemento(celda, i, nombre)?;
        if solo {
            return Some(String::new());
        }
        Some(celda[fa..f - nombre.len() - 3].to_string())
    };
    match tipo {
        "s" => interior("v")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .and_then(|n| compartidos.get(n).cloned())
            .unwrap_or_default(),
        "inlineStr" => {
            // Todos los <t> de dentro.
            let mut r = String::new();
            let mut d = 0;
            while let Some(i) = buscar_etiqueta(celda, d, "t") {
                let Some((fa, f, solo)) = elemento(celda, i, "t") else {
                    break;
                };
                if !solo {
                    r.push_str(&desescapar(&celda[fa..f - 4]));
                }
                d = f;
            }
            r
        }
        _ => interior("v").map(|v| desescapar(&v)).unwrap_or_default(),
    }
}

/// Los textos compartidos del libro, en orden.
fn compartidos(entradas: &[(String, Vec<u8>)]) -> Vec<String> {
    let Some(x) = texto_de(entradas, "xl/sharedStrings.xml") else {
        return Vec::new();
    };
    let mut v = Vec::new();
    let mut d = 0;
    while let Some(i) = buscar_etiqueta(&x, d, "si") {
        let Some((fa, f, solo)) = elemento(&x, i, "si") else {
            break;
        };
        d = f;
        if solo {
            v.push(String::new());
            continue;
        }
        let dentro = &x[fa..f - 5];
        let mut t = String::new();
        let mut dd = 0;
        while let Some(j) = buscar_etiqueta(dentro, dd, "t") {
            let Some((ja, jf, js)) = elemento(dentro, j, "t") else {
                break;
            };
            if !js {
                t.push_str(&desescapar(&dentro[ja..jf - 4]));
            }
            dd = jf;
        }
        v.push(t);
    }
    v
}

/// La celda nueva: numero si lo es; texto en linea si no (lo que empieza
/// por «=» tambien: no se escriben formulas); vacia con el valor vacio.
fn celda_nueva(r: &str, estilo: Option<&str>, valor: &str) -> String {
    let s = estilo.map(|s| format!(" s=\"{s}\"")).unwrap_or_default();
    let v = valor.trim();
    if v.is_empty() {
        return format!("<c r=\"{r}\"{s}/>");
    }
    let numero = !v.starts_with('+')
        && !(v.len() > 1 && v.starts_with('0') && !v.starts_with("0."))
        && v.parse::<f64>().is_ok_and(f64::is_finite);
    if numero {
        format!("<c r=\"{r}\"{s}><v>{v}</v></c>")
    } else {
        format!(
            "<c r=\"{r}\"{s} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            escapar(valor)
        )
    }
}

/// **Pone una celda** en el XML de una hoja; devuelve el nuevo y lo que
/// habia.
fn poner_celda(
    hoja: &str,
    celda: &str,
    valor: &str,
    compartidos: &[String],
) -> Result<(String, String), String> {
    let (col, fila) = columna_y_fila(celda).ok_or_else(|| format!("«{celda}» no es una celda"))?;
    let r = format!("{}{}", nombre_columna(col), fila + 1);
    let datos_i = buscar_etiqueta(hoja, 0, "sheetData").ok_or("la hoja no tiene datos")?;
    let (datos_a, datos_f, datos_solo) = elemento(hoja, datos_i, "sheetData").ok_or("hoja rota")?;
    let mut x = hoja.to_string();
    if datos_solo {
        // `<sheetData/>`: se abre.
        let nueva = format!(
            "<sheetData><row r=\"{}\">{}</row></sheetData>",
            fila + 1,
            celda_nueva(&r, None, valor)
        );
        x.replace_range(datos_i..datos_f, &nueva);
        return Ok((x, String::new()));
    }
    let fin_datos = datos_f - "</sheetData>".len();
    // La fila: la suya o donde va.
    let mut d = datos_a;
    let mut donde_fila = fin_datos;
    while let Some(i) = buscar_etiqueta(&x, d, "row") {
        if i >= fin_datos {
            break;
        }
        let (fa, f, solo) = elemento(&x, i, "row").ok_or("fila rota")?;
        let n: usize = atributo(&x[i..fa], "r")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        if n == fila + 1 {
            if solo {
                let abre = x[i..fa - 2].trim_end().to_string();
                let nueva = format!("{abre}>{}</row>", celda_nueva(&r, None, valor));
                x.replace_range(i..f, &nueva);
                return Ok((x, String::new()));
            }
            // La celda dentro de la fila.
            let fin_fila = f - "</row>".len();
            let mut dc = fa;
            let mut donde_celda = fin_fila;
            while let Some(j) = buscar_etiqueta(&x, dc, "c") {
                if j >= fin_fila {
                    break;
                }
                let (ja, jf, _) = elemento(&x, j, "c").ok_or("celda rota")?;
                let cr = atributo(&x[j..ja], "r").unwrap_or("");
                match columna_y_fila(cr) {
                    Some((c2, _)) if c2 == col => {
                        let vieja = x[j..jf].to_string();
                        let antes = valor_visto(&vieja, compartidos);
                        let estilo = atributo(&x[j..ja], "s").map(str::to_string);
                        x.replace_range(j..jf, &celda_nueva(&r, estilo.as_deref(), valor));
                        return Ok((x, antes));
                    }
                    Some((c2, _)) if c2 > col => {
                        donde_celda = j;
                        break;
                    }
                    _ => {}
                }
                dc = jf;
            }
            x.insert_str(donde_celda, &celda_nueva(&r, None, valor));
            return Ok((x, String::new()));
        }
        if n > fila + 1 {
            donde_fila = i;
            break;
        }
        d = f;
    }
    let nueva = format!(
        "<row r=\"{}\">{}</row>",
        fila + 1,
        celda_nueva(&r, None, valor)
    );
    x.insert_str(donde_fila, &nueva);
    Ok((x, String::new()))
}

/// Quita la cadena de calculo (se rehace sola al abrirlo; con una formula
/// cambiada por un valor, Excel avisaria de un libro roto).
fn sin_cadena_de_calculo(entradas: &mut Vec<(String, Vec<u8>)>) {
    entradas.retain(|(n, _)| n != "xl/calcChain.xml");
    for nombre in ["[Content_Types].xml", "xl/_rels/workbook.xml.rels"] {
        let Some(t) = texto_de(entradas, nombre) else {
            continue;
        };
        let etiqueta = if nombre.starts_with('[') {
            "Override"
        } else {
            "Relationship"
        };
        let mut x = t.clone();
        let mut d = 0;
        while let Some(i) = buscar_etiqueta(&x, d, etiqueta) {
            let Some((_, f, _)) = elemento(&x, i, etiqueta) else {
                break;
            };
            if x[i..f].contains("calcChain") {
                x.replace_range(i..f, "");
                d = i;
            } else {
                d = f;
            }
        }
        if x != t {
            poner_entrada(entradas, nombre, x);
        }
    }
}

fn xlsx(original: &Path, copia: &Path, celdas: &[&Cambio]) -> Result<Vec<String>, String> {
    let mut entradas = leer_zip(original)?;
    let hojas = hojas_del_libro(&entradas)?;
    let textos = compartidos(&entradas);
    let mut dichos = Vec::new();
    for c in celdas {
        let Cambio::Celda { hoja, celda, valor } = c else {
            continue;
        };
        let (nombre, ruta) = match hoja {
            Some(h) => hojas
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(h))
                .ok_or_else(|| {
                    format!(
                        "no hay ninguna hoja «{h}» (hay: {})",
                        hojas
                            .iter()
                            .map(|(n, _)| n.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })?,
            None => &hojas[0],
        };
        let x = texto_de(&entradas, ruta).ok_or_else(|| format!("falta la hoja «{nombre}»"))?;
        let (nuevo, antes) = poner_celda(&x, celda, valor, &textos)?;
        if antes != *valor {
            let donde = if hojas.len() > 1 {
                format!("{nombre}!{celda}")
            } else {
                celda.clone()
            };
            dichos.push(format!("{donde}: {}", antes_despues(&antes, valor)));
        }
        poner_entrada(&mut entradas, ruta, nuevo);
    }
    sin_cadena_de_calculo(&mut entradas);
    escribir_zip(copia, &entradas)?;
    Ok(dichos)
}

// ------------------------------------------------------------------ DOCX

/// Un `<w:t>` del documento: donde esta su texto, la etiqueta de apertura y
/// de que parrafo es.
struct Trozo {
    abre: (usize, usize),
    texto: (usize, usize),
    parrafo: usize,
    letras: String,
}

fn trozos_docx(xml: &str) -> Vec<Trozo> {
    let mut v = Vec::new();
    let mut parrafo = 0;
    let mut d = 0;
    loop {
        let t = buscar_etiqueta(xml, d, "w:t");
        let p = xml[d..].find("</w:p>").map(|i| d + i);
        match (t, p) {
            (Some(t), Some(p)) if p < t => {
                parrafo += 1;
                d = p + 6;
            }
            (Some(t), _) => {
                let Some((fa, f, solo)) = elemento(xml, t, "w:t") else {
                    break;
                };
                if !solo {
                    let fin_texto = f - "</w:t>".len();
                    v.push(Trozo {
                        abre: (t, fa),
                        texto: (fa, fin_texto),
                        parrafo,
                        letras: desescapar(&xml[fa..fin_texto]),
                    });
                }
                d = f;
            }
            (None, _) => break,
        }
    }
    v
}

/// **Un reemplazo dentro de un parrafo de Word**: lo que cambia va en el
/// primer trozo tocado; los de en medio se vacian; lo de fuera, igual.
fn reemplazar_docx(xml: &str, buscar: &str, poner: &str) -> Result<String, String> {
    let trozos = trozos_docx(xml);
    let mut i = 0;
    while i < trozos.len() {
        let p = trozos[i].parrafo;
        let mut j = i;
        while j < trozos.len() && trozos[j].parrafo == p {
            j += 1;
        }
        let del_parrafo = &trozos[i..j];
        let junto: String = del_parrafo.iter().map(|t| t.letras.as_str()).collect();
        if let Some(desde) = junto.find(buscar) {
            let hasta = desde + buscar.len();
            // Lo nuevo de cada trozo tocado.
            let mut cambios: Vec<(usize, String)> = Vec::new();
            let mut ini = 0;
            let mut puesto = false;
            for (k, t) in del_parrafo.iter().enumerate() {
                let fin = ini + t.letras.len();
                if fin > desde && ini < hasta {
                    let mut n = String::new();
                    if desde > ini {
                        n.push_str(&t.letras[..desde - ini]);
                    }
                    if !puesto {
                        n.push_str(poner);
                        puesto = true;
                    }
                    if hasta < fin {
                        n.push_str(&t.letras[hasta.max(ini) - ini..]);
                    }
                    cambios.push((k, n));
                }
                ini = fin;
            }
            let mut x = xml.to_string();
            for (k, n) in cambios.into_iter().rev() {
                let t = &del_parrafo[k];
                x.replace_range(t.texto.0..t.texto.1, &escapar(&n));
                let abre = &xml[t.abre.0..t.abre.1];
                if !abre.contains("xml:space") {
                    x.replace_range(t.abre.0..t.abre.1, "<w:t xml:space=\"preserve\">");
                }
            }
            return Ok(x);
        }
        i = j;
    }
    Err(format!(
        "no está «{}» en el Word (cópialo tal cual, de un solo párrafo)",
        recortar(buscar, 80)
    ))
}

fn docx(original: &Path, copia: &Path, cambios: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let mut entradas = leer_zip(original)?;
    let mut xml =
        texto_de(&entradas, "word/document.xml").ok_or("al Word le falta el documento")?;
    let mut dichos = Vec::new();
    for (buscar, poner) in cambios {
        if buscar.is_empty() {
            continue;
        }
        xml = reemplazar_docx(&xml, buscar, poner)?;
        dichos.push(antes_despues(buscar, poner));
    }
    poner_entrada(&mut entradas, "word/document.xml", xml);
    escribir_zip(copia, &entradas)?;
    Ok(dichos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tmp(nombre: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-propuesta-{}-{}",
            std::process::id(),
            nombre
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn los_cambios_se_leen_de_renglones() {
        let v = leer_cambios(&[
            "B3 = 150".into(),
            "'Hoja 2'!c4 = Pagado".into(),
            "precio viejo => precio nuevo".into(),
            "esto no es nada".into(),
            "ZZZZ9 = x".into(),
        ]);
        assert_eq!(
            v,
            vec![
                Cambio::Celda {
                    hoja: None,
                    celda: "B3".into(),
                    valor: "150".into()
                },
                Cambio::Celda {
                    hoja: Some("Hoja 2".into()),
                    celda: "C4".into(),
                    valor: "Pagado".into()
                },
                Cambio::Texto {
                    buscar: "precio viejo".into(),
                    poner: "precio nuevo".into()
                },
            ]
        );
        assert_eq!(columna_y_fila("AA10"), Some((26, 9)));
        assert_eq!(nombre_columna(26), "AA");
        assert_eq!(
            nombre_revisado("Presupuesto.xlsx"),
            "Presupuesto (revisado).xlsx"
        );
    }

    #[test]
    fn un_texto_cambia_lo_que_esta_y_dice_lo_que_falta() {
        let (t, d) = texto("Hola mundo.\nAdiós.", &[("mundo", "Juliaca")]).unwrap();
        assert_eq!(t, "Hola Juliaca.\nAdiós.");
        assert_eq!(d, vec!["«mundo» → «Juliaca»"]);
        assert!(
            texto("Hola", &[("chau", "x")])
                .unwrap_err()
                .contains("no está")
        );
    }

    #[test]
    fn un_csv_con_comillas_y_filas_nuevas() {
        let c = [
            Cambio::Celda {
                hoja: None,
                celda: "B2".into(),
                valor: "150".into(),
            },
            Cambio::Celda {
                hoja: None,
                celda: "C4".into(),
                valor: "con; punto y coma".into(),
            },
        ];
        let refs: Vec<&Cambio> = c.iter().collect();
        let t = "Calle;Costo\n\"Jr. Antisuyo\";120\n";
        assert_eq!(separador_de(t), ';');
        let (n, d) = csv(t, ';', &refs).unwrap();
        assert_eq!(
            n,
            "Calle;Costo\nJr. Antisuyo;150\n\n;;\"con; punto y coma\"\n"
        );
        assert_eq!(d[0], "B2: «120» → «150»");
    }

    fn zip_de(ruta: &Path, entradas: &[(&str, &str)]) {
        let v: Vec<(String, Vec<u8>)> = entradas
            .iter()
            .map(|(n, t)| (n.to_string(), t.as_bytes().to_vec()))
            .collect();
        escribir_zip(ruta, &v).unwrap();
    }

    #[test]
    fn un_excel_cambia_su_celda_conserva_el_estilo_y_el_original() {
        let d = tmp("xlsx");
        let orig = d.join("Presupuesto.xlsx");
        zip_de(
            &orig,
            &[
                (
                    "[Content_Types].xml",
                    r#"<Types><Override PartName="/xl/calcChain.xml" ContentType="x"/><Override PartName="/xl/workbook.xml" ContentType="y"/></Types>"#,
                ),
                (
                    "xl/workbook.xml",
                    r#"<workbook><sheets><sheet name="Costos" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId9" Target="calcChain.xml"/></Relationships>"#,
                ),
                (
                    "xl/sharedStrings.xml",
                    r#"<sst><si><t>Calle</t></si></sst>"#,
                ),
                ("xl/calcChain.xml", r#"<calcChain/>"#),
                (
                    "xl/worksheets/sheet1.xml",
                    r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" s="3"><v>120</v></c></row><row r="5"><c r="A5"><v>1</v></c></row></sheetData></worksheet>"#,
                ),
            ],
        );
        let copia = d.join("copia.xlsx");
        let c = leer_cambios(&[
            "B1 = 150".into(),
            "A3 = Jr. <Antisuyo>".into(),
            "C1 = =SUMA(A1)".into(),
        ]);
        let dichos = proponer(&orig, "Presupuesto.xlsx", &c, &copia).unwrap();
        assert_eq!(dichos[0], "B1: «120» → «150»");
        assert_eq!(dichos.len(), 3);
        let e = leer_zip(&copia).unwrap();
        let hoja = texto_de(&e, "xl/worksheets/sheet1.xml").unwrap();
        assert!(hoja.contains(r#"<c r="B1" s="3"><v>150</v></c>"#), "{hoja}");
        assert!(hoja.contains(r#"<row r="3"><c r="A3" t="inlineStr"><is><t xml:space="preserve">Jr. &lt;Antisuyo&gt;</t></is></c></row><row r="5">"#), "{hoja}");
        // La formula, como texto, detras de B1.
        assert!(
            hoja.contains(
                r#"<v>150</v></c><c r="C1" t="inlineStr"><is><t xml:space="preserve">=SUMA(A1)</t>"#
            ),
            "{hoja}"
        );
        assert!(texto_de(&e, "xl/calcChain.xml").is_none());
        assert!(
            !texto_de(&e, "[Content_Types].xml")
                .unwrap()
                .contains("calcChain")
        );
        assert!(
            !texto_de(&e, "xl/_rels/workbook.xml.rels")
                .unwrap()
                .contains("calcChain")
        );
        // El original, intacto.
        let o = leer_zip(&orig).unwrap();
        assert!(
            texto_de(&o, "xl/worksheets/sheet1.xml")
                .unwrap()
                .contains("<v>120</v>")
        );
        assert!(
            proponer(
                &orig,
                "Presupuesto.xlsx",
                &leer_cambios(&["Otra!A1 = 1".into()]),
                &copia
            )
            .unwrap_err()
            .contains("Costos")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_word_cambia_dentro_del_parrafo_sin_tocar_el_formato_de_fuera() {
        let d = tmp("docx");
        let orig = d.join("Informe.docx");
        zip_de(
            &orig,
            &[(
                "word/document.xml",
                r#"<w:document><w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>El costo es </w:t></w:r><w:r><w:t>120 so</w:t></w:r><w:r><w:t xml:space="preserve">les en total.</w:t></w:r></w:p><w:p><w:r><w:t>Otro párrafo &amp; más</w:t></w:r></w:p></w:body></w:document>"#,
            )],
        );
        let copia = d.join("copia.docx");
        let c = leer_cambios(&[
            "120 soles => 150 soles".into(),
            "párrafo & más => párrafo y más".into(),
        ]);
        let dichos = proponer(&orig, "Informe.docx", &c, &copia).unwrap();
        assert_eq!(dichos.len(), 2);
        let x = texto_de(&leer_zip(&copia).unwrap(), "word/document.xml").unwrap();
        assert!(
            x.contains(r#"<w:rPr><w:b/></w:rPr><w:t>El costo es </w:t>"#),
            "{x}"
        );
        assert!(
            x.contains(r#"<w:t xml:space="preserve">150 soles</w:t>"#),
            "{x}"
        );
        assert!(
            x.contains(r#"<w:t xml:space="preserve"> en total.</w:t>"#),
            "{x}"
        );
        assert!(x.contains("Otro párrafo y más"), "{x}");
        // Lo que cruza dos parrafos no se encuentra.
        let mal = leer_cambios(&["total. Otro => x".into()]);
        assert!(
            proponer(&orig, "Informe.docx", &mal, &copia)
                .unwrap_err()
                .contains("un solo párrafo")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lo_que_no_se_edita_lo_dice() {
        let d = tmp("dwg");
        let r = proponer(&d.join("x.dwg"), "Plano.dwg", &[], &d.join("c.dwg"));
        assert!(r.unwrap_err().contains("AutoCAD"));
        let _ = std::fs::remove_dir_all(&d);
    }
}

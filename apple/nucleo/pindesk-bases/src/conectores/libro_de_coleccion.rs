//! **Un `.xlsx` sencillo y fiel para exportar una coleccion**
//! (`excel/LibroDeColeccion.kt`, §8.4: «cabecera en negrita y fija; anchos
//! de columna; formatos de numero y fecha»). Una hoja por vista o una sola.
//!
//! Las cadenas van en linea (`t="inlineStr"`), que leen Excel, LibreOffice
//! y Google Sheets. La cabecera lleva negrita, relleno gris claro, panel
//! fijo (`ySplit=1`) y autofiltro. Como el resto del nucleo, sin
//! dependencias: el ZIP va sin comprimir (`stored`, con su CRC-32), como el
//! `.xlsx` de las tablas del chat (`pindesk-proyecto::tabla_xlsx`); el
//! escritor de libros antiguos (`pindesk-office-antiguos`) no fija paneles
//! ni pone autofiltro, y Android tambien los tiene aparte.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora};

#[derive(Clone, Debug, PartialEq)]
pub enum Celda {
    Texto(String),
    /// `formato`: codigo de Excel (`#,##0.00`, `0%`…); `None` = General.
    Numero(Decimal, Option<String>),
    /// Numero de serie de Excel (dias desde el 30-dic-1899) y su formato.
    Fecha(f64, String),
    Logico(bool),
    Vacia,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hoja {
    pub nombre: String,
    pub cabeceras: Vec<String>,
    pub filas: Vec<Vec<Celda>>,
    pub anchos: Option<Vec<f64>>,
}

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CABEZA: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// Dias entre el 30-dic-1899 y una fecha (y la fraccion de la hora).
pub fn serie(fecha: &Dia, hora: Option<&Hora>) -> f64 {
    let origen = Dia {
        anio: 1899,
        mes: 12,
        dia: 30,
    };
    let dias = origen.dias_hasta(fecha) as f64;
    dias + hora.map_or(0.0, |h| {
        f64::from(h.hora * 3600 + h.minuto * 60 + h.segundo) / 86400.0
    })
}

/// Las partes del libro (ruta y contenido), en orden.
pub fn partes(hojas: &[Hoja]) -> Vec<(String, String)> {
    let vacia = [Hoja {
        nombre: "Hoja1".into(),
        cabeceras: Vec::new(),
        filas: Vec::new(),
        anchos: None,
    }];
    let lista: &[Hoja] = if hojas.is_empty() { &vacia } else { hojas };
    let nombres = nombres_validos(&lista.iter().map(|h| h.nombre.clone()).collect::<Vec<_>>());
    let mut estilos = Estilos::default();
    let mut r = Vec::new();
    let mut s = String::from(CABEZA);
    s.push_str("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">");
    s.push_str("<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>");
    s.push_str("<Default Extension=\"xml\" ContentType=\"application/xml\"/>");
    s.push_str("<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>");
    s.push_str("<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>");
    for i in 0..lista.len() {
        let _ = write!(
            s,
            "<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
            i + 1
        );
    }
    s.push_str("</Types>");
    r.push(("[Content_Types].xml".to_string(), s));
    r.push((
        "_rels/.rels".to_string(),
        format!(
            "{CABEZA}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{NS_R}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
        ),
    ));
    let mut s = format!("{CABEZA}<workbook xmlns=\"{NS}\" xmlns:r=\"{NS_R}\"><sheets>");
    for (i, n) in nombres.iter().enumerate() {
        let _ = write!(
            s,
            "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
            xml(n),
            i + 1,
            i + 1
        );
    }
    s.push_str("</sheets></workbook>");
    r.push(("xl/workbook.xml".to_string(), s));
    let mut s = format!(
        "{CABEZA}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
    );
    for i in 0..lista.len() {
        let _ = write!(
            s,
            "<Relationship Id=\"rId{}\" Type=\"{NS_R}/worksheet\" Target=\"worksheets/sheet{}.xml\"/>",
            i + 1,
            i + 1
        );
    }
    let _ = write!(
        s,
        "<Relationship Id=\"rId{}\" Type=\"{NS_R}/styles\" Target=\"styles.xml\"/></Relationships>",
        lista.len() + 1
    );
    r.push(("xl/_rels/workbook.xml.rels".to_string(), s));
    for (i, h) in lista.iter().enumerate() {
        r.push((
            format!("xl/worksheets/sheet{}.xml", i + 1),
            hoja(h, i == 0, &mut estilos),
        ));
    }
    r.push(("xl/styles.xml".to_string(), estilos.escribir()));
    r
}

/// El libro en bytes (un ZIP sin comprimir).
pub fn escribir(hojas: &[Hoja]) -> Vec<u8> {
    zip_sin_comprimir(
        &partes(hojas)
            .iter()
            .map(|(n, c)| (n.as_str(), c.as_bytes()))
            .collect::<Vec<_>>(),
    )
}

fn hoja(h: &Hoja, activa: bool, estilos: &mut Estilos) -> String {
    let n = h.cabeceras.len();
    let mut w = String::from(CABEZA);
    let _ = write!(w, "<worksheet xmlns=\"{NS}\" xmlns:r=\"{NS_R}\">");
    let _ = write!(
        w,
        "<sheetViews><sheetView workbookViewId=\"0\"{}>",
        if activa { " tabSelected=\"1\"" } else { "" }
    );
    if n > 0 {
        w.push_str("<pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/><selection pane=\"bottomLeft\" activeCell=\"A2\" sqref=\"A2\"/>");
    }
    w.push_str("</sheetView></sheetViews><sheetFormatPr defaultRowHeight=\"15\"/>");
    if n > 0 {
        w.push_str("<cols>");
        for c in 0..n {
            let ancho = h
                .anchos
                .as_ref()
                .and_then(|a| a.get(c).copied())
                .unwrap_or(h.cabeceras[c].chars().count() as f64 + 4.0)
                .clamp(6.0, 80.0);
            let _ = write!(
                w,
                "<col min=\"{}\" max=\"{}\" width=\"{ancho:.2}\" customWidth=\"1\"/>",
                c + 1,
                c + 1
            );
        }
        w.push_str("</cols>");
    }
    w.push_str("<sheetData>");
    if n > 0 {
        w.push_str("<row r=\"1\">");
        for (c, s) in h.cabeceras.iter().enumerate() {
            let _ = write!(
                w,
                "<c r=\"{}1\" s=\"1\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                columna(c),
                xml(s)
            );
        }
        w.push_str("</row>");
    }
    let mut r = 1;
    let mut ultima = 1;
    for fila in &h.filas {
        r += 1;
        ultima = r;
        let _ = write!(w, "<row r=\"{r}\">");
        for (c, celda) in fila.iter().enumerate() {
            let rf = format!("{}{r}", columna(c));
            match celda {
                Celda::Texto(v) if !v.is_empty() => {
                    let s = if v.contains('\n') {
                        format!(" s=\"{}\"", Estilos::AJUSTAR)
                    } else {
                        String::new()
                    };
                    let _ = write!(
                        w,
                        "<c r=\"{rf}\" t=\"inlineStr\"{s}><is><t xml:space=\"preserve\">{}</t></is></c>",
                        xml(v)
                    );
                }
                Celda::Numero(v, f) => {
                    let s = f
                        .as_ref()
                        .map(|f| format!(" s=\"{}\"", estilos.indice(f)))
                        .unwrap_or_default();
                    let _ = write!(
                        w,
                        "<c r=\"{rf}\"{s}><v>{}</v></c>",
                        v.sin_ceros().texto_plano()
                    );
                }
                Celda::Fecha(serie, f) => {
                    let _ = write!(
                        w,
                        "<c r=\"{rf}\" s=\"{}\"><v>{}</v></c>",
                        estilos.indice(f),
                        num(*serie)
                    );
                }
                Celda::Logico(b) => {
                    let _ = write!(w, "<c r=\"{rf}\" t=\"b\"><v>{}</v></c>", u8::from(*b));
                }
                _ => {}
            }
        }
        w.push_str("</row>");
    }
    w.push_str("</sheetData>");
    if n > 0 {
        let _ = write!(w, "<autoFilter ref=\"A1:{}{ultima}\"/>", columna(n - 1));
    }
    w.push_str("<pageMargins left=\"0.7\" right=\"0.7\" top=\"0.75\" bottom=\"0.75\" header=\"0.3\" footer=\"0.3\"/>");
    w.push_str("</worksheet>");
    w
}

/// Estilos: 0 normal, 1 cabecera (negrita y relleno), 2 ajustar texto;
/// despues, uno por formato de numero.
#[derive(Default)]
struct Estilos {
    formatos: Vec<String>,
}

impl Estilos {
    const AJUSTAR: usize = 2;

    fn indice(&mut self, codigo: &str) -> usize {
        let i = match self.formatos.iter().position(|f| f == codigo) {
            Some(i) => i,
            None => {
                self.formatos.push(codigo.to_string());
                self.formatos.len() - 1
            }
        };
        3 + i
    }

    fn escribir(&self) -> String {
        let mut w = String::from(CABEZA);
        let _ = write!(w, "<styleSheet xmlns=\"{NS}\">");
        if !self.formatos.is_empty() {
            let _ = write!(w, "<numFmts count=\"{}\">", self.formatos.len());
            for (i, f) in self.formatos.iter().enumerate() {
                let _ = write!(
                    w,
                    "<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>",
                    164 + i,
                    xml(f)
                );
            }
            w.push_str("</numFmts>");
        }
        w.push_str("<fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font></fonts>");
        w.push_str("<fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill>");
        w.push_str("<fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFEDEFF2\"/><bgColor indexed=\"64\"/></patternFill></fill></fills>");
        w.push_str("<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>");
        w.push_str("<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>");
        let _ = write!(w, "<cellXfs count=\"{}\">", 3 + self.formatos.len());
        w.push_str("<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>");
        w.push_str("<xf numFmtId=\"0\" fontId=\"1\" fillId=\"2\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\"/>");
        w.push_str("<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyAlignment=\"1\"><alignment wrapText=\"1\" vertical=\"top\"/></xf>");
        for i in 0..self.formatos.len() {
            let _ = write!(
                w,
                "<xf numFmtId=\"{}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>",
                164 + i
            );
        }
        w.push_str("</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>");
        w
    }
}

/// Nombres de hoja validos: sin `[]:*?/\`, 31 caracteres como mucho, sin
/// repetir.
pub fn nombres_validos(nombres: &[String]) -> Vec<String> {
    let mut vistos = HashSet::new();
    nombres
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let limpio: String = n
                .chars()
                .map(|c| if "[]:*?/\\".contains(c) { ' ' } else { c })
                .collect();
            let limpio = limpio.trim().trim_matches('\'');
            let mut s: String = if limpio.is_empty() {
                format!("Hoja{}", i + 1)
            } else {
                limpio.to_string()
            };
            s = s.chars().take(31).collect();
            let mut k = 2;
            while !vistos.insert(s.to_lowercase()) {
                let suf = format!(" ({k})");
                s = s.chars().take(31 - suf.len()).collect::<String>() + &suf;
                k += 1;
            }
            s
        })
        .collect()
}

pub fn columna(c: usize) -> String {
    let mut n = c + 1;
    let mut v = Vec::new();
    while n > 0 {
        let r = (n - 1) % 26;
        v.push((b'A' + r as u8) as char);
        n = (n - 1) / 26;
    }
    v.iter().rev().collect()
}

fn num(d: f64) -> String {
    if d == d.floor() && d.abs() < 1e15 {
        return (d as i64).to_string();
    }
    Decimal::leer(&format!("{d:.14e}"))
        .map(|x| x.sin_ceros().texto_plano())
        .unwrap_or_else(|| d.to_string())
}

fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(ch),
            c if c < ' ' || c == '\u{fffe}' || c == '\u{ffff}' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

// ─────────────── ZIP sin comprimir ───────────────

fn crc32(datos: &[u8]) -> u32 {
    let mut tabla = [0u32; 256];
    for (i, t) in tabla.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *t = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in datos {
        c = tabla[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// Un ZIP con las partes sin comprimir (metodo 0). Basta para un libro de
/// exportar; los de mas de 4 GB no caben (ZIP64), como en el movil.
fn zip_sin_comprimir(partes: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for (nombre, datos) in partes {
        let crc = crc32(datos);
        let tam = datos.len() as u32;
        let desde = out.len() as u32;
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, 20);
        le16(&mut out, 0x0800);
        le16(&mut out, 0);
        le16(&mut out, 0);
        le16(&mut out, 0x21);
        le32(&mut out, crc);
        le32(&mut out, tam);
        le32(&mut out, tam);
        le16(&mut out, nombre.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(nombre.as_bytes());
        out.extend_from_slice(datos);
        le32(&mut central, 0x0201_4b50);
        le16(&mut central, 20);
        le16(&mut central, 20);
        le16(&mut central, 0x0800);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0x21);
        le32(&mut central, crc);
        le32(&mut central, tam);
        le32(&mut central, tam);
        le16(&mut central, nombre.len() as u16);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le32(&mut central, 0);
        le32(&mut central, desde);
        central.extend_from_slice(nombre.as_bytes());
    }
    let inicio = out.len() as u32;
    let largo = central.len() as u32;
    out.extend_from_slice(&central);
    le32(&mut out, 0x0605_4b50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, partes.len() as u16);
    le16(&mut out, partes.len() as u16);
    le32(&mut out, largo);
    le32(&mut out, inicio);
    le16(&mut out, 0);
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn columnas_nombres_y_crc() {
        assert_eq!(columna(0), "A");
        assert_eq!(columna(27), "AB");
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let n = nombres_validos(&["a/b".into(), "A B".into(), "".into()]);
        assert_eq!(n, vec!["a b", "A B (2)", "Hoja3"]);
        let d = Dia::nuevo(2026, 12, 8).unwrap();
        assert_eq!(serie(&d, None), 46364.0);
    }
}

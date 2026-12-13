//! **Un [`LibroPlano`] como `.xlsx`** (Android `EscritorXlsx.kt`): lo que lee
//! el visor de hojas. Varias hojas, celdas con su valor (las formulas con el
//! ultimo que se guardo y su texto en `<f>`), formatos de numero (fechas,
//! porcentajes, monedas), letra, relleno, bordes finos, alineacion y ajuste,
//! anchos de columna, altos de fila, celdas unidas y lo oculto. Se escribe
//! hoja a hoja, por trozos: un libro grande no monta el XML entero en
//! memoria. `tema`: el `theme1.xml` del original, si lo trae (el `.xlsb`),
//! para que sus colores del tema salgan iguales.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Seek, Write};

use super::{CeldaDeHoja, ColorDeHoja, EstiloDeHoja, HojaPlana, Letra, LibroPlano, Valor, num};
use crate::zipeo::Escritor;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CABEZA: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
/// Lo que se junta antes de pasarlo al ZIP.
const TROZO: usize = 256 * 1024;

pub(crate) fn escribir<W: Write + Seek>(
    libro: &LibroPlano,
    salida: W,
    tema: Option<&[u8]>,
) -> std::io::Result<()> {
    let vacia = [HojaPlana {
        nombre: "Hoja1".into(),
        ..Default::default()
    }];
    let hojas: &[HojaPlana] = if libro.hojas.is_empty() {
        &vacia
    } else {
        &libro.hojas
    };
    let nombres = nombres_validos(&hojas.iter().map(|h| h.nombre.clone()).collect::<Vec<_>>());
    let mut estilos = Estilos::nuevo(&libro.letra_por_defecto);
    // Primero los estilos de todas las celdas (el indice va en cada `<c s="…">`).
    let indices: Vec<Vec<usize>> = hojas
        .iter()
        .map(|h| h.celdas.iter().map(|c| estilos.indice(&c.estilo)).collect())
        .collect();
    let mut z = Escritor::nuevo(salida);
    let mut s = String::from(CABEZA);
    s.push_str("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>");
    if tema.is_some() {
        s.push_str("<Override PartName=\"/xl/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>");
    }
    for i in 0..hojas.len() {
        let _ = write!(
            s,
            "<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
            i + 1
        );
    }
    s.push_str("</Types>");
    z.poner("[Content_Types].xml", s.as_bytes())?;
    z.poner(
        "_rels/.rels",
        format!(
            "{CABEZA}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{NS_R}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
        )
        .as_bytes(),
    )?;
    let activa = hojas.iter().position(|h| !h.oculta).unwrap_or(0);
    let mut s = format!("{CABEZA}<workbook xmlns=\"{NS}\" xmlns:r=\"{NS_R}\">");
    if libro.de1904 {
        s.push_str("<workbookPr date1904=\"1\"/>");
    }
    let _ = write!(
        s,
        "<bookViews><workbookView activeTab=\"{activa}\"/></bookViews><sheets>"
    );
    for (i, h) in hojas.iter().enumerate() {
        let estado = if h.oculta && i != activa {
            " state=\"hidden\""
        } else {
            ""
        };
        let _ = write!(
            s,
            "<sheet name=\"{}\" sheetId=\"{n}\"{estado} r:id=\"rId{n}\"/>",
            xml(&nombres[i]),
            n = i + 1
        );
    }
    s.push_str("</sheets></workbook>");
    z.poner("xl/workbook.xml", s.as_bytes())?;
    let mut s = format!(
        "{CABEZA}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
    );
    for i in 0..hojas.len() {
        let _ = write!(
            s,
            "<Relationship Id=\"rId{n}\" Type=\"{NS_R}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>",
            n = i + 1
        );
    }
    let _ = write!(
        s,
        "<Relationship Id=\"rId{}\" Type=\"{NS_R}/styles\" Target=\"styles.xml\"/>",
        hojas.len() + 1
    );
    if tema.is_some() {
        let _ = write!(
            s,
            "<Relationship Id=\"rId{}\" Type=\"{NS_R}/theme\" Target=\"theme/theme1.xml\"/>",
            hojas.len() + 2
        );
    }
    s.push_str("</Relationships>");
    z.poner("xl/_rels/workbook.xml.rels", s.as_bytes())?;
    if let Some(t) = tema {
        z.poner("xl/theme/theme1.xml", t)?;
    }
    for (i, h) in hojas.iter().enumerate() {
        z.empezar(&format!("xl/worksheets/sheet{}.xml", i + 1))?;
        hoja(h, &indices[i], i == activa, &mut z)?;
    }
    z.poner("xl/styles.xml", estilos.escribir().as_bytes())?;
    z.terminar()?;
    Ok(())
}

fn hoja<W: Write + Seek>(
    h: &HojaPlana,
    estilos: &[usize],
    activa: bool,
    z: &mut Escritor<W>,
) -> std::io::Result<()> {
    let mut w = format!("{CABEZA}<worksheet xmlns=\"{NS}\" xmlns:r=\"{NS_R}\">");
    let mut orden: Vec<usize> = (0..h.celdas.len()).collect();
    orden.sort_by_key(|&i| (h.celdas[i].fila, h.celdas[i].col));
    if let Some(&ultima) = orden.last() {
        let max_col = h.celdas.iter().map(|c| c.col).max().unwrap_or(0);
        let _ = write!(
            w,
            "<dimension ref=\"A1:{}{}\"/>",
            columna(max_col),
            h.celdas[ultima].fila + 1
        );
    }
    let _ = write!(
        w,
        "<sheetViews><sheetView workbookViewId=\"0\"{}/></sheetViews>",
        if activa { " tabSelected=\"1\"" } else { "" }
    );
    w.push_str("<sheetFormatPr defaultRowHeight=\"15\"");
    if let Some(a) = h.ancho_por_defecto {
        let _ = write!(w, " defaultColWidth=\"{}\"", num(a));
    }
    w.push_str("/>");
    let columnas: BTreeSet<u32> = h.anchos.keys().chain(h.ocultas.iter()).copied().collect();
    if !columnas.is_empty() {
        w.push_str("<cols>");
        for c in columnas.into_iter().filter(|&c| c < 16384) {
            let ancho = h
                .anchos
                .get(&c)
                .copied()
                .or(h.ancho_por_defecto)
                .unwrap_or(8.43);
            let _ = write!(
                w,
                "<col min=\"{n}\" max=\"{n}\" width=\"{}\" customWidth=\"1\"{}/>",
                num(ancho),
                if h.ocultas.contains(&c) {
                    " hidden=\"1\""
                } else {
                    ""
                },
                n = c + 1
            );
        }
        w.push_str("</cols>");
    }
    w.push_str("<sheetData>");
    // Las filas con alto propio u ocultas pero sin celdas tambien se escriben.
    let sueltas: Vec<u32> = h
        .altos
        .keys()
        .chain(h.filas_ocultas.iter())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut si = 0usize;
    let abrir_fila = |w: &mut String, f: u32| {
        let _ = write!(w, "<row r=\"{}\"", f + 1);
        if let Some(a) = h.altos.get(&f) {
            let _ = write!(w, " ht=\"{}\" customHeight=\"1\"", num(*a));
        }
        if h.filas_ocultas.contains(&f) {
            w.push_str(" hidden=\"1\"");
        }
        w.push('>');
    };
    let mut k = 0usize;
    loop {
        let fila = orden.get(k).map(|&i| h.celdas[i].fila);
        let suelta = sueltas.get(si).copied();
        let fila = match (fila, suelta) {
            (None, None) => break,
            (f, Some(s)) if f.is_none_or(|f| s < f) => {
                abrir_fila(&mut w, s);
                w.push_str("</row>");
                si += 1;
                continue;
            }
            (Some(f), s) => {
                if s == Some(f) {
                    si += 1;
                }
                f
            }
            (None, Some(_)) => unreachable!("cubierto arriba"),
        };
        if fila >= 1_048_576 {
            break;
        }
        abrir_fila(&mut w, fila);
        let mut ultima_col: Option<u32> = None;
        while let Some(&i) = orden.get(k) {
            let c = &h.celdas[i];
            if c.fila != fila {
                break;
            }
            k += 1;
            if Some(c.col) == ultima_col || c.col >= 16384 {
                continue;
            }
            ultima_col = Some(c.col);
            celda(c, estilos[i], &mut w);
        }
        w.push_str("</row>");
        if w.len() > TROZO {
            z.escribir(&w)?;
            w.clear();
        }
    }
    w.push_str("</sheetData>");
    let unidas: Vec<_> = h
        .unidas
        .iter()
        .filter(|u| {
            u.fila1 >= u.fila0 && u.col1 >= u.col0 && (u.fila1 > u.fila0 || u.col1 > u.col0)
        })
        .collect();
    if !unidas.is_empty() {
        let _ = write!(w, "<mergeCells count=\"{}\">", unidas.len());
        for u in unidas {
            let _ = write!(
                w,
                "<mergeCell ref=\"{}{}:{}{}\"/>",
                columna(u.col0),
                u.fila0 + 1,
                columna(u.col1),
                u.fila1 + 1
            );
        }
        w.push_str("</mergeCells>");
    }
    w.push_str("</worksheet>");
    z.escribir(&w)
}

fn celda(c: &CeldaDeHoja, s: usize, w: &mut String) {
    let r = format!("{}{}", columna(c.col), c.fila + 1);
    let est = if s != 0 {
        format!(" s=\"{s}\"")
    } else {
        String::new()
    };
    let f = match c.formula.as_deref().filter(|f| !f.trim().is_empty()) {
        Some(f) => format!("<f>{}</f>", xml(f.strip_prefix('=').unwrap_or(f))),
        None => String::new(),
    };
    let _ = match &c.valor {
        Valor::Numero(v) if v.is_finite() => {
            write!(w, "<c r=\"{r}\"{est}>{f}<v>{}</v></c>", num(*v))
        }
        Valor::Numero(_) => write!(w, "<c r=\"{r}\"{est} t=\"e\">{f}<v>#NUM!</v></c>"),
        Valor::Texto(v) if !f.is_empty() => {
            write!(w, "<c r=\"{r}\"{est} t=\"str\">{f}<v>{}</v></c>", xml(v))
        }
        Valor::Texto(v) => write!(
            w,
            "<c r=\"{r}\"{est} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            xml(v)
        ),
        Valor::Logico(v) => write!(
            w,
            "<c r=\"{r}\"{est} t=\"b\">{f}<v>{}</v></c>",
            u8::from(*v)
        ),
        Valor::Error(v) => write!(w, "<c r=\"{r}\"{est} t=\"e\">{f}<v>{}</v></c>", xml(v)),
        Valor::Vacia if s != 0 => write!(w, "<c r=\"{r}\"{est}/>"),
        Valor::Vacia => Ok(()),
    };
}

/// Los estilos distintos del libro, con sus letras, rellenos y formatos sin
/// repetir.
struct Estilos {
    base: Letra,
    letras: Vec<Letra>,
    letras_idx: HashMap<String, usize>,
    rellenos: Vec<ColorDeHoja>,
    rellenos_idx: HashMap<String, usize>,
    formatos: Vec<String>,
    formatos_idx: HashMap<String, usize>,
    lista: Vec<EstiloDeHoja>,
    xfs: HashMap<String, usize>,
}

impl Estilos {
    fn nuevo(defecto: &Letra) -> Self {
        let base = Letra {
            nombre: Some(defecto.nombre.clone().unwrap_or_else(|| "Calibri".into())),
            tamano: Some(defecto.tamano.unwrap_or(11.0)),
            ..defecto.clone()
        };
        let mut letras_idx = HashMap::new();
        letras_idx.insert(base.clave(), 0);
        let mut xfs = HashMap::new();
        xfs.insert(EstiloDeHoja::default().clave(), 0);
        Estilos {
            letras: vec![base.clone()],
            base,
            letras_idx,
            rellenos: Vec::new(),
            rellenos_idx: HashMap::new(),
            formatos: Vec::new(),
            formatos_idx: HashMap::new(),
            lista: vec![EstiloDeHoja::default()],
            xfs,
        }
    }

    fn indice(&mut self, e: &EstiloDeHoja) -> usize {
        let clave = e.clave();
        if let Some(&i) = self.xfs.get(&clave) {
            return i;
        }
        self.lista.push(e.clone());
        let i = self.lista.len() - 1;
        self.xfs.insert(clave, i);
        i
    }

    fn letra(&mut self, l: Option<&Letra>) -> usize {
        let Some(l) = l else { return 0 };
        let completa = Letra {
            nombre: l.nombre.clone().or_else(|| self.base.nombre.clone()),
            tamano: l.tamano.or(self.base.tamano),
            ..l.clone()
        };
        let clave = completa.clave();
        if let Some(&i) = self.letras_idx.get(&clave) {
            return i;
        }
        self.letras.push(completa);
        let i = self.letras.len() - 1;
        self.letras_idx.insert(clave, i);
        i
    }

    // 0 y 1 estan reservados («none» y «gray125»).
    fn relleno(&mut self, c: Option<&ColorDeHoja>) -> usize {
        let Some(c) = c else { return 0 };
        let clave = c.atributos();
        if let Some(&i) = self.rellenos_idx.get(&clave) {
            return i;
        }
        self.rellenos.push(*c);
        let i = self.rellenos.len() + 1;
        self.rellenos_idx.insert(clave, i);
        i
    }

    fn formato(&mut self, f: Option<&str>) -> usize {
        let Some(f) = f.filter(|f| !f.trim().is_empty() && !f.eq_ignore_ascii_case("General"))
        else {
            return 0;
        };
        if let Some(i) = integrado(f) {
            return i;
        }
        if let Some(&i) = self.formatos_idx.get(f) {
            return i;
        }
        let i = 164 + self.formatos.len();
        self.formatos.push(f.to_string());
        self.formatos_idx.insert(f.to_string(), i);
        i
    }

    fn escribir(&mut self) -> String {
        let lista = self.lista.clone();
        let xf: Vec<[usize; 4]> = lista
            .iter()
            .map(|e| {
                [
                    self.letra(e.letra.as_ref()),
                    self.relleno(e.relleno.as_ref()),
                    usize::from(e.bordes & 15),
                    self.formato(e.formato.as_deref()),
                ]
            })
            .collect();
        let mut w = format!("{CABEZA}<styleSheet xmlns=\"{NS}\">");
        if !self.formatos.is_empty() {
            let _ = write!(w, "<numFmts count=\"{}\">", self.formatos.len());
            for (k, codigo) in self.formatos.iter().enumerate() {
                let _ = write!(
                    w,
                    "<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>",
                    164 + k,
                    xml(codigo)
                );
            }
            w.push_str("</numFmts>");
        }
        let _ = write!(w, "<fonts count=\"{}\">", self.letras.len());
        for l in &self.letras {
            w.push_str("<font>");
            if l.negrita {
                w.push_str("<b/>");
            }
            if l.cursiva {
                w.push_str("<i/>");
            }
            if l.tachado {
                w.push_str("<strike/>");
            }
            if l.subrayado {
                w.push_str("<u/>");
            }
            let _ = write!(w, "<sz val=\"{}\"/>", num(l.tamano.unwrap_or(11.0)));
            if let Some(c) = &l.color {
                let _ = write!(w, "<color {}/>", c.atributos());
            }
            let _ = write!(
                w,
                "<name val=\"{}\"/></font>",
                xml(l.nombre.as_deref().unwrap_or("Calibri"))
            );
        }
        let _ = write!(
            w,
            "</fonts><fills count=\"{}\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill>",
            self.rellenos.len() + 2
        );
        for c in &self.rellenos {
            let _ = write!(
                w,
                "<fill><patternFill patternType=\"solid\"><fgColor {}/><bgColor indexed=\"64\"/></patternFill></fill>",
                c.atributos()
            );
        }
        w.push_str("</fills><borders count=\"16\">");
        for m in 0..16u8 {
            w.push_str("<border>");
            for (n, bit) in [("left", 1u8), ("right", 2), ("top", 4), ("bottom", 8)] {
                if m & bit != 0 {
                    let _ = write!(w, "<{n} style=\"thin\"><color auto=\"1\"/></{n}>");
                } else {
                    let _ = write!(w, "<{n}/>");
                }
            }
            w.push_str("<diagonal/></border>");
        }
        w.push_str("</borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>");
        let _ = write!(w, "<cellXfs count=\"{}\">", lista.len());
        for (e, [fo, fi, bo, nu]) in lista.iter().zip(xf) {
            let alinea = e.horizontal.is_some() || e.vertical.is_some() || e.ajustar;
            let _ = write!(
                w,
                "<xf numFmtId=\"{nu}\" fontId=\"{fo}\" fillId=\"{fi}\" borderId=\"{bo}\" xfId=\"0\""
            );
            if nu != 0 {
                w.push_str(" applyNumberFormat=\"1\"");
            }
            if fo != 0 {
                w.push_str(" applyFont=\"1\"");
            }
            if fi != 0 {
                w.push_str(" applyFill=\"1\"");
            }
            if bo != 0 {
                w.push_str(" applyBorder=\"1\"");
            }
            if alinea {
                w.push_str(" applyAlignment=\"1\"><alignment");
                if let Some(hz) = e.horizontal {
                    let _ = write!(w, " horizontal=\"{hz}\"");
                }
                if let Some(v) = e.vertical {
                    let _ = write!(w, " vertical=\"{v}\"");
                }
                if e.ajustar {
                    w.push_str(" wrapText=\"1\"");
                }
                w.push_str("/></xf>");
            } else {
                w.push_str("/>");
            }
        }
        w.push_str("</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>");
        w
    }
}

/// Los formatos que Excel trae de serie (no hace falta escribirlos).
fn integrado(f: &str) -> Option<usize> {
    Some(match f {
        "0" => 1,
        "0.00" => 2,
        "#,##0" => 3,
        "#,##0.00" => 4,
        "0%" => 9,
        "0.00%" => 10,
        "0.00E+00" => 11,
        "mm-dd-yy" => 14,
        "d-mmm-yy" => 15,
        "d-mmm" => 16,
        "mmm-yy" => 17,
        "h:mm AM/PM" => 18,
        "h:mm:ss AM/PM" => 19,
        "h:mm" => 20,
        "h:mm:ss" => 21,
        "m/d/yy h:mm" => 22,
        "mm:ss" => 45,
        "[h]:mm:ss" => 46,
        "@" => 49,
        _ => return None,
    })
}

/// Los nombres de hoja que acepta Excel: 31 caracteres, sin `[]:*?/\`, sin
/// repetir.
pub fn nombres_validos(nombres: &[String]) -> Vec<String> {
    let mut usados = HashSet::new();
    nombres
        .iter()
        .enumerate()
        .map(|(i, n0)| {
            let limpio: String = n0
                .chars()
                .map(|c| if "[]:*?/\\".contains(c) { ' ' } else { c })
                .collect();
            let limpio = limpio.trim_matches(['\'', ' ']);
            let mut n: String = limpio.chars().take(31).collect();
            if n.trim().is_empty() {
                n = format!("Hoja{}", i + 1);
            }
            let mut final_ = n.clone();
            let mut k = 2;
            while !usados.insert(final_.to_lowercase()) {
                final_ = format!("{} ({k})", n.chars().take(27).collect::<String>());
                k += 1;
            }
            final_
        })
        .collect()
}

/// La letra de una columna (0 → `A`, 26 → `AA`).
pub fn columna(c: u32) -> String {
    let mut n = u64::from(c) + 1;
    let mut v = Vec::new();
    while n > 0 {
        let r = ((n - 1) % 26) as u8;
        v.push(b'A' + r);
        n = (n - 1) / 26;
    }
    v.reverse();
    String::from_utf8(v).unwrap_or_default()
}

fn xml(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            '"' => b.push_str("&quot;"),
            '\t' | '\n' | '\r' => b.push(c),
            c if c < ' ' || c == '\u{FFFE}' || c == '\u{FFFF}' => b.push(' '),
            c => b.push(c),
        }
    }
    b
}

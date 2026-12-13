//! **Un [`Documento`] escrito como `.docx`** (Android `EscritorDocx.kt`): lo
//! justo de WordprocessingML —parrafos con estilo de encabezado, listas con
//! vineta o numero, negrita, cursiva, subrayado, tachado, tamano, color y
//! letra, tablas con celdas unidas e imagenes en linea— para que lo ensene el
//! visor de Word de siempre (`pindesk-docs`). Asi un `.doc`, `.odt` o `.rtf`
//! hereda todo lo del visor: aumento, busqueda, lectura en voz alta,
//! anotaciones…

use std::fmt::Write as _;
use std::io::{Seek, Write};

use crate::imagenes;
use crate::modelo::*;
use crate::zipeo::Escritor;

pub(crate) fn escribir<W: Write + Seek>(doc: &Documento, sale: W) -> std::io::Result<W> {
    let mut e = Estado::default();
    let mut cuerpo = String::new();
    e.bloques(&doc.bloques, &mut cuerpo);
    if !matches!(doc.bloques.last(), Some(Bloque::Parrafo(_))) {
        cuerpo.push_str("<w:p/>");
    }
    let mut z = Escritor::nuevo(sale);
    let mut exts: Vec<&str> = e.imagenes.iter().map(|(_, x)| x.as_str()).collect();
    exts.sort_unstable();
    exts.dedup();
    z.poner("[Content_Types].xml", tipos_de_contenido(&exts).as_bytes())?;
    z.poner("_rels/.rels", RELS.as_bytes())?;
    z.empezar("word/document.xml")?;
    z.escribir(CABECERA_DOC)?;
    z.escribir("<w:body>")?;
    z.escribir(&cuerpo)?;
    z.escribir(
        "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1418\" w:right=\"1418\" w:bottom=\"1418\" w:left=\"1418\" w:header=\"709\" w:footer=\"709\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
    )?;
    z.poner("word/styles.xml", estilos().as_bytes())?;
    z.poner("word/numbering.xml", e.numeracion().as_bytes())?;
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rIdEstilos\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
<Relationship Id=\"rIdNumeros\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>",
    );
    for (i, (_, ext)) in e.imagenes.iter().enumerate() {
        let _ = write!(
            rels,
            "<Relationship Id=\"rIdImg{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/imagen{n}.{ext}\"/>",
            n = i + 1
        );
    }
    rels.push_str("</Relationships>");
    z.poner("word/_rels/document.xml.rels", rels.as_bytes())?;
    for (i, (bytes, ext)) in e.imagenes.iter().enumerate() {
        z.poner(&format!("word/media/imagen{}.{ext}", i + 1), bytes)?;
    }
    z.terminar()
}

#[derive(Default)]
struct Estado {
    imagenes: Vec<(Vec<u8>, String)>,
    /// Cada lista numerada nueva empieza en 1: un `w:num` propio con su
    /// `startOverride`.
    numeros_nuevos: u32,
    num_actual: u32,
    anterior_numerada: bool,
}

impl Estado {
    fn bloques(&mut self, bs: &[Bloque], sb: &mut String) {
        for b in bs {
            match b {
                Bloque::Parrafo(p) => self.parrafo(p, sb),
                Bloque::Tabla(t) => {
                    self.anterior_numerada = false;
                    self.tabla(t, sb);
                }
            }
        }
    }

    fn parrafo(&mut self, p: &Parrafo, sb: &mut String) {
        sb.push_str("<w:p>");
        let mut ppr = String::new();
        if (1..=6).contains(&p.titulo) {
            let _ = write!(ppr, "<w:pStyle w:val=\"Heading{}\"/>", p.titulo);
        } else if p.lista.is_some() {
            ppr.push_str("<w:pStyle w:val=\"ListParagraph\"/>");
        }
        if p.salto_de_pagina_antes {
            ppr.push_str("<w:pageBreakBefore/>");
        }
        if let Some(l) = p.lista {
            let num = if l.numerada {
                if !self.anterior_numerada || self.num_actual == 0 {
                    self.numeros_nuevos += 1;
                    self.num_actual = 2 + self.numeros_nuevos;
                }
                self.anterior_numerada = true;
                self.num_actual
            } else {
                1
            };
            let _ = write!(
                ppr,
                "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{num}\"/></w:numPr>",
                l.nivel.min(8)
            );
        } else {
            self.anterior_numerada = false;
        }
        match p.alineacion {
            Alineacion::Centro => ppr.push_str("<w:jc w:val=\"center\"/>"),
            Alineacion::Derecha => ppr.push_str("<w:jc w:val=\"right\"/>"),
            Alineacion::Justificada => ppr.push_str("<w:jc w:val=\"both\"/>"),
            Alineacion::Izquierda => {}
        }
        if !ppr.is_empty() {
            sb.push_str("<w:pPr>");
            sb.push_str(&ppr);
            sb.push_str("</w:pPr>");
        }
        for t in &p.tramos {
            self.tramo(t, sb);
        }
        sb.push_str("</w:p>");
    }

    fn tramo(&mut self, t: &Tramo, sb: &mut String) {
        match t {
            Tramo::Texto(t) => {
                if t.texto.is_empty() {
                    return;
                }
                sb.push_str("<w:r>");
                estilo(&t.estilo, sb);
                sb.push_str("<w:t xml:space=\"preserve\">");
                sb.push_str(&xml(&t.texto));
                sb.push_str("</w:t></w:r>");
            }
            Tramo::SaltoDeLinea => sb.push_str("<w:r><w:br/></w:r>"),
            Tramo::Tabulador => sb.push_str("<w:r><w:tab/></w:r>"),
            Tramo::Imagen(im) => self.imagen(im, sb),
        }
    }

    fn imagen(&mut self, im: &Imagen, sb: &mut String) {
        let ext = match imagenes::extension(&im.bytes) {
            Some(x) => x.to_string(),
            None if !im.extension.trim().is_empty() => im.extension.to_lowercase(),
            None => return,
        };
        // La extension va en un nombre de parte: solo letras y cifras.
        if !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            return;
        }
        self.imagenes.push((im.bytes.clone(), ext.clone()));
        let n = self.imagenes.len();
        let (w, h) = medida_en_puntos(im, 451.0);
        let cx = ((w * 12700.0) as i64).max(12700);
        let cy = ((h * 12700.0) as i64).max(12700);
        let _ = write!(
            sb,
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
<wp:docPr id=\"{n}\" name=\"Imagen {n}\"/>\
<a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
<pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"imagen{n}.{ext}\"/><pic:cNvPicPr/></pic:nvPicPr>\
<pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>\
</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
        );
    }

    fn tabla(&mut self, t: &Tabla, sb: &mut String) {
        let Some(columnas) = t
            .filas
            .iter()
            .map(|f| f.celdas.iter().map(|c| c.columnas.max(1)).sum::<i32>())
            .max()
        else {
            return;
        };
        let columnas = columnas.clamp(1, 63) as usize;
        let anchos: Vec<i32> = if t.anchos.len() == columnas && t.anchos.iter().all(|&a| a > 0) {
            t.anchos.clone()
        } else {
            vec![9070 / columnas as i32; columnas]
        };
        sb.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TablaConBordes\"/><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>");
        for lado in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            let _ = write!(
                sb,
                "<w:{lado} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"808080\"/>"
            );
        }
        sb.push_str("</w:tblBorders><w:tblLook w:val=\"0000\"/></w:tblPr><w:tblGrid>");
        for a in &anchos {
            let _ = write!(sb, "<w:gridCol w:w=\"{a}\"/>");
        }
        sb.push_str("</w:tblGrid>");
        for f in &t.filas {
            sb.push_str("<w:tr>");
            let mut col = 0usize;
            for c in &f.celdas {
                if col >= columnas {
                    break;
                }
                let span = (c.columnas.max(1) as usize).min(columnas - col).max(1);
                let ancho: i32 = anchos[col..(col + span).min(columnas)].iter().sum();
                let _ = write!(sb, "<w:tc><w:tcPr><w:tcW w:w=\"{ancho}\" w:type=\"dxa\"/>");
                if span > 1 {
                    let _ = write!(sb, "<w:gridSpan w:val=\"{span}\"/>");
                }
                match c.vertical {
                    Union::Empieza => sb.push_str("<w:vMerge w:val=\"restart\"/>"),
                    Union::Sigue => sb.push_str("<w:vMerge/>"),
                    Union::No => {}
                }
                sb.push_str("</w:tcPr>");
                let dentro: &[Bloque] = if c.vertical == Union::Sigue {
                    &[]
                } else {
                    &c.bloques
                };
                self.bloques(dentro, sb);
                if !matches!(dentro.last(), Some(Bloque::Parrafo(_))) {
                    sb.push_str("<w:p/>");
                }
                sb.push_str("</w:tc>");
                col += span;
            }
            while col < columnas {
                let _ = write!(
                    sb,
                    "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/></w:tcPr><w:p/></w:tc>",
                    anchos[col]
                );
                col += 1;
            }
            sb.push_str("</w:tr>");
        }
        sb.push_str("</w:tbl>");
    }

    fn numeracion(&self) -> String {
        let mut s = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>",
        );
        let vinetas = ["•", "◦", "▪"];
        for n in 0..9 {
            let _ = write!(
                s,
                "<w:lvl w:ilvl=\"{n}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/>\
<w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                vinetas[n % 3],
                720 + 360 * n
            );
        }
        s.push_str("</w:abstractNum><w:abstractNum w:abstractNumId=\"2\"><w:multiLevelType w:val=\"hybridMultilevel\"/>");
        for n in 0..9 {
            let fmt = match n % 3 {
                0 => "decimal",
                1 => "lowerLetter",
                _ => "lowerRoman",
            };
            let _ = write!(
                s,
                "<w:lvl w:ilvl=\"{n}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"%{}.\"/><w:lvlJc w:val=\"left\"/>\
<w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                n + 1,
                720 + 360 * n
            );
        }
        s.push_str("</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"1\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"2\"/></w:num>");
        for k in 1..=self.numeros_nuevos {
            let _ = write!(
                s,
                "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"2\"/>",
                2 + k
            );
            for n in 0..9 {
                let _ = write!(
                    s,
                    "<w:lvlOverride w:ilvl=\"{n}\"><w:startOverride w:val=\"1\"/></w:lvlOverride>"
                );
            }
            s.push_str("</w:num>");
        }
        s.push_str("</w:numbering>");
        s
    }
}

fn estilo(s: &Estilo, sb: &mut String) {
    let mut r = String::new();
    if let Some(f) = s.fuente.as_deref().filter(|f| !f.trim().is_empty()) {
        let x = xml(f);
        let _ = write!(
            r,
            "<w:rFonts w:ascii=\"{x}\" w:hAnsi=\"{x}\" w:cs=\"{x}\"/>"
        );
    }
    if s.negrita {
        r.push_str("<w:b/>");
    }
    if s.cursiva {
        r.push_str("<w:i/>");
    }
    if s.tachado {
        r.push_str("<w:strike/>");
    }
    if let Some(c) = s.color {
        let _ = write!(r, "<w:color w:val=\"{:06X}\"/>", c & 0xFF_FFFF);
    }
    if let Some(t) = s.tamano.filter(|t| (1.0..=1638.0).contains(t)) {
        let m = (t * 2.0).round() as i32;
        let _ = write!(r, "<w:sz w:val=\"{m}\"/><w:szCs w:val=\"{m}\"/>");
    }
    if s.subrayado {
        r.push_str("<w:u w:val=\"single\"/>");
    }
    if s.vertical > 0 {
        r.push_str("<w:vertAlign w:val=\"superscript\"/>");
    } else if s.vertical < 0 {
        r.push_str("<w:vertAlign w:val=\"subscript\"/>");
    }
    if !r.is_empty() {
        sb.push_str("<w:rPr>");
        sb.push_str(&r);
        sb.push_str("</w:rPr>");
    }
}

/// Ancho y alto en puntos de `im`: los que trae o, si no, los de sus pixeles
/// a 96 ppp; nunca mas ancho que `tope`.
pub(crate) fn medida_en_puntos(im: &Imagen, tope: f32) -> (f32, f32) {
    let (mut w, mut h) = (im.ancho, im.alto);
    if !(w > 0.0 && h > 0.0) {
        match imagenes::medida(&im.bytes) {
            Some((pw, ph)) => {
                w = pw as f32 * 0.75;
                h = ph as f32 * 0.75;
            }
            None => {
                w = 200.0;
                h = 150.0;
            }
        }
    }
    if w > tope {
        h = h * tope / w;
        w = tope;
    }
    (w, h)
}

/// El texto listo para XML: escapado y sin los caracteres de control que XML
/// no admite.
pub(crate) fn xml(s: &str) -> String {
    let mut b = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            '"' => b.push_str("&quot;"),
            '\t' | '\n' | '\r' => b.push(c),
            c if c < ' ' || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => b.push(c),
        }
    }
    b
}

fn tipos_de_contenido(exts: &[&str]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    );
    for x in exts {
        let _ = write!(
            s,
            "<Default Extension=\"{x}\" ContentType=\"{}\"/>",
            tipo_de_imagen(x)
        );
    }
    s.push_str(
        "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
<Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/></Types>",
    );
    s
}

pub(crate) fn tipo_de_imagen(x: &str) -> &'static str {
    match x {
        "png" => "image/png",
        "jpeg" | "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "emf" => "image/x-emf",
        "wmf" => "image/x-wmf",
        "tiff" => "image/tiff",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

const RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>";

const CABECERA_DOC: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">";

fn estilo_de_titulo(n: u32, tam: u32, color: &str) -> String {
    let antes = if n <= 2 { 360 } else { 240 };
    format!(
        "<w:style w:type=\"paragraph\" w:styleId=\"Heading{n}\"><w:name w:val=\"heading {n}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/>\
<w:pPr><w:keepNext/><w:spacing w:before=\"{antes}\" w:after=\"120\"/><w:outlineLvl w:val=\"{}\"/></w:pPr>\
<w:rPr><w:b/><w:color w:val=\"{color}\"/><w:sz w:val=\"{tam}\"/><w:szCs w:val=\"{tam}\"/></w:rPr></w:style>",
        n - 1
    )
}

fn estilos() -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\" w:eastAsia=\"Calibri\"/><w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"es-ES\"/></w:rPr></w:rPrDefault>\
<w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>",
    );
    for (n, tam, color) in [
        (1, 32, "1F3864"),
        (2, 28, "2F5496"),
        (3, 26, "2F5496"),
        (4, 24, "2F5496"),
        (5, 22, "2F5496"),
        (6, 22, "404040"),
    ] {
        s.push_str(&estilo_de_titulo(n, tam, color));
    }
    s.push_str(
        "<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"60\"/><w:ind w:left=\"720\"/></w:pPr></w:style>\
<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/>\
<w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>\
<w:style w:type=\"table\" w:styleId=\"TablaConBordes\"><w:name w:val=\"Table Grid\"/><w:basedOn w:val=\"TableNormal\"/><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:style>\
</w:styles>",
    );
    s
}

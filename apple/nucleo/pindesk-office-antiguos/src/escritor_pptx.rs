//! **Una [`Presentacion`] escrita como `.pptx`** (Android `EscritorPptx.kt`):
//! cada diapositiva con sus cajas de texto, fotos y tablas en su sitio, su
//! fondo y sus notas, mas la maestra, el diseno y el tema minimos que pide
//! PresentationML. Lo ensena el visor de diapositivas de siempre
//! (`pindesk-office`): aumento, presentar, notas del orador, anotar…

use std::fmt::Write as _;
use std::io::{Seek, Write};

use crate::escritor_docx::{tipo_de_imagen, xml};
use crate::imagenes;
use crate::modelo::*;
use crate::zipeo::Escritor;

const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const GRUPO: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
<p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

pub(crate) fn escribir<W: Write + Seek>(p: &Presentacion, sale: W) -> std::io::Result<W> {
    let mut imagenes: Vec<(Vec<u8>, String)> = Vec::new();
    let ancho = p.ancho.clamp(914_400, 51_206_400);
    let alto = p.alto.clamp(914_400, 51_206_400);
    let vacia = [Diapositiva::default()];
    let diapositivas: &[Diapositiva] = if p.diapositivas.is_empty() {
        &vacia
    } else {
        &p.diapositivas
    };
    let mut z = Escritor::nuevo(sale);
    let con_notas = diapositivas.iter().any(|d| !d.notas.trim().is_empty());
    for (i, d) in diapositivas.iter().enumerate() {
        let n = i + 1;
        let mut rels = format!(
            "<Relationship Id=\"rIdDiseno\" Type=\"{R}slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>"
        );
        let cuerpo = diapositiva(d, &mut imagenes, &mut rels);
        let notas_aqui = !d.notas.trim().is_empty();
        if notas_aqui {
            let _ = write!(
                rels,
                "<Relationship Id=\"rIdNotas\" Type=\"{R}notesSlide\" Target=\"../notesSlides/notesSlide{n}.xml\"/>"
            );
        }
        z.poner(&format!("ppt/slides/slide{n}.xml"), cuerpo.as_bytes())?;
        z.poner(
            &format!("ppt/slides/_rels/slide{n}.xml.rels"),
            relaciones(&rels).as_bytes(),
        )?;
        if notas_aqui {
            z.poner(
                &format!("ppt/notesSlides/notesSlide{n}.xml"),
                notas(&d.notas).as_bytes(),
            )?;
            z.poner(
                &format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
                relaciones(&format!(
                    "<Relationship Id=\"rIdMaestra\" Type=\"{R}notesMaster\" Target=\"../notesMasters/notesMaster1.xml\"/>\
<Relationship Id=\"rIdDiapositiva\" Type=\"{R}slide\" Target=\"../slides/slide{n}.xml\"/>"
                ))
                .as_bytes(),
            )?;
        }
    }
    for (k, (b, ext)) in imagenes.iter().enumerate() {
        z.poner(&format!("ppt/media/imagen{}.{ext}", k + 1), b)?;
    }
    let mut exts: Vec<&str> = imagenes.iter().map(|(_, x)| x.as_str()).collect();
    exts.sort_unstable();
    exts.dedup();
    z.poner(
        "[Content_Types].xml",
        tipos(diapositivas, &exts, con_notas).as_bytes(),
    )?;
    z.poner(
        "_rels/.rels",
        relaciones(&format!(
            "<Relationship Id=\"rId1\" Type=\"{R}officeDocument\" Target=\"ppt/presentation.xml\"/>"
        ))
        .as_bytes(),
    )?;
    let mut pres = format!(
        "{XML}<p:presentation {NS} saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rIdMaestra\"/></p:sldMasterIdLst>"
    );
    if con_notas {
        pres.push_str(
            "<p:notesMasterIdLst><p:notesMasterId r:id=\"rIdMaestraNotas\"/></p:notesMasterIdLst>",
        );
    }
    pres.push_str("<p:sldIdLst>");
    for i in 0..diapositivas.len() {
        let _ = write!(pres, "<p:sldId id=\"{}\" r:id=\"rIdD{}\"/>", 256 + i, i + 1);
    }
    let _ = write!(
        pres,
        "</p:sldIdLst><p:sldSz cx=\"{ancho}\" cy=\"{alto}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>"
    );
    z.poner("ppt/presentation.xml", pres.as_bytes())?;
    let mut rp = format!(
        "<Relationship Id=\"rIdMaestra\" Type=\"{R}slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>\
<Relationship Id=\"rIdTema\" Type=\"{R}theme\" Target=\"theme/theme1.xml\"/>"
    );
    if con_notas {
        let _ = write!(
            rp,
            "<Relationship Id=\"rIdMaestraNotas\" Type=\"{R}notesMaster\" Target=\"notesMasters/notesMaster1.xml\"/>"
        );
    }
    for i in 0..diapositivas.len() {
        let _ = write!(
            rp,
            "<Relationship Id=\"rIdD{n}\" Type=\"{R}slide\" Target=\"slides/slide{n}.xml\"/>",
            n = i + 1
        );
    }
    z.poner(
        "ppt/_rels/presentation.xml.rels",
        relaciones(&rp).as_bytes(),
    )?;
    z.poner("ppt/slideMasters/slideMaster1.xml", maestra().as_bytes())?;
    z.poner(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        relaciones(&format!(
            "<Relationship Id=\"rIdDiseno\" Type=\"{R}slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>\
<Relationship Id=\"rIdTema\" Type=\"{R}theme\" Target=\"../theme/theme1.xml\"/>"
        ))
        .as_bytes(),
    )?;
    z.poner(
        "ppt/slideLayouts/slideLayout1.xml",
        format!(
            "{XML}<p:sldLayout {NS} preserve=\"1\"><p:cSld name=\"En blanco\"><p:spTree>{GRUPO}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
        )
        .as_bytes(),
    )?;
    z.poner(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        relaciones(&format!(
            "<Relationship Id=\"rIdMaestra\" Type=\"{R}slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/>"
        ))
        .as_bytes(),
    )?;
    z.poner("ppt/theme/theme1.xml", tema().as_bytes())?;
    if con_notas {
        z.poner(
            "ppt/notesMasters/notesMaster1.xml",
            format!(
                "{XML}<p:notesMaster {NS}><p:cSld><p:spTree>{GRUPO}</p:spTree></p:cSld>{MAPA}</p:notesMaster>"
            )
            .as_bytes(),
        )?;
        z.poner(
            "ppt/notesMasters/_rels/notesMaster1.xml.rels",
            relaciones(&format!(
                "<Relationship Id=\"rIdTema\" Type=\"{R}theme\" Target=\"../theme/theme1.xml\"/>"
            ))
            .as_bytes(),
        )?;
    }
    z.terminar()
}

fn relaciones(dentro: &str) -> String {
    format!(
        "{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{dentro}</Relationships>"
    )
}

fn hex(c: u32) -> String {
    format!("{:06X}", c & 0xFF_FFFF)
}

fn diapositiva(
    d: &Diapositiva,
    imagenes: &mut Vec<(Vec<u8>, String)>,
    rels: &mut String,
) -> String {
    let mut s = format!("{XML}<p:sld {NS}><p:cSld>");
    if let Some(f) = d.fondo {
        let _ = write!(
            s,
            "<p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>",
            hex(f)
        );
    }
    s.push_str("<p:spTree>");
    s.push_str(GRUPO);
    let mut id = 2;
    for pz in &d.piezas {
        let c = pz.caja();
        let xfrm = format!(
            "<a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
            c.x,
            c.y,
            c.ancho.max(1),
            c.alto.max(1)
        );
        match pz {
            Pieza::Texto(caja) => {
                let nombre = if caja.es_titulo { "Título" } else { "Texto" };
                let _ = write!(
                    s,
                    "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{nombre} {id}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>"
                );
                match caja.relleno {
                    Some(r) => {
                        let _ = write!(
                            s,
                            "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
                            hex(r)
                        );
                    }
                    None => s.push_str("<a:noFill/>"),
                }
                if let Some(b) = caja.borde {
                    let _ = write!(
                        s,
                        "<a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln>",
                        hex(b)
                    );
                }
                s.push_str("</p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" anchor=\"t\"><a:normAutofit/></a:bodyPr><a:lstStyle/>");
                if caja.parrafos.is_empty() {
                    s.push_str("<a:p><a:endParaRPr lang=\"es-ES\"/></a:p>");
                }
                for p in &caja.parrafos {
                    parrafo(p, &mut s);
                }
                s.push_str("</p:txBody></p:sp>");
            }
            Pieza::Foto { imagen, .. } => {
                let ext = imagenes::extension(&imagen.bytes)
                    .map(str::to_string)
                    .unwrap_or_else(|| imagen.extension.to_lowercase());
                if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                    continue;
                }
                imagenes.push((imagen.bytes.clone(), ext.clone()));
                let n = imagenes.len();
                let _ = write!(
                    rels,
                    "<Relationship Id=\"rIdImg{n}\" Type=\"{R}image\" Target=\"../media/imagen{n}.{ext}\"/>"
                );
                let _ = write!(
                    s,
                    "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"Imagen {id}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\
<p:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>\
<p:spPr>{xfrm}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>"
                );
            }
            Pieza::Tabla { caja, tabla: t } => tabla(t, *caja, id, &mut s),
        }
        id += 1;
    }
    s.push_str("</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>");
    s
}

fn parrafo(p: &Parrafo, sb: &mut String) {
    sb.push_str("<a:p><a:pPr");
    let l = p.lista;
    if let Some(l) = l {
        let nivel = u32::from(l.nivel.min(8));
        if nivel > 0 {
            let _ = write!(sb, " lvl=\"{nivel}\"");
        }
        let _ = write!(
            sb,
            " marL=\"{}\" indent=\"-342900\"",
            342_900 + 342_900 * nivel
        );
    }
    sb.push_str(match p.alineacion {
        Alineacion::Centro => " algn=\"ctr\"",
        Alineacion::Derecha => " algn=\"r\"",
        Alineacion::Justificada => " algn=\"just\"",
        Alineacion::Izquierda => " algn=\"l\"",
    });
    sb.push('>');
    match l {
        None => sb.push_str("<a:buNone/>"),
        Some(l) if l.numerada => {
            sb.push_str("<a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\"/>")
        }
        Some(_) => sb.push_str("<a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>"),
    }
    sb.push_str("</a:pPr>");
    let defecto = Estilo::default();
    let mut ultimo: Option<&Estilo> = None;
    for t in &p.tramos {
        match t {
            Tramo::Texto(t) if !t.texto.is_empty() => {
                ultimo = Some(&t.estilo);
                sb.push_str("<a:r>");
                rpr(&t.estilo, "a:rPr", sb);
                sb.push_str("<a:t>");
                sb.push_str(&xml(&t.texto));
                sb.push_str("</a:t></a:r>");
            }
            Tramo::SaltoDeLinea => {
                sb.push_str("<a:br>");
                rpr(ultimo.unwrap_or(&defecto), "a:rPr", sb);
                sb.push_str("</a:br>");
            }
            Tramo::Tabulador => {
                sb.push_str("<a:r>");
                rpr(ultimo.unwrap_or(&defecto), "a:rPr", sb);
                sb.push_str("<a:t>\t</a:t></a:r>");
            }
            _ => {}
        }
    }
    rpr(ultimo.unwrap_or(&defecto), "a:endParaRPr", sb);
    sb.push_str("</a:p>");
}

fn rpr(e: &Estilo, etiqueta: &str, sb: &mut String) {
    let _ = write!(sb, "<{etiqueta} lang=\"es-ES\"");
    if let Some(t) = e.tamano.filter(|t| (1.0..=4000.0).contains(t)) {
        let _ = write!(sb, " sz=\"{}\"", (t * 100.0).round() as i32);
    }
    if e.negrita {
        sb.push_str(" b=\"1\"");
    }
    if e.cursiva {
        sb.push_str(" i=\"1\"");
    }
    if e.subrayado {
        sb.push_str(" u=\"sng\"");
    }
    if e.tachado {
        sb.push_str(" strike=\"sngStrike\"");
    }
    if e.vertical > 0 {
        sb.push_str(" baseline=\"30000\"");
    } else if e.vertical < 0 {
        sb.push_str(" baseline=\"-25000\"");
    }
    sb.push_str(" dirty=\"0\">");
    if let Some(c) = e.color {
        let _ = write!(
            sb,
            "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
            hex(c)
        );
    }
    if let Some(f) = e.fuente.as_deref().filter(|f| !f.trim().is_empty()) {
        let f = xml(f);
        let _ = write!(sb, "<a:latin typeface=\"{f}\"/><a:cs typeface=\"{f}\"/>");
    }
    let _ = write!(sb, "</{etiqueta}>");
}

fn tabla(t: &Tabla, c: Caja, id: i32, sb: &mut String) {
    let Some(columnas) = t
        .filas
        .iter()
        .map(|f| f.celdas.iter().map(|c| c.columnas.max(1)).sum::<i32>())
        .max()
    else {
        return;
    };
    let columnas = columnas.clamp(1, 63);
    let filas = (t.filas.len() as i64).max(1);
    let _ = write!(
        sb,
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Tabla {id}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>\
<p:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></p:xfrm>\
<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr/><a:tblGrid>",
        c.x, c.y, c.ancho, c.alto
    );
    for _ in 0..columnas {
        let _ = write!(sb, "<a:gridCol w=\"{}\"/>", c.ancho / i64::from(columnas));
    }
    sb.push_str("</a:tblGrid>");
    const VACIA: &str = "<a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"es-ES\"/></a:p></a:txBody><a:tcPr/>";
    for f in &t.filas {
        let _ = write!(sb, "<a:tr h=\"{}\">", c.alto / filas);
        let mut col = 0;
        for celda in &f.celdas {
            if col >= columnas {
                break;
            }
            let span = celda.columnas.clamp(1, columnas - col);
            sb.push_str("<a:tc");
            if span > 1 {
                let _ = write!(sb, " gridSpan=\"{span}\"");
            }
            if celda.vertical == Union::Sigue {
                sb.push_str(" vMerge=\"1\"");
            }
            sb.push_str("><a:txBody><a:bodyPr/><a:lstStyle/>");
            let ps: Vec<&Parrafo> = if celda.vertical == Union::Sigue {
                Vec::new()
            } else {
                celda
                    .bloques
                    .iter()
                    .filter_map(|b| match b {
                        Bloque::Parrafo(p) => Some(p),
                        Bloque::Tabla(_) => None,
                    })
                    .collect()
            };
            if ps.is_empty() {
                sb.push_str("<a:p><a:endParaRPr lang=\"es-ES\"/></a:p>");
            }
            for p in ps {
                parrafo(p, sb);
            }
            sb.push_str("</a:txBody><a:tcPr>");
            for lado in ["lnL", "lnR", "lnT", "lnB"] {
                let _ = write!(
                    sb,
                    "<a:{lado} w=\"9525\"><a:solidFill><a:srgbClr val=\"808080\"/></a:solidFill></a:{lado}>"
                );
            }
            sb.push_str("</a:tcPr></a:tc>");
            for _ in 1..span {
                let _ = write!(sb, "<a:tc hMerge=\"1\">{VACIA}</a:tc>");
            }
            col += span;
        }
        while col < columnas {
            let _ = write!(sb, "<a:tc>{VACIA}</a:tc>");
            col += 1;
        }
        sb.push_str("</a:tr>");
    }
    sb.push_str("</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
}

fn notas(texto: &str) -> String {
    let mut s = format!(
        "{XML}<p:notes {NS}><p:cSld><p:spTree>{GRUPO}\
<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Notas\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr>\
<p:spPr><a:xfrm><a:off x=\"685800\" y=\"4400550\"/><a:ext cx=\"5486400\" cy=\"3600450\"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>"
    );
    for l in texto.split('\n') {
        let _ = write!(
            s,
            "<a:p><a:r><a:rPr lang=\"es-ES\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>",
            xml(l)
        );
    }
    s.push_str("</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>");
    s
}

fn tipos(ds: &[Diapositiva], exts: &[&str], con_notas: bool) -> String {
    let pml = "application/vnd.openxmlformats-officedocument.presentationml";
    let mut s = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>"
    );
    for x in exts {
        let _ = write!(
            s,
            "<Default Extension=\"{x}\" ContentType=\"{}\"/>",
            tipo_de_imagen(x)
        );
    }
    let _ = write!(
        s,
        "<Override PartName=\"/ppt/presentation.xml\" ContentType=\"{pml}.presentation.main+xml\"/>\
<Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"{pml}.slideMaster+xml\"/>\
<Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"{pml}.slideLayout+xml\"/>\
<Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>"
    );
    if con_notas {
        let _ = write!(
            s,
            "<Override PartName=\"/ppt/notesMasters/notesMaster1.xml\" ContentType=\"{pml}.notesMaster+xml\"/>"
        );
    }
    for (i, d) in ds.iter().enumerate() {
        let n = i + 1;
        let _ = write!(
            s,
            "<Override PartName=\"/ppt/slides/slide{n}.xml\" ContentType=\"{pml}.slide+xml\"/>"
        );
        if !d.notas.trim().is_empty() {
            let _ = write!(
                s,
                "<Override PartName=\"/ppt/notesSlides/notesSlide{n}.xml\" ContentType=\"{pml}.notesSlide+xml\"/>"
            );
        }
    }
    s.push_str("</Types>");
    s
}

const MAPA: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" \
accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";

fn maestra() -> String {
    format!(
        "{XML}<p:sldMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{GRUPO}</p:spTree></p:cSld>{MAPA}\
<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rIdDiseno\"/></p:sldLayoutIdLst>\
<p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz=\"4400\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/></a:defRPr></a:lvl1pPr></p:titleStyle>\
<p:bodyStyle><a:lvl1pPr><a:defRPr sz=\"2800\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl1pPr></p:bodyStyle>\
<p:otherStyle><a:lvl1pPr><a:defRPr sz=\"1800\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>"
    )
}

fn tema() -> String {
    let r = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    format!(
        "{XML}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"PinDesk\"><a:themeElements>\
<a:clrScheme name=\"PinDesk\"><a:dk1><a:srgbClr val=\"000000\"/></a:dk1><a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1>\
<a:dk2><a:srgbClr val=\"44546A\"/></a:dk2><a:lt2><a:srgbClr val=\"E7E6E6\"/></a:lt2><a:accent1><a:srgbClr val=\"4472C4\"/></a:accent1>\
<a:accent2><a:srgbClr val=\"ED7D31\"/></a:accent2><a:accent3><a:srgbClr val=\"A5A5A5\"/></a:accent3><a:accent4><a:srgbClr val=\"FFC000\"/></a:accent4>\
<a:accent5><a:srgbClr val=\"5B9BD5\"/></a:accent5><a:accent6><a:srgbClr val=\"70AD47\"/></a:accent6><a:hlink><a:srgbClr val=\"0563C1\"/></a:hlink>\
<a:folHlink><a:srgbClr val=\"954F72\"/></a:folHlink></a:clrScheme>\
<a:fontScheme name=\"PinDesk\"><a:majorFont><a:latin typeface=\"Calibri Light\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont>\
<a:minorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme>\
<a:fmtScheme name=\"PinDesk\"><a:fillStyleLst>{r}{r}{r}</a:fillStyleLst>\
<a:lnStyleLst><a:ln w=\"6350\">{r}</a:ln><a:ln w=\"12700\">{r}</a:ln><a:ln w=\"19050\">{r}</a:ln></a:lnStyleLst>\
<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>\
<a:bgFillStyleLst>{r}{r}{r}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"
    )
}

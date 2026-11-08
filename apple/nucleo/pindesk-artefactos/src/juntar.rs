//! **Fotos en un PDF** ([`crate::JUNTAR`], puerto de `juntar` de
//! `asistente/ArtefactosDelChat.kt`, Android v0.180.0): titulo en la primera
//! hoja, 1/2/4/6 por hoja con su pie y cada foto encajada sin deformarla.
//!
//! Android lo pinta con `PdfDocument`; aqui sale una pagina HTML con las
//! mismas medidas (puntos de PDF: 36 de margen, 14 entre fotos, el titulo a
//! 18 y el pie a 9,5) que el navegador pasa a PDF como `crear_pdf`
//! (`pindesk_web::imprimir`), sin internet: las fotos van dentro, en
//! `data:`, ya reducidas y derechas segun su EXIF (eso lo hace la app).

use crate::Papel;

/// Cuantas por hoja se pueden pedir.
pub const POR_HOJA: [usize; 4] = [1, 2, 4, 6];
/// El lado mas largo de cada foto dentro del PDF (px): de sobra para papel,
/// y una foto de 50 MP no se mete entera.
pub const LADO: u32 = 1600;
/// La calidad JPEG de cada foto.
pub const CALIDAD: u8 = 85;

const MARGEN: f64 = 36.0;
const HUECO: f64 = 14.0;
const ALTO_PIE: f64 = 16.0;

/// Las extensiones que cuentan como foto al tomar «las ultimas del chat».
pub const EXTENSIONES: [&str; 6] = ["jpg", "jpeg", "png", "webp", "heic", "heif"];

/// Si un archivo del chat es una foto (por su extension).
pub fn es_foto(nombre: &str) -> bool {
    EXTENSIONES.contains(&crate::extension(nombre).as_str())
}

/// Columnas y filas de cada hoja.
pub fn rejilla(por_hoja: usize, horizontal: bool) -> (usize, usize) {
    match (por_hoja, horizontal) {
        (2, true) => (2, 1),
        (2, false) => (1, 2),
        (4, _) => (2, 2),
        (6, true) => (3, 2),
        (6, false) => (2, 3),
        _ => (1, 1),
    }
}

/// La hoja en puntos de PDF (ancho, alto), girada si es horizontal.
pub fn hoja_en_puntos(papel: Papel, horizontal: bool) -> (f64, f64) {
    let (a, h) = match papel {
        Papel::Carta => (612.0, 792.0),
        Papel::A3 => (842.0, 1191.0),
        Papel::A5 => (420.0, 595.0),
        Papel::A4 => (595.0, 842.0),
    };
    if horizontal { (h, a) } else { (a, h) }
}

/// Cuantas hojas salen.
pub fn hojas(fotos: usize, por_hoja: usize) -> usize {
    fotos.div_ceil(por_hoja.max(1))
}

/// El pie de la foto `i`: el pedido o, si no, su nombre sin la extension.
pub fn pie(pies: &[String], i: usize, nombre: &str) -> String {
    match pies.get(i) {
        Some(p) => p.chars().take(140).collect(),
        None => match nombre.rfind('.') {
            Some(k) if k > 0 => nombre[..k].to_string(),
            _ => nombre.to_string(),
        },
    }
}

fn escapar(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Una foto ya lista: su `src` (un `data:image/jpeg;base64,…`) y su pie.
#[derive(Debug, Clone, PartialEq)]
pub struct Foto {
    pub src: String,
    pub pie: String,
}

/// Donde va cada cosa en una hoja: (x, y, ancho, alto) en puntos.
type Caja = (f64, f64, f64, f64);

/// **Las cajas de la foto `k` de una hoja** (la de la imagen y la del pie):
/// las mismas cuentas que Android.
pub fn cajas(
    k: usize,
    por_hoja: usize,
    hoja: (f64, f64),
    horizontal: bool,
    con_titulo: bool,
) -> (Caja, Caja) {
    let (cols, filas) = rejilla(por_hoja, horizontal);
    let arriba = if con_titulo { MARGEN + 34.0 } else { MARGEN };
    let celda_w = (hoja.0 - MARGEN * 2.0 - (cols as f64 - 1.0) * HUECO) / cols as f64;
    let celda_h = (hoja.1 - arriba - MARGEN - (filas as f64 - 1.0) * HUECO) / filas as f64;
    let k = k % (cols * filas);
    let x0 = MARGEN + (k % cols) as f64 * (celda_w + HUECO);
    let y0 = arriba + (k / cols) as f64 * (celda_h + HUECO);
    (
        (x0, y0, celda_w, celda_h - ALTO_PIE),
        (x0, y0 + celda_h - ALTO_PIE, celda_w, ALTO_PIE),
    )
}

/// **El HTML de las fotos**, una hoja por cada `por_hoja` fotos, listo para
/// pasarlo a PDF con el papel de [`hoja_en_puntos`] y sin margenes.
pub fn html(
    titulo: &str,
    fotos: &[Foto],
    por_hoja: usize,
    papel: Papel,
    horizontal: bool,
) -> String {
    let hoja = hoja_en_puntos(papel, horizontal);
    let por_hoja = if POR_HOJA.contains(&por_hoja) {
        por_hoja
    } else {
        1
    };
    let titulo: String = titulo.trim().chars().take(80).collect();
    let pt = |v: f64| format!("{v:.1}pt");
    let mut s = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>\
@page{{size:{} {};margin:0}}html,body{{margin:0;padding:0;background:#fff}}\
.hoja{{position:relative;width:{};height:{};overflow:hidden;break-after:page;page-break-after:always}}\
.hoja:last-child{{break-after:auto;page-break-after:auto}}\
.foto{{position:absolute;object-fit:contain;object-position:center}}\
.pie{{position:absolute;text-align:center;font:9.5pt 'Segoe UI',Arial,sans-serif;color:#6e6e78;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;line-height:{}}}\
.titulo{{position:absolute;left:{};top:{};font:bold 18pt 'Segoe UI',Arial,sans-serif;color:#1e1e24;white-space:nowrap}}\
</style></head><body>",
        escapar(&titulo),
        pt(hoja.0),
        pt(hoja.1),
        pt(hoja.0),
        // Un pelin menos que la hoja: si mide justo, el navegador mete una
        // hoja en blanco detras.
        pt(hoja.1 - 1.0),
        pt(ALTO_PIE),
        pt(MARGEN),
        pt(MARGEN - 2.0),
    );
    for (i, f) in fotos.iter().enumerate() {
        let k = i % por_hoja;
        let primera = i < por_hoja;
        if k == 0 {
            if i > 0 {
                s.push_str("</div>");
            }
            s.push_str("<div class=\"hoja\">");
            if primera && !titulo.is_empty() {
                s.push_str(&format!("<div class=\"titulo\">{}</div>", escapar(&titulo)));
            }
        }
        let (img, pie) = cajas(k, por_hoja, hoja, horizontal, primera && !titulo.is_empty());
        s.push_str(&format!(
            "<img class=\"foto\" src=\"{}\" style=\"left:{};top:{};width:{};height:{}\">\
<div class=\"pie\" style=\"left:{};top:{};width:{};height:{}\">{}</div>",
            escapar(&f.src),
            pt(img.0),
            pt(img.1),
            pt(img.2),
            pt(img.3),
            pt(pie.0),
            pt(pie.1),
            pt(pie.2),
            pt(pie.3),
            escapar(&f.pie),
        ));
    }
    if !fotos.is_empty() {
        s.push_str("</div>");
    }
    s.push_str("</body></html>");
    s
}

/// **Lo que se le cuenta al modelo** del PDF de fotos.
#[allow(clippy::too_many_arguments)]
pub fn resultado(
    nombre: &str,
    fotos: usize,
    hojas: usize,
    papel: Papel,
    por_hoja: usize,
    bytes: usize,
    reemplazado: bool,
    captura: bool,
) -> String {
    format!(
        "{} «{nombre}» en el chat: {fotos} foto(s) en {hojas} hoja(s) {}, {por_hoja} por hoja, {} KB.{}",
        if reemplazado { "Reemplazado" } else { "Creado" },
        papel.nombre(),
        crate::kb(bytes),
        if captura {
            " Va adjunta la primera hoja."
        } else {
            ""
        }
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_rejillas_y_las_hojas() {
        assert_eq!(rejilla(1, false), (1, 1));
        assert_eq!(rejilla(2, false), (1, 2));
        assert_eq!(rejilla(2, true), (2, 1));
        assert_eq!(rejilla(6, false), (2, 3));
        assert_eq!(rejilla(6, true), (3, 2));
        assert_eq!(hojas(7, 4), 2);
        assert_eq!(hojas(4, 4), 1);
        assert_eq!(hoja_en_puntos(Papel::A4, true), (842.0, 595.0));
        assert!(es_foto("IMG_1.JPG") && es_foto("a.heic") && !es_foto("a.pdf"));
        assert_eq!(pie(&[], 0, "losa.jpg"), "losa");
        assert_eq!(pie(&["Columnas".into()], 0, "x.jpg"), "Columnas");
    }

    #[test]
    fn las_cajas_caben_en_la_hoja_y_no_se_pisan() {
        let hoja = hoja_en_puntos(Papel::A4, false);
        for por_hoja in POR_HOJA {
            let todas: Vec<_> = (0..por_hoja)
                .map(|k| cajas(k, por_hoja, hoja, false, true))
                .collect();
            for (img, pie) in &todas {
                assert!(img.0 >= MARGEN && img.0 + img.2 <= hoja.0 - MARGEN + 1e-6);
                assert!(img.1 >= MARGEN + 34.0 && pie.1 + pie.3 <= hoja.1 - MARGEN + 1e-6);
                assert!((img.1 + img.3 - pie.1).abs() < 1e-6, "el pie, bajo la foto");
            }
            for i in 0..todas.len() {
                for j in i + 1..todas.len() {
                    let (a, b) = (todas[i].0, todas[j].0);
                    let solapan =
                        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
                    assert!(!solapan, "{por_hoja} por hoja: {i} y {j} se pisan");
                }
            }
        }
    }

    #[test]
    fn el_html_lleva_una_hoja_por_grupo_con_su_titulo_y_sus_pies() {
        let fotos: Vec<Foto> = (0..5)
            .map(|i| Foto {
                src: format!("data:image/jpeg;base64,AQ{i}"),
                pie: format!("Foto <{i}>"),
            })
            .collect();
        let h = html("Avance semana 3", &fotos, 4, Papel::A4, false);
        assert_eq!(h.matches("<div class=\"hoja\">").count(), 2);
        assert_eq!(h.matches("<img ").count(), 5);
        assert_eq!(h.matches("class=\"titulo\"").count(), 1);
        assert!(h.contains("Foto &lt;4&gt;"));
        assert!(h.contains("size:595.0pt 842.0pt"));
        let r = resultado("fotos.pdf", 5, 2, Papel::A4, 4, 2048, false, true);
        assert_eq!(
            r,
            "Creado «fotos.pdf» en el chat: 5 foto(s) en 2 hoja(s) A4, 4 por hoja, 3 KB. Va adjunta la primera hoja."
        );
    }
}

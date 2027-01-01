//! **Un PDF, un Word, un libro o un Excel hechos pagina web** en la que se
//! sigue anotando. Es `compartir/documento_web.rs` de Windows (que a su vez es
//! `DocumentoAnotado.kt` y `ExportarPdfAnotado.kt` del movil), sin ventana:
//!
//! - **PDF**: las hojas una debajo de otra; como **lineas** (SVG,
//!   `pindesk_pdf::plano_web`) si la hoja es vectorial, y como imagen si es un
//!   escaneo, con su texto invisible encima para buscarlo y elegirlo. La
//!   imagen la pinta Swift con PDFKit ([`FotoDeHoja`]).
//! - **Word, libro, Markdown, texto**: el documento como HTML de verdad, en
//!   papel blanco, con la letra del lector.
//! - **Excel**: cada hoja como tabla que sigue calculando
//!   (`pindesk_proyecto::tabla_web`).
//!
//! Lo anotado va encima, en SVG, atado a su hoja o a su bloque, y los
//! marcadores en un riel que lleva a ellos; todo se puede quitar. Las paginas
//! son las del movil (`exportar_html`): lapiz, resaltador, goma, guardar con
//! lo nuevo, imprimir y zoom.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pindesk_codec::ImagenRgba;
use pindesk_docs::documento::{Documento, Imagen};
use pindesk_docs::{lectura, vista};
use pindesk_motor2d::Escena;
use pindesk_motor2d::exportar::{self as ex, Alcance};
use pindesk_motor2d::exportar_html::documento::{self as dw, HOLGURA, Pieza, Senal};
use pindesk_motor2d::exportar_html::{self, HojaDeLaPagina, HojaDocumento, HojaTabla};
use pindesk_motor2d::exportar_svg::{self, OpcionesSvg};
use pindesk_motor2d::vinculo;

use crate::documentos::reflujo::MaquetaReflujo;
use crate::documentos::reflujo::maqueta::{Hoja, letra_del_cuerpo};
use crate::hojas::HojaDeCalculo;
use crate::{ErrorNucleo, Nucleo};

/// Lo que mide una hoja de PDF en la pagina, en pixeles CSS (la del movil).
const COLUMNA_PDF: f32 = 800.0;
/// El aire entre dos hojas del PDF.
const ENTRE_HOJAS: f32 = 8.0;
/// El guion que despliega en SVG las hojas que viajan como lineas.
const PLANO_EN_SVG: &str = include_str!("compartir_plano_en_svg.js");
/// El papel alrededor de las hojas del PDF.
const PAPEL_PDF: &str = "#f3f3f0";
/// Lo mas ancha que va una foto del documento.
const ANCHO_DE_FOTO: u32 = 1100;
/// Por debajo de esto una foto va tal cual.
const FOTO_LIGERA: usize = 150_000;
/// El ancho de papel que cabe en un A4 con los margenes de la pagina.
const ANCHO_IMPRESO: f32 = 718.0;
/// La columna de un texto que no se ha medido.
const COLUMNA_DE_TEXTO: f32 = 480.0;
/// Hasta donde llega lo escrito de una tabla en la vista sin guion.
const TOPE_FILAS: u32 = 2_000;
const TOPE_COLUMNAS: u32 = 200;

/// **Quien pinta una hoja de PDF como imagen**: PDFKit desde Swift, fuera
/// del hilo principal.
#[uniffi::export(callback_interface)]
pub trait FotoDeHoja: Send + Sync {
    /// La hoja `pagina` (desde 0) a `ancho` pixeles, en JPEG. `None` si no
    /// se puede.
    fn foto(&self, pagina: u32, ancho: u32) -> Option<Vec<u8>>;
}

fn data_uri(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", ex::base64(bytes))
}

/// Un numero de pixeles para el CSS, con un decimal.
fn px(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

/// Un numero corto: tres decimales como mucho.
fn n3(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

/// **Lo anotado, por piezas**: los trazos que comparten ancla salen en un
/// mismo SVG. `(dx, dy, k)` lleva sus unidades a las de la pagina.
fn piezas_de(
    escena: &Escena,
    ancla: &dyn Fn(f32) -> i32,
    (dx, dy, k): (f64, f64, f64),
) -> Vec<Pieza> {
    let mut grupos: BTreeMap<i32, Vec<u64>> = BTreeMap::new();
    for e in escena.visibles().filter(|e| !vinculo::es_zona(e)) {
        let (_, y0, _, y1) = e.caja();
        grupos.entry(ancla((y0 + y1) / 2.0)).or_default().push(e.id);
    }
    let mut piezas = Vec::with_capacity(grupos.len());
    for (a, ids) in grupos {
        let Some(hoja) = ex::hojas(escena, Alcance::Seleccion, &ids, None)
            .into_iter()
            .next()
        else {
            continue;
        };
        if hoja.ordenes.is_empty() {
            continue;
        }
        let svg = exportar_svg::svg(
            &hoja,
            OpcionesSvg {
                fondo: None,
                marcos: false,
            },
            &|_| None,
        );
        let (x0, y0, _, _) = hoja.caja;
        piezas.push(Pieza {
            svg,
            x: dx + x0 as f64 * k,
            y: dy + y0 as f64 * k,
            ancho: hoja.ancho() as f64 * k,
            alto: hoja.alto() as f64 * k,
            ancla: a,
        });
    }
    // Las zonas de los vinculos, cada una su pieza: no se ven y se tocan.
    for z in vinculo::zonas(escena) {
        let (x0, y0, x1, y1) = z.caja;
        let (w, h) = (x1 - x0, y1 - y0);
        piezas.push(Pieza {
            svg: format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x0} {y0} {w} {h}\">{}</svg>",
                vinculo::en_svg(&z)
            ),
            x: dx + x0 as f64 * k,
            y: dy + y0 as f64 * k,
            ancho: w as f64 * k,
            alto: h as f64 * k,
            ancla: ancla((y0 + y1) / 2.0),
        });
    }
    piezas
}

/// **Lo que se imprime**: la columna y, de los margenes, solo hasta donde
/// hay algo anotado.
fn estilo_de_impresion(columna: f32, margen: f32, piezas: &[Pieza], con_marcas: bool) -> String {
    let mut izq = margen;
    let mut der = margen + columna + if con_marcas { 32.0 } else { 0.0 };
    for p in piezas {
        izq = izq.min(p.x as f32);
        der = der.max((p.x + p.ancho) as f32);
    }
    let total = columna + 2.0 * margen;
    let izq = (izq - 16.0).max(0.0);
    let der = (der + 16.0).min(total);
    let zoom = (ANCHO_IMPRESO / (der - izq).max(1.0)).min(1.0);
    format!(
        "@media print{{.doc-caja{{transform:none!important;margin:0 0 0 -{}px!important;padding-bottom:0!important;zoom:{:.3};\
         -webkit-print-color-adjust:exact;print-color-adjust:exact}}.pprail{{display:none!important}}}}",
        px(izq),
        zoom
    )
}

fn pagina(hojas: &[HojaDeLaPagina<'_>], titulo: &str) -> Result<String, ErrorNucleo> {
    exportar_html::paginas_mixtas(
        hojas,
        titulo,
        &exportar_html::nombre_de_fichero(titulo),
        exportar_html::Opciones::default(),
        None,
    )
    .ok_or_else(|| ErrorNucleo::Argumento {
        detalle: "sin hojas".into(),
    })
}

// ---------------------------------------------------------------------------
// PDF

/// Una hoja del PDF para la pagina.
struct HojaPdf {
    foto: Option<String>,
    /// La hoja como lineas: con ellas, `foto` no hace falta.
    plano: Option<String>,
    /// El texto, invisible encima de su foto.
    texto: String,
    /// El alto en unidades del lector (a `vista::ANCHO_HOJA` de ancho).
    alto: f32,
    tinta: Escena,
    pagina: u32,
}

/// **Un PDF como hoja de la pagina**: sus hojas en una columna, lo anotado
/// encima de cada una y los marcadores a su altura.
fn hoja_de_pdf(nombre: &str, hojas: &[HojaPdf], marcas_texto: &str) -> HojaDocumento {
    use pindesk_motor2d::marcas;
    let columna = COLUMNA_PDF;
    let margen = (columna * vista::MARGEN_DEL_PDF).round();
    let k = (columna / vista::ANCHO_HOJA) as f64;
    let lista = marcas::de_texto(marcas_texto);
    let mut tops = Vec::with_capacity(hojas.len());
    let (mut piezas, mut senales) = (Vec::new(), Vec::new());
    let mut cuerpo = String::new();
    let mut y = 0.0f64;
    let mut hay_planos = false;
    for (n, h) in hojas.iter().enumerate() {
        let alto = (h.alto as f64 * k).max(1.0);
        cuerpo.push_str("<div class=\"hoja-pdf\">");
        match (&h.plano, &h.foto) {
            (Some(json), _) => {
                let id = format!("plano-{n}");
                cuerpo.push_str(&format!(
                    "<svg class=\"plano-hoja\" id=\"{id}\" role=\"img\" aria-label=\"Hoja {}\" \
                     viewBox=\"0 0 {} {}\" preserveAspectRatio=\"xMidYMin meet\" width=\"{}\" height=\"{}\"></svg>\
                     <script type=\"application/json\" class=\"plano-datos\" data-hoja=\"{id}\">{}</script>",
                    h.pagina + 1,
                    columna as u32,
                    px(alto as f32),
                    columna as u32,
                    alto.round() as u32,
                    json.replace("</", "<\\/")
                ));
                hay_planos = true;
            }
            (None, foto) => {
                // Sin foto ocupa su sitio en blanco: si no, lo anotado de las
                // de abajo subiria a la que no esta.
                let src = foto
                    .as_ref()
                    .map(|s| format!(" src=\"{s}\""))
                    .unwrap_or_else(|| format!(" style=\"height:{}px\"", px(alto as f32)));
                cuerpo.push_str(&format!(
                    "<img alt=\"Hoja {}\" width=\"{}\" height=\"{}\"{src}>",
                    h.pagina + 1,
                    columna as u32,
                    alto.round() as u32
                ));
                cuerpo.push_str(&h.texto);
            }
        }
        cuerpo.push_str("</div>");
        let ancla = n as i32;
        tops.push(y);
        piezas.extend(piezas_de(&h.tinta, &|_| ancla, (margen as f64, y, k)));
        for m in lista.iter().filter(|m| marcas::pagina_de(m) == h.pagina) {
            let (emoji, nombre) = marcas::emoji_y_nombre(&m.emoji);
            senales.push(Senal {
                emoji: emoji.to_string(),
                nombre: nombre.to_string(),
                y: y + marcas::alto_en_la_pagina(m) * alto,
                ancla,
                fraccion: -1.0,
            });
        }
        y += alto + ENTRE_HOJAS as f64;
    }
    if hay_planos {
        cuerpo.push_str("<script>");
        cuerpo.push_str(PLANO_EN_SVG);
        cuerpo.push_str("</script>");
    }
    let mut estilo = format!(
        ".hoja:focus{{outline:none}}.doc-caja{{background:{PAPEL_PDF}}}.doc{{line-height:0;background:{PAPEL_PDF}}}\
         .doc .hoja-pdf{{position:relative;margin:0 0 {}px;break-inside:avoid;page-break-inside:avoid}}\
         .doc .hoja-pdf>img,.doc svg.plano-hoja{{display:block;width:100%;height:auto;background:#fff}}\
         .doc svg.texto-pdf{{position:absolute;left:0;top:0;width:100%;height:100%;fill:transparent;cursor:text}}\
         .texto-pdf ::selection{{background:rgba(0,90,255,.25)}}",
        ENTRE_HOJAS as u32
    );
    estilo.push_str(&estilo_de_impresion(
        columna,
        margen,
        &piezas,
        !senales.is_empty(),
    ));
    HojaDocumento {
        nombre: nombre.to_string(),
        estilo,
        cuerpo,
        capa: dw::capa_de(&piezas, &senales, columna as u32, margen as u32, "pdf"),
        columna: columna as u32,
        margen: margen as u32,
        tops,
        letra: 16.0,
        fondo: PAPEL_PDF.into(),
        bloques: ".hoja-pdf".into(),
        riel: dw::riel_de(&senales, "pdf"),
    }
}

/// **Las lineas de texto de la hoja, invisibles, en su sitio sobre la foto**:
/// se buscan, se eligen y se leen en alto. Vacio en un escaneo.
fn capa_de_texto(plano: &pindesk_pdf::plano::Plano, columna: f64) -> String {
    if plano.ancho <= 0.0 || plano.textos.iter().all(|t| t.texto.trim().is_empty()) {
        return String::new();
    }
    let k = columna / plano.ancho;
    let mut s = format!(
        "<svg class=\"texto-pdf\" viewBox=\"0 0 {} {}\" preserveAspectRatio=\"none\">",
        n3(columna),
        n3(plano.alto * k)
    );
    for t in plano.textos.iter().filter(|t| !t.texto.trim().is_empty()) {
        s.push_str(&format!(
            "<text transform=\"matrix({} {} {} {} {} {}) scale(0.01)\" font-size=\"100\" font-family=\"{}\"",
            n3(t.a * k),
            n3(t.b * k),
            n3(t.c * k),
            n3(t.d * k),
            n3(t.x * k),
            n3(t.y * k),
            t.familia.replace("-condensed", "")
        ));
        if t.ancho > 0.0 {
            s.push_str(&format!(
                " textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\"",
                n3(t.ancho * 100.0)
            ));
        }
        s.push('>');
        s.push_str(&pindesk_docs::documento::escapar(&t.texto));
        s.push_str("</text>");
    }
    s.push_str("</svg>");
    s
}

/// A cuantos pixeles va cada hoja que sale como imagen: cuantas mas hojas,
/// menos, para que un documento largo no pese decenas de megas.
fn ancho_de_foto(hojas: usize) -> u32 {
    match hojas {
        0..=10 => 1600,
        11..=40 => 1200,
        _ => 960,
    }
}

// ---------------------------------------------------------------------------
// Word, libros, texto

/// **A que altura cae cada bloque** y cuanto mide todo, de lo que coloco el
/// lector (`medidas_de` de Windows).
fn medidas_de(doc: &Documento, m: &MaquetaReflujo) -> (Vec<f64>, f64) {
    let cabecera = pindesk_docs::documento::bloques_para_anotar(doc) - doc.bloques.len();
    let mut tops: Vec<f64> = m
        .colocados
        .iter()
        .take_while(|c| c.bloque.is_none())
        .take(cabecera)
        .map(|c| c.y as f64)
        .collect();
    let mut abajo = tops.last().copied().unwrap_or(0.0);
    while tops.len() < cabecera {
        tops.push(abajo);
        abajo += 1.0;
    }
    let mut de_bloque: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    for c in &m.colocados {
        if let Some(b) = c.bloque {
            let (y0, y1) = (c.y as f64, (c.y + c.alto) as f64);
            let e = de_bloque.entry(b).or_insert((y0, y1));
            *e = (e.0.min(y0), e.1.max(y1));
        }
    }
    for n in 0..doc.bloques.len() {
        match de_bloque.get(&(n as u32)) {
            Some((y0, y1)) => {
                tops.push(*y0);
                abajo = *y1;
            }
            // Un bloque vacio no se coloca, pero en la pagina ocupa su hueco.
            None => {
                tops.push(abajo);
                abajo += 8.0;
            }
        }
    }
    (tops, m.alto as f64)
}

/// La letra del lector, en papel blanco. `lados`: el aire a cada lado (solo
/// sin tinta: con ella el texto no puede moverse).
fn estilo_de_texto(a: &lectura::Ajustes, base: f32, lados: f32) -> String {
    let familia = match a.tipo {
        0 => "'Noto Serif',Georgia,serif",
        2 => "'Courier New',monospace",
        3 => "Caveat,cursive",
        _ => "Roboto,-apple-system,'Segoe UI',system-ui,sans-serif",
    };
    let peso = lectura::PESOS[usize::from(a.grosor).min(lectura::GROSORES - 1)];
    let e = |k: f32| px(base * k);
    format!(
        ".hoja:focus{{outline:none}}.doc-caja{{background:#fff}}\
         .doc{{display:flow-root;box-sizing:border-box;padding:{p}px {lados}px;background:#fff;color:#1b1b1f;font-family:{familia};font-weight:{peso};line-height:1.55}}\
         .doc :where([data-b]){{margin:{parrafo}px 0 0;padding:0}}\
         .doc h1,.doc h2,.doc h3,.doc h4,.doc h5,.doc h6{{font-weight:700;line-height:1.3}}\
         .doc h1{{font-size:1.7em;margin-top:{h1}px}}.doc h2{{font-size:1.4em;margin-top:{h2}px}}\
         .doc h3{{font-size:1.2em;margin-top:{h3}px}}.doc h4,.doc h5,.doc h6{{font-size:1.05em;margin-top:{h3}px}}\
         .doc blockquote{{margin-top:{parrafo}px;padding-left:{sangria}px;border-left:3px solid #d5d5db;color:#5d5d66}}\
         .doc pre{{font:inherit;font-family:Menlo,Consolas,monospace;font-size:.88em;white-space:pre-wrap;background:#f5f5f7;padding:.6em .8em;border-radius:6px;margin-top:{parrafo}px}}\
         .doc .aparte{{font-size:.9em;color:#5d5d66}}\
         .doc .lista{{padding-left:{sangria}px}}.doc .vacio{{height:.6em}}\
         .doc hr{{border:0;border-top:1px solid #d5d5db;margin:{h3}px 0 0}}\
         .doc table{{border-collapse:collapse;max-width:100%}}.doc td,.doc th{{border:1px solid #cfcfd6;padding:.3em .55em;vertical-align:top}}\
         .doc .imagen img,.doc img{{max-width:100%;height:auto}}\
         .doc b,.doc strong{{font-weight:700}}.doc code{{font-family:Menlo,Consolas,monospace}}\
         .doc .enlace{{text-decoration:underline}}",
        lados = px(lados),
        p = e(2.0),
        parrafo = e(0.7),
        h1 = e(1.6),
        h2 = e(1.4),
        h3 = e(1.1),
        sangria = e(1.2),
    )
}

/// **Las fotos del documento, dentro de la pagina y a dieta**: las grandes se
/// encogen y se recomprimen. Lo que no se entiende va tal cual.
fn imagen_para_la_web(im: &Imagen) -> Option<String> {
    if im.datos.is_empty() {
        return None;
    }
    if im.datos.len() <= FOTO_LIGERA || im.mime.contains("svg") {
        return Some(data_uri(&im.mime, &im.datos));
    }
    let encogida = pindesk_codec::imagen::cargar_bytes(&im.datos)
        .ok()
        .and_then(|img| {
            let img = if img.ancho > ANCHO_DE_FOTO {
                let alto =
                    ((img.alto as u64 * ANCHO_DE_FOTO as u64) / img.ancho as u64).max(1) as u32;
                pindesk_codec::imagen::redimensionar(img, ANCHO_DE_FOTO, alto).ok()?
            } else {
                img
            };
            foto_para_la_web(&img)
        });
    Some(encogida.unwrap_or_else(|| data_uri(&im.mime, &im.datos)))
}

/// JPEG si es opaca (la quinta parte), PNG si tiene transparencias.
fn foto_para_la_web(img: &ImagenRgba) -> Option<String> {
    if img.pixeles.chunks_exact(4).all(|p| p[3] == 255) {
        let b = pindesk_codec::imagen::codificar_jpg(img, 78).ok()?;
        return Some(data_uri("image/jpeg", &b));
    }
    let b = pindesk_codec::imagen::codificar_png(img).ok()?;
    Some(data_uri("image/png", &b))
}

/// **Un Word o un libro como hoja de la pagina.** Sin medidas, lo anotado se
/// queda donde estaba y los marcadores van por su fraccion del alto.
fn hoja_de_texto(
    nombre: &str,
    doc: &Documento,
    ajustes: &lectura::Ajustes,
    escena: &Escena,
    columna: f32,
    base: f32,
    medidas: Option<(Vec<f64>, f64)>,
) -> HojaDocumento {
    let columna = columna.round().max(1.0);
    let margen = vista::margen_de(columna).round();
    let (tops, alto) = medidas.unwrap_or_default();
    let piezas = piezas_de(
        escena,
        &|y| dw::ancla_de(y as f64, &tops, HOLGURA),
        (margen as f64, 0.0, 1.0),
    );
    let senales: Vec<Senal> = ajustes
        .marcadores
        .iter()
        .map(|m| {
            let y = m.fraccion as f64 * alto;
            let (emoji, nombre) = pindesk_motor2d::marcas::emoji_y_nombre(&m.emoji);
            Senal {
                emoji: emoji.to_string(),
                nombre: nombre.to_string(),
                y,
                ancla: if alto > 0.0 {
                    dw::ancla_de(y, &tops, HOLGURA)
                } else {
                    -1
                },
                fraccion: if alto > 0.0 { -1.0 } else { m.fraccion as f64 },
            }
        })
        .collect();
    let lados = if piezas.is_empty() { columna * 0.06 } else { 0.0 };
    let mut estilo = estilo_de_texto(ajustes, base, lados);
    estilo.push_str(&estilo_de_impresion(
        columna,
        margen,
        &piezas,
        !senales.is_empty(),
    ));
    HojaDocumento {
        nombre: nombre.to_string(),
        estilo,
        cuerpo: pindesk_docs::documento::cuerpo_para_anotar(doc, &imagen_para_la_web),
        capa: dw::capa_de(&piezas, &senales, columna as u32, margen as u32, "d"),
        columna: columna as u32,
        margen: margen as u32,
        tops,
        letra: base as f64,
        fondo: "#ffffff".into(),
        bloques: dw::SELECTOR_MARCADO.into(),
        riel: dw::riel_de(&senales, "d"),
    }
}

// ---------------------------------------------------------------------------
// Lo que pide Swift

#[uniffi::export]
impl Nucleo {
    /// **La pagina web de un PDF**. `paginas`: las hojas que van (desde 0);
    /// vacio, todas. `anotado`: con la tinta y los marcadores. `titulo`: el
    /// que se ve. Bloqueante: fuera del hilo principal.
    pub fn web_de_pdf(
        &self,
        documento: String,
        titulo: String,
        paginas: Vec<u32>,
        anotado: bool,
        fotos: Box<dyn FotoDeHoja>,
    ) -> Result<String, ErrorNucleo> {
        let ruta = PathBuf::from(&documento);
        let bytes = std::fs::read(&ruta)?;
        let cuantas = pindesk_pdf::union::contar_paginas(&bytes).unwrap_or(0);
        let cuales: Vec<usize> = if paginas.is_empty() {
            (0..cuantas as usize).collect()
        } else {
            paginas.iter().map(|p| *p as usize).collect()
        };
        if cuales.is_empty() {
            return Err(ErrorNucleo::Argumento {
                detalle: "el PDF no tiene hojas".into(),
            });
        }
        let ancho = ancho_de_foto(cuales.len());
        let mut hojas = Vec::with_capacity(cuales.len());
        pindesk_pdf::plano::con_cada(&bytes, &cuales, |i, p| {
            let i = i as u32;
            // La forma de la hoja; sin leerla, la de su foto o un A4.
            let mut forma = p
                .as_ref()
                .filter(|p| p.ancho > 0.0 && p.alto > 0.0)
                .map(|p| (p.alto / p.ancho) as f32);
            let plano = p
                .as_ref()
                .filter(|p| p.se_manda_como_lineas())
                .map(|p| pindesk_pdf::plano_web::a_json(p, COLUMNA_PDF as f64));
            let (mut foto, mut texto) = (None, String::new());
            if plano.is_none() {
                texto = p
                    .as_ref()
                    .map(|p| capa_de_texto(p, COLUMNA_PDF as f64))
                    .unwrap_or_default();
                if let Some(b) = fotos.foto(i, ancho) {
                    if forma.is_none()
                        && let Ok(img) = pindesk_codec::imagen::cargar_bytes(&b)
                        && img.ancho > 0
                    {
                        forma = Some(img.alto as f32 / img.ancho as f32);
                    }
                    foto = Some(data_uri("image/jpeg", &b));
                }
            }
            let alto = vista::ANCHO_HOJA * forma.unwrap_or(1.414);
            let tinta = if anotado {
                self.tinta_de_hoja(&ruta, i, alto)
            } else {
                Escena::nueva()
            };
            hojas.push(HojaPdf {
                foto,
                plano,
                texto,
                alto,
                tinta,
                pagina: i,
            });
        });
        let marcas = if anotado {
            self.marcas_del_pdf(&ruta)
        } else {
            String::new()
        };
        let h = hoja_de_pdf(&titulo, &hojas, &marcas);
        pagina(&[HojaDeLaPagina::Documento(&h)], &titulo)
    }

    /// **La pagina web de un Word, un libro o un texto**, como texto de
    /// verdad. `maqueta`: como lo coloco el lector, para que lo anotado caiga
    /// en su parrafo (`None`, desde el chat). Bloqueante.
    pub fn web_de_texto(
        &self,
        documento: String,
        titulo: String,
        anotado: bool,
        maqueta: Option<MaquetaReflujo>,
    ) -> Result<String, ErrorNucleo> {
        let ruta = Path::new(&documento);
        let mut doc = crate::documentos::reflujo::leer_documento(ruta).map_err(|e| ErrorNucleo::Argumento {
            detalle: e.to_string(),
        })?;
        // El titulo que solo es el nombre del fichero no es del documento.
        let del_fichero = pindesk_docs::sin_extension(&pindesk_docs::nombre(ruta));
        if [del_fichero.trim(), pindesk_docs::nombre(ruta).trim()].contains(&doc.titulo.trim()) {
            doc.titulo.clear();
        }
        let mut ajustes = crate::documentos::reflujo::leer_ajustes(self.ruta(), ruta);
        let escena = if anotado && ajustes.letra_fijada() {
            crate::documentos::reflujo::abrir_tinta(self.ruta(), ruta)
                .map(|e| e.escena_entera())
                .unwrap_or_else(|_| Escena::nueva())
        } else {
            Escena::nueva()
        };
        if !anotado {
            ajustes.marcadores.clear();
        }
        let columna = match (&maqueta, ajustes.letra_fijada()) {
            (_, true) => ajustes.columna as f32,
            (Some(m), _) if m.columna > 0.0 => m.columna,
            _ => COLUMNA_DE_TEXTO,
        };
        let base = letra_del_cuerpo(Hoja::de(&documento), &ajustes);
        let h = hoja_de_texto(
            &titulo,
            &doc,
            &ajustes,
            &escena,
            columna,
            base,
            maqueta.as_ref().map(|m| medidas_de(&doc, m)),
        );
        pagina(&[HojaDeLaPagina::Documento(&h)], &titulo)
    }
}

#[uniffi::export]
impl HojaDeCalculo {
    /// **La pagina web del libro**: cada hoja como tabla que sigue
    /// calculando en el navegador, con lo editado.
    pub fn como_web(&self, titulo: String) -> Result<String, ErrorNucleo> {
        let decimal = self.separador();
        let hojas: Vec<HojaTabla> = self.con_las_tablas(|tablas| {
            tablas
                .iter()
                .map(|(nombre, t)| HojaTabla {
                    nombre: nombre.to_string(),
                    fondo: "#ffffff".into(),
                    json: pindesk_proyecto::tabla_web::json(t),
                    estatica: pindesk_proyecto::tabla_web::estatica(
                        t,
                        TOPE_FILAS,
                        TOPE_COLUMNAS,
                        decimal,
                    ),
                    decimal,
                })
                .collect()
        });
        let v: Vec<HojaDeLaPagina<'_>> = hojas.iter().map(HojaDeLaPagina::Tabla).collect();
        pagina(&v, &titulo)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Foto;
    impl FotoDeHoja for Foto {
        fn foto(&self, _: u32, _: u32) -> Option<Vec<u8>> {
            let img = ImagenRgba {
                ancho: 10,
                alto: 20,
                pixeles: vec![200; 10 * 20 * 4],
            };
            pindesk_codec::imagen::codificar_jpg(&img, 80).ok()
        }
    }

    fn muestra(n: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/Tests/PixPinKitTests/Muestras")
            .join(n)
    }

    /// Un almacen de verdad con una copia de la muestra (lo anotado va a su
    /// lado).
    fn con(n: &str) -> (std::sync::Arc<Nucleo>, PathBuf, String) {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let r = std::env::temp_dir().join(format!("pindesk-web-{}-{k}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let doc = r.join(n);
        std::fs::copy(muestra(n), &doc).unwrap();
        let nucleo = Nucleo::abrir(r.display().to_string(), "iPhone".into()).unwrap();
        (nucleo, r, doc.display().to_string())
    }

    /// Para mirarla en un navegador: `PINDESK_WEB_EN=<carpeta>`.
    fn dejar(n: &str, html: &str) {
        if let Ok(c) = std::env::var("PINDESK_WEB_EN") {
            std::fs::write(Path::new(&c).join(n), html).unwrap();
        }
    }

    #[test]
    fn el_pdf_va_con_su_texto_y_lo_anotado_se_puede_quitar() {
        let (n, r, doc) = con("muestra.pdf");
        let ed = n.anotar_hoja(doc.clone(), 1, 1980.0).unwrap();
        ed.herramienta("lapiz".into()).unwrap();
        use crate::editor::FasePuntero::{Mover, Pulsar, Soltar};
        ed.puntero(Pulsar, 200.0, 300.0, None, 0, 1.0);
        for k in 1..=8 {
            ed.puntero(Mover, 200.0 + 60.0 * k as f32, 300.0 + 20.0 * k as f32, None, 0, 1.0);
        }
        ed.puntero(Soltar, 680.0, 460.0, None, 0, 1.0);
        ed.guardar().unwrap();
        let web = |cuales: Vec<u32>, anotado| {
            n.web_de_pdf(doc.clone(), "Muestra".into(), cuales, anotado, Box::new(Foto))
                .unwrap()
        };
        let entera = web(vec![], true);
        dejar("pdf.html", &entera);
        assert_eq!(entera.matches("class=\"hoja-pdf\"").count(), 2);
        assert!(entera.contains("girasol"), "el texto se busca");
        let limpia = web(vec![], false);
        assert!(entera.len() > limpia.len(), "lleva la tinta");
        assert_eq!(web(vec![1], false).matches("class=\"hoja-pdf\"").count(), 1);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn el_word_y_el_libro_van_como_texto_de_verdad() {
        for (m, dice) in [
            ("muestra.docx", "girasolword"),
            ("muestra.epub", "girasollibro"),
            ("muestra.md", "girasolmarkdown"),
        ] {
            let (n, r, doc) = con(m);
            let h = n.web_de_texto(doc, "Muestra".into(), true, None).unwrap();
            dejar(&format!("{m}.html"), &h);
            assert!(h.contains(dice), "{m}");
            assert!(!h.contains("**Markdown**"), "{m}: con su formato");
            assert!(h.contains("<article class=\"doc\""), "{m}");
            let _ = std::fs::remove_dir_all(&r);
        }
    }

    #[test]
    fn el_excel_va_como_tabla_que_calcula() {
        let (n, r, doc) = con("muestra.xlsx");
        let h = n.abrir_libro(doc).unwrap().como_web("Cuentas".into()).unwrap();
        dejar("excel.html", &h);
        assert!(h.contains("data-tipo=\"tabla\""));
        assert!(h.contains("Partida") && h.contains("Importe"));
        let _ = std::fs::remove_dir_all(&r);
    }
}

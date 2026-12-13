//! Las pruebas de Android (`FormatosAntiguosTest.kt` y
//! `HojasAntiguasTest.kt`) portadas. Los fixtures de `pruebas/antiguos/`
//! llevan contenido inventado y los hace `pruebas/hacer-antiguos.sh`
//! (LibreOffice solo como conversor); los demas documentos (un RTF, un ODT,
//! un ODP plano, los `.xlsb`, los Word 95) los escribe la propia prueba.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::hojas::{self, HojaPlana, LibroPlano, Rango, Valor, serie_de_fecha};
use crate::modelo::*;
use crate::{Leido, Motivo};

/// Un PNG de 4×2 pixeles.
pub(crate) fn foto_de_prueba() -> Vec<u8> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAIAAAASFvFNAAAAFElEQVR4nGNk+M/AwMDAxMDAwAAADhgBCWX5sSYAAAAASUVORK5CYII=")
        .expect("base64 de la foto")
}

/// Una carpeta temporal propia de cada prueba, que se borra al terminar.
struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str) -> Carpeta {
        let d = std::env::temp_dir().join(format!(
            "pindesk-antiguos-{nombre}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("carpeta temporal");
        Carpeta(d)
    }

    fn ruta(&self, n: &str) -> PathBuf {
        self.0.join(n)
    }

    fn sub(&self, n: &str) -> PathBuf {
        let d = self.0.join(n);
        std::fs::create_dir_all(&d).expect("subcarpeta");
        d
    }

    /// Copia un fixture con el nombre `como`.
    fn fixture_como(&self, n: &str, como: &str) -> PathBuf {
        let origen = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("pruebas/antiguos")
            .join(n);
        let destino = self.ruta(como);
        std::fs::copy(&origen, &destino).unwrap_or_else(|_| panic!("falta {n}"));
        destino
    }

    fn fixture(&self, n: &str) -> PathBuf {
        self.fixture_como(n, n)
    }

    fn escribir(&self, n: &str, b: &[u8]) -> PathBuf {
        let r = self.ruta(n);
        std::fs::write(&r, b).expect("escribir");
        r
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn zip_con(ruta: &Path, partes: &[(&str, &[u8])]) {
    let f = std::fs::File::create(ruta).expect("zip");
    let mut z = zip::ZipWriter::new(f);
    for (n, b) in partes {
        z.start_file(*n, zip::write::SimpleFileOptions::default())
            .expect("parte");
        z.write_all(b).expect("datos");
    }
    z.finish().expect("fin del zip");
}

fn parte_de_zip(ruta: &Path, n: &str) -> Option<Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(ruta).ok()?).ok()?;
    let mut e = z.by_name(n).ok()?;
    let mut v = Vec::new();
    e.read_to_end(&mut v).ok()?;
    Some(v)
}

fn documento(f: &Path) -> Documento {
    match crate::leer(f) {
        Ok(Leido::DeTexto(d)) => d,
        Ok(_) => panic!("{f:?} no es un documento"),
        Err(m) => panic!("{f:?}: {m:?}"),
    }
}

fn presentacion(f: &Path) -> Presentacion {
    match crate::leer(f) {
        Ok(Leido::DePresentacion(p)) => p,
        Ok(_) => panic!("{f:?} no es una presentacion"),
        Err(m) => panic!("{f:?}: {m:?}"),
    }
}

fn motivo(f: &Path) -> Option<Motivo> {
    crate::leer(f).err()
}

fn parrafos(d: &Documento) -> Vec<&Parrafo> {
    d.bloques
        .iter()
        .filter_map(|b| match b {
            Bloque::Parrafo(p) => Some(p),
            Bloque::Tabla(_) => None,
        })
        .collect()
}

fn tablas(d: &Documento) -> Vec<&Tabla> {
    d.bloques
        .iter()
        .filter_map(|b| match b {
            Bloque::Tabla(t) => Some(t),
            Bloque::Parrafo(_) => None,
        })
        .collect()
}

fn texto_con<'a>(d: &'a Documento, s: &str) -> &'a Texto {
    parrafos(d)
        .into_iter()
        .flat_map(|p| p.tramos.iter())
        .find_map(|t| match t {
            Tramo::Texto(t) if t.texto.contains(s) => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no esta «{s}»"))
}

fn parrafo_con<'a>(d: &'a Documento, s: &str) -> &'a Parrafo {
    parrafos(d)
        .into_iter()
        .find(|p| p.texto().contains(s))
        .unwrap_or_else(|| panic!("no hay parrafo con «{s}»"))
}

fn texto_de_celda(c: &Celda) -> String {
    c.bloques
        .iter()
        .filter_map(|b| match b {
            Bloque::Parrafo(p) => Some(p.texto()),
            Bloque::Tabla(_) => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn imagenes(d: &Documento) -> Vec<&Imagen> {
    parrafos(d)
        .into_iter()
        .flat_map(|p| p.tramos.iter())
        .filter_map(|t| match t {
            Tramo::Imagen(i) => Some(i),
            _ => None,
        })
        .collect()
}

/// Lo que tienen que traer el `.doc`, el `.odt`, el `.fodt` y el `.rtf`
/// hechos del mismo documento inventado.
fn comprobar_el_informe(d: &Documento) {
    assert_eq!(parrafo_con(d, "granja de cometas").titulo, 1);
    assert_eq!(parrafo_con(d, "Cosecha del trimestre").titulo, 2);
    assert!(texto_con(d, "negrita").estilo.negrita);
    assert!(texto_con(d, "cursiva").estilo.cursiva);
    assert!(texto_con(d, "subrayado").estilo.subrayado);
    assert!(!texto_con(d, "Este párrafo").estilo.negrita);
    let grande = &texto_con(d, "Letra grande en rojo").estilo;
    assert!((grande.tamano.expect("tamano") - 20.0).abs() < 0.01);
    assert_eq!(grande.color, Some(0xC01010));
    let papel = parrafo_con(d, "Cometas de papel");
    assert!(!papel.lista.expect("lista").numerada);
    assert!(parrafo_con(d, "Primer paso").lista.expect("lista").numerada);
    assert_eq!(
        parrafo_con(d, "ñandú, pingüino, café").alineacion,
        Alineacion::Centro
    );
    // La tabla: cuatro filas, la ultima con dos celdas unidas.
    let ts = tablas(d);
    assert_eq!(ts.len(), 1);
    let t = ts[0];
    assert_eq!(t.filas.len(), 4);
    let cab: Vec<String> = t.filas[0].celdas.iter().map(texto_de_celda).collect();
    assert_eq!(cab, ["Modelo", "Color", "Unidades"]);
    assert_eq!(texto_de_celda(&t.filas[2].celdas[0]), "Golondrina");
    assert_eq!(t.filas[3].celdas[0].columnas, 2);
    assert_eq!(texto_de_celda(&t.filas[3].celdas[1]), "19");
    // La imagen: un PNG de una pulgada de ancho.
    let img = imagenes(d);
    assert_eq!(img.len(), 1);
    assert_eq!(img[0].extension, "png");
    assert!((img[0].ancho - 72.0).abs() <= 1.0, "{}", img[0].ancho);
    assert!((img[0].alto - 48.0).abs() <= 1.0, "{}", img[0].alto);
}

/// La copia `.docx` la lee el visor de Word de siempre (`pindesk-docs`) y
/// trae lo mismo.
fn comprobar_la_copia(f: &Path, c: &Carpeta) {
    let copia = crate::convertir(f, &c.sub("copias"), "informe").expect("copia");
    assert_eq!(copia.extension().and_then(|e| e.to_str()), Some("docx"));
    let d = pindesk_docs::abrir(&copia).expect("el visor de Word lee la copia");
    let titulo = d
        .bloques
        .iter()
        .find(|b| {
            b.trozos
                .iter()
                .any(|t| t.texto.contains("granja de cometas"))
        })
        .expect("titulo");
    assert_eq!(titulo.clase, pindesk_docs::Clase::Titulo(1));
    let trozo = |s: &str| {
        d.bloques
            .iter()
            .flat_map(|b| b.trozos.iter())
            .find(|t| t.texto.contains(s))
            .unwrap_or_else(|| panic!("la copia no trae «{s}»"))
    };
    assert!(trozo("negrita").estilo.negrita);
    assert!(trozo("cursiva").estilo.cursiva);
    assert!(trozo("subrayado").estilo.subrayado);
    assert!(trozo("ñandú").texto.contains("pingüino"));
    let papel = d
        .bloques
        .iter()
        .find(|b| {
            b.trozos
                .iter()
                .any(|t| t.texto.contains("Cometas de papel"))
        })
        .expect("lista");
    assert_eq!(papel.clase, pindesk_docs::Clase::Lista);
    assert!(
        d.bloques
            .iter()
            .any(|b| b.clase == pindesk_docs::Clase::Fila)
    );
    assert_eq!(d.imagenes.len(), 1);
    let xml = String::from_utf8(parte_de_zip(&copia, "word/document.xml").expect("document.xml"))
        .expect("utf-8");
    assert!(xml.contains("<w:gridSpan w:val=\"2\"/>"));
}

// ------------------------------------------------------------------ Word 97-2003

#[test]
fn un_doc_se_lee_con_texto_formato_listas_tabla_e_imagen() {
    let c = Carpeta::nueva("doc");
    comprobar_el_informe(&documento(&c.fixture("documento.doc")));
}

#[test]
fn un_doc_se_ve_en_el_visor_de_word_por_su_copia_docx() {
    let c = Carpeta::nueva("doc-copia");
    comprobar_la_copia(&c.fixture("documento.doc"), &c);
}

#[test]
fn un_dot_es_un_doc_y_un_doc_que_en_realidad_es_un_rtf_tambien_se_lee() {
    let c = Carpeta::nueva("dot");
    comprobar_el_informe(&documento(
        &c.fixture_como("documento.doc", "plantilla.dot"),
    ));
    comprobar_el_informe(&documento(
        &c.fixture_como("documento.rtf", "en-realidad-rtf.doc"),
    ));
}

// ------------------------------------------------------------------ OpenDocument texto y RTF

#[test]
fn un_odt_se_lee_igual() {
    let c = Carpeta::nueva("odt");
    comprobar_el_informe(&documento(&c.fixture("documento.odt")));
}

#[test]
fn un_fodt_plano_se_lee_igual() {
    let c = Carpeta::nueva("fodt");
    comprobar_el_informe(&documento(&c.fixture("documento.fodt")));
}

#[test]
fn un_rtf_se_lee_igual() {
    let c = Carpeta::nueva("rtf");
    comprobar_el_informe(&documento(&c.fixture("documento.rtf")));
}

#[test]
fn odt_y_rtf_se_ven_en_el_visor_de_word() {
    let c = Carpeta::nueva("odt-rtf-copia");
    comprobar_la_copia(&c.fixture("documento.odt"), &c);
    comprobar_la_copia(&c.fixture("documento.rtf"), &c);
}

#[test]
fn un_odt_escrito_aqui_con_lista_anidada_celdas_unidas_hacia_abajo_e_imagen() {
    let c = Carpeta::nueva("faro");
    let odt = c.fixture("documento.odt");
    let png = {
        let mut z = zip::ZipArchive::new(std::fs::File::open(&odt).expect("odt")).expect("zip");
        let nombre = z
            .file_names()
            .find(|n| n.starts_with("Pictures/"))
            .expect("imagen")
            .to_string();
        let mut v = Vec::new();
        z.by_name(&nombre)
            .expect("parte")
            .read_to_end(&mut v)
            .expect("leer");
        v
    };
    let contenido = r##"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
 xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0"
 xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
 xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:xlink="http://www.w3.org/1999/xlink">
<office:automatic-styles>
 <style:style style:name="T1" style:family="text"><style:text-properties fo:font-weight="bold" fo:color="#336699"/></style:style>
 <text:list-style style:name="L1"><text:list-level-style-number text:level="1"/><text:list-level-style-bullet text:level="2"/></text:list-style>
</office:automatic-styles>
<office:body><office:text>
 <text:h text:outline-level="3">Diario del faro</text:h>
 <text:p>Hoy <text:span text:style-name="T1">sopló</text:span> el<text:s text:c="2"/>viento<text:tab/>fuerte.</text:p>
 <text:list text:style-name="L1"><text:list-item><text:p>Encender la lámpara</text:p>
  <text:list><text:list-item><text:p>Limpiar el cristal</text:p></text:list-item></text:list></text:list-item></text:list>
 <table:table><table:table-column table:number-columns-repeated="2"/>
  <table:table-row><table:table-cell table:number-rows-spanned="2"><text:p>Torre</text:p></table:table-cell><table:table-cell><text:p>Norte</text:p></table:table-cell></table:table-row>
  <table:table-row><table:covered-table-cell/><table:table-cell><text:p>Sur</text:p></table:table-cell></table:table-row>
 </table:table>
 <text:p><draw:frame svg:width="2.54cm" svg:height="1.27cm"><draw:image xlink:href="Pictures/faro.png"/></draw:frame></text:p>
</office:text></office:body></office:document-content>"##;
    let f = c.ruta("faro.odt");
    zip_con(
        &f,
        &[
            ("mimetype", b"application/vnd.oasis.opendocument.text"),
            ("content.xml", contenido.as_bytes()),
            ("Pictures/faro.png", &png),
        ],
    );
    let d = documento(&f);
    let ps = parrafos(&d);
    assert_eq!(ps[0].titulo, 3);
    assert_eq!(ps[1].texto(), "Hoy sopló el  viento\tfuerte.");
    let soplo = &texto_con(&d, "sopló").estilo;
    assert!(soplo.negrita);
    assert_eq!(soplo.color, Some(0x336699));
    let l2 = ps[2].lista.expect("lista");
    assert!(l2.numerada);
    assert_eq!(l2.nivel, 0);
    let l3 = ps[3].lista.expect("lista");
    assert!(!l3.numerada);
    assert_eq!(l3.nivel, 1);
    let t = tablas(&d)[0];
    assert_eq!(t.filas[0].celdas[0].vertical, Union::Empieza);
    assert_eq!(t.filas[1].celdas[0].vertical, Union::Sigue);
    assert_eq!(texto_de_celda(&t.filas[1].celdas[1]), "Sur");
    let ultimo = ps.last().expect("parrafos");
    assert_eq!(ultimo.tramos.len(), 1);
    let Tramo::Imagen(img) = &ultimo.tramos[0] else {
        panic!("tenia que ser una imagen");
    };
    assert!((img.ancho - 72.0).abs() <= 0.5);
}

#[test]
fn un_rtf_escrito_aqui_con_unicode_pagina_de_codigos_tabla_unida_e_imagen() {
    let c = Carpeta::nueva("nota-rtf");
    let hex: String = foto_de_prueba()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let rtf = format!(
        "{{\\rtf1\\ansi\\ansicpg1252\\deff0{{\\fonttbl{{\\f0 Arial;}}{{\\f1 Courier New;}}}}\
{{\\colortbl;\\red0\\green128\\blue0;}}\
{{\\stylesheet{{\\s0 Normal;}}{{\\s1 heading 1;}}}}\
{{\\info{{\\title No se ve}}}}\
\\pard\\s1 Cap\\'edtulo uno\\par\
\\pard\\qr {{\\b negra}} {{\\i\\cf1 verde}} caf\\u233?s \\u8364? {{\\fs40 grande}}\\par\
\\trowd\\clvmgf\\cellx2000\\cellx4000\\pard\\intbl Arriba\\cell Uno\\cell\\row\
\\trowd\\clvmrg\\cellx2000\\cellx4000\\pard\\intbl \\cell Dos\\cell\\row\
\\pard {{\\*\\shppict{{\\pict\\pngblip\\picwgoal1440\\pichgoal720 {hex}}}}}{{\\nonshppict{{\\pict\\wmetafile8 0102}}}}\\par\
{{\\header No sale}}\
}}"
    );
    let f = c.escribir("nota.rtf", rtf.as_bytes());
    let d = documento(&f);
    let ps = parrafos(&d);
    assert_eq!(ps[0].texto(), "Capítulo uno");
    assert_eq!(ps[0].titulo, 1);
    assert_eq!(ps[1].texto(), "negra verde cafés € grande");
    assert_eq!(ps[1].alineacion, Alineacion::Derecha);
    assert!(texto_con(&d, "negra").estilo.negrita);
    assert_eq!(texto_con(&d, "verde").estilo.color, Some(0x008000));
    assert!((texto_con(&d, "grande").estilo.tamano.expect("tamano") - 20.0).abs() < 0.01);
    let t = tablas(&d)[0];
    assert_eq!(t.filas[0].celdas[0].vertical, Union::Empieza);
    assert_eq!(t.filas[1].celdas[0].vertical, Union::Sigue);
    assert_eq!(texto_de_celda(&t.filas[1].celdas[1]), "Dos");
    // Una sola imagen (la de \nonshppict es su copia antigua), de una pulgada por media.
    let imgs = imagenes(&d);
    assert_eq!(imgs.len(), 1);
    assert!((imgs[0].ancho - 72.0).abs() < 0.01);
    assert!((imgs[0].alto - 36.0).abs() < 0.01);
    let t = crate::texto(&f).expect("texto");
    assert!(!t.contains("No se ve") && !t.contains("No sale"));
}

// ------------------------------------------------------------------ presentaciones

fn cajas(d: &Diapositiva) -> Vec<&CajaDeTexto> {
    d.piezas
        .iter()
        .filter_map(|p| match p {
            Pieza::Texto(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn primer_texto(p: &Parrafo) -> &Texto {
    match &p.tramos[0] {
        Tramo::Texto(t) => t,
        _ => panic!("tenia que empezar por texto"),
    }
}

fn comprobar_las_diapositivas(p: &Presentacion) {
    assert_eq!(p.ancho, 9_144_000);
    assert_eq!(p.alto, 6_858_000);
    assert_eq!(p.diapositivas.len(), 3);
    let textos: Vec<Vec<String>> = p
        .diapositivas
        .iter()
        .map(|d| {
            cajas(d)
                .iter()
                .flat_map(|c| c.parrafos.iter().map(Parrafo::texto))
                .collect()
        })
        .collect();
    let tiene = |i: usize, s: &str| textos[i].iter().any(|t| t == s);
    assert!(tiene(0, "Festival de cometas"), "{:?}", textos[0]);
    assert!(tiene(0, "Presentación inventada para las pruebas"));
    for s in [
        "Programa del día",
        "Montaje a las diez",
        "Vuelo libre por la tarde",
    ] {
        assert!(tiene(1, s), "{s}: {:?}", textos[1]);
    }
    let cuerpo: Vec<&Parrafo> = cajas(&p.diapositivas[1])
        .into_iter()
        .flat_map(|c| c.parrafos.iter())
        .collect();
    let vuelo = cuerpo
        .iter()
        .find(|p| p.texto() == "Vuelo libre por la tarde")
        .expect("vuelo");
    assert!(vuelo.lista.is_some());
    assert!(primer_texto(vuelo).estilo.negrita);
    let montaje = cuerpo
        .iter()
        .find(|p| p.texto() == "Montaje a las diez")
        .expect("montaje");
    assert!(!primer_texto(montaje).estilo.negrita);
    let titulo = cajas(&p.diapositivas[1])
        .into_iter()
        .find(|c| c.parrafos.iter().any(|pp| pp.texto() == "Programa del día"))
        .expect("titulo");
    assert!(
        (primer_texto(&titulo.parrafos[0])
            .estilo
            .tamano
            .expect("tamano")
            - 44.0)
            .abs()
            <= 0.5
    );
    // La foto, en su sitio (2 pulgadas a la izquierda, 2,5 arriba, 3 de ancho).
    let fotos: Vec<(&Caja, &Imagen)> = p.diapositivas[2]
        .piezas
        .iter()
        .filter_map(|p| match p {
            Pieza::Foto { caja, imagen } => Some((caja, imagen)),
            _ => None,
        })
        .collect();
    assert_eq!(fotos.len(), 1);
    let (caja, imagen) = fotos[0];
    assert_eq!(imagen.extension, "png");
    assert_eq!(caja.x, 1_828_800);
    assert_eq!(caja.y, 2_286_000);
    assert!((caja.ancho - 2_743_200).abs() <= 2000, "{}", caja.ancho);
    let suelto = cajas(&p.diapositivas[2])
        .into_iter()
        .find(|c| {
            c.parrafos
                .iter()
                .any(|pp| pp.texto() == "Texto suelto bajo la foto")
        })
        .expect("suelto");
    assert!(
        (primer_texto(&suelto.parrafos[0])
            .estilo
            .tamano
            .expect("tamano")
            - 28.0)
            .abs()
            <= 0.5
    );
    assert_eq!(suelto.relleno, None);
}

#[test]
fn un_ppt_se_lee_con_sus_diapositivas_texto_vinetas_e_imagen_en_su_sitio() {
    let c = Carpeta::nueva("ppt");
    comprobar_las_diapositivas(&presentacion(&c.fixture("presentacion.ppt")));
}

#[test]
fn un_odp_se_lee_igual() {
    let c = Carpeta::nueva("odp");
    comprobar_las_diapositivas(&presentacion(&c.fixture("presentacion.odp")));
}

fn recorrer_pagina(
    elementos: &[pindesk_office::Elemento],
    todo: &mut String,
    fotos: &mut usize,
    contar: bool,
) {
    for e in elementos {
        match e {
            pindesk_office::Elemento::Texto(t) => {
                todo.push_str(&t.texto);
                todo.push(' ');
            }
            pindesk_office::Elemento::Imagen { .. } if contar => *fotos += 1,
            pindesk_office::Elemento::Grupo { elementos, .. }
            | pindesk_office::Elemento::Efecto { elementos, .. } => {
                recorrer_pagina(elementos, todo, fotos, contar)
            }
            _ => {}
        }
    }
}

#[test]
fn la_copia_pptx_la_lee_el_visor_de_diapositivas() {
    let c = Carpeta::nueva("pptx-copia");
    for n in ["presentacion.ppt", "presentacion.odp"] {
        let copia = crate::convertir(&c.fixture(n), &c.sub(&format!("d-{n}")), "p").expect("copia");
        assert_eq!(copia.extension().and_then(|e| e.to_str()), Some("pptx"));
        let mut doc = pindesk_office::Documento::abrir(&copia).expect("el visor lee la copia");
        assert_eq!(doc.tipo(), pindesk_office::Tipo::PowerPoint);
        assert_eq!(doc.total(), 3, "{n}");
        let medidor = pindesk_office::MedidorFijo::default();
        let mut todo = String::new();
        let mut fotos = 0;
        for k in 0..3 {
            let pg = doc.pagina(k, &medidor).expect("diapositiva");
            recorrer_pagina(&pg.elementos, &mut todo, &mut fotos, k == 2);
        }
        assert!(todo.contains("Festival"), "{n}: {todo}");
        assert!(todo.contains("Vuelo"), "{n}: {todo}");
        assert_eq!(fotos, 1, "{n}");
    }
}

#[test]
fn un_fodp_plano_escrito_aqui_con_notas() {
    let c = Carpeta::nueva("fodp");
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
 xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"
 xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"
 xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" office:mimetype="application/vnd.oasis.opendocument.presentation">
<office:body><office:presentation>
 <draw:page draw:name="p1">
  <draw:frame presentation:class="title" svg:x="1cm" svg:y="1cm" svg:width="20cm" svg:height="3cm"><draw:text-box><text:p>Mareas de enero</text:p></draw:text-box></draw:frame>
  <presentation:notes><draw:frame presentation:class="notes" svg:width="10cm" svg:height="5cm"><draw:text-box><text:p>Recordar la luna llena</text:p></draw:text-box></draw:frame></presentation:notes>
 </draw:page>
</office:presentation></office:body></office:document>"#;
    let f = c.escribir("mareas.fodp", xml.as_bytes());
    let p = presentacion(&f);
    assert_eq!(p.diapositivas.len(), 1);
    let d = &p.diapositivas[0];
    let cs = cajas(d);
    assert_eq!(cs.len(), 1);
    assert!(cs[0].es_titulo);
    assert_eq!(cs[0].parrafos.len(), 1);
    assert_eq!(cs[0].parrafos[0].texto(), "Mareas de enero");
    let x = (72.0 / 2.54 * 12700.0) as i64;
    assert!((cs[0].caja.x - x).abs() <= 20, "{}", cs[0].caja.x);
    assert_eq!(d.notas, "Recordar la luna llena");
    // Y la copia lleva las notas del orador.
    let copia = crate::convertir(&f, &c.sub("copia"), "mareas").expect("copia");
    let notas = parte_de_zip(&copia, "ppt/notesSlides/notesSlide1.xml").expect("notas");
    assert!(String::from_utf8_lossy(&notas).contains("luna llena"));
}

// ------------------------------------------------------------------ danados y cifrados

#[test]
fn con_contrasena_se_dice_sin_intentar_leerlo() {
    let c = Carpeta::nueva("cifrados");
    for n in ["cifrado.doc", "cifrado.odt", "cifrado.odp", "cifrado.ppt"] {
        assert_eq!(motivo(&c.fixture(n)), Some(Motivo::Cifrado), "{n}");
    }
    assert_eq!(
        crate::convertir(&c.fixture("cifrado.doc"), &c.sub("x"), "x"),
        Err(Motivo::Cifrado)
    );
    assert_eq!(Motivo::Cifrado.clave(), "antiguo-con-clave");
}

#[test]
fn danado_se_dice_sin_colgarse() {
    let c = Carpeta::nueva("danados");
    let doc = std::fs::read(c.fixture("documento.doc")).expect("doc");
    // Cortado a la mitad: los sectores apuntan fuera.
    let cortado = c.escribir("cortado.doc", &doc[..doc.len() / 3]);
    assert_eq!(motivo(&cortado), Some(Motivo::Danado));
    // Con la firma de OLE y el resto basura.
    let mut basura: Vec<u8> = (0..5000).map(|i| (i * 31 + 7) as u8).collect();
    basura[..8].copy_from_slice(&doc[..8]);
    assert_eq!(
        motivo(&c.escribir("basura.ppt", &basura)),
        Some(Motivo::Danado)
    );
    // Binario que no es nada.
    let ruido: Vec<u8> = (0..3000).map(|i| ((i * 7) ^ 0x55) as u8).collect();
    assert_eq!(
        motivo(&c.escribir("ruido.doc", &ruido)),
        Some(Motivo::Danado)
    );
    // Un ZIP sin content.xml.
    let z = c.ruta("vacio.odt");
    zip_con(&z, &[("nada.txt", &[1])]);
    assert_eq!(motivo(&z), Some(Motivo::Danado));
    // Un RTF que anida sin fin.
    let pozo = format!("{{\\rtf1 {}", "{".repeat(20_000));
    assert_eq!(
        motivo(&c.escribir("pozo.rtf", pozo.as_bytes())),
        Some(Motivo::Danado)
    );
    // Un ODT con el XML roto.
    let roto = c.ruta("roto.odt");
    zip_con(
        &roto,
        &[("content.xml", b"<office:document-content><sin cerrar")],
    );
    assert_eq!(motivo(&roto), Some(Motivo::Danado));
    // Con bytes del .ppt cambiados a trozos tampoco se cae (lee o avisa).
    let ppt = std::fs::read(c.fixture("presentacion.ppt")).expect("ppt");
    for k in 1..=6u64 {
        let mut malo = ppt.clone();
        let mut x = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for _ in 0..400 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let i = 512 + (x as usize) % (malo.len() - 512);
            malo[i] = (x >> 32) as u8;
        }
        let _ = crate::leer(&c.escribir(&format!("malo{k}.ppt"), &malo));
        let _ = crate::convertir(
            &c.escribir(&format!("malo{k}.ppt"), &malo),
            &c.sub("m"),
            "m",
        );
    }
    // Y lo mismo con el .doc.
    for k in 1..=6u64 {
        let mut malo = doc.clone();
        let mut x = k.wrapping_mul(0xD1B5_4A32_D192_ED03);
        for _ in 0..400 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let i = 512 + (x as usize) % (malo.len() - 512);
            malo[i] = (x >> 32) as u8;
        }
        let _ = crate::convertir(
            &c.escribir(&format!("malo{k}.doc"), &malo),
            &c.sub("m"),
            "d",
        );
    }
}

#[test]
fn un_doc_vacio_o_con_texto_llano_renombrado_no_falla() {
    let c = Carpeta::nueva("llano");
    assert!(documento(&c.escribir("vacio.doc", &[])).bloques.is_empty());
    let d = documento(&c.escribir("llano.doc", "Hola\nAdiós".as_bytes()));
    assert_eq!(parrafos(&d)[0].texto(), "Hola");
    assert_eq!(parrafos(&d)[1].texto(), "Adiós");
}

#[test]
fn el_texto_llano_sirve_para_el_indice_del_asistente() {
    let c = Carpeta::nueva("indice");
    let t = crate::texto(&c.fixture("documento.doc")).expect("texto");
    assert!(t.contains("granja de cometas") && t.contains("Golondrina") && t.contains("pingüino"));
    assert!(
        crate::texto(&c.fixture("presentacion.ppt"))
            .expect("texto")
            .contains("Vuelo libre por la tarde")
    );
    assert_eq!(crate::texto(&c.fixture("cifrado.doc")), None);
}

#[test]
fn a_donde_va_cada_extension() {
    for n in ["doc", "DOT", "odt", "ott", "fodt", "rtf"] {
        assert_eq!(crate::destino(n), Some("docx"), "{n}");
    }
    for n in ["ppt", "pps", "pot", "odp", "otp", "fodp"] {
        assert_eq!(crate::destino(n), Some("pptx"), "{n}");
    }
    for n in ["ods", "ots", "fods", "xlsb"] {
        assert_eq!(crate::destino(n), Some("xlsx"), "{n}");
    }
    // Y lo de fuera sigue fuera.
    for n in ["wps", "docx", "xls", "pdf", ""] {
        assert_eq!(crate::destino(n), None, "{n}");
    }
}

// ------------------------------------------------------------------ hojas

fn celda<'a>(h: &'a HojaPlana, r: &str) -> &'a hojas::CeldaDeHoja {
    h.celdas
        .iter()
        .find(|c| format!("{}{}", hojas::columna(c.col), c.fila + 1) == r)
        .unwrap_or_else(|| panic!("no esta {r}"))
}

fn libro(f: &Path) -> LibroPlano {
    match hojas::leer(f) {
        Ok(l) => l.libro.expect("libro"),
        Err(m) => panic!("{f:?}: {m:?}"),
    }
}

/// Lo que trae el libro inventado, venga del `.ods` o del `.fods`.
fn comprobar_el_libro(l: &LibroPlano) {
    let nombres: Vec<&str> = l.hojas.iter().map(|h| h.nombre.as_str()).collect();
    assert_eq!(nombres, ["Ventas", "Notas"]);
    let v = &l.hojas[0];
    assert_eq!(celda(v, "A2").valor, Valor::Texto("Cometa".into()));
    // La formula, con su ultimo valor y su texto en Excel.
    assert_eq!(celda(v, "D2").valor, Valor::Numero(37.5));
    assert_eq!(celda(v, "D2").formula.as_deref(), Some("B2*C2"));
    assert_eq!(celda(v, "D4").valor, Valor::Numero(60.0));
    // La fecha: numero de serie con su formato.
    assert_eq!(celda(v, "E2").valor, Valor::Numero(46095.0));
    assert_eq!(celda(v, "E2").estilo.formato.as_deref(), Some("dd/mm/yyyy"));
    assert_eq!(celda(v, "F2").estilo.formato.as_deref(), Some("0%"));
    let g3 = celda(v, "G3").estilo.formato.clone().unwrap_or_default();
    assert!(g3.contains(";[Red]"), "{g3}");
    // La cabecera: negrita blanca sobre azul, centrada, con bordes.
    let cab = &celda(v, "A1").estilo;
    assert!(cab.letra.as_ref().expect("letra").negrita);
    assert_eq!(cab.relleno.expect("relleno").rgb, Some(0x1E5AC8));
    assert_eq!(cab.horizontal, Some("center"));
    assert_eq!(celda(v, "B2").estilo.bordes, 15);
    assert!(celda(v, "A4").estilo.letra.as_ref().expect("letra").cursiva);
    // Unidas, anchos, ocultas, ajuste y alto.
    assert!(
        v.unidas.contains(&Rango {
            fila0: 3,
            col0: 0,
            fila1: 3,
            col1: 2
        }),
        "{:?}",
        v.unidas
    );
    assert!((v.anchos[&0] - 18.0).abs() <= 0.6, "{}", v.anchos[&0]);
    assert!(v.ocultas.contains(&7));
    assert!(celda(v, "A6").estilo.ajustar);
    assert!((v.altos[&5] - 45.0).abs() <= 0.5, "{:?}", v.altos);
    let n = &l.hojas[1];
    assert_eq!(celda(n, "B2").valor, Valor::Numero(42.0));
    assert_eq!(celda(n, "B3").valor, Valor::Numero(120.0));
    assert_eq!(celda(n, "B3").formula.as_deref(), Some("Ventas!D4*2"));
    let Valor::Numero(b4) = celda(n, "B4").valor else {
        panic!("B4 tenia que ser un numero");
    };
    assert!((b4 - 0.4375).abs() < 1e-9);
    assert_eq!(celda(n, "B4").estilo.formato.as_deref(), Some("hh:mm"));
    assert!(l.texto_llano().contains("Segunda hoja inventada"));
}

#[test]
fn un_ods_se_lee_con_valores_formulas_fechas_formatos_estilos_unidas_y_anchos() {
    let c = Carpeta::nueva("ods");
    comprobar_el_libro(&libro(&c.fixture("libro.ods")));
}

#[test]
fn un_fods_plano_trae_lo_mismo() {
    let c = Carpeta::nueva("fods");
    comprobar_el_libro(&libro(&c.fixture("libro.fods")));
}

#[test]
fn un_ots_es_un_ods() {
    let c = Carpeta::nueva("ots");
    comprobar_el_libro(&libro(&c.fixture_como("libro.ods", "plantilla.ots")));
}

#[test]
fn la_copia_xlsx_la_entiende_el_visor_de_hojas_con_lo_mismo_dentro() {
    let c = Carpeta::nueva("xlsx-copia");
    let copia =
        crate::convertir(&c.fixture("libro.ods"), &c.sub("copias"), "libro").expect("copia");
    assert_eq!(copia.extension().and_then(|e| e.to_str()), Some("xlsx"));
    let hoja = String::from_utf8(parte_de_zip(&copia, "xl/worksheets/sheet1.xml").expect("hoja"))
        .expect("utf-8");
    assert!(hoja.contains("<mergeCell ref=\"A4:C4\"/>"));
    assert!(hoja.contains("<f>B2*C2</f><v>37.5</v>"));
    assert!(hoja.contains("hidden=\"1\""));
    let estilos =
        String::from_utf8(parte_de_zip(&copia, "xl/styles.xml").expect("estilos")).expect("utf-8");
    assert!(estilos.contains("formatCode=\"dd/mm/yyyy\""));
    assert!(estilos.contains("rgb=\"FF1E5AC8\""));
    // El visor de hojas de siempre (otro codigo) lo lee igual.
    let l = pindesk_hojas::libro::Libro::abrir(&copia, Default::default()).expect("abre");
    let nombres: Vec<&str> = l.hojas.iter().map(|h| h.nombre.as_str()).collect();
    assert_eq!(nombres, ["Ventas", "Notas"]);
    let mut h = l.abrir_hoja(0);
    h.cargar_todo();
    let a2 = h.celda(1, 0).expect("A2");
    assert_eq!(l.texto_crudo(&h, a2), "Cometa");
    let d2 = h.celda(1, 3).expect("D2");
    assert_eq!(l.texto_crudo(&h, d2), "37.5");
}

#[test]
fn un_xlsb_con_estilos_unidas_anchos_y_fecha_se_pasa_entero() {
    let c = Carpeta::nueva("xlsb-estilos");
    let f = c.ruta("cuentas.xlsb");
    xlsb_con_estilos(&f);
    let l = libro(&f);
    let nombres: Vec<&str> = l.hojas.iter().map(|h| h.nombre.as_str()).collect();
    assert_eq!(nombres, ["Gastos", "Oculta"]);
    assert!(l.hojas[1].oculta);
    let h = &l.hojas[0];
    assert_eq!(celda(h, "A1").valor, Valor::Texto("Concepto".into()));
    let a1 = &celda(h, "A1").estilo;
    assert!(a1.letra.as_ref().expect("letra").negrita);
    assert_eq!(a1.relleno.expect("relleno").rgb, Some(0xFFCC00));
    assert_eq!(a1.bordes, 15);
    assert_eq!(a1.horizontal, Some("center"));
    assert_eq!(celda(h, "B2").valor, Valor::Numero(46095.0));
    assert_eq!(celda(h, "B2").estilo.formato.as_deref(), Some("dd/mm/yyyy"));
    // La formula, con su ultimo valor (BIFF12 la trae compilada: solo el valor).
    assert_eq!(celda(h, "C2").valor, Valor::Numero(37.5));
    assert_eq!(celda(h, "D2").valor, Valor::Logico(true));
    assert_eq!(celda(h, "E2").valor, Valor::Error("#DIV/0!".into()));
    assert!(h.unidas.contains(&Rango {
        fila0: 2,
        col0: 0,
        fila1: 2,
        col1: 2
    }));
    assert!((h.anchos[&0] - 20.0).abs() < 0.01);
    assert!(h.ocultas.contains(&3));
    assert!((h.altos[&1] - 30.0).abs() < 0.01);
    // Y su copia lleva el tema del original.
    let copia = hojas::convertir(&f, &c.sub("x"), "c").expect("copia");
    assert!(parte_de_zip(&copia, "xl/theme/theme1.xml").is_some());
    assert!(pindesk_hojas::libro::Libro::abrir(&copia, Default::default()).is_ok());
}

#[test]
fn el_xlsb_minimo_de_siempre_tambien() {
    let c = Carpeta::nueva("xlsb-min");
    let f = c.ruta("min.xlsb");
    xlsb_de_prueba(&f);
    let l = libro(&f);
    assert_eq!(l.hojas.len(), 2);
    let h = &l.hojas[0];
    assert_eq!(celda(h, "A1").valor, Valor::Texto("Concepto".into()));
    assert_eq!(celda(h, "A2").valor, Valor::Texto("Tornillos".into()));
    assert_eq!(celda(h, "B2").valor, Valor::Numero(12.5));
    assert_eq!(celda(h, "C2").valor, Valor::Numero(250.0));
    assert_eq!(celda(h, "B3").valor, Valor::Numero(1.5));
    assert_eq!(celda(h, "D2").valor, Valor::Numero(37.5));
    assert_eq!(celda(h, "E2").estilo.formato.as_deref(), Some("dd/mm/yyyy"));
    assert_eq!(celda(h, "F2").valor, Valor::Logico(true));
    assert_eq!(
        celda(&l.hojas[1], "A1").valor,
        Valor::Texto("Segunda".into())
    );
    assert_eq!(l.hojas[1].nombre, "Resumen");
    // Danado: aviso, no un cuelgue.
    let roto = c.ruta("roto.xlsb");
    zip_con(&roto, &[("xl/workbook.bin", &[0xFF, 0xFF, 0xFF, 0xFF, 5])]);
    assert_eq!(hojas::leer(&roto).err(), Some(Motivo::Danado));
}

#[test]
fn danado_cifrado_o_enorme_se_dice_sin_colgarse() {
    let c = Carpeta::nueva("hojas-mal");
    let motivo = |f: &Path| hojas::convertir(f, &c.0, "x").err();
    let ods = std::fs::read(c.fixture("libro.ods")).expect("ods");
    assert_eq!(
        motivo(&c.escribir("cortado.ods", &ods[..ods.len() / 2])),
        Some(Motivo::Danado)
    );
    assert_eq!(
        motivo(&c.escribir("basura.fods", b"<office:document><office:body><table:table")),
        Some(Motivo::Danado)
    );
    assert_eq!(motivo(&c.escribir("vacio.ods", &[])), Some(Motivo::Danado));
    let cifrado = c.ruta("cifrado.ods");
    zip_con(
        &cifrado,
        &[
            ("content.xml", &[7u8; 64]),
            (
                "META-INF/manifest.xml",
                b"<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\"><manifest:file-entry manifest:full-path=\"content.xml\"><manifest:encryption-data/></manifest:file-entry></manifest:manifest>",
            ),
        ],
    );
    assert_eq!(motivo(&cifrado), Some(Motivo::Cifrado));
    // Mas de un millon de celdas: demasiado grande, y se dice (sin quedarse sin memoria).
    let mut enorme = String::from(
        "<?xml version=\"1.0\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\"><office:body><office:spreadsheet><table:table table:name=\"G\">",
    );
    for i in 0..210_000 {
        enorme.push_str("<table:table-row>");
        for _ in 0..5 {
            enorme.push_str(&format!(
                "<table:table-cell office:value-type=\"float\" office:value=\"{i}\"/>"
            ));
        }
        enorme.push_str("</table:table-row>");
    }
    enorme.push_str("</table:table></office:spreadsheet></office:body></office:document>");
    assert_eq!(
        motivo(&c.escribir("enorme.fods", enorme.as_bytes())),
        Some(Motivo::Grande)
    );
}

#[test]
fn un_xlsx_o_un_xls_con_nombre_de_ods_se_ve_tal_cual() {
    let c = Carpeta::nueva("disfrazados");
    let xlsx = hojas::convertir(&c.fixture("libro.ods"), &c.sub("a"), "libro").expect("copia");
    let disfrazado = c.ruta("disfrazado.ods");
    std::fs::copy(&xlsx, &disfrazado).expect("copiar");
    let d = hojas::convertir(&disfrazado, &c.sub("b"), "d").expect("tal cual");
    assert_eq!(d.extension().and_then(|e| e.to_str()), Some("xlsx"));
    let viejo = c.fixture_como("libro.xls", "viejo.ods");
    let v = hojas::convertir(&viejo, &c.sub("c"), "v").expect("tal cual");
    assert_eq!(v.extension().and_then(|e| e.to_str()), Some("xls"));
}

#[test]
fn una_fila_repetida_y_celdas_repetidas_se_copian_sin_pasarse_con_las_vacias() {
    let c = Carpeta::nueva("repes");
    let f = c.escribir(
        "repes.fods",
        br#"<?xml version="1.0"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet><table:table table:name="R">
            <table:table-row table:number-rows-repeated="3"><table:table-cell table:number-columns-repeated="2" office:value-type="string"><text:p>x</text:p></table:table-cell></table:table-row>
            <table:table-row table:number-rows-repeated="1048570"><table:table-cell table:number-columns-repeated="1024"/></table:table-row>
            </table:table></office:spreadsheet></office:body></office:document>"#,
    );
    let l = libro(&f);
    assert_eq!(l.hojas.len(), 1);
    let h = &l.hojas[0];
    assert_eq!(h.celdas.len(), 6);
    assert_eq!(celda(h, "B3").valor, Valor::Texto("x".into()));
}

// ------------------------------------------------------------------ lo que llega sin extension

#[test]
fn sin_extension_se_reconoce_por_dentro() {
    let c = Carpeta::nueva("huella");
    let casos = [
        ("documento.doc", "doc"),
        ("documento.odt", "odt"),
        ("documento.rtf", "rtf"),
        ("documento.fodt", "fodt"),
        ("presentacion.ppt", "ppt"),
        ("presentacion.odp", "odp"),
        ("libro.xls", "xls"),
        ("libro.ods", "ods"),
        ("libro.fods", "fods"),
    ];
    for (n, ext) in casos {
        let sin = c.fixture_como(n, &format!("sin-nombre-{ext}"));
        assert_eq!(crate::huella::extension(&sin), Some(ext), "{n}");
    }
    let xlsb = c.ruta("bin");
    xlsb_de_prueba(&xlsb);
    assert_eq!(crate::huella::extension(&xlsb), Some("xlsb"));
    let ruido: Vec<u8> = (0..5000).map(|i| (i * 31) as u8).collect();
    assert_eq!(crate::huella::extension(&c.escribir("ruido", &ruido)), None);
    assert_eq!(crate::huella::extension(&c.ruta("no-existe")), None);
    // Sin extension se convierte igual, a lo que le toca.
    let sin = c.fixture_como("documento.odt", "adjunto");
    assert_eq!(crate::que_es(&sin), Some("docx"));
    let copia = crate::convertir(&sin, &c.sub("copia"), "a").expect("copia");
    assert_eq!(copia.extension().and_then(|e| e.to_str()), Some("docx"));
    let sin = c.fixture_como("libro.ods", "hoja");
    assert_eq!(crate::que_es(&sin), Some("xlsx"));
    // Con una extension que no es de oficina no se mira dentro.
    assert_eq!(
        crate::que_es(&c.fixture_como("libro.ods", "hoja.txt")),
        None
    );
}

#[test]
fn un_doc_enrevesado_con_tabla_dentro_de_tabla_tres_niveles_de_titulo_listas_anidadas_e_imagen() {
    let c = Carpeta::nueva("complejo");
    let f = c.fixture("complejo.doc");
    let d = documento(&f);
    let ps = parrafos(&d);
    assert_eq!(parrafo_con(&d, "Manual inventado").titulo, 1);
    assert_eq!(parrafo_con(&d, "Tabla con otra dentro").titulo, 3);
    assert_eq!(
        ps.iter()
            .filter(|p| p.texto().starts_with("Capítulo") && p.titulo == 2)
            .count(),
        3
    );
    assert!(
        ps.iter()
            .find(|p| p.texto() == "Sub uno")
            .expect("Sub uno")
            .lista
            .is_some()
    );
    assert!(
        ps.iter()
            .any(|p| p.tramos.iter().any(|t| matches!(t, Tramo::Imagen(_))))
    );
    let texto = d.texto_llano();
    assert!(
        texto.contains("Interior 2")
            && texto.contains("Fila unida")
            && texto.contains("FIN DEL DOCUMENTO"),
        "{texto}"
    );
    let copia = crate::convertir(&f, &c.sub("cx"), "c").expect("copia");
    assert_eq!(copia.extension().and_then(|e| e.to_str()), Some("docx"));
    assert!(pindesk_docs::abrir(&copia).is_ok());
}

// ------------------------------------------------------------------ Word 6/95

#[test]
fn un_word_95_guardado_rapido_se_lee_por_su_tabla_de_piezas_con_el_resultado_de_los_campos() {
    let c = Carpeta::nueva("w95");
    // Dos piezas fuera de orden en el flujo, un campo (codigo oculto, resultado visible) y una celda.
    let parte1: Vec<u8> = "Carta inventada del faro\rPágina \u{13} PAGE \u{14}1\u{15} de prueba\r"
        .chars()
        .map(|ch| ch as u32 as u8)
        .collect();
    let parte2 = encoding_rs::WINDOWS_1252
        .encode("Celda uno\u{7}Celda dos\u{7}\rAdiós, señora\r")
        .0
        .into_owned();
    let mut wd = vec![0u8; 4096];
    let i32_ = |wd: &mut Vec<u8>, o: usize, v: i32| wd[o..o + 4].copy_from_slice(&v.to_le_bytes());
    let u16_ = |wd: &mut Vec<u8>, o: usize, v: u16| wd[o..o + 2].copy_from_slice(&v.to_le_bytes());
    u16_(&mut wd, 0, 0xA5DC);
    u16_(&mut wd, 2, 0x65);
    u16_(&mut wd, 0x0A, 0x0004);
    let ccp = (parte1.len() + parte2.len()) as i32;
    i32_(&mut wd, 0x34, ccp);
    let (fc2, fc1) = (0x600usize, 0x800usize);
    wd[fc2..fc2 + parte2.len()].copy_from_slice(&parte2);
    wd[fc1..fc1 + parte1.len()].copy_from_slice(&parte1);
    // Clx: un Prc de relleno y la tabla de piezas (cp0, cp1, cp2; dos Pcd de 8 bytes).
    let clx = 0xA00usize;
    let mut o = clx;
    wd[o] = 1;
    o += 1;
    u16_(&mut wd, o, 2);
    o += 2;
    o += 2;
    wd[o] = 2;
    o += 1;
    i32_(&mut wd, o, 3 * 4 + 2 * 8);
    o += 4;
    i32_(&mut wd, o, 0);
    i32_(&mut wd, o + 4, parte1.len() as i32);
    i32_(&mut wd, o + 8, ccp);
    o += 12;
    u16_(&mut wd, o, 0);
    i32_(&mut wd, o + 2, fc1 as i32);
    u16_(&mut wd, o + 6, 0);
    o += 8;
    u16_(&mut wd, o, 0);
    i32_(&mut wd, o + 2, fc2 as i32);
    u16_(&mut wd, o + 6, 0);
    o += 8;
    i32_(&mut wd, 0x1A2, clx as i32);
    i32_(&mut wd, 0x1A6, (o - clx) as i32);
    let f = c.escribir("carta95.doc", &cfb_de_prueba(&[("WordDocument", &wd)]));
    let d = documento(&f);
    let lineas: Vec<String> = parrafos(&d).iter().map(|p| p.texto()).collect();
    assert_eq!(lineas[0], "Carta inventada del faro");
    assert_eq!(lineas[1], "Página 1 de prueba");
    assert_eq!(lineas[2], "Celda uno\tCelda dos");
    assert_eq!(lineas[3], "Adiós, señora");
    // Y su copia .docx se escribe.
    let copia = crate::convertir(&f, &c.sub("w95"), "c").expect("copia");
    assert_eq!(copia.extension().and_then(|e| e.to_str()), Some("docx"));
}

#[test]
fn un_word_95_sin_piezas_se_lee_de_corrido_y_un_word_2_se_dice_antiguo() {
    let c = Carpeta::nueva("w6");
    let texto = encoding_rs::WINDOWS_1252
        .encode("Hola desde Word 6\rSegunda línea\r")
        .0
        .into_owned();
    let mut wd = vec![0u8; 2048];
    let i32_ = |wd: &mut Vec<u8>, o: usize, v: i32| wd[o..o + 4].copy_from_slice(&v.to_le_bytes());
    wd[0] = 0xDC;
    wd[1] = 0xA5;
    wd[2] = 0x65;
    wd[0x300..0x300 + texto.len()].copy_from_slice(&texto);
    i32_(&mut wd, 0x18, 0x300);
    i32_(&mut wd, 0x1C, 0x300 + texto.len() as i32 + 50);
    i32_(&mut wd, 0x34, texto.len() as i32);
    let f = c.escribir("w6.doc", &cfb_de_prueba(&[("WordDocument", &wd)]));
    let ps: Vec<String> = parrafos(&documento(&f))
        .iter()
        .map(|p| p.texto())
        .filter(|t| !t.is_empty())
        .collect();
    assert_eq!(ps, ["Hola desde Word 6", "Segunda línea"]);
    wd[0] = 0x9B;
    let w2 = c.escribir("w2.doc", &cfb_de_prueba(&[("WordDocument", &wd)]));
    assert_eq!(motivo(&w2), Some(Motivo::Version));
}

// ------------------------------------------------------------------ piezas sueltas

#[test]
fn formulas_de_opendocument_en_sintaxis_de_excel() {
    use crate::hojas::formula_a_excel;
    assert_eq!(
        formula_a_excel("of:=SUM([.D2:.D3])").as_deref(),
        Some("SUM(D2:D3)")
    );
    assert_eq!(
        formula_a_excel("of:=[$Notas.B2]*2").as_deref(),
        Some("Notas!B2*2")
    );
    assert_eq!(
        formula_a_excel("of:=[$'Mi hoja'.A1:.B2]").as_deref(),
        Some("'Mi hoja'!A1:B2")
    );
    assert_eq!(
        formula_a_excel("of:=IF([.A1]>0;\"sí;no\";[.B1])").as_deref(),
        Some("IF(A1>0,\"sí;no\",B1)")
    );
    assert_eq!(formula_a_excel("sin igual"), None);
}

#[test]
fn fechas_y_horas_como_numero_de_serie() {
    assert_eq!(serie_de_fecha::de_iso("2026-03-14"), Some(46095.0));
    assert!((serie_de_fecha::de_iso("2026-03-14T12:00:00").expect("fecha") - 46095.5).abs() < 1e-9);
    assert!((serie_de_fecha::de_duracion("PT10H30M00S").expect("hora") - 0.4375).abs() < 1e-9);
    assert!((serie_de_fecha::de_duracion("P1DT6H").expect("hora") - 1.25).abs() < 1e-9);
    assert_eq!(serie_de_fecha::de_iso("ayer"), None);
    assert_eq!(serie_de_fecha::de_iso("2026-02-30"), None);
    assert_eq!(serie_de_fecha::de_iso("1900-01-01"), Some(2.0));
}

#[test]
fn nombres_de_hoja_que_acepta_excel() {
    let n = hojas::nombres_validos(&["A/B".into(), String::new(), "a:b".into(), "x".repeat(40)]);
    assert_eq!(n, ["A B", "Hoja2", "a b (2)", &"x".repeat(31)]);
    assert!(!hojas::nombres_validos(&["[raro]".into()])[0].contains('['));
    assert_eq!(hojas::columna(0), "A");
    assert_eq!(hojas::columna(26), "AA");
    assert_eq!(hojas::columna(16383), "XFD");
}

// ------------------------------------------------------------------ constructores de prueba

/// Un archivo compuesto (CFB v3) minimo: sectores de 512, un sector de FAT,
/// flujos de 4 KB o mas.
pub(crate) fn cfb_de_prueba(flujos: &[(&str, &[u8])]) -> Vec<u8> {
    let datos: Vec<(&str, Vec<u8>)> = flujos
        .iter()
        .map(|(n, b)| {
            let mut v = b.to_vec();
            if v.len() < 4096 {
                v.resize(4096, 0);
            }
            (*n, v)
        })
        .collect();
    let dir_sectores = (datos.len() + 1).div_ceil(4);
    let mut siguiente = 1 + dir_sectores;
    let mut inicios = Vec::new();
    let mut fat = [-1i32; 128];
    fat[0] = -3;
    for k in 0..dir_sectores {
        fat[1 + k] = if k == dir_sectores - 1 {
            -2
        } else {
            (2 + k) as i32
        };
    }
    for (_, b) in &datos {
        let sectores = b.len().div_ceil(512);
        inicios.push(siguiente);
        for k in 0..sectores {
            fat[siguiente + k] = if k == sectores - 1 {
                -2
            } else {
                (siguiente + k + 1) as i32
            };
        }
        siguiente += sectores;
    }
    assert!(siguiente <= 128, "demasiado para un sector de FAT");
    let mut out = vec![0u8; 512 * (1 + siguiente)];
    let pon16 =
        |out: &mut Vec<u8>, o: usize, v: u16| out[o..o + 2].copy_from_slice(&v.to_le_bytes());
    let pon32 =
        |out: &mut Vec<u8>, o: usize, v: i32| out[o..o + 4].copy_from_slice(&v.to_le_bytes());
    out[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    pon16(&mut out, 0x18, 0x3E);
    pon16(&mut out, 0x1A, 3);
    pon16(&mut out, 0x1C, 0xFFFE);
    pon16(&mut out, 0x1E, 9);
    pon16(&mut out, 0x20, 6);
    pon32(&mut out, 0x2C, 1);
    pon32(&mut out, 0x30, 1);
    pon32(&mut out, 0x38, 4096);
    pon32(&mut out, 0x3C, -2);
    pon32(&mut out, 0x44, -2);
    for i in 0..109 {
        pon32(&mut out, 0x4C + 4 * i, if i == 0 { 0 } else { -1 });
    }
    let sector = |s: usize| 512 * (1 + s);
    for (i, v) in fat.iter().enumerate() {
        pon32(&mut out, sector(0) + 4 * i, *v);
    }
    let entrada = |out: &mut Vec<u8>,
                   i: usize,
                   nombre: &str,
                   tipo: u8,
                   hijo: i32,
                   der: i32,
                   inicio: i32,
                   tam: i32| {
        let o = sector(1) + 128 * i;
        for (k, u) in nombre.encode_utf16().enumerate() {
            out[o + 2 * k..o + 2 * k + 2].copy_from_slice(&u.to_le_bytes());
        }
        let largo = (2 * (nombre.encode_utf16().count() + 1)) as u16;
        out[o + 0x40..o + 0x42].copy_from_slice(&largo.to_le_bytes());
        out[o + 0x42] = tipo;
        out[o + 0x43] = 1;
        out[o + 0x44..o + 0x48].copy_from_slice(&(-1i32).to_le_bytes());
        out[o + 0x48..o + 0x4C].copy_from_slice(&der.to_le_bytes());
        out[o + 0x4C..o + 0x50].copy_from_slice(&hijo.to_le_bytes());
        out[o + 0x74..o + 0x78].copy_from_slice(&inicio.to_le_bytes());
        out[o + 0x78..o + 0x7C].copy_from_slice(&tam.to_le_bytes());
    };
    entrada(
        &mut out,
        0,
        "Root Entry",
        5,
        if datos.is_empty() { -1 } else { 1 },
        -1,
        -2,
        0,
    );
    for (k, (n, b)) in datos.iter().enumerate() {
        let der = if k + 2 <= datos.len() {
            (k + 2) as i32
        } else {
            -1
        };
        entrada(
            &mut out,
            k + 1,
            n,
            2,
            -1,
            der,
            inicios[k] as i32,
            b.len() as i32,
        );
        let o = sector(inicios[k]);
        out[o..o + b.len()].copy_from_slice(b);
    }
    // Las entradas sin usar del directorio, vacias.
    for i in datos.len() + 1..dir_sectores * 4 {
        let o = sector(1) + 128 * i;
        for d in [0x44, 0x48, 0x4C] {
            out[o + d..o + d + 4].copy_from_slice(&(-1i32).to_le_bytes());
        }
    }
    out
}

/// Registros BIFF12 escritos a mano ([MS-XLSB]).
#[derive(Default)]
struct Registros(Vec<u8>);

impl Registros {
    fn r(&mut self, tipo: u32, cuerpo: &[u8]) {
        let mut t = tipo;
        loop {
            let mut v = (t & 0x7F) as u8;
            t >>= 7;
            if t != 0 {
                v |= 0x80;
            }
            self.0.push(v);
            if t == 0 {
                break;
            }
        }
        let mut n = cuerpo.len() as u32;
        loop {
            let mut v = (n & 0x7F) as u8;
            n >>= 7;
            if n != 0 {
                v |= 0x80;
            }
            self.0.push(v);
            if n == 0 {
                break;
            }
        }
        self.0.extend_from_slice(cuerpo);
    }
}

fn i32b(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn u16b(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn cadena_b(s: &str) -> Vec<u8> {
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut v = i32b(u.len() as i32);
    for x in u {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}
fn dbl(d: f64) -> Vec<u8> {
    d.to_le_bytes().to_vec()
}
fn celda_b(col: i32, estilo: i32) -> Vec<u8> {
    [i32b(col), i32b(estilo)].concat()
}

const RELS_XLSB: &[u8] = b"<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"x\" Target=\"worksheets/sheet1.bin\"/><Relationship Id=\"rId2\" Type=\"x\" Target=\"worksheets/sheet2.bin\"/></Relationships>";

/// Un `.xlsb` minimo con contenido inventado.
pub(crate) fn xlsb_de_prueba(f: &Path) {
    let mut libro = Registros::default();
    libro.r(0x83, &[]);
    libro.r(0x99, &i32b(0));
    libro.r(
        0x9C,
        &[i32b(0), i32b(1), cadena_b("rId1"), cadena_b("Gastos")].concat(),
    );
    libro.r(
        0x9C,
        &[i32b(0), i32b(2), cadena_b("rId2"), cadena_b("Resumen")].concat(),
    );
    libro.r(0x84, &[]);
    let mut compartidas = Registros::default();
    compartidas.r(0x9F, &[i32b(2), i32b(2)].concat());
    compartidas.r(0x13, &[vec![0], cadena_b("Concepto")].concat());
    compartidas.r(0x13, &[vec![0], cadena_b("Tornillos")].concat());
    compartidas.r(0xA0, &[]);
    let mut estilos = Registros::default();
    estilos.r(0x2C, &[u16b(164), cadena_b("dd/mm/yyyy")].concat());
    estilos.r(0x269, &i32b(2));
    estilos.r(0x2F, &[u16b(0xFFFF), u16b(0), vec![0; 12]].concat());
    estilos.r(0x2F, &[u16b(0xFFFF), u16b(164), vec![0; 12]].concat());
    estilos.r(0x26A, &[]);
    let mut hoja1 = Registros::default();
    hoja1.r(0x81, &[]);
    hoja1.r(0x00, &[i32b(0), vec![0; 13]].concat());
    hoja1.r(0x07, &[celda_b(0, 0), i32b(0)].concat());
    hoja1.r(0x00, &[i32b(1), vec![0; 13]].concat());
    hoja1.r(0x07, &[celda_b(0, 0), i32b(1)].concat());
    hoja1.r(0x05, &[celda_b(1, 0), dbl(12.5)].concat());
    hoja1.r(0x02, &[celda_b(2, 0), i32b((250 << 2) | 2)].concat());
    hoja1.r(0x09, &[celda_b(3, 0), dbl(37.5), u16b(0), i32b(0)].concat());
    hoja1.r(0x05, &[celda_b(4, 1), dbl(46095.0)].concat());
    hoja1.r(0x04, &[celda_b(5, 0), vec![1]].concat());
    hoja1.r(0x00, &[i32b(2), vec![0; 13]].concat());
    hoja1.r(0x02, &[celda_b(1, 0), i32b((150 << 2) | 3)].concat());
    hoja1.r(0x82, &[]);
    let mut hoja2 = Registros::default();
    hoja2.r(0x81, &[]);
    hoja2.r(0x00, &[i32b(0), vec![0; 13]].concat());
    hoja2.r(0x06, &[celda_b(0, 0), cadena_b("Segunda")].concat());
    hoja2.r(0x82, &[]);
    zip_con(
        f,
        &[
            ("xl/workbook.bin", &libro.0),
            ("xl/_rels/workbook.bin.rels", RELS_XLSB),
            ("xl/sharedStrings.bin", &compartidas.0),
            ("xl/styles.bin", &estilos.0),
            ("xl/worksheets/sheet1.bin", &hoja1.0),
            ("xl/worksheets/sheet2.bin", &hoja2.0),
        ],
    );
}

/// Un `.xlsb` con estilos (letra, relleno, bordes, alineacion, formato de
/// fecha), unidas, anchos, altos y una hoja oculta.
fn xlsb_con_estilos(f: &Path) {
    let rgb = |c: u32| {
        vec![
            2 << 1,
            0,
            0,
            0,
            (c >> 16) as u8,
            (c >> 8) as u8,
            c as u8,
            0xFF,
        ]
    };
    let fila = |n: i32, alto20: u16, propio: bool| {
        [
            i32b(n),
            i32b(0),
            u16b(alto20),
            vec![0, 0],
            u16b(if propio { 0x20 } else { 0 }),
            vec![0; 3],
        ]
        .concat()
    };
    let letra = |negrita: bool| {
        [
            u16b(220),
            u16b(0),
            u16b(if negrita { 700 } else { 400 }),
            u16b(0),
            vec![0, 2, 0, 0],
            vec![3 << 1, 1, 0, 0, 0, 0, 0, 0],
            vec![2],
            cadena_b("Calibri"),
        ]
        .concat()
    };
    let xf = |fmt: u16, font: u16, fill: u16, border: u16, alc: u16| {
        [
            u16b(0),
            u16b(fmt),
            u16b(font),
            u16b(fill),
            u16b(border),
            vec![0, 0],
            u16b(alc),
            u16b(0),
        ]
        .concat()
    };
    let mut libro = Registros::default();
    libro.r(0x83, &[]);
    libro.r(0x99, &i32b(0));
    libro.r(
        0x9C,
        &[i32b(0), i32b(1), cadena_b("rId1"), cadena_b("Gastos")].concat(),
    );
    libro.r(
        0x9C,
        &[i32b(1), i32b(2), cadena_b("rId2"), cadena_b("Oculta")].concat(),
    );
    libro.r(0x84, &[]);
    let mut estilos = Registros::default();
    estilos.r(0x2C, &[u16b(164), cadena_b("dd/mm/yyyy")].concat());
    estilos.r(0x2B, &letra(false));
    estilos.r(0x2B, &letra(true));
    estilos.r(0x2D, &[i32b(0), vec![0; 64]].concat());
    estilos.r(0x2D, &[i32b(0), vec![0; 64]].concat());
    estilos.r(0x2D, &[i32b(1), rgb(0xFFCC00), vec![0; 56]].concat());
    let sin_borde = vec![0u8; 51];
    let mut con_borde = vec![0u8; 51];
    for o in [1, 11, 21, 31] {
        con_borde[o] = 1;
    }
    estilos.r(0x2E, &sin_borde);
    estilos.r(0x2E, &con_borde);
    estilos.r(0x269, &i32b(3));
    estilos.r(0x2F, &xf(0, 0, 0, 0, 0));
    estilos.r(0x2F, &xf(0, 1, 2, 1, 2));
    estilos.r(0x2F, &xf(164, 0, 0, 0, 0));
    estilos.r(0x26A, &[]);
    let mut hoja1 = Registros::default();
    hoja1.r(0x81, &[]);
    hoja1.r(
        0x3C,
        &[i32b(0), i32b(0), i32b(20 * 256), i32b(0), u16b(0)].concat(),
    );
    hoja1.r(
        0x3C,
        &[i32b(3), i32b(3), i32b(10 * 256), i32b(0), u16b(1)].concat(),
    );
    hoja1.r(0x00, &fila(0, 300, false));
    hoja1.r(0x06, &[celda_b(0, 1), cadena_b("Concepto")].concat());
    hoja1.r(0x00, &fila(1, 600, true));
    hoja1.r(0x05, &[celda_b(1, 2), dbl(46095.0)].concat());
    hoja1.r(0x09, &[celda_b(2, 0), dbl(37.5), u16b(0), i32b(0)].concat());
    hoja1.r(0x04, &[celda_b(3, 0), vec![1]].concat());
    hoja1.r(0x03, &[celda_b(4, 0), vec![0x07]].concat());
    hoja1.r(0x00, &fila(2, 300, false));
    hoja1.r(0x06, &[celda_b(0, 0), cadena_b("Unidas")].concat());
    hoja1.r(0xB1, &i32b(1));
    hoja1.r(0xB0, &[i32b(2), i32b(2), i32b(0), i32b(2)].concat());
    hoja1.r(0xB2, &[]);
    hoja1.r(0x82, &[]);
    let mut hoja2 = Registros::default();
    hoja2.r(0x81, &[]);
    hoja2.r(0x00, &fila(0, 300, false));
    hoja2.r(0x06, &[celda_b(0, 0), cadena_b("Escondida")].concat());
    hoja2.r(0x82, &[]);
    zip_con(
        f,
        &[
            ("xl/workbook.bin", &libro.0),
            ("xl/_rels/workbook.bin.rels", RELS_XLSB),
            ("xl/styles.bin", &estilos.0),
            ("xl/worksheets/sheet1.bin", &hoja1.0),
            ("xl/worksheets/sheet2.bin", &hoja2.0),
            (
                "xl/theme/theme1.xml",
                b"<?xml version=\"1.0\"?><a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Inventado\"/>",
            ),
        ],
    );
}

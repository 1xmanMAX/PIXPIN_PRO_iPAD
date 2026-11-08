//! Las pruebas de Android (`ObraTest.kt`), con sus mismas muestras (en
//! `muestras/`), y alguna mas: el 850, el arbol con subcapitulos, las claves
//! de los catalogos.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::cronograma::{self, Relacion};
use crate::pagina::{self, CLAVES, Textos};
use crate::{NoSeLee, Obra, presupuesto};

const XER: &[u8] = include_bytes!("../muestras/obra.xer");
const XML: &[u8] = include_bytes!("../muestras/casa.xml");
const BC3: &[u8] = include_bytes!("../muestras/vivienda.bc3");
const BC3_850: &[u8] = include_bytes!("../muestras/reforma-850.bc3");

fn catalogos() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pindesk-store/i18n")
}

/// Un catalogo leido a lo bruto: `clave = valor` en una linea (los de
/// `obra-` son asi).
struct Catalogo(HashMap<String, String>, String);

impl Catalogo {
    fn de(etiqueta: &str) -> Catalogo {
        let texto = std::fs::read_to_string(catalogos().join(etiqueta).join("main.ftl")).unwrap();
        let mapa = texto
            .lines()
            .filter_map(|l| l.split_once(" = "))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();
        Catalogo(mapa, etiqueta.to_string())
    }
}

impl Textos for Catalogo {
    fn t(&self, clave: &str) -> String {
        self.0
            .get(clave)
            .cloned()
            .unwrap_or_else(|| clave.to_string())
    }
    fn con(&self, clave: &str, variable: &str, valor: &str) -> String {
        self.t(clave).replace(&format!("{{ ${variable} }}"), valor)
    }
    fn etiqueta(&self) -> String {
        self.1.clone()
    }
}

#[test]
fn primavera_xer() {
    let p = cronograma::xer_de_bytes(XER, "obra.xer").unwrap();
    assert_eq!(p.nombre, "Edificio Las Palmas");
    let est = p.tareas.iter().find(|t| t.resumen).unwrap();
    assert_eq!(est.nombre, "Estructuras");
    assert_eq!(est.nivel, 0);
    let exc = p.tareas.iter().find(|t| t.codigo == "A1000").unwrap();
    // Windows-1252: la «ó» llega bien.
    assert_eq!(exc.nombre, "Excavación");
    assert!((exc.duracion_dias.unwrap() - 5.0).abs() < 0.01);
    assert!(exc.critica);
    assert_eq!(exc.nivel, 1);
    let es = Catalogo::de("es-ES");
    let vac = p.tareas.iter().find(|t| t.codigo == "A1010").unwrap();
    assert_eq!(pagina::predecesoras(vac, &es), "A1000");
    assert!(!vac.critica, "con holgura y fuera de la ruta");
    assert!((vac.holgura_dias.unwrap() - 2.0).abs() < 0.01);
    let hito = p.tareas.iter().find(|t| t.codigo == "M100").unwrap();
    assert_eq!(pagina::predecesoras(hito, &es), "A1010 CC");
    assert_eq!(
        hito.predecesoras[0].relacion,
        Some(Relacion::ComienzoComienzo)
    );
    assert!(hito.hito);
    // El orden: la EDT y debajo sus actividades por inicio.
    let codigos: Vec<&str> = p.tareas.iter().map(|t| t.codigo.as_str()).collect();
    assert_eq!(codigos, ["EST", "A1000", "A1010", "M100"]);
    // El resumen va de la primera a la ultima de sus actividades.
    assert_eq!(est.inicio, exc.inicio);
    assert_eq!(est.fin, hito.fin);
    let html = pagina::cronograma(&p, &es);
    assert!(html.contains("Vaciado de zapatas"));
    assert!(html.contains("class=\"barra\""));
    assert!(html.contains("class=\"rombo\""));
    assert!(!html.contains("<script"));
    assert!(html.contains("3 actividades"), "{html}");
    assert!(html.contains("10 días"));
    assert!(html.contains(">ene 26<"));
}

#[test]
fn ms_project_xml() {
    let p = cronograma::mspdi(XML, "casa.xml").unwrap();
    assert_eq!(p.nombre, "Casa Torres");
    // La tarea 0 (el proyecto entero) no cuenta.
    assert_eq!(p.tareas.len(), 3);
    let trazo = p
        .tareas
        .iter()
        .find(|t| t.nombre == "Trazo y replanteo")
        .unwrap();
    assert!((trazo.duracion_dias.unwrap() - 2.0).abs() < 0.01);
    assert_eq!(trazo.nivel, 1);
    assert!(trazo.critica);
    let es = Catalogo::de("es-ES");
    let limpieza = p.tareas.iter().find(|t| t.nombre == "Limpieza").unwrap();
    assert_eq!(pagina::predecesoras(limpieza, &es), "2");
    assert!((cronograma::horas("PT40H0M0S").unwrap() - 40.0).abs() < 0.001);
    assert!((cronograma::horas("P1DT2H30M").unwrap() - 26.5).abs() < 0.001);
    assert_eq!(cronograma::horas("PT"), Some(0.0));
    assert_eq!(cronograma::horas("40 horas"), None);
    assert!(crate::es_xml_de_project(XML));
    let html = pagina::cronograma(&p, &es);
    assert!(html.contains("MS Project (XML)") && html.contains("Obras preliminares"));
}

#[test]
fn un_xml_con_dtd_no_lee_ficheros_ni_es_de_project_si_no_lo_parece() {
    // Caso negativo (XXE): la entidad externa no se expande, se queda fuera.
    let malo = br#"<?xml version="1.0"?><!DOCTYPE p [<!ENTITY x SYSTEM "file:///c:/windows/win.ini">]>
<Project xmlns="http://schemas.microsoft.com/project"><Tasks><Task><UID>1</UID><ID>1</ID><Name>&x;</Name><OutlineLevel>1</OutlineLevel></Task></Tasks></Project>"#;
    let p = cronograma::mspdi(malo, "malo.xml").unwrap();
    assert!(
        !p.tareas[0].nombre.contains("fonts"),
        "{:?}",
        p.tareas[0].nombre
    );
    // Un XML cualquiera no es de Project; uno de Project sin tareas no se lee.
    assert!(!crate::es_xml_de_project(
        b"<?xml version=\"1.0\"?><LandXML/>"
    ));
    assert_eq!(
        cronograma::mspdi(
            b"<Project xmlns=\"http://schemas.microsoft.com/project\"><Tasks/></Project>",
            "v.xml"
        ),
        Err(NoSeLee::XmlSinTareas)
    );
    assert_eq!(
        cronograma::xer("ERMHDR\n%E\n", "x.xer"),
        Err(NoSeLee::XerSinTareas)
    );
    assert_eq!(crate::leer(b"", "plan.mpp"), Err(NoSeLee::Mpp));
}

#[test]
fn presupuesto_bc3() {
    let o = presupuesto::leer(BC3).unwrap();
    assert_eq!(o.titulo, "Vivienda multifamiliar");
    let conc = &o.raiz.hijos[1].hijos[0];
    assert!((conc.cantidad - 12.5).abs() < 0.001);
    // Sin precio propio: el de sus recursos.
    assert!((conc.precio - (2.0 * 25.5 + 9.73 * 30.0)).abs() < 0.001);
    assert!((o.raiz.importe() - (1500.0 + 12.5 * (51.0 + 291.9))).abs() < 0.01);
    let med = conc.medicion.as_ref().unwrap();
    assert_eq!(med.lineas.len(), 2);
    assert!((med.lineas[0].parcial.unwrap() - 2.0 * 1.5 * 1.5 * 0.6).abs() < 0.0001);
    assert_eq!(conc.texto, "Incluye vaciado y curado.");
    assert_eq!(o.partidas, 2);
    assert!(o.certificacion);
    let html = pagina::presupuesto(&o, &Catalogo::de("es-ES"));
    assert!(html.contains("Concreto f'c=210 kg/cm² en zapatas"));
    assert!(html.contains("<details>"));
    assert!(html.contains("Z-1"));
    assert!(html.contains("hecho con S10"));
    assert!(html.contains("Certificación (valorización)"));
    assert!(html.contains("5,786.25"), "el total con sus miles");
}

#[test]
fn un_bc3_en_850_con_subcapitulos_y_coma_decimal() {
    assert_eq!(presupuesto::juego(BC3_850), crate::juego::Juego::Ibm850);
    assert_eq!(presupuesto::juego(BC3), crate::juego::Juego::Windows1252);
    let Ok(Obra::Presupuesto(o)) = crate::leer(BC3_850, "reforma-850.bc3") else {
        panic!("no se leyo");
    };
    assert_eq!(o.titulo, "Reforma de baño y cocina");
    assert_eq!(o.programa, "Presto 2024");
    assert!(!o.certificacion);
    assert_eq!(o.partidas, 2);
    let alb = &o.raiz.hijos[1];
    assert_eq!(alb.resumen, "Albañilería");
    assert!(alb.es_capitulo && alb.hijos[0].es_capitulo);
    assert!((alb.importe() - 22.5 * 28.75).abs() < 0.001);
    let dem = &o.raiz.hijos[0].hijos[0];
    assert!((dem.cantidad - 18.0).abs() < 0.001 && (dem.precio - 12.4).abs() < 0.001);
    // El texto de varias lineas, en una.
    assert_eq!(
        dem.texto,
        "Demolición a mano del alicatado de paredes, con retirada de escombros."
    );
    let html = pagina::presupuesto(&o, &Catalogo::de("es-ES"));
    assert!(
        html.contains(">02.01<") && html.contains(">02.01.01<"),
        "{html}"
    );
    assert!(html.contains("Presupuesto BC3"));
    assert!(!html.contains("Certificación"));
    // Caso negativo: un BC3 sin raiz.
    assert_eq!(
        presupuesto::leer(b"~V|X||||ANSI|\n"),
        Err(NoSeLee::Bc3SinRaiz)
    );
}

#[test]
fn los_numeros_con_sus_miles() {
    assert_eq!(pagina::agrupado(1234567.891, 2, ","), "1,234,567.89");
    assert_eq!(pagina::agrupado(999.0, 0, " "), "999");
    assert_eq!(pagina::agrupado(1000.0, 0, " "), "1 000");
    assert_eq!(pagina::agrupado(-1500.5, 1, ","), "-1,500.5");
    assert_eq!(pagina::agrupado(-0.001, 2, ","), "0.00");
}

#[test]
fn por_nombre() {
    assert!(crate::se_lee("Obra.XER") && crate::se_lee("c:\\a.b\\p.bc3"));
    assert!(crate::es_cronograma("plan.mpp") && !crate::se_lee("plan.mpp"));
    assert!(!crate::se_lee("casa.xml") && !crate::se_lee("bc3"));
}

#[test]
fn todas_las_claves_estan_en_los_catorce_catalogos() {
    let mut idiomas = 0;
    for e in std::fs::read_dir(catalogos()).unwrap() {
        let dir = e.unwrap().path();
        let texto = std::fs::read_to_string(dir.join("main.ftl")).unwrap();
        let claves: Vec<&str> = texto
            .lines()
            .filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim()))
            .collect();
        for c in CLAVES {
            assert!(claves.contains(c), "falta {c} en {}", dir.display());
        }
        idiomas += 1;
    }
    assert_eq!(idiomas, 14);
    for e in [
        NoSeLee::XerSinTareas,
        NoSeLee::XmlIlegible,
        NoSeLee::XmlSinTareas,
        NoSeLee::Mpp,
        NoSeLee::Bc3SinRaiz,
        NoSeLee::NoEsDeObra,
    ] {
        assert!(CLAVES.contains(&e.clave()), "{e:?}");
    }
    // Los doce meses en cada idioma.
    for e in std::fs::read_dir(catalogos()).unwrap() {
        let et = e.unwrap().file_name().to_string_lossy().into_owned();
        let c = Catalogo::de(&et);
        assert_eq!(c.t("obra-meses").split_whitespace().count(), 12, "{et}");
    }
}

/// Las paginas de las muestras, en `PINDESK_OBRA_SALIDA` (para mirarlas en
/// un navegador o fotografiarlas): `cargo test -p pindesk-cronogramas -- --ignored`.
#[test]
#[ignore]
fn escribir_las_paginas() {
    let Some(dir) = std::env::var_os("PINDESK_OBRA_SALIDA") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let idioma = std::env::var("PINDESK_OBRA_IDIOMA").unwrap_or_else(|_| "es-ES".into());
    let t = Catalogo::de(&idioma);
    let mut muestras: Vec<(String, Vec<u8>)> = vec![
        ("obra.xer".into(), XER.to_vec()),
        ("casa.xml".into(), XML.to_vec()),
        ("vivienda.bc3".into(), BC3.to_vec()),
        ("reforma-850.bc3".into(), BC3_850.to_vec()),
    ];
    if let Some(extra) = std::env::var_os("PINDESK_OBRA_EXTRA") {
        for e in std::fs::read_dir(extra).unwrap() {
            let p = e.unwrap().path();
            let n = p.file_name().unwrap().to_string_lossy().into_owned();
            muestras.push((n, std::fs::read(&p).unwrap()));
        }
    }
    for (nombre, bytes) in muestras {
        let o = crate::leer(&bytes, &nombre).unwrap();
        std::fs::write(dir.join(format!("{nombre}.html")), crate::pagina(&o, &t)).unwrap();
    }
}

//! **Los modelos de calculo de estructuras en el visor 3D** (Android 0.240,
//! `herramientas/pixpin-cad-android/src/estructural.rs`; el usuario,
//! ingeniero civil: «investiga los modelos de ETABS, SAP 2000 y mas, para
//! poder visualizarlos»): SAP2000 (`.s2k`, `.$2k`), ETABS (`.e2k`, `.$et`),
//! SAFE (`.f2k`), CSiBridge (`.b2k`, `.$br`), STAAD.Pro (`.std`), OpenSees
//! (`.tcl`) y Robot (`.str`), con el lector propio
//! `librerias/lector-estructural`.
//!
//! El modelo se pasa a lo de siempre: un [`Modelo3d`] (el PX3D del visor, en
//! metros) con una pieza por barra, area, solido y apoyo —su clase IFC mas
//! cercana (`IfcBeam`, `IfcColumn`, `IfcSlab`, `IfcWall`, `IfcBearing`…), asi
//! el arbol del visor las filtra por tipo— y sus pisos como niveles; y, al
//! lado, los mismos JSON que un Revit ([`crate::datos`]): los datos del modelo
//! (programa, unidades, cuantos de cada cosa, avisos, la rejilla) y la ficha
//! de cada pieza (seccion, material, longitud, nudos con sus coordenadas en
//! las unidades del archivo, cargas); y las tablas del archivo (patrones,
//! casos, combinaciones, cargas, resultados) como tablas de planificacion.
//!
//! Los binarios de CSI (`.sdb`, `.edb`, `.fdb`, `.bdb`) y de Robot (`.rtd`)
//! no se leen: se dice que son y como exportarlos a texto ([`binario`]).

use std::path::Path;

use lector_estructural as le;
use pindesk_cad::modelo3d::{Constructor3d, Modelo3d, Nivel};

use crate::AlLado;
use crate::datos::{Objeto, lista, numero, texto};

/// La extension de `ruta`, en minusculas y sin el punto.
fn extension(ruta: &Path) -> String {
    le::extension(&ruta.to_string_lossy())
}

/// Si va al visor 3D **por su nombre**, sin mirar dentro: las extensiones
/// propias de texto, los binarios y el `.std` de STAAD.Pro
/// (`ModelosEstructurales.porSuNombre` de Android).
pub fn por_su_nombre(nombre: &str) -> bool {
    let ext = le::extension(nombre);
    le::es_extension_propia(&ext) || ext == "std"
}

/// Si el archivo es un modelo estructural (por su extension o, si la comparte
/// con otros programas, mirando sus primeros 256 KB).
pub fn es_estructural(ruta: &Path) -> bool {
    let nombre = ruta.to_string_lossy();
    let ext = le::extension(&nombre);
    if le::es_extension_propia(&ext) {
        return true;
    }
    if !le::es_extension_compartida(&ext) {
        return false;
    }
    let mut cabeza = vec![0u8; 256 * 1024];
    let n = std::fs::File::open(ruta)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut cabeza))
        .unwrap_or(0);
    le::parece_estructural(&cabeza[..n], &nombre)
}

/// Si es un binario de SAP2000, ETABS, SAFE, CSiBridge o Robot (que no se
/// lee sin su programa).
pub fn es_binario(ruta: &Path) -> bool {
    le::binario::es_extension_binaria(&extension(ruta))
}

/// **Lo que se sabe de un binario**: el programa (de su cabecera o, si no se
/// lee, por su extension) y con que version se guardo, si lo dice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binario {
    pub programa: String,
    pub guardado_con: Option<String>,
}

/// El programa de un binario por su extension (si su cabecera no se lee).
pub fn programa_de(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "edb" => "ETABS",
        "fdb" => "SAFE",
        "bdb" => "CSiBridge",
        "rtd" => "Robot Structural Analysis",
        _ => "SAP2000",
    }
}

/// La cabecera de un binario (hasta 4 MB, por la miniatura).
pub fn binario(ruta: &Path) -> Binario {
    let mut cabeza = Vec::new();
    if let Ok(f) = std::fs::File::open(ruta) {
        let _ = std::io::Read::read_to_end(&mut std::io::Read::take(f, 4 << 20), &mut cabeza);
    }
    match le::binario::identificar(&cabeza) {
        Some(i) => Binario {
            programa: i.programa.clone(),
            guardado_con: Some(i.texto()).filter(|t| !t.trim().is_empty()),
        },
        None => Binario {
            programa: programa_de(&extension(ruta)).to_string(),
            guardado_con: None,
        },
    }
}

/// **Lee el modelo** y lo deja como un modelo 3D con lo de su lado.
pub fn convertir(ruta: &Path) -> Result<(Modelo3d, AlLado), String> {
    let m = le::leer_archivo(ruta).map_err(|e| e.to_string())?;
    Ok(de_modelo(&m))
}

/// El modelo leido, a modelo 3D y JSON.
pub fn de_modelo(m: &le::ModeloEstructural) -> (Modelo3d, AlLado) {
    let e = le::geometria::escena(m, &Default::default());
    let mut c = Constructor3d::nuevo();
    let mut de: Vec<(u32, u32)> = Vec::new();
    let mut elementos: Vec<String> = Vec::with_capacity(e.piezas.len());
    for p in &e.piezas {
        let k = c.elemento(p.clase.ifc(), &p.nombre);
        c.malla(k, &p.puntos, Some(&p.normales), &p.indices, p.color);
        if let Some(n) = p.piso {
            de.push((k, n as u32));
        }
        // La ficha de la pieza: lo que no va ya como categoria ni nivel.
        let mut x = Objeto::nuevo();
        x.crudo("id", "0");
        x.texto("categoria", Some(p.clase.nombre()));
        x.texto(
            "nivel",
            p.piso
                .and_then(|n| m.pisos.get(n))
                .map(|n| n.nombre.as_str()),
        );
        let props: Vec<String> = le::ficha::de_pieza(m, p)
            .into_iter()
            .filter(|(k, _)| k != "Tipo de elemento" && k != "Piso")
            .map(|(k, v)| lista([texto(&k), texto(&v)]))
            .collect();
        if !props.is_empty() {
            x.crudo("props", &lista(props));
        }
        elementos.push(x.fin());
    }
    if !e.niveles.is_empty() {
        c.niveles(
            e.niveles
                .iter()
                .map(|(n, z)| Nivel {
                    nombre: n.clone(),
                    cota: *z,
                    ..Default::default()
                })
                .collect(),
            &de,
        );
    }
    let modelo = c.terminar();

    // --- Los datos del modelo.
    let a = m.unidades.a_metros;
    let mut o = Objeto::nuevo();
    o.crudo("version", &crate::datos::VERSION.to_string());
    let mut ar = Objeto::nuevo();
    ar.texto(
        "programa",
        Some(m.programa.as_deref().unwrap_or(m.formato.programa())),
    );
    ar.texto("unidades", Some(&m.unidades.texto()));
    ar.texto("formato", Some(m.formato.programa()));
    o.crudo("archivo", &ar.fin());
    let mut pr = Objeto::nuevo();
    pr.texto("nombre", m.titulo.as_deref());
    pr.crudo(
        "otros",
        &lista(
            le::ficha::resumen(m)
                .into_iter()
                .map(|(k, v)| lista([texto(&k), texto(&v)])),
        ),
    );
    o.crudo("proyecto", &pr.fin());
    if !m.ejes.is_empty() {
        o.crudo(
            "ejes",
            &lista(m.ejes.iter().map(|g| {
                let mut x = Objeto::nuevo();
                x.texto("nombre", Some(&g.nombre));
                x.crudo("a", &lista([numero(g.a[0] * a), numero(g.a[1] * a)]));
                x.crudo("b", &lista([numero(g.b[0] * a), numero(g.b[1] * a)]));
                x.fin()
            })),
        );
    }
    o.crudo("elementos", &lista(elementos));
    let datos = o.fin();

    // --- Las tablas: las del archivo y las de sus definiciones.
    let mut tablas: Vec<le::Tabla> = m.tablas.clone();
    tablas.extend(le::ficha::tablas_de_definiciones(m));
    let tablas = format!(
        "{{\"tablas\":{}}}",
        lista(tablas.iter().enumerate().map(|(k, t)| {
            let mut x = Objeto::nuevo();
            x.crudo("id", &(k + 1).to_string());
            x.texto("nombre", Some(&t.nombre));
            x.texto("categoria", Some(&t.clase));
            x.crudo("columnas", &lista(t.columnas.iter().map(|c| texto(c))));
            x.crudo(
                "filas",
                &lista(t.filas.iter().map(|f| lista(f.iter().map(|c| texto(c))))),
            );
            x.fin()
        }))
    );
    // Sin vistas ni laminas: un indice vacio (asi el menu no ofrece «volver
    // a leer» unas vistas que no hay).
    let vistas = "{\"capas\":[],\"indice\":[]}\n".to_string();
    (
        modelo,
        AlLado {
            datos,
            vistas,
            tablas,
        },
    )
}

#[cfg(test)]
mod pruebas {
    //! `estructural.rs` de Android y lo portable de `ModelosEstructuralesTest.kt`
    //! y `ModeloEstructuralEnElVisorTest.kt`.
    use super::*;

    pub(crate) const E2K: &str = "$ PROGRAM INFORMATION\n  PROGRAM  \"ETABS\"  VERSION \"21.0.0\"\n$ CONTROLS\n  UNITS  \"KN\"  \"M\"  \"C\"\n$ STORIES - IN SEQUENCE FROM TOP\n  STORY \"Piso1\"  HEIGHT 3\n  STORY \"Base\"  ELEV 0\n$ FRAME SECTIONS\n  FRAMESECTION  \"C40\"  MATERIAL \"H25\"  SHAPE \"Concrete Rectangular\"  D 0.4 B 0.4\n$ POINT COORDINATES\n  POINT \"1\"  0 0\n  POINT \"2\"  5 0\n$ LINE CONNECTIVITIES\n  LINE  \"C1\"  COLUMN  \"1\"  \"1\"  1\n  LINE  \"B1\"  BEAM  \"1\"  \"2\"  0\n$ POINT ASSIGNS\n  POINTASSIGN  \"1\"  \"Base\"  RESTRAINT \"UX UY UZ RX RY RZ\"\n$ LINE ASSIGNS\n  LINEASSIGN  \"C1\"  \"Piso1\"  SECTION \"C40\"\n  LINEASSIGN  \"B1\"  \"Piso1\"  SECTION \"C40\"\n$ LOAD PATTERNS\n  LOADPATTERN \"Dead\"  TYPE  \"Dead\"  SELFWEIGHT  1\n";

    fn tmp(nombre: &str, contenido: &[u8]) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("pindesk-bim-estructural-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(nombre);
        std::fs::write(&f, contenido).unwrap();
        f
    }

    #[test]
    fn un_etabs_al_visor() {
        let m = le::leer_bytes(E2K.as_bytes(), "a.e2k").unwrap();
        let (modelo, al_lado) = de_modelo(&m);
        assert_eq!(modelo.elementos.len(), 3);
        assert_eq!(modelo.elementos[0].tipo, "IfcColumn");
        assert_eq!(modelo.elementos[1].tipo, "IfcBeam");
        assert_eq!(modelo.elementos[2].tipo, "IfcBearing");
        assert_eq!(modelo.niveles.len(), 2);
        assert_eq!(modelo.elementos[0].nivel, Some(1));
        assert!(
            modelo.elementos[0].medidas.volumen > 0.47
                && modelo.elementos[0].medidas.volumen < 0.49
        );
        assert!(!modelo.aristas.is_empty());
        // El PX3D va y vuelve.
        assert_eq!(
            Modelo3d::de_bytes(&modelo.a_bytes()).map(|x| x.elementos.len()),
            Some(3)
        );
        assert!(al_lado.datos.contains("\"programa\":\"ETABS 21.0.0\""));
        assert!(al_lado.datos.contains("\"unidades\":\"kN, m, C\""));
        assert!(al_lado.datos.contains("[\"Longitud\",\"5 m\"]"));
        assert!(al_lado.datos.contains("\"categoria\":\"Columna\""));
        assert!(al_lado.tablas.contains("\"nombre\":\"LOAD PATTERNS\""));
        assert!(al_lado.tablas.contains("\"nombre\":\"FRAME SECTIONS\""));
        assert!(al_lado.vistas.starts_with("{\"capas\":[]"));
        // Y lo de al lado se lee como lo de un Revit: el programa, las
        // unidades, la ficha de cada pieza y las tablas.
        let d = crate::al_lado::Datos::de_texto(&al_lado.datos).unwrap();
        assert_eq!(d.archivo.programa.as_deref(), Some("ETABS 21.0.0"));
        assert_eq!(d.archivo.unidades.as_deref(), Some("kN, m, C"));
        assert_eq!(d.elementos.len(), 3);
        assert_eq!(d.elementos[0].categoria.as_deref(), Some("Columna"));
        assert_eq!(d.elementos[0].nivel.as_deref(), Some("Piso1"));
        let e = crate::al_lado::Etiquetas::default();
        let ficha = d.ficha_del_elemento(1, &e).unwrap();
        assert!(
            ficha.iter().any(|(k, v)| k == "Longitud" && v == "5 m"),
            "{ficha:?}"
        );
        assert!(
            !ficha.iter().any(|(k, _)| *k == e.id_revit),
            "sin el id de Revit, que no tiene"
        );
        let archivo = d.ficha_del_archivo(&e);
        assert!(archivo.contains(&(e.guardado_con.clone(), "ETABS 21.0.0".to_string())));
        let tablas = crate::al_lado::Tabla::de_texto(&al_lado.tablas);
        assert!(tablas.iter().any(|t| t.nombre == "LOAD PATTERNS"));
    }

    #[test]
    fn que_va_al_visor_por_su_nombre_y_que_mirando_dentro() {
        // `ModelosEstructuralesTest`: las de texto propias y los binarios, por
        // su nombre; el .std tambien.
        for n in [
            "a.s2k", "a.$2K", "A.E2K", "a.$et", "a.f2k", "a.b2k", "a.$br", "a.sdb", "a.EDB",
            "a.fdb", "a.bdb", "a.rtd", "a.std",
        ] {
            assert!(por_su_nombre(n), "{n}");
        }
        // Caso negativo: un .tcl o un .str no, sin mirar dentro; ni un IFC.
        for n in ["a.tcl", "a.str", "a.ifc", "a.txt", "s2k"] {
            assert!(!por_su_nombre(n), "{n}");
        }
        // Mirando dentro: un .tcl de OpenSees si, uno cualquiera no.
        let tcl = tmp(
            "portico.tcl",
            b"wipe\nmodel BasicBuilder -ndm 2 -ndf 3\nnode 1 0 0\nnode 2 0 3\nfix 1 1 1 1\n",
        );
        assert!(es_estructural(&tcl));
        let otro = tmp("guion.tcl", b"puts \"hola\"\nset a 3\n");
        assert!(!es_estructural(&otro));
        let robot = tmp(
            "a.str",
            b"ROBOT97\nNUMbering DIScontinuous\nNODes\n 1 0 0 0\n",
        );
        assert!(es_estructural(&robot));
        let texto = tmp("a.str", b"no es de Robot\n");
        assert!(!es_estructural(&texto));
    }

    #[test]
    fn un_binario_se_reconoce_y_no_se_lee() {
        // La cabecera de CSI: tres textos de 16 bytes (programa, version,
        // compilacion).
        let mut b = Vec::new();
        for t in ["SAP2000", "24.0.0", "2010"] {
            let mut c = t.as_bytes().to_vec();
            c.resize(16, b' ');
            b.extend(c);
        }
        b.extend([0u8; 16]);
        let f = tmp("puente.sdb", &b);
        assert!(es_binario(&f));
        let i = binario(&f);
        assert_eq!(i.programa, "SAP2000");
        assert!(
            i.guardado_con
                .as_deref()
                .is_some_and(|t| t.contains("24.0.0")),
            "{i:?}"
        );
        assert!(convertir(&f).is_err());
        // Sin cabecera que se lea: el programa por la extension.
        let roto = tmp("edificio.edb", b"x");
        assert_eq!(binario(&roto).programa, "ETABS");
        assert_eq!(binario(&roto).guardado_con, None);
        // Caso negativo: un modelo de texto no es binario.
        assert!(!es_binario(Path::new("a.e2k")));
    }

    /// `ModelosEstructuralesTest`: el JSON que deja al lado un ETABS pequeño
    /// se entiende como el de un Revit, con los nombres en el idioma de la app.
    #[test]
    fn los_datos_de_un_modelo_de_calculo_se_entienden() {
        let datos = r#"{"version":1,"archivo":{"programa":"ETABS 21.0.0","unidades":"kN, m, C","formato":"ETABS"},
         "proyecto":{"nombre":"Edificio de prueba","otros":[["Programa","ETABS 21.0.0"],["Unidades","kN, m, C"],["Nudos","4"],["Vigas","1"],["Columnas","1"],["Apoyos","1"],["Pisos","2"]]},
         "ejes":[{"nombre":"A","a":[0,-0.5],"b":[0,5.5]}],
         "elementos":[{"id":0,"categoria":"Columna","nivel":"Piso1","props":[["Etiqueta","C1"],["Sección","C40"],["Forma","Concrete Rectangular"],["Medidas","0.4 × 0.4 m"],["Material","H25 (Concrete)"],["Longitud","4 m"],["Nudo I","1 · (0, 0, 1) m · Base"],["Nudo J","1 · (0, 0, 5) m · Piso1"]]},
                      {"id":0,"categoria":"Viga","nivel":"Piso1","props":[["Etiqueta","B1"],["Sección","V30X50"],["Longitud","6 m"],["Carga Dead","TYPE UNIFF DIR GRAV FVAL 10"]]}]}"#;
        let d = crate::al_lado::Datos::de_texto(datos).unwrap();
        assert_eq!(d.archivo.programa.as_deref(), Some("ETABS 21.0.0"));
        assert_eq!(d.archivo.unidades.as_deref(), Some("kN, m, C"));
        let e = crate::al_lado::Etiquetas::default();
        let archivo = d.ficha_del_archivo(&e);
        assert!(archivo.contains(&("Guardado con".into(), "ETABS 21.0.0".into())));
        assert!(archivo.contains(&("Unidades".into(), "kN, m, C".into())));
        assert!(
            d.ficha_del_proyecto(&e)
                .contains(&("Pisos".into(), "2".into()))
        );
        let f = d.ficha_del_elemento(0, &e).unwrap();
        assert_eq!(f[0], ("Categoría".into(), "Columna".into()));
        assert!(f.contains(&("Longitud".into(), "4 m".into())));
        assert!(f.contains(&("Nudo I".into(), "1 · (0, 0, 1) m · Base".into())));
        // Sin «Id de Revit»: no lo es.
        assert!(!f.iter().any(|(k, _)| k == "Id de Revit"));
        assert!(
            d.ficha_del_elemento(1, &e)
                .unwrap()
                .contains(&("Carga Dead".into(), "TYPE UNIFF DIR GRAV FVAL 10".into()))
        );
        assert_eq!(d.ejes.len(), 1);
        // En otro idioma: los nombres traducidos y la carga con su patron.
        let en = crate::al_lado::Etiquetas {
            nombres: [("Longitud", "Length"), ("Pisos", "Stories")]
                .into_iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            carga: "Load {}".into(),
            ..Default::default()
        };
        let f = d.ficha_del_elemento(1, &en).unwrap();
        assert!(f.contains(&("Length".into(), "6 m".into())), "{f:?}");
        assert!(f.contains(&("Load Dead".into(), "TYPE UNIFF DIR GRAV FVAL 10".into())));
        assert!(
            d.ficha_del_proyecto(&en)
                .contains(&("Stories".into(), "2".into()))
        );
        // Las tablas del archivo, como las de un Revit.
        let t = crate::al_lado::Tabla::de_texto(
            r#"{"tablas":[{"id":1,"nombre":"LOAD PATTERNS","categoria":"caso","columnas":["Name","Type","Self weight"],"filas":[["Dead","Dead","1"],["Live","Live","0"]]}]}"#,
        );
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].filas[0], ["Dead", "Dead", "1"]);
    }
}

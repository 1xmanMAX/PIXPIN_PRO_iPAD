//! Cada formato con un modelo sintético (`tests/comun`): lo que se lee, sus unidades, sus secciones, sus áreas, sus
//! pisos y sus cargas.

mod comun;

use lector_estructural::geometria::{Clase, De, Opciones, escena};
use lector_estructural::*;

fn cerca(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * (1.0 + a.abs().max(b.abs()))
}

fn nudo<'a>(m: &'a ModeloEstructural, n: &str) -> &'a Nudo {
    m.nudos.iter().find(|x| x.nombre == n).unwrap()
}

fn barra<'a>(m: &'a ModeloEstructural, n: &str) -> &'a Barra {
    m.barras.iter().find(|x| x.nombre == n).unwrap()
}

/// El volumen con signo de una pieza (positivo si sus caras miran hacia fuera).
fn volumen(p: &geometria::Pieza) -> f64 {
    p.indices
        .chunks_exact(3)
        .map(|t| {
            let (a, b, c) = (
                p.puntos[t[0] as usize],
                p.puntos[t[1] as usize],
                p.puntos[t[2] as usize],
            );
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum()
}

#[test]
fn sap2000_en_kgf_y_cm() {
    let m = leer_bytes(comun::S2K.as_bytes(), "portico.s2k").unwrap();
    assert_eq!(m.formato, Formato::Sap2000);
    assert_eq!(m.programa.as_deref(), Some("SAP2000 24.0.0"));
    assert_eq!(m.unidades.texto(), "kgf, cm, C");
    assert!(cerca(m.unidades.a_metros, 0.01));
    assert_eq!(m.titulo.as_deref(), Some("Pórtico de prueba"));
    assert_eq!(m.nudos.len(), 8);
    // El nudo en un sistema girado 90° con origen en (1000, 0, 0), y el cilíndrico.
    let p = nudo(&m, "7").p;
    assert!(cerca(p[0], 1000.0) && cerca(p[1], 100.0), "{p:?}");
    let p = nudo(&m, "8").p;
    assert!(p[0].abs() < 1e-9 && cerca(p[1], 200.0) && cerca(p[2], 50.0));
    // La barra que nombra un nudo que no está no se dibuja, y se avisa.
    assert_eq!(m.barras.len(), 4);
    assert!(m.avisos.iter().any(|a| a.contains("no están")));
    // Por su dirección: columnas, viga y una barra inclinada.
    assert_eq!(barra(&m, "C1").tipo, TipoBarra::Columna);
    assert_eq!(barra(&m, "V1").tipo, TipoBarra::Viga);
    assert_eq!(barra(&m, "R1").tipo, TipoBarra::Barra);
    assert_eq!(barra(&m, "C1").angulo, 90.0);
    assert_eq!(barra(&m, "V1").punto_cardinal, 8);
    // Las secciones.
    assert_eq!(
        m.seccion("COL30X40").unwrap().forma,
        Forma::Rectangular { h: 40.0, b: 30.0 }
    );
    assert!(
        matches!(m.seccion("TUBO").unwrap().forma, Forma::Tubo { d, t } if d == 30.0 && t == 1.0)
    );
    assert!(matches!(
        m.seccion("CAJA").unwrap().forma,
        Forma::Cajon { .. }
    ));
    assert!(matches!(m.seccion("W14X22").unwrap().forma, Forma::I { h, .. } if h == 34.9));
    assert_eq!(m.material_de_barra(barra(&m, "C1")), Some("CONC280"));
    // La losa, con su espesor de su sección.
    assert_eq!(m.areas.len(), 1);
    assert_eq!(m.areas[0].espesor, Some(15.0));
    assert_eq!(m.areas[0].seccion.as_deref(), Some("LOSA15"));
    // Los apoyos.
    assert_eq!(m.apoyos.len(), 2);
    assert_eq!(m.apoyos[0].clase(), ClaseDeApoyo::Empotrado);
    assert_eq!(m.apoyos[1].clase(), ClaseDeApoyo::Articulado);
    // Las cargas, en su elemento, y las tablas.
    assert!(m.cargas.iter().any(|c| c.patron == "MUERTA"
        && matches!(c.sobre, Sobre::Barra(_))
        && c.texto.contains("FOverLA=12")));
    assert!(
        m.cargas
            .iter()
            .any(|c| c.patron == "VIVA" && matches!(c.sobre, Sobre::Nudo(_)))
    );
    assert!(m.cargas.iter().any(|c| matches!(c.sobre, Sobre::Area(0))));
    for (n, clase) in [
        ("LOAD PATTERN DEFINITIONS", "caso"),
        ("COMBINATION DEFINITIONS", "combinacion"),
        ("JOINT DISPLACEMENTS", "resultado"),
        ("FRAME LOADS - DISTRIBUTED", "carga"),
    ] {
        let t = m
            .tablas
            .iter()
            .find(|t| t.nombre == n)
            .unwrap_or_else(|| panic!("falta {n}"));
        assert_eq!(t.clase, clase);
    }
    let d = m
        .tablas
        .iter()
        .find(|t| t.nombre == "JOINT DISPLACEMENTS")
        .unwrap();
    assert!(d.columnas.contains(&"U3".to_string()));
    assert_eq!(
        d.filas[0][d.columnas.iter().position(|c| c == "U3").unwrap()],
        "-0.003"
    );
    // Niveles deducidos: la base y la cota de la viga y la losa (300 cm).
    assert_eq!(m.pisos.len(), 2);
    assert!(m.pisos.iter().all(|p| p.deducido));
    assert!(cerca(m.pisos[1].cota, 300.0));
}

#[test]
fn la_escena_de_sap2000_en_metros() {
    let m = leer_bytes(comun::S2K.as_bytes(), "portico.$2k").unwrap();
    let e = escena(&m, &Opciones::default());
    assert_eq!(e.piezas.len(), 4 + 1 + 2);
    for p in &e.piezas {
        assert!(volumen(p) > 0.0, "{:?} {}", p.clase, p.nombre);
        assert_eq!(p.puntos.len(), p.normales.len());
        assert!(p.indices.iter().all(|&i| (i as usize) < p.puntos.len()));
    }
    // La columna de 30×40 cm y 3 m: 0,36 m³.
    let c1 = e.piezas.iter().find(|p| p.nombre == "C1").unwrap();
    assert!((volumen(c1) - 0.3 * 0.4 * 3.0).abs() < 1e-9);
    // La viga con el punto 8: su cara de arriba a 3 m.
    let v1 = e.piezas.iter().find(|p| p.nombre == "V1").unwrap();
    let z = v1.puntos.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
    assert!((z - 3.0).abs() < 1e-9);
    // La losa de 15 cm, con su cara de arriba en su cota.
    let l = e.piezas.iter().find(|p| p.clase == Clase::Losa).unwrap();
    assert!((volumen(l) - 6.0 * 5.0 * 0.15).abs() < 1e-6);
    assert!((l.puntos.iter().map(|p| p[2]).fold(f64::MIN, f64::max) - 3.0).abs() < 1e-9);
    // La ficha: con las unidades del archivo.
    let f = ficha::de_pieza(&m, c1);
    let v = |k: &str| {
        f.iter()
            .find(|(a, _)| a == k)
            .map(|(_, b)| b.clone())
            .unwrap_or_default()
    };
    assert_eq!(v("Sección"), "COL30X40");
    assert_eq!(v("Medidas"), "40 × 30 cm");
    assert_eq!(v("Longitud"), "300 cm");
    assert_eq!(v("Nudo I"), "1 · (0, 0, 0) cm");
    assert_eq!(v("Material"), "CONC280 (Concrete)");
    let f = ficha::de_pieza(&m, v1);
    assert!(
        f.iter()
            .any(|(k, t)| k == "Carga MUERTA" && t.contains("FOverLA=12"))
    );
    let ap = e.piezas.iter().find(|p| p.clase == Clase::Apoyo).unwrap();
    let f = ficha::de_pieza(&m, ap);
    assert!(
        f.iter()
            .any(|(k, t)| k == "Restricciones" && t == "UX UY UZ RX RY RZ")
    );
    let r = ficha::resumen(&m);
    assert!(r.iter().any(|(k, v)| k == "Unidades" && v == "kgf, cm, C"));
}

#[test]
fn etabs_con_sus_pisos() {
    let m = leer_bytes(comun::E2K.as_bytes(), "edificio.e2k").unwrap();
    assert_eq!(m.formato, Formato::Etabs);
    assert_eq!(m.programa.as_deref(), Some("ETABS 21.0.0"));
    assert_eq!(m.unidades.texto(), "kN, m, C");
    assert_eq!(m.titulo.as_deref(), Some("Edificio de prueba"));
    // Los pisos de abajo arriba, desde la cota de la base.
    let pisos: Vec<(&str, f64)> = m
        .pisos
        .iter()
        .map(|p| (p.nombre.as_str(), p.cota))
        .collect();
    assert_eq!(pisos, vec![("Base", 1.0), ("Piso1", 5.0), ("Piso2", 8.5)]);
    // Cada asignación pone la línea en su piso: C1 dos veces; la que no existe, se avisa.
    assert_eq!(m.barras.iter().filter(|b| b.nombre == "C1").count(), 2);
    assert!(m.avisos.iter().any(|a| a.contains("asignaciones")));
    let c1 = m
        .barras
        .iter()
        .find(|b| b.nombre == "C1" && b.seccion.as_deref() == Some("CIRC"))
        .unwrap();
    assert!(cerca(m.nudos[c1.i].p[2], 5.0) && cerca(m.nudos[c1.j].p[2], 8.5));
    assert_eq!(c1.tipo, TipoBarra::Columna);
    // El arriostre de dos pisos: de la base al Piso2.
    let d1 = barra(&m, "D1");
    assert_eq!(d1.tipo, TipoBarra::Arriostre);
    assert!(cerca(m.nudos[d1.i].p[2], 1.0) && cerca(m.nudos[d1.j].p[2], 8.5));
    // Una línea sin asignar no existe.
    assert!(!m.barras.iter().any(|b| b.nombre == "SOLA"));
    // El muro: dos puntos un piso más abajo.
    let w = m.areas.iter().find(|a| a.nombre == "W1").unwrap();
    assert_eq!(w.tipo, TipoArea::Muro);
    let zs: Vec<f64> = w.nudos.iter().map(|&i| m.nudos[i].p[2]).collect();
    assert_eq!(zs, vec![1.0, 1.0, 5.0, 5.0]);
    assert_eq!(w.espesor, Some(0.25));
    assert_eq!(m.areas.iter().filter(|a| a.nombre == "F1").count(), 2);
    // Los apoyos (y el muelle del punto 5, que baja 0,5 de su piso).
    assert_eq!(m.apoyos.len(), 3);
    let muelle = m.apoyos.iter().find(|a| a.muelle).unwrap();
    assert!(cerca(m.nudos[muelle.nudo].p[2], 4.5));
    // Las secciones: el IPE300 de catálogo, con medidas aproximadas en metros.
    let ipe = m.seccion("IPE300").unwrap();
    assert!(ipe.aproximada);
    assert!(matches!(ipe.forma, Forma::I { h, .. } if cerca(h, 0.3)));
    // La rejilla y las cargas.
    assert_eq!(m.ejes.len(), 3);
    assert!(
        m.cargas
            .iter()
            .any(|c| c.patron == "Dead" && matches!(c.sobre, Sobre::Barra(_)))
    );
    assert!(
        m.cargas
            .iter()
            .any(|c| c.patron == "Live" && matches!(c.sobre, Sobre::Area(_)))
    );
    assert!(
        m.tablas
            .iter()
            .any(|t| t.nombre == "LOAD COMBINATIONS" && t.filas.len() == 2)
    );
    // La escena: con sus niveles, y cada pieza en el suyo.
    let e = escena(&m, &Opciones::default());
    assert_eq!(e.niveles.len(), 3);
    assert!(e.piezas.iter().all(|p| p.piso.is_some()));
    assert!(e.piezas.iter().all(|p| volumen(p) > 0.0));
    let f = ficha::de_pieza(&m, e.piezas.iter().find(|p| p.nombre == "D1").unwrap());
    assert!(
        f.iter()
            .any(|(k, v)| k == "Nudo I" && v == "1 · (0, 0, 1) m · Base")
    );
}

#[test]
fn safe_por_objetos() {
    let m = leer_bytes(comun::F2K.as_bytes(), "zapata.f2k").unwrap();
    assert_eq!(m.formato, Formato::Safe);
    assert_eq!(m.unidades.texto(), "tonf, m, C");
    assert_eq!(m.areas.len(), 1);
    assert_eq!(m.areas[0].nombre, "Z1");
    assert_eq!(m.areas[0].espesor, Some(0.5));
    assert_eq!(m.areas[0].tipo, TipoArea::Losa);
    assert_eq!(m.apoyos.len(), 1);
}

#[test]
fn csibridge_como_sap2000() {
    let t = comun::S2K.replace("ProgramName=SAP2000", "ProgramName=CSiBridge");
    let m = leer_bytes(t.as_bytes(), "puente.b2k").unwrap();
    assert_eq!(m.formato, Formato::CsiBridge);
    assert_eq!(m.barras.len(), 4);
}

#[test]
fn staad_con_y_arriba() {
    let m = leer_bytes(comun::STD.as_bytes(), "portico.std").unwrap();
    assert_eq!(m.formato, Formato::Staad);
    assert_eq!(m.unidades.texto(), "kip, ft");
    assert!(cerca(m.unidades.a_metros, 0.3048));
    assert_eq!(m.titulo.as_deref(), Some("PORTICO DE PRUEBA"));
    assert!(m.y_arriba);
    // (x, y, z) de STAAD a Z arriba: el nudo 2 (0, 10, 0) queda a 10 de altura; el renglón con «-» sigue.
    assert_eq!(nudo(&m, "2").p, [0.0, 0.0, 10.0]);
    assert_eq!(nudo(&m, "6").p, [20.0, -15.0, 10.0]);
    assert_eq!(m.como_en_el_archivo(nudo(&m, "6").p), [20.0, 10.0, 15.0]);
    assert_eq!(m.barras.len(), 5);
    assert_eq!(barra(&m, "1").tipo, TipoBarra::Columna);
    assert_eq!(barra(&m, "2").tipo, TipoBarra::Viga);
    assert_eq!(barra(&m, "1").angulo, 90.0);
    assert_eq!(barra(&m, "2").seccion.as_deref(), Some("PRIS 2x1"));
    assert_eq!(
        m.seccion("PRIS 2x1").unwrap().forma,
        Forma::Rectangular { h: 2.0, b: 1.0 }
    );
    assert_eq!(
        m.seccion("PRIS Ø1.5").unwrap().forma,
        Forma::Circular { d: 1.5 }
    );
    let w = m.seccion("W12X26").unwrap();
    assert!(w.aproximada && matches!(w.forma, Forma::I { h, .. } if cerca(h, 1.0)));
    assert_eq!(barra(&m, "4").seccion.as_deref(), Some("PRIS Ø1.5"));
    assert_eq!(barra(&m, "5").seccion.as_deref(), Some("PRIS Ø1.5"));
    assert_eq!(m.material_de_barra(barra(&m, "3")), Some("CONCRETE"));
    assert_eq!(m.areas.len(), 1);
    assert_eq!(m.areas[0].espesor, Some(0.5));
    assert_eq!(m.apoyos.len(), 2);
    assert_eq!(m.apoyos[0].clase(), ClaseDeApoyo::Empotrado);
    assert_eq!(m.apoyos[1].clase(), ClaseDeApoyo::Articulado);
    assert!(m.cargas.iter().any(|c| c.patron.contains("PESO PROPIO")
        && matches!(c.sobre, Sobre::Barra(_))
        && c.texto == "UNI GY -1.5"));
    assert!(
        m.cargas
            .iter()
            .any(|c| matches!(c.sobre, Sobre::Nudo(_)) && c.texto == "FX 3")
    );
    let combos = m
        .tablas
        .iter()
        .find(|t| t.nombre == "LOAD COMBINATIONS")
        .unwrap();
    assert_eq!(
        combos.filas[0],
        vec!["10".to_string(), "ULTIMA".into(), "1 1.4".into()]
    );
    let e = escena(&m, &Opciones::default());
    assert!(e.piezas.iter().all(|p| volumen(p) > 0.0));
    // La ficha da las coordenadas como en STAAD.
    let f = ficha::de_pieza(
        &m,
        e.piezas
            .iter()
            .find(|p| p.nombre == "4" && matches!(p.de, De::Barra(_)))
            .unwrap(),
    );
    assert!(
        f.iter()
            .any(|(k, v)| k == "Nudo J" && v == "5 · (0, 10, 15) ft"),
        "{f:?}"
    );
}

#[test]
fn staad_generado_con_listas() {
    let t = "STAAD SPACE\nUNIT METER KN\nJOINT COORDINATES\n1 0 0 0 5 4 0 0\n11 0 3 0 15 4 3 0\nMEMBER INCIDENCES\n1 1 11 5\n10 11 12 13\nSUPPORTS\n1 TO 5 BY 2 FIXED BUT MZ\nFINISH\n";
    let m = leer_bytes(t.as_bytes(), "gen.std").unwrap();
    assert_eq!(m.nudos.len(), 10);
    assert!(cerca(nudo(&m, "3").p[0], 2.0));
    assert_eq!(m.barras.len(), 5 + 4);
    assert_eq!(m.apoyos.len(), 3);
    assert_eq!(m.apoyos[0].clase(), ClaseDeApoyo::Articulado);
}

#[test]
fn opensees_con_bucles() {
    let m = leer_bytes(comun::TCL.as_bytes(), "portico.tcl").unwrap();
    assert_eq!(m.formato, Formato::OpenSees);
    assert_eq!(m.unidades.texto(), "kN, m");
    assert_eq!(m.nudos.len(), 6);
    assert_eq!(m.barras.len(), 6);
    // En 2D: (x, y) → (x, 0, y).
    assert_eq!(nudo(&m, "6").p, [5.0, 0.0, 6.0]);
    assert_eq!(barra(&m, "11").tipo, TipoBarra::Columna);
    assert_eq!(barra(&m, "31").tipo, TipoBarra::Viga);
    // La sección equivalente de A = 0,16 e I = 0,002133: un rectángulo de 0,4 × 0,4.
    let s = m
        .seccion(barra(&m, "11").seccion.as_deref().unwrap())
        .unwrap();
    assert!(
        matches!(s.forma, Forma::Rectangular { h, b } if (h - 0.4).abs() < 1e-3 && (b - 0.4).abs() < 1e-3)
    );
    assert_eq!(m.apoyos.len(), 2);
    assert_eq!(m.apoyos[0].clase(), ClaseDeApoyo::Deslizante);
    assert!(
        m.cargas
            .iter()
            .any(|c| matches!(c.sobre, Sobre::Nudo(_)) && c.patron == "Plain 1")
    );
    assert_eq!(m.pisos.len(), 3);
}

#[test]
fn robot_en_texto() {
    let m = leer_bytes(comun::STR.as_bytes(), "prueba.str").unwrap();
    assert_eq!(m.formato, Formato::Robot);
    assert_eq!(m.programa.as_deref(), Some("ROBOT 97 v.30.0"));
    assert_eq!(m.unidades.texto(), "kN, m");
    assert_eq!(m.barras.len(), 3);
    assert_eq!(m.apoyos.len(), 2);
    assert_eq!(m.apoyos[0].clase(), ClaseDeApoyo::Empotrado);
    let s = m
        .seccion(barra(&m, "2").seccion.as_deref().unwrap())
        .unwrap();
    assert!(matches!(s.forma, Forma::Tubo { d, t } if cerca(d, 0.3) && cerca(t, 0.01)));
    let s = m
        .seccion(barra(&m, "1").seccion.as_deref().unwrap())
        .unwrap();
    assert!(matches!(s.forma, Forma::Rectangular { h, b } if cerca(h, 0.3) && cerca(b, 0.4)));
    assert!(
        m.tablas
            .iter()
            .any(|t| t.nombre == "LOADS" && t.filas.len() == 1)
    );
}

#[test]
fn los_binarios_se_reconocen_y_no_se_leen() {
    for (p, v, ext) in [
        ("SAP2000", "24.0.0", "sdb"),
        ("ETABS 2016", "16.2.1", "edb"),
        ("SAFE", "20.0.0", "fdb"),
    ] {
        let b = comun::binario(p, v);
        match leer_bytes(&b, &format!("modelo.{ext}")) {
            Err(Error::Binario {
                info: Some(i),
                extension,
            }) => {
                assert_eq!(i.programa, p);
                assert_eq!(i.version, v);
                assert!(i.miniatura.is_some() && i.comprimido);
                assert_eq!(extension, ext);
            }
            otro => panic!("{otro:?}"),
        }
        assert!(parece_estructural(&b, "sin_extension"));
    }
    // Con la extensión, aunque esté vacío o roto: se dice cómo exportarlo.
    let e = leer_bytes(b"", "x.edb").unwrap_err();
    assert!(e.to_string().contains(".e2k"));
}

#[test]
fn la_deteccion_por_dentro() {
    assert!(parece_estructural(comun::STD.as_bytes(), "a.std"));
    assert!(!parece_estructural(
        b"#include <stdio.h>\nint main(){}",
        "a.std"
    ));
    assert!(parece_estructural(comun::TCL.as_bytes(), "a.tcl"));
    assert!(!parece_estructural(
        b"proc hola {} { puts hola }\nhola\n",
        "a.tcl"
    ));
    assert!(parece_estructural(comun::STR.as_bytes(), "a.str"));
    assert!(!parece_estructural(b"hola=mundo\n", "a.str"));
    assert!(parece_estructural(b"cualquier cosa", "a.s2k"));
    assert!(parece_estructural(comun::E2K.as_bytes(), "exportado.txt"));
    assert_eq!(extension("C:\\obras\\Edificio 1.$ET"), "$et");
}

#[test]
fn safe_en_su_copia_de_texto() {
    for nombre in ["losa.$sf", "LOSA.$SF", "losa.f2k"] {
        let m = leer_bytes(comun::SF.as_bytes(), nombre).unwrap();
        assert_eq!(m.formato, Formato::Safe, "{nombre}");
        assert_eq!(m.unidades.texto(), "kN, m, C");
        assert_eq!(m.areas.len(), 1);
        assert_eq!(m.areas[0].tipo, TipoArea::Losa);
        assert_eq!(m.areas[0].espesor, Some(0.25));
        assert_eq!(m.barras.len(), 1);
        assert_eq!(m.barras[0].tipo, TipoBarra::Columna);
        assert_eq!(m.barras[0].seccion.as_deref(), Some("C40"));
        assert!(m.seccion("C40").is_some_and(|s| s.forma.valida()));
        assert_eq!(m.apoyos.len(), 1);
        assert_eq!(m.cargas.len(), 1);
        assert!(
            m.tablas
                .iter()
                .any(|t| t.nombre == "LOAD COMBINATIONS" && t.clase == "combinacion")
        );
        assert!(
            m.tablas
                .iter()
                .any(|t| t.nombre.starts_with("SLAB PROPERTIES") && t.clase == "definicion")
        );
    }
    assert!(es_extension_propia("$SF"));
}

#[test]
fn binario_de_sap2000_vista_rapida() {
    let b = csi_binario::sintetico::sap2000(3, 2, 2, 6);
    for nombre in ["portico.sdb", "PORTICO.SDB", "copia.sbk", "sin_nombre"] {
        let m = leer_bytes(&b, nombre).unwrap_or_else(|e| panic!("{nombre}: {e}"));
        assert_eq!(m.formato, Formato::Sap2000);
        assert_eq!(m.programa.as_deref(), Some("SAP2000 24.1.0"));
        assert_eq!(m.unidades.texto(), "kN, m, C");
        assert_eq!(m.nudos.len(), 4 * 3 * 3);
        assert_eq!(m.barras.len(), 2 * (4 * 3 + 3 * 3));
        assert_eq!(
            m.barras
                .iter()
                .filter(|x| x.tipo == TipoBarra::Columna)
                .count(),
            24
        );
        assert_eq!(m.areas.len(), 6);
        assert!(m.areas.iter().all(|a| a.tipo == TipoArea::Losa));
        assert_eq!(m.apoyos.len(), 12);
        assert!(m.apoyos.iter().all(|a| a.impedidos == [true; 6]));
        assert!(cerca(nudo(&m, "36").p[2], 6.0));
        assert!(m.avisos.iter().any(|a| a.contains("Vista rápida")));
        assert!(
            m.tablas
                .iter()
                .any(|t| t.nombre == "LOAD PATTERNS" && t.filas[0][0] == "DEAD")
        );
        assert_eq!(m.materiales[0].nombre, "4000Psi");
        let e = escena(&m, &Opciones::default());
        assert_eq!(e.piezas.len(), 42 + 6 + 12);
    }
    // Las unidades en pulgadas (eUnits 3: kip, in, F).
    let m = leer_bytes(&csi_binario::sintetico::sap2000(1, 1, 1, 3), "a.sdb").unwrap();
    assert_eq!(m.unidades.texto(), "kip, in, F");
}

#[test]
fn binario_de_etabs_vista_rapida() {
    let b = csi_binario::sintetico::etabs(3, 2);
    for nombre in ["edificio.edb", "EDIFICIO.EDB", "respaldo.ebk", "x"] {
        let m = leer_bytes(&b, nombre).unwrap_or_else(|e| panic!("{nombre}: {e}"));
        assert_eq!(m.formato, Formato::Etabs);
        assert_eq!(m.programa.as_deref(), Some("ETABS 22.50"));
        assert_eq!(m.unidades.texto(), "N, mm, C");
        assert_eq!(
            m.pisos
                .iter()
                .map(|p| p.nombre.as_str())
                .collect::<Vec<_>>(),
            ["Base", "Story1", "Story2"]
        );
        assert!(cerca(m.pisos[2].cota, 6000.0));
        assert_eq!(m.nudos.len(), 12);
        assert_eq!(m.barras.len(), 2 * (4 + 3));
        assert_eq!(
            m.barras
                .iter()
                .filter(|x| x.tipo == TipoBarra::Viga)
                .count(),
            6
        );
        assert_eq!(m.areas.len(), 1);
        assert_eq!(m.areas[0].tipo, TipoArea::Muro);
        // Cada cosa en su piso.
        assert_eq!(
            barra(&m, "5").piso.map(|p| m.pisos[p].nombre.as_str()),
            Some("Story1")
        );
        assert_eq!(
            barra(&m, "8").piso.map(|p| m.pisos[p].nombre.as_str()),
            Some("Story2")
        );
        assert!(
            m.tablas
                .iter()
                .any(|t| t.nombre == "FRAME SECTIONS" && t.filas[0][0] == "C500x500")
        );
    }
    // De las dos versiones de la cabecera, la de dos puntos es la del programa.
    let mut b2 = b.clone();
    b2[32..48].copy_from_slice(b"22.5.1          ");
    assert_eq!(binario::identificar(&b2).unwrap().texto(), "ETABS 22.5.1");
}

#[test]
fn binarios_sin_vista_rapida_dan_su_ficha() {
    // Uno antiguo, sin comprimir: se reconoce, no se lee.
    let mut b = Vec::new();
    for t in ["SAP2000", "15.1.0", "15.04"] {
        let mut x = t.as_bytes().to_vec();
        x.resize(16, b' ');
        b.extend(x);
    }
    b.extend([6, 0, 0, 0, 3, 0, 0, 0, 4, 0, b'n', b't']);
    match leer_bytes(&b, "viejo.sdb") {
        Err(Error::Binario { info: Some(i), .. }) => {
            assert_eq!(i.contenedor, binario::Contenedor::CsiSinComprimir)
        }
        otro => panic!("{otro:?}"),
    }
    // CYPECAD, Tekla y Robot por su extensión (y lo que haya dentro).
    for (n, p) in [
        ("obra.c3e", "CYPECAD"),
        ("obra.CYP", "CYPECAD"),
        ("modelo.db1", "Tekla Structures"),
        ("nave.rtd", "Robot Structural Analysis"),
    ] {
        match leer_bytes(b"\x00\x01\x02 datos propios", n) {
            Err(Error::Binario {
                info: Some(i),
                extension,
            }) => {
                assert_eq!(i.programa, p, "{n}");
                assert!(
                    binario::como_exportar(&extension).contains(if p.starts_with("Robot") {
                        ".str"
                    } else {
                        "IFC"
                    })
                );
            }
            otro => panic!("{n}: {otro:?}"),
        }
    }
    // Un modelo de ETABS comprimido pero vacío: su ficha dice lo que tiene (los pisos).
    let mut v = Vec::new();
    csi_binario::sintetico::registro(&mut v, "Story", 3);
    csi_binario::sintetico::cadena(&mut v, &csi_binario::sintetico::guid(1));
    csi_binario::sintetico::cadena(&mut v, "Azotea");
    v.extend([0u8; 4]);
    v.extend(3.0f64.to_le_bytes());
    v.extend(3.0f64.to_le_bytes());
    let b = csi_binario::sintetico::archivo("ETABS", "21.10", &v, true);
    match leer_bytes(&b, "vacio.edb") {
        Err(Error::Binario { info: Some(i), .. }) => {
            assert_eq!(i.contenedor, binario::Contenedor::CsiPorTrozos);
            assert!(
                i.datos
                    .iter()
                    .any(|(k, v)| k == "Pisos" && v.contains("Azotea")),
                "{:?}",
                i.datos
            );
        }
        otro => panic!("{otro:?}"),
    }
}

#[test]
fn reconocidos_por_dentro_con_cualquier_nombre() {
    // Texto de CSI, de ETABS, de STAAD y de Robot sin su extensión (un `content://` sin nombre, un .txt).
    for (t, n) in [
        (comun::S2K, "descarga"),
        (comun::E2K, "modelo.txt"),
        (comun::SF, "123"),
        (comun::STD, "archivo.dat"),
        (comun::STR, "x"),
    ] {
        assert!(parece_estructural(t.as_bytes(), n), "{n}");
        assert!(leer_bytes(t.as_bytes(), n).is_ok(), "{n}");
    }
    // Lo que no lo es, no.
    assert!(!parece_estructural(
        b"Querido diario: hoy TABLE: no",
        "nota.txt"
    ));
    assert!(!parece_estructural(b"STAADIO de la ciudad", "a.txt"));
    // Los binarios, por sus primeros bytes.
    let b = csi_binario::sintetico::sap2000(1, 1, 1, 6);
    assert!(parece_estructural(&b[..4096.min(b.len())], "sin_nombre"));
}

#[test]
fn un_binario_con_su_copia_de_texto_al_lado() {
    let d = std::env::temp_dir().join(format!("copia-de-texto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let edb = d.join("Torre.EDB");
    std::fs::write(&edb, csi_binario::sintetico::etabs(3, 2)).unwrap();
    // Sin copia: la vista rápida.
    assert!(copia_de_texto(&edb).is_none());
    let m = leer_archivo(&edb).unwrap();
    assert!(m.avisos.iter().any(|a| a.contains("Vista rápida")));
    // Con la copia que ETABS guarda al lado (en otras mayúsculas): se lee la copia, que está completa.
    let copia = d.join("TORRE.$et");
    std::fs::write(&copia, comun::E2K).unwrap();
    let (c, vieja) = copia_de_texto(&edb).unwrap();
    assert_eq!(c.file_name().unwrap().to_string_lossy(), "TORRE.$et");
    assert!(!vieja);
    let m = leer_archivo(&edb).unwrap();
    assert!(m.avisos[0].contains("TORRE.$et"), "{:?}", m.avisos);
    assert!(!m.secciones.is_empty());
    // Una copia mucho más antigua que el binario: manda el binario, y se avisa de la copia.
    let hace_una_hora = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(&copia)
        .unwrap()
        .set_modified(hace_una_hora)
        .unwrap();
    assert!(copia_de_texto(&edb).unwrap().1);
    let m = leer_archivo(&edb).unwrap();
    assert!(m.avisos.iter().any(|a| a.contains("Vista rápida")));
    assert!(m.avisos.iter().any(|a| a.contains("más antigua")));
    // Y lo mismo con los otros: .sdb → .$2k o .s2k.
    let sdb = d.join("portico.sdb");
    std::fs::write(&sdb, csi_binario::sintetico::sap2000(1, 1, 1, 6)).unwrap();
    std::fs::write(d.join("portico.s2k"), comun::S2K).unwrap();
    assert!(leer_archivo(&sdb).unwrap().avisos[0].contains("portico.s2k"));
    let _ = std::fs::remove_dir_all(&d);
}

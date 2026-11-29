//! **Los lectores de la estacion total** (Android 0.257,
//! `EstacionTotalTest.kt`), con archivos sinteticos escritos aqui desde la
//! especificacion de cada formato (nada de muestras de nadie) y casos
//! calculados a mano.

use super::*;
use crate::avance::Avance;
use crate::estado::pruebas::reloj;
use crate::estado::{Anadidos, Estado};
use crate::puntos::Ejes;

/// Una palabra de GSI: el WI, cuatro de informacion, el signo y el dato
/// rellenado con ceros a `largo`.
fn w(wi: u32, info: &str, dato: &str, largo: usize) -> String {
    let (signo, d) = match dato.strip_prefix('-') {
        Some(d) => ('-', d),
        None => ('+', dato),
    };
    format!("{wi:02}{info}{signo}{d:0>largo$} ")
}

fn w8(wi: u32, info: &str, dato: &str) -> String {
    w(wi, info, dato, 8)
}

fn w16(wi: u32, info: &str, dato: &str) -> String {
    w(wi, info, dato, 16)
}

fn gsi8() -> String {
    [
        w8(11, "0001", "P101")
            + &w8(81, "..10", "1000000")
            + &w8(82, "..10", "2000000")
            + &w8(83, "..10", "100500")
            + &w8(71, "....", "TN"),
        w8(11, "0002", "102")
            + &w8(81, "..10", "1010000")
            + &w8(82, "..10", "2005000")
            + &w8(83, "..10", "-1000"),
        "esto no es una línea de GSI".to_string(),
        w8(11, "0003", "103") + &w8(81, "..16", "10200000") + &w8(82, "..16", "20100000"),
    ]
    .join("\r\n")
        + "\r\n"
}

fn gsi16() -> String {
    [
        // La estacion: nombre, E, N, H y altura de instrumento.
        "*".to_string()
            + &w16(11, "0001", "EST1")
            + &w16(84, "..10", "1000000")
            + &w16(85, "..10", "1000000")
            + &w16(86, "..10", "100000")
            + &w16(88, "..10", "1500"),
        // Radiacion en g.mmss (unidad 4): Hz 45°, V 90°, 100 m, prisma 1.5.
        "*".to_string()
            + &w16(11, "0002", "200")
            + &w16(21, ".324", "4500000")
            + &w16(22, ".324", "9000000")
            + &w16(31, "..00", "100000")
            + &w16(87, "..10", "1500")
            + &w16(71, "....", "BC"),
        // La misma en gon (unidad 2): 50 y 100.
        "*".to_string()
            + &w16(11, "0003", "201")
            + &w16(21, ".322", "5000000")
            + &w16(22, ".322", "10000000")
            + &w16(31, "..00", "100000"),
        // Un punto con coordenadas ya calculadas.
        "*".to_string()
            + &w16(11, "0004", "300")
            + &w16(81, "..10", "1234567")
            + &w16(82, "..10", "7654321")
            + &w16(83, "..10", "99999"),
        // Solo angulos: no se puede reducir.
        "*".to_string() + &w16(11, "0005", "400") + &w16(21, ".324", "1000000"),
    ]
    .join("\n")
}

fn nombres(i: &Importado) -> Vec<&str> {
    i.puntos.iter().map(|p| p.nombre.as_str()).collect()
}

fn ne(p: &Punto) -> (&str, &str) {
    (p.texto_este.as_str(), p.texto_norte.as_str())
}

#[test]
fn gsi8_con_coordenadas() {
    let t = gsi8();
    assert_eq!(detectar(&t), Formato::Gsi8);
    let l = leer(&t);
    assert_eq!(l.formato, Formato::Gsi8);
    assert_eq!(nombres(&l), ["P101", "102", "103"]);
    let p = &l.puntos[0];
    assert_eq!(ne(p), ("1000.000", "2000.000"));
    assert_eq!(p.texto_cota.as_deref(), Some("100.500"));
    assert_eq!(p.descripcion, "TN");
    assert_eq!(l.puntos[1].descripcion, "", "sin codigo, vacio");
    assert_eq!(l.puntos[1].texto_cota.as_deref(), Some("-1.000"));
    // La unidad 6 es la decima de milimetro.
    assert_eq!(l.puntos[2].texto_este, "1020.0000");
    assert_eq!(l.puntos[2].cota, None);
    assert_eq!(l.omitidas, [3]);
}

#[test]
fn gsi16_reduce_las_observaciones_desde_la_estacion() {
    let t = gsi16();
    assert_eq!(detectar(&t), Formato::Gsi16);
    let l = leer(&t);
    assert_eq!(nombres(&l), ["EST1", "200", "201", "300"]);
    assert_eq!(l.reducidos, 2);
    for p in &l.puntos[1..3] {
        assert_eq!(ne(p), ("1070.711", "1070.711"), "{}", p.nombre);
        assert_eq!(p.texto_cota.as_deref(), Some("100.000"));
    }
    assert_eq!(l.puntos[1].descripcion, "BC");
    assert_eq!(ne(&l.puntos[3]), ("1234.567", "7654.321"));
    assert_eq!(l.puntos[0].texto_este, "1000.000");
    assert_eq!(l.omitidas, [5]);
}

#[test]
fn gsi_el_bloque_de_codigo_vale_para_el_punto_siguiente() {
    let t = w8(41, "0001", "TN")
        + "\n"
        + &w8(11, "0002", "5")
        + &w8(81, "..10", "1000")
        + &w8(82, "..10", "2000")
        + "\n";
    let l = leer(&t);
    assert_eq!(l.puntos.len(), 1);
    assert_eq!(l.puntos[0].descripcion, "TN");
    assert_eq!(l.puntos[0].texto_este, "1.000");
}

fn der(s: &str, n: usize) -> String {
    format!("{s:>n$}")
}

fn izq(s: &str, n: usize) -> String {
    format!("{s:<n$}")
}

fn sdr4() -> String {
    [
        "00NMSDR33 V04-04.02    25-Nov-26 10:00 111111".to_string(),
        "08KI".to_string()
            + &izq("1", 4)
            + &der("1000.000", 10)
            + &der("2000.000", 10)
            + &der("100.000", 10)
            + &izq("TN", 16),
        "08KI".to_string()
            + &izq("2", 4)
            + &der("1010.500", 10)
            + &der("2005.250", 10)
            + &der("", 10),
        "02TP".to_string()
            + &izq("ST1", 4)
            + &der("1000.000", 10)
            + &der("1000.000", 10)
            + &der("100.000", 10)
            + &der("1.500", 10)
            + &izq("EST", 16),
        "03NM".to_string() + &der("1.500", 10),
        "09F1".to_string()
            + &izq("ST1", 4)
            + &izq("10", 4)
            + &der("100.000", 10)
            + &der("90.0000", 10)
            + &der("45.0000", 10)
            + &izq("BC", 16),
        "07TP".to_string()
            + &izq("ST1", 4)
            + &izq("1", 4)
            + &der("90.0000", 10)
            + &der("45.0000", 10),
        "09F1".to_string()
            + &izq("ST1", 4)
            + &izq("11", 4)
            + &der("100.000", 10)
            + &der("90.0000", 10)
            + &der("45.0000", 10),
        "13NMUna nota del trabajo".to_string(),
        "99XXlo que no se conoce".to_string(),
    ]
    .join("\r\n")
}

#[test]
fn sdr33_con_identificadores_de_4() {
    let t = sdr4();
    assert_eq!(detectar(&t), Formato::Sdr33);
    let l = leer(&t);
    assert_eq!(nombres(&l), ["1", "2", "ST1", "10", "11"]);
    let p = &l.puntos[0];
    assert_eq!(ne(p), ("2000.000", "1000.000"));
    assert_eq!(p.descripcion, "TN");
    assert_eq!(l.puntos[1].cota, None);
    // Sin punto atras: el horizontal es el azimut (45°).
    assert_eq!(ne(&l.puntos[3]), ("1070.711", "1070.711"));
    assert_eq!(l.puntos[3].texto_cota.as_deref(), Some("100.000"));
    assert_eq!(l.puntos[3].descripcion, "BC");
    // Con el punto atras a azimut 90 leido a 45: el 45 es el azimut 90.
    assert_eq!(ne(&l.puntos[4]), ("1100.000", "1000.000"));
    assert_eq!(l.reducidos, 2);
    assert_eq!(l.omitidas, [10]);
}

#[test]
fn sdr33_con_identificadores_de_16_y_en_gon() {
    let t = [
        "00NMSDR33 V04-04.02    25-Nov-26 10:00 211111".to_string(),
        "08KI".to_string()
            + &izq("PUNTO-LARGO-01", 16)
            + &der("5000.1234", 16)
            + &der("300.5", 16)
            + &der("12.75", 16)
            + &izq("MU", 16),
        "02TP".to_string()
            + &izq("E1", 16)
            + &der("0.000", 16)
            + &der("0.000", 16)
            + &der("10.000", 16)
            + &der("1.400", 16),
        "03NM".to_string() + &der("1.400", 16),
        "09F1".to_string()
            + &izq("E1", 16)
            + &izq("R1", 16)
            + &der("50.000", 16)
            + &der("100.0000", 16)
            + &der("100.0000", 16),
    ]
    .join("\n");
    let l = leer(&t);
    assert_eq!(l.formato, Formato::Sdr33);
    assert_eq!(l.puntos[0].nombre, "PUNTO-LARGO-01");
    assert_eq!(ne(&l.puntos[0]), ("300.5000", "5000.1234"));
    assert_eq!(l.puntos[0].descripcion, "MU");
    let r = l.puntos.last().unwrap();
    assert_eq!(r.nombre, "R1");
    // 100 gon de horizontal = 90°: al este; 100 de cenital, horizontal.
    assert_eq!(ne(r), ("50.000", "0.000"));
    assert_eq!(r.texto_cota.as_deref(), Some("10.000"));
}

#[test]
fn nikon_raw_coordenadas_y_radiaciones() {
    let t = "CO,Trabajo de prueba\n\
             CO,Angle unit: DMS\n\
             UP,EST1,,1000.000,1000.000,100.000,EST\n\
             UP,REF,,1100.000,1000.000,100.000,REF\n\
             ST,EST1,,REF,,1.500,0.0000,0.0000\n\
             F1,REF,1.500,100.000,0.0000,90.0000,10:00:00\n\
             SS,20,1.500,100.000,45.0000,90.0000,10:01:00,TN\n\
             SS,21,1.500,10.000,90.0000,90.0000,10:02:00\n\
             XX,algo raro";
    assert_eq!(detectar(t), Formato::Nikon);
    let l = leer(t);
    assert_eq!(nombres(&l), ["EST1", "REF", "20", "21"]);
    assert_eq!(ne(&l.puntos[2]), ("1070.711", "1070.711"));
    assert_eq!(l.puntos[2].descripcion, "TN");
    assert_eq!(ne(&l.puntos[3]), ("1010.000", "1000.000"));
    assert_eq!(l.puntos[3].descripcion, "");
    assert_eq!(l.reducidos, 2);
    assert_eq!(l.no_entendidas(), 1);
}

#[test]
fn trimble_jobxml() {
    let t = r#"<?xml version="1.0" encoding="UTF-8"?>
<JOBFile jobName="Prueba" version="5.6">
  <FieldBook>
    <PointRecord ID="0001"><Name>1</Name><Code>TN</Code><Method>KeyedIn</Method>
      <Grid><North>2000.0</North><East>1000.0</East><Elevation>100.0</Elevation></Grid><Deleted>false</Deleted></PointRecord>
    <PointRecord ID="0002"><Name>2</Name><Code/><ComputedGrid><North>2010.5</North><East>1005.25</East><Elevation>101.0</Elevation></ComputedGrid></PointRecord>
    <PointRecord ID="0003"><Name>3</Name><Deleted>true</Deleted><Grid><North>1</North><East>1</East></Grid></PointRecord>
    <PointRecord ID="0004"><Name>4</Name><Grid><North>abc</North></Grid></PointRecord>
    <!-- un comentario con <PointRecord> dentro -->
  </FieldBook>
</JOBFile>"#;
    assert_eq!(detectar(t), Formato::JobXml);
    let l = leer(t);
    assert_eq!(nombres(&l), ["1", "2"]);
    assert_eq!(ne(&l.puntos[0]), ("1000.0000", "2000.0000"));
    assert_eq!(l.puntos[0].descripcion, "TN");
    assert_eq!(l.puntos[1].texto_este, "1005.2500");
    assert_eq!(l.puntos[1].descripcion, "");
    assert_eq!(l.no_entendidas(), 1);
    // Con un DOCTYPE no se lee (ni sus entidades); mal cerrado, tampoco.
    assert!(
        leer("<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY a \"b\">]><JOBFile/>")
            .puntos
            .is_empty()
    );
    let roto = leer("<JOBFile><PointRecord><Name>1</Name></JOBFile>");
    assert!(roto.puntos.is_empty());
    assert_eq!(roto.no_entendidas(), 1);
    // Reductions manda sobre los PointRecord, y un nombre repetido se
    // queda con el ultimo.
    let r = leer(
        "<JOBFile><Reductions>\
         <Point><Name>A</Name><Grid><North>1</North><East>2</East></Grid></Point>\
         <Point><Name>A</Name><Grid><North>3</North><East>4</East></Grid></Point>\
         </Reductions><FieldBook><PointRecord><Name>X</Name><Grid><North>9</North><East>9</East></Grid></PointRecord></FieldBook></JOBFile>",
    );
    assert_eq!(nombres(&r), ["A"]);
    assert_eq!(r.puntos[0].texto_norte, "3.0000");
}

#[test]
fn dxf_de_puntos_con_su_texto_y_con_atributos() {
    fn g(p: &[(i32, &str)]) -> String {
        p.iter().map(|(c, v)| format!("  {c}\r\n{v}\r\n")).collect()
    }
    let t = g(&[
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1015"),
        (0, "ENDSEC"),
    ]) + &g(&[
        (0, "SECTION"),
        (2, "BLOCKS"),
        (0, "BLOCK"),
        (2, "PT"),
        (0, "POINT"),
        (10, "0.0"),
        (20, "0.0"),
        (30, "0.0"),
        (0, "ENDBLK"),
        (0, "ENDSEC"),
    ]) + &g(&[
        (0, "SECTION"),
        (2, "ENTITIES"),
        (0, "POINT"),
        (8, "PUNTOS"),
        (10, "1000.0"),
        (20, "2000.0"),
        (30, "100.0"),
        (0, "TEXT"),
        (8, "NOMBRES"),
        (10, "1000.3"),
        (20, "2000.2"),
        (40, "0.2"),
        (1, "P7"),
        (0, "TEXT"),
        (8, "COTAS"),
        (10, "1000.3"),
        (20, "1999.8"),
        (40, "0.2"),
        (1, "100.00"),
        (0, "TEXT"),
        (8, "CODIGOS"),
        (10, "1000.3"),
        (20, "1999.6"),
        (40, "0.2"),
        (1, "BC"),
        (0, "INSERT"),
        (8, "PUNTOS"),
        (2, "PT"),
        (66, "1"),
        (10, "1500.0"),
        (20, "2500.0"),
        (30, "0.0"),
        (0, "ATTRIB"),
        (2, "PNO"),
        (1, "P8"),
        (0, "ATTRIB"),
        (2, "DESC"),
        (1, "TN"),
        (0, "ATTRIB"),
        (2, "ELEV"),
        (1, "101.25"),
        (0, "SEQEND"),
        (0, "ENDSEC"),
    ]) + &g(&[(0, "EOF")]);
    assert_eq!(detectar(&t), Formato::Dxf);
    assert!(!es_de_estacion(&t), "un DXF no se abre solo como puntos");
    let l = leer(&t);
    assert_eq!(nombres(&l), ["P7", "P8"]);
    assert_eq!(l.puntos[0].descripcion, "BC");
    assert_eq!(l.puntos[0].texto_este, "1000.000");
    assert_eq!(l.puntos[0].texto_cota.as_deref(), Some("100.000"));
    assert_eq!(l.puntos[1].descripcion, "TN");
    assert_eq!(l.puntos[1].texto_cota.as_deref(), Some("101.250"));
}

#[test]
fn csv_con_coma_punto_y_coma_tabulador_y_espacios() {
    for sep in [",", ";", "\t", "   "] {
        let t: Vec<String> = ["1", "2", "3"]
            .iter()
            .map(|n| {
                [
                    n.to_string(),
                    format!("200{n}.125"),
                    format!("100{n}.500"),
                    format!("10{n}.000"),
                    "TN".into(),
                ]
                .join(sep)
            })
            .collect();
        let l = leer(&t.join("\n"));
        assert_eq!(l.formato, Formato::Texto, "separador «{sep}»");
        assert_eq!(l.puntos.len(), 3);
        assert_eq!(l.detalle.as_deref(), Some("PNEZD"));
        assert_eq!(l.etiqueta(), "CSV/TXT PNEZD");
        assert_eq!(l.puntos[0].texto_norte, "2001.125");
        assert_eq!(l.puntos[0].texto_este, "1001.500");
        assert_eq!(l.puntos[0].descripcion, "TN");
    }
    // El de Topcon GTS (`punto,N,E,Z,codigo`) y una libreta PDENZ.
    let gts = "1,2000.000,1000.000,100.000,EST\n2,2010.000,1005.000,100.500,\n";
    assert_eq!(leer(gts).puntos[1].descripcion, "");
    let pdenz = leer("01,EST,1000.000,2000.000,100.000\n02,BC,1005.000,2010.000,100.500\n");
    assert_eq!(pdenz.detalle.as_deref(), Some("PDENZ"));
    assert_eq!(pdenz.puntos[0].texto_este, "1000.000");
    // Una linea que no se entiende se cuenta y no tira el archivo.
    let con_mala = leer(
        "1,2000.000,1000.000,100.000,TN\nesto no\n2,2010.000,1005.000,100.500,TN\n3,2020.000,1010.000,101.000,TN\n",
    );
    assert_eq!(con_mala.puntos.len(), 3);
    assert_eq!(con_mala.no_entendidas(), 1);
}

#[test]
fn la_deteccion_mira_el_contenido_y_no_la_extension() {
    assert_eq!(detectar(&gsi8()), Formato::Gsi8);
    assert_eq!(detectar(&gsi16()), Formato::Gsi16);
    assert_eq!(detectar(&sdr4()), Formato::Sdr33);
    assert_eq!(
        detectar("1,2000.000,1000.000,100.000,TN\n2,2010.000,1005.000,100.500,BC\n"),
        Formato::Texto
    );
    assert_eq!(
        detectar("Fecha,Concepto,Importe\n2026-01-02,Cemento,120\n"),
        Formato::Texto
    );
    assert_eq!(detectar("<html><body>hola</body></html>"), Formato::Texto);
    // El visor de siempre lee un GSI como sus puntos, y un .gsi se abre
    // solo en el visor.
    let l = puntos::leer(&gsi16(), None);
    assert_eq!(l.puntos.len(), 4);
    assert_eq!(l.de_estacion.as_deref(), Some("Leica GSI-16"));
    assert!(puntos::parece_de_puntos(&gsi8()));
    assert!(!puntos::parece_de_puntos(
        "Comprar cemento y arena para el lunes.\n"
    ));
    let dir = std::env::temp_dir().join(format!("pindesk-estacion-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("levantamiento.gsi");
    std::fs::write(&f, gsi16()).unwrap();
    assert!(puntos::se_abre_como_puntos(&f, Some("obra.gsi")));
    let txt = dir.join("levantamiento.txt");
    std::fs::write(&txt, sdr4()).unwrap();
    assert!(
        puntos::se_abre_como_puntos(&txt, Some("obra.txt")),
        "un SDR33 guardado como .txt"
    );
    let _ = std::fs::remove_dir_all(&dir);
    // Y los ejes se cambian igual que en un CSV.
    let al_reves = puntos::leer(&gsi16(), Some(Ejes::EN));
    assert_eq!(al_reves.puntos[3].texto_este, "7654.321");
}

#[test]
fn exportar_en_pnezd_y_pdenz() {
    let ps = leer(&gsi8()).puntos;
    assert_eq!(
        exportar(&ps, Orden::Pnezd),
        "P101,2000.000,1000.000,100.500,TN\n102,2005.000,1010.000,-1.000,\n103,2010.0000,1020.0000,,\n"
    );
    assert_eq!(
        exportar(&ps, Orden::Pdenz),
        "P101,TN,1000.000,2000.000,100.500\n102,,1010.000,2005.000,-1.000\n103,,1020.0000,2010.0000,\n"
    );
    // Lo exportado se lee otra vez igual.
    let vuelta = leer(&exportar(&ps, Orden::Pnezd));
    let a: Vec<_> = ps.iter().map(|p| (&p.texto_norte, &p.texto_este)).collect();
    let b: Vec<_> = vuelta
        .puntos
        .iter()
        .map(|p| (&p.texto_norte, &p.texto_este))
        .collect();
    assert_eq!(a, b);
}

#[test]
fn anadir_de_golpe_repetidos_renombrados_y_deshacer() {
    let (_, ahora) = reloj();
    let mut e = Estado::nuevo(crate::nuevo::texto(), Avance::default(), "yo", ahora);
    let ps = leer(&gsi8()).puntos;
    let r = e.anadir_tomados(&ps);
    assert_eq!(
        r,
        Anadidos {
            nuevos: 3,
            repetidos: 0,
            renombrados: 0
        }
    );
    let tomados =
        |e: &Estado| -> Vec<String> { e.tomados().into_iter().map(|p| p.nombre).collect() };
    assert_eq!(tomados(&e), ["P101", "102", "103"]);
    assert_eq!(e.tomados()[0].descripcion, "TN");
    assert!(e.por_guardar);
    // Otra vez el mismo archivo: ya estaban. Con una cifra cambiada: se
    // renombra.
    assert_eq!(
        e.anadir_tomados(&ps),
        Anadidos {
            nuevos: 0,
            repetidos: 3,
            renombrados: 0
        }
    );
    let mut otro = ps[0].clone();
    otro.texto_norte = "2000.100".into();
    otro.norte = 2000.1;
    assert_eq!(
        e.anadir_tomados(&[otro]),
        Anadidos {
            nuevos: 1,
            repetidos: 0,
            renombrados: 1
        }
    );
    assert_eq!(tomados(&e).last().unwrap(), "P101-2");
    // A mano, editar y borrar; y deshacerlo todo, paso a paso.
    assert!(
        e.guardar_tomado("L1", "10.000", "20.000", None, "BC", None, None)
            .is_some()
    );
    let id = e.tomado("L1").unwrap().id.clone();
    e.guardar_tomado("L1", "11.000", "20.000", None, "BC", None, Some(&id));
    assert_eq!(e.tomado("L1").unwrap().norte, "11.000");
    e.borrar_tomado("L1");
    assert!(e.tomado("L1").is_none());
    assert_eq!(e.deshacibles(), 5);
    assert!(e.deshacer());
    assert_eq!(e.tomado("L1").unwrap().norte, "11.000");
    assert!(e.deshacer());
    assert_eq!(e.tomado("L1").unwrap().norte, "10.000");
    assert!(e.deshacer());
    assert!(e.tomado("L1").is_none());
    assert!(e.deshacer());
    assert!(e.tomado("P101-2").is_none());
    assert!(e.deshacer());
    assert!(e.tomados().is_empty());
    assert!(!e.deshacer());
    // Lo guardado viaja: se escribe y se lee igual.
    e.anadir_tomados(&ps);
    let f = std::env::temp_dir().join(format!(
        "pindesk-estacion-avance-{}.json",
        std::process::id()
    ));
    crate::avance::guardar(&f, &e.avance).unwrap();
    let leido = crate::avance::leer(&f);
    let _ = std::fs::remove_file(&f);
    let vivos: Vec<&str> = leido.vivos().iter().map(|t| t.nombre.as_str()).collect();
    assert_eq!(vivos, ["P101", "102", "103"]);
    assert_eq!(leido.vivos()[0].cota.as_deref(), Some("100.500"));
}

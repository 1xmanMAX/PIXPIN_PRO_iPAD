//! **Las presentaciones** (Android 0.237, su `tests/presentaciones.rs`) con un DXF hecho aquí: una lámina A4 apaisada con su
//! cajetín (un bloque con un atributo), la ventana del espacio papel (la nº 1, que no se dibuja) y
//! dos ventanas al modelo: una girada 90° a escala 2 con una capa inutilizada en ella, y otra
//! recortada por un triángulo. Se mira dónde cae lo del modelo en el papel y qué queda dentro.

use pindesk_cad::modelo::{CORTE, Modelo};

/// Un DXF de pares (código, valor).
fn dxf(pares: &[(i32, String)]) -> Vec<u8> {
    let mut s = String::new();
    for (c, v) in pares {
        s.push_str(&format!("{c}\n{v}\n"));
    }
    s.into_bytes()
}

fn p(c: i32, v: impl ToString) -> (i32, String) {
    (c, v.to_string())
}

/// Una LINE de `a` a `b`.
fn linea(h: &str, capa: &str, color: i32, a: [f64; 2], b: [f64; 2]) -> Vec<(i32, String)> {
    vec![
        p(0, "LINE"),
        p(5, h),
        p(8, capa),
        p(62, color),
        p(10, a[0]),
        p(20, a[1]),
        p(30, 0),
        p(11, b[0]),
        p(21, b[1]),
        p(31, 0),
    ]
}

fn circulo(h: &str, color: i32, c: [f64; 2], r: f64) -> Vec<(i32, String)> {
    vec![
        p(0, "CIRCLE"),
        p(5, h),
        p(8, "MODELO"),
        p(62, color),
        p(10, c[0]),
        p(20, c[1]),
        p(30, 0),
        p(40, r),
    ]
}

/// Una ventana gráfica en el papel: centro, ancho y alto; centro de la vista (en su sistema), alto
/// de la vista, giro (grados), su número y lo demás (recorte, capas inutilizadas).
#[allow(clippy::too_many_arguments)]
fn ventana(
    h: &str,
    centro: [f64; 2],
    ancho: f64,
    alto: f64,
    vista: [f64; 2],
    alto_vista: f64,
    giro: f64,
    id: i32,
    estado: i32,
    extra: &[(i32, String)],
) -> Vec<(i32, String)> {
    let mut v = vec![
        p(0, "VIEWPORT"),
        p(5, h),
        p(67, 1),
        p(8, "0"),
        p(100, "AcDbViewport"),
        p(10, centro[0]),
        p(20, centro[1]),
        p(30, 0),
        p(40, ancho),
        p(41, alto),
        p(68, 1),
        p(69, id),
        p(12, vista[0]),
        p(22, vista[1]),
        p(16, 0),
        p(26, 0),
        p(36, 1),
        p(17, 0),
        p(27, 0),
        p(37, 0),
        p(45, alto_vista),
        p(51, giro),
        p(90, estado),
    ];
    v.extend_from_slice(extra);
    v
}

/// El plano de prueba.
fn plano() -> Vec<u8> {
    let mut v = vec![
        p(0, "SECTION"),
        p(2, "HEADER"),
        p(9, "$ACADVER"),
        p(1, "AC1021"),
        p(9, "$INSUNITS"),
        p(70, 6),
        p(0, "ENDSEC"),
    ];
    // Las capas (OCULTA, inutilizada en la ventana girada) y los registros de bloque.
    v.extend([
        p(0, "SECTION"),
        p(2, "TABLES"),
        p(0, "TABLE"),
        p(2, "LAYER"),
    ]);
    for (h, n) in [("10", "0"), ("11", "MODELO"), ("12", "OCULTA")] {
        v.extend([
            p(0, "LAYER"),
            p(5, h),
            p(2, n),
            p(70, 0),
            p(62, 7),
            p(6, "CONTINUOUS"),
        ]);
    }
    v.extend([p(0, "ENDTAB"), p(0, "TABLE"), p(2, "BLOCK_RECORD")]);
    for (h, n) in [
        ("1F", "*Model_Space"),
        ("1E", "*Paper_Space"),
        ("20", "CAJETIN"),
    ] {
        v.extend([p(0, "BLOCK_RECORD"), p(5, h), p(2, n)]);
    }
    v.extend([p(0, "ENDTAB"), p(0, "ENDSEC")]);
    // El cajetín: un recuadro y el atributo OBRA.
    v.extend([
        p(0, "SECTION"),
        p(2, "BLOCKS"),
        p(0, "BLOCK"),
        p(5, "21"),
        p(8, "0"),
        p(2, "CAJETIN"),
        p(70, 2),
        p(10, 0),
        p(20, 0),
        p(30, 0),
        p(3, "CAJETIN"),
    ]);
    v.extend(linea("22", "0", 1, [0.0, 0.0], [80.0, 0.0]));
    v.extend(linea("23", "0", 1, [80.0, 0.0], [80.0, 20.0]));
    v.extend([
        p(0, "ATTDEF"),
        p(5, "24"),
        p(8, "0"),
        p(10, 5),
        p(20, 5),
        p(30, 0),
        p(40, 3),
        p(1, ""),
        p(3, "Obra"),
        p(2, "OBRA"),
        p(70, 0),
    ]);
    v.extend([p(0, "ENDBLK"), p(5, "25"), p(8, "0")]);
    v.extend([p(0, "ENDSEC")]);
    v.extend([p(0, "SECTION"), p(2, "ENTITIES")]);
    // El modelo: una raya por el eje x (roja), otra paralela en OCULTA (verde) y dos círculos (azules).
    v.extend(linea("30", "MODELO", 1, [0.0, 0.0], [100.0, 0.0]));
    v.extend(linea("31", "OCULTA", 3, [0.0, 5.0], [100.0, 5.0]));
    v.extend(circulo("32", 5, [50.0, -20.0], 10.0));
    v.extend(circulo("33", 5, [60.0, 0.0], 5.0));
    // El papel: la ventana del espacio papel (nº 1, la hoja entera)...
    v.extend(ventana(
        "40",
        [148.5, 105.0],
        297.0,
        210.0,
        [148.5, 105.0],
        210.0,
        0.0,
        1,
        0,
        &[],
    ));
    // ...la girada: 40 x 40 en (100, 100), escala 2 (20 de vista), 90°, sin la capa OCULTA...
    v.extend(ventana(
        "41",
        [100.0, 100.0],
        40.0,
        40.0,
        [0.0, 50.0],
        20.0,
        90.0,
        2,
        0,
        &[p(341, "12")],
    ));
    // ...la recortada por el triángulo (que también se dibuja, amarillo): escala 1.
    v.extend(ventana(
        "42",
        [250.0, 100.0],
        100.0,
        100.0,
        [50.0, 0.0],
        100.0,
        0.0,
        3,
        0x10000,
        &[p(340, "50")],
    ));
    v.extend([
        p(0, "LWPOLYLINE"),
        p(5, "50"),
        p(67, 1),
        p(8, "0"),
        p(62, 2),
        p(100, "AcDbPolyline"),
        p(90, 3),
        p(70, 1),
        p(10, 200),
        p(20, 50),
        p(10, 300),
        p(20, 50),
        p(10, 250),
        p(20, 150),
    ]);
    // El cajetín puesto, con su atributo.
    v.extend([
        p(0, "INSERT"),
        p(5, "60"),
        p(67, 1),
        p(8, "0"),
        p(66, 1),
        p(2, "CAJETIN"),
        p(10, 200),
        p(20, 10),
        p(30, 0),
    ]);
    v.extend([
        p(0, "ATTRIB"),
        p(5, "61"),
        p(67, 1),
        p(8, "0"),
        p(10, 205),
        p(20, 15),
        p(30, 0),
        p(40, 3),
        p(1, "PRUEBA"),
        p(2, "OBRA"),
        p(70, 0),
    ]);
    v.extend([p(0, "SEQEND"), p(5, "62"), p(67, 1), p(8, "0")]);
    v.extend([p(0, "ENDSEC")]);
    // La presentación, en un A4 apaisado en mm.
    v.extend([
        p(0, "SECTION"),
        p(2, "OBJECTS"),
        p(0, "LAYOUT"),
        p(5, "70"),
        p(100, "AcDbPlotSettings"),
        p(1, ""),
        p(40, 0),
        p(41, 0),
        p(42, 0),
        p(43, 0),
        p(44, 297),
        p(45, 210),
        p(46, 0),
        p(47, 0),
        p(72, 1),
        p(73, 0),
        p(100, "AcDbLayout"),
        p(1, "Lámina 1"),
        p(70, 1),
        p(71, 1),
        p(10, 0),
        p(20, 0),
        p(11, 297),
        p(21, 210),
        p(330, "1E"),
        p(0, "ENDSEC"),
        p(0, "EOF"),
    ]);
    dxf(&v)
}

/// Las rayas del modelo, en coordenadas del papel, con su color.
fn rayas(m: &Modelo) -> Vec<(u32, Vec<[f64; 2]>)> {
    let mut out = Vec::new();
    let mut actual: Vec<[f64; 2]> = Vec::new();
    let mut color = 0;
    for &i in &m.lineas {
        if i == CORTE {
            out.push((color, std::mem::take(&mut actual)));
            continue;
        }
        let v = m.vertices[i as usize];
        color = v.color;
        actual.push([m.origen[0] + v.x as f64, m.origen[1] + v.y as f64]);
    }
    out
}

fn rgba(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16 | 0xff00_0000
}

fn cerca(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

fn leer() -> lector_cad::Dibujo {
    pindesk_cad::leer::leer_bytes(&plano()).unwrap()
}

#[test]
fn la_presentacion_con_cajetin_y_ventanas_sale_en_la_lista() {
    let doc = leer();
    let l = pindesk_cad::presentaciones::con_contenido(&doc);
    assert_eq!(
        l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        vec!["Lámina 1"]
    );
    assert_eq!(
        pindesk_cad::presentaciones::nombres(&doc),
        vec!["Lámina 1".to_string()]
    );
    // Lo leído de la ventana recortada y de la girada.
    let ventanas: Vec<_> = doc
        .bloque("*Paper_Space")
        .unwrap()
        .entidades
        .iter()
        .filter_map(|e| {
            if let lector_cad::Forma::Ventana(v) = &e.forma {
                Some(v.clone())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(ventanas.len(), 3);
    assert_eq!(ventanas[1].capas_congeladas, vec![0x12]);
    assert_eq!(ventanas[2].recorte, 0x50);
    let papel = doc
        .presentaciones
        .iter()
        .find(|p| p.nombre == "Lámina 1")
        .unwrap()
        .papel
        .unwrap();
    assert_eq!((papel.ancho, papel.alto, papel.unidades), (297.0, 210.0, 1));
}

#[test]
fn cada_ventana_lleva_el_modelo_a_su_sitio_girado_y_recortado() {
    let mut doc = leer();
    let (m, cuentas) = pindesk_cad::presentaciones::convertir(&mut doc, 0).unwrap();
    // En milímetros, que es lo del papel.
    assert_eq!(m.unidades, 4);
    let r = rayas(&m);
    let rojas: Vec<_> = r
        .iter()
        .filter(|x| x.0 == rgba(255, 0, 0))
        .map(|x| &x.1)
        .collect();
    let verdes: Vec<_> = r
        .iter()
        .filter(|x| x.0 == rgba(0, 255, 0))
        .map(|x| &x.1)
        .collect();
    // La raya del eje x: en la girada, vertical en x = 100 y cortada por su marco (de 80 a 120)...
    assert!(
        rojas
            .iter()
            .any(|t| t.len() == 2 && cerca(t[0], [100.0, 80.0]) && cerca(t[1], [100.0, 120.0])),
        "{rojas:?}"
    );
    // ...y en la recortada, horizontal en y = 100, solo lo que cae en el triángulo (de 225 a 275).
    assert!(
        rojas
            .iter()
            .any(|t| t.len() == 2 && cerca(t[0], [225.0, 100.0]) && cerca(t[1], [275.0, 100.0])),
        "{rojas:?}"
    );
    // El cajetín (sus rayas rojas, en su sitio) y nada más rojo.
    assert!(
        rojas
            .iter()
            .any(|t| cerca(t[0], [200.0, 10.0]) && cerca(t[1], [280.0, 10.0])),
        "{rojas:?}"
    );
    assert_eq!(rojas.len(), 3, "{rojas:?}");
    // La capa inutilizada en la girada: solo sale en la recortada (y = 105, de 227,5 a 272,5).
    assert_eq!(verdes.len(), 1, "{verdes:?}");
    assert!(
        cerca(verdes[0][0], [227.5, 105.0]) && cerca(verdes[0][1], [272.5, 105.0]),
        "{verdes:?}"
    );
    // Los círculos siguen siendo arcos exactos: en la girada, el de (60, 0) cae en (100, 120) con
    // radio 10 y queda la mitad de abajo; en la recortada, los dos enteros.
    let arcos: Vec<_> = m
        .arcos
        .iter()
        .map(|a| {
            (
                [
                    m.origen[0] + a.centro[0] as f64,
                    m.origen[1] + a.centro[1] as f64,
                ],
                a.radio as f64,
                a.barrido as f64,
            )
        })
        .collect();
    assert_eq!(arcos.len(), 3, "{arcos:?}");
    assert!(
        arcos.iter().any(|a| cerca(a.0, [100.0, 120.0])
            && (a.1 - 10.0).abs() < 1e-3
            && (a.2 - std::f64::consts::PI).abs() < 1e-3),
        "{arcos:?}"
    );
    assert!(
        arcos.iter().any(|a| cerca(a.0, [250.0, 80.0])
            && (a.1 - 10.0).abs() < 1e-3
            && (a.2 - std::f64::consts::TAU).abs() < 1e-3),
        "{arcos:?}"
    );
    assert!(
        arcos.iter().any(|a| cerca(a.0, [260.0, 100.0])
            && (a.1 - 5.0).abs() < 1e-3
            && (a.2 - std::f64::consts::TAU).abs() < 1e-3),
        "{arcos:?}"
    );
    // El marco de la girada se dibuja (la del triángulo no: su borde es el triángulo, amarillo) y el
    // de la ventana del espacio papel, no.
    let blancas: Vec<_> = r
        .iter()
        .filter(|x| x.0 == 0x00ff_ffff)
        .map(|x| &x.1)
        .collect();
    assert_eq!(blancas.len(), 1, "{blancas:?}");
    assert!(
        blancas[0].len() == 5
            && cerca(blancas[0][0], [80.0, 80.0])
            && cerca(blancas[0][2], [120.0, 120.0]),
        "{blancas:?}"
    );
    assert!(
        r.iter().any(|x| x.0 == rgba(255, 255, 0) && x.1.len() >= 4),
        "el triángulo que recorta"
    );
    // La lámina: el A4 entero, en gris.
    let lamina: Vec<_> = r.iter().filter(|x| x.0 == 0xff8c_8c8c).collect();
    assert_eq!(lamina.len(), 1);
    assert!(
        cerca(lamina[0].1[0], [0.0, 0.0]) && cerca(lamina[0].1[2], [297.0, 210.0]),
        "{lamina:?}"
    );
    // El atributo del cajetín se escribe.
    assert!(cuentas.letras >= "PRUEBA".len(), "{cuentas:?}");
}

#[test]
fn una_presentacion_que_no_esta_no_se_inventa() {
    let mut doc = leer();
    assert!(pindesk_cad::presentaciones::convertir(&mut doc, 3).is_err());
}

#[test]
fn el_plano_leido_lleva_sus_presentaciones_y_cada_una_se_lee_aparte() {
    let f = std::env::temp_dir().join(format!("pindesk-presentacion-{}.dxf", std::process::id()));
    std::fs::write(&f, plano()).unwrap();
    let (m, _, _) = pindesk_cad::convertir::convertir_fichero_con_civil(&f).unwrap();
    assert_eq!(m.presentaciones, vec!["Lámina 1".to_string()]);
    // El modelo sigue siendo el modelo (en metros, sin la lámina).
    assert_eq!(m.unidades, 6);
    assert!(!rayas(&m).iter().any(|x| x.0 == 0xff8c_8c8c));
    // La presentación, con la lista para volver a las pestañas.
    let (p, _) = pindesk_cad::presentaciones::convertir_fichero(&f, 0).unwrap();
    assert_eq!(p.presentaciones, m.presentaciones);
    assert_eq!(p.unidades, 4);
    let _ = std::fs::remove_file(&f);
}

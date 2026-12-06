//! **Un binario de ETABS con todo lo de cada cosa** (inventado: `csi_binario::sintetico::etabs_completo`): las
//! secciones con su forma y sus medidas, el material y su tipo, el giro y el punto de inserción de cada barra, su
//! tipo y su etiqueta, el espesor de las losas, los apoyos, las cargas, los ejes y las plantas y alzados dibujados.

use lector_estructural::geometria::{De, escena};
use lector_estructural::*;

fn cerca(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * (1.0 + a.abs().max(b.abs()))
}

fn modelo() -> ModeloEstructural {
    leer_bytes(&csi_binario::sintetico::etabs_completo(3, 2), "torre.edb").unwrap()
}

fn en_piso<'a>(m: &'a ModeloEstructural, nombre: &str, piso: &str) -> &'a Barra {
    m.barras
        .iter()
        .find(|b| b.nombre == nombre && b.piso.map(|k| m.pisos[k].nombre.as_str()) == Some(piso))
        .unwrap_or_else(|| panic!("{nombre} en {piso}"))
}

#[test]
fn secciones_materiales_y_barras() {
    let m = modelo();
    assert_eq!(m.unidades.texto(), "N, mm, C");
    assert_eq!(
        m.pisos
            .iter()
            .map(|p| p.nombre.as_str())
            .collect::<Vec<_>>(),
        ["Base", "Story1", "Story2"]
    );
    // Los materiales con su tipo.
    assert_eq!(m.materiales.len(), 2);
    assert_eq!(
        m.material("A992Fy50").and_then(|x| x.tipo.as_deref()),
        Some("Steel")
    );
    assert_eq!(
        m.material("C30").map(|x| x.clase()),
        Some(ClaseDeMaterial::Hormigon)
    );
    // Las secciones con su forma, sus medidas y su material.
    let he = m.seccion("HE300B").unwrap();
    assert!(
        matches!(he.forma, Forma::I { h, b, tf, tw, .. } if h == 300.0 && b == 300.0 && tf == 19.0 && tw == 11.0)
    );
    assert_eq!(he.material.as_deref(), Some("A992Fy50"));
    assert!(!he.aproximada);
    let v = m.seccion("V30x60").unwrap();
    assert!(matches!(v.forma, Forma::Rectangular { h, b } if h == 600.0 && b == 300.0));
    assert_eq!(v.forma_texto, "Concrete Rectangular");
    assert!(
        matches!(m.seccion("CHS168x8").unwrap().forma, Forma::Tubo { d, t } if cerca(d, 168.3) && t == 8.0)
    );
    // Cada barra con su tipo, su etiqueta, su sección, su giro, su punto de inserción y su piso.
    assert_eq!(m.barras.len(), 2 * (8 + 10 + 1));
    let c = en_piso(&m, "C1", "Story1");
    assert_eq!((c.tipo, c.tipo_del_archivo), (TipoBarra::Columna, true));
    assert_eq!(c.seccion.as_deref(), Some("HE300B"));
    assert_eq!(c.angulo, 90.0);
    assert_eq!(c.punto_cardinal, 10);
    let b = en_piso(&m, "B1", "Story2");
    assert_eq!(
        (b.tipo, b.seccion.as_deref(), b.punto_cardinal),
        (TipoBarra::Viga, Some("V30x60"), 8)
    );
    assert_eq!(m.material_de_barra(b), Some("C30"));
    let d = en_piso(&m, "D1", "Story1");
    assert_eq!(
        (d.tipo, d.seccion.as_deref()),
        (TipoBarra::Arriostre, Some("CHS168x8"))
    );
    assert_eq!(m.barras.iter().filter(|b| b.seccion.is_none()).count(), 0);
    // Columnas verticales de piso a piso; vigas en el plano de su piso.
    for b in &m.barras {
        let (p, q) = (m.nudos[b.i].p, m.nudos[b.j].p);
        match b.tipo {
            TipoBarra::Columna => {
                assert!(p[0] == q[0] && p[1] == q[1] && (q[2] - p[2]).abs() == 3000.0)
            }
            TipoBarra::Viga => assert!(p[2] == q[2] && m.pisos.iter().any(|x| x.cota == p[2])),
            _ => {}
        }
    }
}

#[test]
fn losas_apoyos_cargas_y_ejes() {
    let m = modelo();
    assert_eq!(m.areas.len(), 2);
    let l = &m.areas[0];
    assert_eq!(
        (l.nombre.as_str(), l.tipo, l.seccion.as_deref(), l.espesor),
        ("F1", TipoArea::Losa, Some("Losa20"), Some(200.0))
    );
    assert_eq!(m.material_de_area(l), Some("C30"));
    assert_eq!(m.secciones_de_area[0].tipo.as_deref(), Some("Slab"));
    // Los apoyos, en los nudos de la base (cada uno en el registro de su junta).
    assert_eq!(m.apoyos.len(), 8);
    assert!(
        m.apoyos
            .iter()
            .all(|a| m.nudos[a.nudo].p[2] == 0.0 && a.clase() == ClaseDeApoyo::Articulado)
    );
    // Las cargas, con su patrón y sus unidades.
    let de_area: Vec<&Carga> = m
        .cargas
        .iter()
        .filter(|c| matches!(c.sobre, Sobre::Area(_)))
        .collect();
    assert_eq!(de_area.len(), 2);
    assert_eq!(de_area[0].patron, "Live");
    assert_eq!(de_area[0].texto, "-0.002 N/mm² (Z)");
    let de_nudo: Vec<&Carga> = m
        .cargas
        .iter()
        .filter(|c| matches!(c.sobre, Sobre::Nudo(_)))
        .collect();
    assert_eq!(de_nudo.len(), 1);
    assert_eq!(de_nudo[0].texto, "FX = 10000 N");
    if let Sobre::Nudo(n) = de_nudo[0].sobre {
        assert_eq!(m.nudos[n].p, [0.0, 0.0, 6000.0]);
    }
    // Los ejes, con su nombre y sus extremos.
    assert_eq!(
        m.ejes.iter().map(|g| g.nombre.as_str()).collect::<Vec<_>>(),
        ["A", "B", "C", "D", "1", "2"]
    );
    assert_eq!(
        (m.ejes[1].a, m.ejes[1].b),
        ([6000.0, -500.0], [6000.0, 5500.0])
    );
    // Las tablas de las definiciones salen con sus medidas.
    let t = ficha::tablas_de_definiciones(&m);
    let secciones = t.iter().find(|t| t.nombre == "FRAME SECTIONS").unwrap();
    assert!(
        secciones
            .filas
            .iter()
            .any(|f| f[0] == "V30x60" && f[1] == "Concrete Rectangular" && f[3] == "C30")
    );
    assert!(m.avisos[0].contains("con su sección"), "{:?}", m.avisos);
}

#[test]
fn en_3d_y_en_su_ficha() {
    let m = modelo();
    let e = escena(&m, &Default::default());
    // La viga de hormigón cuelga de su cota (punto de inserción 8): de 3,0 a 2,4 m.
    let k = m
        .barras
        .iter()
        .position(|b| {
            b.nombre == "B1" && b.piso.map(|p| m.pisos[p].nombre.as_str()) == Some("Story1")
        })
        .unwrap();
    let p = e.piezas.iter().find(|p| p.de == De::Barra(k)).unwrap();
    let (zmin, zmax) = p
        .puntos
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[2]), b.max(q[2])));
    assert!(cerca(zmax, 3.0) && cerca(zmin, 2.4), "{zmin} {zmax}");
    assert!(!p.sin_seccion);
    // La columna, con su sección I de 0,3 m.
    let k = m.barras.iter().position(|b| b.nombre == "C1").unwrap();
    let p = e.piezas.iter().find(|p| p.de == De::Barra(k)).unwrap();
    let (xmin, xmax) = p
        .puntos
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
    assert!(cerca(xmax - xmin, 0.3), "{}", xmax - xmin);
    let f = ficha::de_pieza(&m, p);
    let dato = |k: &str| f.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
    assert_eq!(dato("Sección"), Some("HE300B"));
    assert_eq!(dato("Forma"), Some("I/Wide Flange"));
    assert_eq!(dato("Material"), Some("A992Fy50 (Steel)"));
    assert_eq!(dato("Ángulo"), Some("90°"));
    assert_eq!(dato("Longitud"), Some("3000 mm"));
    // Los apoyos se dibujan.
    assert_eq!(
        e.piezas
            .iter()
            .filter(|p| matches!(p.de, De::Apoyo(_)))
            .count(),
        8
    );
}

#[test]
fn plantas_y_alzados_dibujados() {
    let m = modelo();
    let v = planos::vistas(&m);
    let plantas: Vec<&planos::Vista2d> = v.iter().filter(|x| x.clase == "planta").collect();
    let alzados: Vec<&planos::Vista2d> = v.iter().filter(|x| x.clase == "alzado").collect();
    assert_eq!(
        plantas
            .iter()
            .map(|x| x.nombre.as_str())
            .collect::<Vec<_>>(),
        ["Base", "Story1", "Story2"]
    );
    assert_eq!(alzados.len(), 6);
    let p = plantas[1];
    assert_eq!(p.nivel.as_deref(), Some("Story1"));
    assert!(cerca(p.cota.unwrap(), 3.0));
    let capa = |n: &str| planos::CAPAS.iter().position(|c| c.nombre == n).unwrap();
    let d = &p.dibujo;
    // Las columnas rellenas (de acero), las vigas (de hormigón) con su ancho, la losa sombreada.
    assert!(
        d.rellenos
            .iter()
            .filter(|(c, _)| *c == capa("Estructura - Columnas de acero"))
            .count()
            >= 8 * 10
    );
    let vigas: Vec<&[f64; 4]> = d
        .rayas
        .iter()
        .filter(|(c, _)| *c == capa("Estructura - Vigas de hormigon"))
        .map(|(_, r)| r)
        .collect();
    assert_eq!(vigas.len(), 10 * 4);
    // Una viga en X de 0,30 m de ancho: dos rayas a ±0,15 m de su eje.
    assert!(
        vigas
            .iter()
            .any(|r| cerca(r[1], -0.15) && cerca(r[3], -0.15))
    );
    assert!(vigas.iter().any(|r| cerca(r[1], 0.15) && cerca(r[3], 0.15)));
    assert!(
        d.rellenos
            .iter()
            .any(|(c, _)| *c == capa("Estructura - Losas"))
    );
    // Los ejes con su nombre en un círculo, las cotas entre ellos y el nombre del piso.
    assert_eq!(d.arcos.len(), 12);
    let textos: Vec<&str> = d.letreros.iter().map(|l| l.texto.as_str()).collect();
    for t in ["A", "D", "1", "2", "6000", "5000", "18000", "V30x60", "C1"] {
        assert!(textos.contains(&t), "{t}: {textos:?}");
    }
    assert!(
        textos
            .iter()
            .any(|t| t.starts_with("Story1") && t.contains("+3000 mm"))
    );
    // La base: los apoyos.
    assert!(
        plantas[0]
            .dibujo
            .rayas
            .iter()
            .any(|(c, _)| *c == capa("Estructura - Apoyos"))
    );
    // El alzado del eje 1: sus columnas, sus vigas, el arriostre relleno y los niveles con su nombre y su cota.
    let a = alzados.iter().find(|x| x.nombre == "1").unwrap();
    assert!(
        a.dibujo
            .rellenos
            .iter()
            .any(|(c, _)| *c == capa("Estructura - Arriostres"))
    );
    let textos: Vec<&str> = a.dibujo.letreros.iter().map(|l| l.texto.as_str()).collect();
    for t in ["Story2", "+6000 mm", "A", "D", "3000"] {
        assert!(textos.contains(&t), "{t}: {textos:?}");
    }
    // El de la A corta las vigas que la cruzan (en X): sus secciones de 0,6 × 0,3 m.
    let a = alzados.iter().find(|x| x.nombre == "A").unwrap();
    let cortes = a
        .dibujo
        .rellenos
        .iter()
        .filter(|(c, _)| *c == capa("Estructura - Vigas de hormigon"))
        .count();
    assert_eq!(cortes, 2 * 2 * 2);
    // Y en SVG, para mirarlo.
    let s = planos::a_svg(p, 800.0);
    assert!(s.starts_with("<svg") && s.contains("Story1"));
}

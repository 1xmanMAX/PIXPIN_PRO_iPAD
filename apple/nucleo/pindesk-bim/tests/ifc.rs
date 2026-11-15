//! Un IFC al modelo 3D con lector-ifc: lo que se dibuja, con que tipo, en
//! que planta, con que clave y en que unidades. Con muestras hechas a mano
//! (`muestras`), ninguna de terceros.

mod muestras;

use pindesk_bim::de_ifc;
use pindesk_cad::modelo3d::{Modelo3d, V3};

fn elemento<'m>(m: &'m Modelo3d, nombre: &str) -> (u32, &'m pindesk_cad::modelo3d::Elemento) {
    let k = m
        .elementos
        .iter()
        .position(|e| e.nombre == nombre)
        .unwrap_or_else(|| panic!("falta {nombre}"));
    (k as u32, &m.elementos[k])
}

/// La caja de un elemento en el mundo (con el origen sumado).
fn caja(m: &Modelo3d, el: u32) -> [f64; 6] {
    let mut c = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    for v in m.vertices.iter().filter(|v| v.elemento == el) {
        for k in 0..3 {
            let x = f64::from(v.pos[k]) + m.origen[k];
            c[k] = c[k].min(x);
            c[k + 3] = c[k + 3].max(x);
        }
    }
    c
}

fn cerca(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// La normal guardada en un vertice (3 bytes con signo).
fn normal(v: &V3) -> [f32; 3] {
    let b = |k: u32| ((v.normal >> (8 * k)) & 0xff) as u8 as i8 as f32 / 127.0;
    [b(0), b(1), b(2)]
}

#[test]
fn la_casa_sale_entera_con_sus_tipos_sus_claves_y_sus_plantas() {
    let m = de_ifc(muestras::casa().as_bytes()).expect("la casa se lee");
    assert_eq!(m.metros, 1.0);
    let nombres: Vec<&str> = m.elementos.iter().map(|e| e.nombre.as_str()).collect();
    // 4 muros, la losa, 3 ventanas, la mesa y la cubierta; ni la sala ni el
    // hueco de la puerta.
    assert_eq!(m.elementos.len(), 10, "{nombres:?}");
    assert!(!nombres.contains(&"Sala") && !nombres.contains(&"Hueco de la puerta"));
    // Los tipos, como los escribe el esquema (lo que guardan los marcadores).
    let (_, muro) = elemento(&m, "Muro sur");
    assert_eq!(muro.tipo, "IfcWall");
    assert_eq!(elemento(&m, "Ventana 1").1.tipo, "IfcWindow");
    assert_eq!(elemento(&m, "Mesa").1.tipo, "IfcFurniture");
    assert_eq!(elemento(&m, "Cubierta").1.tipo, "IfcRoof");
    // La clave estable: el GlobalId.
    assert_eq!(muro.clave, muestras::guid("Muro0"));
    // Las plantas, en metros y de abajo arriba, con su GlobalId.
    let niveles: Vec<(&str, f64)> = m
        .niveles
        .iter()
        .map(|n| (n.nombre.as_str(), n.cota))
        .collect();
    assert_eq!(niveles, [("Planta baja", 0.0), ("Planta alta", 3.0)]);
    assert_eq!(m.niveles[1].clave, muestras::guid("PlantaAlta"));
    assert_eq!(muro.nivel, Some(0));
    assert_eq!(elemento(&m, "Cubierta").1.nivel, Some(1));
    // La mesa esta en la sala: su planta es la de la sala.
    assert_eq!(elemento(&m, "Mesa").1.nivel, Some(0));
}

#[test]
fn la_geometria_esta_en_metros_y_en_su_sitio() {
    let m = de_ifc(muestras::casa().as_bytes()).unwrap();
    let (k, _) = elemento(&m, "Muro norte");
    let c = caja(&m, k);
    assert!(cerca(c[0], 0.0) && cerca(c[3], 8.0), "{c:?}");
    assert!(cerca(c[1], 5.8) && cerca(c[4], 6.0), "{c:?}");
    assert!(cerca(c[2], 0.0) && cerca(c[5], 2.8), "{c:?}");
    // La losa, bajo el suelo.
    let (k, _) = elemento(&m, "Losa");
    let c = caja(&m, k);
    assert!(cerca(c[2], -0.2) && cerca(c[5], 0.0), "{c:?}");
    // La cubierta, colocada con su planta a 2,8 m.
    let (k, _) = elemento(&m, "Cubierta");
    let c = caja(&m, k);
    assert!(cerca(c[2], 2.8) && cerca(c[5], 3.0), "{c:?}");
    // Caso negativo: nada en milimetros tratados como metros.
    let todo = m.caja;
    assert!(todo[3] - todo[0] < 20.0, "{todo:?}");
}

/// Un modelo georreferenciado (el sitio a 1 500 km del cero) sale en el
/// marco de su sitio, como lo daba ifc-lite: igual que la casa en el cero.
#[test]
fn un_modelo_georreferenciado_sale_en_el_marco_de_su_sitio() {
    let lejos = de_ifc(muestras::casa_en([1.5e9, 5.0e9, 120_000.0]).as_bytes()).unwrap();
    let cerca_ = de_ifc(muestras::casa().as_bytes()).unwrap();
    for nombre in ["Muro norte", "Ventana 3", "Cubierta"] {
        let (a, b) = (
            caja(&lejos, elemento(&lejos, nombre).0),
            caja(&cerca_, elemento(&cerca_, nombre).0),
        );
        assert!(
            a.iter().zip(b).all(|(x, y)| cerca(*x, y)),
            "{nombre}: {a:?} {b:?}"
        );
    }
    // Las cotas de las plantas tampoco cambian.
    assert_eq!(lejos.niveles, cerca_.niveles);
}

#[test]
fn las_ventanas_mapeadas_se_colocan_cada_una_y_la_del_espejo_mira_afuera() {
    let m = de_ifc(muestras::casa().as_bytes()).unwrap();
    for (nombre, x) in [("Ventana 1", 2.0), ("Ventana 2", 4.0), ("Ventana 3", 6.0)] {
        let (k, _) = elemento(&m, nombre);
        let c = caja(&m, k);
        assert!(
            cerca(c[0], x - 0.6) && cerca(c[3], x + 0.6),
            "{nombre}: {c:?}"
        );
        assert!(cerca(c[2], 1.0) && cerca(c[5], 2.0), "{nombre}: {c:?}");
        // Cada triangulo mira hacia donde dicen sus normales (y afuera del
        // centro de la ventana): en la del espejo, dados la vuelta.
        let centro = [
            (c[0] + c[3]) / 2.0,
            (c[1] + c[4]) / 2.0,
            (c[2] + c[5]) / 2.0,
        ];
        let mut mal = 0;
        let tris: Vec<&[u32]> = m
            .opacos
            .chunks_exact(3)
            .chain(m.transparentes.chunks_exact(3))
            .filter(|t| m.vertices[t[0] as usize].elemento == k)
            .collect();
        assert!(!tris.is_empty(), "{nombre} sin triangulos");
        for t in &tris {
            let p: Vec<[f64; 3]> = t
                .iter()
                .map(|&i| {
                    let v = m.vertices[i as usize].pos;
                    [
                        f64::from(v[0]) + m.origen[0],
                        f64::from(v[1]) + m.origen[1],
                        f64::from(v[2]) + m.origen[2],
                    ]
                })
                .collect();
            let (a, b) = (
                [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]],
                [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]],
            );
            let g = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let n = normal(&m.vertices[t[0] as usize]);
            let fuera = [
                p[0][0] - centro[0],
                p[0][1] - centro[1],
                p[0][2] - centro[2],
            ];
            let con_normal =
                g[0] * f64::from(n[0]) + g[1] * f64::from(n[1]) + g[2] * f64::from(n[2]);
            let afuera = n[0] as f64 * fuera[0] + n[1] as f64 * fuera[1] + n[2] as f64 * fuera[2];
            if con_normal <= 0.0 || afuera <= 0.0 {
                mal += 1;
            }
        }
        assert_eq!(
            mal,
            0,
            "{nombre}: {mal} de {} triangulos al reves",
            tris.len()
        );
    }
}

#[test]
fn la_puerta_se_resta_del_muro() {
    let m = de_ifc(muestras::casa().as_bytes()).unwrap();
    let (sur, _) = elemento(&m, "Muro sur");
    let (norte, _) = elemento(&m, "Muro norte");
    // Mismo prisma, pero el del sur con el hueco: menos volumen y mas
    // triangulos.
    let (vs, vn) = (
        m.elementos[sur as usize].medidas.volumen,
        m.elementos[norte as usize].medidas.volumen,
    );
    let hueco = 0.9 * 0.2 * 2.1;
    assert!(
        ((vn - vs) as f64 - hueco).abs() < 0.01,
        "norte {vn}, sur {vs}"
    );
    assert!(cerca(f64::from(vn), 8.0 * 0.2 * 2.8));
    // Y queda cerrado: sin juntas en T del corte, que el visor pintaria
    // como rayas en medio del muro.
    assert!(m.elementos[sur as usize].medidas.cerrado);
    assert!(m.elementos[norte as usize].medidas.cerrado);
}

/// El fallo de antes (plantas en pies tratadas como metros) y la geometria:
/// 10 pies son 3,048 m.
#[test]
fn un_archivo_en_pies_sale_en_metros() {
    let m = de_ifc(muestras::muro_en_pies().as_bytes()).unwrap();
    assert_eq!(m.niveles.len(), 1);
    assert!(cerca(m.niveles[0].cota, 3.048), "{}", m.niveles[0].cota);
    let (k, e) = elemento(&m, "Basic Wall");
    assert_eq!((e.tipo.as_str(), e.nivel), ("IfcWall", Some(0)));
    let c = caja(&m, k);
    assert!(cerca(c[3] - c[0], 3.048), "{c:?}");
    assert!(cerca(c[2], 3.048) && cerca(c[5], 19.0 * 0.3048), "{c:?}");
}

#[test]
fn lo_que_no_es_un_ifc_es_un_error_y_no_un_panico() {
    for malo in [
        &b""[..],
        b"hola",
        b"ISO-10303-21;\nDATA;\n#1=IFCWALL('a',$,",
        &[0xffu8; 64][..],
    ] {
        match de_ifc(malo) {
            Err(e) => assert!(!e.is_empty()),
            // Un STEP sin nada que dibujar es un modelo vacio, no un error.
            Ok(m) => assert!(m.vacio()),
        }
    }
    // Una casa cortada a la mitad: lo que quede, sin panico.
    let casa = muestras::casa();
    for corte in [casa.len() / 3, casa.len() / 2, casa.len() - 40] {
        let _ = de_ifc(&casa.as_bytes()[..corte]);
    }
}

#[test]
fn un_revit_o_un_ifc_se_abren_y_un_plano_no() {
    assert!(pindesk_bim::se_abre("ifc") && pindesk_bim::se_abre("RFA"));
    assert!(!pindesk_bim::se_abre("dwg"));
    // Desde el disco, por su extension.
    let dir = std::env::temp_dir().join(format!("pindesk-bim-ifc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("Casa.IFC");
    std::fs::write(&ruta, muestras::casa()).unwrap();
    let m = pindesk_bim::convertir_fichero(&ruta).unwrap();
    assert_eq!(m.elementos.len(), 10);
    let _ = std::fs::remove_dir_all(&dir);
}

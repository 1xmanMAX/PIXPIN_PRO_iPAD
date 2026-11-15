//! Revit con lector-rvt: la ficha (nivel 1) y el modelo 3D directo, que
//! tiene que salir igual que pasando por el IFC4 de lector-rvt y releyendolo
//! con lector-ifc (lo que haria el movil con `revitAIfc`). Con los Revit
//! sinteticos de lector-rvt (ningun archivo de terceros).

use lector_rvt::Revit;
use lector_rvt::sintetico::{modelo_sintetico, revit_sintetico};
use pindesk_bim::revit;

fn en_disco(nombre: &str, bytes: Vec<u8>) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir =
        std::env::temp_dir().join(format!("pindesk-bim-revit-{}-{nombre}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join(nombre);
    std::fs::write(&ruta, bytes).unwrap();
    (dir, ruta)
}

#[test]
fn la_ficha_de_una_familia_trae_version_categoria_y_miniatura() {
    let (dir, ruta) = en_disco("mesa.rfa", revit_sintetico());
    let f = revit::ficha(&ruta).unwrap();
    assert_eq!(f.version, 2024);
    assert_eq!(f.build.as_deref(), Some("20230308_1635(x64)"));
    assert!(f.familia && f.compartido && f.soportada());
    assert_eq!(f.categoria.as_deref(), Some("Furniture"));
    assert_eq!(f.proyecto.as_deref(), Some("mesa"));
    assert!(
        f.miniatura
            .as_ref()
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n")
    );
    assert!(revit::es_revit(&ruta));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn la_ficha_de_un_proyecto_y_lo_que_no_es_un_revit() {
    let (dir, ruta) = en_disco("obra.rvt", modelo_sintetico());
    let f = revit::ficha(&ruta).unwrap();
    assert_eq!((f.version, f.familia), (2024, false));
    assert_eq!(f.categoria, None);
    // Caso negativo: un archivo que no es un Revit no tiene ficha.
    std::fs::write(&ruta, b"no soy un revit").unwrap();
    assert!(revit::ficha(&ruta).is_err());
    assert!(revit::ficha(&dir.join("no-existe.rvt")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn las_versiones_que_se_leen() {
    let f = |version| revit::Ficha {
        version,
        ..Default::default()
    };
    assert!(f(2016).soportada() && f(2024).soportada() && f(2027).soportada());
    // Caso negativo: anteriores a 2016, posteriores a 2027 o desconocidas.
    assert!(!f(2015).soportada() && !f(2013).soportada() && !f(0).soportada());
    assert!(!f(2028).soportada());
    assert_eq!(revit::versiones_soportadas(), (2016, 2027));
}

#[test]
fn un_proyecto_sale_con_su_muro_su_nivel_y_su_clave() {
    let (dir, ruta) = en_disco("obra.rvt", modelo_sintetico());
    let m = pindesk_bim::convertir_fichero(&ruta).unwrap();
    assert_eq!(m.elementos.len(), 1);
    let e = &m.elementos[0];
    assert_eq!(e.tipo, "IfcWall");
    assert!(e.nombre.ends_with(":200"), "{}", e.nombre);
    assert_eq!(e.nivel, Some(0));
    assert_eq!(e.clave.len(), 22);
    // El nivel: «Nivel 1» a 10 pies, en metros.
    assert_eq!(m.niveles.len(), 1);
    assert_eq!(m.niveles[0].nombre, "Nivel 1");
    assert!((m.niveles[0].cota - 3.048).abs() < 1e-9);
    // La cara de 4 × 4 pies, en metros.
    let ancho = m.caja[3] - m.caja[0];
    assert!(
        (f64::from(ancho) - 4.0 * 0.3048).abs() < 1e-5,
        "{:?}",
        m.caja
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// El camino directo (modelo + geometria) y el del IFC (`a_ifc` y lector-ifc)
/// dan lo mismo: tipos, nombres, claves, niveles, cajas y triangulos.
#[test]
fn directo_y_por_ifc_dan_el_mismo_modelo() {
    let r = Revit::abrir_bytes(modelo_sintetico()).unwrap();
    let directo = revit::a_modelo3d(&r).unwrap();
    let (ifc, _) = r.a_ifc(lector_rvt::geometria::Detalle::Medio).unwrap();
    let por_ifc = pindesk_bim::de_ifc(ifc.as_bytes()).unwrap();
    assert_eq!(directo.elementos.len(), por_ifc.elementos.len());
    for (a, b) in directo.elementos.iter().zip(&por_ifc.elementos) {
        assert_eq!(
            (&a.tipo, &a.nombre, &a.clave, a.nivel),
            (&b.tipo, &b.nombre, &b.clave, b.nivel)
        );
    }
    assert_eq!(directo.niveles, por_ifc.niveles);
    let caja = |m: &pindesk_cad::modelo3d::Modelo3d| -> Vec<f64> {
        (0..6)
            .map(|k| f64::from(m.caja[k]) + m.origen[k % 3])
            .collect()
    };
    for (a, b) in caja(&directo).iter().zip(caja(&por_ifc)) {
        assert!(
            (a - b).abs() < 1e-4,
            "{:?} {:?}",
            caja(&directo),
            caja(&por_ifc)
        );
    }
    let tris = |m: &pindesk_cad::modelo3d::Modelo3d| (m.opacos.len() + m.transparentes.len()) / 3;
    assert_eq!(tris(&directo), tris(&por_ifc));
}

#[test]
fn una_familia_sin_geometria_o_un_revit_roto_dan_un_error_y_no_un_panico() {
    // La familia sintetica no tiene grafo de objetos: un error que lo dice.
    let (dir, ruta) = en_disco("mesa.rfa", revit_sintetico());
    match pindesk_bim::convertir_fichero(&ruta) {
        Ok(m) => assert!(m.vacio()),
        Err(e) => assert!(!e.is_empty()),
    }
    // Cortado y con bytes al azar: sin panico.
    let b = modelo_sintetico();
    for corte in [0, 16, 512, b.len() / 2, b.len() - 1] {
        std::fs::write(&ruta, &b[..corte]).unwrap();
        let _ = pindesk_bim::convertir_fichero(&ruta);
    }
    let mut x = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..40 {
        let mut c = b.clone();
        for _ in 0..8 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let k = (x as usize) % c.len();
            c[k] = (x >> 32) as u8;
        }
        std::fs::write(&ruta, &c).unwrap();
        let _ = pindesk_bim::convertir_fichero(&ruta);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

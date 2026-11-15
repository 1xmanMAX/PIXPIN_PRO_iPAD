//! El modelo de `muestra/mod.rs` de punta a punta: estructura, propiedades,
//! materiales, colores y geometria, con valores calculados a mano.

mod muestra;

use lector_ifc::{ClaseConjunto, GeometriaElemento, Modelo, Opciones, ValorPropiedad};

fn abrir() -> Modelo<'static> {
    Modelo::abrir(muestra::IFC.as_bytes()).expect("se abre")
}

/// Volumen con signo de las mallas de un elemento, en el mundo (m³).
fn volumen(g: &GeometriaElemento) -> f64 {
    let mut v = 0.0;
    for i in &g.instancias {
        let m = &i.matriz;
        let p = |k: u32| -> [f64; 3] {
            let k = k as usize * 3;
            let (x, y, z) = (
                f64::from(i.malla.posiciones[k]),
                f64::from(i.malla.posiciones[k + 1]),
                f64::from(i.malla.posiciones[k + 2]),
            );
            [
                m[0] * x + m[4] * y + m[8] * z + m[12],
                m[1] * x + m[5] * y + m[9] * z + m[13],
                m[2] * x + m[6] * y + m[10] * z + m[14],
            ]
        };
        for t in i.malla.indices.chunks_exact(3) {
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
    }
    v
}

#[test]
fn cabecera_unidades_y_conteos() {
    let m = abrir();
    assert_eq!(m.esquema(), lector_ifc::Esquema::Ifc4);
    assert_eq!(m.cabecera().autores, vec!["Max"]);
    let u = m.unidades();
    assert!((u.longitud - 0.001).abs() < 1e-15);
    assert!((u.angulo - std::f64::consts::PI / 180.0).abs() < 1e-12);
    assert_eq!(m.entidades_rotas().0, 0);
    let n = m.conteo_por_tipo();
    assert!(n.iter().any(|(t, k)| *t == "IFCWINDOW" && *k == 2));
    assert_eq!(m.ids_de_tipo("IFCWALL").collect::<Vec<_>>(), vec![40]);
    assert!(m.entidad(99_999).is_none());
}

#[test]
fn estructura_espacial_y_plantas() {
    let m = abrir();
    let e = m.estructura();
    assert_eq!(e.raices.len(), 1);
    let p = &e.raices[0];
    assert_eq!(
        (p.tipo.as_str(), p.nombre.as_str()),
        ("IFCPROJECT", "Obra de prueba")
    );
    assert_eq!(p.nombre_largo.as_deref(), Some("Proyecto largo"));
    let edificio = &p.hijos[0].hijos[0];
    assert_eq!(edificio.tipo, "IFCBUILDING");
    assert_eq!(edificio.hijos.len(), 2);
    let baja = &edificio.hijos[0];
    assert_eq!(baja.elementos, vec![40, 80, 110, 220]);
    assert_eq!(baja.hijos[0].tipo, "IFCSPACE");
    assert_eq!(e.plantas.len(), 2);
    assert_eq!(e.plantas[1].nombre, "Planta ñ");
    assert!((e.plantas[1].cota - 3.0).abs() < 1e-12);
    assert_eq!(e.planta_de.get(&40), Some(&24));
    assert_eq!(e.planta_de.get(&95), Some(&26));
    assert_eq!(
        e.planta_de.get(&33),
        Some(&24),
        "el espacio, por su agregado"
    );
    assert_eq!(m.planta_de(210), Some(26));
    assert_eq!(e.planta_de.get(&1), None);
}

#[test]
fn propiedades_cantidades_y_tipo() {
    let m = abrir();
    let c = m.propiedades(40);
    assert_eq!(c.len(), 3);
    let pset = c.iter().find(|c| c.nombre == "Pset_WallCommon").unwrap();
    assert_eq!(pset.clase, ClaseConjunto::Propiedades);
    let v = |n: &str| pset.propiedades.iter().find(|p| p.nombre == n).unwrap();
    assert_eq!(v("IsExternal").valor, ValorPropiedad::Logico(true));
    assert_eq!(v("FireRating").valor, ValorPropiedad::Texto("EI 60".into()));
    assert_eq!(v("ThermalTransmittance").valor, ValorPropiedad::Real(0.35));
    assert_eq!(
        v("ThermalTransmittance").tipo_valor.as_deref(),
        Some("IFCTHERMALTRANSMITTANCEMEASURE")
    );
    assert_eq!(v("Estado").valor, ValorPropiedad::Texto("Nuevo".into()));
    let qto = c
        .iter()
        .find(|c| c.clase == ClaseConjunto::Cantidades)
        .unwrap();
    assert_eq!(qto.propiedades[1].valor, ValorPropiedad::Real(2.6));
    assert_eq!(qto.propiedades[1].tipo_valor.as_deref(), Some("VOLUME"));
    let del_tipo = c.iter().find(|c| c.del_tipo).unwrap();
    assert_eq!(del_tipo.nombre, "Pset_TipoMuro");
    assert_eq!(m.tipo_del_objeto(40), Some(320));
    // Caso negativo: lo que no tiene psets.
    assert!(m.propiedades(110).is_empty());
}

#[test]
fn materiales_y_colores() {
    let m = abrir();
    let mat = m.material(40).unwrap();
    assert_eq!(mat.tipo, "IFCMATERIALLAYERSETUSAGE");
    assert_eq!(mat.partes.len(), 2);
    assert_eq!(mat.partes[0].material, "Hormigon");
    assert_eq!(mat.partes[0].categoria.as_deref(), Some("Concreto"));
    assert!((mat.partes[0].espesor.unwrap() - 0.18).abs() < 1e-12);
    assert_eq!(mat.partes[1].color, Some([0.9, 0.9, 0.85, 1.0]));
    assert_eq!(m.color_de_material(220), Some([0.9, 0.9, 0.85, 1.0]));
    assert!(m.material(150).is_none());
}

#[test]
fn geometria_de_cada_elemento() {
    let m = abrir();
    for hilos in [1, 4] {
        let op = Opciones {
            hilos,
            ..Opciones::default()
        };
        let (g, r) = m.geometria_completa(&op);
        assert!(r.sin_soporte.is_empty(), "{:?}", r.sin_soporte);
        let el = |id: u32| {
            g.iter()
                .find(|e| e.id == id)
                .unwrap_or_else(|| panic!("falta #{id}"))
        };
        // El orden: la planta baja primero.
        let ids: Vec<u32> = g.iter().map(|e| e.id).collect();
        assert_eq!(
            ids,
            vec![33, 40, 80, 110, 220, 95, 150, 210],
            "hilos {hilos}"
        );
        // El muro con su hueco restado, del color de su estilo.
        let muro = el(40);
        assert!((volumen(muro) - 2.6).abs() < 1e-6, "{}", volumen(muro));
        assert_eq!(muro.instancias[0].color, [0.5, 0.25, 1.0, 0.75]);
        assert_eq!(r.huecos_restados, 1);
        // Las dos ventanas comparten la malla; la segunda, el doble de ancha en y.
        let (v1, v2) = (el(80), el(95));
        assert!(v1.instancias[0].compartida && v2.instancias[0].compartida);
        assert_eq!(v1.instancias[0].malla_id, v2.instancias[0].malla_id);
        assert!((volumen(v1) - 0.06).abs() < 1e-9);
        assert!((volumen(v2) - 0.12).abs() < 1e-9);
        let c2 = v2.caja.unwrap();
        assert!(
            (c2[0] - 7.0).abs() < 1e-9 && (c2[2] - 4.0).abs() < 1e-9 && (c2[4] - 0.06).abs() < 1e-9
        );
        // La losa recortada en x = 5 m, con su agujero de 24 lados.
        let losa = el(110);
        let poligono = 0.5 * 24.0 * 0.09 * (std::f64::consts::TAU / 24.0).sin();
        assert!(
            (volumen(losa) - (5.0 * 4.0 - poligono) * 0.3).abs() < 1e-6,
            "{}",
            volumen(losa)
        );
        assert!((losa.caja.unwrap()[3] - 5.0).abs() < 1e-9);
        // El b-rep con una cara al reves: se orienta y da 1 m³.
        assert!((volumen(el(150)) - 1.0).abs() < 1e-9);
        // El espacio: dos colores del mapa de colores, con su opacidad.
        let sala = el(33);
        assert_eq!(sala.instancias.len(), 2);
        assert!(sala.instancias.iter().all(|i| i.color[3] == 0.5));
        // La baranda: un tubo de 25 mm sobre la planta de arriba.
        let b = el(210).caja.unwrap();
        assert!(
            (b[2] - 3.875).abs() < 1e-3
                && (b[5] - 3.925).abs() < 1e-3
                && (b[4] - 3.025).abs() < 1e-3
        );
        // El nombre del tipo, como lo escribe el esquema.
        assert!(muro.tipo.starts_with("IFCWALL"));
        assert!(
            muro.tipo_ifc().starts_with("IfcWall"),
            "{}",
            muro.tipo_ifc()
        );
        assert_eq!(v1.tipo_ifc(), "IfcWindow");
        // La malla en el mundo: el mismo volumen que con la matriz a mano,
        // normales unitarias y una por punto.
        let w = v2.instancias[0].en_el_mundo();
        assert_eq!(w.puntos.len(), w.normales.len());
        let vol: f64 = w
            .indices
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (
                    w.puntos[t[0] as usize],
                    w.puntos[t[1] as usize],
                    w.puntos[t[2] as usize],
                );
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum();
        assert!((vol - 0.12).abs() < 1e-9, "{vol}");
        assert!(
            w.normales
                .iter()
                .all(|n| { ((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() - 1.0).abs() < 1e-5 })
        );
        // Las aristas de la ventana (una caja): las doce, sin diagonales.
        assert_eq!(v2.aristas(30.0).len(), 12);
        // Las del b-rep de 1 m³ (un cubo): doce tambien, de 1 m cada una.
        let ar = el(150).aristas(30.0);
        assert_eq!(ar.len(), 12);
        for s in &ar {
            let d: f64 = (0..3).map(|k| (s[0][k] - s[1][k]).powi(2)).sum();
            assert!((d.sqrt() - 1.0).abs() < 1e-6);
        }
        // La columna HEB200.
        let col = el(220).caja.unwrap();
        assert!((col[0] - 5.4).abs() < 1e-9 && (col[5] - 3.0).abs() < 1e-9);
        assert!(volumen(el(220)) > 0.0);
    }
}

#[test]
fn opciones_sin_huecos_y_relativo_al_sitio() {
    let m = abrir();
    let op = Opciones {
        restar_huecos: false,
        incluir_huecos: true,
        incluir_espacios: false,
        relativo_al_sitio: true,
        hilos: 1,
        ..Opciones::default()
    };
    let (g, r) = m.geometria_completa(&op);
    assert!(g.iter().any(|e| e.tipo == "IFCOPENINGELEMENT"));
    assert!(!g.iter().any(|e| e.tipo == "IFCSPACE"));
    assert_eq!(r.huecos_restados, 0);
    let muro = g.iter().find(|e| e.id == 40).unwrap();
    assert!((volumen(muro) - 2.8).abs() < 1e-6);
}

#[test]
fn parar_a_mitad() {
    let m = abrir();
    let mut n = 0;
    m.geometria_hasta(&Opciones::default(), |_| {
        n += 1;
        n < 3
    });
    assert_eq!(n, 3);
}

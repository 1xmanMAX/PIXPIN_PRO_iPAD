//! `LugarDeMapaTest.kt` (Android 0.288.1): lo que se escribe o se pega, lo
//! que se guarda y lo que se abre. Sitios inventados.

use pindesk_bases::conversion::{self, ContextoDeConversion};
use pindesk_bases::fecha::Dia;
use pindesk_bases::formateador::Formateador;
use pindesk_bases::lugar::{LugarDeMapa, QueAbrir, codificado};
use pindesk_bases::modelo::*;
use pindesk_bases::validacion::{self, ContextoDeValidacion, Validacion};

fn l(nombre: &str, la: f64, lo: f64) -> LugarDeMapa {
    LugarDeMapa::nuevo(nombre, Some((la, lo)))
}

fn solo(nombre: &str) -> LugarDeMapa {
    LugarDeMapa::nuevo(nombre, None)
}

#[test]
fn el_guardado_va_y_vuelve() {
    for x in [
        solo("Nave 3"),
        l("Nave 3", 40.4168, -3.7038),
        l("", -33.5, 151.25),
        l("Sala (norte)", 0.0, 0.0),
        solo(""),
    ] {
        assert_eq!(x, LugarDeMapa::de(&x.texto()));
    }
    assert_eq!(
        "Nave 3 (40.416800, -3.703800)",
        l("Nave 3", 40.4168, -3.7038).texto()
    );
    assert_eq!(
        solo("Sala (1, 2)"),
        LugarDeMapa::de("Sala (1, 2)"),
        "un nombre con números no es un punto"
    );
    assert_eq!(None, LugarDeMapa::de("Lejos (95.000000, 10.000000)").punto);
    // Redondeo a la mitad hacia fuera, como `HALF_UP`, y sin «-0».
    assert_eq!(
        Some("0.007813, -0.007813".to_string()),
        l("", 0.0078125, -0.0078125).coordenadas()
    );
    assert_eq!(
        Some("0.000000, 0.000000".to_string()),
        l("", -0.0000001, -0.0).coordenadas()
    );
}

#[test]
fn entiende_coordenadas_escritas_de_varias_maneras() {
    for s in [
        "40.4168, -3.7038",
        "40,4168; -3,7038",
        "40,4168 -3,7038",
        "(40.4168, -3.7038)",
        "40.4168 -3.7038",
        "geo:40.4168,-3.7038",
    ] {
        assert_eq!(
            Some("40.416800, -3.703800".to_string()),
            LugarDeMapa::leer(s).coordenadas(),
            "{s}"
        );
    }
    for s in [
        "40°30'00\"N 3°45'00\"W",
        "40° 30′ N, 3° 45′ O",
        "40.5°N 3.75°W",
        "N/A",
    ] {
        let espera = (s != "N/A").then(|| "40.500000, -3.750000".to_string());
        assert_eq!(espera, LugarDeMapa::leer(s).coordenadas(), "{s}");
    }
    for s in [
        "3 5",
        "91.5, 10.0",
        "Calle 12, 4",
        "Nave 3",
        "Junto a 40°30'N 3°45'W",
        "ñandú 🦤",
    ] {
        assert_eq!(solo(s), LugarDeMapa::leer(s), "{s}");
    }
}

#[test]
fn entiende_enlaces_de_mapa_que_llevan_el_punto_sin_preguntar_a_nadie() {
    for (enlace, espera) in [
        (
            "https://www.google.com/maps/place/Nave+Azul/@40.0,-3.0,17z/data=!3d40.1!4d-3.2",
            l("Nave Azul", 40.1, -3.2),
        ),
        ("https://maps.google.com/?q=40.1,-3.2", l("", 40.1, -3.2)),
        ("https://maps.google.com/?q=40.1%2C-3.2", l("", 40.1, -3.2)),
        (
            "https://www.openstreetmap.org/?mlat=40.1&mlon=-3.2#map=17/40.0/-3.0",
            l("", 40.1, -3.2),
        ),
        (
            "https://www.openstreetmap.org/#map=17/40.1/-3.2",
            l("", 40.1, -3.2),
        ),
        ("https://www.bing.com/maps?cp=40.1~-3.2", l("", 40.1, -3.2)),
        (
            "Nave Azul https://maps.apple.com/?ll=40.1,-3.2",
            l("Nave Azul", 40.1, -3.2),
        ),
        ("geo:0,0?q=40.1,-3.2(Nave+Azul)", l("Nave Azul", 40.1, -3.2)),
        ("geo:0,0?q=Nave%20Azul", solo("Nave Azul")),
    ] {
        assert_eq!(espera, LugarDeMapa::leer(enlace), "{enlace}");
    }
    // Un enlace corto no dice donde esta: se guarda y se abre tal cual.
    let corto = LugarDeMapa::leer("https://ejemplo.org/abc");
    assert_eq!(None, corto.punto);
    assert_eq!(
        Some(QueAbrir::Enlace("https://ejemplo.org/abc".into())),
        corto.que_abrir()
    );
}

#[test]
fn lo_que_se_abre_y_lo_que_se_ensena() {
    assert_eq!(
        Some(QueAbrir::Punto(40.1, -3.2)),
        l("Nave Azul", 40.1, -3.2).que_abrir()
    );
    assert_eq!(
        Some(QueAbrir::Buscar("Calle Olmo 3".into())),
        solo("Calle Olmo 3").que_abrir()
    );
    assert_eq!(None, solo("").que_abrir());
    assert_eq!("Calle%20Olmo%203%26x%C3%B1", codificado("Calle Olmo 3&xñ"));
    assert_eq!("Nave Azul", l("Nave Azul", 40.1, -3.2).visible());
    assert_eq!("40.100000, -3.200000", l("", 40.1, -3.2).visible());
}

#[test]
fn se_valida_en_una_linea_y_se_convierte_sin_perder_el_punto() {
    let de_tipo =
        |tipo, config| Propiedad::nueva(IdProp::new("l"), "Lugar", tipo, config, Orden::new("V"));
    let lugar = de_tipo(TipoProp::Lugar, ConfigProp::Ninguna);
    let texto = de_tipo(TipoProp::Texto, ConfigProp::texto());
    let cv = ContextoDeValidacion::nuevo(IdBase::new("b"));
    let vale = |v: &str| match validacion::validar(&lugar, Some(&Valor::texto(v)), &cv) {
        Validacion::Ok { valor, .. } => valor,
        _ => panic!("{v} no vale"),
    };
    assert_eq!(
        Some(Valor::texto("Nave 3, Calle Olmo")),
        vale(" Nave 3 \n Calle Olmo ")
    );
    assert_eq!(None, vale("  "));
    assert!(matches!(
        validacion::validar(&lugar, Some(&Valor::Casilla(true)), &cv),
        Validacion::Rechazo(_)
    ));
    let cx =
        ContextoDeConversion::nuevo(IdBase::new("b"), Dia::nuevo(2026, 12, 22).unwrap(), "UTC");
    let guardado = Valor::texto("Nave 3 (40.416800, -3.703800)");
    let pasar = |v: &Valor, de: &Propiedad, a: &Propiedad| {
        conversion::convertir(Some(v), de, a.tipo, &a.config, &cx).valor
    };
    assert_eq!(Some(guardado.clone()), pasar(&guardado, &lugar, &texto));
    assert_eq!(Some(guardado.clone()), pasar(&guardado, &texto, &lugar));
    assert_eq!(
        Some(Valor::texto("40.416800, -3.703800")),
        pasar(&Valor::texto("40.4168, -3.7038"), &texto, &lugar)
    );
    // A una opcion, por su nombre.
    let r = conversion::columna(
        &[(IdFila::new("f"), Some(guardado.clone()))],
        &lugar,
        TipoProp::Seleccion,
        &ConfigProp::Opciones(Opciones::de(Vec::new())),
        &cx,
        &mut || "op1".into(),
    );
    assert_eq!("Nave 3", r.config.opciones().unwrap().opciones[0].nombre);
    assert_eq!(1, r.convertidos());
    // Y en la celda, el nombre.
    assert_eq!(
        "Nave 3",
        Formateador::default().valor(&lugar, Some(&guardado), &cx.hoy, &|_| None)
    );
}

/// Se busca, se ordena y se filtra por el nombre, igual en los dos motores.
#[test]
fn en_las_consultas_un_lugar_es_su_nombre() {
    use pindesk_bases::consultas::{
        Consulta, MotorDeConsultas, MotorDeConsultasColumnar, MotorDeConsultasSencillo,
    };
    use pindesk_bases::formulas::{Ahora, Contexto};
    use pindesk_bases::repositorio::{InstantaneaFilas, Muestras};
    let lug = IdProp::new("lug");
    let mut b = Muestras::registro_de_planos(None);
    b.propiedades.push(Propiedad::nueva(
        lug.clone(),
        "Dónde",
        TipoProp::Lugar,
        ConfigProp::Ninguna,
        Orden::new("zz"),
    ));
    let filas = [
        ("f1", "Nave B (10.000000, 1.000000)"),
        ("f2", "Nave A (50.000000, 2.000000)"),
        ("f3", "30.500000, 3.000000"),
        ("f4", ""),
    ]
    .iter()
    .enumerate()
    .map(|(i, (id, v))| {
        let valores = if v.is_empty() {
            Default::default()
        } else {
            [(lug.clone(), Valor::texto(v))].into()
        };
        let meta = MetaFila::simple(i as i64, 0, None, None, "c");
        Fila::nueva(IdFila::new(*id), b.id.clone(), valores, Vec::new(), meta)
    })
    .collect();
    let datos = InstantaneaFilas::de(b.id.clone(), filas, 0);
    let mut vista = b.vistas[0].clone();
    vista.agrupar = None;
    vista.filtro = None;
    vista.ordenes = vec![CriterioOrden {
        ruta: RutaProp::de(lug.clone()),
        asc: true,
    }];
    let ahora = Ahora {
        fecha: Dia::nuevo(2026, 12, 22).unwrap(),
        hora: pindesk_bases::fecha::Hora::hm(9, 0),
        zona: "UTC".into(),
    };
    let cx = Contexto::new(
        ahora,
        std::sync::Arc::new(|_| None),
        std::sync::Arc::new(|_| None),
    );
    let motores: [Box<dyn MotorDeConsultas>; 2] = [
        Box::new(MotorDeConsultasColumnar::default()),
        Box::new(MotorDeConsultasSencillo::default()),
    ];
    for m in &motores {
        let pedir = |busqueda: Option<&str>| {
            let c = Consulta {
                base: b.clone(),
                vista: vista.clone(),
                filtro_extra: None,
                busqueda: busqueda.map(Into::into),
            };
            let r = m.ejecutar(&c, &datos, &cx);
            let l: Vec<String> = r.filas().iter().map(|f| f.as_str().to_string()).collect();
            l.join(" ")
        };
        assert_eq!("f3 f2 f1 f4", pedir(None));
        assert_eq!("f2 f1", pedir(Some("nave")));
        // (El buscador perdona una errata: puede salir la que no tiene nombre.)
        assert!(
            !pedir(Some("50.000000")).contains("f2"),
            "sus coordenadas no se buscan"
        );
        assert_eq!("f3", pedir(Some("30.5")), "salvo si no tiene nombre");
    }
}

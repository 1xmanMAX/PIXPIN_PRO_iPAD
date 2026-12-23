//! `TiposNuevosEnDiscoTest.kt` (Android 0.288.1): **Boton y Lugar en el disco,
//! y con un aparato que no los conoce** (Android 0.288.0, PC 0.25.29). Los
//! textos `VIEJO_*` los escribio el codec de verdad de la 0.288.0 a partir de
//! `NUEVO` y `FILA`: leer, cambiar algo y volver a escribir. La fusion de los
//! dos esta en `pindesk-sincro/tests/tipos_nuevos.rs`.

use pindesk_bases::formato::{basedatos, fila};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Muestras;

const NUEVO: &str = r#"{"doc":"basedatos","formato":1,"icono":"table","k":"cab","nombre":"Registro de planos","propietario":"ap:PRUEBA"}
{"cfg":{"boton":{"confirmar":true,"hacer":[{"poner":"ent001","v":"hoy"},{"vaciar":"hoj001"},{"fila":{"base":"otra","valores":{"r":"estaPagina","t":{"fijo":{"texto":"Aviso"}}}}},{"fila":{}},{"abrir":"url001"}],"texto":"Cerrar plano"},"multilinea":false},"clase":"boton","id":"btn","k":"p","nombre":"Cerrar","o":"s","tipo":"texto"}
{"cfg":{"multilinea":false},"clase":"lugar","id":"lug","k":"p","nombre":"Dónde","o":"k","tipo":"texto"}
{"id":"tit001","k":"p","nombre":"Código y título","o":"T","tipo":"titulo"}"#;
const FILA: &str = r#"{"aparato":"A","base":"MuestraPl1","creado":1,"doc":"fila","formato":1,"k":"cab"}
{"id":"lug","k":"x","v":"Nave 3 (40.416800, -3.703800)"}
{"id":"tit001","k":"x","v":"Plano 1"}"#;
const VIEJO_BASE: &str = r#"{"doc":"basedatos","formato":1,"icono":"table","k":"cab","nombre":"Registro de planos","propietario":"ap:PRUEBA"}
{"cfg":{"boton":{"confirmar":true,"hacer":[{"poner":"ent001","v":"hoy"},{"vaciar":"hoj001"},{"fila":{"base":"otra","valores":{"r":"estaPagina","t":{"fijo":{"texto":"Aviso"}}}}},{"fila":{}},{"abrir":"url001"}],"texto":"Cerrar plano"},"multilinea":false},"clase":"boton","id":"btn","k":"p","nombre":"Cerrar (allí)","o":"s","tipo":"texto"}
{"cfg":{"multilinea":false},"clase":"lugar","id":"lug","k":"p","nombre":"Dónde (allí)","o":"k","tipo":"texto"}
{"id":"tit001","k":"p","nombre":"Código y título","o":"T","tipo":"titulo"}"#;
const VIEJO_FILA: &str = r#"{"aparato":"A","base":"MuestraPl1","creado":1,"doc":"fila","formato":1,"k":"cab"}
{"id":"btn","k":"x","v":"apuntado"}
{"id":"lug","k":"x","v":"Oficina"}
{"id":"tit001","k":"x","v":"Plano 1 (allí)"}"#;
const VIEJO_NUMERO: &str = r#"{"doc":"basedatos","formato":1,"icono":"table","k":"cab","nombre":"Registro de planos","propietario":"ap:PRUEBA"}
{"cfg":{"boton":{"confirmar":true,"hacer":[{"poner":"ent001","v":"hoy"},{"vaciar":"hoj001"},{"fila":{"base":"otra","valores":{"r":"estaPagina","t":{"fijo":{"texto":"Aviso"}}}}},{"fila":{}},{"abrir":"url001"}],"texto":"Cerrar plano"},"multilinea":false},"clase":"boton","id":"btn","k":"p","nombre":"Cerrar","o":"s","tipo":"texto"}
{"cfg":{"formato":"entero"},"clase":"lugar","id":"lug","k":"p","nombre":"Dónde","o":"k","tipo":"numero"}
{"id":"tit001","k":"p","nombre":"Código y título","o":"T","tipo":"titulo"}"#;

fn p(id: &str) -> IdProp {
    IdProp::new(id)
}

fn boton() -> ConfigProp {
    ConfigProp::Boton {
        texto: "Cerrar plano".into(),
        confirmar: true,
        acciones: vec![
            AccionDeBoton::Poner {
                prop: Muestras::entrega(),
                v: Some(ValorPlantilla::Hoy),
            },
            AccionDeBoton::Poner {
                prop: Muestras::hojas(),
                v: None,
            },
            AccionDeBoton::CrearFila {
                base: Some(IdBase::new("otra")),
                valores: [
                    (p("t"), ValorPlantilla::Fijo(Valor::texto("Aviso"))),
                    (p("r"), ValorPlantilla::EstaPagina),
                ]
                .into(),
            },
            AccionDeBoton::CrearFila {
                base: None,
                valores: Default::default(),
            },
            AccionDeBoton::Abrir(Muestras::enlace()),
        ],
    }
}

fn base() -> Base {
    let mut b = Muestras::registro_de_planos(None);
    let titulo = b.titulo().unwrap().clone();
    b.propiedades = vec![
        titulo,
        Propiedad::nueva(
            p("lug"),
            "Dónde",
            TipoProp::Lugar,
            ConfigProp::Ninguna,
            Orden::new("k"),
        ),
        Propiedad::nueva(
            p("btn"),
            "Cerrar",
            TipoProp::Boton,
            boton(),
            Orden::new("s"),
        ),
    ];
    b.vistas.clear();
    b.plantillas.clear();
    b.reglas.clear();
    b
}

fn meta() -> MetaFila {
    let mut m = MetaFila::simple(1, 1, Some("ap:A"), Some("ap:A"), &base().chat);
    m.aparato_creador = "A".into();
    m
}

fn la_fila() -> Fila {
    Fila::nueva(
        IdFila::new("f1"),
        base().id,
        [
            (Muestras::titulo(), Valor::texto("Plano 1")),
            (p("lug"), Valor::texto("Nave 3 (40.416800, -3.703800)")),
        ]
        .into(),
        Vec::new(),
        meta(),
    )
}

fn leer(t: &str) -> Base {
    let b = base();
    basedatos::leer(t, &b.id, &b.chat).ok().unwrap()
}

fn leer_fila(t: &str, b: &Base) -> Fila {
    fila::leer(t, &IdFila::new("f1"), &meta(), &|id| {
        b.propiedad(id).cloned()
    })
    .ok()
    .unwrap()
}

fn de<'a>(b: &'a Base, id: &str) -> &'a Propiedad {
    b.propiedad(&p(id)).unwrap()
}

#[test]
fn van_y_vuelven_enteros_y_en_el_disco_son_texto_con_su_clase() {
    let t = basedatos::escribir(&base());
    let b = leer(&t);
    assert_eq!(boton(), de(&b, "btn").config);
    assert_eq!(TipoProp::Boton, de(&b, "btn").tipo);
    assert_eq!(TipoProp::Lugar, de(&b, "lug").tipo);
    assert!(b.resto.is_empty(), "sin nada a medias");
    assert!(b.propiedades.iter().all(|p| p.resto.is_none()));
    assert_eq!(t, basedatos::escribir(&b), "releer no cambia nada");
    let f = fila::escribir(&la_fila());
    assert_eq!(la_fila().valores, leer_fila(&f, &base()).valores);
    // El texto de oro es el de ahora en Android: los mismos bytes.
    assert_eq!(NUEVO, t);
    assert_eq!(FILA, f);
}

#[test]
fn una_accion_o_una_clase_de_una_version_mas_nueva_no_se_pierde() {
    let t = NUEVO
        .replace(r#"{"abrir":"url001"}"#, r#"{"sonar":"campana","veces":3}"#)
        .replace(r#""clase":"lugar""#, r#""clase":"mapa3d""#);
    let b = leer(&t);
    let ConfigProp::Boton { acciones, .. } = &de(&b, "btn").config else {
        panic!("no es un boton")
    };
    assert!(matches!(
        acciones.last(),
        Some(AccionDeBoton::Desconocida(_))
    ));
    assert_eq!(TipoProp::Texto, de(&b, "lug").tipo, "se ve como texto");
    assert_eq!(t, basedatos::escribir(&b));
    // Y tras cambiarle el nombre y el texto a la columna, tampoco.
    let mut b = b;
    for x in &mut b.propiedades {
        x.nombre.push('!');
        if let ConfigProp::Boton { texto, .. } = &mut x.config {
            *texto = "Otro".into();
        }
    }
    let t = basedatos::escribir(&b);
    for queda in [
        r#""sonar":"campana""#,
        r#""veces":3"#,
        r#""clase":"mapa3d""#,
    ] {
        assert!(t.contains(queda), "{queda}: {t}");
    }
    // Una accion conocida con algo de mas tampoco se ejecuta a medias.
    let t = NUEVO.replace(
        r#"{"vaciar":"hoj001"}"#,
        r#"{"si":"hay hojas","vaciar":"hoj001"}"#,
    );
    let b = leer(&t);
    let ConfigProp::Boton { acciones, .. } = &de(&b, "btn").config else {
        panic!("no es un boton")
    };
    assert!(matches!(acciones[1], AccionDeBoton::Desconocida(_)));
    assert_eq!(t, basedatos::escribir(&b));
}

/// Un `tipo` que esta version no conoce: la columna no se ensena, pero ni
/// ella ni sus valores se pierden al guardar otra cosa.
#[test]
fn una_columna_de_un_tipo_futuro_conserva_su_definicion_y_sus_valores() {
    let linea = r#"{"cfg":{"capas":[1,2]},"id":"zzz","k":"p","nombre":"Holograma","o":"z","tipo":"holograma"}"#;
    let mut b = leer(&format!("{NUEVO}\n{linea}"));
    assert!(b.propiedad(&p("zzz")).is_none());
    b.nombre = "Otro nombre".into();
    assert!(basedatos::escribir(&b).contains(linea));
    let valor = r#"{"id":"zzz","k":"x","v":{"capa":2}}"#;
    let mut f = leer_fila(&format!("{FILA}\n{valor}"), &b);
    f.valores
        .insert(Muestras::titulo(), Valor::texto("Cambiado"));
    assert!(fila::escribir(&f).contains(valor));
}

#[test]
fn lo_que_reescribe_un_aparato_con_la_0_288_0_vuelve_entero() {
    // Alli renombraron la columna del boton y la del lugar.
    let b = leer(VIEJO_BASE);
    assert_eq!("Cerrar (allí)", de(&b, "btn").nombre);
    assert_eq!(TipoProp::Boton, de(&b, "btn").tipo);
    assert_eq!(boton(), de(&b, "btn").config);
    assert_eq!("Dónde (allí)", de(&b, "lug").nombre);
    assert_eq!(TipoProp::Lugar, de(&b, "lug").tipo);
    // Alli cambiaron el titulo y el lugar, y escribieron en la columna del
    // boton, que veian como Texto.
    let f = leer_fila(VIEJO_FILA, &b);
    assert_eq!(Some(&Valor::texto("Oficina")), f.valores.get(&p("lug")));
    assert!(
        !f.valores.contains_key(&p("btn")),
        "un boton no tiene valor"
    );
    assert!(
        fila::escribir(&f).contains("\"apuntado\""),
        "pero lo escrito alli no se borra"
    );
}

#[test]
fn si_alli_la_convierten_en_otro_tipo_manda_eso_y_la_clase_no_resucita() {
    let b = leer(VIEJO_NUMERO);
    assert_eq!(TipoProp::Numero, de(&b, "lug").tipo);
    assert!(!basedatos::escribir(&b).contains(r#""clase":"lugar""#));
}

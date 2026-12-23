//! **Boton y Lugar al juntar los cambios de dos aparatos**, uno de los cuales
//! no los conoce (`TiposNuevosEnDiscoTest.kt`, Android 0.288.1): no se pierde
//! ninguno de los dos.

use pindesk_bases::formato::{basedatos, fila};
use pindesk_bases::modelo::*;
use pindesk_sincro::fusion::Cuenta;
use pindesk_sincro::registros::juntar;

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

fn leer(t: &str) -> Base {
    basedatos::leer(t, &IdBase::new("MuestraPl1"), "c")
        .ok()
        .unwrap()
}

fn leer_fila(t: &str, b: &Base) -> Fila {
    let meta = MetaFila::simple(1, 1, None, None, "c");
    fila::leer(t, &IdFila::new("f1"), &meta, &|id| b.propiedad(id).cloned())
        .ok()
        .unwrap()
}

#[test]
fn al_juntar_los_cambios_de_los_dos_aparatos_no_se_pierde_ninguno() {
    // Aqui se cambio el texto del boton; alli, el nombre de la columna.
    let mut aqui = leer(NUEVO);
    for p in &mut aqui.propiedades {
        if let ConfigProp::Boton { texto, .. } = &mut p.config {
            *texto = "Entregar".into();
        }
    }
    let mut mia = leer_fila(FILA, &aqui);
    mia.valores
        .insert(IdProp::new("tit001"), Valor::texto("Plano 1 bis"));
    let p = |b: &Base, id: &str| b.propiedad(&IdProp::new(id)).unwrap().clone();
    for gana_mio in [true, false] {
        let j = |base: &str, mio: &str, suyo: &str| {
            juntar(Some(base), mio, suyo, gana_mio, &mut Cuenta::default()).unwrap()
        };
        let b = leer(&j(NUEVO, &basedatos::escribir(&aqui), VIEJO_BASE));
        assert_eq!("Cerrar (allí)", p(&b, "btn").nombre);
        let ConfigProp::Boton {
            texto, acciones, ..
        } = p(&b, "btn").config
        else {
            panic!("ya no es un boton")
        };
        assert_eq!(("Entregar", 5), (texto.as_str(), acciones.len()));
        assert_eq!(TipoProp::Lugar, p(&b, "lug").tipo);
        let f = leer_fila(&j(FILA, &fila::escribir(&mia), VIEJO_FILA), &b);
        assert_eq!(
            Some(&Valor::texto("Oficina")),
            f.valores.get(&IdProp::new("lug"))
        );
    }
}

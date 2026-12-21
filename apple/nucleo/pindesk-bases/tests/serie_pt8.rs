//! PT8: `PlantillasDeSerieTest` (Android): las siete se construyen, con
//! textos de verdad, vistas con su plantilla por defecto y ejemplos que se
//! crean sin errores.

use std::collections::BTreeSet;

use pindesk_bases::fecha::Dia;
use pindesk_bases::modelo::*;
use pindesk_bases::plantillas::serie::{self, GrupoDePlantillas};
use pindesk_bases::repositorio::RepositorioDeBasesFalso;

fn catalogo() -> std::collections::BTreeMap<String, String> {
    let texto = include_str!("../../pindesk-store/i18n/es-ES/main.ftl");
    texto
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.trim().to_string(), v.to_string()))
        .collect()
}

#[test]
fn las_siete_se_construyen_con_sus_textos() {
    let cat = catalogo();
    let faltan = std::cell::RefCell::new(BTreeSet::new());
    let t = |k: &str| {
        let clave = format!("col-plt-{}", k.replace('_', "-"));
        cat.get(&clave).cloned().unwrap_or_else(|| {
            faltan.borrow_mut().insert(clave);
            String::new()
        })
    };
    let hoy = Dia::nuevo(2026, 12, 14).unwrap();
    assert_eq!(serie::TODAS.len(), 7);
    assert_eq!(
        serie::TODAS
            .iter()
            .filter(|p| p.grupo == GrupoDePlantillas::Obra)
            .count(),
        4
    );
    for p in &serie::TODAS {
        let b = p.construir(&t, hoy);
        assert!(!p.nombre(&t).is_empty());
        assert!(!p.descripcion(&t).is_empty());
        assert!(b.esquema.titulo().is_some(), "{} sin titulo", p.id);
        assert!(!b.esquema.vistas.is_empty());
        assert!(!b.filas_de_ejemplo.is_empty());
        let plantillas: BTreeSet<&str> =
            b.esquema.plantillas.iter().map(|x| x.id.as_str()).collect();
        for v in &b.esquema.vistas {
            let d = v.plantilla_por_defecto.as_deref().unwrap();
            assert!(plantillas.contains(d), "{}: {d}", p.id);
        }
        let ids: BTreeSet<_> = b.esquema.propiedades.iter().map(|x| &x.id).collect();
        assert_eq!(ids.len(), b.esquema.propiedades.len());
        for f in &b.filas_de_ejemplo {
            for k in f.valores.keys() {
                assert!(ids.contains(k), "{}: {k:?}", p.id);
            }
        }
        // Se crea en un repositorio con sus ejemplos.
        let mut r = RepositorioDeBasesFalso::new(
            BTreeSet::from(["ap:PRUEBA".to_string()]),
            "PRUEBA",
            Box::new(|| 1_765_000_000_000),
            3,
        );
        let id = r.crear_base(&b.nombre, None, Some(&b));
        assert_eq!(
            r.filas(&id).ids().len(),
            b.filas_de_ejemplo.len(),
            "{}",
            p.id
        );
    }
    assert!(faltan.borrow().is_empty(), "faltan {:?}", faltan.borrow());
    assert!(serie::de("rfi").is_some());
    let obra = serie::de("planos").unwrap().construir(&t, hoy);
    assert!(obra.esquema.propiedades.iter().any(|p| matches!(
        &p.config,
        ConfigProp::Relacion { destino, .. } if destino.as_str() == "sistema:chats"
    )));
}

//! **Cuando se puede escribir el marcador de una tarea** (`🔗xxxx`,
//! `pindesk_frase::marcador`; `PuertaDelMarcador.kt` de Android, 4919042c).
//!
//! Un PinDesk de antes lo pintaria como texto de la tarea, asi que solo se
//! escribe cuando **todos los aparatos que van a recibir esa lista** han
//! dicho en su ultimo saludo a este que saben ocultarlo ([`CAPACIDAD`],
//! `marcas1`, apuntado con `Disco::apuntar_capacidades`):
//!
//! - los demas aparatos del grupo (sin este ni los quitados);
//! - y, si la lista esta en un chat compartido, los aparatos de las personas
//!   que siguen dentro.
//!
//! De quien no hay nada apuntado se da por hecho que **no** sabe: lo seguro.
//! Este PC aun no pone marcadores nuevos (solo conserva los que hay); la
//! puerta queda lista para quien los ponga (Colecciones en Windows).

use std::collections::BTreeSet;

use crate::compartidos::ChatCompartido;
use crate::disco::Identidad;
use crate::quitar_aparatos;

/// La capacidad del saludo: «se leer y escribir tareas con marcador sin
/// ensenarlo». Va en [`crate::CAPACIDADES`].
pub const CAPACIDAD: &str = "marcas1";

/// Lo que lleva el detalle del error cuando no se puede: este prefijo y los
/// nombres de los aparatos que faltan.
pub const DETALLE: &str = "marcas1:";

/// Si se puede, y si no, los nombres de los aparatos que faltan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veredicto {
    pub puede: bool,
    pub faltan: Vec<String>,
}

/// `Identidad.enGrupo` de Android: con codigo de grupo y letra propia.
fn en_grupo(i: &Identidad) -> bool {
    i.codigo.is_some() && i.yo.letra.is_some()
}

/// Si se puede escribir un marcador en una lista que reciben los aparatos
/// de `identidad` y, si esta en un chat compartido, los de `compartido`.
/// `capacidades_de`: lo apuntado de cada aparato por su id (`None`: nada).
pub fn decidir(
    identidad: &Identidad,
    compartido: Option<&ChatCompartido>,
    capacidades_de: impl Fn(&str) -> Option<BTreeSet<String>>,
) -> Veredicto {
    let yo = identidad.yo.id.as_str();
    let mut faltan: Vec<(String, String)> = Vec::new();
    let sabe = |id: &str| capacidades_de(id).is_some_and(|c| c.contains(CAPACIDAD));
    let mut falta = |id: &str, nombre: &str| {
        if !faltan.iter().any(|(i, _)| i == id) {
            faltan.push((id.to_string(), nombre.to_string()));
        }
    };
    if en_grupo(identidad) {
        for a in &identidad.miembros {
            if a.id == yo || quitar_aparatos::quitado(a, &identidad.bajas) {
                continue;
            }
            if !sabe(&a.id) {
                falta(&a.id, &a.nombre);
            }
        }
    }
    if let Some(c) = compartido {
        for p in &c.personas {
            if p.id == yo || !p.dentro() {
                continue;
            }
            if !sabe(&p.id) {
                falta(&p.id, &p.nombre);
            }
        }
    }
    Veredicto {
        puede: faltan.is_empty(),
        faltan: faltan
            .into_iter()
            .map(|(_, n)| if n.trim().is_empty() { "?".into() } else { n })
            .collect(),
    }
}

/// El detalle de error para [`Veredicto::faltan`].
pub fn detalle(faltan: &[String]) -> String {
    format!("{DETALLE}{}", faltan.join(", "))
}

/// Los aparatos que faltan, si `detalle` es un «no se puede escribir el
/// marcador».
pub fn faltan_de(detalle: &str) -> Option<&str> {
    detalle.strip_prefix(DETALLE)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::compartidos::Persona;
    use crate::mensajes::Aparato;

    fn aparato(id: &str, nombre: &str) -> Aparato {
        Aparato {
            id: id.into(),
            nombre: nombre.into(),
            letra: Some("A".into()),
            ..Default::default()
        }
    }

    fn grupo() -> Identidad {
        Identidad {
            yo: aparato("yo", "Movil"),
            codigo: Some("G".into()),
            miembros: vec![
                aparato("yo", "Movil"),
                aparato("pc", "PC"),
                aparato("tab", ""),
            ],
            bajas: vec![],
        }
    }

    fn caps(v: &[(&str, &[&str])]) -> impl Fn(&str) -> Option<BTreeSet<String>> {
        let m: Vec<(String, BTreeSet<String>)> = v
            .iter()
            .map(|(id, c)| (id.to_string(), c.iter().map(|s| s.to_string()).collect()))
            .collect();
        move |id| m.iter().find(|(i, _)| i == id).map(|(_, c)| c.clone())
    }

    /// Se anuncia siempre, con la camara del movil y sin ella (el PC que
    /// escucha usa la lista con camara).
    #[test]
    fn se_anuncia_con_y_sin_camara() {
        assert!(crate::CAPACIDADES.contains(&CAPACIDAD));
        for c in crate::CAPACIDADES {
            assert!(crate::CAPACIDADES_CON_CAMARA.contains(&c), "{c}");
        }
        assert!(crate::CAPACIDADES_CON_CAMARA.contains(&crate::camara::CAPACIDAD));
    }

    /// Los casos de `PuertaDelMarcadorTest` de Android.
    #[test]
    fn todos_los_que_reciben_tienen_que_saber() {
        let v = decidir(&grupo(), None, caps(&[]));
        assert_eq!(v.faltan, ["PC", "?"]);
        assert!(!v.puede);
        let v = decidir(
            &grupo(),
            None,
            caps(&[("pc", &[CAPACIDAD]), ("tab", &["diario1"])]),
        );
        assert_eq!(v.faltan, ["?"]);
        let v = decidir(
            &grupo(),
            None,
            caps(&[("pc", &[CAPACIDAD]), ("tab", &[CAPACIDAD])]),
        );
        assert!(v.puede);
        // Sin grupo, nadie mas recibe la lista.
        let solo = Identidad {
            codigo: None,
            ..grupo()
        };
        assert!(decidir(&solo, None, caps(&[])).puede);
        // En un chat compartido cuentan las personas que siguen dentro.
        let persona = |id: &str, nombre: &str, fuera: i64| Persona {
            id: id.into(),
            nombre: nombre.into(),
            codigo: String::new(),
            clave: String::new(),
            desde: 10,
            invito: String::new(),
            firma: String::new(),
            fuera,
            quito: None,
            firma_fuera: None,
        };
        let c = ChatCompartido {
            chat: "c".into(),
            nombre: "Obra".into(),
            creador: "yo".into(),
            creado: 1,
            personas: vec![
                persona("yo", "Yo", 0),
                persona("ana", "Ana", 0),
                persona("luis", "Luis", 20),
            ],
        };
        let v = decidir(&solo, Some(&c), caps(&[]));
        assert_eq!(v.faltan, ["Ana"]);
        assert_eq!(faltan_de(&detalle(&v.faltan)), Some("Ana"));
        assert_eq!(faltan_de("otra cosa"), None);
    }
}

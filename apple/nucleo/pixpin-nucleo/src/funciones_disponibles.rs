//! **Que funciones se ven y cuales se pueden usar** en el iPad y el iPhone
//! (8-nov-2026), con las MISMAS reglas, ids y servidor que Android
//! (`cuenta/Disponible.kt`) y Windows (`pindesk-licencia`, que esta aqui
//! tal cual).
//!
//! - **La edicion completa** (`apple/edicion.txt` = `completa`, la rama
//!   `claude/vibrant-gates-0lx4dc`): todo se ve y se usa.
//! - **La restringida** (la rama `restringida`): manda el catalogo firmado
//!   del servidor; sin servidor, o hasta que llega el primero, el de
//!   fabrica (visores, asistente, tareas, cuenta y pines). Lo oculto no se
//!   ve; lo de Pro se ve, pero sin Pro no se usa.
//!
//! Nunca se borra nada del usuario: si algo deja de verse, lo suyo sigue en
//! el disco. Lo que se ve lo dicen `funcion_se_ve` y `funcion_se_puede` del
//! Mac (`edicion.rs`), con el catalogo y la licencia de la cuenta
//! (`cuenta.rs`); aqui solo lo que pide la pantalla del iPad.

use pindesk_licencia::{Edicion, funciones};

/// La edicion de `apple/edicion.txt` (la del Mac, `edicion.rs`).
use crate::edicion::edicion;

/// Si es la edicion completa (todo abierto, sin avisos de Pro).
#[uniffi::export]
pub fn edicion_completa() -> bool {
    edicion() == Edicion::Completa
}

/// El aviso del panel para `id` («Desde el 14 sera parte de Pro»), del
/// catalogo que trajo la cuenta (`cuenta.rs` del Mac).
#[uniffi::export]
pub fn aviso_de_funcion(id: String) -> Option<String> {
    crate::cuenta::con_disponible(|d| d.aviso(&id))
}

/// Los ids de todas las funciones del catalogo (los de Android).
#[uniffi::export]
pub fn ids_de_funciones() -> Vec<String> {
    funciones::DE_ANDROID.iter().map(|s| s.to_string()).collect()
}

/// **La rejilla de Funciones con `cuantos` mosaicos** (los que se ven en
/// esta edicion, mas «Abrir un archivo» y «Asistente» en la restringida,
/// como Android): las mismas cuentas que [`crate::funciones::rejilla_de_funciones`].
#[uniffi::export]
pub fn rejilla_de_funciones_con(ancho: u32, alto: u32, cuantos: u32) -> crate::funciones::RejillaDeFunciones {
    let zona = pindesk_geom::Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    let g = pindesk_ui::funciones::rejilla(zona, cuantos.max(1) as usize, 100);
    crate::funciones::RejillaDeFunciones {
        titulo: g.titulo.into(),
        mosaicos: g.mosaicos.iter().take(cuantos as usize).map(|r| (*r).into()).collect(),
        columnas: g.columnas as u32,
        solo_iconos: g.solo_iconos,
        con_detalle: g.con_detalle,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_licencia::Disponible;

    #[test]
    fn la_edicion_es_la_del_fichero() {
        // Salvo si se forzo al compilar (`PINDESK_EDICION`).
        let f = include_str!("../../../edicion.txt");
        let forzada = std::env::var("PINDESK_EDICION").ok().filter(|s| !s.trim().is_empty());
        let esperada = Edicion::de_texto(forzada.as_deref().unwrap_or(f)).unwrap();
        assert_eq!(edicion(), esperada);
    }

    #[test]
    fn en_la_completa_todo_se_ve_y_en_la_restringida_el_de_fabrica() {
        let d = Disponible::nuevo(Edicion::Restringida);
        assert!(d.ve(funciones::VISORES, 0));
        assert!(d.ve(funciones::TAREAS, 0));
        assert!(!d.ve(funciones::CHATS, 0));
        assert!(!d.puede(funciones::LIENZO, 0));
        let c = Disponible::nuevo(Edicion::Completa);
        assert!(c.ve(funciones::CHATS, 0) && c.puede(funciones::LIENZO, 0));
        if edicion_completa() {
            assert!(crate::edicion::funcion_se_ve("chats".into()));
            assert!(crate::edicion::funcion_se_puede("lienzo".into()));
        }
        assert_eq!(ids_de_funciones().len(), funciones::DE_ANDROID.len());
        let r = rejilla_de_funciones_con(600, 800, 3);
        assert_eq!(r.mosaicos.len(), 3);
        assert_eq!(rejilla_de_funciones_con(600, 900, 10), crate::funciones::rejilla_de_funciones(600, 900));
    }
}

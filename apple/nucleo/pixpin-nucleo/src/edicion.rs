//! **La edicion y las funciones del catalogo** (Windows 7-nov-2026,
//! `docs/ramas.md` y `docs/licencias.md`; Android `cuenta/Disponible.kt`).
//!
//! Dos ramas, como pidio el dueno: la de todo (`completa`, donde entra todo
//! lo nuevo) y la `restringida` (la que se vende), que solo cambia
//! `apple/edicion.txt`. En la completa todo se ve y se usa. En la
//! restringida manda el catalogo: cada funcion, por su id (los mismos de
//! Windows y Android), es oculta, gratis o de Pro. Mientras el Mac no hable
//! con el servidor de PinDesk, vale el catalogo de fabrica, el mismo que
//! Windows y Android sin servidor: visores, asistente, tareas, cuenta y
//! pines, gratis; lo demas, oculto. Nunca se borra nada del usuario: lo
//! oculto solo deja de ofrecerse.

use std::sync::OnceLock;

use pindesk_licencia::{Disponible, Edicion};

/// La edicion de `apple/edicion.txt` (build.rs).
pub fn edicion() -> Edicion {
    Edicion::de_texto(env!("PINDESK_EDICION")).unwrap_or_default()
}

fn disponible() -> &'static Disponible {
    static D: OnceLock<Disponible> = OnceLock::new();
    D.get_or_init(|| Disponible::nuevo(edicion()))
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `"completa"` o `"restringida"`.
#[uniffi::export]
pub fn edicion_de_pindesk() -> String {
    edicion().texto().to_string()
}

/// **Si la funcion `id` se ve** (sale en el menu, su atajo se registra y lo
/// suyo arranca de fondo). En la completa, siempre.
#[uniffi::export]
pub fn funcion_se_ve(id: String) -> bool {
    disponible().todo_abierto() || disponible().ve(&id, ahora_ms())
}

/// **Si la funcion `id` se puede usar ya** (una de Pro sin Pro se ve, pero
/// no se usa). En la completa, siempre.
#[uniffi::export]
pub fn funcion_se_puede(id: String) -> bool {
    disponible().todo_abierto() || disponible().puede(&id, ahora_ms())
}

/// El estado de `id`: `"oculta"`, `"gratis"` o `"pro"`. En la completa,
/// `"gratis"`.
#[uniffi::export]
pub fn estado_de_funcion(id: String) -> String {
    if disponible().todo_abierto() {
        return "gratis".into();
    }
    disponible().estado(&id).texto().to_string()
}

/// **Si una nota del chat es una cuenta ya hecha** (`= …` con su `→ …`,
/// Windows 0fa4d9ab): no es una pregunta para el asistente.
#[uniffi::export]
pub fn es_nota_de_calculo(texto: String) -> bool {
    pindesk_calculadora::es_nota_de_calculo(&texto)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_licencia::funciones as ids;

    #[test]
    fn la_edicion_es_la_del_fichero() {
        let f = include_str!("../../../edicion.txt");
        // Salvo si se forzo al compilar con `PINDESK_EDICION`.
        if std::env::var("PINDESK_EDICION").is_ok_and(|v| !v.trim().is_empty()) {
            return;
        }
        assert_eq!(Edicion::de_texto(f), Some(edicion()));
    }

    #[test]
    fn en_la_completa_todo_se_ve_y_en_la_restringida_el_catalogo_de_fabrica() {
        if edicion() == Edicion::Completa {
            for id in [ids::CHATS, ids::GRABAR, ids::TAREAS, "planos.cad"] {
                assert!(funcion_se_ve(id.into()) && funcion_se_puede(id.into()), "{id}");
                assert_eq!(estado_de_funcion(id.into()), "gratis");
            }
        } else {
            assert!(funcion_se_ve(ids::TAREAS.into()));
            assert!(funcion_se_ve(ids::PINES.into()));
            // Caso negativo: lo que no esta en el de fabrica, oculto.
            assert!(!funcion_se_ve(ids::CHATS.into()));
            assert_eq!(estado_de_funcion(ids::GRABAR.into()), "oculta");
        }
    }

    #[test]
    fn una_cuenta_del_chat_sale_con_su_resultado() {
        let n = pindesk_calculadora::nota_de_calculo("= 2x+3=7").unwrap();
        assert!(n.starts_with("= 2x+3=7\n→ "), "{n}");
        assert!(n.contains("x = 2"), "{n}");
        assert!(es_nota_de_calculo(n));
        // Casos negativos: lo que no es una cuenta sale como se escribio.
        assert!(pindesk_calculadora::nota_de_calculo("= hola").is_none());
        assert!(pindesk_calculadora::nota_de_calculo("2+2").is_none());
        assert!(!es_nota_de_calculo("= 2+2".into()));
    }

    #[test]
    fn la_restringida_sin_servidor_solo_ensena_lo_de_fabrica() {
        let d = Disponible::nuevo(Edicion::Restringida);
        let t = ahora_ms();
        for id in [ids::VISORES, ids::ASISTENTE, ids::TAREAS, ids::CUENTA, ids::PINES] {
            assert!(d.ve(id, t) && d.puede(id, t), "{id}");
        }
        for id in [ids::CHATS, ids::CAPTURAS, ids::SINCRONIZAR, ids::GRABAR, "planos.cad"] {
            assert!(!d.ve(id, t), "{id}");
        }
        assert!(Disponible::nuevo(Edicion::Completa).todo_abierto());
    }
}

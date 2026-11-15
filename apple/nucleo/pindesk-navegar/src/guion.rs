//! **Lo que se inyecta en la pagina del navegador** (Android
//! `GuionDeLaPagina.kt` y `NocheDeLaWeb.kt`): guiones de JavaScript que corren
//! con `ExecuteScript` de WebView2 y **devuelven un JSON**. La pagina nunca
//! tiene una interfaz de la app a mano (sin objetos del anfitrion ni
//! mensajes al anfitrion).
//!
//! - [`instantanea`]: **solo lee**. La foto compacta de lo que se ve (ver
//!   [`crate::instantanea`]). **El valor de un campo de contraseña o de pago
//!   nunca sale** (solo `s: true`). No toca cookies ni almacenamiento.
//! - [`accion`]: **una accion** sobre un elemento de la ultima foto (pulsar,
//!   escribir, elegir, enviar, marcar) o desplazar. Escribir en un campo de
//!   contraseña o de pago se niega tambien aqui (ademas de en
//!   [`crate::seguridad`]).
//! - [`NOCHE_ENCENDER`] y [`NOCHE_APAGAR`]: el tema oscuro de las paginas,
//!   reescrito de los algoritmos de color de Dark Reader (MIT; aviso en
//!   THIRD-PARTY-NOTICES.md).
//! - [`burbuja`]: la burbuja de lo que hace el agente, abajo a la izquierda
//!   de la pagina, con la pastilla «WEB» (sin raton: no estorba).
//!
//! Los numeros de los elementos son estables mientras no cambia de pagina
//! (un `WeakMap` del elemento a su numero, en `window.__pindesk`).

/// Elementos que se sacan, como mucho.
pub const MAX_ELEMENTOS: usize = 120;
/// Letras del texto principal, como mucho.
pub const MAX_TEXTO: usize = 3000;
/// Fichas de resultados (vuelos, productos…), como mucho.
pub const MAX_ARTICULOS: usize = 30;

const INSTANTANEA: &str = include_str!("guiones/instantanea.js");
const ACCION: &str = include_str!("guiones/accion.js");
const BURBUJA: &str = include_str!("guiones/burbuja.js");

/// El guion nocturno: encender (no se apila; una pagina ya oscura no se toca).
pub const NOCHE_ENCENDER: &str = include_str!("guiones/noche_encender.js");
/// Deshace [`NOCHE_ENCENDER`]: cada propiedad como estaba.
pub const NOCHE_APAGAR: &str = include_str!("guiones/noche_apagar.js");
/// La marca de lo que toco el guion nocturno.
pub const MARCA_NOCHE: &str = "data-pindesk-noche";

/// **La foto** con sus limites puestos.
pub fn instantanea(max_elementos: usize, max_texto: usize, max_articulos: usize) -> String {
    INSTANTANEA
        .replace("%MAX%", &max_elementos.to_string())
        .replace("%TXT%", &max_texto.to_string())
        .replace("%ART%", &max_articulos.to_string())
}

/// La foto con los limites de siempre.
pub fn foto() -> String {
    instantanea(MAX_ELEMENTOS, MAX_TEXTO, MAX_ARTICULOS)
}

/// Las acciones que sabe hacer [`accion`].
pub const OPERACIONES: [&str; 6] = [
    "pulsar",
    "escribir",
    "elegir",
    "enviar",
    "desplazar",
    "marcar",
];

fn literal(t: &str) -> String {
    serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into())
}

/// **El guion de una accion**: `op` sobre el elemento `id` con `arg`. Los
/// textos van como literales JSON (escapados): nada de lo que diga el modelo
/// se ejecuta como codigo.
pub fn accion(op: &str, id: i64, arg: Option<&str>) -> Result<String, String> {
    if !OPERACIONES.contains(&op) {
        return Err(format!("acción desconocida: {op}"));
    }
    Ok(ACCION
        .replace("%ID%", &id.max(-1).to_string())
        .replace("%OP%", &literal(op))
        .replace("%ARG%", &literal(arg.unwrap_or(""))))
}

/// **La burbuja del agente** con `texto` (vacio la quita), de dia o de noche.
pub fn burbuja(texto: &str, oscuro: bool) -> String {
    BURBUJA
        .replace("%TEXTO%", &literal(texto))
        .replace("%OSCURO%", if oscuro { "true" } else { "false" })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_guion_de_la_foto_cumple_el_contrato_y_no_toca_cookies() {
        let js = instantanea(50, 1000, 30);
        for clave in [
            "u:", "ti:", "h:", "tx:", "e:", "fo:", "cap:", "mas:", "y:", "i:", "r:", "n:", "it:",
        ] {
            assert!(js.contains(clave), "{clave}");
        }
        assert!(js.contains("var MAX = 50, TXT = 1000, ART = 30"));
        for prohibido in [
            "cookie",
            "localStorage",
            "sessionStorage",
            "indexedDB",
            "XMLHttpRequest",
            "fetch(",
            "sendBeacon",
            "%MAX%",
            "chrome.webview",
        ] {
            assert!(!js.contains(prohibido), "{prohibido}");
        }
        // El valor de un campo sensible no sale del guion.
        assert!(js.contains("if (sensible(e)) o.s = true;\n    else if"));
    }

    #[test]
    fn el_guion_de_una_accion_lleva_los_textos_escapados() {
        let malicioso = "\"); alert(document.cookie); (\"";
        let js = accion("escribir", 3, Some(malicioso)).unwrap();
        assert!(
            js.ends_with(r#"})(3, "escribir", "\"); alert(document.cookie); (\"")"#),
            "{js}"
        );
        // Caso negativo: lo que no es una accion no se arma.
        assert!(accion("evaluar", 1, Some("x")).is_err());
        // Escribir en una contraseña se niega tambien en la pagina.
        assert!(js.contains("ty === 'password'"));
    }

    #[test]
    fn el_guion_nocturno_cumple_su_contrato() {
        let g = NOCHE_ENCENDER;
        assert!(g.starts_with("(function(){") && g.ends_with("})()"));
        assert!(g.contains("__pindeskNoche") && g.contains("N.on"));
        assert!(g.contains("MutationObserver"));
        assert!(g.contains(MARCA_NOCHE) && NOCHE_APAGAR.contains(MARCA_NOCHE));
        assert!(NOCHE_APAGAR.contains("disconnect()") && NOCHE_APAGAR.contains("removeProperty"));
        assert!(g.contains("0.4") && g.contains("0.55") && g.contains("ya-oscura"));
        for x in [
            "document.cookie",
            "localStorage",
            "sessionStorage",
            "fetch(",
            "XMLHttpRequest",
            "${",
        ] {
            assert!(!g.contains(x) && !NOCHE_APAGAR.contains(x), "{x}");
        }
    }

    #[test]
    fn la_burbuja_escapa_su_texto_y_no_escucha_el_raton() {
        let js = burbuja("Pulsando «</script>\"»…", true);
        assert!(
            js.ends_with(r#"})("Pulsando «</script>\"»…", true)"#),
            "{js}"
        );
        assert!(js.contains("pointer-events:none") && js.contains("data-pindesk-sin-noche"));
        assert!(js.contains("#1C7ED6"), "la pastilla WEB con su color");
        assert!(burbuja("", false).contains(r#"})("", false)"#));
    }
}

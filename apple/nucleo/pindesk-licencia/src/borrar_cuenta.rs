//! **Borrar la cuenta** (Android `BorrarCuenta`, `c78f78af`, 21-nov-2026;
//! las tiendas lo exigen a las apps con cuentas y vale para todas las
//! ediciones). En Ajustes › Cuenta, «Borrar mi cuenta» dice lo que se borra
//! en el servidor y lo que se queda en el PC, pide escribir una palabra
//! ([`confirma`]) y llama a `DELETE /v1/cuenta` con la sesion. En el
//! servidor se borran la cuenta, la licencia, los cupos y lo subido a la
//! comunidad; las compras quedan desvinculadas. Lo del PC no se toca: solo
//! se cierra la sesion. Sin la app: la pagina [`PAGINA`] del servidor.

/// La ruta del servidor (la misma que en el movil).
pub const RUTA: &str = "/v1/cuenta";

/// La pagina publica para pedirlo sin la app.
pub const PAGINA: &str = "/borrar-cuenta";

/// Como fue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resultado {
    Borrada,
    SinConexion,
    Error,
}

/// Si lo escrito es la palabra pedida (sin mayusculas ni espacios de mas).
pub fn confirma(escrito: &str, palabra: &str) -> bool {
    !palabra.trim().is_empty() && escrito.trim().to_lowercase() == palabra.trim().to_lowercase()
}

/// Lo que contesto el servidor. Un 401 es que la sesion ya no vale (la
/// cuenta ya no existe o se cerro desde el panel): para este PC es lo mismo
/// que borrada, y se cierra la sesion igual.
pub fn resultado_de(codigo: u32) -> Resultado {
    match codigo {
        200..=299 | 401 => Resultado::Borrada,
        _ => Resultado::Error,
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `BorrarCuentaTest.kt`.
    use super::*;

    #[test]
    fn la_palabra_confirma_sin_mayusculas_ni_espacios() {
        assert!(confirma("BORRAR", "BORRAR"));
        assert!(confirma("  borrar ", "BORRAR"));
        assert!(confirma("Delete", "DELETE"));
        assert!(!confirma("BORRA", "BORRAR"));
        assert!(!confirma("", "BORRAR"));
        assert!(!confirma("x", " "));
    }

    #[test]
    fn lo_que_dice_el_servidor() {
        assert_eq!(resultado_de(200), Resultado::Borrada);
        assert_eq!(resultado_de(204), Resultado::Borrada);
        // La sesion ya no valia: la cuenta ya no esta.
        assert_eq!(resultado_de(401), Resultado::Borrada);
        assert_eq!(resultado_de(403), Resultado::Error);
        assert_eq!(resultado_de(500), Resultado::Error);
    }
}

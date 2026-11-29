//! **Por que no entro con Google, dicho claro** (Android `FalloDeGoogle`,
//! `c78f78af`, 21-nov-2026, el usuario: «entrar con Google no funciona»).
//!
//! En el PC se entra con el navegador (OAuth de escritorio) y el `id_token`
//! va a `POST /v1/entrar`. Lo que sale mal se decia con el texto crudo
//! («token_no_valido», «el ID de cliente no vale… revisa el que pegaste en
//! Conexiones», que no es de la cuenta). Aqui se clasifica para decir que
//! pasa y que hacer, y se enseña siempre el codigo del diagnostico
//! ([`diagnostico`]: la sigla de la clase, el motivo y la version; Android
//! 0.254, «ningun fallo se calla»).

/// Que paso. [`Clase::sigla`] abre el codigo del diagnostico («G-CFG · …»),
/// como en Android (`FalloDeGoogle.Clase`, 24-nov-2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    /// Esta compilacion no trae el cliente de Google.
    SinCliente,
    /// Google no deja entrar a la app: falta registrar (o casar) el cliente
    /// OAuth de escritorio en Google Cloud.
    Configuracion,
    /// Sin red hasta Google o hasta el servidor.
    SinRed,
    /// El servidor no acepto el token de Google (su `GOOGLE_CLIENT_IDS` no
    /// tiene el cliente de escritorio): un 401 o un 400 de `/v1/entrar`.
    ServidorRechazo,
    /// Se corto: no dio permiso, cerro el navegador o tardo demasiado.
    Interrumpido,
    /// Lo pidio el usuario con «Cancelar» (no se dice nada: lo acaba de
    /// hacer el).
    Cancelado,
    Otro,
}

impl Clase {
    /// Las letras del codigo (las de Android, y `SCL` la del PC sin cliente).
    pub fn sigla(self) -> &'static str {
        match self {
            Clase::SinCliente => "SCL",
            Clase::Configuracion => "CFG",
            Clase::SinRed => "RED",
            Clase::ServidorRechazo => "SRV",
            Clase::Interrumpido => "INT",
            Clase::Cancelado => "CAN",
            Clase::Otro => "OTR",
        }
    }
}

/// Lo que antecede al motivo de no llegar a Google o al servidor al entrar
/// (`pindesk-cuenta`): asi se distingue de un «sin red» de otra cosa.
pub const SIN_RED: &str = "sin red";

/// La clase de un motivo de `pindesk-cuenta` (`red::entrar_con_google`). Lo
/// que delata la configuracion va primero, como en Android: Google lo manda
/// a veces como otra cosa (el «reauth» de un cliente sin registrar).
pub fn clasificar(motivo: &str) -> Clase {
    let m = motivo.trim().to_lowercase();
    if m == "cancelado" {
        Clase::Cancelado
    } else if m.contains("sin id de cliente") {
        Clase::SinCliente
    } else if m == "token_no_valido" || m.contains("token_no_valido") {
        Clase::ServidorRechazo
    } else if [
        "invalid_client",
        "unauthorized_client",
        "redirect_uri_mismatch",
        "el id de cliente no vale",
        "invalid_request",
        "deleted_client",
        "org_internal",
        "reauth",
        "not registered",
        "unregistered",
        "developer_error",
    ]
    .iter()
    .any(|c| m.contains(c))
    {
        Clase::Configuracion
    } else if m.starts_with(SIN_RED)
        || [
            "network",
            "unable to resolve host",
            "failed to connect",
            "timed out",
            "timeout",
            "no se pudo conectar",
            "connection refused",
        ]
        .iter()
        .any(|c| m.contains(c))
    {
        Clase::SinRed
    } else if [
        "access_denied",
        "no se dio permiso",
        "no dio permiso",
        "a tiempo",
        "state distinto",
    ]
    .iter()
    .any(|c| m.contains(c))
    {
        Clase::Interrumpido
    } else {
        Clase::Otro
    }
}

/// La clave del catalogo de idiomas del mensaje (`None`: el generico con el
/// motivo, o nada si se cancelo).
pub fn clave(c: Clase) -> Option<&'static str> {
    match c {
        Clase::SinCliente => Some("cuenta-google-sin-cliente"),
        Clase::Configuracion => Some("cuenta-google-falta-configurar"),
        Clase::SinRed => Some("cuenta-google-sin-red"),
        Clase::ServidorRechazo => Some("cuenta-google-servidor-rechazo"),
        Clase::Interrumpido => Some("cuenta-google-interrumpido"),
        Clase::Cancelado | Clase::Otro => None,
    }
}

/// Lo mas largo que va del motivo en el codigo (el de Android).
pub const MAXIMO_DEL_MENSAJE: usize = 120;

/// El motivo en una linea, corto.
pub fn codigo(motivo: &str) -> String {
    let m = motivo.split_whitespace().collect::<Vec<_>>().join(" ");
    let c: String = m.chars().take(MAXIMO_DEL_MENSAJE).collect();
    if c.is_empty() { "?".into() } else { c }
}

/// **El codigo del diagnostico** que la persona puede leernos (Android
/// `Diagnostico.codigo`): la clase, el motivo y la version del PC, p. ej.
/// `G-SRV · token_no_valido · v0.25.0`. En el PC no hay paquete ni SHA-1:
/// se entra con el cliente de escritorio, en el navegador.
pub fn diagnostico(motivo: &str, version: &str) -> String {
    format!(
        "G-{} · {} · v{version}",
        clasificar(motivo).sigla(),
        codigo(motivo)
    )
}

#[cfg(test)]
mod pruebas {
    //! Las de `FalloDeGoogleTest.kt`, con los motivos del PC.
    use super::*;

    #[test]
    fn cada_fallo_tiene_su_clase() {
        assert_eq!(clasificar("cancelado"), Clase::Cancelado);
        assert_eq!(clasificar("sin ID de cliente de Google"), Clase::SinCliente);
        assert_eq!(clasificar("token_no_valido"), Clase::ServidorRechazo);
        assert_eq!(
            clasificar("el ID de cliente no vale (invalid_client); revisa el que pegaste"),
            Clase::Configuracion
        );
        assert_eq!(
            clasificar("PinDesk no dio permiso: redirect_uri_mismatch"),
            Clase::Configuracion
        );
        assert_eq!(
            clasificar("no se dio permiso en PinDesk"),
            Clase::Interrumpido
        );
        assert_eq!(
            clasificar("no llego el permiso de PinDesk a tiempo; pulsa Conectar otra vez"),
            Clase::Interrumpido
        );
        assert_eq!(clasificar("el servidor dijo 500: boom"), Clase::Otro);
        assert_eq!(clave(Clase::Otro), None);
        assert_eq!(
            clave(Clase::ServidorRechazo),
            Some("cuenta-google-servidor-rechazo")
        );
    }

    #[test]
    fn el_codigo_va_en_una_linea_y_corto() {
        assert_eq!(codigo("  a\n b  "), "a b");
        assert_eq!(codigo(&"x".repeat(300)).chars().count(), MAXIMO_DEL_MENSAJE);
        assert_eq!(codigo(""), "?");
    }

    /// Lo nuevo de Android 0.254: el «reauth» y lo no registrado son
    /// configuracion; sin red, su clase; y el codigo con su sigla.
    #[test]
    fn ningun_fallo_se_calla_y_cada_uno_dice_su_sigla() {
        assert_eq!(
            clasificar("[16] Account reauth failed."),
            Clase::Configuracion
        );
        assert_eq!(clasificar("app not registered"), Clase::Configuracion);
        assert_eq!(
            clasificar("sin red: no se pudo conectar con el servidor"),
            Clase::SinRed
        );
        assert_eq!(clasificar("operation timed out"), Clase::SinRed);
        assert_eq!(clave(Clase::SinRed), Some("cuenta-google-sin-red"));
        assert_eq!(
            diagnostico("token_no_valido", "0.25.0"),
            "G-SRV · token_no_valido · v0.25.0"
        );
        assert_eq!(
            diagnostico("[16] Account reauth failed.", "1.0"),
            "G-CFG · [16] Account reauth failed. · v1.0"
        );
        // Cada clase con sus letras, todas distintas.
        let todas = [
            Clase::SinCliente,
            Clase::Configuracion,
            Clase::SinRed,
            Clase::ServidorRechazo,
            Clase::Interrumpido,
            Clase::Cancelado,
            Clase::Otro,
        ];
        let mut siglas: Vec<&str> = todas.iter().map(|c| c.sigla()).collect();
        siglas.sort_unstable();
        siglas.dedup();
        assert_eq!(siglas.len(), todas.len());
        // Caso negativo: lo que no es de Google sigue siendo «otro».
        assert_eq!(clasificar("el servidor dijo 500: boom"), Clase::Otro);
    }
}

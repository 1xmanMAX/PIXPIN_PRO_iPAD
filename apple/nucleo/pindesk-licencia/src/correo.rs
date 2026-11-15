//! **Entrar con el correo** (Android v0.199.0, `EntradaPorCorreo.kt`): para
//! quien no quiere o no puede entrar con Google. El servidor
//! (`servidor/pindesk`) manda un codigo de 6 cifras al correo con
//! `POST /v1/correo/codigo {"correo"}` y con el se entra en la misma cuenta
//! que con Google con `POST /v1/correo/entrar {"correo","codigo"}` (la misma
//! respuesta que `/v1/entrar`). El codigo vale 10 minutos, una vez y 5
//! intentos; uno por minuto, 5 por hora y 10 por dia a cada correo.
//!
//! Aqui, sin Windows, lo que no habla con nadie: como se escribe el correo
//! (la misma regla que el servidor), el codigo pegado y lo que quiere decir
//! cada respuesta. Lo que se ensena lo traduce la app por [`FalloEnvio`] y
//! [`FalloCodigo`].

/// Igual que el servidor: sin espacios alrededor y en minusculas.
pub fn normalizar(correo: &str) -> String {
    correo.trim().to_lowercase()
}

/// Una etiqueta de dominio: letras, cifras y guiones, sin guion en las
/// puntas, de 1 a 63.
fn etiqueta(e: &str) -> bool {
    let b = e.as_bytes();
    !b.is_empty()
        && b.len() <= 63
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
        && b[0] != b'-'
        && b[b.len() - 1] != b'-'
}

/// **Si `correo` (ya normalizado) se puede usar**: la misma regla que
/// `correoValido` del servidor (si la app deja pasar uno, el servidor
/// tambien), y nada que pueda colarse en una cabecera del mensaje.
pub fn valido(correo: &str) -> bool {
    if correo.len() > 254 || correo.contains("..") || correo.starts_with('.') {
        return false;
    }
    let Some((local, dominio)) = correo.split_once('@') else {
        return false;
    };
    let local_bien = (1..=64).contains(&local.len())
        && !local.ends_with('.')
        && local.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || b".!#$%&'*+/=?^_`{|}~-".contains(&c)
        });
    let partes: Vec<&str> = dominio.split('.').collect();
    local_bien && partes.len() >= 2 && partes.iter().all(|p| etiqueta(p))
}

/// **Lo que queda en la casilla del codigo**: solo cifras, como mucho 6. Si
/// pegan el correo entero («Tu codigo es 123 456. Caduca en 10 minutos»), se
/// queda el codigo y no el «10».
pub fn limpiar_codigo(texto: &str) -> String {
    let c: Vec<char> = texto.chars().collect();
    let cifra = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    for i in 0..c.len() {
        if !cifra(i) || (i > 0 && cifra(i - 1)) {
            continue;
        }
        if (0..3).all(|k| cifra(i + k)) {
            // «123456», «123 456» o «123-456», sin mas cifras pegadas.
            for salto in [0, 1] {
                let j = i + 3 + salto;
                let separa = salto == 0 || matches!(c.get(i + 3), Some(' ') | Some('-'));
                if separa && (0..3).all(|k| cifra(j + k)) && !cifra(j + 3) {
                    return c[i..i + 3].iter().chain(&c[j..j + 3]).collect();
                }
            }
        }
    }
    texto.chars().filter(char::is_ascii_digit).take(6).collect()
}

/// **Cuanto hay que esperar para pedir otro**, para decirlo: segundos (menos
/// de 90), minutos (menos de 90) u horas, redondeando hacia arriba.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Espera {
    Segundos(u32),
    Minutos(u32),
    Horas(u32),
}

pub fn espera(segundos: u32) -> Espera {
    if segundos < 90 {
        Espera::Segundos(segundos)
    } else if segundos < 90 * 60 {
        Espera::Minutos(segundos.div_ceil(60))
    } else {
        Espera::Horas(segundos.div_ceil(3600))
    }
}

/// Por que no se mando el codigo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FalloEnvio {
    /// 503: el servidor aun no sabe mandar correos.
    SinCorreoEnElServidor,
    /// 400: ese correo no parece valido.
    NoValido,
    /// 429 `espera`: ya se mando uno hace nada (el de antes sigue valiendo).
    Espera,
    /// 429: demasiados desde esta conexion.
    Demasiados,
    /// 502: el correo no salio.
    NoSalio,
    /// Sin red.
    SinRed,
    /// Otro codigo HTTP.
    Otro(u32),
}

/// Como fue pedir el codigo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Envio {
    /// Mandado: se puede pedir otro dentro de tantos segundos.
    Enviado { reenviar_en: u32 },
    /// No: por que y, si se sabe, cuando se puede pedir otro.
    Fallo {
        que: FalloEnvio,
        reenviar_en: Option<u32>,
    },
}

impl Envio {
    /// Si ya se puede escribir el codigo: se mando, o el servidor dijo que
    /// ya mando uno hace nada.
    pub fn a_escribir_el_codigo(&self) -> bool {
        matches!(
            self,
            Envio::Enviado { .. }
                | Envio::Fallo {
                    reenviar_en: Some(_),
                    ..
                }
        )
    }

    /// Cuando se puede pedir otro, en segundos.
    pub fn reenviar_en(&self) -> Option<u32> {
        match self {
            Envio::Enviado { reenviar_en } => Some(*reenviar_en),
            Envio::Fallo { reenviar_en, .. } => *reenviar_en,
        }
    }
}

/// **La respuesta de `/v1/correo/codigo`** (`http`, su `error` y su
/// `reenviarEn`) en lo que entiende la persona.
pub fn envio_de(http: u32, error: Option<&str>, reenviar_en: Option<u32>) -> Envio {
    let fallo = |que| Envio::Fallo {
        que,
        reenviar_en: None,
    };
    match (http, error) {
        (200..=299, _) => Envio::Enviado {
            reenviar_en: reenviar_en.unwrap_or(60),
        },
        (503, _) | (_, Some("correo_no_configurado")) => fallo(FalloEnvio::SinCorreoEnElServidor),
        (400, _) | (_, Some("correo_no_valido")) => fallo(FalloEnvio::NoValido),
        (_, Some("espera")) => Envio::Fallo {
            que: FalloEnvio::Espera,
            reenviar_en: Some(reenviar_en.unwrap_or(60)),
        },
        (429, _) => fallo(FalloEnvio::Demasiados),
        (502, _) | (_, Some("no_se_pudo_enviar")) => fallo(FalloEnvio::NoSalio),
        (otro, _) => fallo(FalloEnvio::Otro(otro)),
    }
}

/// Por que no se entro con el codigo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FalloCodigo {
    SinCorreoEnElServidor,
    /// No es: los intentos que quedan, si el servidor los dice.
    Incorrecto {
        quedan: Option<u32>,
    },
    /// Caduco o ya se uso.
    Caducado,
    /// Demasiados intentos con ese codigo.
    DemasiadosFallos,
    /// Demasiados desde esta conexion.
    Demasiados,
    /// No tiene 6 cifras.
    SeisCifras,
    /// La cuenta esta bloqueada desde el panel.
    Bloqueada,
    SinRed,
    Otro(u32),
}

impl FalloCodigo {
    /// Si hay que pedir otro codigo (este ya no vale).
    pub fn pedir_otro(&self) -> bool {
        matches!(self, FalloCodigo::Caducado | FalloCodigo::DemasiadosFallos)
    }
}

/// **La respuesta de `/v1/correo/entrar`** cuando no se entra.
pub fn fallo_al_entrar(http: u32, error: Option<&str>, quedan: Option<u32>) -> FalloCodigo {
    match (http, error) {
        (503, _) | (_, Some("correo_no_configurado")) => FalloCodigo::SinCorreoEnElServidor,
        (_, Some("codigo_incorrecto")) => FalloCodigo::Incorrecto { quedan },
        (_, Some("codigo_caducado")) => FalloCodigo::Caducado,
        (_, Some("demasiados_fallos")) => FalloCodigo::DemasiadosFallos,
        (403, _) => FalloCodigo::Bloqueada,
        (429, _) => FalloCodigo::Demasiados,
        (400, _) => FalloCodigo::SeisCifras,
        (otro, _) => FalloCodigo::Otro(otro),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_correo_como_el_servidor() {
        assert_eq!(
            normalizar("  Ana.Perez@Correo.COM \n"),
            "ana.perez@correo.com"
        );
        for bueno in ["ana@correo.com", "a.b+obra@sub.dominio.pe", "x_1@a-b.io"] {
            assert!(valido(bueno), "{bueno}");
        }
        // Casos negativos: lo que el servidor tampoco deja pasar.
        for malo in [
            "",
            "ana",
            "ana@correo",
            "ana@@correo.com",
            ".ana@correo.com",
            "ana.@correo.com",
            "an..a@correo.com",
            "ana@-correo.com",
            "ana@correo-.com",
            "ana@correo.com\r\nBcc: x@y.z",
            "ana <ana@correo.com>",
            "Ana@correo.com",
        ] {
            assert!(!valido(malo), "{malo:?}");
        }
        assert!(!valido(&format!("{}@correo.com", "a".repeat(65))));
    }

    #[test]
    fn el_codigo_pegado_se_limpia() {
        assert_eq!(limpiar_codigo("123456"), "123456");
        assert_eq!(limpiar_codigo("123 456"), "123456");
        assert_eq!(limpiar_codigo("123-456"), "123456");
        // El correo entero: el codigo y no el «10» de los minutos.
        assert_eq!(
            limpiar_codigo("Tu código es 482 913. Caduca en 10 minutos."),
            "482913"
        );
        // Lo escrito a mano, solo cifras y como mucho 6.
        assert_eq!(limpiar_codigo("12a3"), "123");
        assert_eq!(limpiar_codigo("1234567890"), "123456");
        assert_eq!(limpiar_codigo(""), "");
    }

    #[test]
    fn la_espera_se_dice_redonda() {
        assert_eq!(espera(42), Espera::Segundos(42));
        assert_eq!(espera(90), Espera::Minutos(2));
        assert_eq!(espera(12 * 60), Espera::Minutos(12));
        assert_eq!(espera(3 * 3600 - 10), Espera::Horas(3));
    }

    #[test]
    fn cada_respuesta_del_servidor_dice_lo_suyo() {
        assert_eq!(
            envio_de(200, None, Some(60)),
            Envio::Enviado { reenviar_en: 60 }
        );
        let e = envio_de(429, Some("espera"), Some(42));
        assert!(e.a_escribir_el_codigo() && e.reenviar_en() == Some(42));
        assert_eq!(
            envio_de(503, Some("correo_no_configurado"), None),
            Envio::Fallo {
                que: FalloEnvio::SinCorreoEnElServidor,
                reenviar_en: None
            }
        );
        // Caso negativo: muchos desde la misma IP no deja escribir nada.
        let d = envio_de(429, Some("demasiados_intentos"), None);
        assert!(!d.a_escribir_el_codigo());
        assert_eq!(
            fallo_al_entrar(401, Some("codigo_incorrecto"), Some(3)),
            FalloCodigo::Incorrecto { quedan: Some(3) }
        );
        assert!(fallo_al_entrar(401, Some("codigo_caducado"), None).pedir_otro());
        assert!(fallo_al_entrar(429, Some("demasiados_fallos"), None).pedir_otro());
        assert!(!fallo_al_entrar(429, Some("demasiados_intentos"), None).pedir_otro());
        assert_eq!(fallo_al_entrar(403, None, None), FalloCodigo::Bloqueada);
    }
}

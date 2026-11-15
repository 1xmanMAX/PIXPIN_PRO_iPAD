//! **Las reglas del navegador del agente** (Android
//! `SeguridadDelNavegador.kt`). Lo que el agente **nunca** hace y lo que
//! **solo hace con el «sí» del usuario**, decidido aqui, en codigo, y no
//! por el modelo:
//!
//! - **Nunca escribe contraseñas ni datos de pago** ([`es_campo_prohibido`],
//!   [`es_dato_de_pago`]): ni en un campo de contraseña, tarjeta, CVV,
//!   caducidad, IBAN o PIN, ni un numero de tarjeta en ningun campo.
//! - **Pregunta antes** ([`riesgo_de_pulsar`], [`riesgo_de_enviar`]) de
//!   comprar o pagar, iniciar sesion, crear una cuenta, mandar o publicar,
//!   borrar, descargar y enviar un formulario con datos personales; la
//!   pregunta dice **que se va a mandar** ([`resumen_del_formulario`]).
//! - **Un captcha se le pasa al usuario** ([`hay_captcha`]).
//! - Solo abre direcciones `http(s)` ([`es_esquema_permitido`]); que sean
//!   publicas lo comprueba quien abre (la app, con `pindesk_paginas`).

use crate::instantanea::{Elemento, Instantanea};
use crate::texto::{cortar, hay, plano};

/// Por que una accion necesita el «sí» del usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Riesgo {
    Compra,
    Sesion,
    Cuenta,
    Mensaje,
    Borrar,
    Descarga,
    Datos,
}

impl Riesgo {
    /// En palabras, para la pregunta («Es para …»).
    pub fn en_palabras(self) -> &'static str {
        match self {
            Riesgo::Compra => "comprar o pagar",
            Riesgo::Sesion => "iniciar sesión",
            Riesgo::Cuenta => "crear una cuenta o registrarte",
            Riesgo::Mensaje => "mandar o publicar algo",
            Riesgo::Borrar => "borrar algo",
            Riesgo::Descarga => "descargar un archivo",
            Riesgo::Datos => "mandar tus datos en un formulario",
        }
    }
}

fn contiene(t: &str, trozos: &[&str]) -> bool {
    trozos.iter().any(|x| t.contains(x))
}

/// Lo que nunca se escribe, por su nombre (trozos sueltos y palabras).
const PROHIBIDO_TROZOS: &[&str] = &[
    "contrasena",
    "password",
    "passwd",
    "passcode",
    "numero de tarjeta",
    "numero de la tarjeta",
    "card number",
    "cardnumber",
    "cc-num",
    "ccnum",
    "credit card",
    "creditcard",
    "tarjeta de credito",
    "caducidad",
    "fecha de vencimiento",
    "expiry",
    "expiration",
    "exp-date",
    "expdate",
    "routing number",
    "titular de la tarjeta",
    "cardholder",
    "card holder",
    "name on card",
    "security code",
    "codigo de seguridad",
    "social security",
    "seguridad social",
    "one-time-code",
];
const PROHIBIDO_PALABRAS: &[&str] = &[
    "pwd", "pin", "cvv", "cvv2", "cvc", "cvc2", "cv2", "csc", "iban", "swift", "bic", "ssn", "otp",
];

/// **Un campo en el que el agente no escribe**: contraseña o pago, segun la
/// pagina o por su nombre.
pub fn es_campo_prohibido(e: &Elemento) -> bool {
    if e.sensible
        || e.tipo
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("password"))
    {
        return true;
    }
    let ac = e.autocompletar.as_deref().unwrap_or("").to_lowercase();
    if ac.starts_with("cc-")
        || ac.contains(" cc-")
        || ac.contains("password")
        || ac.contains("one-time-code")
    {
        return true;
    }
    let t = plano(&format!(
        "{} {}",
        e.nombre,
        e.campo.as_deref().unwrap_or("")
    ));
    contiene(&t, PROHIBIDO_TROZOS) || hay(&t, PROHIBIDO_PALABRAS)
}

fn luhn(cifras: &[u32]) -> bool {
    let mut suma = 0;
    for (i, d) in cifras.iter().rev().enumerate() {
        let mut d = *d;
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        suma += d;
    }
    suma % 10 == 0
}

/// **Un texto que parece un dato de pago**: un numero de tarjeta (13 a 19
/// cifras que pasan Luhn) o un IBAN.
pub fn es_dato_de_pago(texto: &str) -> bool {
    let t = texto.trim();
    let cifras: Vec<u32> = t.chars().filter_map(|c| c.to_digit(10)).collect();
    if (13..=19).contains(&cifras.len())
        && t.chars()
            .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
        && luhn(&cifras)
    {
        return true;
    }
    let c: String = t
        .chars()
        .filter(|c| *c != ' ')
        .collect::<String>()
        .to_uppercase();
    let b = c.as_bytes();
    // IBAN: dos letras, dos cifras y de 11 a 30 letras o cifras.
    (15..=34).contains(&b.len())
        && b[0].is_ascii_uppercase()
        && b[1].is_ascii_uppercase()
        && b[2].is_ascii_digit()
        && b[3].is_ascii_digit()
        && b[4..].iter().all(u8::is_ascii_alphanumeric)
}

const COMPRA: &[&str] = &[
    "comprar",
    "compra ya",
    "compralo",
    "realizar pedido",
    "realizar el pedido",
    "tramitar pedido",
    "tramitar el pedido",
    "finalizar compra",
    "finalizar la compra",
    "finalizar pedido",
    "finalizar el pedido",
    "confirmar compra",
    "confirmar la compra",
    "confirmar pedido",
    "confirmar el pedido",
    "pagar",
    "pago seguro",
    "ir a pagar",
    "proceder al pago",
    "suscrib*",
    "reservar ahora",
    "alquilar",
    "buy",
    "purchase",
    "checkout",
    "check out",
    "place order",
    "place your order",
    "pay",
    "pay now",
    "proceed to checkout",
    "proceed to payment",
    "subscribe",
    "book now",
    "rent now",
];
const SESION: &[&str] = &[
    "iniciar sesion",
    "inicia sesion",
    "identificate",
    "acceder",
    "entrar",
    "log in",
    "login",
    "sign in",
    "signin",
];
const CUENTA: &[&str] = &[
    "registr*",
    "crear cuenta",
    "crear una cuenta",
    "crea tu cuenta",
    "darse de alta",
    "sign up",
    "signup",
    "create account",
    "create an account",
    "join now",
];
const MENSAJE: &[&str] = &[
    "enviar",
    "envialo",
    "mandar",
    "publicar",
    "comentar",
    "responder",
    "compartir",
    "tuitear",
    "send",
    "post",
    "publish",
    "comment",
    "reply",
    "share",
    "tweet",
];
const BORRAR: &[&str] = &[
    "borrar",
    "eliminar",
    "darse de baja",
    "cancelar cuenta",
    "cancelar la cuenta",
    "cancelar mi cuenta",
    "cancelar suscripcion",
    "cancelar la suscripcion",
    "cancelar mi suscripcion",
    "cancelar pedido",
    "cancelar el pedido",
    "cancelar mi pedido",
    "delete",
    "remove account",
    "unsubscribe",
];
const DESCARGA: &[&str] = &["descarga*", "download*", "instalar", "install"];
const EXTENSIONES: &[&str] = &[
    "apk", "exe", "msi", "dmg", "pkg", "zip", "rar", "7z", "tar", "gz", "bin", "bat", "sh", "iso",
    "deb", "rpm", "xapk", "apks",
];
const SOLO_VER: &[&str] = &[
    "ver",
    "mirar",
    "view",
    "see",
    "opciones",
    "options",
    "mas informacion",
    "more info",
];
const PERSONAL_TROZOS: &[&str] = &[
    "e-mail",
    "email",
    "correo",
    "telefono",
    "movil",
    "phone",
    "mobile",
    "nombre",
    "apellido",
    "name",
    "surname",
    "direccion",
    "address",
    "street",
    "calle",
    "codigo postal",
    "postal",
    "zip",
    "ciudad",
    "city",
    "pasaporte",
    "passport",
    "nacimiento",
    "birth",
    "edad",
    "empresa",
    "company",
    "mensaje",
    "message",
    "comentario",
    "comment",
];
const PERSONAL_PALABRAS: &[&str] = &["tel", "dni", "nif", "nie", "age"];

/// Si un campo pide un dato personal (por su autocompletar, su tipo o su
/// nombre).
pub fn es_personal(e: &Elemento) -> bool {
    if matches!(
        e.tipo.as_deref().map(str::to_lowercase).as_deref(),
        Some("email" | "tel")
    ) {
        return true;
    }
    let ac = e
        .autocompletar
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if !ac.is_empty() && ac != "off" && ac != "on" {
        return true;
    }
    let t = plano(&format!(
        "{} {}",
        e.nombre,
        e.campo.as_deref().unwrap_or("")
    ));
    e.rol == "texto" || contiene(&t, PERSONAL_TROZOS) || hay(&t, PERSONAL_PALABRAS)
}

/// El archivo al que lleva un enlace, si es de los que se descargan.
fn es_descargable(url: Option<&str>) -> bool {
    let Some(u) = url else { return false };
    let ruta = u.split(['?', '#']).next().unwrap_or("");
    let nombre = ruta.rsplit('/').next().unwrap_or("");
    nombre
        .rsplit_once('.')
        .is_some_and(|(_, ext)| EXTENSIONES.contains(&ext.to_lowercase().as_str()))
}

fn es_solo_ver(n: &str) -> bool {
    hay(n, SOLO_VER)
}

/// **Si pulsar `e` necesita el «sí»**, y por que. Un enlace normal, un
/// filtro o «Añadir al carrito», no. Un boton que envia un formulario cuenta
/// como enviarlo ([`riesgo_de_enviar`]).
pub fn riesgo_de_pulsar(e: &Elemento, pagina: Option<&Instantanea>) -> Option<Riesgo> {
    let n = plano(&e.nombre);
    if e.descarga || es_descargable(e.enlace.as_deref()) {
        return Some(Riesgo::Descarga);
    }
    if e.rol == "enlace" && e.enlace.is_some() {
        // Un enlace solo lleva a otra pagina: se pregunta lo que hace algo.
        return if hay(&n, COMPRA) && !es_solo_ver(&n) {
            Some(Riesgo::Compra)
        } else if hay(&n, BORRAR) {
            Some(Riesgo::Borrar)
        } else if hay(&n, DESCARGA) {
            Some(Riesgo::Descarga)
        } else {
            None
        };
    }
    let por_nombre = if hay(&n, BORRAR) {
        Some(Riesgo::Borrar)
    } else if hay(&n, COMPRA) && !es_solo_ver(&n) {
        Some(Riesgo::Compra)
    } else if hay(&n, CUENTA) {
        Some(Riesgo::Cuenta)
    } else if hay(&n, SESION) {
        Some(Riesgo::Sesion)
    } else if hay(&n, DESCARGA) {
        Some(Riesgo::Descarga)
    } else if hay(&n, MENSAJE) {
        Some(Riesgo::Mensaje)
    } else {
        None
    };
    if por_nombre.is_some() {
        return por_nombre;
    }
    // Un boton de enviar de un formulario: lo que mande ese formulario.
    let tipo = e.tipo.as_deref().map(str::to_lowercase);
    if let (Some(p), Some(_)) = (pagina, e.formulario)
        && e.rol == "boton"
        && matches!(tipo.as_deref(), None | Some("submit" | "image"))
    {
        return riesgo_de_enviar(e.formulario, p);
    }
    None
}

/// **Si enviar el formulario `formulario` necesita el «sí»**: un buscador
/// no; uno con contraseña es iniciar sesion; uno con datos personales o que
/// manda por `post`, si.
pub fn riesgo_de_enviar(formulario: Option<i64>, pagina: &Instantanea) -> Option<Riesgo> {
    let f = pagina.formulario(formulario);
    let campos = formulario.map(|x| pagina.campos_de(x)).unwrap_or_default();
    if campos.iter().any(|c| {
        c.sensible
            || c.tipo
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("password"))
    }) {
        return Some(Riesgo::Sesion);
    }
    if campos.iter().any(|c| es_campo_prohibido(c)) {
        return Some(Riesgo::Compra);
    }
    let personales = campos
        .iter()
        .filter(|c| c.editable() && es_personal(c))
        .count();
    if f.is_some_and(|f| f.busqueda) && personales == 0 {
        return None;
    }
    if personales > 0 || f.is_some_and(|f| f.metodo == "post") {
        return Some(Riesgo::Datos);
    }
    // Un solo campo de texto sin mas (buscar en la tienda): como un buscador.
    None
}

/// **Lo que se va a mandar**, para la pregunta: «Nombre = "Ana"; Contraseña
/// = (lo escribes tú)». Acotado; sin valores de campos sensibles.
pub fn resumen_del_formulario(formulario: Option<i64>, pagina: &Instantanea) -> String {
    let campos = formulario.map(|x| pagina.campos_de(x)).unwrap_or_default();
    if campos.is_empty() {
        return String::new();
    }
    let mut partes: Vec<String> = campos
        .iter()
        .take(10)
        .map(|c| {
            let nombre = if !c.nombre.trim().is_empty() {
                c.nombre.clone()
            } else if let Some(n) = c.campo.as_deref().filter(|n| !n.trim().is_empty()) {
                n.to_string()
            } else {
                format!("campo {}", c.id)
            };
            let valor = if c.sensible || es_campo_prohibido(c) {
                "(lo escribes tú)".to_string()
            } else if c.rol == "casilla" || c.rol == "opcion" {
                if c.marcado == Some(true) { "sí" } else { "no" }.to_string()
            } else {
                match c.valor.as_deref().filter(|v| !v.trim().is_empty()) {
                    None => "(vacío)".to_string(),
                    Some(v) => format!("\"{}\"", cortar(v, 60)),
                }
            };
            format!("{} = {valor}", cortar(&nombre, 40))
        })
        .collect();
    if campos.len() > 10 {
        partes.push("…".into());
    }
    partes.join("; ")
}

const TEXTO_DE_CAPTCHA: &[&str] = &[
    "no soy un robot",
    "i'm not a robot",
    "im not a robot",
    "are you a robot",
    "eres un robot",
    "verify you are human",
    "verify that you are human",
    "verify you are a human",
    "verify that you are a human",
    "verifica que eres humano",
    "verifica que eres un humano",
    "confirma que eres humano",
    "captcha",
    "unusual traffic",
    "trafico inusual",
    "checking if the site connection is secure",
    "checking your browser",
    "comprobando tu navegador",
    "comprobando su navegador",
    "press and hold",
    "press & hold",
    "manten pulsado",
    "attention required",
    "just a moment...",
];

/// **Si la pagina pide demostrar que es una persona**: el agente para y se
/// lo pasa al usuario.
pub fn hay_captcha(p: &Instantanea) -> bool {
    p.captcha
        || contiene(&plano(&p.titulo), TEXTO_DE_CAPTCHA)
        || contiene(&plano(&p.encabezados.join(" ")), TEXTO_DE_CAPTCHA)
        || (p.texto.chars().count() < 1500 && contiene(&plano(&p.texto), TEXTO_DE_CAPTCHA))
}

/// Solo `http://` y `https://`.
pub fn es_esquema_permitido(url: &str) -> bool {
    let u = url.trim().to_lowercase();
    u.starts_with("https://") || u.starts_with("http://")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{TIENDA, campo, de_un_elemento};
    use serde_json::json;

    #[test]
    fn nunca_escribe_contrasenas_ni_datos_de_pago() {
        assert!(es_campo_prohibido(&campo(
            "Clave",
            json!({"t": "password"})
        )));
        assert!(es_campo_prohibido(&campo(
            "Número",
            json!({"ac": "cc-number"})
        )));
        assert!(es_campo_prohibido(&campo("Número de tarjeta", json!({}))));
        assert!(es_campo_prohibido(&campo("CVV", json!({}))));
        assert!(es_campo_prohibido(&campo(
            "Código",
            json!({"nm": "cardNumber"})
        )));
        assert!(es_campo_prohibido(&campo("IBAN", json!({}))));
        assert!(!es_campo_prohibido(&campo(
            "Buscar",
            json!({"t": "search"})
        )));
        assert!(!es_campo_prohibido(&campo("Palabra clave", json!({}))));
        assert!(!es_campo_prohibido(&campo("Nombre", json!({}))));

        assert!(es_dato_de_pago("4111 1111 1111 1111"));
        assert!(es_dato_de_pago("4111-1111-1111-1111"));
        assert!(es_dato_de_pago("ES91 2100 0418 4502 0005 1332"));
        assert!(!es_dato_de_pago("4111 1111 1111 1112"));
        assert!(!es_dato_de_pago("RTX 4070 Super"));
        assert!(!es_dato_de_pago("600123123"));
    }

    #[test]
    fn lo_delicado_se_pregunta_y_lo_normal_no() {
        let p = Instantanea::de_json(TIENDA).unwrap();
        let boton = |n: &str| de_un_elemento(json!({"i": 1, "r": "boton", "n": n}));
        assert_eq!(riesgo_de_pulsar(p.elemento(2).unwrap(), Some(&p)), None);
        assert_eq!(riesgo_de_pulsar(&boton("Añadir al carrito"), None), None);
        assert_eq!(
            riesgo_de_pulsar(&boton("Ver opciones de compra"), None),
            None
        );
        assert_eq!(
            riesgo_de_pulsar(&boton("Comprar ahora"), None),
            Some(Riesgo::Compra)
        );
        assert_eq!(
            riesgo_de_pulsar(&boton("Place your order"), None),
            Some(Riesgo::Compra)
        );
        assert_eq!(
            riesgo_de_pulsar(p.elemento(8).unwrap(), Some(&p)),
            Some(Riesgo::Sesion)
        );
        assert_eq!(
            riesgo_de_pulsar(p.elemento(9).unwrap(), Some(&p)),
            Some(Riesgo::Descarga)
        );
        assert_eq!(
            riesgo_de_pulsar(&boton("Enviar mensaje"), None),
            Some(Riesgo::Mensaje)
        );
        // El boton «Buscar» del buscador de la tienda, no.
        assert_eq!(riesgo_de_pulsar(p.elemento(1).unwrap(), Some(&p)), None);
        assert_eq!(riesgo_de_enviar(Some(0), &p), None);
        assert_eq!(riesgo_de_enviar(Some(1), &p), Some(Riesgo::Sesion));
        // Lo que se manda, sin la contraseña.
        assert_eq!(
            resumen_del_formulario(Some(1), &p),
            "Contraseña = (lo escribes tú); Correo = \"ana@ejemplo.com\""
        );
    }

    #[test]
    fn reconoce_los_captchas() {
        let p = Instantanea::de_json(TIENDA).unwrap();
        assert!(!hay_captcha(&p));
        assert!(hay_captcha(&Instantanea {
            captcha: true,
            ..p.clone()
        }));
        assert!(hay_captcha(&Instantanea {
            titulo: "Just a moment...".into(),
            ..p.clone()
        }));
        assert!(hay_captcha(&Instantanea {
            url: "https://a.com".into(),
            titulo: "Aviso".into(),
            texto: "Confirma que no eres un robot. No soy un robot".into(),
            ..Default::default()
        }));
        assert!(es_esquema_permitido("https://a.com") && !es_esquema_permitido("file:///C:/x"));
    }
}

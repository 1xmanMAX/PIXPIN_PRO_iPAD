//! **La orden de Claude a Jev** (Android `Encargo.kt`; el dueño: «que Claude
//! le dé directamente una orden a Jev, especificando rápido "busca una
//! página así, así y así", y Jev lo hace»).
//!
//! Claude piensa **una vez**: qué buscar, en qué webs, qué datos hay que
//! poner en los formularios (con las fechas relativas ya resueltas con la
//! fecha de hoy), qué cuenta como respuesta y qué condiciones debe cumplir.
//! En Windows esa orden son **los argumentos de `navegar_web`**: el modelo
//! del asistente la escribe al llamarla (las instrucciones de
//! [`INSTRUCCIONES`] van en la descripción de la herramienta) y no hace
//! falta una llamada aparte. Con eso Jev ([`crate::jev`]) hace los pasos de
//! cada página sin volver a preguntarle. Lo que va en `datos` lo escribió
//! Claude (o el usuario): Jev solo elige **dónde** va.

use pindesk_frase::{calendario, fechas};
use serde_json::Value;

use crate::consultas;
use crate::instantanea::dominio_de;
use crate::seguridad;
use crate::texto::cortar;

/// Un dato para un formulario: `clave` («origen»), la etiqueta típica del
/// campo («Origen») y su valor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dato {
    pub clave: String,
    pub etiqueta: String,
    pub valor: String,
}

/// **La orden.**
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Encargo {
    pub objetivo: String,
    /// La búsqueda en internet («vuelos Madrid Barcelona 15 noviembre»).
    pub consulta: String,
    /// Las webs donde mirar, en orden («iberia.com»).
    pub sitios: Vec<String>,
    /// Lo que hay que poner en los formularios.
    pub datos: Vec<Dato>,
    /// Qué cuenta como respuesta.
    pub respuesta: String,
    /// Las condiciones («sale a las 17:40»). Las horas se miran en código.
    pub condiciones: Vec<String>,
    /// La fecha y la hora pedidas, ya resueltas («2026-11-15», «17:40»).
    pub fecha: Option<String>,
    pub hora: Option<String>,
    /// Quién lo hizo: «Claude» o «reglas».
    pub por: String,
    /// Hay que escribir texto libre que no está en `datos` (un mensaje):
    /// entonces conduce Claude.
    pub texto_libre: bool,
}

/// **Lo que se le dice al modelo para que dé la orden** (Android
/// `Encargador.instrucciones`), en la descripción de `navegar_web`.
pub const INSTRUCCIONES: &str = "Tú das la orden una vez; un modelo rápido (Jev) hace los clics eligiendo entre los elementos de cada página. \
Jev no escribe: todo lo que haya que teclear en un formulario va en «datos». \
Rellena: consulta (la búsqueda en internet, corta, en el idioma del usuario); sitios (0-3 dominios donde mejor se hace: la tienda o web que dice el usuario primero; si no dice ninguna, las más conocidas para eso en su país); \
datos (lo que hay que teclear o elegir en los formularios, como «Etiqueta: valor», p. ej. «Origen: Madrid», con las fechas relativas ya calculadas con la fecha de hoy); \
fecha (AAAA-MM-DD) y hora (HH:MM, 24 h) si el usuario las dice (si una hora es ambigua, «a las 5:40» para un vuelo, elige la más probable y pon la otra en condiciones); \
respuesta (qué hay que encontrar para darlo por cumplido) y condiciones (lo que debe cumplir); texto_libre=true solo si hay que escribir algo largo que no cabe en datos. \
Nunca pongas contraseñas, datos de tarjeta ni datos personales que el usuario no dio.";

/// La clave de un dato como nombre de pregunta (solo letras, cifras y «_»).
pub fn clave(k: &str) -> String {
    let c = consultas::palabras(k).join("_");
    let c = if c.is_empty() { "dato".to_string() } else { c };
    cortar(&c, 30)
}

impl Encargo {
    /// En corto, para el registro y para Claude si toma el mando.
    pub fn en_corto(&self) -> String {
        let mut s = format!("Encargo ({}): buscar «{}»", self.por, self.consulta);
        if !self.sitios.is_empty() {
            s.push_str(&format!(" en {}", self.sitios.join(", ")));
        }
        if !self.datos.is_empty() {
            let d: Vec<String> = self
                .datos
                .iter()
                .map(|d| format!("{}={}", d.clave, d.valor))
                .collect();
            s.push_str(&format!("; datos: {}", d.join(", ")));
        }
        if let Some(f) = &self.fecha {
            s.push_str(&format!("; fecha {f}"));
        }
        if let Some(h) = &self.hora {
            s.push_str(&format!("; hora {h}"));
        }
        if !self.respuesta.trim().is_empty() {
            s.push_str(&format!("; respuesta: {}", self.respuesta));
        }
        if !self.condiciones.is_empty() {
            s.push_str(&format!("; condiciones: {}", self.condiciones.join("; ")));
        }
        s
    }

    /// **El encargo de las reglas** (sin la orden del modelo, o si falta
    /// algo): la búsqueda de [`consultas`] y la fecha y la hora del
    /// [`calendario`]. Una hora ambigua va con sus dos lecturas.
    pub fn de_reglas(objetivo: &str, ahora: fechas::Momento) -> Encargo {
        let m = calendario::resolver(objetivo, ahora);
        let (_, sitio) = consultas::partir(objetivo);
        let mut condiciones = Vec::new();
        if let Some(h) = m.hora_texto() {
            let mut c = format!("hora {h}");
            if let Some(o) = m.otra_hora() {
                c.push_str(&format!(" (o {})", calendario::hhmm(o)));
            }
            condiciones.push(c);
        }
        if let Some(d) = m.dia {
            condiciones.push(format!("fecha {}", calendario::fecha_corta(d)));
        }
        Encargo {
            objetivo: objetivo.to_string(),
            consulta: consultas::de(objetivo),
            sitios: sitio.filter(|s| s.contains('.')).into_iter().collect(),
            condiciones,
            fecha: m.fecha_iso(),
            hora: m.hora_texto(),
            por: "reglas".into(),
            ..Default::default()
        }
    }

    /// **Lee la orden del modelo** (los argumentos de `navegar_web`); lo que
    /// falte o no tenga forma, de `reglas`. Ni un dato de pago, lo diga quien
    /// lo diga.
    pub fn leer(objetivo: &str, o: &Value, reglas: &Encargo) -> Encargo {
        let s = |k: &str| {
            o.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        };
        let lista = |k: &str| -> Vec<String> {
            match o.get(k) {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .collect(),
                Some(Value::String(t)) if !t.trim().is_empty() => vec![t.trim().to_string()],
                _ => Vec::new(),
            }
        };
        let mut datos = Vec::new();
        if let Some(Value::Array(a)) = o.get("datos") {
            for x in a {
                let d = match x {
                    Value::Object(m) => {
                        let g = |k: &str| {
                            m.get(k)
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|t| !t.is_empty())
                                .map(str::to_string)
                        };
                        let etiqueta = g("etiqueta").or_else(|| g("clave"));
                        match (etiqueta, g("valor")) {
                            (Some(e), Some(v)) => {
                                Some((g("clave").unwrap_or_else(|| e.clone()), e, v))
                            }
                            _ => None,
                        }
                    }
                    // «Origen: Madrid» o «origen=Madrid».
                    Value::String(t) => t
                        .split_once(':')
                        .or_else(|| t.split_once('='))
                        .map(|(e, v)| {
                            (
                                e.trim().to_string(),
                                e.trim().to_string(),
                                v.trim().to_string(),
                            )
                        })
                        .filter(|(e, _, v)| !e.is_empty() && !v.is_empty()),
                    _ => None,
                };
                let Some((c, e, v)) = d else { continue };
                if seguridad::es_dato_de_pago(&v) {
                    continue;
                }
                datos.push(Dato {
                    clave: cortar(&clave(&c), 30),
                    etiqueta: cortar(&e, 60),
                    valor: cortar(&v, 120),
                });
                if datos.len() >= 8 {
                    break;
                }
            }
        }
        let mut sitios: Vec<String> = Vec::new();
        for x in lista("sitios") {
            let d = dominio_de(&if x.contains("://") {
                x.clone()
            } else {
                format!("https://{x}")
            });
            if d.contains('.') && !sitios.contains(&d) {
                sitios.push(d);
            }
        }
        sitios.truncate(3);
        let fecha = s("fecha")
            .filter(|f| es_iso(f))
            .or_else(|| reglas.fecha.clone());
        let hora = s("hora")
            .and_then(|h| hhmm_de(&h))
            .or_else(|| reglas.hora.clone());
        Encargo {
            objetivo: objetivo.to_string(),
            consulta: s("consulta")
                .map(|c| cortar(&c, 120))
                .unwrap_or_else(|| reglas.consulta.clone()),
            sitios,
            datos,
            respuesta: cortar(&s("respuesta").unwrap_or_default(), 200),
            condiciones: lista("condiciones")
                .iter()
                .take(6)
                .map(|c| cortar(c, 120))
                .collect(),
            fecha,
            hora,
            por: "Claude".into(),
            texto_libre: o.get("texto_libre").and_then(Value::as_bool) == Some(true),
        }
    }
}

fn es_iso(f: &str) -> bool {
    let b = f.as_bytes();
    b.len() == 10
        && f.starts_with("20")
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// «5:40» → «05:40»; lo que no tiene forma, `None`.
fn hhmm_de(h: &str) -> Option<String> {
    let (a, b) = h.split_once(':')?;
    let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
    (a < 24 && b < 60 && h.len() <= 5).then(|| calendario::hhmm(a * 60 + b))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn ahora() -> fechas::Momento {
        fechas::Momento {
            dia: fechas::dias_de(2026, 11, 14),
            minuto: 10 * 60 + 32,
        }
    }

    #[test]
    fn sin_la_orden_van_las_reglas_con_la_fecha_resuelta() {
        let e = Encargo::de_reglas(
            "busca un vuelo de Madrid a Barcelona para mañana a las 5:40",
            ahora(),
        );
        assert_eq!(e.por, "reglas");
        assert_eq!(e.fecha.as_deref(), Some("2026-11-15"));
        assert_eq!(e.hora.as_deref(), Some("05:40"));
        assert!(
            e.condiciones.iter().any(|c| c.contains("05:40 (o 17:40)")),
            "{:?}",
            e.condiciones
        );
    }

    #[test]
    fn lo_que_da_el_modelo_se_limpia() {
        let reglas = Encargo::de_reglas("busca un vuelo para mañana a las 5:40", ahora());
        let o = json!({"consulta": "x", "datos": [
            {"clave": "tarjeta", "valor": "4111 1111 1111 1111"},
            {"clave": "origen", "etiqueta": "Origen", "valor": "Madrid"},
            "Fecha de ida: 15/11/2026"
        ], "hora": "5:40", "fecha": "mañana", "sitios": ["https://www.iberia.com/es", "iberia.com"]});
        let l = Encargo::leer("x", &o, &reglas);
        // Caso negativo: el numero de tarjeta no entra.
        assert_eq!(
            l.datos.iter().map(|d| d.clave.as_str()).collect::<Vec<_>>(),
            vec!["origen", "fecha_ida"]
        );
        assert_eq!(l.hora.as_deref(), Some("05:40"));
        assert_eq!(l.fecha.as_deref(), Some("2026-11-15"), "la de las reglas");
        assert_eq!(l.sitios, vec!["iberia.com"]);
        assert_eq!(clave("Origen"), "origen");
        assert!(
            l.en_corto()
                .starts_with("Encargo (Claude): buscar «x» en iberia.com; datos: origen=Madrid")
        );
    }
}

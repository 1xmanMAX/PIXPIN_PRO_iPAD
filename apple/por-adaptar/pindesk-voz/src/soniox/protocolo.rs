//! **Lo que se habla con Soniox en tiempo real** (Android
//! `ProtocoloSoniox.kt`; la API de WebSocket de Soniox): la clave en
//! `Authorization: Bearer`. Lo primero, un JSON con la configuracion
//! ([`configuracion`]); despues el audio en marcos binarios (PCM 16 bits,
//! 16 kHz, mono, **a su ritmo**: Soniox pide tiempo real);
//! `{"type":"finalize"}` hace definitivo lo oido (llega el trozo `<fin>`); un
//! marco de texto vacio acaba (llega `"finished": true` y cierra). Cada
//! respuesta trae `tokens` (`text`, `start_ms`, `end_ms`, `confidence`,
//! `is_final`, `language`); `<end>` es su fin de frase. Un error:
//! `error_type`, `error_code`, `error_message`, y cierra. Puro.

use serde_json::{Value, json};

/// El servidor y la ruta del WebSocket.
pub const SERVIDOR: &str = "stt-rt.soniox.com";
pub const RUTA: &str = "/transcribe-websocket";
pub const MODELO: &str = "stt-rt-v6";
pub const FIN_DE_FRASE: &str = "<end>";
pub const FINALIZADO: &str = "<fin>";
/// Lo mas que espera tras la voz para decir fin de frase (500 a 3000 ms).
pub const ESPERA_FIN_DE_FRASE_MS: u32 = 1_000;
pub const MAX_TERMINOS: usize = 300;
pub const MAX_TEXTO: usize = 2_000;
pub const FINALIZAR: &str = r#"{"type":"finalize"}"#;
/// Donde se saca la clave.
pub const PAGINA_DE_CLAVES: &str = "console.soniox.com";

/// Lo que se le da a cada sesion.
#[derive(Debug, Clone, PartialEq)]
pub struct Opciones {
    /// Los idiomas que se esperan, el primero el principal («es», «en»).
    pub idiomas: Vec<String>,
    /// Los nombres y terminos que pueden salir («DeepSeek», «Civil 3D»).
    pub terminos: Vec<String>,
    /// Lo de alrededor, en texto libre (la pantalla, lo dicho hace poco).
    pub texto: String,
    /// Que el proveedor diga cuando acaba una frase.
    pub fin_de_frase: bool,
    pub hz: u32,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones {
            idiomas: vec!["es".into(), "en".into()],
            terminos: Vec::new(),
            texto: String::new(),
            fin_de_frase: true,
            hz: 16_000,
        }
    }
}

/// Un trozo de texto (una palabra o parte de una), con sus tiempos en el
/// audio de la sesion (-1: no vino).
#[derive(Debug, Clone, PartialEq)]
pub struct Trozo {
    pub texto: String,
    pub desde_ms: i64,
    pub hasta_ms: i64,
    pub confianza: Option<f64>,
    pub definitivo: bool,
    pub idioma: Option<String>,
}

/// **La configuracion** (el primer mensaje). `clave` va tambien aqui
/// mientras Soniox lo admita (la de verdad, la cabecera): este texto
/// **nunca** se apunta.
pub fn configuracion(o: &Opciones, modelo: &str, clave: Option<&str>) -> String {
    let mut c = serde_json::Map::new();
    if let Some(k) = clave {
        c.insert("api_key".into(), json!(k));
    }
    c.insert("model".into(), json!(modelo));
    c.insert("audio_format".into(), json!("pcm_s16le"));
    c.insert("sample_rate".into(), json!(o.hz));
    c.insert("num_channels".into(), json!(1));
    let mut idiomas: Vec<&str> = Vec::new();
    for i in &o.idiomas {
        if !idiomas.contains(&i.as_str()) {
            idiomas.push(i);
        }
    }
    if !idiomas.is_empty() {
        c.insert("language_hints".into(), json!(idiomas));
    }
    c.insert(
        "enable_language_identification".into(),
        json!(idiomas.len() > 1),
    );
    if o.fin_de_frase {
        c.insert("enable_endpoint_detection".into(), json!(true));
        c.insert(
            "max_endpoint_delay_ms".into(),
            json!(ESPERA_FIN_DE_FRASE_MS),
        );
    }
    let mut vistos = std::collections::HashSet::new();
    let terminos: Vec<&str> = o
        .terminos
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty() && vistos.insert(t.to_lowercase()))
        .take(MAX_TERMINOS)
        .collect();
    let texto: String = o.texto.trim().chars().take(MAX_TEXTO).collect();
    let mut contexto = serde_json::Map::new();
    contexto.insert(
        "general".into(),
        json!([
            {"key": "domain", "value": "Asistente de voz de una app de productividad: documentos, planos de ingeniería civil, chats e IA"},
            {"key": "languages", "value": "Spanish and English mixed in the same sentence"}
        ]),
    );
    if !texto.is_empty() {
        contexto.insert("text".into(), json!(texto));
    }
    if !terminos.is_empty() {
        contexto.insert("terms".into(), json!(terminos));
    }
    c.insert("context".into(), Value::Object(contexto));
    Value::Object(c).to_string()
}

/// Un error de Soniox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorSoniox {
    pub tipo: String,
    pub codigo: Option<u32>,
    pub mensaje: String,
}

impl ErrorSoniox {
    /// Sin clave buena o sin cupo: no merece la pena volver a probar.
    pub fn definitivo(&self) -> bool {
        matches!(self.codigo, Some(401..=403))
            || matches!(
                self.tipo.as_str(),
                "unauthenticated" | "permission_denied" | "payment_required" | "invalid_api_key"
            )
    }
}

/// Lo que trae una respuesta.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Respuesta {
    /// Sin los trozos especiales (`<end>`, `<fin>`).
    pub trozos: Vec<Trozo>,
    pub fin_de_frase: bool,
    pub finalizado: bool,
    pub acabada: bool,
    pub error: Option<ErrorSoniox>,
}

/// **Lee una respuesta** (nunca falla: lo que no se entiende, un error).
pub fn leer(t: &str) -> Respuesta {
    let Ok(o) = serde_json::from_str::<Value>(t) else {
        return Respuesta {
            error: Some(ErrorSoniox {
                tipo: "respuesta_no_valida".into(),
                codigo: None,
                mensaje: String::new(),
            }),
            ..Default::default()
        };
    };
    let tipo = o.get("error_type").and_then(Value::as_str);
    let codigo = o
        .get("error_code")
        .and_then(Value::as_u64)
        .map(|c| c as u32);
    if tipo.is_some() || codigo.is_some() {
        let mensaje: String = o
            .get("error_message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .take(200)
            .collect();
        return Respuesta {
            error: Some(ErrorSoniox {
                tipo: tipo.unwrap_or("error").to_string(),
                codigo,
                mensaje,
            }),
            ..Default::default()
        };
    }
    let mut r = Respuesta {
        acabada: o.get("finished").and_then(Value::as_bool) == Some(true),
        ..Default::default()
    };
    for k in o
        .get("tokens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(texto) = k.get("text").and_then(Value::as_str) else {
            continue;
        };
        match texto {
            FIN_DE_FRASE => r.fin_de_frase = true,
            FINALIZADO => r.finalizado = true,
            _ => r.trozos.push(Trozo {
                texto: texto.to_string(),
                desde_ms: k.get("start_ms").and_then(Value::as_i64).unwrap_or(-1),
                hasta_ms: k.get("end_ms").and_then(Value::as_i64).unwrap_or(-1),
                confianza: k.get("confidence").and_then(Value::as_f64),
                definitivo: k.get("is_final").and_then(Value::as_bool) == Some(true),
                idioma: k
                    .get("language")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            }),
        }
    }
    r
}

/// **El texto de unos trozos** (Soniox ya pone los espacios dentro de cada
/// trozo).
pub fn texto(trozos: &[Trozo]) -> String {
    let junto: String = trozos.iter().map(|t| t.texto.as_str()).collect();
    junto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El PCM en bytes, como lo pide (16 bits con signo, el byte bajo primero).
pub fn bytes(pcm: &[i16]) -> Vec<u8> {
    pcm.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// **La linea sin la clave** (aunque Soniox la repita en un error): lo que
/// va al registro.
pub fn tapar(linea: &str, clave: &str) -> String {
    let k = clave.trim();
    if k.is_empty() {
        linea.to_string()
    } else {
        linea.replace(k, "***")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_configuracion_lleva_el_modelo_el_audio_los_idiomas_y_el_vocabulario() {
        let o = Opciones {
            terminos: vec![
                "DeepSeek".into(),
                "Civil 3D".into(),
                "deepseek".into(),
                " ".into(),
            ],
            texto: "Plano de la obra".into(),
            ..Default::default()
        };
        let c = configuracion(&o, MODELO, None);
        assert!(c.contains(r#""model":"stt-rt-v6""#), "{c}");
        assert!(c.contains(r#""audio_format":"pcm_s16le""#));
        assert!(c.contains(r#""sample_rate":16000"#));
        assert!(c.contains(r#""num_channels":1"#));
        assert!(c.contains(r#""language_hints":["es","en"]"#));
        assert!(c.contains(r#""enable_language_identification":true"#));
        assert!(c.contains(r#""enable_endpoint_detection":true"#));
        assert!(c.contains(r#""terms":["DeepSeek","Civil 3D"]"#));
        assert!(c.contains(r#""text":"Plano de la obra""#));
        assert!(!c.contains("api_key"));
        assert!(configuracion(&o, MODELO, Some("k")).contains(r#""api_key":"k""#));
    }

    #[test]
    fn las_respuestas_de_soniox() {
        let r = leer(
            r#"{"tokens":[{"text":"Hola","start_ms":0,"end_ms":200,"confidence":0.9,"is_final":true},{"text":" qué","is_final":false},{"text":"<end>","is_final":true}]}"#,
        );
        assert_eq!(r.trozos.iter().filter(|t| t.definitivo).count(), 1);
        assert!(r.fin_de_frase);
        assert!(!r.finalizado);
        assert_eq!(texto(&r.trozos), "Hola qué");
        assert_eq!(r.trozos[1].desde_ms, -1);
        let e = leer(
            r#"{"tokens":[],"error_type":"unauthenticated","error_code":401,"error_message":"bad key"}"#,
        );
        assert!(e.error.unwrap().definitivo());
        let red = leer(r#"{"error_type":"internal","error_code":503}"#);
        assert!(!red.error.unwrap().definitivo());
        assert!(leer(r#"{"tokens":[{"text":"<fin>"}],"finished":true}"#).finalizado);
        assert!(leer(r#"{"tokens":[],"finished":true}"#).acabada);
        assert!(leer("no es json").error.is_some());
        assert_eq!(bytes(&[0x1234]), [0x34, 0x12]);
    }

    #[test]
    fn la_clave_nunca_va_al_registro() {
        let k = "sx-clave-de-mentira-123456";
        assert_eq!(
            tapar(&format!("Soniox: error: la clave {k} no vale"), k),
            "Soniox: error: la clave *** no vale"
        );
        assert_eq!(tapar("nada", ""), "nada");
    }
}

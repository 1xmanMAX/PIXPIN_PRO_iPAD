//! **Lo que dice el servidor**, ya comprobado: el catalogo, la licencia, la
//! cuenta y el cupo del asistente (`servidor/pindesk/src/servidor.mjs`). Las
//! fechas van en **milisegundos** desde 1970, como en el servidor.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::funciones::Estado;

/// Una funcion del catalogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ficha {
    pub estado: Estado,
    /// El nombre que le puso el panel («Chats y proyectos»), si tiene.
    pub nombre: Option<String>,
    /// Un cambio programado: a que estado y desde cuando (ms).
    pub proximo: Option<(Estado, i64)>,
    /// El aviso del panel («Desde el 14 sera parte de Pro»).
    pub aviso: Option<String>,
}

/// **El catalogo de funciones** (`{"tipo": "catalogo", ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Catalogo {
    pub revision: i64,
    pub emitido: i64,
    pub funciones: BTreeMap<String, Ficha>,
}

impl Catalogo {
    /// De un documento ya comprobado. `None` si no es un catalogo.
    pub fn de(v: &Value) -> Option<Catalogo> {
        if v.get("tipo")?.as_str()? != "catalogo" {
            return None;
        }
        let mut funciones = BTreeMap::new();
        for (id, f) in v.get("funciones")?.as_object()? {
            // Un estado que esta version no conoce: como si no estuviera.
            let Some(estado) = f
                .get("estado")
                .and_then(Value::as_str)
                .and_then(Estado::de_texto)
            else {
                continue;
            };
            let proximo = f.get("proximo").and_then(|p| {
                Some((
                    Estado::de_texto(p.get("estado")?.as_str()?)?,
                    p.get("desde")?.as_i64()?,
                ))
            });
            funciones.insert(
                id.clone(),
                Ficha {
                    estado,
                    nombre: texto(f, "nombre"),
                    proximo,
                    aviso: texto(f, "aviso"),
                },
            );
        }
        Some(Catalogo {
            revision: v.get("revision").and_then(Value::as_i64).unwrap_or(1),
            emitido: v.get("emitido").and_then(Value::as_i64).unwrap_or(0),
            funciones,
        })
    }
}

fn texto(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// **El plan** de la licencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Gratis,
    /// Los 30 dias de Pro de cada cuenta nueva.
    Prueba,
    Pro,
}

impl Plan {
    pub fn de_texto(s: &str) -> Plan {
        match s {
            "pro" => Plan::Pro,
            "prueba" => Plan::Prueba,
            _ => Plan::Gratis,
        }
    }
    pub fn con_pro(self) -> bool {
        matches!(self, Plan::Pro | Plan::Prueba)
    }
}

/// **La licencia de una cuenta** (`{"tipo": "licencia", ...}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Licencia {
    pub uid: String,
    pub cuenta: String,
    pub nombre: Option<String>,
    pub plan: Plan,
    /// Hasta cuando dura el plan (ms); `None` en gratis.
    pub hasta: Option<i64>,
    /// Funciones regaladas a esta persona.
    pub regaladas: Vec<String>,
    /// **Funciones quitadas a esta persona** desde el panel (Android
    /// v0.192.0): no las ve aunque sean gratis o Pro para los demas.
    pub quitadas: Vec<String>,
    pub bloqueada: bool,
    pub emitida: i64,
    /// Pasada esta fecha (ms) la app no se fia y pide otra; sin red, vuelve
    /// a gratis (lo del usuario no se toca).
    pub vence: i64,
}

impl Licencia {
    pub fn de(v: &Value) -> Option<Licencia> {
        if v.get("tipo")?.as_str()? != "licencia" {
            return None;
        }
        Some(Licencia {
            uid: texto(v, "uid").unwrap_or_default(),
            cuenta: texto(v, "cuenta").unwrap_or_default(),
            nombre: texto(v, "nombre"),
            plan: Plan::de_texto(v.get("plan").and_then(Value::as_str).unwrap_or("")),
            hasta: v.get("hasta").and_then(Value::as_i64),
            regaladas: v
                .get("regaladas")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            quitadas: v
                .get("quitadas")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            bloqueada: v.get("bloqueada").and_then(Value::as_bool).unwrap_or(false),
            emitida: v.get("emitida").and_then(Value::as_i64).unwrap_or(0),
            vence: v.get("vence").and_then(Value::as_i64).unwrap_or(0),
        })
    }

    /// Si vale ahora (no vencio ni esta bloqueada).
    pub fn vigente(&self, ahora_ms: i64) -> bool {
        self.vence > ahora_ms && !self.bloqueada
    }

    /// Los dias que quedan de su plan (redondeado hacia abajo).
    pub fn dias_que_quedan(&self, ahora_ms: i64) -> Option<i64> {
        self.hasta.map(|h| ((h - ahora_ms) / 86_400_000).max(0))
    }
}

/// Quien entro (`cuenta` de `/v1/entrar` y `/v1/estado`; no va firmado: solo
/// se ensena).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cuenta {
    pub email: String,
    #[serde(default)]
    pub nombre: Option<String>,
    #[serde(default)]
    pub foto: Option<String>,
}

/// **El cupo del asistente de hoy** (`cupo` de `/v1/estado`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cupo {
    pub total: i64,
    pub usado: i64,
    pub quedan: i64,
}

/// **Lo que contestan `/v1/entrar` y `/v1/estado`**: la sesion (nueva o
/// renovada), la cuenta, y la licencia y el catalogo en su forma FIRMADA
/// (se comprueban y se guardan tal cual).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Respuesta {
    pub sesion: Option<String>,
    pub cuenta: Option<Cuenta>,
    pub licencia: Option<Value>,
    pub catalogo: Option<Value>,
    pub cupo: Option<Cupo>,
    /// Si la cuenta es nueva (sus 30 dias de prueba empiezan ahora).
    pub nueva: bool,
}

impl Respuesta {
    pub fn de(cuerpo: &[u8]) -> Result<Respuesta, String> {
        let v: Value =
            serde_json::from_slice(cuerpo).map_err(|e| format!("respuesta no valida: {e}"))?;
        let cuenta = v
            .get("cuenta")
            .and_then(|c| serde_json::from_value::<Cuenta>(c.clone()).ok())
            .filter(|c| !c.email.is_empty());
        Ok(Respuesta {
            sesion: texto(&v, "sesion"),
            cuenta,
            licencia: v.get("licencia").filter(|x| x.is_object()).cloned(),
            catalogo: v.get("catalogo").filter(|x| x.is_object()).cloned(),
            cupo: v
                .get("cupo")
                .and_then(|c| serde_json::from_value(c.clone()).ok()),
            nueva: v.get("nueva").and_then(Value::as_bool).unwrap_or(false),
        })
    }
}

/// El `error` de un cuerpo de error del servidor (`{"error": "..."}`, o el
/// de Anthropic en `/v1/messages`: `{"error": {"message": "..."}}`).
pub fn error_de(cuerpo: &str) -> Option<String> {
    let v: Value = serde_json::from_str(cuerpo).ok()?;
    v.get("error")
        .and_then(|e| e.as_str().or_else(|| e.get("message")?.as_str()))
        .map(str::to_string)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_catalogo_con_un_estado_raro_lo_salta() {
        let v = serde_json::json!({"tipo": "catalogo", "funciones": {
            "a": {"estado": "gratis"}, "b": {"estado": "teletransporte"},
            "c": {"estado": "pro", "proximo": {"estado": "gratis", "desde": 5}, "nombre": "", "aviso": "x"}}});
        let c = Catalogo::de(&v).unwrap();
        assert_eq!(c.funciones.len(), 2);
        assert_eq!(c.funciones["c"].proximo, Some((Estado::Gratis, 5)));
        assert_eq!(c.funciones["c"].nombre, None);
        assert_eq!(c.funciones["c"].aviso.as_deref(), Some("x"));
        assert!(Catalogo::de(&serde_json::json!({"tipo": "licencia"})).is_none());
    }

    #[test]
    fn la_licencia_vigente_y_sus_dias() {
        let v = serde_json::json!({"tipo": "licencia", "plan": "prueba", "hasta": 10 * 86_400_000_i64 + 5,
            "vence": 100, "regaladas": ["chats"], "quitadas": ["sincronizar"], "bloqueada": false});
        let l = Licencia::de(&v).unwrap();
        assert!(l.plan.con_pro());
        assert!(l.vigente(99));
        assert!(!l.vigente(100));
        assert_eq!(l.dias_que_quedan(0), Some(10));
        assert_eq!(l.regaladas, ["chats"]);
        assert_eq!(l.quitadas, ["sincronizar"]);
        assert_eq!(Plan::de_texto("raro"), Plan::Gratis);
    }

    #[test]
    fn los_errores_del_servidor_y_de_anthropic() {
        assert_eq!(
            error_de(r#"{"error":"token_no_valido"}"#).as_deref(),
            Some("token_no_valido")
        );
        assert_eq!(
            error_de(r#"{"type":"error","error":{"type":"rate_limit_error","message":"cupo_de_hoy_agotado"}}"#)
                .as_deref(),
            Some("cupo_de_hoy_agotado")
        );
        assert_eq!(error_de("<html>"), None);
    }
}

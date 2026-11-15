//! **Un Excel, Word, PowerPoint o PDF de verdad, hecho en la nube**
//! (12-nov-2026, puerto de `ia/DocumentoDeLaNube.kt` de Android v0.206,
//! commits fe3a42a8 y 08e8f837). El usuario: «hazme un Excel con el
//! presupuesto», «un PowerPoint de la clase». Lo hace Claude con sus skills
//! de documentos en el servidor de PinDesk (`servidor/pindesk/src/
//! documentos.mjs`): la app no tiene ni la clave ni los archivos de
//! Anthropic, solo un trabajo.
//!
//! El protocolo (el mismo que Android):
//!
//! 1. `POST /v1/documento {tipos, pedido, contexto?, nombre?}` → 202 `{id}`
//!    (32 hex). Gasta 3 del cupo del asistente; el servidor lo devuelve si
//!    falla.
//! 2. `GET /v1/documento/<id>` cada [`CADA`] hasta `estado: listo` (con los
//!    archivos en base64) o `error`. Un corte de red no tira el trabajo: el
//!    servidor sigue y se vuelve a preguntar.
//! 3. `DELETE /v1/documento/<id>` al recogerlos.
//!
//! **Si el servidor no puede** (sin cuenta, sin red, la funcion cerrada, sin
//! cupo), el resultado se lo dice al modelo para que lo haga con Python en el
//! equipo (`ejecutar_python`): ese es el respaldo ([`Fallo::usar_python`]).
//!
//! Logica pura: la red se le da ([`Red`]); la de verdad, con la sesion de la
//! cuenta, esta en la app (`asistente/artefactos.rs`).

use std::time::Duration;

use serde_json::{Value, json};

/// Lo que puede crear `crear_documento`.
pub const TIPOS: [&str; 4] = ["xlsx", "docx", "pptx", "pdf"];

/// Cada cuanto se pregunta, y cuanto se espera como mucho (el servidor
/// corta antes: 8 vueltas de Claude).
pub const CADA: Duration = Duration::from_secs(4);
pub const TOPE: Duration = Duration::from_secs(9 * 60);

/// Lo mas largo que puede ser el pedido y lo que va de contexto (los del
/// servidor, `validarPedido`).
pub const MAX_PEDIDO: usize = 60_000;
pub const MAX_CONTEXTO: usize = 390_000;

/// Cuantas veces seguidas se aguanta sin red antes de rendirse.
const SIN_RED_SEGUIDAS: usize = 10;

/// Un archivo hecho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archivo {
    pub nombre: String,
    pub tipo: String,
    pub bytes: Vec<u8>,
}

/// Lo que devolvio el servidor: lo que dice quien lo hizo y los archivos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hecho {
    pub texto: String,
    pub archivos: Vec<Archivo>,
}

/// Por que no se pudo, en palabras para el modelo. `usar_python`: que lo
/// intente con Python en el equipo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallo {
    pub mensaje: String,
    pub usar_python: bool,
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.mensaje)
    }
}

fn fallo(m: impl Into<String>, usar_python: bool) -> Fallo {
    Fallo {
        mensaje: m.into(),
        usar_python,
    }
}

/// **La red al servidor de PinDesk**, con la sesion ya puesta: el codigo
/// HTTP y el cuerpo (`None`: sin red). Las rutas empiezan por `/v1/`.
pub trait Red {
    fn post(&self, ruta: &str, cuerpo: &Value) -> Option<(u32, String)>;
    fn get(&self, ruta: &str) -> Option<(u32, String)>;
    fn delete(&self, ruta: &str);
}

/// Lo que pide la app.
pub fn cuerpo(tipos: &[String], pedido: &str, contexto: &str, nombre: Option<&str>) -> Value {
    let mut c = json!({"tipos": tipos, "pedido": pedido});
    if !contexto.trim().is_empty() {
        c["contexto"] = json!(contexto);
    }
    if let Some(n) = nombre {
        c["nombre"] = json!(n);
    }
    c
}

fn mensaje_del_error(cuerpo: Option<&str>) -> Option<String> {
    let v: Value = serde_json::from_str(cuerpo?).ok()?;
    v.pointer("/error/message")
        .or_else(|| v.get("error"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

const CON_PYTHON: &str =
    " Hazlo con ejecutar_python (openpyxl, python-docx, python-pptx o fpdf2 en «paquetes»).";

/// **Lo que se le dice al modelo de un fallo del servidor**. `codigo`
/// `None`: sin red.
pub fn fallo_del_servidor(codigo: Option<u32>, cuerpo: Option<&str>) -> Fallo {
    let m = mensaje_del_error(cuerpo);
    match codigo {
        None => fallo(
            format!("sin conexion con el servidor de PinDesk.{CON_PYTHON}"),
            true,
        ),
        Some(401) => fallo(
            format!("no hay sesion de PinDesk en este equipo (Ajustes → Cuenta).{CON_PYTHON}"),
            true,
        ),
        Some(403) => fallo(
            format!("los documentos en la nube no estan disponibles para esta cuenta.{CON_PYTHON}"),
            true,
        ),
        Some(429) if m.as_deref() == Some("documentos_en_marcha") => fallo(
            "ya hay dos documentos haciendose: espera a que acaben.",
            false,
        ),
        Some(429) => fallo(
            format!("se acabo el cupo de hoy del asistente en la nube.{CON_PYTHON}"),
            true,
        ),
        Some(400) => fallo(
            format!(
                "el servidor no acepto el pedido ({}): revisa «tipo» y «pedido».",
                m.as_deref().unwrap_or("datos no validos")
            ),
            false,
        ),
        Some(c) => fallo(
            format!(
                "el servidor de documentos fallo ({c}{}).{CON_PYTHON}",
                m.map(|m| format!(": {m}")).unwrap_or_default()
            ),
            true,
        ),
    }
}

/// **Lo que contesta el servidor por un trabajo**: `None` mientras sigue;
/// si no, lo hecho (o el fallo).
pub fn leer(json: &str) -> Option<Result<Hecho, Fallo>> {
    let Ok(o) = serde_json::from_str::<Value>(json) else {
        return Some(Err(fallo("respuesta ilegible del servidor", true)));
    };
    match o.get("estado").and_then(Value::as_str) {
        Some("trabajando") => None,
        Some("listo") => {
            let mut archivos = Vec::new();
            for a in o
                .get("archivos")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let Some(bytes) = a
                    .get("b64")
                    .and_then(Value::as_str)
                    .and_then(crate::base64::descodificar)
                else {
                    return Some(Err(fallo("un archivo del servidor no se pudo leer", true)));
                };
                archivos.push(Archivo {
                    nombre: crate::nombre_limpio(
                        a.get("nombre")
                            .and_then(Value::as_str)
                            .unwrap_or("documento"),
                        None,
                    ),
                    tipo: a
                        .get("tipo")
                        .and_then(Value::as_str)
                        .unwrap_or("application/octet-stream")
                        .to_string(),
                    bytes,
                });
            }
            if archivos.is_empty() {
                return Some(Err(fallo("el servidor no devolvio ningun archivo", true)));
            }
            Some(Ok(Hecho {
                texto: o
                    .get("texto")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                archivos,
            }))
        }
        _ => {
            let e = o.get("error").and_then(Value::as_str).unwrap_or("fallo");
            Some(Err(match e {
                "rechazado" => fallo("Claude no quiso hacer este documento.", false),
                "sin_archivos" => fallo(
                    "Claude no guardo ningun archivo: vuelve a pedirlo diciendo exactamente que archivo quieres.",
                    false,
                ),
                "claude_ocupado" => fallo(
                    "Claude esta ocupado ahora mismo. Hazlo con ejecutar_python o vuelve a intentarlo en un minuto.",
                    true,
                ),
                otro => fallo(
                    format!("no se pudo hacer el documento ({otro}).{CON_PYTHON}"),
                    true,
                ),
            }))
        }
    }
}

/// Si es un id de trabajo del servidor (32 hex).
fn id_valido(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// **Pide el documento y espera** a que este (bloquea: nunca desde la
/// ventana). `parar`: el usuario pulso parar; `dormir`: la espera entre
/// preguntas; `reloj`: el tiempo pasado desde que se pidio (las pruebas no
/// esperan). `al_esperar` se llama en cada pregunta con lo que se lleva.
pub fn hacer(
    red: &dyn Red,
    pedido: &Value,
    parar: &dyn Fn() -> bool,
    dormir: &dyn Fn(Duration),
    reloj: &dyn Fn() -> Duration,
    al_esperar: &mut dyn FnMut(Duration),
) -> Result<Hecho, Fallo> {
    let Some((codigo, cuerpo)) = red.post("/v1/documento", pedido) else {
        return Err(fallo_del_servidor(None, None));
    };
    if codigo != 202 && codigo != 200 {
        return Err(fallo_del_servidor(Some(codigo), Some(&cuerpo)));
    }
    let id = serde_json::from_str::<Value>(&cuerpo)
        .ok()
        .and_then(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
        .filter(|id| id_valido(id))
        .ok_or_else(|| fallo("respuesta ilegible del servidor", true))?;
    let ruta = format!("/v1/documento/{id}");
    let inicio = reloj();
    let mut sin_red = 0;
    loop {
        if parar() {
            return Err(fallo("parado por el usuario", false));
        }
        let llevado = reloj().saturating_sub(inicio);
        if llevado > TOPE {
            return Err(fallo(
                "el documento tardo demasiado. Hazlo con ejecutar_python.",
                true,
            ));
        }
        al_esperar(llevado);
        dormir(CADA);
        let Some((codigo, cuerpo)) = red.get(&ruta) else {
            // Un corte de red no tira el trabajo: el servidor sigue.
            sin_red += 1;
            if sin_red > SIN_RED_SEGUIDAS {
                return Err(fallo_del_servidor(None, None));
            }
            continue;
        };
        sin_red = 0;
        if codigo == 404 {
            return Err(fallo(
                "el servidor ya no tiene ese documento (¿se reinicio?): vuelve a pedirlo.",
                false,
            ));
        }
        if codigo != 200 {
            return Err(fallo_del_servidor(Some(codigo), Some(&cuerpo)));
        }
        if let Some(hecho) = leer(&cuerpo) {
            red.delete(&ruta);
            return hecho;
        }
    }
}

/// **Lo que se le cuenta al modelo** de lo que entro al chat: los archivos
/// (con «reemplazado» si ya estaba) y lo que dijo quien lo hizo.
pub fn para_el_modelo(creados: &[(String, usize, bool)], texto: &str, captura: bool) -> String {
    let lista: Vec<String> = creados
        .iter()
        .map(|(n, bytes, reemplazado)| {
            format!(
                "{n} ({} KB{})",
                crate::kb(*bytes),
                if *reemplazado { ", reemplazado" } else { "" }
            )
        })
        .collect();
    let mut s = format!("Creado en el chat: {}.", lista.join(", "));
    let texto = texto.trim();
    if !texto.is_empty() {
        let corto: String = texto.chars().take(1500).collect();
        s.push_str(&format!(" Lo que dice quien lo hizo: {corto}"));
    }
    if captura {
        s.push_str(" Va adjunta la primera hoja: revisala.");
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// Un servidor de mentira: lo que contesta cada GET, por orden.
    struct Falsa {
        post: Option<(u32, String)>,
        gets: RefCell<Vec<Option<(u32, String)>>>,
        borrados: RefCell<Vec<String>>,
        pedido: RefCell<Option<Value>>,
    }

    impl Red for Falsa {
        fn post(&self, ruta: &str, cuerpo: &Value) -> Option<(u32, String)> {
            assert_eq!(ruta, "/v1/documento");
            *self.pedido.borrow_mut() = Some(cuerpo.clone());
            self.post.clone()
        }
        fn get(&self, ruta: &str) -> Option<(u32, String)> {
            assert!(ruta.starts_with("/v1/documento/"));
            let mut g = self.gets.borrow_mut();
            if g.is_empty() {
                Some((200, r#"{"estado":"trabajando"}"#.into()))
            } else {
                g.remove(0)
            }
        }
        fn delete(&self, ruta: &str) {
            self.borrados.borrow_mut().push(ruta.into());
        }
    }

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn falsa(post: Option<(u32, &str)>, gets: Vec<Option<(u32, &str)>>) -> Falsa {
        Falsa {
            post: post.map(|(c, t)| (c, t.to_string())),
            gets: RefCell::new(
                gets.into_iter()
                    .map(|g| g.map(|(c, t)| (c, t.to_string())))
                    .collect(),
            ),
            borrados: RefCell::new(Vec::new()),
            pedido: RefCell::new(None),
        }
    }

    fn correr(red: &Falsa) -> Result<Hecho, Fallo> {
        let t = Cell::new(Duration::ZERO);
        hacer(
            red,
            &cuerpo(
                &["xlsx".into()],
                "un presupuesto",
                "## notas.md\nhola",
                Some("p.xlsx"),
            ),
            &|| false,
            &|d| t.set(t.get() + d),
            &|| t.get(),
            &mut |_| {},
        )
    }

    #[test]
    fn pide_espera_baja_y_borra() {
        let b64 = crate::base64::codificar(b"PK\x03\x04hoja");
        let listo = format!(
            r#"{{"estado":"listo","texto":"Hice el presupuesto.","archivos":[{{"nombre":"../p.xlsx","tipo":"x","b64":"{b64}"}}]}}"#
        );
        let red = falsa(
            Some((202, &format!(r#"{{"id":"{ID}","estado":"trabajando"}}"#))),
            vec![
                Some((200, r#"{"estado":"trabajando"}"#)),
                None, // un corte de red a medias
                Some((200, &listo)),
            ],
        );
        let h = correr(&red).unwrap();
        assert_eq!(h.texto, "Hice el presupuesto.");
        assert_eq!(h.archivos[0].nombre, "p.xlsx", "sin carpetas");
        assert_eq!(h.archivos[0].bytes, b"PK\x03\x04hoja");
        assert_eq!(*red.borrados.borrow(), vec![format!("/v1/documento/{ID}")]);
        let p = red.pedido.borrow().clone().unwrap();
        assert_eq!(p["tipos"], json!(["xlsx"]));
        assert_eq!(p["nombre"], "p.xlsx");
        assert!(p["contexto"].as_str().unwrap().contains("notas.md"));
    }

    #[test]
    fn los_fallos_dicen_si_ir_a_python() {
        let sin_red = falsa(None, vec![]);
        assert!(correr(&sin_red).unwrap_err().usar_python);
        let sin_cupo = falsa(
            Some((429, r#"{"error":{"message":"cupo_de_hoy_agotado"}}"#)),
            vec![],
        );
        let e = correr(&sin_cupo).unwrap_err();
        assert!(e.usar_python && e.mensaje.contains("cupo"));
        let dos = falsa(
            Some((429, r#"{"error":{"message":"documentos_en_marcha"}}"#)),
            vec![],
        );
        assert!(!correr(&dos).unwrap_err().usar_python);
        let rechazado = falsa(
            Some((202, &format!(r#"{{"id":"{ID}"}}"#))),
            vec![Some((200, r#"{"estado":"error","error":"rechazado"}"#))],
        );
        let e = correr(&rechazado).unwrap_err();
        assert!(!e.usar_python && e.mensaje.contains("no quiso"));
        // Un id raro no se usa para nada.
        let raro = falsa(Some((202, r#"{"id":"../../admin"}"#)), vec![]);
        assert!(correr(&raro).is_err());
        let perdido = falsa(
            Some((202, &format!(r#"{{"id":"{ID}"}}"#))),
            vec![Some((404, ""))],
        );
        assert!(
            correr(&perdido)
                .unwrap_err()
                .mensaje
                .contains("ya no tiene")
        );
    }

    #[test]
    fn se_rinde_al_tope_y_al_parar() {
        // Siempre trabajando: el tope de tiempo corta.
        let red = falsa(Some((202, &format!(r#"{{"id":"{ID}"}}"#))), vec![]);
        let e = correr(&red).unwrap_err();
        assert!(e.mensaje.contains("tardo demasiado"));
        let t = Cell::new(Duration::ZERO);
        let parado = hacer(
            &red,
            &json!({}),
            &|| true,
            &|d| t.set(t.get() + d),
            &|| t.get(),
            &mut |_| {},
        );
        assert!(parado.unwrap_err().mensaje.contains("parado"));
    }

    #[test]
    fn lo_que_se_le_cuenta_al_modelo() {
        let s = para_el_modelo(
            &[("a.xlsx".into(), 3000, false), ("b.pdf".into(), 10, true)],
            " Listo ",
            true,
        );
        assert!(s.contains("a.xlsx (3 KB)") && s.contains("b.pdf (1 KB, reemplazado)"));
        assert!(s.contains("Lo que dice quien lo hizo: Listo") && s.contains("primera hoja"));
    }
}

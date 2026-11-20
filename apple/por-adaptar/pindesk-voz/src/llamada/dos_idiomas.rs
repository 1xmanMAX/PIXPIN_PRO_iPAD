//! **Entender ingles y espanol a la vez** en la llamada con IA y en la
//! pildora del agente (Android `asistente/DosIdiomas.kt`, `49ee1085`; el
//! dueno: «cuando el agente escucha, que entienda ingles y espanol al mismo
//! tiempo: unas cosas las digo en ingles y otras en espanol»). Se mezcla en
//! la misma conversacion y hasta en la misma frase («abre el chat de la obra
//! and then send it to Juan»).
//!
//! Lo que hace cada oido del PC con dos idiomas (lo aplica
//! `apps/pindesk/src/llamada_con_ia/oir.rs`):
//!
//! - **El servidor** (lo mejor): `x-pindesk-idiomas: es,en` ([`cabecera_de_la_nube`]);
//!   el servidor no fuerza `language` (Whisper detecta) y pone un ejemplo
//!   mezclado delante de la pista. Un servidor viejo la ignora y sigue en el
//!   primero, como antes.
//! - **Whisper en el PC**: los dos idiomas, cada trozo en el suyo
//!   ([`crate::dos_idiomas`]), adivinando desde un segundo de voz
//!   ([`crate::dos_idiomas::Idiomas::para_frases`]).
//! - **Vosk** (un modelo por idioma): con los dos modelos bajados y sin el
//!   servidor, los dos oyen la frase y vale la del que esta mas seguro
//!   ([`elegir_vosk`]). Vosk no mezcla dentro de una frase: elige uno.
//! - **El de Windows** (SAPI) oye en un idioma: el primero.
//!
//! Se quita en Ajustes › Voz («Entender ingles y espanol a la vez», de
//! fabrica si; `[llamada] dos_idiomas`).

/// Los idiomas con que se oye (codigos de dos letras): `primero` siempre;
/// `segundo` si se entienden dos a la vez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Par {
    pub primero: String,
    pub segundo: Option<String>,
}

impl Par {
    /// Uno solo, como antes.
    pub fn uno(primero: &str) -> Par {
        par(false, primero, "")
    }

    pub fn dos(&self) -> bool {
        self.segundo.is_some()
    }

    pub fn todos(&self) -> Vec<&str> {
        std::iter::once(self.primero.as_str())
            .chain(self.segundo.as_deref())
            .collect()
    }

    /// Lo que se le pide a Whisper en el PC: los dos, cada trozo en el suyo
    /// y adivinando ya en frases cortas.
    pub fn para_whisper(&self) -> crate::dos_idiomas::Idiomas {
        match &self.segundo {
            Some(s) => crate::dos_idiomas::Idiomas::con(
                &self.primero,
                s,
                crate::dos_idiomas::ModoDeIdiomas::CadaUno,
            )
            .para_frases(),
            None => crate::dos_idiomas::Idiomas::uno(&self.primero),
        }
    }
}

/// «es-PE» → «es».
pub fn codigo(idioma: &str) -> String {
    idioma
        .trim()
        .replace('_', "-")
        .split('-')
        .next()
        .unwrap_or("")
        .to_lowercase()
}

fn valido(c: &str) -> bool {
    c.len() == 2 && c.chars().all(|x| x.is_ascii_alphabetic())
}

/// **El par** (puro): `primero` (el del oido); con `activo`, el segundo de
/// Ajustes › Voz (`segundo_elegido`, «Segundo idioma») si es otro, y si no,
/// ingles (o espanol, si el primero es el ingles).
pub fn par(activo: bool, primero: &str, segundo_elegido: &str) -> Par {
    let p = Some(codigo(primero))
        .filter(|c| valido(c))
        .unwrap_or_else(|| "es".into());
    if !activo {
        return Par {
            primero: p,
            segundo: None,
        };
    }
    let s = Some(codigo(segundo_elegido))
        .filter(|c| valido(c) && *c != p)
        .unwrap_or_else(|| if p == "en" { "es" } else { "en" }.into());
    Par {
        primero: p,
        segundo: Some(s),
    }
}

/// El nombre del idioma en espanol («en» → «inglés»), para las
/// instrucciones del modelo (van en espanol).
pub fn nombre(idioma: &str) -> String {
    match codigo(idioma).as_str() {
        "es" => "español".into(),
        "en" => "inglés".into(),
        "pt" => "portugués".into(),
        "fr" => "francés".into(),
        "de" => "alemán".into(),
        "it" => "italiano".into(),
        "ca" => "catalán".into(),
        otro => otro.into(),
    }
}

/// `x-pindesk-idiomas` («es,en»), o `None` con un solo idioma (como antes).
pub fn cabecera_de_la_nube(par: &Par) -> Option<String> {
    par.dos().then(|| par.todos().join(","))
}

// ------------------------------------------------------------ Vosk con dos modelos

/// Lo que saco un Vosk de una frase: el texto y lo seguro que estaba (la
/// media del `conf` de cada palabra; `None`: no lo dijo).
#[derive(Debug, Clone, PartialEq)]
pub struct DeVosk {
    pub texto: String,
    pub seguridad: Option<f64>,
}

/// Lo que tiene que ganar el segundo para quitarle la frase al primero (las
/// seguridades de dos modelos no se comparan finas).
pub const VENTAJA: f64 = 0.12;

/// **Que Vosk vale** (puro): el del primero salvo que no saque nada, o que
/// el del segundo saque algo y este claramente mas seguro ([`VENTAJA`]). Un
/// modelo que oye otro idioma escribe palabras suyas que suenan parecido,
/// pero con menos seguridad; si no se sabe la seguridad, el primero.
pub fn elegir_vosk(primero: DeVosk, segundo: DeVosk) -> DeVosk {
    if segundo.texto.trim().is_empty() {
        return primero;
    }
    if primero.texto.trim().is_empty() {
        return segundo;
    }
    let (Some(sa), Some(sb)) = (primero.seguridad, segundo.seguridad) else {
        return primero;
    };
    if sb >= sa + VENTAJA { segundo } else { primero }
}

/// **Los resultados de Vosk de una frase** (`{"text", "result": [{"conf"}…]}`
/// cada uno, en orden) en uno: los textos juntos y la media de las
/// seguridades de todas sus palabras. Lo que no se entiende, no cuenta.
pub fn leer_vosk(jsons: &[String]) -> DeVosk {
    let mut textos = Vec::new();
    let mut confs = Vec::new();
    for j in jsons {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(j) else {
            continue;
        };
        let t = v.get("text").and_then(|t| t.as_str()).unwrap_or("").trim();
        if t.is_empty() {
            continue;
        }
        textos.push(t.to_string());
        if let Some(r) = v.get("result").and_then(|r| r.as_array()) {
            confs.extend(r.iter().filter_map(|p| p.get("conf")?.as_f64()));
        }
    }
    DeVosk {
        texto: textos.join(" "),
        seguridad: (!confs.is_empty()).then(|| confs.iter().sum::<f64>() / confs.len() as f64),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dv(t: &str, s: Option<f64>) -> DeVosk {
        DeVosk {
            texto: t.into(),
            seguridad: s,
        }
    }

    #[test]
    fn el_par_es_el_primero_y_el_segundo_de_ajustes_o_el_ingles() {
        assert_eq!(par(false, "es-PE", "en"), Par::uno("es"));
        assert_eq!(par(true, "es-PE", "").segundo.as_deref(), Some("en"));
        assert_eq!(par(true, "es", "fr").segundo.as_deref(), Some("fr"));
        // El mismo que el primero no vale: el ingles.
        assert_eq!(par(true, "es", "ES").segundo.as_deref(), Some("en"));
        // Con el ingles primero, el espanol.
        assert_eq!(par(true, "en-US", "").segundo.as_deref(), Some("es"));
        // Un primero raro es el espanol.
        assert_eq!(par(true, "klingon", "").primero, "es");
        assert_eq!(par(true, "es", "en").todos(), vec!["es", "en"]);
    }

    #[test]
    fn la_cabecera_de_la_nube_solo_con_dos() {
        assert_eq!(
            cabecera_de_la_nube(&par(true, "es", "")).as_deref(),
            Some("es,en")
        );
        assert_eq!(cabecera_de_la_nube(&Par::uno("es")), None);
    }

    #[test]
    fn whisper_con_dos_adivina_en_frases_cortas_y_con_uno_no() {
        let w = par(true, "es", "").para_whisper();
        assert_eq!(w.otro.as_deref(), Some("en"));
        assert!(w.adivina_en(1_200));
        assert!(!Par::uno("es").para_whisper().adivina_en(10_000));
    }

    #[test]
    fn el_nombre_va_en_espanol() {
        assert_eq!(nombre("en-US"), "inglés");
        assert_eq!(nombre("es"), "español");
        assert_eq!(nombre("xx"), "xx");
    }

    #[test]
    fn vale_el_vosk_del_primero_salvo_que_el_segundo_este_claramente_mas_seguro() {
        let es = dv("abre mis tareas", Some(0.62));
        let en = dv("open my tasks", Some(0.91));
        assert_eq!(elegir_vosk(es.clone(), en.clone()), en);
        // Por poco, el primero.
        assert_eq!(
            elegir_vosk(dv("hola", Some(0.8)), dv("hello", Some(0.85))).texto,
            "hola"
        );
        // Sin seguridad, el primero.
        assert_eq!(
            elegir_vosk(dv("hola", None), dv("hello", Some(1.0))).texto,
            "hola"
        );
        // Uno vacio: el otro.
        assert_eq!(elegir_vosk(dv("", None), en.clone()), en);
        assert_eq!(elegir_vosk(es.clone(), dv(" ", Some(1.0))), es);
    }

    #[test]
    fn los_trozos_de_vosk_se_juntan_con_la_media_de_sus_palabras() {
        let d = leer_vosk(&[
            r#"{"result":[{"conf":1.0,"word":"open"},{"conf":0.5,"word":"my"}],"text":"open my"}"#
                .into(),
            r#"{"text":""}"#.into(),
            "no es json".into(),
            r#"{"result":[{"conf":0.9,"word":"tasks"}],"text":"tasks"}"#.into(),
        ]);
        assert_eq!(d.texto, "open my tasks");
        assert!((d.seguridad.unwrap() - 0.8).abs() < 1e-9);
        assert_eq!(leer_vosk(&[r#"{"text":"hola"}"#.into()]).seguridad, None);
        assert_eq!(leer_vosk(&[]).texto, "");
    }
}

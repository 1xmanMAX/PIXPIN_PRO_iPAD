//! **La correccion final de lo oido, con el modelo de texto** (Android
//! `agente/CorreccionDeLoOido.kt`, `24ca7223`): cuando una frase trae
//! palabras de poca confianza o que parecen un nombre mal oido, una pasada
//! corta al modelo que ya usa el agente («corrige solo errores de
//! transcripcion, no cambies el sentido») con el vocabulario del usuario y
//! lo de alrededor, con **plazo** ([`PLAZO_MS`]): si tarda, se queda la
//! original; si propone otra frase de verdad ([`aceptable`]), tambien.
//!
//! - **Cuando** ([`sospechosas`]): la confianza del reconocedor es baja
//!   ([`CONFIANZA_BAJA`]) o hay palabras que no son corrientes y suenan
//!   parecido a un termino del usuario sin serlo (las que
//!   `crate::vocabulario` no se atreve a cambiar). Una frase limpia va
//!   directa: sin latencia de mas.
//!
//! Lo de decidir, pedir y aceptar es puro (las pruebas son las de
//! `CorreccionDeLoOidoTest.kt`); el motor lo pone la app.

use crate::fonetico::{palabras, parecido};
use crate::vocabulario::{COMUNES, Termino};

pub const PLAZO_MS: u64 = 900;
pub const CONFIANZA_BAJA: f64 = 0.6;
/// Lo mas que puede cambiar la correccion (palabras cambiadas entre las de
/// la frase).
pub const CAMBIO_MAXIMO: f64 = 0.4;

fn comun(w: &str) -> bool {
    COMUNES.contains(&w)
}

/// **Las palabras sospechosas de `texto`**: todas (las no corrientes) si la
/// `confianza` es baja; si no, las que no son corrientes y se parecen por
/// como suenan a un termino (sin serlo ni ser una forma suya ya conocida).
pub fn sospechosas(texto: &str, confianza: Option<f64>, terminos: &[Termino]) -> Vec<String> {
    let ws = palabras(texto, false);
    if ws.is_empty() {
        return ws;
    }
    if confianza.is_some_and(|c| c < CONFIANZA_BAJA) {
        let raras: Vec<String> = ws.iter().filter(|w| !comun(w)).cloned().collect();
        return if raras.is_empty() { ws } else { raras };
    }
    ws.into_iter()
        .filter(|w| {
            w.chars().count() >= 4
                && !comun(w)
                && !terminos.iter().any(|t| t.compacto() == w)
                && w.chars().any(char::is_alphabetic)
                && terminos.iter().any(|t| {
                    t.compacto().chars().count() >= 4
                        && !t.es_forma(w)
                        && (0.5..=0.95).contains(&parecido(w, &t.texto))
                })
        })
        .collect()
}

/// **Las instrucciones** para el modelo.
pub fn instrucciones(terminos: &[String], contexto: &[String]) -> String {
    let mut s = String::from(
        "Eres un corrector de transcripciones de voz. El usuario habla español e inglés mezclados, con nombres técnicos. \
         Corrige solo errores de transcripción (palabras mal oídas, nombres propios o técnicos mal escritos). No cambies el sentido, \
         no añadas ni quites nada, no traduzcas, no contestes a la frase. Devuelve solo la frase corregida, sin comillas ni explicaciones; \
         si está bien, devuélvela igual.",
    );
    if !terminos.is_empty() {
        let t: Vec<&str> = terminos.iter().take(80).map(String::as_str).collect();
        s.push_str("\nVocabulario del usuario: ");
        s.push_str(&t.join(", "));
    }
    if !contexto.is_empty() {
        let desde = contexto.len().saturating_sub(3);
        let c: Vec<String> = contexto[desde..]
            .iter()
            .map(|x| x.chars().take(160).collect())
            .collect();
        s.push_str("\nLo dicho antes: ");
        s.push_str(&c.join(" | "));
    }
    s
}

/// **La tasa de error por palabras** (WER) de `oido` frente a `bueno`.
pub fn tasa_de_error(bueno: &str, oido: &str) -> f64 {
    let r = palabras(bueno, false);
    let h = palabras(oido, false);
    if r.is_empty() {
        return if h.is_empty() { 0.0 } else { 1.0 };
    }
    let mut d: Vec<usize> = (0..=h.len()).collect();
    for i in 1..=r.len() {
        let mut diag = d[0];
        d[0] = i;
        for j in 1..=h.len() {
            let arriba = d[j];
            d[j] = (d[j] + 1)
                .min(d[j - 1] + 1)
                .min(diag + usize::from(r[i - 1] != h[j - 1]));
            diag = arriba;
        }
    }
    d[h.len()] as f64 / r.len() as f64
}

/// **Si la propuesta vale**: no vacia, una sola linea, sin cambiar mas de
/// [`CAMBIO_MAXIMO`] de las palabras (ni el doble de largo). Da la frase
/// limpia.
pub fn aceptable(original: &str, propuesta: Option<&str>) -> Option<String> {
    let p = propuesta?
        .trim()
        .trim_matches(|c| matches!(c, '"' | '«' | '»' | '“' | '”'))
        .trim();
    if p.is_empty() || p.contains('\n') || p.chars().count() > original.chars().count() * 2 + 20 {
        return None;
    }
    if tasa_de_error(original, p) > CAMBIO_MAXIMO {
        return None;
    }
    Some(p.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::palabras_del_usuario as pdu;

    fn terminos() -> Vec<Termino> {
        let mut t = pdu::terminos(&pdu::poner(&[], "Kubernetes", &[], "", 1));
        t.extend(crate::vocabulario::base().iter().cloned());
        t
    }

    #[test]
    fn una_frase_limpia_no_va_al_modelo() {
        assert!(
            sospechosas(
                "pon un temporizador de diez minutos",
                Some(0.92),
                &terminos()
            )
            .is_empty()
        );
    }

    #[test]
    fn palabras_dudosas_y_poca_confianza() {
        let t = terminos();
        assert!(
            sospechosas("despliega en kubernetis", None, &t).contains(&"kubernetis".to_string())
        );
        assert!(!sospechosas("abre el plano de la obra", Some(0.4), &t).is_empty());
        assert!(sospechosas("abre el plano de la obra", Some(0.9), &t).is_empty());
        let i = instrucciones(&["Kubernetes".into()], &["abre el panel".into()]);
        assert!(i.contains("Corrige solo errores de transcripción"));
        assert!(i.contains("Kubernetes") && i.contains("abre el panel"));
    }

    #[test]
    fn si_cambia_el_sentido_o_contesta_se_queda_la_original() {
        assert_eq!(
            aceptable(
                "despliega en kubernetis",
                Some(
                    "Claro, voy a desplegar tu aplicación en Kubernetes ahora mismo con tres réplicas"
                )
            ),
            None
        );
        assert_eq!(
            aceptable("despliega en kubernetis", Some("despliega en Kubernetes")).as_deref(),
            Some("despliega en Kubernetes")
        );
        assert_eq!(aceptable("abre el plano", Some("")), None);
        assert_eq!(
            aceptable("abre el plano", Some("«abre el plano»")).as_deref(),
            Some("abre el plano")
        );
        assert_eq!(tasa_de_error("abre el plano", "abre el plano"), 0.0);
    }
}

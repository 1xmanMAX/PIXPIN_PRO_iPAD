//! **Oir en una conversacion como oye el dictado** (Android 0.248,
//! `asistente/ComoElDictado.kt`, `b86b000a`; el dueno: «el dictado me
//! entiende muy bien; al principio puede poner algo mal, pero lo corrige
//! despues. El agente me entiende peor: que use lo mismo»).
//!
//! El dictado ensena al instante lo que va oyendo y, al cerrar cada frase,
//! se queda con **la version corregida** (la segunda pasada: Soniox, Qwen3-ASR
//! o el servidor, los terminos de la app, las palabras que enseno el usuario
//! y la correccion final con su plazo). Una conversacion no puede esperar a
//! la correccion para empezar a contestar: se pide con el texto rapido y se
//! confirma con el bueno. Aqui lo puro de como se casa una cosa con la otra:
//!
//! - **¿Cambia el sentido?** ([`mismo_sentido`]): la correccion que solo pone
//!   mayusculas, tildes, signos, junta o separa palabras («whats app» →
//!   «WhatsApp») o quita muletillas («eh», «mmm») **no** obliga a volver a
//!   pedir: lo pedido con el texto rapido vale, y lo que se ve y lo que lee el
//!   modelo luego es la version corregida. Una palabra distinta (un nombre, un
//!   numero, «pe de efe» → «PDF») si: se tira lo empezado y se pide con la
//!   corregida.
//! - **El plazo** ([`PLAZO_PARA_DECIR_MS`]): con la respuesta ya lista para
//!   sonar, lo mas que se espera a la correccion
//!   ([`super::latencia::ConfirmacionDelTurno`]). Las **acciones** no tienen
//!   plazo: nunca se hace nada con un texto sin confirmar.

/// **Lo que se espera a la correccion con la respuesta ya lista** (ms): lo
/// que el metodo del dictado puede anadir a un turno, como mucho.
pub const PLAZO_PARA_DECIR_MS: i64 = 700;

/// Las muletillas que la correccion puede quitar o poner sin cambiar lo
/// pedido.
pub const MULETILLAS: &[&str] = &[
    "eh", "ehh", "ehm", "em", "emm", "mm", "mmm", "hm", "hmm", "ah", "ahh", "uh", "um", "uhm",
    "erm",
];

/// **Si `rapido` y `corregido` piden lo mismo**: las mismas palabras sin
/// mayusculas, tildes ni signos; o, sin las muletillas, las mismas letras
/// (juntas o separadas). Vacio nunca es lo mismo.
pub fn mismo_sentido(rapido: &str, corregido: &str) -> bool {
    let a = super::palabras(rapido);
    let b = super::palabras(corregido);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let sin = |v: Vec<String>| -> String {
        v.into_iter()
            .filter(|w| !MULETILLAS.contains(&w.as_str()))
            .collect()
    };
    let (a2, b2) = (sin(a), sin(b));
    !a2.is_empty() && a2 == b2
}

#[cfg(test)]
mod pruebas {
    //! Las de `AgenteComoElDictadoTest.kt` (lo puro).
    use super::*;

    #[test]
    fn el_mismo_sentido_sin_mayusculas_signos_muletillas_ni_espacios() {
        assert!(mismo_sentido("abre las tareas", "Abre las tareas."));
        assert!(mismo_sentido("eh abre las tareas", "Abre las tareas."));
        assert!(mismo_sentido(
            "manda lo por whats app",
            "Mándalo por WhatsApp."
        ));
        assert!(!mismo_sentido("abre el pe de efe", "Abre el PDF."));
        assert!(!mismo_sentido("llama a juan", "Llama a Joan."));
        assert!(!mismo_sentido(
            "pon la alarma a las siete",
            "Pon la alarma a las 7."
        ));
        assert!(!mismo_sentido("eh", "mmm"));
        assert!(!mismo_sentido("", ""));
    }
}

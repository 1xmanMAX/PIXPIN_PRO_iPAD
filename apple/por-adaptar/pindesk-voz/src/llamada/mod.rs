//! **Lo puro de la llamada con IA** (Android 0.209–0.216, 12 a 14-nov-2026):
//! el oido, los turnos, la interrupcion y lo de al colgar, sin Windows y sin
//! el modelo, para que se pruebe en Linux con audio de mentira (las pruebas
//! son las de Android, `asistente/*Test.kt`, traidas aqui).
//!
//! - [`micro`]: cuanto suena, si el microfono esta mudo y **el detector de voz
//!   por energia** (suelo adaptativo, histeresis, cierre por caida y tope de
//!   12 s; `MicroDeLaLlamada.kt`, `c1002fb8`).
//! - [`silero`] y [`smart_turn`]: las dos puertas con modelo (Silero VAD v5 y
//!   Smart Turn v3.2), corridas con el ONNX Runtime que ya trae Windows
//!   (`crate::ort`), y [`modelos`], de donde se bajan (`d7011b37`).
//! - [`oido`]: que reconocedor se usa (y en que orden), que texto vale (el
//!   del servidor si llega a tiempo), lo que contesta `/v1/voz-a-texto` y **la
//!   oreja**: el microfono a frases, con las pausas para adelantar la
//!   respuesta y la interrupcion.
//! - [`interrumpir`]: hablarle encima (`InterrumpirAlHablar.kt`, `17c5cf1b`).
//! - [`turnos`]: el fin de frase que aprende y el «¿sigues ahi?».
//! - [`adelanto`]: la respuesta adelantada y las muletillas.
//! - [`al_colgar`]: si se pidio algo, que se manda y lo que recuerda de como
//!   le gustan las llamadas (`AlColgarLaLlamada.kt`, `0add7e95`).
//! - [`habla`]: en que trozos se dice cada respuesta y que parte se oyo.
//! - [`dos_idiomas`] y [`dichos_en_ingles`]: oir y entender ingles y espanol
//!   a la vez (Android `49ee1085`).
//! - [`filtro_de_eco`]: que la IA no se conteste a si misma (`1ed2e144`).
//! - [`eco`]: el cancelador de eco puesto en el oido: el propio de
//!   `librerias/eco-de-voz` (Android `db31d843`, `63e74e77`), o el NLMS de
//!   antes con lo que suena y su retraso medido (Android `45d9962e`).
//! - [`voz_tras_el_eco`]: hablarle encima mirando solo lo que queda tras
//!   quitar el eco (el duplex, Android `63e74e77`).
//! - [`eco_del_agente`] y [`espera_del_micro`]: la ultima puerta contra su
//!   propio eco en la conversacion del agente y el microfono que se abre
//!   solo con su voz callada de verdad (Android 0.241).
//! - [`maquina_de_voz`]: escuchando, pensando, hablando o interrumpido,
//!   con un tiempo maximo en cada uno, para que no se atasque (Android
//!   `63e74e77`).
//! - [`latencia`]: lo que tarda cada etapa de un turno de voz y la
//!   confirmacion de lo pedido por adelantado (Android `1bd0915e`).
//! - [`como_el_dictado`]: el texto rapido y la version corregida, como el
//!   dictado (si cambia el sentido y el plazo para decir; Android 0.248).

pub mod adelanto;
pub mod al_colgar;
pub mod como_el_dictado;
pub mod dichos_en_ingles;
pub mod dos_idiomas;
pub mod eco;
pub mod eco_del_agente;
pub mod espera_del_micro;
pub mod filtro_de_eco;
pub mod habla;
pub mod interrumpir;
pub mod latencia;
pub mod lo_que_dice;
pub mod maquina_de_voz;
pub mod micro;
pub mod modelos;
pub mod oido;
pub mod silero;
pub mod smart_turn;
pub mod turnos;
pub mod voz_tras_el_eco;

/// Una letra sin tilde ni dieresis, en minuscula (lo que hace
/// `Normalizer.NFD` + quitar marcas en Android, para las letras latinas).
fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        otra => otra,
    }
}

/// **El texto en minusculas y sin tildes.**
pub fn normalizar(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .map(sin_tilde)
        .collect()
}

/// **Las palabras** de `t`: en minusculas, sin tildes ni signos.
pub fn palabras(t: &str) -> Vec<String> {
    normalizar(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Las palabras juntas con un espacio (para comparar lo entendido).
pub fn comparable(t: &str) -> String {
    palabras(t).join(" ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_tildes_ni_signos() {
        assert_eq!(comparable("¡Vale, apúntalo!"), "vale apuntalo");
        assert_eq!(
            palabras("Mañana, ¿a qué hora?"),
            ["manana", "a", "que", "hora"]
        );
        assert_eq!(normalizar("ÁÉÍÓÚÜÑ"), "aeiouun");
    }
}

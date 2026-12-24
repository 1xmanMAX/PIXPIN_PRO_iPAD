//! **El aspecto de la tarjeta de un recordatorio de tarea** (Windows
//! `tarjeta_de_aviso.rs` y `avisos_de_tareas::tarjeta`, Android `e1d5905a`;
//! el usuario: «que no se funda con el entorno»): su degradado por el tema de
//! la tarea (o rojo si es urgente), los emojis del fondo y el tamano de la
//! letra por lo largo. Las cuentas son las de `pindesk_frase::estilo_de_tarjeta`
//! (con sus pruebas de contraste); quien la pinta en el Mac es `CentroAvisos`.

use pindesk_frase::estilo_de_tarjeta as e;

/// Lo que pinta la tarjeta (los colores en `0xAARRGGBB`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EstiloDeAviso {
    /// Los colores del degradado, de arriba abajo.
    pub degradado: Vec<u32>,
    pub emojis: Vec<String>,
    pub opacidad_de_emojis: f32,
    pub tinta: u32,
    pub borde: u32,
    /// El tamano de la letra del texto, en puntos.
    pub letra: f32,
    /// «baja», «normal», «urgente» o «muy-urgente».
    pub urgencia: String,
}

/// **El estilo de la tarjeta** de una tarea: su texto tal cual (`crudo`),
/// su lista y si el Mac esta en modo oscuro.
#[uniffi::export]
pub fn estilo_de_aviso(crudo: String, lista: String, oscuro: bool) -> EstiloDeAviso {
    let f = crate::tareas::frase::marcas(&crudo);
    let titulo = if f.titulo.trim().is_empty() { crudo.trim().to_string() } else { f.titulo.trim().to_string() };
    let urgencia = e::urgencia(&crudo, f.urgencia);
    let tema = e::tema(&titulo, &lista, &f.etiquetas);
    let s = e::estilo(tema, urgencia, oscuro);
    EstiloDeAviso {
        degradado: s.degradado.0.clone(),
        emojis: s.emojis.iter().map(|x| x.to_string()).collect(),
        opacidad_de_emojis: s.opacidad_de_emojis,
        tinta: s.tinta,
        borde: s.borde,
        letra: e::tamano_de_letra(titulo.chars().count()),
        urgencia: match urgencia {
            e::Urgencia::Baja => "baja",
            e::Urgencia::Normal => "normal",
            e::Urgencia::Urgente => "urgente",
            e::Urgencia::MuyUrgente => "muy-urgente",
        }
        .into(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tarjeta_toma_el_color_de_su_tema_y_el_rojo_si_urgente() {
        let pago = estilo_de_aviso("Pagar la luz".into(), String::new(), false);
        let estudio = estilo_de_aviso("Estudiar para el examen".into(), String::new(), false);
        assert_eq!(pago.urgencia, "normal");
        assert!(!pago.degradado.is_empty() && !pago.emojis.is_empty());
        assert_ne!(pago.degradado, estudio.degradado, "cada tema su degradado");
        let urgente = estilo_de_aviso("Pagar la luz ⏫".into(), String::new(), false);
        assert!(urgente.urgencia.contains("urgente"), "{}", urgente.urgencia);
        assert_ne!(urgente.degradado, pago.degradado);
        // El texto blanco se lee sobre cada color.
        for c in &pago.degradado {
            assert!(e::contraste(pago.tinta, *c) >= 4.5);
        }
        // Caso negativo: lo oscuro no es lo claro.
        assert_ne!(estilo_de_aviso("Pagar la luz".into(), String::new(), true).degradado, pago.degradado);
    }
}

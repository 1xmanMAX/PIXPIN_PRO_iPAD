//! **La captura de siempre, a la clase que se graba** (8-dic-2026, el
//! usuario: «si tomo una captura normal de cualquier zona de cualquier
//! pantalla, esa captura, o todas las que tome dentro de ese intervalo, se
//! adjunten directamente a esa grabacion»).
//!
//! Lo puro de decidirlo, sin ventanas ni hilos:
//!
//! - **Si hay clase en marcha** al abrir la captura ([`EnMarcha`]): la del
//!   propio PC (su minuto, de lo que dijo la barra en su ultimo latido,
//!   [`minuto_del_pc`]) y la del movil vista desde aqui (su minuto, con su
//!   reloj pasado al de aqui, `camara::Reloj::ms_en`).
//! - **Si lo que acabo haciendo la captura se adjunta** ([`se_adjunta`]):
//!   una imagen fija de zona, ventana o pantalla, si (copiada, pineada,
//!   guardada, al chat, a PixAgent); el texto leido, el GIF, la captura con
//!   scroll y el pin en vivo, no.
//!
//! El minuto es el de cuando se abrio la captura (la pantalla congelada que
//! se recorta), no el de cuando se confirmo.

/// Si la barra de la grabacion del PC lleva mas que esto sin latir, se da
/// por parada (su hilo se fue): la captura no se adjunta a una grabacion
/// que ya no la va a recoger.
pub const LATIDO_CADUCA_MS: i64 = 10_000;

/// **En que minuto va la grabacion del PC** cuando se abre la captura: lo
/// que llevaba en su ultimo latido (`llevado`), mas lo que paso desde
/// entonces (`desde_el_latido_ms`) si no estaba en pausa (en pausa, el de la
/// pausa). `None` si el latido es demasiado viejo ([`LATIDO_CADUCA_MS`]).
pub fn minuto_del_pc(llevado: i64, en_pausa: bool, desde_el_latido_ms: i64) -> Option<i64> {
    let desde = desde_el_latido_ms.max(0);
    if desde > LATIDO_CADUCA_MS {
        return None;
    }
    let mas = if en_pausa { 0 } else { desde };
    Some(llevado.max(0) + mas)
}

/// **Las grabaciones en marcha al abrir la captura**, con el minuto de cada
/// una en ese instante.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnMarcha {
    /// La grabacion de este PC («Grabar clase»).
    pub pc: Option<i64>,
    /// La del movil que graba y lo dice (`camara_remota`).
    pub movil: Option<i64>,
}

impl EnMarcha {
    /// Si hay alguna: sin ninguna, la captura es la de siempre y nada mas.
    pub fn hay(&self) -> bool {
        self.pc.is_some() || self.movil.is_some()
    }

    /// El minuto que se dice en el aviso: el de la grabacion de aqui si la
    /// hay (es la que el usuario tiene delante), si no el del movil.
    pub fn minuto_del_aviso(&self) -> Option<i64> {
        self.pc.or(self.movil)
    }
}

/// **Lo que acabo haciendo la captura**, para saber si se adjunta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Final {
    /// Una imagen fija (zona, ventana o pantalla): copiada, pineada,
    /// guardada, al chat o a PixAgent.
    Imagen,
    /// El texto leido del recorte (OCR): lo que sale es texto.
    Texto,
    /// La zona de las capturas de la propia clase (`ZonaGrabacion`): ya
    /// entra en la clase por su camino.
    ZonaDeLaClase,
    /// GIF, captura con scroll o pin en vivo: no es una foto de un momento.
    EnMovimiento,
    /// Se cerro sin elegir.
    Nada,
}

/// **Si se adjunta** a la clase en marcha, con el interruptor de la barra
/// de la captura (`encendido`: el usuario no lo apago para esta captura).
pub fn se_adjunta(f: Final, en_marcha: &EnMarcha, encendido: bool) -> bool {
    encendido && en_marcha.hay() && f == Final::Imagen
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_minuto_del_pc_avanza_desde_el_latido_salvo_en_pausa() {
        assert_eq!(minuto_del_pc(754_000, false, 120), Some(754_120));
        assert_eq!(
            minuto_del_pc(754_000, true, 3_000),
            Some(754_000),
            "en pausa, el minuto de la pausa"
        );
        // Un reloj del sistema que retrocede no resta.
        assert_eq!(minuto_del_pc(1_000, false, -50), Some(1_000));
        // Caso negativo: un latido viejo es una barra que ya no esta.
        assert_eq!(minuto_del_pc(754_000, false, LATIDO_CADUCA_MS + 1), None);
    }

    #[test]
    fn hay_clase_con_cualquiera_de_las_dos_y_el_aviso_prefiere_la_de_aqui() {
        let nada = EnMarcha::default();
        assert!(!nada.hay());
        assert_eq!(nada.minuto_del_aviso(), None);
        let movil = EnMarcha {
            pc: None,
            movil: Some(60_000),
        };
        assert!(movil.hay());
        assert_eq!(movil.minuto_del_aviso(), Some(60_000));
        let las_dos = EnMarcha {
            pc: Some(5_000),
            movil: Some(60_000),
        };
        assert_eq!(las_dos.minuto_del_aviso(), Some(5_000));
    }

    #[test]
    fn solo_se_adjunta_una_imagen_fija_con_clase_y_el_interruptor_puesto() {
        let clase = EnMarcha {
            pc: Some(1),
            movil: None,
        };
        assert!(se_adjunta(Final::Imagen, &clase, true));
        // Casos negativos: lo que no es una foto de un momento, sin clase o
        // con el interruptor apagado.
        for f in [
            Final::Texto,
            Final::ZonaDeLaClase,
            Final::EnMovimiento,
            Final::Nada,
        ] {
            assert!(!se_adjunta(f, &clase, true), "{f:?}");
        }
        assert!(!se_adjunta(Final::Imagen, &EnMarcha::default(), true));
        assert!(!se_adjunta(Final::Imagen, &clase, false));
    }
}

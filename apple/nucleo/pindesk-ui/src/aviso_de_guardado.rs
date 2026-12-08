//! **Lo guardado sin tirones y el aviso corto de donde quedo** (Android
//! `246201d8`, dic-2026).
//!
//! - **Guardar con espera** ([`toca_guardar`], [`plazo_de_guardar`]): lo
//!   anotado se escribe [`MS_ESPERA_DEL_GUARDADO`] despues del ultimo
//!   cambio, una vez, y no en cada gesto (el usuario en el movil: «el PDF se
//!   laguea cuando inserto imagenes»). Con un trazo a medias se espera a que
//!   acabe; salir, compartir o imprimir lo guardan ya, sin mirar esto.
//! - **El aviso de «guardado»** ([`AvisoDeGuardado`]; el usuario: «cuando lo
//!   guardo no se donde se guarda», y luego «sin botones forzados, como
//!   mucho un Ver pequeno, y que se vaya solo»): una pastilla abajo que dice
//!   donde quedo («Guardado en Mias») con, si se da, una accion pequena
//!   («Ver»). Se va sola a los [`MS_DEL_AVISO`].
//!
//! Aqui solo las cuentas, sin pintar, para probarlas; en pixeles logicos
//! por `e` (la escala de la ventana).

/// Lo que se espera desde el ultimo cambio de lo anotado para escribirlo
/// (`ESPERA_DEL_GUARDADO` de Android).
pub const MS_ESPERA_DEL_GUARDADO: u64 = 1200;

/// **Si toca escribir lo anotado ya**: hay algo sin escribir, no hay un
/// trazo a medias y paso la espera desde el ultimo cambio.
pub fn toca_guardar(sucias: bool, trazando: bool, ahora: u64, ultimo_cambio: u64) -> bool {
    sucias && !trazando && ahora > ultimo_cambio.saturating_add(MS_ESPERA_DEL_GUARDADO)
}

/// **Cuando despertar para guardar** (para `plazos`): un milisegundo despues
/// de la espera, si hay algo sin escribir y ningun trazo a medias.
pub fn plazo_de_guardar(sucias: bool, trazando: bool, ultimo_cambio: u64) -> Option<u64> {
    (sucias && !trazando).then(|| ultimo_cambio.saturating_add(MS_ESPERA_DEL_GUARDADO + 1))
}

/// **Un dedo (o el boton, o el lapiz) que se posa aplaza lo pendiente de
/// guardar** (Android `6baced82`): el guardado va un rato despues del
/// ultimo gesto, no del ultimo cambio, para no escribirse en mitad del
/// gesto siguiente (desplazar, elegir, empezar otra raya). Devuelve el nuevo
/// «ultimo cambio»: `ahora` si hay algo sin escribir; si no, el de antes.
pub fn aplazar(sucias: bool, ultimo_cambio: u64, ahora: u64) -> u64 {
    if sucias {
        ultimo_cambio.max(ahora)
    } else {
        ultimo_cambio
    }
}

/// Lo que dura el aviso de «guardado» (los 3 s de Android).
pub const MS_DEL_AVISO: u64 = 3000;

/// Una caja en pixeles de la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.ancho && y <= self.y + self.alto
    }
}

/// **El aviso corto de «guardado»**, con su accion pequena si la hay.
#[derive(Debug, Clone, PartialEq)]
pub struct AvisoDeGuardado<A> {
    pub texto: String,
    /// El rotulo de la accion («Ver») y lo que hace.
    pub accion: Option<(String, A)>,
    /// Hasta cuando se ve (ms del reloj de quien lo pone).
    pub hasta: u64,
}

/// Donde va el aviso: la pastilla y, dentro a la derecha, su accion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cajas {
    pub pastilla: Caja,
    pub texto: (f32, f32),
    pub accion: Option<Caja>,
}

impl<A: Clone> AvisoDeGuardado<A> {
    pub fn nuevo(texto: String, accion: Option<(String, A)>, ahora: u64) -> Self {
        AvisoDeGuardado {
            texto,
            accion,
            hasta: ahora.saturating_add(MS_DEL_AVISO),
        }
    }

    /// Si aun se ve.
    pub fn vivo(&self, ahora: u64) -> bool {
        ahora < self.hasta
    }

    /// **Lo que hace un clic en `(x, y)`**: la accion, si cae en su caja.
    pub fn pulsado(&self, cajas: &Cajas, x: f32, y: f32) -> Option<A> {
        let (_, a) = self.accion.as_ref()?;
        cajas.accion.filter(|c| c.contiene(x, y)).map(|_| a.clone())
    }
}

/// **Donde va el aviso**: centrado abajo, a 24 px logicos del borde (sobre
/// los mandos de abajo de los visores, que van mas arriba), con el texto
/// medido (`ancho_texto` × `alto_texto`) y, si hay accion, su rotulo
/// (`ancho_accion`) en una pildora de 48 px de ancho como poco.
pub fn cajas(
    ancho_ventana: f32,
    alto_ventana: f32,
    ancho_texto: f32,
    alto_texto: f32,
    ancho_accion: Option<f32>,
    e: f32,
) -> Cajas {
    let alto = (alto_texto + 20.0 * e).max(40.0 * e);
    let accion_w = ancho_accion.map(|w| (w + 24.0 * e).max(48.0 * e));
    let ancho = 16.0 * e + ancho_texto + accion_w.map_or(16.0 * e, |w| 8.0 * e + w + 4.0 * e);
    let ancho = ancho.min((ancho_ventana - 32.0 * e).max(0.0));
    let pastilla = Caja {
        x: (ancho_ventana - ancho) / 2.0,
        y: alto_ventana - 24.0 * e - alto,
        ancho,
        alto,
    };
    let texto = (
        pastilla.x + 16.0 * e,
        pastilla.y + (alto - alto_texto) / 2.0,
    );
    let accion = accion_w.map(|w| Caja {
        x: pastilla.x + pastilla.ancho - 4.0 * e - w,
        y: pastilla.y + 4.0 * e,
        ancho: w,
        alto: alto - 8.0 * e,
    });
    Cajas {
        pastilla,
        texto,
        accion,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn posar_el_dedo_aplaza_lo_pendiente() {
        // Una raya a los 1000 ms; a los 2000 (antes de la espera) se posa el
        // boton para desplazar: no se escribe hasta 1,2 s despues de eso.
        let ultimo = aplazar(true, 1000, 2000);
        assert_eq!(ultimo, 2000);
        assert!(!toca_guardar(true, false, 2300, ultimo));
        assert!(toca_guardar(
            true,
            false,
            2000 + MS_ESPERA_DEL_GUARDADO + 1,
            ultimo
        ));
        assert_eq!(
            plazo_de_guardar(true, false, ultimo),
            Some(2000 + MS_ESPERA_DEL_GUARDADO + 1)
        );
        // Sin nada pendiente, posar el dedo no cambia nada.
        assert_eq!(aplazar(false, 1000, 2000), 1000);
        // Y nunca hacia atras.
        assert_eq!(aplazar(true, 5000, 2000), 5000);
    }

    #[test]
    fn se_guarda_una_vez_tras_la_espera_y_no_con_un_trazo_a_medias() {
        let ultimo = 10_000;
        // Antes de la espera, nada.
        assert!(!toca_guardar(true, false, ultimo + 1199, ultimo));
        assert!(!toca_guardar(true, false, ultimo + 1200, ultimo));
        // Pasada, si.
        assert!(toca_guardar(true, false, ultimo + 1201, ultimo));
        // Sin nada sucio o con el trazo a medias, no.
        assert!(!toca_guardar(false, false, ultimo + 5000, ultimo));
        assert!(!toca_guardar(true, true, ultimo + 5000, ultimo));
        // Otro cambio vuelve a empezar la espera.
        let otro = ultimo + 1000;
        assert!(!toca_guardar(true, false, ultimo + 1500, otro));
        assert!(toca_guardar(true, false, otro + 1201, otro));
    }

    #[test]
    fn el_plazo_de_guardar_despierta_justo_despues_de_la_espera() {
        assert_eq!(plazo_de_guardar(true, false, 500), Some(500 + 1201));
        assert_eq!(plazo_de_guardar(false, false, 500), None);
        assert_eq!(plazo_de_guardar(true, true, 500), None);
        // Y en ese instante ya toca.
        assert!(toca_guardar(true, false, 500 + 1201, 500));
        assert!(!toca_guardar(true, false, u64::MAX, u64::MAX));
    }

    #[test]
    fn el_aviso_se_va_solo_a_los_tres_segundos() {
        let a: AvisoDeGuardado<u8> = AvisoDeGuardado::nuevo("Guardado en Mías".into(), None, 1000);
        assert!(a.vivo(1000));
        assert!(a.vivo(3999));
        assert!(!a.vivo(4000));
    }

    #[test]
    fn la_accion_solo_responde_en_su_caja() {
        let a = AvisoDeGuardado::nuevo("Guardado en Mías".into(), Some(("Ver".into(), 7u8)), 0);
        let c = cajas(800.0, 600.0, 120.0, 16.0, Some(24.0), 1.0);
        // Centrada abajo y dentro de la ventana.
        assert!((c.pastilla.x + c.pastilla.ancho / 2.0 - 400.0).abs() < 0.01);
        assert!(c.pastilla.y + c.pastilla.alto <= 600.0 - 24.0 + 0.01);
        assert!(c.pastilla.alto >= 40.0);
        let r = c.accion.expect("con accion, su caja");
        // La accion, dentro de la pastilla, a la derecha del texto y de 48 px
        // de ancho como poco.
        assert!(r.ancho >= 48.0);
        assert!(r.x >= c.texto.0 + 120.0);
        assert!(r.x + r.ancho <= c.pastilla.x + c.pastilla.ancho);
        assert_eq!(a.pulsado(&c, r.x + 2.0, r.y + 2.0), Some(7));
        // En el texto, nada.
        assert_eq!(a.pulsado(&c, c.texto.0 + 4.0, r.y + 2.0), None);
        // Sin accion, ni caja ni clic.
        let solo: AvisoDeGuardado<u8> = AvisoDeGuardado::nuevo("Guardado".into(), None, 0);
        let c2 = cajas(800.0, 600.0, 120.0, 16.0, None, 1.0);
        assert!(c2.accion.is_none());
        assert_eq!(solo.pulsado(&c2, 400.0, 560.0), None);
    }

    #[test]
    fn en_una_ventana_estrecha_no_se_sale() {
        let c = cajas(200.0, 300.0, 400.0, 16.0, Some(30.0), 1.0);
        assert!(c.pastilla.x >= 16.0 - 0.01);
        assert!(c.pastilla.x + c.pastilla.ancho <= 200.0 - 16.0 + 0.01);
    }
}

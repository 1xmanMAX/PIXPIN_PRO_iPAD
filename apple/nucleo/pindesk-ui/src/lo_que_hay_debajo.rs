//! **La pildora del agente no tapa lo que se toca** (Android 0.249,
//! `LoQueHayDebajo.kt`, auditoria visual A-01, A-02, M-02: tapaba las
//! casillas de Tareas, el ▶ de las notas de voz, los iconos de los archivos).
//!
//! La pildora va siempre encima, abajo a la izquierda del area de trabajo,
//! y debajo puede haber cualquier ventana: la barra de estado de un
//! programa, un boton, la lista de un explorador. Las cuentas, sin Windows:
//!
//! - **Lo que se toca debajo** ([`hay_algo_que_se_toca`]): de los elementos
//!   que da UI Automation bajo el sitio de la pildora, alguno que se toca (un
//!   boton, una casilla, un campo, una fila) y que no sea el fondo entero (lo
//!   que ocupa mas de [`FONDO`] de la ventana es un lienzo o un documento,
//!   no un boton). Como en Android con la semantica, solo por las ramas que
//!   caen sobre el sitio.
//! - **En el PC manda tambien el raton** ([`cerca`]): en el movil se toca
//!   con el dedo donde esta la pildora; aqui la pildora solo estorba cuando
//!   el raton va hacia alli. Asi no se esconde para siempre encima de una
//!   barra de estado: se aparta cuando el raton se acerca ([`CERCA`]) a algo
//!   que se toca debajo de ella.
//! - **Se recoge en un asa** ([`asa`], [`ASA_ANCHO`] x [`ASA_ALTO`]) pegada
//!   al canto del area de trabajo, donde ningun programa pone nada que se
//!   toque, y lo de debajo queda libre. Vuelve cuando deja de haber algo
//!   [`CALMA_MS`] seguidos ([`Apartar`]). Pasar el raton por el asa (o
//!   pulsarla) la saca [`A_MANO_MS`] aunque tape, y mientras el raton siga
//!   encima de ella; y sale siempre que el agente este a lo suyo (oyendo,
//!   pensando, hablando, con una pregunta o con la hoja abierta).

use pindesk_geom::{Punto, Rect};

/// Lo que se ve del asa recogida, en pixeles logicos.
pub const ASA_ANCHO: f32 = 8.0;
pub const ASA_ALTO: f32 = 56.0;

/// Como mucho una mirada cada tanto mientras el raton anda cerca.
pub const CADA_MS: u64 = 120;

/// Lo que tiene que estar libre para que la pildora vuelva.
pub const CALMA_MS: u64 = 350;

/// Lo que se queda fuera tras pasar por el asa aunque tape algo.
pub const A_MANO_MS: u64 = 6_000;

/// Lo que ocupa mas de esta parte de la ventana es un fondo que se toca (un
/// lienzo, un documento), no un boton.
pub const FONDO: f32 = 0.4;

/// A cuanto del sitio de la pildora (pixeles logicos) el raton ya va hacia
/// alli.
pub const CERCA: f32 = 48.0;

/// Una mirada de UI Automation de mas de esto ya no vale (lo de debajo
/// cambia: se desplaza, se cierra).
pub const VALE_MS: u64 = 1_500;

/// Un elemento de lo que hay debajo, como lo da UI Automation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elemento {
    pub rect: Rect,
    /// Un boton, una casilla, un campo, un enlace, una fila: algo que se
    /// toca y esta encendido.
    pub se_toca: bool,
}

/// **Si debajo de `sitio` hay algo que se toca**, de los `elementos` de una
/// ventana que mide `ventana` (lo que ocupa mas de [`FONDO`] de ella es su
/// fondo y no cuenta).
pub fn hay_algo_que_se_toca(sitio: Rect, ventana: Rect, elementos: &[Elemento]) -> bool {
    let maximo = (ventana.area() as f64 * f64::from(FONDO)).max(1.0);
    elementos.iter().any(|el| {
        el.se_toca && (el.rect.area() as f64) < maximo && el.rect.interseccion(sitio).is_some()
    })
}

/// **Si el raton va hacia la pildora**: dentro de `sitio` o a menos de
/// [`CERCA`] (por `escala`) de el.
pub fn cerca(sitio: Rect, raton: Punto, escala: f32) -> bool {
    let m = (CERCA * escala).round() as i32;
    let grande = Rect {
        x: sitio.x - m,
        y: sitio.y - m,
        ancho: sitio.ancho + 2 * m.max(0) as u32,
        alto: sitio.alto + 2 * m.max(0) as u32,
    };
    grande.contiene(raton)
}

/// **Donde va el asa** de la pildora que iria en `sitio`: pegada al canto
/// izquierdo de `trabajo` (el area de trabajo del monitor) y a media altura
/// de la pildora, sin salirse de `trabajo`.
pub fn asa(sitio: Rect, trabajo: Rect, escala: f32) -> Rect {
    let ancho = (ASA_ANCHO * escala).round().max(1.0) as u32;
    let alto = (ASA_ALTO * escala).round().max(1.0) as u32;
    let centro = sitio.y + sitio.alto as i32 / 2;
    let arriba = trabajo.y;
    let abajo = trabajo.y + trabajo.alto as i32 - alto as i32;
    let y = (centro - alto as i32 / 2).clamp(arriba, abajo.max(arriba));
    Rect {
        x: trabajo.x,
        y,
        ancho,
        alto,
    }
}

/// **El vigia de la pildora** (`LoQueHayDebajo.Vigia` de Android): se le
/// dice en cada vuelta si hay algo que se toca debajo y el raton cerca; se
/// recoge enseguida y vuelve tras [`CALMA_MS`] sin nada.
#[derive(Debug, Clone, Copy, Default)]
pub struct Apartar {
    tapada: bool,
    ultima_con_algo: u64,
    a_mano_hasta: u64,
}

impl Apartar {
    /// Lo de esta vuelta: `hay_algo`, si debajo hay algo que se toca (con el
    /// raton cerca); `ahora` en ms de un mismo reloj.
    pub fn mirar(&mut self, hay_algo: bool, ahora: u64) {
        if hay_algo {
            self.ultima_con_algo = ahora;
            self.tapada = true;
        } else if self.tapada && ahora.saturating_sub(self.ultima_con_algo) >= CALMA_MS {
            self.tapada = false;
        }
    }

    /// **El raton paso por el asa** (o la pulso): fuera [`A_MANO_MS`] aunque
    /// tape algo.
    pub fn a_mano(&mut self, ahora: u64) {
        self.a_mano_hasta = ahora + A_MANO_MS;
    }

    /// Si sigue fuera a mano en `ahora`.
    pub fn fuera_a_mano(&self, ahora: u64) -> bool {
        ahora < self.a_mano_hasta
    }

    /// **Si va recogida en su asa** en `ahora`; `a_lo_suyo`: el agente esta
    /// oyendo, pensando, hablando, preguntando o con la hoja abierta, y
    /// entonces sale siempre.
    pub fn recogida(&self, a_lo_suyo: bool, ahora: u64) -> bool {
        !a_lo_suyo && self.tapada && !self.fuera_a_mano(ahora)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const SITIO: Rect = Rect {
        x: 8,
        y: 800,
        ancho: 40,
        alto: 164,
    };
    const VENTANA: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };

    fn el(x: i32, y: i32, ancho: u32, alto: u32, se_toca: bool) -> Elemento {
        Elemento {
            rect: Rect { x, y, ancho, alto },
            se_toca,
        }
    }

    #[test]
    fn un_boton_debajo_cuenta_y_el_fondo_o_lo_de_lado_no() {
        // Un boton de la barra de estado justo debajo.
        assert!(hay_algo_que_se_toca(
            SITIO,
            VENTANA,
            &[el(0, 900, 120, 30, true)]
        ));
        // El mismo, apagado o que no se toca (un rotulo): no.
        assert!(!hay_algo_que_se_toca(
            SITIO,
            VENTANA,
            &[el(0, 900, 120, 30, false)]
        ));
        // Al otro lado de la pantalla: no.
        assert!(!hay_algo_que_se_toca(
            SITIO,
            VENTANA,
            &[el(1500, 900, 120, 30, true)]
        ));
        // El lienzo entero (mas del 40 % de la ventana) es el fondo: no.
        assert!(!hay_algo_que_se_toca(
            SITIO,
            VENTANA,
            &[el(0, 0, 1920, 1000, true)]
        ));
        assert!(!hay_algo_que_se_toca(SITIO, VENTANA, &[]));
    }

    #[test]
    fn el_raton_cerca_es_dentro_o_a_su_lado() {
        assert!(cerca(SITIO, Punto { x: 20, y: 850 }, 1.0));
        assert!(cerca(SITIO, Punto { x: 80, y: 850 }, 1.0));
        assert!(!cerca(SITIO, Punto { x: 200, y: 850 }, 1.0));
        assert!(!cerca(SITIO, Punto { x: 20, y: 500 }, 1.0));
        // Con escala, el margen crece.
        assert!(cerca(SITIO, Punto { x: 110, y: 850 }, 1.5));
    }

    #[test]
    fn el_asa_va_pegada_al_canto_y_a_la_altura_de_la_pildora() {
        let a = asa(SITIO, VENTANA, 1.0);
        assert_eq!(a.x, 0);
        assert_eq!((a.ancho, a.alto), (8, 56));
        let centro = a.y + a.alto as i32 / 2;
        assert!((centro - (SITIO.y + SITIO.alto as i32 / 2)).abs() <= 1);
        // Mas estrecha que el margen de la pildora: no tapa lo que esta
        // donde iba la pildora.
        assert!(a.x + a.ancho as i32 <= SITIO.x);
        // Con un sitio al borde de abajo, no se sale del area de trabajo.
        let bajo = Rect { y: 1030, ..SITIO };
        let b = asa(bajo, VENTANA, 2.0);
        assert!(b.y + b.alto as i32 <= 1040);
    }

    #[test]
    fn se_recoge_al_momento_y_vuelve_tras_la_calma() {
        let mut v = Apartar::default();
        v.mirar(false, 0);
        assert!(!v.recogida(false, 0));
        v.mirar(true, 100);
        assert!(v.recogida(false, 100));
        // Recien libre: aun recogida hasta la calma.
        v.mirar(false, 200);
        assert!(v.recogida(false, 200));
        v.mirar(false, 100 + CALMA_MS - 1);
        assert!(v.recogida(false, 100 + CALMA_MS - 1));
        v.mirar(false, 100 + CALMA_MS);
        assert!(!v.recogida(false, 100 + CALMA_MS));
    }

    #[test]
    fn el_asa_la_saca_un_rato_y_a_lo_suyo_siempre_sale() {
        let mut v = Apartar::default();
        v.mirar(true, 0);
        assert!(v.recogida(false, 0));
        // Con el agente a lo suyo, fuera aunque tape.
        assert!(!v.recogida(true, 0));
        // Pasar por el asa: fuera A_MANO_MS.
        v.a_mano(1_000);
        v.mirar(true, 1_100);
        assert!(!v.recogida(false, 1_100));
        assert!(!v.recogida(false, 1_000 + A_MANO_MS - 1));
        assert!(v.recogida(false, 1_000 + A_MANO_MS));
    }
}

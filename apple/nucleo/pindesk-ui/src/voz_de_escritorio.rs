//! **La voz en el escritorio** (6-dic-2026, el dueno: «mejorar lo de los
//! recordatorios de voz y las llamadas y todo eso, de forma que sea mas
//! pensada para una computadora, que aparezca de una forma buena,
//! entendible tambien»).
//!
//! Lo que vino del movil eran pantallas de telefono: una tarjeta de 340 x 520
//! con redondos enormes para la llamada, un microfono gigante para grabar y
//! tarjetas de aviso sin «posponer». En el PC eso tapa el trabajo. Aqui van
//! las cuentas puras de las ventanitas de voz hechas para escritorio, sin
//! ventanas, para probarlas:
//!
//! - **Donde y cuanto**: una barra baja pegada a la esquina de abajo a la
//!   derecha del area de trabajo (junto a la bandeja), que si el usuario la
//!   movio crece hacia arriba desde donde la dejo ([`en_la_esquina`]).
//! - **El reloj** de la llamada y de la grabacion ([`reloj`]).
//! - **Las teclas**: Intro o Espacio contestan o paran, Esc cuelga, M
//!   silencia, T ensena lo hablado, A pasa al altavoz ([`tecla_de_llamada`],
//!   [`tecla_de_grabar`]).
//! - **Descartar con Esc pide dos veces** ([`Descartar`]): una nota de voz
//!   no se tira por rozar una tecla.
//! - **Posponer** un aviso: 5 min, 1 h o mañana a las 9 ([`Posponer`]).
//! - **Botones que caben**: en una fila o en dos, sin salirse
//!   ([`en_filas`], [`a_la_derecha`]).

use pindesk_geom::Rect;

/// Lo que separa las ventanitas del borde del area de trabajo (logico).
pub const MARGEN: u32 = 16;

/// **La ventanita de grabar** (logico): una barra baja, no una pantalla.
pub const GRABAR: (u32, u32) = (380, 100);
/// **La nota guardada** (logico): «Convertir en llamada…» o «Listo».
pub const GUARDADA: (u32, u32) = (380, 128);
/// **Un aviso de una linea** (logico): puesta, guardada en su sitio o fallo.
pub const AVISO: (u32, u32) = (380, 76);
/// **La llamada entrante** (logico), sin y con la fila de «Más tarde».
pub const ENTRANTE: (u32, u32) = (380, 136);
pub const ENTRANTE_CON_MAS_TARDE: (u32, u32) = (380, 184);
/// **La barra de una llamada en curso** (logico).
pub const BARRA: (u32, u32) = (460, 64);
/// Lo que crece la barra con lo hablado a la vista (logico).
pub const PANEL_HABLADO: u32 = 196;
/// Lo que crece la barra con la fila de «Más tarde» (logico).
pub const PANEL_MAS_TARDE: u32 = 48;

/// El tamano logico de la barra de la llamada en curso con lo que tenga
/// abierto debajo.
pub fn tamano_de_la_barra(hablado: bool, mas_tarde: bool) -> (u32, u32) {
    let mut alto = BARRA.1;
    if mas_tarde {
        alto += PANEL_MAS_TARDE;
    }
    if hablado {
        alto += PANEL_HABLADO;
    }
    (BARRA.0, alto)
}

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien.max(1) / 100
}

/// **Donde va una ventanita de voz**: abajo a la derecha del area de
/// trabajo (junto a la bandeja), con su margen. Si ya estaba en pantalla
/// (`antes`, quiza movida por el usuario), se queda con su esquina de abajo
/// a la derecha donde estaba y crece o mengua hacia arriba y a la izquierda.
/// Nunca se sale del area.
pub fn en_la_esquina(
    area: Rect,
    escala_por_cien: u32,
    logico: (u32, u32),
    antes: Option<Rect>,
) -> Rect {
    let w = e(logico.0, escala_por_cien).min(area.ancho);
    let h = e(logico.1, escala_por_cien).min(area.alto);
    let (x, y) = match antes {
        Some(a) => (a.derecha() - w as i32, a.abajo() - h as i32),
        None => {
            let m = e(MARGEN, escala_por_cien) as i32;
            (area.derecha() - w as i32 - m, area.abajo() - h as i32 - m)
        }
    };
    Rect {
        x: x.clamp(area.x, area.derecha() - w as i32),
        y: y.clamp(area.y, area.abajo() - h as i32),
        ancho: w,
        alto: h,
    }
}

/// **En el centro del area** (la llamada de una clase del horario, que tiene
/// que verse si o si, como lo pidio el usuario), o donde estaba si ya se
/// veia: crece hacia abajo desde su borde de arriba.
pub fn en_el_centro(
    area: Rect,
    escala_por_cien: u32,
    logico: (u32, u32),
    antes: Option<Rect>,
) -> Rect {
    let w = e(logico.0, escala_por_cien).min(area.ancho);
    let h = e(logico.1, escala_por_cien).min(area.alto);
    let (x, y) = match antes {
        Some(a) => (a.x, a.y),
        None => (
            area.x + (area.ancho - w) as i32 / 2,
            area.y + (area.alto - h) as i32 / 2,
        ),
    };
    Rect {
        x: x.clamp(area.x, area.derecha() - w as i32),
        y: y.clamp(area.y, area.abajo() - h as i32),
        ancho: w,
        alto: h,
    }
}

/// **El reloj** de una llamada o una grabacion: «0:07», «12:34» y, pasada
/// la hora, «1:02:03».
pub fn reloj(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

// --- Las teclas ---------------------------------------------------------------

pub const VK_INTRO: u32 = 0x0D;
pub const VK_ESPACIO: u32 = 0x20;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_A: u32 = 0x41;
pub const VK_M: u32 = 0x4D;
pub const VK_T: u32 = 0x54;

/// Lo que hace una tecla en la llamada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeclaDeLlamada {
    Contestar,
    Colgar,
    Silenciar,
    Altavoz,
    Hablado,
}

/// **Las teclas de la llamada**: sonando, Intro o Espacio contestan y Esc
/// cuelga; en curso, Esc cuelga, M silencia el microfono, A pasa al altavoz
/// y T ensena u oculta lo hablado.
pub fn tecla_de_llamada(vk: u32, sonando: bool) -> Option<TeclaDeLlamada> {
    match (vk, sonando) {
        (VK_INTRO | VK_ESPACIO, true) => Some(TeclaDeLlamada::Contestar),
        (VK_ESCAPE, _) => Some(TeclaDeLlamada::Colgar),
        (VK_M, false) => Some(TeclaDeLlamada::Silenciar),
        (VK_A, false) => Some(TeclaDeLlamada::Altavoz),
        (VK_T, false) => Some(TeclaDeLlamada::Hablado),
        _ => None,
    }
}

/// Lo que hace una tecla mientras se graba.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeclaDeGrabar {
    /// Parar y guardar.
    Parar,
    /// Tirar la nota (con [`Descartar`], a la segunda).
    Descartar,
}

/// **Las teclas de grabar**: Espacio o Intro paran y guardan; Esc descarta.
pub fn tecla_de_grabar(vk: u32) -> Option<TeclaDeGrabar> {
    match vk {
        VK_INTRO | VK_ESPACIO => Some(TeclaDeGrabar::Parar),
        VK_ESCAPE => Some(TeclaDeGrabar::Descartar),
        _ => None,
    }
}

/// **Descartar con Esc pide dos veces**: el primer Esc solo avisa («Esc otra
/// vez para descartar») y el segundo, dentro de [`Descartar::VENTANA_MS`],
/// tira la nota. Pasado ese rato, vuelve a empezar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Descartar {
    armado_en: Option<u64>,
}

impl Descartar {
    /// Lo que espera el segundo Esc.
    pub const VENTANA_MS: u64 = 3_000;

    /// Un Esc en `ahora_ms`: `true` si toca tirar la nota ya.
    pub fn escape(&mut self, ahora_ms: u64) -> bool {
        if self.armado(ahora_ms) {
            self.armado_en = None;
            true
        } else {
            self.armado_en = Some(ahora_ms);
            false
        }
    }

    /// Si el aviso de «otra vez» sigue en pie (para pintarlo).
    pub fn armado(&self, ahora_ms: u64) -> bool {
        self.armado_en
            .is_some_and(|t| ahora_ms.saturating_sub(t) < Self::VENTANA_MS)
    }
}

// --- Posponer -----------------------------------------------------------------

const MINUTO: i64 = 60_000;
const HORA: i64 = 60 * MINUTO;
const DIA: i64 = 24 * HORA;

/// **Posponer un aviso**: lo que ofrece la tarjeta, de lo mas corto a lo
/// mas largo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posponer {
    CincoMinutos,
    UnaHora,
    /// Mañana a las 9:00 (hora local).
    Manana,
}

impl Posponer {
    pub const TODAS: [Posponer; 3] = [Posponer::CincoMinutos, Posponer::UnaHora, Posponer::Manana];

    /// La hora (en ms **locales**) a la que vuelve a avisar si se pospone
    /// en `ahora_local_ms`: siempre en el futuro y en un minuto redondo.
    pub fn hora(self, ahora_local_ms: i64) -> i64 {
        let c = match self {
            Posponer::CincoMinutos => ahora_local_ms + 5 * MINUTO,
            Posponer::UnaHora => ahora_local_ms + HORA,
            Posponer::Manana => (ahora_local_ms.div_euclid(DIA) + 1) * DIA + 9 * HORA,
        };
        c - c.rem_euclid(MINUTO)
    }
}

// --- Botones que caben --------------------------------------------------------

/// **Botones en fila, y en dos si no caben**: para cada ancho de `anchos`,
/// en que fila va (0, 1…) y su `x` desde el borde izquierdo, con `hueco`
/// entre uno y otro. Uno que no cabe ni solo se queda solo en su fila.
pub fn en_filas(ancho: f32, anchos: &[f32], hueco: f32) -> Vec<(usize, f32)> {
    let mut fila = 0;
    let mut x = 0.0f32;
    let mut v = Vec::with_capacity(anchos.len());
    for &a in anchos {
        if x > 0.0 && x + a > ancho {
            fila += 1;
            x = 0.0;
        }
        v.push((fila, x));
        x += a + hueco;
    }
    v
}

/// Cuantas filas salen de [`en_filas`].
pub fn filas(colocados: &[(usize, f32)]) -> usize {
    colocados.iter().map(|(f, _)| f + 1).max().unwrap_or(0)
}

/// **Botones cuadrados pegados a la derecha**: la `x` de cada uno de los
/// `n` de `lado`, con `hueco` entre ellos y `margen` al borde, del primero
/// (el de mas a la izquierda) al ultimo.
pub fn a_la_derecha(ancho: f32, lado: f32, hueco: f32, margen: f32, n: usize) -> Vec<f32> {
    let total = n as f32 * lado + n.saturating_sub(1) as f32 * hueco;
    let x0 = ancho - margen - total;
    (0..n).map(|i| x0 + i as f32 * (lado + hueco)).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };

    #[test]
    fn la_barra_va_abajo_a_la_derecha_junto_a_la_bandeja() {
        let r = en_la_esquina(AREA, 100, BARRA, None);
        assert_eq!((r.ancho, r.alto), (460, 64));
        assert_eq!(r.derecha(), 1920 - 16);
        assert_eq!(r.abajo(), 1040 - 16);
        // Con escala 150 % todo crece igual.
        let r = en_la_esquina(AREA, 150, BARRA, None);
        assert_eq!((r.ancho, r.alto), (690, 96));
        assert_eq!(r.abajo(), 1040 - 24);
    }

    #[test]
    fn movida_crece_hacia_arriba_desde_donde_la_dejo_sin_salirse() {
        let antes = Rect {
            x: 300,
            y: 500,
            ancho: 460,
            alto: 64,
        };
        let r = en_la_esquina(AREA, 100, tamano_de_la_barra(true, false), Some(antes));
        assert_eq!(r.derecha(), antes.derecha());
        assert_eq!(r.abajo(), antes.abajo());
        assert_eq!(r.alto, 64 + PANEL_HABLADO);
        // Pegada arriba: no se sale, baja lo que haga falta.
        let arriba = Rect { y: 0, ..antes };
        let r = en_la_esquina(AREA, 100, tamano_de_la_barra(true, true), Some(arriba));
        assert_eq!(r.y, 0);
        // En otro monitor (x negativa) tambien se queda dentro.
        let izq = Rect { x: -1920, ..AREA };
        let r = en_la_esquina(izq, 100, GRABAR, None);
        assert!(r.x >= -1920 && r.derecha() <= 0);
    }

    #[test]
    fn la_de_una_clase_sale_en_el_centro() {
        let r = en_el_centro(AREA, 100, ENTRANTE, None);
        assert_eq!(r.x, (1920 - 380) / 2);
        assert_eq!(r.y, (1040 - 136) / 2);
        let r2 = en_el_centro(AREA, 100, BARRA, Some(r));
        assert_eq!((r2.x, r2.y), (r.x, r.y));
    }

    #[test]
    fn el_reloj_se_lee_como_el_de_una_llamada() {
        assert_eq!(reloj(0), "0:00");
        assert_eq!(reloj(7_400), "0:07");
        assert_eq!(reloj(754_000), "12:34");
        assert_eq!(reloj(3_723_000), "1:02:03");
    }

    #[test]
    fn las_teclas_de_la_llamada() {
        assert_eq!(
            tecla_de_llamada(VK_INTRO, true),
            Some(TeclaDeLlamada::Contestar)
        );
        assert_eq!(
            tecla_de_llamada(VK_ESPACIO, true),
            Some(TeclaDeLlamada::Contestar)
        );
        // En curso, Espacio no cuelga ni contesta: es para escribir en otra
        // ventana si la barra tuviera el foco por error.
        assert_eq!(tecla_de_llamada(VK_ESPACIO, false), None);
        assert_eq!(
            tecla_de_llamada(VK_ESCAPE, false),
            Some(TeclaDeLlamada::Colgar)
        );
        assert_eq!(
            tecla_de_llamada(VK_ESCAPE, true),
            Some(TeclaDeLlamada::Colgar)
        );
        assert_eq!(
            tecla_de_llamada(VK_M, false),
            Some(TeclaDeLlamada::Silenciar)
        );
        assert_eq!(tecla_de_llamada(VK_M, true), None);
        assert_eq!(tecla_de_llamada(VK_T, false), Some(TeclaDeLlamada::Hablado));
        assert_eq!(tecla_de_llamada(VK_A, false), Some(TeclaDeLlamada::Altavoz));
    }

    #[test]
    fn las_teclas_de_grabar() {
        assert_eq!(tecla_de_grabar(VK_ESPACIO), Some(TeclaDeGrabar::Parar));
        assert_eq!(tecla_de_grabar(VK_INTRO), Some(TeclaDeGrabar::Parar));
        assert_eq!(tecla_de_grabar(VK_ESCAPE), Some(TeclaDeGrabar::Descartar));
        assert_eq!(tecla_de_grabar(VK_M), None);
    }

    #[test]
    fn descartar_pide_dos_esc_seguidos() {
        let mut d = Descartar::default();
        assert!(!d.armado(0));
        assert!(!d.escape(1_000), "el primero solo avisa");
        assert!(d.armado(2_000));
        assert!(d.escape(2_500), "el segundo, a tiempo, descarta");
        assert!(!d.armado(2_600));
        // Pasado el rato, el aviso se va y vuelve a hacer falta dos.
        assert!(!d.escape(10_000));
        assert!(!d.armado(10_000 + Descartar::VENTANA_MS));
        assert!(!d.escape(10_000 + Descartar::VENTANA_MS + 1));
    }

    #[test]
    fn posponer_cinco_minutos_una_hora_o_manana_a_las_nueve() {
        // Las 14:20:30 de un dia cualquiera, en hora local.
        let dia = 20_000 * DIA;
        let ahora = dia + 14 * HORA + 20 * MINUTO + 30_000;
        assert_eq!(
            Posponer::CincoMinutos.hora(ahora),
            dia + 14 * HORA + 25 * MINUTO
        );
        assert_eq!(Posponer::UnaHora.hora(ahora), dia + 15 * HORA + 20 * MINUTO);
        assert_eq!(Posponer::Manana.hora(ahora), dia + DIA + 9 * HORA);
        // A las 23:58, mañana sigue siendo mañana a las 9 y no pasado.
        let tarde = dia + 23 * HORA + 58 * MINUTO;
        assert_eq!(Posponer::Manana.hora(tarde), dia + DIA + 9 * HORA);
        for p in Posponer::TODAS {
            assert!(p.hora(ahora) > ahora);
        }
    }

    #[test]
    fn los_botones_van_en_una_fila_o_en_dos() {
        let v = en_filas(300.0, &[80.0, 80.0, 80.0], 10.0);
        assert_eq!(v, vec![(0, 0.0), (0, 90.0), (0, 180.0)]);
        assert_eq!(filas(&v), 1);
        let v = en_filas(200.0, &[80.0, 80.0, 80.0], 10.0);
        assert_eq!(v, vec![(0, 0.0), (0, 90.0), (1, 0.0)]);
        assert_eq!(filas(&v), 2);
        // Uno mas ancho que todo se queda solo, sin dejar una fila vacia.
        let v = en_filas(100.0, &[150.0, 20.0], 10.0);
        assert_eq!(v, vec![(0, 0.0), (1, 0.0)]);
        assert_eq!(filas(&[]), 0);
    }

    #[test]
    fn los_botones_de_la_barra_se_pegan_a_la_derecha() {
        let xs = a_la_derecha(460.0, 36.0, 6.0, 14.0, 3);
        assert_eq!(xs.len(), 3);
        assert!((xs[2] + 36.0 - (460.0 - 14.0)).abs() < 1e-4);
        assert!((xs[1] - xs[0] - 42.0).abs() < 1e-4);
        assert!(a_la_derecha(460.0, 36.0, 6.0, 14.0, 0).is_empty());
    }
}

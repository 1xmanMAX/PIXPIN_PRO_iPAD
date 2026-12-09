//! **La raya del progreso de un audio, con el raton y el panel tactil** (el
//! dueno, en Windows y sin pantalla tactil: «la barra de lo que suena tiene
//! que dejar cambiar por donde va con el raton y deslizando dos dedos de
//! lado en el panel tactil encima de ella»). Las cuentas, sin nada de
//! pantalla, para todas las rayas de audio de la app: la barra de lo que
//! suena del chat y de Estudiar la clase (`reproductor::Compacta`), la onda
//! de la nota de voz que suena en su burbuja y el reproductor flotante.
//!
//! - **Pinchar en la raya va ahi** ([`ms_en`]) y arrastrar la lleva con el
//!   raton (`reproductor::Gesto::en_la_raya`). La zona que se agarra es mas
//!   alta que la raya pintada ([`agarre`], al menos [`AGARRE_ALTO`]): una
//!   raya de tres pixeles no se acierta.
//! - **Con el raton encima** la raya engorda un poco, sale la bolita y una
//!   burbuja dice el minuto que hay bajo el puntero ([`Mando::sobre`]).
//! - **La rueda de lado** (`WM_MOUSEHWHEEL`, dos dedos de lado en el panel
//!   tactil) y **Mayusculas con la rueda de siempre** avanzan o atrasan
//!   ([`giro_de_lado`], [`Rueda`]): una muesca entera de 120 son
//!   [`MS_POR_MUESCA`], y los poquitos de un panel de precision se suman sin
//!   perderse. La rueda de siempre sin Mayusculas no es de la raya: sigue
//!   moviendo el chat.
//! - **Las flechas** con la raya elegida: ±[`TECLA_MS`] ([`salto_de_tecla`]).

use pindesk_geom::{Punto, Rect};

/// Lo que mide de alto, como poco, la zona que agarra la raya (pixeles
/// logicos).
pub const AGARRE_ALTO: u32 = 18;
/// Lo que la zona sube por encima de la raya pintada y lo que baja por
/// debajo. Baja poco: la raya va en el canto de arriba de la barra y debajo
/// empiezan los iconos de los botones (el de play, a 8 del canto), que se
/// quedan con su clic.
pub const AGARRE_ARRIBA: u32 = 9;
pub const AGARRE_ABAJO: u32 = 6;
/// Lo que la zona se pasa por los lados (el radio de la bolita): el
/// principio y el final se agarran sin apuntar al pixel.
pub const AGARRE_LADO: u32 = 6;
/// El grueso de la raya con el raton encima, entre la fina y la ancha de
/// arrastrar.
pub const RAYA_SOBRE: f32 = 5.0;
/// El radio de la bolita con el raton encima y arrastrando.
pub const BOLITA_SOBRE: f32 = 5.5;
pub const BOLITA_ARRASTRANDO: f32 = 7.0;
/// Una muesca de rueda de Windows (`WHEEL_DELTA`).
pub const MUESCA: i32 = 120;
/// Lo que avanza una muesca entera de lado.
pub const MS_POR_MUESCA: i64 = 5_000;
/// Lo que saltan las flechas.
pub const TECLA_MS: i64 = 5_000;
/// Pasado esto sin girar, el giro siguiente empieza otro: cuenta desde donde
/// va el audio y no desde donde lo dejo el anterior.
pub const RUEDA_PAUSA_MS: u64 = 400;
/// Lo menos que se mueve el audio por un giro: un panel de precision manda
/// muchos poquitos seguidos y no hace falta buscar con cada uno.
pub const RUEDA_MINIMO_MS: i64 = 100;

const VK_IZQUIERDA: u32 = 0x25;
const VK_DERECHA: u32 = 0x27;

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien / 100
}

/// **La zona que agarra** la raya pintada `raya`, en pixeles fisicos: mas
/// alta que ella (al menos [`AGARRE_ALTO`]) y un poco mas ancha.
pub fn agarre(raya: Rect, escala_por_cien: u32) -> Rect {
    let arriba = e(AGARRE_ARRIBA, escala_por_cien);
    let abajo = e(AGARRE_ABAJO, escala_por_cien);
    let lado = e(AGARRE_LADO, escala_por_cien);
    Rect {
        x: raya.x - lado as i32,
        y: raya.y - arriba as i32,
        ancho: raya.ancho + 2 * lado,
        alto: (raya.alto + arriba + abajo).max(e(AGARRE_ALTO, escala_por_cien)),
    }
}

/// **El minuto bajo `x`** en una raya que empieza en `desde` y mide `ancho`:
/// a la izquierda del todo 0 y a la derecha del todo lo que dura, sin
/// salirse. Sin duracion o sin ancho, 0.
pub fn ms_en(x: f32, desde: f32, ancho: f32, duracion_ms: i64) -> i64 {
    if duracion_ms <= 0 || ancho <= 0.0 || x.is_nan() {
        return 0;
    }
    let f = ((x - desde) / ancho).clamp(0.0, 1.0) as f64;
    ((f * duracion_ms as f64).round() as i64).clamp(0, duracion_ms)
}

/// [`ms_en`] con la raya como rectangulo.
pub fn ms_en_la_raya(x: i32, raya: Rect, duracion_ms: i64) -> i64 {
    ms_en(x as f32, raya.x as f32, raya.ancho as f32, duracion_ms)
}

/// Donde cae `ms` en la raya, en `x` (lo contrario de [`ms_en`]).
pub fn x_de(ms: i64, desde: f32, ancho: f32, duracion_ms: i64) -> f32 {
    if duracion_ms <= 0 {
        return desde;
    }
    desde + ancho * (ms as f32 / duracion_ms as f32).clamp(0.0, 1.0)
}

/// **Lo que un giro de rueda lleva de lado**, positivo hacia adelante, o
/// `None` si no es de la raya. La de lado (`horizontal`) va al reves de lo
/// que dice Windows: dos dedos hacia la derecha en el panel tactil llegan
/// como giro NEGATIVO (el contenido sigue a los dedos), y la raya tiene que
/// ir hacia donde van los dedos; la de siempre solo con Mayusculas, y hacia
/// abajo es adelante (como Mayusculas con la rueda en cualquier lista
/// ancha de Windows). Sin Mayusculas la de siempre no es de la raya.
pub fn giro_de_lado(delta: i32, horizontal: bool, mayusculas: bool) -> Option<i32> {
    if delta == 0 {
        return None;
    }
    (horizontal || mayusculas).then(|| delta.saturating_neg())
}

/// **Lo que salta una tecla** con la raya elegida: ← atrasa y → adelanta
/// [`TECLA_MS`]. Con Ctrl, Alt o Mayusculas no es de la raya (seleccionar,
/// moverse por palabras...).
pub fn salto_de_tecla(vk: u32, shift: bool, ctrl: bool, alt: bool) -> Option<i64> {
    if shift || ctrl || alt {
        return None;
    }
    match vk {
        VK_IZQUIERDA => Some(-TECLA_MS),
        VK_DERECHA => Some(TECLA_MS),
        _ => None,
    }
}

/// `posicion_ms` movido `delta_ms`, dentro de [0, lo que dura].
pub fn saltar(posicion_ms: i64, delta_ms: i64, duracion_ms: i64) -> i64 {
    posicion_ms
        .saturating_add(delta_ms)
        .clamp(0, duracion_ms.max(0))
}

/// **La rueda de lado, sumada**. Un giro seguido de otro (menos de
/// [`RUEDA_PAUSA_MS`] entre los dos) cuenta desde donde dejo el anterior y
/// no desde la posicion que dice el reproductor, que va con retraso tras
/// buscar: si no, los poquitos de un panel de precision se pisarian y no
/// avanzaria. Lo que se pasa de los cantos no se guarda: al volver, vuelve
/// en el acto.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rueda {
    base_ms: i64,
    acumulado_ms: f64,
    ultimo: Option<u64>,
    dicho_ms: Option<i64>,
}

impl Rueda {
    /// Un giro de `delta` ([`giro_de_lado`]) a la hora `ahora_ms`, con el
    /// audio en `posicion_ms` de `duracion_ms`. Devuelve a donde ir, si hay
    /// que moverse ya.
    pub fn girar(
        &mut self,
        delta: i32,
        ahora_ms: u64,
        posicion_ms: i64,
        duracion_ms: i64,
    ) -> Option<i64> {
        if duracion_ms <= 0 || delta == 0 {
            return None;
        }
        let seguido = self
            .ultimo
            .is_some_and(|t| ahora_ms.saturating_sub(t) <= RUEDA_PAUSA_MS);
        if !seguido {
            self.base_ms = posicion_ms.clamp(0, duracion_ms);
            self.acumulado_ms = 0.0;
            self.dicho_ms = None;
        }
        self.ultimo = Some(ahora_ms);
        self.acumulado_ms += delta as f64 * MS_POR_MUESCA as f64 / MUESCA as f64;
        let destino = (self.base_ms as f64 + self.acumulado_ms).clamp(0.0, duracion_ms as f64);
        self.acumulado_ms = destino - self.base_ms as f64;
        let destino = destino.round() as i64;
        let antes = self.dicho_ms.unwrap_or(self.base_ms);
        let en_un_canto = destino == 0 || destino == duracion_ms;
        if destino == antes || ((destino - antes).abs() < RUEDA_MINIMO_MS && !en_un_canto) {
            return None;
        }
        self.dicho_ms = Some(destino);
        Some(destino)
    }

    /// Se olvida el giro (se pulso otra cosa, cambio lo que suena).
    pub fn olvidar(&mut self) {
        *self = Rueda::default();
    }
}

/// **Lo que se recuerda de una raya** entre evento y evento: el raton encima,
/// la rueda sumada, si la raya esta elegida para las flechas y, en el chat,
/// la onda de la nota de voz que suena (donde se pinto por ultima vez).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mando {
    /// El raton, si esta en la zona que agarra la raya.
    pub sobre: Option<Punto>,
    pub rueda: Rueda,
    /// Elegida con un clic en ella: ← y → la mueven.
    pub foco: bool,
    /// La onda de la nota de voz que suena, como se pinto (la zona que se
    /// pincha y la raya de la que salen los minutos, que es la misma).
    pub onda: Option<Rect>,
}

impl Mando {
    /// El raton en `p`, con `agarres` las zonas que agarran ahora. Dice si
    /// cambio algo de lo que se pinta (entrar, salir o moverse encima: la
    /// burbuja va con el puntero).
    pub fn mover(&mut self, p: Punto, agarres: &[Rect]) -> bool {
        let nuevo = agarres.iter().any(|r| r.contiene(p)).then_some(p);
        let cambio = nuevo != self.sobre;
        self.sobre = nuevo;
        cambio
    }

    /// Si el raton esta encima de `zona`.
    pub fn sobre_en(&self, zona: Rect) -> Option<Punto> {
        self.sobre.filter(|p| zona.contiene(*p))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn raya() -> Rect {
        Rect {
            x: 100,
            y: 50,
            ancho: 200,
            alto: 3,
        }
    }

    #[test]
    fn pinchar_en_la_raya_va_al_minuto_de_ese_punto_sin_salirse() {
        assert_eq!(ms_en_la_raya(100, raya(), 60_000), 0);
        assert_eq!(ms_en_la_raya(200, raya(), 60_000), 30_000);
        assert_eq!(ms_en_la_raya(300, raya(), 60_000), 60_000);
        assert_eq!(ms_en_la_raya(150, raya(), 60_000), 15_000);
        // Fuera de la raya, el canto mas cercano.
        assert_eq!(ms_en_la_raya(40, raya(), 60_000), 0);
        assert_eq!(ms_en_la_raya(900, raya(), 60_000), 60_000);
        // Sin duracion o sin ancho, el principio.
        assert_eq!(ms_en_la_raya(200, raya(), 0), 0);
        assert_eq!(ms_en(5.0, 0.0, 0.0, 60_000), 0);
        assert_eq!(ms_en(f32::NAN, 0.0, 10.0, 60_000), 0);
    }

    #[test]
    fn el_minuto_y_su_punto_van_y_vuelven() {
        for ms in [0, 7_000, 30_000, 59_999, 60_000] {
            let x = x_de(ms, 100.0, 200.0, 60_000);
            assert!((ms_en(x, 100.0, 200.0, 60_000) - ms).abs() <= 150, "{ms}");
        }
        assert_eq!(x_de(90_000, 100.0, 200.0, 60_000), 300.0);
        assert_eq!(x_de(5_000, 100.0, 200.0, 0), 100.0);
    }

    #[test]
    fn la_zona_que_agarra_es_mas_alta_y_algo_mas_ancha_que_la_raya() {
        let z = agarre(raya(), 100);
        assert!(z.alto >= AGARRE_ALTO);
        assert!(z.y < raya().y && z.abajo() > raya().abajo());
        assert!(z.x < raya().x && z.derecha() > raya().derecha());
        // Con la pantalla al 150 % crece igual.
        let z = agarre(raya(), 150);
        assert!(z.alto >= AGARRE_ALTO * 3 / 2);
        // Una raya muy fina sigue dando al menos el alto minimo.
        let fina = Rect { alto: 1, ..raya() };
        assert!(agarre(fina, 100).alto >= AGARRE_ALTO);
    }

    #[test]
    fn la_rueda_de_lado_es_de_la_raya_y_la_de_siempre_solo_con_mayusculas() {
        // Dos dedos a la derecha (giro negativo) es adelante.
        assert_eq!(giro_de_lado(-120, true, false), Some(120));
        assert_eq!(giro_de_lado(30, true, true), Some(-30));
        // Mayusculas con la rueda hacia abajo (negativa) es adelante.
        assert_eq!(giro_de_lado(-120, false, true), Some(120));
        assert_eq!(giro_de_lado(120, false, true), Some(-120));
        // Sin Mayusculas, la de siempre mueve el chat.
        assert_eq!(giro_de_lado(120, false, false), None);
        assert_eq!(giro_de_lado(0, true, false), None);
    }

    #[test]
    fn una_muesca_entera_son_cinco_segundos_sin_salirse() {
        let mut r = Rueda::default();
        assert_eq!(r.girar(MUESCA, 0, 10_000, 60_000), Some(15_000));
        // Seguida, cuenta desde la anterior aunque el reproductor aun diga
        // la posicion de antes.
        assert_eq!(r.girar(MUESCA, 50, 10_000, 60_000), Some(20_000));
        assert_eq!(r.girar(-3 * MUESCA, 100, 10_000, 60_000), Some(5_000));
        assert_eq!(r.girar(-MUESCA, 150, 5_000, 60_000), Some(0));
        // Ya en el canto no se pide otra vez ir al mismo sitio.
        assert_eq!(r.girar(-MUESCA, 200, 0, 60_000), None);
        // Lo que se paso del canto no se guarda: vuelve en el acto.
        assert_eq!(r.girar(MUESCA, 250, 0, 60_000), Some(5_000));
    }

    #[test]
    fn los_poquitos_de_un_panel_de_precision_se_suman_sin_perderse() {
        let mut r = Rueda::default();
        let mut ultimo = None;
        let mut pedidos = 0;
        // Una muesca entera en 120 trocitos de 1.
        for i in 0..120u64 {
            if let Some(ms) = r.girar(1, i * 5, 30_000, 60_000) {
                ultimo = Some(ms);
                pedidos += 1;
            }
        }
        assert_eq!(ultimo, Some(35_000));
        // Sin buscar en cada trocito (42 ms cada uno; el minimo es 100).
        assert!(pedidos < 120, "{pedidos}");
        // Un trocito solo no mueve el audio todavia.
        let mut r = Rueda::default();
        assert_eq!(r.girar(1, 0, 30_000, 60_000), None);
        assert_eq!(r.girar(2, 5, 30_000, 60_000), Some(30_125));
    }

    #[test]
    fn tras_una_pausa_el_giro_cuenta_desde_donde_va_el_audio() {
        let mut r = Rueda::default();
        assert_eq!(r.girar(MUESCA, 0, 10_000, 60_000), Some(15_000));
        // El audio siguio sonando: el giro de despues sale de ahi.
        assert_eq!(
            r.girar(MUESCA, RUEDA_PAUSA_MS + 1, 22_000, 60_000),
            Some(27_000)
        );
        // Sin duracion no hay a donde ir.
        assert_eq!(r.girar(MUESCA, 5_000, 0, 0), None);
        r.olvidar();
        assert_eq!(r, Rueda::default());
    }

    #[test]
    fn las_flechas_saltan_cinco_segundos_y_con_modificadores_no() {
        assert_eq!(
            salto_de_tecla(VK_IZQUIERDA, false, false, false),
            Some(-5_000)
        );
        assert_eq!(salto_de_tecla(VK_DERECHA, false, false, false), Some(5_000));
        assert_eq!(salto_de_tecla(VK_DERECHA, true, false, false), None);
        assert_eq!(salto_de_tecla(VK_IZQUIERDA, false, true, false), None);
        assert_eq!(salto_de_tecla(0x26, false, false, false), None);
        assert_eq!(saltar(3_000, -5_000, 60_000), 0);
        assert_eq!(saltar(58_000, 5_000, 60_000), 60_000);
        assert_eq!(saltar(10_000, 5_000, 60_000), 15_000);
    }

    #[test]
    fn el_raton_encima_se_apunta_solo_dentro_de_lo_que_agarra() {
        let mut m = Mando::default();
        let z = agarre(raya(), 100);
        let dentro = Punto { x: 150, y: 51 };
        assert!(m.mover(dentro, &[z]));
        assert_eq!(m.sobre, Some(dentro));
        // El mismo punto no cambia nada; otro dentro si (la burbuja va con el).
        assert!(!m.mover(dentro, &[z]));
        assert!(m.mover(Punto { x: 160, y: 51 }, &[z]));
        assert_eq!(m.sobre_en(z), Some(Punto { x: 160, y: 51 }));
        assert!(m.mover(Punto { x: 160, y: 200 }, &[z]));
        assert_eq!(m.sobre, None);
        assert!(!m.mover(Punto { x: 160, y: 200 }, &[z]));
        assert_eq!(m.sobre_en(z), None);
    }
}

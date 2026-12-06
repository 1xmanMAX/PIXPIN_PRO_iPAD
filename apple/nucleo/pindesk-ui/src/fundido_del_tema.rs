//! **El cambio de claro a oscuro, con un fundido** (Android cadd92c8,
//! `FundidoDelTema.kt`, 3-dic-2026, el usuario: «mas fluidez y pulido, como
//! Telegram»).
//!
//! Al cambiar el modo —el de Windows, el ☀/☾ o el de Aurora— la ventana
//! abierta saltaba de un juego de colores al otro en un fotograma. Ahora los
//! colores **pasan** de uno a otro en [`DURACION_MS`], todos a la vez y con
//! **un solo progreso** de 0 a 1 del que sale el juego entero
//! ([`Mezclable::mezclar`]).
//!
//! - Solo los **colores**: lo que no es un color cambia de golpe. Y al
//!   entrar o salir de **Cosmos**, salto: su papel va sobre un cielo que
//!   aparece o se va de una vez, y fundir hacia el se veria como un destello.
//! - **Sin animar** con el ahorro de animaciones ([`animar`]): salto.
//! - **Una ventana nueva no se funde**: arranca ya en su tema
//!   ([`Fundido::nuevo`]).
//! - Si el modo cambia otra vez a medio fundido, el nuevo parte de **lo que
//!   se ve en ese momento**, sin saltos.
//!
//! Sin reloj propio: quien lo usa le pasa los ms de un reloj que no salta
//! hacia atras, y asi las pruebas son deterministas.

/// Lo que dura el fundido.
pub const DURACION_MS: u64 = 300;

/// **Pura**: si el cambio de colores se anima o salta de golpe. `quieta`:
/// las animaciones apagadas (el ahorro, las de Windows); `cosmos`: se entra
/// o se sale del tema Cosmos.
pub fn animar(quieta: bool, cosmos: bool) -> bool {
    !quieta && !cosmos
}

/// Lo que se puede fundir: un juego de colores.
pub trait Mezclable: Clone {
    /// El camino de `a` a `b` a `t` (de 0 a 1): en 0 es `a` y en 1 es `b`.
    fn mezclar(a: &Self, b: &Self, t: f32) -> Self;
}

/// **Pura**: un color RGBA (de 0 a 1) a `t` del camino de `a` a `b`.
pub fn mezclar_rgba(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// La curva del fundido: la «rapido al salir, suave al llegar» de Material
/// (`FastOutSlowInEasing`, la Bezier cubica 0,4 0 0,2 1), como el movil.
pub fn curva(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    // x(u) y y(u) de la Bezier con P1 = (0,4, 0) y P2 = (0,2, 1); se busca
    // la u de x(u) = t por biseccion (x crece siempre) y se da y(u).
    let bezier = |p1: f32, p2: f32, u: f32| {
        let v = 1.0 - u;
        3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if bezier(0.4, 0.2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier(0.0, 1.0, (lo + hi) / 2.0)
}

/// El tema que se ve y, si se esta fundiendo, desde que colores y desde
/// cuando.
#[derive(Debug, Clone)]
pub struct Fundido<T> {
    hacia: T,
    desde: Option<(T, u64)>,
}

impl<T: Mezclable> Fundido<T> {
    /// Una ventana nueva: ya en su tema, sin fundido.
    pub fn nuevo(tema: T) -> Self {
        Self {
            hacia: tema,
            desde: None,
        }
    }

    /// **Cambia el tema** a `nuevo` en `ahora_ms`. Con `animar`, se funde
    /// desde lo que se ve ahora (tambien a medio fundido); sin el, salta.
    pub fn cambiar(&mut self, nuevo: T, ahora_ms: u64, animar: bool) {
        self.desde = animar.then(|| (self.visto(ahora_ms), ahora_ms));
        self.hacia = nuevo;
    }

    /// Lo andado del fundido (0 a 1, ya con la curva); 1 sin fundido.
    pub fn progreso(&self, ahora_ms: u64) -> f32 {
        match &self.desde {
            None => 1.0,
            Some((_, inicio)) => {
                let t = ahora_ms.saturating_sub(*inicio) as f32 / DURACION_MS as f32;
                curva(t)
            }
        }
    }

    /// Si todavia se esta fundiendo en `ahora_ms`.
    pub fn animando(&self, ahora_ms: u64) -> bool {
        self.progreso(ahora_ms) < 1.0
    }

    /// **Los colores que se ven** en `ahora_ms`.
    pub fn visto(&self, ahora_ms: u64) -> T {
        match &self.desde {
            Some((desde, _)) if self.animando(ahora_ms) => {
                T::mezclar(desde, &self.hacia, self.progreso(ahora_ms))
            }
            _ => self.hacia.clone(),
        }
    }

    /// Adonde va (o donde esta, sin fundido).
    pub fn destino(&self) -> &T {
        &self.hacia
    }

    /// Suelta el de antes cuando ya acabo: lo que se ve es el destino tal
    /// cual. Se llama una vez por vuelta.
    pub fn al_dia(&mut self, ahora_ms: u64) {
        if !self.animando(ahora_ms) {
            self.desde = None;
        }
    }

    /// Cuanto puede dormir el bucle antes del siguiente paso (un fotograma
    /// mientras se funde), o `None` si no hay fundido.
    pub fn ms_hasta(&self, ahora_ms: u64) -> Option<u32> {
        self.animando(ahora_ms)
            .then_some(crate::desliz::DESLIZ_FOTOGRAMA_MS)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un juego de un solo color, como el fondo del chat.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Fondo([f32; 4]);

    impl Mezclable for Fondo {
        fn mezclar(a: &Self, b: &Self, t: f32) -> Self {
            Fondo(mezclar_rgba(a.0, b.0, t))
        }
    }

    const CLARO: Fondo = Fondo([1.0, 1.0, 1.0, 1.0]);
    const OSCURO: Fondo = Fondo([0.0, 0.0, 0.0, 1.0]);

    #[test]
    fn mezclar_en_cero_medio_y_uno() {
        assert_eq!(Fondo::mezclar(&CLARO, &OSCURO, 0.0), CLARO);
        assert_eq!(Fondo::mezclar(&CLARO, &OSCURO, 0.5).0, [0.5, 0.5, 0.5, 1.0]);
        assert_eq!(Fondo::mezclar(&CLARO, &OSCURO, 1.0), OSCURO);
        // Fuera de 0..1 no se pasa (caso negativo).
        assert_eq!(Fondo::mezclar(&CLARO, &OSCURO, 2.0), OSCURO);
    }

    #[test]
    fn la_curva_sale_rapido_y_llega_suave() {
        assert_eq!(curva(0.0), 0.0);
        assert_eq!(curva(1.0), 1.0);
        assert!((curva(0.5) - 0.7743).abs() < 0.01, "{}", curva(0.5));
        let mut antes = 0.0;
        for i in 1..=20 {
            let v = curva(i as f32 / 20.0);
            assert!(v >= antes, "siempre hacia delante");
            antes = v;
        }
    }

    #[test]
    fn al_cambiar_de_modo_los_colores_pasan_por_en_medio_y_acaban_en_el_nuevo() {
        // Determinista: el reloj y si se anima los da la prueba, no el
        // ahorro de este equipo (Android 34ff3e63: la prueba dependia de
        // la gama medida del telefono y a veces solo veia el final).
        assert!(animar(false, false), "aqui toca animar");
        let mut f = Fundido::nuevo(CLARO);
        assert_eq!(f.visto(0), CLARO);
        assert!(!f.animando(0), "una ventana nueva no se funde");
        f.cambiar(OSCURO, 1000, animar(false, false));
        assert_eq!(
            f.visto(1000),
            CLARO,
            "en el instante del cambio, lo de antes"
        );
        let medio = f.visto(1000 + DURACION_MS / 2).0[0];
        assert!(
            medio > 0.0 && medio < 1.0,
            "a medio fundido, en medio: {medio}"
        );
        assert!(f.animando(1000 + DURACION_MS - 1));
        assert_eq!(f.visto(1000 + DURACION_MS), OSCURO);
        assert!(!f.animando(1000 + DURACION_MS));
        assert_eq!(
            f.ms_hasta(1000 + DURACION_MS),
            None,
            "acabado, no despierta"
        );
        f.al_dia(1000 + DURACION_MS);
        assert_eq!(f.visto(5000), OSCURO);
    }

    #[test]
    fn con_las_animaciones_quietas_o_con_cosmos_salta() {
        assert!(!animar(true, false));
        assert!(!animar(false, true));
        let mut f = Fundido::nuevo(CLARO);
        f.cambiar(OSCURO, 1000, animar(true, false));
        assert_eq!(f.visto(1000), OSCURO, "salto inmediato");
        assert!(!f.animando(1000));
        assert_eq!(f.ms_hasta(1000), None);
    }

    #[test]
    fn otro_cambio_a_medio_fundido_parte_de_lo_que_se_ve() {
        let mut f = Fundido::nuevo(CLARO);
        f.cambiar(OSCURO, 0, true);
        let a_medias = f.visto(100);
        f.cambiar(CLARO, 100, true);
        assert_eq!(f.visto(100), a_medias, "sin saltos al volver");
        assert_eq!(f.visto(100 + DURACION_MS), CLARO);
    }
}

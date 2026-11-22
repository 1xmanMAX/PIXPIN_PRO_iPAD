//! **El paseo como un juego de bloques, en cuentas puras** (12-nov-2026,
//! `CampoDeVision.kt`, `OjoDePezReal.kt` y `MandosDeJuego.kt` de Android
//! 0.210, 1dfc436e, 878b8546 y 5eddc8ea): el campo de vision natural y el de
//! los ajustes (60 a 110 grados), el ojo de pez curvo de verdad, el ojo que
//! no salta en una escalera, el balanceo al andar, el campo que se abre al
//! correr, la planta en que se esta, la brujula y el rotulo de lo que se
//! mira.

use std::f64::consts::PI;

/// **El campo de vision del paseo**: se da para el **lado corto** de la
/// pantalla y el largo sale de las proporciones; solo si el largo pasaria de
/// su tope (una proyeccion recta estira demasiado los bordes) se recorta.
pub struct CampoDeVision;

impl CampoDeVision {
    /// Los grados del lado corto y el tope del largo del paso natural.
    pub const NATURAL: (f64, f64) = (60.0, 100.0);
    /// El campo a mano (los ajustes del paseo): de «normal» a «Quake Pro».
    pub const LIBRE_MIN: i32 = 60;
    pub const LIBRE_MAX: i32 = 110;

    fn tangente_corta(corto: f64, largo_max: f64, ancho: u32, alto: u32) -> f64 {
        let (a, b) = (f64::from(ancho.max(1)), f64::from(alto.max(1)));
        let proporcion = a.max(b) / a.min(b);
        (corto.to_radians() / 2.0)
            .tan()
            .min((largo_max.to_radians() / 2.0).tan() / proporcion)
    }

    /// El campo vertical (radianes) cuando la tangente de medio campo del
    /// lado corto es `t`.
    pub fn vertical_de(t: f64, ancho: u32, alto: u32) -> f64 {
        let (a, b) = (f64::from(ancho.max(1)), f64::from(alto.max(1)));
        2.0 * (if b > a { t * b / a } else { t }).atan()
    }

    pub fn ajustar(grados: i32) -> i32 {
        grados.clamp(Self::LIBRE_MIN, Self::LIBRE_MAX)
    }

    /// El tope del lado largo crece con el campo por la recta de los pasos
    /// de Android (60 → 100, 75 → 112, 90 → 124; 110 → 140).
    pub fn largo_max(grados: i32) -> f64 {
        100.0 + f64::from(Self::ajustar(grados) - 60) * 0.8
    }

    pub fn tangente_corta_de(grados: i32, ancho: u32, alto: u32) -> f64 {
        Self::tangente_corta(
            f64::from(Self::ajustar(grados)),
            Self::largo_max(grados),
            ancho,
            alto,
        )
    }

    /// **El campo vertical** (radianes, el que quiere la camara) con
    /// `grados` en el lado corto.
    pub fn vertical(grados: i32, ancho: u32, alto: u32) -> f64 {
        Self::vertical_de(Self::tangente_corta_de(grados, ancho, alto), ancho, alto)
    }

    /// Cuanto se ve de grande respecto del natural (1: igual; 0,6: cabe mas).
    pub fn aumento(grados: i32, ancho: u32, alto: u32) -> f64 {
        Self::tangente_corta(Self::NATURAL.0, Self::NATURAL.1, ancho, alto)
            / Self::tangente_corta_de(grados, ancho, alto)
    }

    /// El campo horizontal (radianes) de uno `vertical`.
    pub fn horizontal(vertical: f64, ancho: u32, alto: u32) -> f64 {
        2.0 * ((vertical / 2.0).tan() * f64::from(ancho.max(1)) / f64::from(alto.max(1))).atan()
    }
}

/// **El ojo de pez de verdad** (curvo, estereografico): se pinta una vista
/// recta mas abierta y una pasada a pantalla completa la curva. Para cada
/// pixel de la pantalla, de que punto del lienzo sale ([`Curva::fuente`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curva {
    /// tan(θe/2) y tan(θe), con θe el angulo de la esquina al eje.
    pub t: f64,
    pub tan_esquina: f64,
    /// Lo que miden medio ancho y medio alto respecto de media diagonal.
    pub kx: f64,
    pub ky: f64,
}

/// Los grados que abarca el ojo de pez de esquina a esquina.
pub const DIAGONAL: f64 = 150.0;

impl Curva {
    pub fn para(ancho: u32, alto: u32) -> Curva {
        Curva::con_diagonal(ancho, alto, DIAGONAL)
    }

    pub fn con_diagonal(ancho: u32, alto: u32, diagonal: f64) -> Curva {
        let (a, b) = (f64::from(ancho.max(1)), f64::from(alto.max(1)));
        let d = a.hypot(b);
        let esquina = diagonal.clamp(60.0, 170.0).to_radians() / 2.0;
        Curva {
            t: (esquina / 2.0).tan(),
            tan_esquina: esquina.tan(),
            kx: a / d,
            ky: b / d,
        }
    }

    /// **De la pantalla al lienzo**: el punto (x, y) de la pantalla (de -1 a
    /// 1) sale de este punto del lienzo. La cuenta del sombreador.
    pub fn fuente(&self, x: f64, y: f64) -> [f64; 2] {
        let r2 = (x * self.kx).powi(2) + (y * self.ky).powi(2);
        let s = 2.0 * self.t / ((1.0 - r2 * self.t * self.t) * self.tan_esquina);
        [x * s, y * s]
    }

    /// **Del lienzo a la pantalla** (la inversa).
    pub fn pantalla(&self, x: f64, y: f64) -> [f64; 2] {
        let (rx, ry) = (
            x * self.kx * self.tan_esquina,
            y * self.ky * self.tan_esquina,
        );
        let r = rx.hypot(ry);
        if r < 1e-12 {
            return [0.0, 0.0];
        }
        let s = 1.0 / ((1.0 + (1.0 + r * r).sqrt()) * self.t) * self.tan_esquina;
        [x * s, y * s]
    }

    /// El campo vertical (radianes) de la vista recta que va al lienzo.
    pub fn vertical_de_la_fuente(&self) -> f64 {
        2.0 * (self.tan_esquina * self.ky).atan()
    }

    /// Lo que se ve de arriba abajo (radianes).
    pub fn vertical(&self) -> f64 {
        4.0 * (self.t * self.ky).atan()
    }

    /// Cuanto se estira el centro del lienzo (2,4 a 150 grados).
    pub fn estirado(&self) -> f64 {
        self.tan_esquina / (2.0 * self.t)
    }

    /// Lo que va al sombreador: (T², 2T / tan θe, kx, ky).
    pub fn uniformes(&self) -> [f32; 4] {
        [
            (self.t * self.t) as f32,
            (2.0 * self.t / self.tan_esquina) as f32,
            self.kx as f32,
            self.ky as f32,
        ]
    }
}

/// **Correr como en un juego de bloques** (21-nov-2026, `MandosDeJuego.Carrera`
/// de Android 878b8546): se empieza con dos empujones seguidos hacia delante
/// (el segundo antes de [`Carrera::VENTANA_MS`] de soltar el primero: dos
/// toques de W) o con `a_fondo` (el joystick en el borde; en el teclado,
/// Ctrl), y se sigue corriendo, aunque se suelte Ctrl, hasta que se deja de
/// ir hacia delante o se agacha uno.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Carrera {
    pub corriendo: bool,
    empujando: bool,
    soltado: Option<u64>,
}

impl Carrera {
    pub const VENTANA_MS: u64 = 300;

    /// Con `avance` (-1..1) a los `ahora` ms: si se corre.
    pub fn actualizar(&mut self, avance: f64, a_fondo: bool, ahora: u64, agachado: bool) -> bool {
        let adelante = avance >= 0.5;
        if adelante
            && !self.empujando
            && self
                .soltado
                .is_some_and(|s| ahora >= s && ahora - s <= Self::VENTANA_MS)
        {
            self.corriendo = true;
        }
        if !adelante && self.empujando {
            self.soltado = Some(ahora);
        }
        self.empujando = adelante;
        if a_fondo && adelante {
            self.corriendo = true;
        }
        if avance < 0.3 || agachado {
            self.corriendo = false;
        }
        self.corriendo
    }

    pub fn soltar(&mut self) {
        *self = Carrera::default();
    }
}

/// **Arrancar y frenar** (`MandosDeJuego.Empuje` de Android): lo que se manda
/// de verdad se acerca a lo pedido con una curva exponencial
/// ([`Empuje::ARRANCAR`] s para dos tercios; frenando, [`Empuje::FRENAR`]),
/// igual a 30 que a 120 fotogramas por segundo. Por debajo de un 1 % se da
/// por parado (el visor deja de pintar).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Empuje {
    pub avance: f64,
    pub lado: f64,
}

impl Empuje {
    pub const ARRANCAR: f64 = 0.09;
    pub const FRENAR: f64 = 0.06;
    pub const PARADO: f64 = 0.01;

    pub fn paso(&mut self, avance: f64, lado: f64, dt: f64) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let frena =
            avance * avance + lado * lado < self.avance * self.avance + self.lado * self.lado;
        let k = 1.0 - (-dt / if frena { Self::FRENAR } else { Self::ARRANCAR }).exp();
        self.avance += (avance - self.avance) * k;
        self.lado += (lado - self.lado) * k;
        if avance == 0.0
            && lado == 0.0
            && self.avance.abs() < Self::PARADO
            && self.lado.abs() < Self::PARADO
        {
            self.parar();
        }
    }

    pub fn parar(&mut self) {
        *self = Empuje::default();
    }

    /// Si aun se mueve (sin nada pulsado, frenando).
    pub fn en_marcha(&self) -> bool {
        self.avance != 0.0 || self.lado != 0.0
    }
}

/// La sensibilidad al mirar: de 0,4 al doble de la de siempre.
pub const SENSIBILIDAD_MIN: f64 = 0.4;
pub const SENSIBILIDAD_MAX: f64 = 2.0;

pub fn sensibilidad(s: f64) -> f64 {
    if s.is_finite() {
        s.clamp(SENSIBILIDAD_MIN, SENSIBILIDAD_MAX)
    } else {
        1.0
    }
}

/// **El ojo sin saltos**: al subir un peldano los pies suben de golpe y el
/// ojo con ellos; el ojo que se ensena alcanza al de verdad en un momento
/// ([`OjoSuave::TIEMPO`] s para dos tercios). Solo cuando el cambio es de los
/// que se suavizan (pisando antes y despues, o al agacharse).
#[derive(Debug, Clone, Copy, Default)]
pub struct OjoSuave {
    antes: Option<f64>,
    pub falta: f64,
}

impl OjoSuave {
    pub const TIEMPO: f64 = 0.07;

    pub fn seguir(&mut self, ojo: f64, suave: bool, dt: f64, tope: f64) -> f64 {
        let Some(antes) = self.antes else {
            self.antes = Some(ojo);
            self.falta = 0.0;
            return ojo;
        };
        if suave {
            self.falta -= ojo - antes;
        }
        self.antes = Some(ojo);
        if dt > 0.0 {
            self.falta *= (-dt / Self::TIEMPO).exp();
        }
        self.falta = self.falta.clamp(-tope, tope);
        if self.falta.abs() < tope * 1e-4 {
            self.falta = 0.0;
        }
        ojo + self.falta
    }

    pub fn olvidar(&mut self) {
        *self = OjoSuave::default();
    }
}

/// **El vaiven de andar**: con cada zancada el ojo sube y baja y se va a un
/// lado y a otro; corriendo algo mas. Entra y sale poco a poco.
#[derive(Debug, Clone, Copy, Default)]
pub struct Balanceo {
    fase: f64,
    fuerza: f64,
}

impl Balanceo {
    pub const ZANCADA: f64 = 1.5;
    pub const ALTO: f64 = 0.022;
    pub const ANCHO: f64 = 0.012;

    /// `andado`: metros en planta de este fotograma; `pisando`: andando por
    /// el suelo. Devuelve (lado, alto) en metros.
    pub fn paso(
        &mut self,
        andado: f64,
        pisando: bool,
        corriendo: bool,
        dt: f64,
        activo: bool,
    ) -> (f64, f64) {
        if !activo {
            self.fuerza = 0.0;
            return (0.0, 0.0);
        }
        let anda = pisando && dt > 0.0 && andado / dt > 0.3;
        let quiere = if anda {
            if corriendo { 1.4 } else { 1.0 }
        } else {
            0.0
        };
        if dt > 0.0 {
            self.fuerza += (quiere - self.fuerza) * (1.0 - (-dt / 0.12).exp());
        }
        if self.fuerza < 1e-3 {
            self.fuerza = 0.0;
            if !anda {
                self.fase = 0.0;
            }
            return (0.0, 0.0);
        }
        if anda {
            self.fase += andado / Self::ZANCADA;
            self.fase -= self.fase.floor();
        }
        let s = (2.0 * PI * self.fase).sin();
        (
            s * Self::ANCHO * self.fuerza,
            -s.abs() * Self::ALTO * self.fuerza,
        )
    }
}

/// **Al correr el campo se abre un poco**: la tangente de medio campo por
/// hasta [`Patada::MAS`], en una decima de segundo.
#[derive(Debug, Clone, Copy, Default)]
pub struct Patada {
    pub cuanto: f64,
}

impl Patada {
    pub const MAS: f64 = 0.08;

    /// Por cuanto se multiplica la tangente de medio campo (1: nada).
    pub fn paso(&mut self, corriendo: bool, dt: f64) -> f64 {
        if dt > 0.0 {
            self.cuanto +=
                (f64::from(u8::from(corriendo)) - self.cuanto) * (1.0 - (-dt / 0.1).exp());
        }
        if self.cuanto < 1e-3 {
            self.cuanto = 0.0;
        }
        if self.cuanto > 1.0 - 1e-3 {
            self.cuanto = 1.0;
        }
        1.0 + Self::MAS * self.cuanto
    }
}

/// El campo vertical abierto por la [`Patada`] (`k`: lo que multiplica la
/// tangente).
pub fn abierto(vertical: f64, k: f64) -> f64 {
    2.0 * ((vertical / 2.0).tan() * k).atan()
}

/// Lo que el pavimento puede ir sobre o bajo la cota del nivel (m).
pub const HOLGURA_DE_NIVEL: f64 = 0.3;

/// **En que planta se esta**: la mas alta a los pies o por debajo (nombre y
/// cota en metros), o `None`.
pub fn nivel(niveles: &[(String, f64)], cota_de_los_pies: f64) -> Option<String> {
    niveles
        .iter()
        .filter(|n| n.1.is_finite() && n.1 <= cota_de_los_pies + HOLGURA_DE_NIVEL)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|n| n.0.trim().to_string())
        .filter(|n| !n.is_empty())
}

/// Hacia donde se mira, como en una brujula: grados desde el norte (+Y del
/// modelo) en el sentido del reloj. `rumbo`: el del paseo, desde +X contra
/// el reloj, en radianes.
pub fn brujula(rumbo: f64) -> f64 {
    (90.0 - rumbo.to_degrees()).rem_euclid(360.0)
}

/// De 0 a 7: N, NE, E, SE, S, SO, O, NO.
pub fn cardinal(rumbo: f64) -> usize {
    (((brujula(rumbo) + 22.5) / 45.0).floor() as usize) % 8
}

/// «Muro · Basico 20 cm»: la categoria y el nombre de lo que se mira, sin
/// repetir y sin pasarse de largo.
pub fn rotulo(categoria: &str, nombre: &str, largo: usize) -> String {
    let (c, n) = (categoria.trim(), nombre.trim());
    let t = if n.is_empty() || n.eq_ignore_ascii_case(c) {
        c.to_string()
    } else if c.is_empty() {
        n.to_string()
    } else {
        format!("{c} · {n}")
    };
    if t.chars().count() > largo {
        let corto: String = t.chars().take(largo.saturating_sub(1)).collect();
        format!("{}…", corto.trim_end())
    } else {
        t
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dos_toques_de_w_o_ctrl_corren_y_se_sigue_hasta_soltar() {
        let mut c = Carrera::default();
        assert!(!c.actualizar(1.0, false, 1000, false));
        assert!(!c.actualizar(0.0, false, 1100, false));
        assert!(
            c.actualizar(1.0, false, 1250, false),
            "el segundo toque, 150 ms despues"
        );
        assert!(
            c.actualizar(0.6, false, 3000, false),
            "sigue mientras va adelante"
        );
        assert!(!c.actualizar(0.0, false, 3100, false), "al soltar, no");
        // Dos toques separados por mas de 300 ms no son correr.
        assert!(!c.actualizar(1.0, false, 5000, false));
        c.actualizar(0.0, false, 5100, false);
        assert!(!c.actualizar(1.0, false, 5600, false));
        // Ctrl corre; soltandolo se sigue; agachado o hacia atras, no.
        let mut c = Carrera::default();
        assert!(c.actualizar(1.0, true, 0, false));
        assert!(c.actualizar(1.0, false, 16, false));
        assert!(!c.actualizar(-1.0, true, 32, false));
        assert!(!c.actualizar(1.0, true, 48, true));
    }

    #[test]
    fn arrancar_y_frenar_tienen_su_curva_igual_a_cualquier_ritmo() {
        let tras = |segundos: f64, fps: u32, pide: f64, mut e: Empuje| {
            for _ in 0..(segundos * fps as f64).round() as u32 {
                e.paso(pide, 0.0, 1.0 / fps as f64);
            }
            e
        };
        let a = tras(0.1, 60, 1.0, Empuje::default()).avance;
        assert!((0.55..0.8).contains(&a), "{a}");
        assert!((0.95..=1.0).contains(&tras(0.3, 60, 1.0, Empuje::default()).avance));
        let v30 = tras(0.2, 30, 1.0, Empuje::default()).avance;
        let v60 = tras(0.2, 60, 1.0, Empuje::default()).avance;
        let v120 = tras(0.2, 120, 1.0, Empuje::default()).avance;
        assert!((v30 - v60).abs() < 1e-9 && (v120 - v60).abs() < 1e-9);
        // Frenar: parado del todo, cero exacto.
        let f = tras(0.3, 60, 0.0, tras(1.0, 60, 1.0, Empuje::default()));
        assert_eq!(f.avance, 0.0);
        assert!(!f.en_marcha());
        // Caso negativo: un paso sin tiempo no cambia nada.
        let mut e = Empuje::default();
        e.paso(1.0, 0.0, 0.0);
        assert!(!e.en_marcha());
    }

    #[test]
    fn el_campo_natural_es_el_del_lado_corto() {
        // De pie (1080 × 1920), 60 grados en horizontal; tumbado, igual.
        let v = CampoDeVision::vertical(60, 1080, 1920);
        let h = CampoDeVision::horizontal(v, 1080, 1920);
        assert!((h.to_degrees() - 60.0).abs() < 1e-6, "{}", h.to_degrees());
        let v2 = CampoDeVision::vertical(60, 1920, 1080);
        assert!((v2.to_degrees() - 60.0).abs() < 1e-6);
        // Muy alargada (1080 × 2340): el largo no pasa de 100, y el corto baja.
        let v4 = CampoDeVision::vertical(60, 1080, 2340);
        assert!((v4.to_degrees() - 100.0).abs() < 1e-6);
        // Una pantalla de 16:9: el largo no pasa de 100 grados.
        let v3 = CampoDeVision::vertical(60, 1920, 1080);
        assert!(CampoDeVision::horizontal(v3, 1920, 1080).to_degrees() <= 100.0 + 1e-6);
        // A mano: de 60 a 110, y lo de fuera, al borde.
        assert_eq!(CampoDeVision::ajustar(30), 60);
        assert_eq!(CampoDeVision::ajustar(200), 110);
        assert!(CampoDeVision::vertical(110, 1920, 1080) > CampoDeVision::vertical(90, 1920, 1080));
        assert!((CampoDeVision::aumento(60, 1920, 1080) - 1.0).abs() < 1e-9);
        assert!(CampoDeVision::aumento(90, 1080, 1080) < 0.7);
        assert_eq!(CampoDeVision::largo_max(110), 140.0);
    }

    #[test]
    fn el_ojo_de_pez_lleva_centro_al_centro_y_esquina_a_esquina() {
        let c = Curva::para(1920, 1080);
        assert_eq!(c.fuente(0.0, 0.0), [0.0, 0.0]);
        let e = c.fuente(1.0, 1.0);
        assert!(
            (e[0] - 1.0).abs() < 1e-9 && (e[1] - 1.0).abs() < 1e-9,
            "{e:?}"
        );
        // La inversa deshace la ida.
        for (x, y) in [(0.3, -0.2), (0.9, 0.4), (-0.6, -0.95)] {
            let f = c.fuente(x, y);
            let p = c.pantalla(f[0], f[1]);
            assert!((p[0] - x).abs() < 1e-9 && (p[1] - y).abs() < 1e-9);
        }
        // Se ve mas que con la vista recta de su centro, y el centro se estira.
        assert!(c.vertical() < c.vertical_de_la_fuente());
        assert!((c.estirado() - 2.4).abs() < 0.2, "{}", c.estirado());
        let u = c.uniformes();
        assert!(u[0] > 0.0 && u[1] > 0.0 && (u[2] * u[2] + u[3] * u[3] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn el_ojo_no_salta_en_un_peldano_pero_si_al_caer() {
        let mut o = OjoSuave::default();
        assert_eq!(o.seguir(1.7, true, 0.016, 0.5), 1.7);
        // Sube un peldano de 0,18: el ojo ensenado se queda abajo y alcanza.
        let a = o.seguir(1.88, true, 0.016, 0.5);
        assert!(a < 1.86 && a > 1.7, "{a}");
        let mut b = a;
        for _ in 0..30 {
            b = o.seguir(1.88, true, 0.016, 0.5);
        }
        assert!((b - 1.88).abs() < 1e-3);
        // Caso negativo: cayendo, el ojo va con el cuerpo.
        let mut q = OjoSuave::default();
        q.seguir(5.0, false, 0.016, 0.5);
        assert_eq!(q.seguir(4.0, false, 0.016, 0.5), 4.0);
    }

    #[test]
    fn el_balanceo_solo_andando_y_la_patada_al_correr() {
        let mut b = Balanceo::default();
        let mut max = 0.0f64;
        for _ in 0..120 {
            let (_, alto) = b.paso(0.05, true, false, 0.016, true);
            max = max.max(-alto);
        }
        assert!(max > 0.01 && max <= Balanceo::ALTO + 1e-9);
        // Parado o apagado, nada.
        let mut p = Balanceo::default();
        assert_eq!(p.paso(0.0, true, false, 0.016, true), (0.0, 0.0));
        assert_eq!(p.paso(0.05, true, false, 0.016, false), (0.0, 0.0));
        let mut k = Patada::default();
        for _ in 0..60 {
            k.paso(true, 0.016);
        }
        assert!((k.paso(true, 0.016) - (1.0 + Patada::MAS)).abs() < 1e-9);
        assert!(abierto(1.0, 1.08) > 1.0);
    }

    #[test]
    fn la_brujula_la_planta_y_el_rotulo() {
        // Mirando a +Y: norte; a +X: este; a -X: oeste.
        assert_eq!(cardinal(PI / 2.0), 0);
        assert_eq!(cardinal(0.0), 2);
        assert_eq!(cardinal(PI), 6);
        assert!((brujula(0.0) - 90.0).abs() < 1e-9);
        let n = vec![
            ("Planta baja".to_string(), 0.0),
            ("Planta 1".to_string(), 3.0),
        ];
        assert_eq!(nivel(&n, 3.1).as_deref(), Some("Planta 1"));
        assert_eq!(nivel(&n, 2.8).as_deref(), Some("Planta 1"));
        assert_eq!(nivel(&n, 1.0).as_deref(), Some("Planta baja"));
        assert_eq!(nivel(&n, -2.0), None);
        assert_eq!(rotulo("Muro", "Básico 20 cm", 56), "Muro · Básico 20 cm");
        assert_eq!(rotulo("Muro", "muro", 56), "Muro");
        assert_eq!(rotulo("", "Puerta", 56), "Puerta");
        assert_eq!(rotulo("Muro", "abcdefghij", 8), "Muro ·…");
        assert_eq!(sensibilidad(9.0), SENSIBILIDAD_MAX);
        assert_eq!(sensibilidad(f64::NAN), 1.0);
    }
}

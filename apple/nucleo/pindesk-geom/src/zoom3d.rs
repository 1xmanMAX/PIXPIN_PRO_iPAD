//! **Acercar el modelo 3D sin ir y venir** (21-nov-2026, el usuario, con un
//! Revit en el visor de Windows: «el zoom con el pellizco del panel tactil va
//! y viene, como un parpadeo constante» y «es demasiado sensible: un pellizco
//! pequeno mueve muchisimo»). Cuentas puras para la ventana del modelo
//! (`pindesk_cad::ventana3d`), probadas sin pantalla.
//!
//! **Por que iba y venia.** La rueda acercaba el destino de la camara
//! alrededor del punto bajo el cursor (el objetivo se acerca a ese punto en
//! linea recta, `factor` veces, y la distancia se multiplica por `factor`),
//! y cada fotograma la camara iba hacia el destino con el objetivo en linea
//! recta y la distancia en logaritmo. Las dos cosas no van al mismo paso: a
//! medio camino el punto bajo el cursor no estaba quieto, se iba y volvia; y
//! el pellizco manda decenas de pasos por segundo, cada uno con su animacion
//! a medias: un vaiven continuo. Ahora:
//!
//! - el objetivo va con el peso de [`peso_del_objetivo`], el que corresponde
//!   a la distancia en logaritmo: si lo que falta es acercarse alrededor de
//!   un punto, ese punto no se mueve en ningun fotograma ([`acercar_hacia`]);
//! - el pellizco no se anima: cada paso se aplica en el acto (como mover con
//!   dos dedos), y la rueda de un raton sigue animada, ya sin vaiven.
//!
//! **Por que era tan sensible.** Cada 120 unidades de rueda eran un 20 %,
//! fuera una muesca del raton o el pellizco del panel, que Windows manda
//! como rueda con Ctrl en pasos pequenos y muy seguidos. En Android el
//! pellizco es la razon de las distancias entre los dedos
//! (`ScaleGestureDetector`, `zoom(1 / factor)`): separarlos al doble acerca
//! justo el doble. Aqui no se ven los dedos, solo la rueda: con la emulacion
//! de Windows, separarlos al doble son del orden de mil unidades, y con
//! [`PELLIZCO_POR_120`] eso queda en menos del doble; ademas ningun paso
//! suelto pasa de [`PELLIZCO_PASO_MAX`]. La muesca del raton sigue en
//! [`MUESCA`] (como antes), con tope de [`MUESCAS_MAX`] por mensaje.

/// Lo que acerca una muesca de la rueda del raton (120 unidades).
pub const MUESCA: f64 = 1.2;
/// Las muescas que cuentan de un solo mensaje (una rueda libre manda muchas).
pub const MUESCAS_MAX: f64 = 3.0;
/// Lo que acerca el pellizco del panel tactil por cada 120 unidades.
pub const PELLIZCO_POR_120: f64 = 1.07;
/// Lo mas que acerca (o aleja) un solo paso del pellizco.
pub const PELLIZCO_PASO_MAX: f64 = 1.12;
/// Tras un paso del pellizco, cuanto se siguen tomando por suyos los que
/// lleguen (alguno puede venir de 120 justos) y se pinta como en marcha (el
/// modelo barato no va y viene entre paso y paso), en ms.
pub const PELLIZCO_SIGUE_MS: u64 = 350;

/// El factor de una muesca del raton: `delta` en unidades de rueda (120 por
/// muesca; positivo, acercar). Menor que 1 acerca (es lo que se multiplica la
/// distancia).
pub fn factor_de_muesca(delta: i32) -> f64 {
    let muescas = (delta as f64 / 120.0).clamp(-MUESCAS_MAX, MUESCAS_MAX);
    MUESCA.powf(-muescas)
}

/// El factor de un paso del pellizco del panel tactil (ver [`factor_de_muesca`]).
pub fn factor_de_pellizco(delta: i32) -> f64 {
    let max = PELLIZCO_PASO_MAX.ln();
    let l = (-(delta as f64) / 120.0 * PELLIZCO_POR_120.ln()).clamp(-max, max);
    l.exp()
}

/// Un paso de la rueda sobre el modelo: lo que se multiplica la distancia y
/// si es del pellizco (se aplica en el acto) o de una muesca (se anima).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paso {
    pub factor: f64,
    pub pellizco: bool,
}

/// **Muesca o pellizco**: Windows manda las dos cosas como rueda con Ctrl
/// (ver `que_rueda` de la ventana del plano). Un raton da 120 justos (o sus
/// multiplos); el panel tactil, pasos pequenos. Lo que llegue poco despues
/// de un paso pequeno es del mismo pellizco.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rueda3d {
    /// Hasta cuando (ms) lo que llegue es del pellizco.
    pellizco_hasta: Option<u64>,
}

impl Rueda3d {
    /// Un mensaje de rueda de `delta` unidades a los `ahora` ms.
    pub fn paso(&mut self, delta: i32, ahora: u64) -> Paso {
        let seguido = self.pellizcando(ahora);
        let pellizco = delta % 120 != 0 || seguido;
        if pellizco {
            self.pellizco_hasta = Some(ahora + PELLIZCO_SIGUE_MS);
        }
        Paso {
            factor: if pellizco {
                factor_de_pellizco(delta)
            } else {
                factor_de_muesca(delta)
            },
            pellizco,
        }
    }

    /// Si se esta pellizcando (el ultimo paso fue hace nada).
    pub fn pellizcando(&self, ahora: u64) -> bool {
        self.pellizco_hasta.is_some_and(|h| ahora < h)
    }
}

/// **El peso del objetivo** cuando la distancia va, en logaritmo, una
/// fraccion `k` del camino de `d0` a `d1` (`razon` = `d1 / d0`): el que deja
/// quieto el punto alrededor del que se acerca. Con la misma distancia, `k`.
pub fn peso_del_objetivo(razon: f64, k: f64) -> f64 {
    if !razon.is_finite() || razon <= 0.0 || (razon - 1.0).abs() < 1e-9 {
        return k;
    }
    (1.0 - razon.powf(k)) / (1.0 - razon)
}

/// **Acercar `factor` veces dejando quieto `fijo`** (`factor` < 1 acerca):
/// el objetivo y la distancia nuevos de una camara que mira a `objetivo`
/// desde `dist`.
pub fn acercar(objetivo: [f64; 3], dist: f64, factor: f64, fijo: [f64; 3]) -> ([f64; 3], f64) {
    let factor = factor.clamp(1e-3, 1e3);
    let o = std::array::from_fn(|i| fijo[i] + (objetivo[i] - fijo[i]) * factor);
    (o, (dist * factor).max(1e-4))
}

/// **Un fotograma del camino** de (`objetivo`, `dist`) a (`a_objetivo`,
/// `a_dist`), una fraccion `k`: la distancia en logaritmo y el objetivo con
/// su [`peso_del_objetivo`]. Si lo que falta es un [`acercar`] alrededor de
/// un punto, ese punto se queda en su sitio de la pantalla en cada fotograma.
pub fn acercar_hacia(
    objetivo: [f64; 3],
    dist: f64,
    a_objetivo: [f64; 3],
    a_dist: f64,
    k: f64,
) -> ([f64; 3], f64) {
    let d = (dist.ln() + (a_dist.ln() - dist.ln()) * k).exp();
    let p = peso_del_objetivo(a_dist / dist, k);
    let o = std::array::from_fn(|i| objetivo[i] + (a_objetivo[i] - objetivo[i]) * p);
    (o, d)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Hacia donde se ve `p` desde una camara que mira a `objetivo` desde
    /// `dist`, siempre en la misma direccion `f`: con la direccion, el
    /// pixel (la orientacion no cambia al acercar).
    fn direccion(objetivo: [f64; 3], dist: f64, f: [f64; 3], p: [f64; 3]) -> [f64; 3] {
        let ojo: [f64; 3] = std::array::from_fn(|i| objetivo[i] - f[i] * dist);
        let v: [f64; 3] = std::array::from_fn(|i| p[i] - ojo[i]);
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / l)
    }

    fn lejos(a: [f64; 3], b: [f64; 3]) -> f64 {
        (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn el_punto_bajo_el_cursor_no_se_mueve_en_toda_la_animacion() {
        let f = [0.48, -0.6, -0.64];
        let (mut o, mut d) = ([0.0, 0.0, 0.0], 50.0);
        let fijo = [5.0, -3.0, 2.0];
        let antes = direccion(o, d, f, fijo);
        // Tres muescas seguidas en el mismo sitio, sin esperar a que llegue.
        let (mut ao, mut ad) = (o, d);
        for _ in 0..3 {
            (ao, ad) = acercar(ao, ad, factor_de_muesca(120), fijo);
            for _ in 0..4 {
                (o, d) = acercar_hacia(o, d, ao, ad, 0.35);
                let ahora = direccion(o, d, f, fijo);
                assert!(lejos(antes, ahora) < 1e-9, "{antes:?} {ahora:?}");
            }
        }
        for _ in 0..60 {
            (o, d) = acercar_hacia(o, d, ao, ad, 0.35);
            assert!(lejos(antes, direccion(o, d, f, fijo)) < 1e-9);
        }
        // Y llega a donde iba.
        assert!(lejos(o, ao) < 1e-6 && (d / ad - 1.0).abs() < 1e-6);
        // Caso negativo: el objetivo en linea recta (lo de antes) se iba.
        let (o0, d0) = ([0.0; 3], 50.0);
        let (o1, d1) = acercar(o0, d0, 0.5, fijo);
        let k = 0.35;
        let recto: [f64; 3] = std::array::from_fn(|i| o0[i] + (o1[i] - o0[i]) * k);
        let dk = (d0.ln() + (d1.ln() - d0.ln()) * k).exp();
        assert!(lejos(antes, direccion(recto, dk, f, fijo)) > 1e-3);
    }

    #[test]
    fn sin_acercar_el_camino_es_el_de_siempre() {
        assert_eq!(peso_del_objetivo(1.0, 0.35), 0.35);
        assert_eq!(peso_del_objetivo(f64::NAN, 0.35), 0.35);
        let (o, d) = acercar_hacia([0.0; 3], 10.0, [10.0, 0.0, 0.0], 10.0, 0.5);
        assert!((o[0] - 5.0).abs() < 1e-12 && (d - 10.0).abs() < 1e-12);
        // En los extremos, de donde se sale y a donde se llega.
        assert!(peso_del_objetivo(0.3, 0.0).abs() < 1e-12);
        assert!((peso_del_objetivo(0.3, 1.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn la_muesca_sigue_como_antes_y_el_pellizco_es_suave() {
        // Una muesca: un 20 %; tres de golpe como mucho.
        assert!((factor_de_muesca(120) - 1.0 / 1.2).abs() < 1e-12);
        assert!((factor_de_muesca(-120) - 1.2).abs() < 1e-12);
        assert!((factor_de_muesca(120 * 10) - factor_de_muesca(360)).abs() < 1e-12);
        // Separar los dedos al doble (unas mil unidades, en pasos de 20): no
        // mas del doble, y tampoco casi nada.
        let total: f64 = (0..50).map(|_| factor_de_pellizco(20)).product();
        let veces = 1.0 / total;
        assert!(veces > 1.4 && veces <= 2.0, "{veces}");
        // Un paso suelto enorme no salta.
        assert!(1.0 / factor_de_pellizco(5000) <= PELLIZCO_PASO_MAX + 1e-12);
        assert!(factor_de_pellizco(-5000) <= PELLIZCO_PASO_MAX + 1e-12);
        // Sin moverse, nada.
        assert_eq!(factor_de_pellizco(0), 1.0);
    }

    #[test]
    fn muesca_o_pellizco() {
        let mut r = Rueda3d::default();
        // El raton: 120 justos, animado.
        let p = r.paso(120, 0);
        assert!(!p.pellizco && !r.pellizcando(10));
        // El panel: pasos pequenos; y uno de 120 justo detras, tambien suyo.
        assert!(r.paso(18, 1000).pellizco);
        assert!(r.pellizcando(1100));
        let p = r.paso(120, 1100);
        assert!(p.pellizco && (p.factor - factor_de_pellizco(120)).abs() < 1e-12);
        // Caso negativo: pasado el rato, una muesca vuelve a ser del raton.
        assert!(!r.paso(-240, 1100 + PELLIZCO_SIGUE_MS + 1).pellizco);
    }
}

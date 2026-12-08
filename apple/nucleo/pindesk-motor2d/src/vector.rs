//! Vectores 2D en coma flotante.
//!
//! El resto del proyecto trabaja en pixeles fisicos enteros (`pindesk_geom`),
//! pero un trazo a mano necesita subpixel: media docena de operaciones sobre
//! `f32` es todo lo que hace falta, y son cuarenta lineas. Traer una libreria
//! de algebra para esto seria mas dependencia que codigo.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Punto2 {
    pub x: f32,
    pub y: f32,
}

impl Punto2 {
    pub const fn nuevo(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn sumar(self, otro: Punto2) -> Punto2 {
        Punto2::nuevo(self.x + otro.x, self.y + otro.y)
    }

    pub fn restar(self, otro: Punto2) -> Punto2 {
        Punto2::nuevo(self.x - otro.x, self.y - otro.y)
    }

    pub fn escalar(self, k: f32) -> Punto2 {
        Punto2::nuevo(self.x * k, self.y * k)
    }

    /// El perpendicular en sentido horario: la base del grosor de un trazo,
    /// que se dibuja desplazando la linea central a un lado y al otro.
    pub fn perpendicular(self) -> Punto2 {
        Punto2::nuevo(self.y, -self.x)
    }

    pub fn producto(self, otro: Punto2) -> f32 {
        self.x * otro.x + self.y * otro.y
    }

    pub fn longitud(self) -> f32 {
        self.producto(self).sqrt()
    }

    pub fn distancia(self, otro: Punto2) -> f32 {
        self.restar(otro).longitud()
    }

    /// Unitario. Un vector de longitud cero se queda como esta: normalizarlo
    /// daria NaN, y un NaN dentro de una geometria la borra entera de la
    /// pantalla sin ningun error visible.
    pub fn unitario(self) -> Punto2 {
        let l = self.longitud();
        if l <= f32::EPSILON {
            self
        } else {
            self.escalar(1.0 / l)
        }
    }

    /// Interpolacion lineal: `t=0` da este punto, `t=1` da el otro.
    pub fn hacia(self, otro: Punto2, t: f32) -> Punto2 {
        self.sumar(otro.restar(self).escalar(t))
    }

    /// Este punto desplazado `distancia` en la direccion dada.
    pub fn proyectar(self, direccion: Punto2, distancia: f32) -> Punto2 {
        self.sumar(direccion.escalar(distancia))
    }

    /// Girado `angulo` radianes alrededor de `centro`.
    pub fn girar(self, centro: Punto2, angulo: f32) -> Punto2 {
        let (s, c) = angulo.sin_cos();
        let d = self.restar(centro);
        Punto2::nuevo(centro.x + d.x * c - d.y * s, centro.y + d.x * s + d.y * c)
    }
}

/// Distancia de un punto al SEGMENTO ab (no a la recta infinita).
///
/// La diferencia importa: con la recta, un punto a un kilometro mas alla del
/// final de una linea corta "tocaria" la linea. Es la base del hit-test.
pub fn distancia_a_segmento(p: Punto2, a: Punto2, b: Punto2) -> f32 {
    let ab = b.restar(a);
    let largo2 = ab.producto(ab);
    if largo2 <= f32::EPSILON {
        // Segmento degenerado: es un punto.
        return p.distancia(a);
    }
    // Proyeccion escalar de ap sobre ab, sujeta a [0,1] para no salirse.
    let t = (p.restar(a).producto(ab) / largo2).clamp(0.0, 1.0);
    p.distancia(a.sumar(ab.escalar(t)))
}

/// `distancia_a_segmento(p, a, b) <= umbral` **sin raiz** (Android
/// 2fe381f8, matematica de los algoritmos).
///
/// Para saber si una distancia no pasa de un umbral basta comparar sus
/// cuadrados. El picado, la goma y la bolita lo preguntan en cada tramo de
/// cada trazo bajo el raton. Las cuentas son las de
/// [`distancia_a_segmento`] hasta el vector que va al punto mas cercano, asi
/// que su cuadrado es el mismo numero; solo cambia como se compara, y en el
/// borde se hace la cuenta de siempre (ver [`cerca_de`]). Responde
/// exactamente lo mismo.
pub fn cerca_del_segmento(p: Punto2, a: Punto2, b: Punto2, umbral: f32) -> bool {
    let ab = b.restar(a);
    let largo2 = ab.producto(ab);
    if largo2 <= f32::EPSILON {
        return cerca_de(p.restar(a), umbral);
    }
    let t = (p.restar(a).producto(ab) / largo2).clamp(0.0, 1.0);
    cerca_de(p.restar(a.sumar(ab.escalar(t))), umbral)
}

/// `d.longitud() <= u` comparando cuadrados. Con coma flotante los dos lados
/// pueden diferir en el ultimo bit, asi que **solo se decide por los
/// cuadrados lejos del borde**: si `d²` cae cerca de `u²`, o algo no es un
/// numero normal (umbral negativo o diminuto, infinitos, NaN), se hace la
/// cuenta de siempre, con raiz.
pub fn cerca_de(d: Punto2, u: f32) -> bool {
    let d2 = d.producto(d);
    let u2 = u * u;
    // u > 1e-18: u² es un numero normal (los subnormales pierden precision);
    // y nada de infinitos ni NaN.
    if u > 1e-18 && u2 < f32::MAX && d2 < f32::MAX {
        if d2 < u2 * (1.0 - MARGEN_DEL_BORDE) {
            return true;
        }
        if d2 > u2 * (1.0 + MARGEN_DEL_BORDE) {
            return false;
        }
    }
    d2.sqrt() <= u
}

/// Lo que se aparta del borde para fiarse de los cuadrados: muy por encima
/// del error de redondeo de `f32` (unos 6e-8).
const MARGEN_DEL_BORDE: f32 = 1e-4;

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Android 2fe381f8: `cerca_del_segmento` responde lo mismo que
    /// `distancia_a_segmento(..) <= umbral`. Puntos y umbrales al azar
    /// (semilla fija), muchos justo en el borde, y los raros: segmentos de
    /// un punto, umbrales negativos, cero, diminutos, infinitos y NaN.
    #[test]
    fn cerca_del_segmento_da_lo_mismo_que_la_distancia_con_raiz() {
        let mut semilla = 42u64;
        let mut azar = || {
            semilla = semilla
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((semilla >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        };
        let raros = [
            0.0,
            -1.0,
            1e-20,
            1e-30,
            f32::INFINITY,
            f32::NAN,
            f32::MAX,
            1e19,
        ];
        for vuelta in 0..200_000 {
            let escala = [1.0, 1000.0, 1e-3, 1e6][vuelta % 4];
            let mut q = || Punto2::nuevo(azar() * escala, azar() * escala);
            let (p, a) = (q(), q());
            let b = if vuelta % 7 == 0 { a } else { q() };
            let d = distancia_a_segmento(p, a, b);
            let umbral = match vuelta % 5 {
                // Justo en el borde, y un bit a cada lado.
                0 => d,
                1 => f32::from_bits(d.to_bits().wrapping_add(1)),
                2 => f32::from_bits(d.to_bits().saturating_sub(1)),
                3 => raros[(vuelta / 5) % raros.len()],
                _ => azar().abs() * escala * 2.0,
            };
            assert_eq!(
                cerca_del_segmento(p, a, b, umbral),
                d <= umbral,
                "{p:?} {a:?} {b:?} {umbral}"
            );
        }
    }

    #[test]
    fn el_perpendicular_forma_angulo_recto() {
        let v = Punto2::nuevo(3.0, 4.0);
        assert_eq!(v.producto(v.perpendicular()), 0.0);
        assert_eq!(v.longitud(), v.perpendicular().longitud());
    }

    #[test]
    fn normalizar_el_vector_cero_no_produce_nan() {
        // Un NaN aqui se propaga a la geometria y el elemento desaparece de
        // la pantalla sin error ninguno: el fallo mas dificil de diagnosticar.
        let u = Punto2::nuevo(0.0, 0.0).unitario();
        assert!(u.x.is_finite() && u.y.is_finite());
    }

    #[test]
    fn la_distancia_al_segmento_no_es_la_distancia_a_la_recta() {
        let a = Punto2::nuevo(0.0, 0.0);
        let b = Punto2::nuevo(10.0, 0.0);
        // Sobre la recta pero MUY lejos del segmento: la distancia debe
        // medirse al extremo, no ser cero.
        let lejos = Punto2::nuevo(1000.0, 0.0);
        assert_eq!(distancia_a_segmento(lejos, a, b), 990.0);
        // Y en medio, la perpendicular de siempre.
        assert_eq!(distancia_a_segmento(Punto2::nuevo(5.0, 3.0), a, b), 3.0);
    }

    #[test]
    fn un_segmento_degenerado_mide_como_punto() {
        let a = Punto2::nuevo(2.0, 2.0);
        assert_eq!(distancia_a_segmento(Punto2::nuevo(2.0, 5.0), a, a), 3.0);
    }

    #[test]
    fn girar_un_cuarto_de_vuelta_lleva_el_eje_x_al_eje_y() {
        let p = Punto2::nuevo(1.0, 0.0);
        let g = p.girar(Punto2::nuevo(0.0, 0.0), std::f32::consts::FRAC_PI_2);
        assert!(g.x.abs() < 1e-6, "x deberia ser ~0, es {}", g.x);
        assert!((g.y - 1.0).abs() < 1e-6, "y deberia ser ~1, es {}", g.y);
    }

    #[test]
    fn interpolar_a_los_extremos_da_los_extremos() {
        let a = Punto2::nuevo(1.0, 2.0);
        let b = Punto2::nuevo(9.0, 6.0);
        assert_eq!(a.hacia(b, 0.0), a);
        assert_eq!(a.hacia(b, 1.0), b);
        assert_eq!(a.hacia(b, 0.5), Punto2::nuevo(5.0, 4.0));
    }
}

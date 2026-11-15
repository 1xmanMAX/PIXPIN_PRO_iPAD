//! **Lo comun de la geometria** de `lector-ifc` y `lector-rvt`, para que
//! cada mejora viva una vez:
//!
//! - [`dispersion`]: un `BuildHasher` rapido (multiplicar y girar, con un
//!   multiplicador secreto por proceso) para los mapas de claves chicas;
//! - [`redondear`]: `x.round() as i64` sin libm, igual bit a bit;
//! - [`orejas`]: triangular poligonos por orejas (las dos variantes que
//!   usan los lectores, que dan triangulos distintos y no se mezclan);
//! - [`aristas`]: soldar vertices por una clave y quedarse con los lados
//!   que marcan la forma;
//! - [`paleta`]: el color de una clase IFC cuando no hay material;
//! - [`paso`]: los reales de un archivo STEP.
//!
//! Sin dependencias y sin `unsafe`: lo usan tambien Android y Wasm.

#![forbid(unsafe_code)]

pub mod aristas;
pub mod dispersion;
pub mod orejas;
pub mod paleta;
pub mod paso;

/// `x.round() as i64` sin llamar a libm (en x86-64 base no hay `roundsd` y
/// `round` es una funcion; en los mapas de vertices por posicion se lleva
/// buena parte del tiempo). Da **lo mismo** para todo `x`: la parte entera
/// se corta con la conversion (que si es una instruccion) y la fraccion,
/// que es exacta, decide si se sube o se baja medio. Satura igual y un NaN
/// da 0.
#[inline]
pub fn redondear(x: f64) -> i64 {
    let t = x as i64;
    let f = x - t as f64;
    if f >= 0.5 {
        t.saturating_add(1)
    } else if f <= -0.5 {
        t.saturating_sub(1)
    } else {
        t
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn redondear_como_round() {
        let mut casos = vec![
            0.0,
            -0.0,
            0.5,
            -0.5,
            1.5,
            2.5,
            -2.5,
            0.499_999_999_999_999_94,
            -0.499_999_999_999_999_94,
            4_503_599_627_370_495.5,
            4_503_599_627_370_497.0,
            9.3e18,
            -9.3e18,
            9_223_372_036_854_775_807.0,
            f64::MAX,
            f64::MIN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            f64::MIN_POSITIVE,
            f64::EPSILON,
        ];
        let mut x = 1e-9f64;
        while x < 1e20 {
            for d in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                casos.push(x + d);
                casos.push(-x + d);
                casos.push(f64::from_bits(x.to_bits() + 1));
                casos.push(f64::from_bits(x.to_bits() - 1));
            }
            x *= 1.37;
        }
        for x in casos {
            assert_eq!(redondear(x), x.round() as i64, "{x:e}");
        }
    }
}

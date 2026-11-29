//! **Medir entre dos puntos** (Android 0.256, `MedidaEntrePuntos.kt`; el
//! usuario: «ver que punto esta mas alto o mas bajo y cuanto»): se toca A y
//! luego B (el raton se pega al punto mas cercano) y sale la distancia
//! horizontal, la inclinada, el desnivel con su signo (B − A), la
//! pendiente en % y el azimut de A a B. Se encadenan: cada punto tocado
//! mide desde el anterior. Sin cota en alguno, solo lo de la planta.

use crate::cuentas;
use crate::puntos::Punto;

/// Lo medido de `desde` a `hasta`: metros; `desnivel`, cota de B − cota de
/// A; `pendiente` en % (`None` en la misma vertical); `azimut` en grados
/// desde el norte, en el sentido de las agujas.
#[derive(Debug, Clone, PartialEq)]
pub struct Medida {
    pub desde: Punto,
    pub hasta: Punto,
    pub horizontal: f64,
    pub inclinada: Option<f64>,
    pub desnivel: Option<f64>,
    pub pendiente: Option<f64>,
    pub azimut: f64,
}

pub fn de(a: &Punto, b: &Punto) -> Medida {
    let h = (b.este - a.este).hypot(b.norte - a.norte);
    let dz = cuentas::desnivel(a, b);
    Medida {
        desde: a.clone(),
        hasta: b.clone(),
        horizontal: h,
        inclinada: dz.map(|d| h.hypot(d)),
        desnivel: dz,
        pendiente: dz.filter(|_| h > 1e-9).map(|d| d / h * 100.0),
        azimut: cuentas::azimut(b.norte - a.norte, b.este - a.este),
    }
}

/// Las medidas de una cadena de puntos tocados en orden: A→B, B→C...
pub fn cadena(puntos: &[Punto]) -> Vec<Medida> {
    puntos.windows(2).map(|w| de(&w[0], &w[1])).collect()
}

/// La distancia horizontal de toda la cadena.
pub fn total(medidas: &[Medida]) -> f64 {
    medidas.iter().map(|m| m.horizontal).sum()
}

/// El de `candidatos` mas cercano a (`este`, `norte`) en la planta, a menos
/// de `radio` metros.
pub fn cercano(candidatos: &[Punto], este: f64, norte: f64, radio: f64) -> Option<&Punto> {
    let d = |p: &Punto| (p.este - este).hypot(p.norte - norte);
    candidatos
        .iter()
        .min_by(|a, b| d(a).total_cmp(&d(b)))
        .filter(|p| d(p) <= radio)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::reglas::pruebas::p;

    #[test]
    fn medir_horizontal_inclinada_desnivel_pendiente_y_azimut() {
        let a = p("A", 1000.0, 2000.0, Some(100.0), "");
        let b = p("B", 1003.0, 2004.0, Some(99.0), "");
        let m = de(&a, &b);
        assert!((m.horizontal - 5.0).abs() < 1e-12);
        assert!((m.inclinada.unwrap() - 26f64.sqrt()).abs() < 1e-12);
        assert!(
            (m.desnivel.unwrap() + 1.0).abs() < 1e-12,
            "B mas bajo que A"
        );
        assert!((m.pendiente.unwrap() + 20.0).abs() < 1e-9);
        assert!((m.azimut - 3f64.atan2(4.0).to_degrees()).abs() < 1e-9);
        let sin = de(&a, &p("C", 1000.0, 1990.0, None, ""));
        assert!(sin.desnivel.is_none() && sin.inclinada.is_none() && sin.pendiente.is_none());
        assert!((sin.azimut - 180.0).abs() < 1e-9);
        assert!(
            de(&a, &p("D", 1000.0, 2000.0, Some(101.0), ""))
                .pendiente
                .is_none()
        );
        let ms = cadena(&[a.clone(), b.clone(), p("E", 1003.0, 2014.0, Some(99.0), "")]);
        assert_eq!(ms.len(), 2);
        assert!((total(&ms) - 15.0).abs() < 1e-9);
        let dos = [a, b];
        assert_eq!(
            cercano(&dos, 1002.9, 2003.8, 0.5).map(|p| p.nombre.as_str()),
            Some("B")
        );
        assert!(cercano(&dos, 1010.0, 2010.0, 0.5).is_none());
    }
}

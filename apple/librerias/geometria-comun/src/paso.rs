//! Los numeros de un archivo STEP (ISO 10303-21) al escribirlo.

use std::fmt::Write as _;

/// Un real STEP (siempre con punto).
pub fn real(x: f64) -> String {
    let mut s = String::new();
    real_en(&mut s, x);
    s
}

/// [`real`] escrito al final de `o`, sin pedir memoria aparte.
pub fn real_en(o: &mut String, x: f64) {
    if !x.is_finite() {
        o.push_str("0.");
        return;
    }
    let x = if x.abs() < 1e-12 { 0.0 } else { x };
    let ini = o.len();
    let _ = write!(o, "{x}");
    // `Display` de f64 no usa exponente; por si algun dia lo hiciera, igual
    // que antes: la «e» pasa a «.E» y un «..» queda en «.».
    match o[ini..].find('e') {
        Some(k) => {
            let e = ini + k;
            let doble = o[..e].ends_with('.');
            o.replace_range(e..e + 1, if doble { "E" } else { ".E" });
        }
        None if !o[ini..].contains('.') => o.push('.'),
        None => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn real_como_antes() {
        let antes = |x: f64| -> String {
            if !x.is_finite() {
                return "0.".into();
            }
            let x = if x.abs() < 1e-12 { 0.0 } else { x };
            let s = format!("{x}");
            if s.contains('.') || s.contains('e') {
                s.replace('e', ".E").replace("..", ".")
            } else {
                format!("{s}.")
            }
        };
        let mut x = 1.234_567e-13f64;
        for k in 0..20_000 {
            for v in [x, -x, (k as f64) * 0.3048, f64::NAN, 1.0 / 3.0 * k as f64] {
                let mut o = String::from("ab");
                real_en(&mut o, v);
                assert_eq!(&o[2..], antes(v), "{v}");
            }
            x *= 1.0071;
        }
    }

    #[test]
    fn reales_con_punto() {
        assert_eq!(real(1.0), "1.");
        assert_eq!(real(-0.5), "-0.5");
        assert_eq!(real(f64::NAN), "0.");
        assert_eq!(real(1e-13), "0.");
    }
}

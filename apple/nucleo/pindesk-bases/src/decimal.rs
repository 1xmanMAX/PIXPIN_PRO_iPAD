//! **Numeros decimales exactos**, lo minimo de `java.math.BigDecimal` que
//! usa el nucleo de Android: leer (`"1.2E+3"`, `"-0.00"`), la forma
//! canonica (sin exponente ni ceros a la derecha, `-0` es `0`), comparar por
//! valor, redondear `HALF_UP` y escribir como `toPlainString`.
//!
//! El coeficiente va en un `i128` (38 cifras): un numero con mas cifras
//! significativas no se lee (la linea que lo trae se conserva cruda, ver
//! `formato`). La escala puede ser negativa (`1E+400` es coeficiente 1 y
//! escala -400), asi que los exponentes enormes si caben.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// Un decimal `coef * 10^-escala`. Dos decimales son iguales si valen lo
/// mismo (`1.0 == 1.00`), como `Valor.Numero` en Android.
#[derive(Clone, Copy, Debug)]
pub struct Decimal {
    coef: i128,
    escala: i32,
}

/// Como redondear al quitar cifras.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redondeo {
    /// La mitad se aleja del cero (`RoundingMode.HALF_UP`).
    MitadArriba,
    /// Hacia menos infinito (`RoundingMode.FLOOR`).
    Abajo,
}

fn potencia(n: u32) -> Option<i128> {
    10i128.checked_pow(n)
}

impl Decimal {
    pub const CERO: Decimal = Decimal { coef: 0, escala: 0 };
    pub const UNO: Decimal = Decimal { coef: 1, escala: 0 };

    pub fn nuevo(coef: i128, escala: i32) -> Decimal {
        Decimal { coef, escala }
    }

    pub fn coeficiente(&self) -> i128 {
        self.coef
    }

    pub fn escala(&self) -> i32 {
        self.escala
    }

    /// Lee como el constructor `BigDecimal(String)`: signo opcional, cifras
    /// con un punto opcional y exponente opcional (`e`/`E`). `None` si no
    /// es un numero o si tiene mas de 38 cifras significativas.
    pub fn leer(s: &str) -> Option<Decimal> {
        let b = s.as_bytes();
        let mut i = 0;
        let mut negativo = false;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            negativo = b[i] == b'-';
            i += 1;
        }
        let mut cifras = String::new();
        let mut decimales: i64 = 0;
        let mut punto = false;
        while i < b.len() {
            match b[i] {
                c @ b'0'..=b'9' => {
                    cifras.push(c as char);
                    if punto {
                        decimales += 1;
                    }
                }
                b'.' if !punto => punto = true,
                _ => break,
            }
            i += 1;
        }
        if cifras.is_empty() {
            return None;
        }
        let mut exponente: i64 = 0;
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            let mut neg_e = false;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                neg_e = b[i] == b'-';
                i += 1;
            }
            let inicio = i;
            while i < b.len() && b[i].is_ascii_digit() {
                exponente = exponente
                    .checked_mul(10)?
                    .checked_add(i64::from(b[i] - b'0'))?;
                if exponente > i64::from(i32::MAX) {
                    return None;
                }
                i += 1;
            }
            if i == inicio {
                return None;
            }
            if neg_e {
                exponente = -exponente;
            }
        }
        if i != b.len() {
            return None;
        }
        // Ceros a la izquierda fuera; ceros a la derecha, a la escala si no
        // caben (solo cuando hay demasiadas cifras).
        let sin_ceros = cifras.trim_start_matches('0');
        let mut digitos = if sin_ceros.is_empty() { "0" } else { sin_ceros }.to_string();
        let mut escala = decimales - exponente;
        while digitos.len() > 38 && digitos.ends_with('0') {
            digitos.pop();
            escala -= 1;
        }
        if digitos.len() > 38 {
            return None;
        }
        let escala = i32::try_from(escala).ok()?;
        let mut coef: i128 = digitos.parse().ok()?;
        if negativo {
            coef = -coef;
        }
        Some(Decimal { coef, escala })
    }

    pub fn de_entero(n: i64) -> Decimal {
        Decimal {
            coef: i128::from(n),
            escala: 0,
        }
    }

    pub fn signo(&self) -> i32 {
        match self.coef.cmp(&0) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }

    pub fn abs(&self) -> Decimal {
        Decimal {
            coef: self.coef.abs(),
            escala: self.escala,
        }
    }

    pub fn neg(&self) -> Decimal {
        Decimal {
            coef: -self.coef,
            escala: self.escala,
        }
    }

    /// `stripTrailingZeros` (el cero queda con escala 0).
    pub fn sin_ceros(&self) -> Decimal {
        if self.coef == 0 {
            return Decimal::CERO;
        }
        let mut d = *self;
        while d.coef % 10 == 0 {
            d.coef /= 10;
            d.escala -= 1;
        }
        d
    }

    /// **La forma canonica** (`Validador.canonico`): sin ceros a la derecha
    /// ni exponente; `-0` es `0`.
    pub fn canonico(&self) -> Decimal {
        if self.coef == 0 {
            return Decimal::CERO;
        }
        let s = self.sin_ceros();
        if s.escala < 0 {
            // setScale(0); si no cabe en 38 cifras se deja la escala negativa,
            // que se escribe igual.
            if let Some(c) = potencia(s.escala.unsigned_abs()).and_then(|p| s.coef.checked_mul(p)) {
                return Decimal { coef: c, escala: 0 };
            }
        }
        s
    }

    /// Cifras significativas (`precision` del numero sin ceros a la derecha).
    pub fn cifras(&self) -> u32 {
        if self.coef == 0 {
            return 1;
        }
        let s = self.sin_ceros();
        s.coef.unsigned_abs().to_string().len() as u32
    }

    /// `setScale(n, modo)`. `None` si no cabe.
    pub fn con_escala(&self, n: i32, modo: Redondeo) -> Option<Decimal> {
        if n >= self.escala {
            let p = potencia(u32::try_from(i64::from(n) - i64::from(self.escala)).ok()?)?;
            return Some(Decimal {
                coef: self.coef.checked_mul(p)?,
                escala: n,
            });
        }
        let quitar = u32::try_from(i64::from(self.escala) - i64::from(n)).ok()?;
        let coef = match potencia(quitar) {
            Some(p) => dividir_redondeando(self.coef, p, modo),
            // Se quitan mas cifras de las que tiene: queda 0 (o -1 con FLOOR).
            None => match modo {
                Redondeo::Abajo if self.coef < 0 => -1,
                _ => 0,
            },
        };
        Some(Decimal { coef, escala: n })
    }

    /// `movePointLeft(n)`: la escala sube `n`; si queda negativa, a 0.
    pub fn mover_punto_izquierda(&self, n: i32) -> Decimal {
        let d = Decimal {
            coef: self.coef,
            escala: self.escala.saturating_add(n),
        };
        if d.escala < 0 {
            d.con_escala(0, Redondeo::MitadArriba).unwrap_or(d)
        } else {
            d
        }
    }

    /// `movePointRight(n)`.
    pub fn mover_punto_derecha(&self, n: i32) -> Decimal {
        self.mover_punto_izquierda(-n)
    }

    fn alinear(a: &Decimal, b: &Decimal) -> Option<(i128, i128, i32)> {
        let e = a.escala.max(b.escala);
        let ca = a.con_escala(e, Redondeo::MitadArriba)?.coef;
        let cb = b.con_escala(e, Redondeo::MitadArriba)?.coef;
        Some((ca, cb, e))
    }

    pub fn sumar(&self, otro: &Decimal) -> Option<Decimal> {
        let (a, b, e) = Decimal::alinear(self, otro)?;
        Some(Decimal {
            coef: a.checked_add(b)?,
            escala: e,
        })
    }

    pub fn restar(&self, otro: &Decimal) -> Option<Decimal> {
        self.sumar(&otro.neg())
    }

    pub fn multiplicar(&self, otro: &Decimal) -> Option<Decimal> {
        Some(Decimal {
            coef: self.coef.checked_mul(otro.coef)?,
            escala: self.escala.checked_add(otro.escala)?,
        })
    }

    /// `divide(otro, escala, modo)`. `None` si `otro` es cero o no cabe.
    pub fn dividir(&self, otro: &Decimal, escala: i32, modo: Redondeo) -> Option<Decimal> {
        if otro.coef == 0 {
            return None;
        }
        // a/b con `escala` decimales: (ca * 10^(escala + eb - ea)) / cb.
        let desplazar = i64::from(escala) + i64::from(otro.escala) - i64::from(self.escala);
        let (num, den) = if desplazar >= 0 {
            let p = potencia(u32::try_from(desplazar).ok()?)?;
            (self.coef.checked_mul(p)?, otro.coef)
        } else {
            let p = potencia(u32::try_from(-desplazar).ok()?)?;
            (self.coef, otro.coef.checked_mul(p)?)
        };
        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
        Some(Decimal {
            coef: dividir_redondeando(num, den, modo),
            escala,
        })
    }

    /// Division exacta como `BigDecimal.divide(otro)` cuando el cociente se
    /// puede escribir: se prueba con escalas crecientes.
    pub fn dividir_exacto(&self, otro: &Decimal) -> Option<Decimal> {
        let base = self.escala.saturating_sub(otro.escala);
        for extra in 0..=40 {
            let e = base.saturating_add(extra);
            let q = self.dividir(otro, e, Redondeo::Abajo)?;
            if q.multiplicar(otro)?.cmp(self) == Ordering::Equal {
                return Some(q);
            }
        }
        None
    }

    /// Como `toPlainString`: sin exponente, con los ceros de su escala.
    pub fn texto_plano(&self) -> String {
        let neg = self.coef < 0;
        let cifras = self.coef.unsigned_abs().to_string();
        let mut s = String::new();
        if neg {
            s.push('-');
        }
        if self.escala <= 0 {
            s.push_str(&cifras);
            if self.coef != 0 {
                for _ in 0..self.escala.unsigned_abs() {
                    s.push('0');
                }
            } else if self.escala < 0 {
                // BigDecimal("0E+3").toPlainString() es "0".
            }
            return s;
        }
        let e = self.escala as usize;
        if cifras.len() > e {
            let (ent, frac) = cifras.split_at(cifras.len() - e);
            s.push_str(ent);
            s.push('.');
            s.push_str(frac);
        } else {
            s.push_str("0.");
            for _ in 0..(e - cifras.len()) {
                s.push('0');
            }
            s.push_str(&cifras);
        }
        s
    }

    /// Normalizado para comparar magnitudes: (cifras sin ceros a la
    /// derecha, posicion del punto).
    fn magnitud(&self) -> (String, i64) {
        let s = self.sin_ceros();
        let cifras = s.coef.unsigned_abs().to_string();
        let exp = cifras.len() as i64 - i64::from(s.escala);
        (cifras, exp)
    }
}

fn dividir_redondeando(num: i128, den: i128, modo: Redondeo) -> i128 {
    let q = num / den;
    let r = num % den;
    if r == 0 {
        return q;
    }
    match modo {
        Redondeo::Abajo => {
            if (r < 0) != (den < 0) {
                q - 1
            } else {
                q
            }
        }
        Redondeo::MitadArriba => {
            let doble = r.unsigned_abs().saturating_mul(2);
            if doble >= den.unsigned_abs() {
                if (num < 0) != (den < 0) { q - 1 } else { q + 1 }
            } else {
                q
            }
        }
    }
}

impl PartialEq for Decimal {
    fn eq(&self, otro: &Self) -> bool {
        self.cmp(otro) == Ordering::Equal
    }
}

impl Eq for Decimal {}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, otro: &Self) -> Option<Ordering> {
        Some(self.cmp(otro))
    }
}

impl Ord for Decimal {
    fn cmp(&self, otro: &Self) -> Ordering {
        let (sa, sb) = (self.signo(), otro.signo());
        if sa != sb {
            return sa.cmp(&sb);
        }
        if sa == 0 {
            return Ordering::Equal;
        }
        let (ca, ea) = self.magnitud();
        let (cb, eb) = otro.magnitud();
        let m = ea.cmp(&eb).then_with(|| {
            // Mismas posiciones: se comparan las cifras rellenando con ceros.
            let n = ca.len().max(cb.len());
            let a = format!("{ca:0<n$}");
            let b = format!("{cb:0<n$}");
            a.cmp(&b)
        });
        if sa < 0 { m.reverse() } else { m }
    }
}

impl Hash for Decimal {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let s = self.sin_ceros();
        s.coef.hash(h);
        s.escala.hash(h);
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.texto_plano())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::leer(s).unwrap()
    }

    #[test]
    fn lee_y_escribe_como_bigdecimal() {
        assert_eq!(d("12.500").texto_plano(), "12.500");
        assert_eq!(d("12.500").canonico().texto_plano(), "12.5");
        assert_eq!(d("-0.00").canonico().texto_plano(), "0");
        assert_eq!(d("1.2E+3").canonico().texto_plano(), "1200");
        assert_eq!(d("1.2E3").texto_plano(), "1200");
        assert_eq!(d("0.001").texto_plano(), "0.001");
        assert_eq!(
            d("1E+40").canonico().texto_plano(),
            format!("1{}", "0".repeat(40))
        );
        assert_eq!(d(".5").texto_plano(), "0.5");
        assert!(Decimal::leer("abc").is_none());
        assert!(Decimal::leer("1e").is_none());
        assert!(Decimal::leer("").is_none());
    }

    #[test]
    fn compara_por_valor_y_redondea() {
        assert_eq!(d("1.0"), d("1.00"));
        assert!(d("-2") < d("-1.5"));
        assert!(d("0.25") < d("1"));
        assert_eq!(
            d("1234.5")
                .con_escala(0, Redondeo::MitadArriba)
                .unwrap()
                .texto_plano(),
            "1235"
        );
        assert_eq!(
            d("-1234.5")
                .con_escala(0, Redondeo::MitadArriba)
                .unwrap()
                .texto_plano(),
            "-1235"
        );
        assert_eq!(
            d("2.33")
                .con_escala(1, Redondeo::MitadArriba)
                .unwrap()
                .texto_plano(),
            "2.3"
        );
        assert_eq!(
            d("-7")
                .dividir(&d("10"), 0, Redondeo::Abajo)
                .unwrap()
                .texto_plano(),
            "-1"
        );
        assert_eq!(d("0.25").mover_punto_derecha(2).texto_plano(), "25");
        assert_eq!(d("25").mover_punto_izquierda(2).texto_plano(), "0.25");
        assert_eq!(d("123456789012345678").cifras(), 18);
        assert_eq!(d("5").dividir_exacto(&d("2")).unwrap().texto_plano(), "2.5");
    }
}

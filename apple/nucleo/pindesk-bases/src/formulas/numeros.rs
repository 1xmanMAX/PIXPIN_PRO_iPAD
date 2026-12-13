//! **Numeros de las formulas** (§7.2): lo que `Numeros`, `Operadores` y las
//! funciones de Android hacen con `BigDecimal` y `MathContext`.
//!
//! [`Decimal`] guarda hasta 38 cifras; las cuentas intermedias pueden
//! pasarse (dos numeros de 38 cifras multiplicados dan 76), asi que aqui se
//! calcula con un entero sin limite ([`Nat`]) y un exponente ([`Big`]), y el
//! resultado se redondea como en Android: dividir con 20 cifras
//! (`HALF_EVEN`), elevar con el algoritmo de `BigDecimal.pow(n, mc)`, la raiz
//! con 20 cifras (`HALF_UP`) y al final 18 cifras ([`normal`]).

use std::cmp::Ordering;

use crate::decimal::Decimal;

/// Entero sin signo de tamano libre (cifras de 32 bits, de menor a mayor).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Nat(Vec<u32>);

impl Nat {
    pub fn cero() -> Nat {
        Nat(Vec::new())
    }

    pub fn de_u128(mut n: u128) -> Nat {
        let mut v = Vec::new();
        while n > 0 {
            v.push(n as u32);
            n >>= 32;
        }
        Nat(v)
    }

    pub fn es_cero(&self) -> bool {
        self.0.is_empty()
    }

    fn recortar(mut self) -> Nat {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }

    pub fn a_u128(&self) -> Option<u128> {
        if self.0.len() > 4 {
            return None;
        }
        let mut r: u128 = 0;
        for &l in self.0.iter().rev() {
            r = (r << 32) | u128::from(l);
        }
        Some(r)
    }

    pub fn comparar(&self, o: &Nat) -> Ordering {
        self.0
            .len()
            .cmp(&o.0.len())
            .then_with(|| self.0.iter().rev().cmp(o.0.iter().rev()))
    }

    pub fn sumar(&self, o: &Nat) -> Nat {
        if let (Some(a), Some(b)) = (self.a_u128(), o.a_u128())
            && let Some(s) = a.checked_add(b)
        {
            return Nat::de_u128(s);
        }
        let n = self.0.len().max(o.0.len());
        let mut v = Vec::with_capacity(n + 1);
        let mut acarreo = 0u64;
        for i in 0..n {
            let s = u64::from(*self.0.get(i).unwrap_or(&0))
                + u64::from(*o.0.get(i).unwrap_or(&0))
                + acarreo;
            v.push(s as u32);
            acarreo = s >> 32;
        }
        if acarreo > 0 {
            v.push(acarreo as u32);
        }
        Nat(v).recortar()
    }

    /// `self - o`; `o` no puede ser mayor.
    pub fn restar(&self, o: &Nat) -> Nat {
        if let (Some(a), Some(b)) = (self.a_u128(), o.a_u128()) {
            return Nat::de_u128(a.saturating_sub(b));
        }
        let mut v = Vec::with_capacity(self.0.len());
        let mut presta = 0i64;
        for i in 0..self.0.len() {
            let mut d = i64::from(self.0[i]) - i64::from(*o.0.get(i).unwrap_or(&0)) - presta;
            if d < 0 {
                d += 1 << 32;
                presta = 1;
            } else {
                presta = 0;
            }
            v.push(d as u32);
        }
        Nat(v).recortar()
    }

    pub fn multiplicar(&self, o: &Nat) -> Nat {
        if let (Some(a), Some(b)) = (self.a_u128(), o.a_u128())
            && let Some(p) = a.checked_mul(b)
        {
            return Nat::de_u128(p);
        }
        if self.es_cero() || o.es_cero() {
            return Nat::cero();
        }
        let mut v = vec![0u32; self.0.len() + o.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            let mut acarreo = 0u64;
            for (j, &b) in o.0.iter().enumerate() {
                let t = u64::from(a) * u64::from(b) + u64::from(v[i + j]) + acarreo;
                v[i + j] = t as u32;
                acarreo = t >> 32;
            }
            let mut k = i + o.0.len();
            while acarreo > 0 {
                let t = u64::from(v[k]) + acarreo;
                v[k] = t as u32;
                acarreo = t >> 32;
                k += 1;
            }
        }
        Nat(v).recortar()
    }

    fn por_pequeno(&self, m: u32, mas: u32) -> Nat {
        let mut v = Vec::with_capacity(self.0.len() + 1);
        let mut acarreo = u64::from(mas);
        for &a in &self.0 {
            let t = u64::from(a) * u64::from(m) + acarreo;
            v.push(t as u32);
            acarreo = t >> 32;
        }
        if acarreo > 0 {
            v.push(acarreo as u32);
        }
        Nat(v).recortar()
    }

    fn entre_pequeno(&self, d: u32) -> (Nat, u32) {
        let mut v = vec![0u32; self.0.len()];
        let mut r = 0u64;
        for i in (0..self.0.len()).rev() {
            let t = (r << 32) | u64::from(self.0[i]);
            v[i] = (t / u64::from(d)) as u32;
            r = t % u64::from(d);
        }
        (Nat(v).recortar(), r as u32)
    }

    fn bits(&self) -> usize {
        match self.0.last() {
            None => 0,
            Some(&l) => self.0.len() * 32 - l.leading_zeros() as usize,
        }
    }

    fn bit(&self, i: usize) -> bool {
        self.0.get(i / 32).is_some_and(|l| (l >> (i % 32)) & 1 == 1)
    }

    /// Cociente y resto (`d` no puede ser cero).
    pub fn dividir(&self, d: &Nat) -> (Nat, Nat) {
        if let (Some(a), Some(b)) = (self.a_u128(), d.a_u128()) {
            return (Nat::de_u128(a / b), Nat::de_u128(a % b));
        }
        if d.0.len() == 1 {
            let (q, r) = self.entre_pequeno(d.0[0]);
            return (q, Nat::de_u128(u128::from(r)));
        }
        if self.comparar(d) == Ordering::Less {
            return (Nat::cero(), self.clone());
        }
        // Division larga bit a bit: los numeros de las formulas son cortos.
        let n = self.bits();
        let mut q = vec![0u32; self.0.len()];
        let mut r = Nat::cero();
        for i in (0..n).rev() {
            r = r.por_pequeno(2, u32::from(self.bit(i)));
            if r.comparar(d) != Ordering::Less {
                r = r.restar(d);
                q[i / 32] |= 1 << (i % 32);
            }
        }
        (Nat(q).recortar(), r)
    }

    pub fn pot10(n: u32) -> Nat {
        if n <= 38 {
            return Nat::de_u128(10u128.pow(n));
        }
        let mut r = Nat::de_u128(10u128.pow(38));
        let mut falta = n - 38;
        while falta > 0 {
            let k = falta.min(9);
            r = r.por_pequeno(10u32.pow(k), 0);
            falta -= k;
        }
        r
    }

    pub fn por_pot10(&self, n: u32) -> Nat {
        if n == 0 || self.es_cero() {
            return self.clone();
        }
        self.multiplicar(&Nat::pot10(n))
    }

    /// Cifras decimales (el cero tiene una).
    pub fn cifras(&self) -> u32 {
        if let Some(v) = self.a_u128() {
            return if v == 0 { 1 } else { v.ilog10() + 1 };
        }
        let mut n = self.clone();
        let mut c = 0;
        while n.a_u128().is_none() {
            n = n.entre_pequeno(1_000_000_000).0;
            c += 9;
        }
        c + n.cifras()
    }

    /// `n % 10^k == 0` y el cociente, para quitar ceros.
    fn quitar_ceros(&self) -> (Nat, u32) {
        let mut n = self.clone();
        let mut k = 0;
        if n.es_cero() {
            return (n, 0);
        }
        loop {
            let (q, r) = n.entre_pequeno(10);
            if r != 0 {
                return (n, k);
            }
            n = q;
            k += 1;
        }
    }
}

/// Como redondear (`RoundingMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Modo {
    MitadArriba,
    MitadPar,
    Techo,
    Suelo,
}

/// Un decimal exacto sin limite de cifras: `(-1)^neg * mag * 10^-escala`.
#[derive(Clone, Debug)]
pub(crate) struct Big {
    pub neg: bool,
    pub mag: Nat,
    pub escala: i64,
}

/// Cifras por encima de las cuales una suma deja de ser exacta (ver [`sumar`]).
const HOLGURA: i64 = 80;

impl Big {
    pub fn cero() -> Big {
        Big {
            neg: false,
            mag: Nat::cero(),
            escala: 0,
        }
    }

    pub fn entero(n: i64) -> Big {
        Big {
            neg: n < 0,
            mag: Nat::de_u128(u128::from(n.unsigned_abs())),
            escala: 0,
        }
    }

    pub fn de(d: &Decimal) -> Big {
        let c = d.coeficiente();
        Big {
            neg: c < 0,
            mag: Nat::de_u128(c.unsigned_abs()),
            escala: i64::from(d.escala()),
        }
    }

    pub fn es_cero(&self) -> bool {
        self.mag.es_cero()
    }

    pub fn signo(&self) -> i32 {
        if self.es_cero() {
            0
        } else if self.neg {
            -1
        } else {
            1
        }
    }

    pub fn neg(&self) -> Big {
        Big {
            neg: !self.neg && !self.es_cero(),
            ..self.clone()
        }
    }

    pub fn abs(&self) -> Big {
        Big {
            neg: false,
            ..self.clone()
        }
    }

    /// `precision()`: cifras del coeficiente.
    pub fn cifras(&self) -> u32 {
        self.mag.cifras()
    }

    /// Posicion de la primera cifra (10^pos <= |x| < 10^(pos+1)).
    fn posicion(&self) -> i64 {
        i64::from(self.cifras()) - 1 - self.escala
    }

    /// Al `Decimal` del nucleo, si cabe (38 cifras).
    pub fn a_decimal(&self) -> Option<Decimal> {
        let m = self.mag.a_u128()?;
        let c = i128::try_from(m).ok()?;
        let e = i32::try_from(self.escala).ok()?;
        Some(Decimal::nuevo(if self.neg { -c } else { c }, e))
    }

    pub fn comparar(&self, o: &Big) -> Ordering {
        let (sa, sb) = (self.signo(), o.signo());
        if sa != sb {
            return sa.cmp(&sb);
        }
        if sa == 0 {
            return Ordering::Equal;
        }
        let pa = self.posicion();
        let pb = o.posicion();
        let mag = if pa != pb {
            pa.cmp(&pb)
        } else {
            let e = self.escala.max(o.escala);
            let a = self.mag.por_pot10((e - self.escala) as u32);
            let b = o.mag.por_pot10((e - o.escala) as u32);
            a.comparar(&b)
        };
        if sa < 0 { mag.reverse() } else { mag }
    }

    /// `stripTrailingZeros` (el cero, escala 0).
    pub fn sin_ceros(&self) -> Big {
        if self.es_cero() {
            return Big::cero();
        }
        let (m, k) = self.mag.quitar_ceros();
        Big {
            neg: self.neg,
            mag: m,
            escala: self.escala - i64::from(k),
        }
    }

    /// El entero (si es entero y cabe en un i64).
    pub fn a_i64(&self) -> Option<i64> {
        let s = self.sin_ceros();
        if s.escala > 0 {
            return None;
        }
        let m = s.mag.por_pot10(u32::try_from(-s.escala).ok()?).a_u128()?;
        let v = i64::try_from(m).ok()?;
        Some(if s.neg { -v } else { v })
    }

    /// `movePointRight(n)` sin redondear.
    pub fn mover_derecha(&self, n: i64) -> Big {
        Big {
            escala: self.escala - n,
            ..self.clone()
        }
    }

    /// El numero en coma flotante (`toDouble`).
    pub fn a_f64(&self) -> f64 {
        let s = self.sin_ceros();
        let cuerpo = match s.mag.a_u128() {
            Some(m) => m.to_string(),
            None => texto_nat(&s.mag),
        };
        let t = format!("{}{}e{}", if s.neg { "-" } else { "" }, cuerpo, -s.escala);
        t.parse().unwrap_or(f64::NAN)
    }

    /// El valor exacto de un `double` (`new BigDecimal(double)`).
    pub fn de_f64(d: f64) -> Big {
        if d == 0.0 || !d.is_finite() {
            return Big::cero();
        }
        let bits = d.to_bits();
        let neg = bits >> 63 == 1;
        let exp = ((bits >> 52) & 0x7ff) as i64;
        let frac = bits & ((1u64 << 52) - 1);
        let (m, e) = if exp == 0 {
            (frac, -1074)
        } else {
            (frac | (1u64 << 52), exp - 1075)
        };
        let m = Nat::de_u128(u128::from(m));
        if e >= 0 {
            let mut r = m;
            for _ in 0..e {
                r = r.por_pequeno(2, 0);
            }
            Big {
                neg,
                mag: r,
                escala: 0,
            }
        } else {
            // m * 2^e = m * 5^-e / 10^-e.
            let mut r = m;
            for _ in 0..(-e) {
                r = r.por_pequeno(5, 0);
            }
            Big {
                neg,
                mag: r,
                escala: -e,
            }
        }
    }
}

fn texto_nat(n: &Nat) -> String {
    let mut partes = Vec::new();
    let mut x = n.clone();
    while x.a_u128().is_none() {
        let (q, r) = x.entre_pequeno(1_000_000_000);
        partes.push(r);
        x = q;
    }
    let mut s = x.a_u128().unwrap_or(0).to_string();
    for p in partes.iter().rev() {
        s.push_str(&format!("{p:09}"));
    }
    s
}

/// Quita `quitar` cifras a `mag` redondeando; `pegado` dice si ya habia algo
/// distinto de cero por debajo (lo que se perdio antes).
fn redondear_nat(mag: &Nat, quitar: u32, pegado: bool, neg: bool, modo: Modo) -> Nat {
    if quitar == 0 {
        return mag.clone();
    }
    let (q, r) = mag.dividir(&Nat::pot10(quitar));
    let mitad = Nat::pot10(quitar - 1).por_pequeno(5, 0);
    let algo = !r.es_cero() || pegado;
    if !algo {
        return q;
    }
    let frente = match r.comparar(&mitad) {
        Ordering::Equal if pegado => Ordering::Greater,
        o => o,
    };
    let subir = match modo {
        Modo::MitadArriba => frente != Ordering::Less,
        Modo::MitadPar => {
            frente == Ordering::Greater
                || (frente == Ordering::Equal && q.0.first().is_some_and(|l| l & 1 == 1))
        }
        Modo::Techo => !neg,
        Modo::Suelo => neg,
    };
    if subir { q.sumar(&Nat::de_u128(1)) } else { q }
}

/// Redondea a `precision` cifras significativas (`round(MathContext)`).
pub(crate) fn redondear(x: &Big, precision: u32, modo: Modo) -> Big {
    let c = x.cifras();
    if x.es_cero() || c <= precision {
        return x.clone();
    }
    let quitar = c - precision;
    let mag = redondear_nat(&x.mag, quitar, false, x.neg, modo);
    let r = Big {
        neg: x.neg,
        mag,
        escala: x.escala - i64::from(quitar),
    };
    // 999.. redondeado a 1000..: una cifra de mas.
    if r.cifras() > precision {
        redondear(&r, precision, modo)
    } else {
        r
    }
}

/// `setScale(n, modo)`.
pub(crate) fn con_escala(x: &Big, n: i64, modo: Modo) -> Big {
    if n >= x.escala {
        return Big {
            neg: x.neg,
            mag: x.mag.por_pot10((n - x.escala) as u32),
            escala: n,
        };
    }
    let quitar = x.escala - n;
    let mag = if quitar > i64::from(x.cifras()) + 2 {
        // Todo por debajo: solo cuenta que habia algo.
        redondear_nat(&Nat::cero(), 1, !x.es_cero(), x.neg, modo)
    } else {
        redondear_nat(&x.mag, quitar as u32, false, x.neg, modo)
    };
    Big {
        neg: x.neg && !mag.es_cero(),
        mag,
        escala: n,
    }
}

fn con_signo(neg: bool, mag: Nat, escala: i64) -> Big {
    Big {
        neg: neg && !mag.es_cero(),
        mag,
        escala,
    }
}

/// Suma exacta. Si los dos numeros estan muy lejos (mas de [`HOLGURA`]
/// cifras), el pequenio se queda en una unidad de la ultima cifra que cuenta:
/// redondeado a 25 cifras o menos da lo mismo que la suma exacta.
pub(crate) fn sumar(a: &Big, b: &Big) -> Big {
    if a.es_cero() {
        return b.clone();
    }
    if b.es_cero() {
        return a.clone();
    }
    let (grande, chico) = if a.posicion() >= b.posicion() {
        (a, b)
    } else {
        (b, a)
    };
    let (x, y) = if grande.posicion() - chico.posicion() > HOLGURA {
        // El grande con 61 cifras y una mas; el chico, una unidad de esa.
        let w = grande
            .escala
            .max(grande.escala + 61 - i64::from(grande.cifras()))
            + 1;
        let x = Big {
            neg: grande.neg,
            mag: grande.mag.por_pot10((w - grande.escala) as u32),
            escala: w,
        };
        let y = Big {
            neg: chico.neg,
            mag: Nat::de_u128(1),
            escala: w,
        };
        (x, y)
    } else {
        let e = a.escala.max(b.escala);
        let x = Big {
            neg: a.neg,
            mag: a.mag.por_pot10((e - a.escala) as u32),
            escala: e,
        };
        let y = Big {
            neg: b.neg,
            mag: b.mag.por_pot10((e - b.escala) as u32),
            escala: e,
        };
        (x, y)
    };
    let e = x.escala;
    if x.neg == y.neg {
        return con_signo(x.neg, x.mag.sumar(&y.mag), e);
    }
    match x.mag.comparar(&y.mag) {
        Ordering::Equal => Big::cero(),
        Ordering::Greater => con_signo(x.neg, x.mag.restar(&y.mag), e),
        Ordering::Less => con_signo(y.neg, y.mag.restar(&x.mag), e),
    }
}

pub(crate) fn restar(a: &Big, b: &Big) -> Big {
    sumar(a, &b.neg())
}

pub(crate) fn multiplicar(a: &Big, b: &Big) -> Big {
    con_signo(
        a.neg != b.neg,
        a.mag.multiplicar(&b.mag),
        a.escala + b.escala,
    )
}

/// `divide(b, MathContext(precision, modo))`; `b` no es cero.
pub(crate) fn dividir(a: &Big, b: &Big, precision: u32, modo: Modo) -> Big {
    if a.es_cero() {
        return Big::cero();
    }
    let ca = i64::from(a.mag.cifras());
    let cb = i64::from(b.mag.cifras());
    // Cociente entero con precision + 2 cifras o mas.
    let k = i64::from(precision) + 2 + cb - ca;
    let (num, den) = if k >= 0 {
        (a.mag.por_pot10(k as u32), b.mag.clone())
    } else {
        (a.mag.clone(), b.mag.por_pot10((-k) as u32))
    };
    let (q, r) = num.dividir(&den);
    let neg = a.neg != b.neg;
    let escala = a.escala - b.escala + k;
    let cq = q.cifras();
    let quitar = cq.saturating_sub(precision);
    let mag = redondear_nat(&q, quitar, !r.es_cero(), neg, modo);
    let x = con_signo(neg, mag, escala - i64::from(quitar));
    redondear(&x, precision, modo)
}

/// `divide(b, escala, modo)`.
pub(crate) fn dividir_a_escala(a: &Big, b: &Big, escala: i64, modo: Modo) -> Big {
    // a/b con `escala` decimales: (ma * 10^(escala + eb - ea)) / mb.
    let desplazar = escala + b.escala - a.escala;
    let (num, den) = if desplazar >= 0 {
        (a.mag.por_pot10(desplazar as u32), b.mag.clone())
    } else {
        (a.mag.clone(), b.mag.por_pot10((-desplazar) as u32))
    };
    let (q, r) = num.dividir(&den);
    let neg = a.neg != b.neg;
    // Una cifra mas para redondear.
    let (q10, r10) = r.por_pequeno(10, 0).dividir(&den);
    let extendido = q.por_pequeno(10, 0).sumar(&q10);
    let mag = redondear_nat(&extendido, 1, !r10.es_cero(), neg, modo);
    con_signo(neg, mag, escala)
}

/// `remainder`: con el signo del dividendo.
pub(crate) fn resto_truncado(a: &Big, b: &Big) -> Big {
    let e = a.escala.max(b.escala);
    let x = a.mag.por_pot10((e - a.escala) as u32);
    let y = b.mag.por_pot10((e - b.escala) as u32);
    let (_, r) = x.dividir(&y);
    con_signo(a.neg, r, e)
}

/// `multiply(b, MathContext(precision, HALF_EVEN))`.
fn multiplicar_mc(a: &Big, b: &Big, precision: u32) -> Big {
    redondear(&multiplicar(a, b), precision, Modo::MitadPar)
}

/// `BigDecimal.pow(n, MathContext(precision, HALF_EVEN))` con el mismo
/// algoritmo (X3.274) que Java: precision de trabajo `precision + cifras(n) + 1`
/// y cuadrados sucesivos.
pub(crate) fn potencia_mc(x: &Big, n: u32, precision: u32) -> Big {
    if n == 0 {
        return Big::entero(1);
    }
    let cifras_n = n.ilog10() + 1;
    let trabajo = precision + cifras_n + 1;
    let mut acc = Big::entero(1);
    let mut visto = false;
    let mut mag = n;
    for i in 1..=31 {
        let alto = mag & (1 << 30) != 0;
        mag <<= 1;
        if alto {
            visto = true;
            acc = multiplicar_mc(&acc, x, trabajo);
        }
        if i == 31 {
            break;
        }
        if visto {
            acc = multiplicar_mc(&acc, &acc, trabajo);
        }
    }
    redondear(&acc, precision, Modo::MitadPar)
}

/// Raiz cuadrada redondeada a `precision` cifras con la mitad hacia arriba
/// (`sqrt(MathContext(precision))`, correctamente redondeada). `x >= 0`.
pub(crate) fn raiz(x: &Big, precision: u32) -> Big {
    if x.es_cero() {
        return Big::cero();
    }
    // x = C * 10^(-2e) con C de 2 * (precision + 3) cifras o mas.
    let objetivo = 2 * (i64::from(precision) + 3);
    let c = i64::from(x.cifras());
    let mut subir = (objetivo - c).max(0);
    if (x.escala + subir) % 2 != 0 {
        subir += 1;
    }
    let cc = x.mag.por_pot10(subir as u32);
    let e = (x.escala + subir) / 2;
    let r = raiz_entera(&cc);
    let exacta = r.multiplicar(&r).comparar(&cc) == Ordering::Equal;
    let cr = r.cifras();
    let quitar = cr.saturating_sub(precision);
    let mag = redondear_nat(&r, quitar, !exacta, false, Modo::MitadArriba);
    let y = con_signo(false, mag, e - i64::from(quitar));
    redondear(&y, precision, Modo::MitadArriba)
}

fn raiz_entera(n: &Nat) -> Nat {
    if n.es_cero() {
        return Nat::cero();
    }
    // Newton desde una cota por arriba.
    let mut x = Nat::de_u128(1);
    for _ in 0..n.bits().div_ceil(2) + 1 {
        x = x.por_pequeno(2, 0);
    }
    loop {
        let (q, _) = n.dividir(&x);
        let y = x.sumar(&q).entre_pequeno(2).0;
        if y.comparar(&x) != Ordering::Less {
            return x;
        }
        x = y;
    }
}

/// Lee los numeros de la fuente (`BigDecimal(String)` con cifras y punto).
pub(crate) fn leer(cifras: &str) -> Option<Big> {
    let (ent, frac) = cifras.split_once('.').unwrap_or((cifras, ""));
    let mut mag = Nat::cero();
    for c in ent.chars().chain(frac.chars()) {
        let d = c.to_digit(10)?;
        mag = mag.por_pequeno(10, d);
    }
    Some(Big {
        neg: false,
        mag,
        escala: frac.chars().count() as i64,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn b(s: &str) -> Big {
        Big::de(&Decimal::leer(s).unwrap())
    }

    fn t(x: &Big) -> String {
        let s = x.sin_ceros();
        let d = Big {
            escala: s.escala.max(0),
            mag: s.mag.por_pot10((s.escala.max(0) - s.escala) as u32),
            neg: s.neg,
        };
        d.a_decimal().unwrap().texto_plano()
    }

    #[test]
    fn cuentas() {
        assert_eq!(
            t(&dividir(&b("1"), &b("3"), 20, Modo::MitadPar)),
            "0.33333333333333333333"
        );
        assert_eq!(
            t(&dividir(&b("2"), &b("3"), 20, Modo::MitadPar)),
            "0.66666666666666666667"
        );
        assert_eq!(t(&dividir(&b("10"), &b("4"), 20, Modo::MitadPar)), "2.5");
        assert_eq!(t(&raiz(&b("2"), 20)), "1.4142135623730950488");
        assert_eq!(t(&raiz(&b("16"), 20)), "4");
        assert_eq!(t(&potencia_mc(&b("2"), 10, 20)), "1024");
        assert_eq!(t(&potencia_mc(&b("1.5"), 3, 20)), "3.375");
        assert_eq!(t(&redondear(&b("2.5"), 1, Modo::MitadPar)), "2");
        assert_eq!(t(&redondear(&b("3.5"), 1, Modo::MitadPar)), "4");
        assert_eq!(t(&con_escala(&b("-2.5"), 0, Modo::MitadArriba)), "-3");
        assert_eq!(t(&con_escala(&b("-3.2"), 0, Modo::Suelo)), "-4");
        assert_eq!(t(&con_escala(&b("3.2"), 0, Modo::Techo)), "4");
        assert_eq!(t(&resto_truncado(&b("-7"), &b("3"))), "-1");
        assert_eq!(t(&sumar(&b("0.1"), &b("0.2"))), "0.3");
        let grande = Big::de(&Decimal::nuevo(i128::MAX, 0));
        let p = multiplicar(&grande, &grande);
        assert_eq!(p.cifras(), 77);
        assert_eq!(
            t(&dividir_a_escala(&b("2"), &b("3"), 1, Modo::MitadArriba)),
            "0.7"
        );
        assert_eq!(t(&Big::de_f64(0.5)), "0.5");
    }
}

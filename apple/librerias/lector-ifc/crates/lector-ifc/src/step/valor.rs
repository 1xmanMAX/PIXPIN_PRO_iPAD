//! Los valores de los atributos de una entidad STEP (ISO 10303-21, seccion 6)
//! y su lectura. Todo apunta al texto del archivo (sin copias): los textos se
//! traducen solo cuando alguien los pide ([`super::texto::decodificar`]).

use super::texto;

/// Un atributo. Las listas son de valores; un valor «tipado» es el
/// `IFCLABEL('x')` de un SELECT.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor<'a> {
    /// `$`: sin valor.
    Nulo,
    /// `*`: lo calcula el supertipo (atributo redeclarado como derivado).
    Derivado,
    Entero(i64),
    Real(f64),
    /// El texto entre comillas, sin traducir (`''` y las barras siguen ahi).
    Texto(&'a [u8]),
    /// `.T.` → `T` (sin los puntos).
    Enum(&'a [u8]),
    /// `#12` → 12.
    Ref(u32),
    /// `"0FF"`: los digitos hexadecimales, sin comillas.
    Binario(&'a [u8]),
    Lista(Vec<Valor<'a>>),
    /// `IFCLENGTHMEASURE(2.5)`: el nombre del tipo y su valor.
    Tipado(&'a [u8], Box<Valor<'a>>),
}

impl<'a> Valor<'a> {
    pub fn como_ref(&self) -> Option<u32> {
        match self {
            Valor::Ref(r) => Some(*r),
            _ => None,
        }
    }

    /// Un numero (entero o real; tambien dentro de un valor tipado).
    pub fn como_real(&self) -> Option<f64> {
        match self {
            Valor::Real(r) => Some(*r),
            Valor::Entero(e) => Some(*e as f64),
            Valor::Tipado(_, v) => v.como_real(),
            _ => None,
        }
    }

    /// Un numero finito.
    pub fn como_finito(&self) -> Option<f64> {
        self.como_real().filter(|x| x.is_finite())
    }

    pub fn como_entero(&self) -> Option<i64> {
        match self {
            Valor::Entero(e) => Some(*e),
            Valor::Real(r) if r.fract() == 0.0 && r.abs() < 9.0e15 => Some(*r as i64),
            Valor::Tipado(_, v) => v.como_entero(),
            _ => None,
        }
    }

    pub fn como_lista(&self) -> &[Valor<'a>] {
        match self {
            Valor::Lista(l) => l,
            _ => &[],
        }
    }

    /// `.T.` / `.F.` / `.U.`
    pub fn como_logico(&self) -> Option<bool> {
        match self {
            Valor::Enum(b"T") | Valor::Enum(b"TRUE") => Some(true),
            Valor::Enum(b"F") | Valor::Enum(b"FALSE") => Some(false),
            Valor::Tipado(_, v) => v.como_logico(),
            _ => None,
        }
    }

    pub fn como_enum(&self) -> Option<&'a str> {
        match self {
            Valor::Enum(e) => std::str::from_utf8(e).ok(),
            _ => None,
        }
    }

    /// El texto ya traducido (`\X2\…\X0\`, `''`…).
    pub fn como_texto(&self) -> Option<String> {
        match self {
            Valor::Texto(t) => Some(texto::decodificar(t)),
            Valor::Tipado(_, v) => v.como_texto(),
            _ => None,
        }
    }

    pub fn es_nulo(&self) -> bool {
        matches!(self, Valor::Nulo | Valor::Derivado)
    }
}

/// Lo que falla al leer los atributos de una entidad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorValor {
    pub posicion: usize,
    pub mensaje: &'static str,
}

/// Cuantas listas dentro de listas se aceptan. IFC no pasa de 4 (una lista de
/// listas de indices dentro de un valor tipado); 32 deja margen sin dejar que
/// un archivo hostil agote la pila.
pub const PROFUNDIDAD_MAXIMA: usize = 32;

/// Lee los atributos de una entidad. `inicio` apunta al `(` que abre la lista.
pub fn leer_atributos(b: &[u8], inicio: usize) -> Result<Vec<Valor<'_>>, ErrorValor> {
    let mut l = Lector { b, i: inicio };
    l.blancos();
    if l.byte() != Some(b'(') {
        return Err(l.error("se esperaba «(»"));
    }
    l.i += 1;
    l.lista(0)
}

/// Lee un solo atributo (`n`, desde 0) sin construir los demas: salta los
/// anteriores por encima. Sirve para mirar el `GlobalId` o el nombre de miles
/// de entidades sin pedir memoria.
pub fn leer_atributo(b: &[u8], inicio: usize, n: usize) -> Result<Option<Valor<'_>>, ErrorValor> {
    let mut l = Lector { b, i: inicio };
    l.blancos();
    if l.byte() != Some(b'(') {
        return Err(l.error("se esperaba «(»"));
    }
    l.i += 1;
    let mut k = 0;
    loop {
        l.blancos();
        match l.byte() {
            None => return Err(l.error("fin del archivo dentro de una entidad")),
            Some(b')') => return Ok(None),
            _ => {}
        }
        if k == n {
            return l.valor(1).map(Some);
        }
        l.saltar_valor()?;
        l.blancos();
        match l.byte() {
            Some(b',') => l.i += 1,
            Some(b')') => return Ok(None),
            _ => return Err(l.error("se esperaba «,» o «)»")),
        }
        k += 1;
    }
}

/// Lleva `l` al primer byte del atributo `n` (`None` si no lo hay).
fn ir_al_atributo(l: &mut Lector<'_>, n: usize) -> Option<()> {
    l.blancos();
    if l.byte() != Some(b'(') {
        return None;
    }
    l.i += 1;
    for _ in 0..n {
        l.blancos();
        l.saltar_valor().ok()?;
        l.blancos();
        if l.byte() != Some(b',') {
            return None;
        }
        l.i += 1;
    }
    l.blancos();
    Some(())
}

/// Una tupla de numeros, `(x,y,z)`, sin armar un [`Valor`] por numero:
/// cuantos trae y los tres primeros. `None` si no tiene esa forma.
fn tupla3(l: &mut Lector<'_>) -> Option<(usize, [f64; 3])> {
    if l.byte() != Some(b'(') {
        return None;
    }
    l.i += 1;
    let mut t = [0.0f64; 3];
    let mut k = 0;
    loop {
        l.blancos();
        match l.byte()? {
            b')' => {
                l.i += 1;
                return Some((k, t));
            }
            b',' => l.i += 1,
            b'-' | b'+' | b'0'..=b'9' => {
                let x = l.numero().ok()?.como_real()?;
                if k < 3 {
                    t[k] = x;
                }
                k += 1;
            }
            _ => return None,
        }
    }
}

/// Lo que da `coords` con esa tupla: sin x finita, nada; la y y la z que
/// faltan o no son finitas, 0.
fn como_coords((k, t): (usize, [f64; 3])) -> Option<[f64; 3]> {
    if k == 0 || !t[0].is_finite() {
        return None;
    }
    let f = |j: usize| if j < k && t[j].is_finite() { t[j] } else { 0.0 };
    Some([t[0], f(1), f(2)])
}

/// El atributo `n` como un punto (`IfcCartesianPoint`): `Some(coords)` si
/// es una tupla de numeros, `None` si tiene otra forma (quien llama vuelve
/// al camino general, que da lo mismo).
pub(crate) fn leer_punto(b: &[u8], inicio: usize, n: usize) -> Option<Option<[f64; 3]>> {
    let mut l = Lector { b, i: inicio };
    ir_al_atributo(&mut l, n)?;
    tupla3(&mut l).map(como_coords)
}

/// El atributo `n` como lista de puntos (`((x,y,z),(x,y,z),...)`, de un
/// `IfcCartesianPointList`) sin construir un [`Valor`] por numero: un
/// archivo teselado son millones. Cada punto, como `coords` (sin x finita,
/// el origen). `None` si no tiene esa forma.
pub(crate) fn leer_tuplas3(b: &[u8], inicio: usize, n: usize) -> Option<Vec<[f64; 3]>> {
    let mut l = Lector { b, i: inicio };
    ir_al_atributo(&mut l, n)?;
    if l.byte() != Some(b'(') {
        return None;
    }
    l.i += 1;
    let mut out = Vec::new();
    loop {
        l.blancos();
        match l.byte()? {
            b')' => return Some(out),
            b',' => l.i += 1,
            b'(' => out.push(como_coords(tupla3(&mut l)?).unwrap_or([0.0; 3])),
            _ => return None,
        }
    }
}

/// Un entero como lo da [`Valor::como_entero`] (un real sin decimales
/// tambien), del numero que empieza en `l`.
fn entero_en(l: &mut Lector<'_>) -> Option<Option<i64>> {
    Some(l.numero().ok()?.como_entero())
}

/// El atributo `n` como lista de tuplas de indices (`((1,2,3),(2,3,4))`,
/// el `CoordIndex` de un `IfcTriangulatedFaceSet`) sin un [`Valor`] por
/// numero: los tres primeros de cada una, con `i64::MIN` donde no hay un
/// entero (quien llama lo salta como si faltara). `None` si no tiene esa
/// forma: quien llama vuelve al camino general.
pub(crate) fn leer_indices3(b: &[u8], inicio: usize, n: usize) -> Option<Vec<[i64; 3]>> {
    let mut l = Lector { b, i: inicio };
    ir_al_atributo(&mut l, n)?;
    if l.byte() != Some(b'(') {
        return None;
    }
    l.i += 1;
    let mut out = Vec::new();
    loop {
        l.blancos();
        match l.byte()? {
            b')' => return Some(out),
            b',' => l.i += 1,
            b'(' => {
                l.i += 1;
                let mut t = [i64::MIN; 3];
                let mut k = 0;
                loop {
                    l.blancos();
                    match l.byte()? {
                        b')' => {
                            l.i += 1;
                            break;
                        }
                        b',' => l.i += 1,
                        b'-' | b'+' | b'0'..=b'9' => {
                            let x = entero_en(&mut l)?;
                            if k < 3 {
                                t[k] = x.unwrap_or(i64::MIN);
                            }
                            k += 1;
                        }
                        _ => return None,
                    }
                }
                out.push(t);
            }
            _ => return None,
        }
    }
}

/// El atributo `n` como lista de enteros (`(1,5,7)`, el `PnIndex`), sin
/// un [`Valor`] por numero. `None` si no tiene esa forma (o falta).
pub(crate) fn leer_enteros(b: &[u8], inicio: usize, n: usize) -> Option<Vec<i64>> {
    let mut l = Lector { b, i: inicio };
    ir_al_atributo(&mut l, n)?;
    if l.byte() != Some(b'(') {
        return None;
    }
    l.i += 1;
    let mut out = Vec::new();
    loop {
        l.blancos();
        match l.byte()? {
            b')' => return Some(out),
            b',' => l.i += 1,
            b'-' | b'+' | b'0'..=b'9' => out.push(entero_en(&mut l)??),
            _ => return None,
        }
    }
}

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Lector<'a> {
    fn byte(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn error(&self, mensaje: &'static str) -> ErrorValor {
        ErrorValor {
            posicion: self.i,
            mensaje,
        }
    }

    /// Salta blancos y comentarios `/* … */`.
    fn blancos(&mut self) {
        loop {
            while let Some(c) = self.byte() {
                if c == b' ' || c == b'\n' || c == b'\r' || c == b'\t' {
                    self.i += 1;
                } else {
                    break;
                }
            }
            if self.byte() == Some(b'/') && self.b.get(self.i + 1) == Some(&b'*') {
                match buscar(&self.b[self.i + 2..], b"*/") {
                    Some(k) => self.i += 2 + k + 2,
                    None => self.i = self.b.len(),
                }
                continue;
            }
            return;
        }
    }

    /// Lee una lista; el `(` ya se consumio.
    fn lista(&mut self, prof: usize) -> Result<Vec<Valor<'a>>, ErrorValor> {
        if prof > PROFUNDIDAD_MAXIMA {
            return Err(self.error("demasiadas listas anidadas"));
        }
        let mut out = Vec::new();
        self.blancos();
        if self.byte() == Some(b')') {
            self.i += 1;
            return Ok(out);
        }
        loop {
            self.blancos();
            out.push(self.valor(prof + 1)?);
            self.blancos();
            match self.byte() {
                Some(b',') => self.i += 1,
                Some(b')') => {
                    self.i += 1;
                    return Ok(out);
                }
                None => return Err(self.error("fin del archivo dentro de una lista")),
                _ => return Err(self.error("se esperaba «,» o «)»")),
            }
        }
    }

    fn valor(&mut self, prof: usize) -> Result<Valor<'a>, ErrorValor> {
        let Some(c) = self.byte() else {
            return Err(self.error("fin del archivo"));
        };
        match c {
            b'$' => {
                self.i += 1;
                Ok(Valor::Nulo)
            }
            b'*' => {
                self.i += 1;
                Ok(Valor::Derivado)
            }
            b'#' => {
                self.i += 1;
                let ini = self.i;
                let mut n: u64 = 0;
                while let Some(d) = self.byte().filter(u8::is_ascii_digit) {
                    n = n * 10 + u64::from(d - b'0');
                    if n > u64::from(u32::MAX) {
                        return Err(self.error("referencia demasiado grande"));
                    }
                    self.i += 1;
                }
                if self.i == ini {
                    return Err(self.error("«#» sin numero"));
                }
                Ok(Valor::Ref(n as u32))
            }
            b'\'' => {
                self.i += 1;
                let ini = self.i;
                loop {
                    match self.b[self.i..].iter().position(|&x| x == b'\'') {
                        None => return Err(self.error("texto sin cerrar")),
                        Some(k) => {
                            self.i += k + 1;
                            if self.byte() == Some(b'\'') {
                                self.i += 1; // `''` es una comilla dentro del texto
                            } else {
                                return Ok(Valor::Texto(&self.b[ini..self.i - 1]));
                            }
                        }
                    }
                }
            }
            b'"' => {
                self.i += 1;
                let ini = self.i;
                match self.b[self.i..].iter().position(|&x| x == b'"') {
                    None => Err(self.error("binario sin cerrar")),
                    Some(k) => {
                        self.i += k + 1;
                        Ok(Valor::Binario(&self.b[ini..ini + k]))
                    }
                }
            }
            b'.' => {
                self.i += 1;
                let ini = self.i;
                while let Some(d) = self.byte() {
                    if d.is_ascii_alphanumeric() || d == b'_' {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                if self.byte() != Some(b'.') {
                    return Err(self.error("enumeracion sin cerrar"));
                }
                self.i += 1;
                Ok(Valor::Enum(&self.b[ini..self.i - 1]))
            }
            b'(' => {
                self.i += 1;
                Ok(Valor::Lista(self.lista(prof)?))
            }
            b'-' | b'+' | b'0'..=b'9' => self.numero(),
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let ini = self.i;
                while let Some(d) = self.byte() {
                    if d.is_ascii_alphanumeric() || d == b'_' || d == b'-' {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                let nombre = &self.b[ini..self.i];
                self.blancos();
                if self.byte() != Some(b'(') {
                    return Err(self.error("se esperaba «(» tras el tipo"));
                }
                self.i += 1;
                if prof > PROFUNDIDAD_MAXIMA {
                    return Err(self.error("demasiados valores anidados"));
                }
                self.blancos();
                let v = self.valor(prof + 1)?;
                self.blancos();
                if self.byte() != Some(b')') {
                    return Err(self.error("se esperaba «)» tras el valor tipado"));
                }
                self.i += 1;
                Ok(Valor::Tipado(nombre, Box::new(v)))
            }
            _ => Err(self.error("valor desconocido")),
        }
    }

    fn numero(&mut self) -> Result<Valor<'a>, ErrorValor> {
        let ini = self.i;
        if matches!(self.byte(), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let mut real = false;
        while let Some(d) = self.byte() {
            match d {
                b'0'..=b'9' => {}
                b'.' | b'E' | b'e' => real = true,
                b'-' | b'+'
                    if self.i > ini && matches!(self.b.get(self.i - 1), Some(b'E' | b'e')) => {}
                _ => break,
            }
            self.i += 1;
        }
        let t = &self.b[ini..self.i];
        if !real && let Some(e) = entero(t) {
            return Ok(Valor::Entero(e));
        }
        match real_de(t) {
            Some(r) => Ok(Valor::Real(r)),
            None => Err(self.error("numero mal escrito")),
        }
    }

    /// Salta un valor sin construirlo (para [`leer_atributo`]).
    fn saltar_valor(&mut self) -> Result<(), ErrorValor> {
        let mut prof = 0usize;
        loop {
            let Some(c) = self.byte() else {
                return Err(self.error("fin del archivo"));
            };
            match c {
                b'\'' => {
                    self.i += 1;
                    loop {
                        match self.b[self.i..].iter().position(|&x| x == b'\'') {
                            None => return Err(self.error("texto sin cerrar")),
                            Some(k) => {
                                self.i += k + 1;
                                if self.byte() == Some(b'\'') {
                                    self.i += 1;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                }
                b'"' => {
                    self.i += 1;
                    match self.b[self.i..].iter().position(|&x| x == b'"') {
                        None => return Err(self.error("binario sin cerrar")),
                        Some(k) => self.i += k + 1,
                    }
                }
                b'(' => {
                    prof += 1;
                    self.i += 1;
                }
                b')' => {
                    if prof == 0 {
                        return Ok(());
                    }
                    prof -= 1;
                    self.i += 1;
                }
                b',' if prof == 0 => return Ok(()),
                b';' => return Err(self.error("«;» dentro de una entidad")),
                _ => self.i += 1,
            }
        }
    }
}

fn buscar(h: &[u8], aguja: &[u8]) -> Option<usize> {
    h.windows(aguja.len()).position(|w| w == aguja)
}

fn entero(t: &[u8]) -> Option<i64> {
    let (neg, d) = match t.first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    if d.is_empty() || d.len() > 18 {
        return None;
    }
    let mut n: i64 = 0;
    for &c in d {
        if !c.is_ascii_digit() {
            return None;
        }
        n = n * 10 + i64::from(c - b'0');
    }
    Some(if neg { -n } else { n })
}

/// Potencias de diez exactas en f64.
const P10: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// Un real STEP (`1.`, `-2.5E-3`, `0.`). Camino rapido y exacto cuando la
/// mantisa cabe en 15 cifras y el exponente es pequeno (un redondeo); si no,
/// el de la libreria estandar.
pub(crate) fn real_de(t: &[u8]) -> Option<f64> {
    let mut i = 0;
    let neg = match t.first() {
        Some(b'-') => {
            i = 1;
            true
        }
        Some(b'+') => {
            i = 1;
            false
        }
        _ => false,
    };
    let mut mant: u64 = 0;
    let mut cifras = 0u32;
    let mut exp10: i32 = 0;
    let mut alguna = false;
    while let Some(&c) = t.get(i).filter(|c| c.is_ascii_digit()) {
        alguna = true;
        if cifras < 18 {
            mant = mant * 10 + u64::from(c - b'0');
            if mant != 0 {
                cifras += 1;
            }
        } else {
            exp10 += 1;
        }
        i += 1;
    }
    if t.get(i) == Some(&b'.') {
        i += 1;
        while let Some(&c) = t.get(i).filter(|c| c.is_ascii_digit()) {
            alguna = true;
            if cifras < 18 {
                mant = mant * 10 + u64::from(c - b'0');
                if mant != 0 {
                    cifras += 1;
                }
                exp10 -= 1;
            }
            i += 1;
        }
    }
    if !alguna {
        return None;
    }
    if matches!(t.get(i), Some(b'E' | b'e')) {
        i += 1;
        let neg_e = match t.get(i) {
            Some(b'-') => {
                i += 1;
                true
            }
            Some(b'+') => {
                i += 1;
                false
            }
            _ => false,
        };
        let mut e: i32 = 0;
        // `1.E` sin cifras se acepta como `1.`.
        while let Some(&c) = t.get(i).filter(|c| c.is_ascii_digit()) {
            e = e.saturating_mul(10).saturating_add(i32::from(c - b'0'));
            i += 1;
        }
        exp10 = exp10.saturating_add(if neg_e { -e } else { e });
    }
    if i != t.len() {
        return None;
    }
    let v = if cifras <= 15 && (-22..=22).contains(&exp10) {
        let m = mant as f64;
        if exp10 >= 0 {
            m * P10[exp10 as usize]
        } else {
            m / P10[(-exp10) as usize]
        }
    } else {
        // Raro: lo resuelve la libreria estandar con todo el texto.
        let s = std::str::from_utf8(t).ok()?;
        let s = s.trim_end_matches(['E', 'e']);
        let r: f64 = s.parse().ok()?;
        return Some(r);
    };
    Some(if neg { -v } else { v })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn atr(s: &str) -> Vec<Valor<'_>> {
        leer_atributos(s.as_bytes(), 0).unwrap()
    }

    #[test]
    fn lee_todos_los_tipos_de_valor() {
        let v = atr("('a''b',$,*,#12,.T.,-3,2.5E-1,(1.,2.),IFCLABEL('x'),\"0FF\")");
        assert_eq!(v[0], Valor::Texto(b"a''b"));
        assert_eq!(v[0].como_texto().unwrap(), "a'b");
        assert_eq!(v[1], Valor::Nulo);
        assert_eq!(v[2], Valor::Derivado);
        assert_eq!(v[3], Valor::Ref(12));
        assert_eq!(v[4].como_logico(), Some(true));
        assert_eq!(v[5], Valor::Entero(-3));
        assert_eq!(v[6], Valor::Real(0.25));
        assert_eq!(v[7].como_lista().len(), 2);
        assert_eq!(v[8].como_texto().unwrap(), "x");
        assert_eq!(v[9], Valor::Binario(b"0FF"));
    }

    #[test]
    fn reales_como_los_escribe_step() {
        for (t, r) in [
            ("1.", 1.0),
            ("0.", 0.0),
            ("-0.5", -0.5),
            ("1.E5", 1e5),
            ("1.5E-3", 1.5e-3),
            ("12345678901234567890.", 12345678901234567890.0),
            ("1.0E-300", 1e-300),
        ] {
            let v = real_de(t.as_bytes()).unwrap();
            assert!((v - r).abs() <= r.abs() * 1e-15, "{t}: {v} != {r}");
        }
        assert_eq!(real_de(b"-"), None);
        assert_eq!(real_de(b"1.2.3"), None);
    }

    #[test]
    fn el_punto_y_coma_dentro_de_un_texto_no_corta() {
        let v = atr("('a;b',/* comentario ) */ #3)");
        assert_eq!(v.len(), 2);
        assert_eq!(v[1], Valor::Ref(3));
    }

    #[test]
    fn un_atributo_suelto_sin_leer_los_demas() {
        let s = b"('g',#2,'nombre',(1,(2,3)),'x')";
        let v = leer_atributo(s, 0, 2).unwrap().unwrap();
        assert_eq!(v.como_texto().unwrap(), "nombre");
        let v = leer_atributo(s, 0, 4).unwrap().unwrap();
        assert_eq!(v.como_texto().unwrap(), "x");
        assert_eq!(leer_atributo(s, 0, 9).unwrap(), None);
    }

    #[test]
    fn errores_sin_panico() {
        for s in [
            "(", "('abc", "(1,", "(#)", "(.T)", "(((((", "(IFCX 1)", "(1 2)",
        ] {
            assert!(leer_atributos(s.as_bytes(), 0).is_err(), "{s}");
        }
        let hondo = "(".repeat(100) + &")".repeat(100);
        assert!(leer_atributos(hondo.as_bytes(), 0).is_err());
    }
}

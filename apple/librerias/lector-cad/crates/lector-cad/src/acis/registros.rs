//! De los bytes a **registros**: el SAT (texto) y el SAB (binario) guardan
//! lo mismo, una cabecera y una lista de registros terminados en `#` (o la
//! etiqueta 17), cada uno con su tipo (`plane-surface`...) y sus valores.
//! Aqui los dos quedan iguales; [`super::geometria`] les da sentido.

use super::LimitesAcis;
use crate::error::{Error, Resultado};

/// Un valor de un registro.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Ent(i64),
    Real(f64),
    /// Puntero a otro registro (`$n`, -1 = nulo).
    Ptr(i64),
    /// Una palabra: `forward`, `I`, `nurbs`, `cone`... (SAT, o etiqueta
    /// 13/14 del SAB).
    Id(String),
    /// Cadena (`@n texto` en SAT 7.0+, etiquetas 7/8/9 del SAB).
    Texto(String),
    /// Logico del SAB (etiquetas 10 y 11): el primer valor del enumerado
    /// (`forward`, `I`, `single`...) es `true`.
    Logico(bool),
    /// Enumerado del SAB (etiqueta 21).
    Enum(i64),
    /// Posicion o vector de 3 reales del SAB (etiquetas 19 y 20).
    Tres([f64; 3]),
    /// `{` y `}`: un subtipo.
    Abre,
    Cierra,
}

impl Valor {
    /// Si es un numero (entero o real).
    pub fn num(&self) -> Option<f64> {
        match self {
            Valor::Ent(i) => Some(*i as f64),
            Valor::Real(r) => Some(*r),
            _ => None,
        }
    }
    /// Si es una palabra, cual.
    pub fn id(&self) -> Option<&str> {
        match self {
            Valor::Id(s) => Some(s),
            _ => None,
        }
    }
}

/// Un registro: su tipo (con guiones, del mas derivado al mas basico:
/// `plane-surface`) y sus valores en orden.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Registro {
    pub tipo: String,
    pub valores: Vec<Valor>,
}

/// La cabecera de un SAT o SAB.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cabecera {
    /// Version del formato: 400, 700... o las de ASM (21500, 21800...).
    pub version: u32,
    /// Programa que lo escribio y version de ACIS/ASM.
    pub producto: String,
    pub acis: String,
    /// Milimetros por unidad (-1 = sin unidad).
    pub mm_por_unidad: f64,
    pub resabs: f64,
}

/// Lee los registros de un SAT (texto ya descifrado) o un SAB.
pub fn registros(
    d: &[u8],
    binario: bool,
    lim: &LimitesAcis,
) -> Resultado<(Cabecera, Vec<Registro>)> {
    if binario {
        sab(d, lim)
    } else {
        sat(d, lim)
    }
}

fn roto(m: &str) -> Error {
    Error::Corrupto(format!("datos ACIS: {m}"))
}

/// Las marcas que terminan los datos activos (lo de despues, historia, no
/// se lee).
fn es_fin(t: &str) -> bool {
    t.starts_with("End-of-ACIS-data")
        || t.starts_with("End-of-ASM-data")
        || t.starts_with("Begin-of-ACIS-History-Data")
        || t.starts_with("Begin-of-ASM-History-Data")
}

// ------------------------------------------------------------------ SAT

struct Texto<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Texto<'a> {
    fn blancos(&mut self) {
        while self.d.get(self.p).is_some_and(|c| c.is_ascii_whitespace()) {
            self.p += 1;
        }
    }
    /// La siguiente palabra (sin blancos). `#`, `{` y `}` pegados a otra
    /// palabra se separan.
    fn palabra(&mut self) -> Option<&'a str> {
        self.blancos();
        let ini = self.p;
        let c = *self.d.get(ini)?;
        if matches!(c, b'#' | b'{' | b'}') {
            self.p += 1;
            return std::str::from_utf8(self.d.get(ini..ini + 1)?).ok();
        }
        while self
            .d
            .get(self.p)
            .is_some_and(|c| !c.is_ascii_whitespace() && !matches!(c, b'#' | b'{' | b'}'))
        {
            self.p += 1;
        }
        Some(std::str::from_utf8(self.d.get(ini..self.p)?).unwrap_or("?"))
    }
    /// `n` bytes tras un blanco (las cadenas con largo).
    fn cadena(&mut self, n: usize) -> Option<String> {
        if self.d.get(self.p).is_some_and(|c| *c == b' ') {
            self.p += 1;
        }
        let fin = self.p.checked_add(n)?;
        let s = self.d.get(self.p..fin)?;
        self.p = fin;
        Some(String::from_utf8_lossy(s).into_owned())
    }
    /// El resto de la linea.
    fn linea(&mut self) -> &'a [u8] {
        let ini = self.p;
        while self.d.get(self.p).is_some_and(|c| *c != b'\n') {
            self.p += 1;
        }
        let l = self.d.get(ini..self.p).unwrap_or(&[]);
        self.p += 1;
        l
    }
}

fn numero(s: &str) -> Option<Valor> {
    let b = s.as_bytes();
    let c = *b.first()?;
    if !(c.is_ascii_digit() || c == b'-' || c == b'+' || c == b'.') {
        return None;
    }
    if let Ok(i) = s.parse::<i64>() {
        return Some(Valor::Ent(i));
    }
    s.parse::<f64>().ok().map(Valor::Real)
}

/// La cabecera de texto: version y cuentas, los tres textos con su largo
/// (con `@` desde 7.0) y unidades y tolerancias.
fn cabecera_sat(t: &mut Texto) -> Resultado<Cabecera> {
    let mut c = Cabecera::default();
    let l1 = String::from_utf8_lossy(t.linea()).into_owned();
    let mut p = l1.split_whitespace();
    c.version = p
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| roto("cabecera"))?;
    // Antes de ACIS 2.0 (version < 200: los 3DSOLID de R13 y R14 son 1.05
    // y 1.06) la cabecera es solo esa linea y ya siguen los registros.
    if c.version < 200 {
        c.mm_por_unidad = -1.0;
        c.resabs = 1e-6;
        return Ok(c);
    }
    // Linea 2: (largo, texto) x3. Los textos pueden tener espacios.
    let l2 = t.linea();
    let mut s = Texto { d: l2, p: 0 };
    let mut textos = Vec::new();
    for _ in 0..3 {
        let Some(w) = s.palabra() else { break };
        let n: usize = w.trim_start_matches('@').parse().unwrap_or(0);
        textos.push(s.cadena(n.min(1024)).unwrap_or_default());
    }
    c.producto = textos.first().cloned().unwrap_or_default();
    c.acis = textos.get(1).cloned().unwrap_or_default();
    let l3 = String::from_utf8_lossy(t.linea()).into_owned();
    let mut p = l3.split_whitespace().filter_map(|x| x.parse::<f64>().ok());
    c.mm_por_unidad = p.next().unwrap_or(1.0);
    c.resabs = p.next().unwrap_or(1e-6);
    Ok(c)
}

fn sat(d: &[u8], lim: &LimitesAcis) -> Resultado<(Cabecera, Vec<Registro>)> {
    let mut t = Texto { d, p: 0 };
    let cab = cabecera_sat(&mut t)?;
    let mut regs: Vec<Registro> = Vec::new();
    // Con numeros de secuencia («-12 face ...») se respetan.
    let mut con_numero: Vec<(i64, usize)> = Vec::new();
    'registros: while let Some(w) = t.palabra() {
        if es_fin(w) {
            break;
        }
        let mut tipo = w;
        let mut numero_reg = None;
        if let Some(Valor::Ent(n)) = numero(w) {
            numero_reg = Some(-n);
            match t.palabra() {
                Some(x) => tipo = x,
                None => break,
            }
        }
        let mut r = Registro {
            tipo: tipo.to_string(),
            valores: Vec::new(),
        };
        let mut prof = 0usize;
        loop {
            let Some(w) = t.palabra() else {
                break 'registros;
            };
            let v = match w {
                "#" if prof == 0 => break,
                "#" => {
                    // Un registro roto: se cierra donde se pueda.
                    break;
                }
                "{" => {
                    prof += 1;
                    if prof > lim.max_profundidad {
                        return Err(roto("subtipos demasiado anidados"));
                    }
                    Valor::Abre
                }
                "}" => {
                    prof = prof.saturating_sub(1);
                    Valor::Cierra
                }
                w if w.starts_with('$') => {
                    Valor::Ptr(w.get(1..).and_then(|x| x.parse().ok()).unwrap_or(-1))
                }
                w if w.starts_with('@') && cab.version >= 700 => {
                    let n: usize = w.get(1..).and_then(|x| x.parse().ok()).unwrap_or(0);
                    if n > d.len() {
                        return Err(roto("cadena demasiado larga"));
                    }
                    Valor::Texto(t.cadena(n).ok_or_else(|| roto("cadena cortada"))?)
                }
                w => match numero(w) {
                    Some(v) => v,
                    None => Valor::Id(w.to_string()),
                },
            };
            if r.valores.len() >= lim.max_valores {
                return Err(Error::Limite("valores de un registro ACIS"));
            }
            r.valores.push(v);
        }
        if let Some(n) = numero_reg {
            con_numero.push((n, regs.len()));
        }
        regs.push(r);
        if regs.len() > lim.max_registros {
            return Err(Error::Limite("registros ACIS"));
        }
    }
    Ok((cab, renumerar(regs, &con_numero)))
}

/// Si los registros traian numero de secuencia, cada uno va a su numero
/// (los huecos quedan vacios).
fn renumerar(regs: Vec<Registro>, con_numero: &[(i64, usize)]) -> Vec<Registro> {
    if con_numero.len() != regs.len()
        || con_numero
            .iter()
            .all(|&(n, i)| usize::try_from(n).ok() == Some(i))
    {
        return regs;
    }
    let max = con_numero.iter().map(|x| x.0).max().unwrap_or(0);
    if max < 0 || max as usize > regs.len().saturating_mul(4) + 16 {
        return regs;
    }
    let mut r: Vec<Registro> = vec![Registro::default(); max as usize + 1];
    for (&(n, _), reg) in con_numero.iter().zip(regs) {
        if let Some(x) = usize::try_from(n).ok().and_then(|n| r.get_mut(n)) {
            *x = reg;
        }
    }
    r
}

// ------------------------------------------------------------------ SAB

struct Binario<'a> {
    d: &'a [u8],
    p: usize,
}

impl Binario<'_> {
    fn u8(&mut self) -> Option<u8> {
        let c = *self.d.get(self.p)?;
        self.p += 1;
        Some(c)
    }
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let s = self.d.get(self.p..self.p.checked_add(N)?)?;
        self.p += N;
        s.try_into().ok()
    }
    fn i32(&mut self) -> Option<i32> {
        self.bytes::<4>().map(i32::from_le_bytes)
    }
    fn f64(&mut self) -> Option<f64> {
        self.bytes::<8>().map(f64::from_le_bytes)
    }
    fn cadena(&mut self, n: usize) -> Option<String> {
        let s = self.d.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(String::from_utf8_lossy(s).into_owned())
    }
    /// Un valor con su etiqueta. `None` al acabarse.
    fn valor(&mut self) -> Option<Result<Valor, u8>> {
        let t = self.u8()?;
        Some(Ok(match t {
            2 => Valor::Ent(i64::from(self.u8()? as i8)),
            3 => Valor::Ent(i64::from(i16::from_le_bytes(self.bytes::<2>()?))),
            4 => Valor::Ent(i64::from(self.i32()?)),
            5 => Valor::Real(f64::from(f32::from_le_bytes(self.bytes::<4>()?))),
            6 => Valor::Real(self.f64()?),
            7 => {
                let n = self.u8()? as usize;
                Valor::Texto(self.cadena(n)?)
            }
            8 => {
                let n = u16::from_le_bytes(self.bytes::<2>()?) as usize;
                Valor::Texto(self.cadena(n)?)
            }
            9 => {
                let n = u32::from_le_bytes(self.bytes::<4>()?) as usize;
                Valor::Texto(self.cadena(n)?)
            }
            10 => Valor::Logico(false),
            11 => Valor::Logico(true),
            12 => Valor::Ptr(i64::from(self.i32()?)),
            // 13: palabra final del tipo; 14: parte con guion. Se marcan
            // para juntar el tipo del registro.
            13 => {
                let n = self.u8()? as usize;
                Valor::Id(self.cadena(n)?)
            }
            14 => {
                let n = self.u8()? as usize;
                let mut s = self.cadena(n)?;
                s.push('-');
                Valor::Id(s)
            }
            15 => Valor::Abre,
            16 => Valor::Cierra,
            17 => Valor::Id("#".into()),
            19 | 20 => Valor::Tres([self.f64()?, self.f64()?, self.f64()?]),
            21 => Valor::Enum(i64::from(self.i32()?)),
            // 22: un par de reales (parametros uv).
            22 => {
                let a = self.f64()?;
                let b = self.f64()?;
                return Some(Ok(Valor::Tres([a, b, 0.0])));
            }
            // 18: cadena con largo de 4 bytes (como la 9).
            18 => {
                let n = u32::from_le_bytes(self.bytes::<4>()?) as usize;
                Valor::Texto(self.cadena(n)?)
            }
            // 23: entero de 8 bytes (las superficies de ASM 223: extrusion,
            // revolucion y barrido de AutoCAD 2018+).
            23 => {
                let x = i64::from_le_bytes(self.bytes::<8>()?);
                Valor::Ent(x)
            }
            otro => return Some(Err(otro)),
        }))
    }
}

fn sab(d: &[u8], lim: &LimitesAcis) -> Resultado<(Cabecera, Vec<Registro>)> {
    let cuerpo = d
        .strip_prefix(super::CABECERA_SAB)
        .or_else(|| d.strip_prefix(super::CABECERA_SAB_ASM))
        .ok_or_else(|| roto("no es SAB"))?;
    let mut b = Binario { d: cuerpo, p: 0 };
    let mut cab = Cabecera {
        version: b.i32().ok_or_else(|| roto("cabecera"))?.max(0) as u32,
        ..Default::default()
    };
    for _ in 0..3 {
        b.i32().ok_or_else(|| roto("cabecera"))?;
    }
    let mut textos = Vec::new();
    let mut reales = Vec::new();
    while textos.len() < 3 || reales.len() < 3 {
        match b.valor() {
            Some(Ok(Valor::Texto(s))) => textos.push(s),
            Some(Ok(v)) => match v.num() {
                Some(x) => reales.push(x),
                None => return Err(roto("cabecera SAB")),
            },
            _ => return Err(roto("cabecera SAB")),
        }
    }
    cab.producto = textos.first().cloned().unwrap_or_default();
    cab.acis = textos.get(1).cloned().unwrap_or_default();
    cab.mm_por_unidad = reales.first().copied().unwrap_or(1.0);
    cab.resabs = reales.get(1).copied().unwrap_or(1e-6);
    let mut regs: Vec<Registro> = Vec::new();
    let mut r = Registro::default();
    let mut con_tipo = false;
    let mut prof = 0usize;
    while let Some(v) = b.valor() {
        let v = v.map_err(|t| roto(&format!("etiqueta SAB desconocida {t}")))?;
        match v {
            Valor::Id(s) if s == "#" => {
                if es_fin(&r.tipo) {
                    break;
                }
                regs.push(std::mem::take(&mut r));
                con_tipo = false;
                prof = 0;
                if regs.len() > lim.max_registros {
                    return Err(Error::Limite("registros ACIS"));
                }
            }
            // El tipo del registro: partes con guion y una final.
            Valor::Id(s) if !con_tipo => {
                con_tipo = !s.ends_with('-');
                r.tipo.push_str(&s);
                if con_tipo && es_fin(&r.tipo) {
                    break;
                }
            }
            Valor::Id(s) if s.ends_with('-') => {
                // Dentro de los datos, «spline-» + «surface»: se juntan.
                r.valores.push(Valor::Id(s));
            }
            v => {
                match v {
                    Valor::Abre => {
                        prof += 1;
                        if prof > lim.max_profundidad {
                            return Err(roto("subtipos demasiado anidados"));
                        }
                    }
                    Valor::Cierra => prof = prof.saturating_sub(1),
                    _ => {}
                }
                if r.valores.len() >= lim.max_valores {
                    return Err(Error::Limite("valores de un registro ACIS"));
                }
                // «ident-» seguido de «ident»: una sola palabra con guion.
                if let (Valor::Id(s), Some(Valor::Id(prev))) = (&v, r.valores.last_mut()) {
                    if prev.ends_with('-') {
                        prev.push_str(s);
                        continue;
                    }
                }
                r.valores.push(v);
            }
        }
        // Las marcas de fin del SAB son «End-», «of-»... con etiquetas de tipo.
        if r.tipo.starts_with("End-") || r.tipo.starts_with("Begin-") {
            break;
        }
    }
    Ok((cab, regs))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    #[test]
    fn sat_con_numeros_y_subtipos() {
        let t = b"400 0 1 0\n11 Scheme AIDE 11 ACIS 4.0 NT 24 Mon Apr 12 13:59:03 1998\n25.4 1e-06 1e-10\n-0 body $1 $2 $-1 $3 #\n-1 spline-surface $-1 forward { ref 8 } I I I I #\n-2 lump $-1 $-1 $5 $0 #\nEnd-of-ACIS-data\n";
        let (c, r) = registros(t, false, &LimitesAcis::default()).unwrap();
        assert_eq!(c.version, 400);
        assert_eq!(c.producto, "Scheme AIDE");
        assert_eq!(c.mm_por_unidad, 25.4);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].tipo, "body");
        assert_eq!(r[0].valores[1], Valor::Ptr(2));
        assert_eq!(r[1].valores[2], Valor::Abre);
        assert_eq!(r[1].valores[3].id(), Some("ref"));
        assert_eq!(r[2].tipo, "lump");
    }

    #[test]
    fn sat_cadenas_con_arroba() {
        let t = b"700 0 1 0\n@8 acadrust @8 ACIS 7.0 @24 Thu Jan 01 00:00:00 2023\n10 1e-006 1e-010\nedge $-1 -1 $1 0 $2 1 $3 $4 forward @7 unknown #\nEnd-of-ACIS-data";
        let (c, r) = registros(t, false, &LimitesAcis::default()).unwrap();
        assert_eq!(c.acis, "ACIS 7.0");
        assert_eq!(r[0].valores.last(), Some(&Valor::Texto("unknown".into())));
    }
}

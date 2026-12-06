//! **Gestión de color mínima propia** (fase 2, dic-2026), escrita desde ICC.1:2022 (perfiles ICC v2 y v4): de un
//! perfil de entrada (`ICCBased` de un PDF) a sRGB. Entiende lo que llevan los perfiles de verdad:
//!
//! - matriz y curvas (RGB: `rXYZ gXYZ bXYZ` + `rTRC gTRC bTRC`; gris: `kTRC`), con curvas `curv` y `para`;
//! - tablas (`A2B0`, si no `A2B1`): `mft1` (lut8), `mft2` (lut16) y `mAB ` (lutAToB: curvas A, CLUT, curvas M,
//!   matriz y curvas B), con el PCS en XYZ o en Lab (con sus codificaciones de 8, 16 bits y la heredada de v2).
//!
//! Del PCS (D50) a sRGB con la adaptación de Bradford. Para que pintar no cueste, cada perfil se **muestrea una vez**
//! en una rejilla (256 valores para 1 componente, 33³ para 3, 17⁴ para 4) y luego se interpola; los perfiles se guardan
//! en una caché por su contenido. Un perfil RGB que ya es sRGB (o casi) no se convierte.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Una transformación ya muestreada de `n` componentes (0–1) a sRGB.
#[derive(Debug)]
pub struct Icc {
    pub n: usize,
    lado: usize,
    rejilla: Vec<[f32; 3]>,
}

fn u32be(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?))
}
fn u16be(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(i..i + 2)?.try_into().ok()?))
}
fn s15(d: &[u8], i: usize) -> Option<f64> {
    Some(i32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as f64 / 65536.0)
}

/// Una curva de 0–1 a 0–1.
#[derive(Clone, Debug)]
enum Curva {
    Identidad,
    Gamma(f64),
    Tabla(Vec<f64>),
    /// Tipo de función de `para` y sus parámetros (g, a, b, c, d, e, f).
    Param(u16, [f64; 7]),
}

impl Curva {
    /// Lee una curva `curv` o `para` en `d[i..]`; devuelve también su largo en bytes (sin relleno).
    fn leer(d: &[u8], i: usize) -> Option<(Curva, usize)> {
        let tipo = d.get(i..i + 4)?;
        match tipo {
            b"curv" => {
                let n = u32be(d, i + 8)? as usize;
                if n > 1 << 16 {
                    return None;
                }
                let c = match n {
                    0 => Curva::Identidad,
                    1 => Curva::Gamma(u16be(d, i + 12)? as f64 / 256.0),
                    _ => Curva::Tabla((0..n).map(|k| u16be(d, i + 12 + 2 * k).map(|v| v as f64 / 65535.0)).collect::<Option<Vec<_>>>()?),
                };
                Some((c, 12 + 2 * n))
            }
            b"para" => {
                let f = u16be(d, i + 8)?;
                let np = match f {
                    0 => 1,
                    1 => 3,
                    2 => 4,
                    3 => 5,
                    4 => 7,
                    _ => return None,
                };
                let mut p = [0f64; 7];
                for (k, v) in p.iter_mut().enumerate().take(np) {
                    *v = s15(d, i + 12 + 4 * k)?;
                }
                Some((Curva::Param(f, p), 12 + 4 * np))
            }
            _ => None,
        }
    }

    fn eval(&self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Curva::Identidad => x,
            Curva::Gamma(g) => x.powf(*g),
            Curva::Tabla(t) => interp_1d(t, x),
            Curva::Param(f, p) => {
                let [g, a, b, c, d, e, ff] = *p;
                let pot = |v: f64| if v > 0.0 { v.powf(g) } else { 0.0 };
                match f {
                    0 => pot(x),
                    1 => {
                        if a != 0.0 && x >= -b / a {
                            pot(a * x + b)
                        } else {
                            0.0
                        }
                    }
                    2 => {
                        if a != 0.0 && x >= -b / a {
                            pot(a * x + b) + c
                        } else {
                            c
                        }
                    }
                    3 => {
                        if x >= d {
                            pot(a * x + b)
                        } else {
                            c * x
                        }
                    }
                    _ => {
                        if x >= d {
                            pot(a * x + b) + e
                        } else {
                            c * x + ff
                        }
                    }
                }
                .clamp(0.0, 1.0)
            }
        }
    }
}

fn interp_1d(t: &[f64], x: f64) -> f64 {
    if t.is_empty() {
        return x;
    }
    let p = x.clamp(0.0, 1.0) * (t.len() - 1) as f64;
    let i = (p.floor() as usize).min(t.len() - 1);
    let j = (i + 1).min(t.len() - 1);
    let f = p - i as f64;
    t[i] + (t[j] - t[i]) * f
}

/// Una tabla de varias dimensiones (`dims[k]` puntos en la dimensión k; la primera varía más despacio), con `o`
/// salidas por punto, ya en 0–1. Interpolación multilineal.
#[derive(Clone, Debug)]
struct Clut {
    dims: Vec<usize>,
    o: usize,
    v: Vec<f64>,
}

impl Clut {
    fn eval(&self, x: &[f64], out: &mut [f64]) {
        let n = self.dims.len();
        // Índice base y fracción por dimensión.
        let mut base = [0usize; 8];
        let mut frac = [0f64; 8];
        for k in 0..n {
            let g = self.dims[k];
            let p = x[k].clamp(0.0, 1.0) * (g - 1) as f64;
            let i = (p.floor() as usize).min(g.saturating_sub(2));
            base[k] = i;
            frac[k] = if g > 1 { (p - i as f64).clamp(0.0, 1.0) } else { 0.0 };
        }
        // Pasos de cada dimensión en el vector plano.
        let mut paso = [0usize; 8];
        let mut s = self.o;
        for k in (0..n).rev() {
            paso[k] = s;
            s *= self.dims[k];
        }
        for v in out.iter_mut().take(self.o) {
            *v = 0.0;
        }
        for esquina in 0..(1usize << n) {
            let mut peso = 1.0;
            let mut idx = 0usize;
            for k in 0..n {
                let arriba = (esquina >> k) & 1 == 1;
                let g = self.dims[k];
                let ik = if arriba && g > 1 { base[k] + 1 } else { base[k] };
                peso *= if arriba { frac[k] } else { 1.0 - frac[k] };
                idx += ik * paso[k];
            }
            if peso == 0.0 {
                continue;
            }
            for (c, v) in out.iter_mut().enumerate().take(self.o) {
                *v += peso * self.v.get(idx + c).copied().unwrap_or(0.0);
            }
        }
    }
}

/// Cómo se codifica el PCS en la salida de una tabla.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pcs {
    Xyz,
    Lab,
}

#[derive(Clone, Debug)]
enum Transf {
    /// RGB por matriz y curvas: las columnas son rXYZ, gXYZ y bXYZ.
    Matriz { m: [[f64; 3]; 3], trc: [Curva; 3] },
    Gris(Curva),
    /// lut8/lut16 (`legado16`: la codificación Lab de v2 en 16 bits, 0xFF00 = 100).
    Lut { entrada: Vec<Curva>, clut: Clut, salida: Vec<Curva>, legado16: bool, ocho: bool },
    /// lutAToB.
    Ab { a: Vec<Curva>, clut: Option<Clut>, m: Vec<Curva>, matriz: Option<[f64; 12]>, b: Vec<Curva> },
}

const D50: [f64; 3] = [0.9642, 1.0, 0.8249];

/// De XYZ (D50, Y del blanco = 1) a sRGB 0–1 (Bradford D50 → D65 ya metido en la matriz).
fn xyz_a_srgb(x: f64, y: f64, z: f64) -> [f32; 3] {
    let r = 3.133_856_1 * x - 1.616_866_7 * y - 0.490_614_6 * z;
    let g = -0.978_768_4 * x + 1.916_141_5 * y + 0.033_454_0 * z;
    let b = 0.071_945_3 * x - 0.228_991_4 * y + 1.405_242_7 * z;
    let gam = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        (if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) as f32
    };
    [gam(r), gam(g), gam(b)]
}

fn lab_a_xyz(l: f64, a: f64, b: f64) -> [f64; 3] {
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let g = |t: f64| if t > 6.0 / 29.0 { t * t * t } else { 3.0 * (6.0f64 / 29.0).powi(2) * (t - 4.0 / 29.0) };
    [D50[0] * g(fx), D50[1] * g(fy), D50[2] * g(fz)]
}

struct Perfil {
    n: usize,
    pcs: Pcs,
    t: Transf,
}

fn etiquetas(d: &[u8]) -> HashMap<[u8; 4], (usize, usize)> {
    let mut m = HashMap::new();
    let Some(n) = u32be(d, 128) else { return m };
    for k in 0..(n as usize).min(1000) {
        let o = 132 + 12 * k;
        let (Some(sig), Some(off), Some(len)) = (d.get(o..o + 4), u32be(d, o + 4), u32be(d, o + 8)) else { break };
        let sig: [u8; 4] = sig.try_into().unwrap();
        if (off as usize) < d.len() {
            m.insert(sig, (off as usize, (len as usize).min(d.len() - off as usize)));
        }
    }
    m
}

fn curvas(d: &[u8], mut i: usize, n: usize) -> Option<Vec<Curva>> {
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let (c, l) = Curva::leer(d, i)?;
        v.push(c);
        i += l.div_ceil(4) * 4;
    }
    Some(v)
}

fn leer_lut(d: &[u8], i: usize) -> Option<Transf> {
    let tipo = d.get(i..i + 4)?;
    match tipo {
        b"mft1" | b"mft2" => {
            let ocho = tipo == b"mft1";
            let ni = *d.get(i + 8)? as usize;
            let no = *d.get(i + 9)? as usize;
            let g = *d.get(i + 10)? as usize;
            if ni == 0 || ni > 8 || no == 0 || no > 8 || g < 2 {
                return None;
            }
            let (nin, nout, mut k) = if ocho { (256usize, 256usize, i + 48) } else { (u16be(d, i + 48)? as usize, u16be(d, i + 50)? as usize, i + 52) };
            if nin < 2 || nout < 2 || nin > 4096 || nout > 4096 {
                return None;
            }
            let leer_v = |k: usize| -> Option<f64> { if ocho { d.get(k).map(|&b| b as f64 / 255.0) } else { u16be(d, k).map(|v| v as f64 / 65535.0) } };
            let tam = if ocho { 1 } else { 2 };
            let mut entrada = Vec::with_capacity(ni);
            for _ in 0..ni {
                entrada.push(Curva::Tabla((0..nin).map(|j| leer_v(k + j * tam)).collect::<Option<Vec<_>>>()?));
                k += nin * tam;
            }
            let total = g.checked_pow(ni as u32)?.checked_mul(no)?;
            if total > 1 << 22 {
                return None;
            }
            let v = (0..total).map(|j| leer_v(k + j * tam)).collect::<Option<Vec<_>>>()?;
            k += total * tam;
            let clut = Clut { dims: vec![g; ni], o: no, v };
            let mut salida = Vec::with_capacity(no);
            for _ in 0..no {
                salida.push(Curva::Tabla((0..nout).map(|j| leer_v(k + j * tam)).collect::<Option<Vec<_>>>()?));
                k += nout * tam;
            }
            Some(Transf::Lut { entrada, clut, salida, legado16: !ocho, ocho })
        }
        b"mAB " => {
            let ni = *d.get(i + 8)? as usize;
            let no = *d.get(i + 9)? as usize;
            if ni == 0 || ni > 8 || no == 0 || no > 8 {
                return None;
            }
            let off = |k: usize| u32be(d, i + k).map(|v| v as usize);
            let (ob, om, omc, oc, oa) = (off(12)?, off(16)?, off(20)?, off(24)?, off(28)?);
            let b = if ob > 0 { curvas(d, i + ob, no)? } else { vec![Curva::Identidad; no] };
            let matriz = if om > 0 {
                let mut m = [0f64; 12];
                for (k, v) in m.iter_mut().enumerate() {
                    *v = s15(d, i + om + 4 * k)?;
                }
                Some(m)
            } else {
                None
            };
            let m = if omc > 0 { curvas(d, i + omc, no)? } else { vec![Curva::Identidad; no] };
            let a = if oa > 0 { curvas(d, i + oa, ni)? } else { vec![Curva::Identidad; ni] };
            let clut = if oc > 0 {
                let c = i + oc;
                let dims: Vec<usize> = (0..ni).map(|k| d.get(c + k).map(|&g| g as usize)).collect::<Option<Vec<_>>>()?;
                if dims.iter().any(|&g| g < 2) {
                    return None;
                }
                let prec = *d.get(c + 16)? as usize;
                let total = dims.iter().try_fold(no, |a, &g| a.checked_mul(g))?;
                if total > 1 << 22 || !(prec == 1 || prec == 2) {
                    return None;
                }
                let k = c + 20;
                let v = (0..total)
                    .map(|j| if prec == 1 { d.get(k + j).map(|&b| b as f64 / 255.0) } else { u16be(d, k + 2 * j).map(|v| v as f64 / 65535.0) })
                    .collect::<Option<Vec<_>>>()?;
                Some(Clut { dims, o: no, v })
            } else {
                None
            };
            Some(Transf::Ab { a, clut, m, matriz, b })
        }
        _ => None,
    }
}

fn xyz_tag(d: &[u8], e: &HashMap<[u8; 4], (usize, usize)>, k: &[u8; 4]) -> Option<[f64; 3]> {
    let (o, _) = *e.get(k)?;
    if d.get(o..o + 4)? != b"XYZ " {
        return None;
    }
    Some([s15(d, o + 8)?, s15(d, o + 12)?, s15(d, o + 16)?])
}

fn leer_perfil(d: &[u8]) -> Option<Perfil> {
    if d.len() < 132 || d.get(36..40)? != b"acsp" {
        return None;
    }
    let espacio = d.get(16..20)?;
    let n = match espacio {
        b"GRAY" => 1,
        b"RGB " | b"Lab " | b"XYZ " => 3,
        b"CMYK" => 4,
        _ => return None,
    };
    let pcs = if d.get(20..24)? == b"Lab " { Pcs::Lab } else { Pcs::Xyz };
    let e = etiquetas(d);
    // Las tablas, si están (perceptual, si no la colorimétrica relativa).
    for t in [b"A2B0", b"A2B1"] {
        if let Some(&(o, _)) = e.get(t) {
            if let Some(t) = leer_lut(d, o) {
                return Some(Perfil { n, pcs, t });
            }
        }
    }
    match n {
        1 => {
            let (o, _) = *e.get(b"kTRC")?;
            Some(Perfil { n, pcs: Pcs::Xyz, t: Transf::Gris(Curva::leer(d, o)?.0) })
        }
        3 => {
            let r = xyz_tag(d, &e, b"rXYZ")?;
            let g = xyz_tag(d, &e, b"gXYZ")?;
            let b = xyz_tag(d, &e, b"bXYZ")?;
            let c = |k: &[u8; 4]| e.get(k).and_then(|&(o, _)| Curva::leer(d, o)).map(|x| x.0);
            let trc = [c(b"rTRC")?, c(b"gTRC")?, c(b"bTRC")?];
            Some(Perfil { n, pcs: Pcs::Xyz, t: Transf::Matriz { m: [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]], trc } })
        }
        _ => None,
    }
}

impl Perfil {
    /// De `x` (n componentes, 0–1) a sRGB.
    fn a_srgb(&self, x: &[f64]) -> [f32; 3] {
        let mut o = [0f64; 8];
        let pcs_norm: [f64; 3];
        match &self.t {
            Transf::Gris(c) => {
                let y = c.eval(x[0]);
                return xyz_a_srgb(D50[0] * y, y, D50[2] * y);
            }
            Transf::Matriz { m, trc } => {
                let l = [trc[0].eval(x[0]), trc[1].eval(x[1]), trc[2].eval(x[2])];
                let xyz = [0, 1, 2].map(|f| m[f][0] * l[0] + m[f][1] * l[1] + m[f][2] * l[2]);
                return xyz_a_srgb(xyz[0], xyz[1], xyz[2]);
            }
            Transf::Lut { entrada, clut, salida, legado16, ocho } => {
                let mut v = [0f64; 8];
                for (k, c) in entrada.iter().enumerate() {
                    v[k] = c.eval(x[k]);
                }
                clut.eval(&v[..entrada.len()], &mut o);
                let mut p = [0f64; 3];
                for k in 0..3.min(salida.len()) {
                    p[k] = salida[k].eval(o[k]);
                }
                if self.pcs == Pcs::Lab {
                    let (l, a, b) = if *ocho {
                        (p[0] * 100.0, p[1] * 255.0 - 128.0, p[2] * 255.0 - 128.0)
                    } else if *legado16 {
                        let f = 65535.0 / 65280.0;
                        (p[0] * f * 100.0, p[1] * f * 255.0 - 128.0, p[2] * f * 255.0 - 128.0)
                    } else {
                        (p[0] * 100.0, p[1] * 255.0 - 128.0, p[2] * 255.0 - 128.0)
                    };
                    let xyz = lab_a_xyz(l, a, b);
                    return xyz_a_srgb(xyz[0], xyz[1], xyz[2]);
                }
                pcs_norm = [p[0] * 65535.0 / 32768.0, p[1] * 65535.0 / 32768.0, p[2] * 65535.0 / 32768.0];
                return xyz_a_srgb(pcs_norm[0], pcs_norm[1], pcs_norm[2]);
            }
            Transf::Ab { a, clut, m, matriz, b } => {
                let mut v = [0f64; 8];
                for (k, c) in a.iter().enumerate() {
                    v[k] = c.eval(x[k]);
                }
                let mut w = [0f64; 8];
                let nw = match clut {
                    Some(c) => {
                        c.eval(&v[..a.len()], &mut w);
                        c.o
                    }
                    None => {
                        w[..a.len()].copy_from_slice(&v[..a.len()]);
                        a.len()
                    }
                };
                for k in 0..nw.min(m.len()) {
                    w[k] = m[k].eval(w[k]);
                }
                if let Some(mt) = matriz {
                    let y = [0, 1, 2].map(|f| mt[3 * f] * w[0] + mt[3 * f + 1] * w[1] + mt[3 * f + 2] * w[2] + mt[9 + f]);
                    w[..3].copy_from_slice(&y);
                }
                let mut p = [0f64; 3];
                for k in 0..3.min(b.len()) {
                    p[k] = b[k].eval(w[k]);
                }
                if self.pcs == Pcs::Lab {
                    let xyz = lab_a_xyz(p[0] * 100.0, p[1] * 255.0 - 128.0, p[2] * 255.0 - 128.0);
                    return xyz_a_srgb(xyz[0], xyz[1], xyz[2]);
                }
                let f = 65535.0 / 32768.0;
                return xyz_a_srgb(p[0] * f, p[1] * f, p[2] * f);
            }
        }
    }

    /// Si es un RGB que ya es sRGB (primarios y curvas casi iguales): mejor no tocarlo.
    fn es_srgb(&self) -> bool {
        let Transf::Matriz { m, .. } = &self.t else { return false };
        // Los primarios de sRGB adaptados a D50.
        let s = [[0.4361, 0.3851, 0.1431], [0.2225, 0.7169, 0.0606], [0.0139, 0.0971, 0.7141]];
        let cerca = (0..3).all(|f| (0..3).all(|c| (m[f][c] - s[f][c]).abs() < 0.004));
        cerca && [0.0, 0.2, 0.5, 0.8, 1.0].iter().all(|&v| {
            let r = self.a_srgb(&[v, v, v]);
            (r[0] as f64 - v).abs() < 0.02 && (r[1] as f64 - v).abs() < 0.02
        })
    }
}

impl Icc {
    /// La transformación de un perfil ICC (`n_pdf`: la `/N` del PDF, que manda). `None` si no se entiende o si es
    /// sRGB (entonces vale el espacio de dispositivo).
    pub fn desde(datos: &[u8], n_pdf: usize) -> Option<Arc<Icc>> {
        let clave = {
            let mut h = 0xcbf29ce484222325u64;
            for &b in datos {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
            h ^ datos.len() as u64
        };
        static CACHE: OnceLock<Mutex<HashMap<u64, Option<Arc<Icc>>>>> = OnceLock::new();
        let c = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(x) = c.lock().unwrap().get(&clave) {
            return x.clone();
        }
        let r = (|| {
            // Los de espacio Lab o XYZ llevan otros rangos en el PDF: con su alternativo, como antes.
            if matches!(datos.get(16..20), Some(b"Lab ") | Some(b"XYZ ")) {
                return None;
            }
            let p = leer_perfil(datos)?;
            if p.n != n_pdf || p.es_srgb() {
                return None;
            }
            let lado: usize = match p.n {
                1 => 256,
                3 => 33,
                _ => 17,
            };
            let total = lado.pow(p.n as u32);
            let mut rejilla = Vec::with_capacity(total);
            let mut x = [0f64; 4];
            for k in 0..total {
                let mut r = k;
                for d in (0..p.n).rev() {
                    x[d] = (r % lado) as f64 / (lado - 1) as f64;
                    r /= lado;
                }
                rejilla.push(p.a_srgb(&x[..p.n]));
            }
            Some(Arc::new(Icc { n: p.n, lado, rejilla }))
        })();
        let mut g = c.lock().unwrap();
        if g.len() > 32 {
            g.clear();
        }
        g.insert(clave, r.clone());
        r
    }

    /// El color (componentes 0–1) en sRGB, interpolando en la rejilla.
    pub fn a_rgb(&self, c: &[f32]) -> [f32; 3] {
        let l = self.lado;
        let n = self.n;
        let mut base = [0usize; 4];
        let mut frac = [0f32; 4];
        for k in 0..n {
            let p = c.get(k).copied().unwrap_or(0.0).clamp(0.0, 1.0) * (l - 1) as f32;
            let i = (p as usize).min(l - 2);
            base[k] = i;
            frac[k] = p - i as f32;
        }
        let mut out = [0f32; 3];
        for esquina in 0..(1usize << n) {
            let mut peso = 1.0;
            let mut idx = 0usize;
            for k in 0..n {
                let arriba = (esquina >> k) & 1 == 1;
                peso *= if arriba { frac[k] } else { 1.0 - frac[k] };
                idx = idx * l + base[k] + arriba as usize;
            }
            if peso == 0.0 {
                continue;
            }
            let v = self.rejilla[idx];
            for j in 0..3 {
                out[j] += peso * v[j];
            }
        }
        out
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un perfil RGB de matriz y curvas hecho aquí (con primarios de Adobe RGB y gamma 2,2).
    fn perfil_rgb(prim: [[f64; 3]; 3], gamma: f64) -> Vec<u8> {
        let mut etiquetas: Vec<([u8; 4], Vec<u8>)> = Vec::new();
        let s15 = |v: f64| ((v * 65536.0).round() as i32).to_be_bytes();
        for (k, sig) in [b"rXYZ", b"gXYZ", b"bXYZ"].iter().enumerate() {
            let mut t = b"XYZ \0\0\0\0".to_vec();
            for f in 0..3 {
                t.extend_from_slice(&s15(prim[f][k]));
            }
            etiquetas.push((**sig, t));
        }
        for sig in [b"rTRC", b"gTRC", b"bTRC"] {
            let mut t = b"curv\0\0\0\0".to_vec();
            t.extend_from_slice(&1u32.to_be_bytes());
            t.extend_from_slice(&(((gamma * 256.0).round()) as u16).to_be_bytes());
            t.extend_from_slice(&[0, 0]);
            etiquetas.push((*sig, t));
        }
        let mut d = vec![0u8; 128];
        d[16..20].copy_from_slice(b"RGB ");
        d[20..24].copy_from_slice(b"XYZ ");
        d[36..40].copy_from_slice(b"acsp");
        d.extend_from_slice(&(etiquetas.len() as u32).to_be_bytes());
        let mut off = 128 + 4 + 12 * etiquetas.len();
        let mut cuerpo = Vec::new();
        for (sig, t) in &etiquetas {
            d.extend_from_slice(sig);
            d.extend_from_slice(&((off) as u32).to_be_bytes());
            d.extend_from_slice(&(t.len() as u32).to_be_bytes());
            cuerpo.extend_from_slice(t);
            off += t.len();
        }
        d.extend_from_slice(&cuerpo);
        let l = d.len() as u32;
        d[0..4].copy_from_slice(&l.to_be_bytes());
        d
    }

    #[test]
    fn srgb_no_se_toca_y_adobe_rgb_si() {
        let srgb = perfil_rgb([[0.4361, 0.3851, 0.1431], [0.2225, 0.7169, 0.0606], [0.0139, 0.0971, 0.7141]], 2.2);
        assert!(Icc::desde(&srgb, 3).is_none(), "sRGB se deja como RGB");
        // Adobe RGB (1998) adaptado a D50: su verde puro es más saturado de lo que cabe en sRGB.
        let adobe = perfil_rgb([[0.6097, 0.2053, 0.1492], [0.3111, 0.6257, 0.0632], [0.0195, 0.0609, 0.7446]], 2.2);
        let t = Icc::desde(&adobe, 3).expect("perfil");
        let g = t.a_rgb(&[0.0, 1.0, 0.0]);
        assert!(g[0] < 0.05 && g[1] > 0.95 && g[2] < 0.3, "{g:?}");
        // El gris sigue siendo gris.
        let m = t.a_rgb(&[0.5, 0.5, 0.5]);
        assert!((m[0] - m[1]).abs() < 0.02 && (m[1] - m[2]).abs() < 0.02 && (m[1] - 0.5).abs() < 0.05, "{m:?}");
        // Un rojo medio de Adobe RGB es algo más rojo en sRGB.
        let r = t.a_rgb(&[0.6, 0.2, 0.2]);
        assert!(r[0] > 0.6, "{r:?}");
    }

    /// Con `ICC_PRUEBA=perfil.icc`: imprime unos colores (para mirar a mano un perfil de verdad).
    #[test]
    fn perfil_de_fuera() {
        let Ok(r) = std::env::var("ICC_PRUEBA") else { return };
        let d = std::fs::read(r).unwrap();
        let p = leer_perfil(&d).expect("perfil");
        let muestras: Vec<Vec<f64>> = match p.n {
            4 => vec![vec![0.0; 4], vec![1.0, 0.0, 0.0, 0.0], vec![0.0, 1.0, 0.0, 0.0], vec![0.0, 0.0, 1.0, 0.0], vec![0.0, 0.0, 0.0, 1.0], vec![0.5, 0.5, 0.5, 0.0]],
            3 => vec![vec![0.0; 3], vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0], vec![0.0, 0.0, 1.0], vec![1.0; 3], vec![0.5; 3]],
            _ => vec![vec![0.0], vec![0.5], vec![1.0]],
        };
        for m in muestras {
            let c = p.a_srgb(&m);
            eprintln!("{m:?} -> {:?}", c.map(|v| (v * 255.0).round() as u8));
        }
    }
}

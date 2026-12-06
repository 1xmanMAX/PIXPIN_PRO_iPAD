//! **Los espacios de color** (ISO 32000-1, 8.6): de dispositivo (Gray, RGB, CMYK), CIE (CalGray, CalRGB, Lab,
//! ICCBased —por su número de componentes o su `/Alternate`—) y especiales (Indexed, Separation, DeviceN con su
//! función de tinte, Pattern). Todo acaba en sRGB de 8 bits, que es lo que pinta la pantalla. Los ICCBased pasan por
//! la gestión de color propia ([super::icc]); si su perfil no se entiende, como su espacio de dispositivo.

use super::funcion::Funcion;
use crate::documento::Documento;
use crate::objeto::Obj;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Espacio {
    Gris,
    Rgb,
    Cmyk,
    Lab { blanco: [f64; 3], rango: [f64; 4] },
    Indexado { base: Arc<Espacio>, alto: usize, tabla: Vec<u8> },
    /// Separation (n = 1) y DeviceN: la función lleva las tintas al espacio alternativo. `ninguna`: `/None` (no pinta).
    Tinte { n: usize, alt: Arc<Espacio>, f: Option<Arc<Funcion>>, ninguna: bool, todas: bool },
    /// Un patrón; si es «sin color» (PaintType 2), su espacio de debajo.
    Patron(Option<Arc<Espacio>>),
    /// ICCBased con un perfil que se entiende (y que no es sRGB): su transformación a sRGB ya muestreada; `alt`, el
    /// de dispositivo equivalente (para el color inicial y lo que no sea pintar).
    Icc { t: Arc<super::icc::Icc>, alt: Arc<Espacio> },
}

pub const MAX_PROF: usize = 8;

impl Espacio {
    pub fn componentes(&self) -> usize {
        match self {
            Espacio::Gris => 1,
            Espacio::Rgb | Espacio::Lab { .. } => 3,
            Espacio::Cmyk => 4,
            Espacio::Indexado { .. } => 1,
            Espacio::Tinte { n, .. } => *n,
            Espacio::Patron(b) => b.as_ref().map(|b| b.componentes()).unwrap_or(0),
            Espacio::Icc { t, .. } => t.n,
        }
    }

    /// El color inicial (8.6.8: negro, o tinta llena en Separation/DeviceN, o el índice 0).
    pub fn inicial(&self) -> Vec<f32> {
        match self {
            Espacio::Cmyk => vec![0.0, 0.0, 0.0, 1.0],
            Espacio::Lab { .. } => vec![0.0, 0.0, 0.0],
            Espacio::Tinte { n, .. } => vec![1.0; *n],
            Espacio::Icc { alt, .. } => alt.inicial(),
            e => vec![0.0; e.componentes()],
        }
    }

    /// El rango de cada componente para el `/Decode` por defecto de una imagen.
    pub fn decode_defecto(&self, bpc: u32) -> Vec<[f32; 2]> {
        match self {
            Espacio::Indexado { .. } => vec![[0.0, ((1u32 << bpc.min(16)) - 1) as f32]],
            Espacio::Lab { rango, .. } => vec![[0.0, 100.0], [rango[0] as f32, rango[1] as f32], [rango[2] as f32, rango[3] as f32]],
            e => vec![[0.0, 1.0]; e.componentes()],
        }
    }

    pub fn leer(doc: &Documento, o: &Obj, recursos: Option<&crate::objeto::Dicc>) -> Option<Espacio> {
        Self::leer_prof(doc, o, recursos, 0)
    }

    pub fn leer_prof(doc: &Documento, o: &Obj, recursos: Option<&crate::objeto::Dicc>, prof: usize) -> Option<Espacio> {
        if prof > MAX_PROF {
            return None;
        }
        let v = doc.resolver(o);
        match &*v {
            Obj::Nombre(n) => match &n[..] {
                b"DeviceGray" | b"G" | b"CalGray" => Some(Espacio::Gris),
                b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(Espacio::Rgb),
                b"DeviceCMYK" | b"CMYK" => Some(Espacio::Cmyk),
                b"Pattern" => Some(Espacio::Patron(None)),
                b"Indexed" | b"I" => None,
                otro => {
                    // Un nombre de los recursos (/ColorSpace /CS0).
                    let r = recursos?;
                    let cs = doc.get(r, b"ColorSpace")?;
                    let x = cs.como_dicc()?.get(otro)?.clone();
                    Self::leer_prof(doc, &x, None, prof + 1)
                }
            },
            Obj::Lista(l) => {
                let tipo = l.first().and_then(|x| doc.resolver(x).como_nombre().map(|n| n.to_vec()))?;
                match &tipo[..] {
                    b"DeviceGray" | b"G" | b"CalGray" => Some(Espacio::Gris),
                    b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(Espacio::Rgb),
                    b"DeviceCMYK" | b"CMYK" => Some(Espacio::Cmyk),
                    b"Lab" => {
                        let d = l.get(1).map(|x| doc.resolver(x).como_dicc().cloned()).flatten().unwrap_or_default();
                        let num = |k: &[u8], n: usize, def: &[f64]| -> Vec<f64> {
                            let v = doc.get(&d, k).and_then(|x| x.como_lista().map(|l| l.iter().filter_map(|y| doc.resolver(y).como_num()).collect::<Vec<_>>()));
                            v.filter(|v| v.len() >= n).unwrap_or_else(|| def.to_vec())
                        };
                        let w = num(b"WhitePoint", 3, &[0.9505, 1.0, 1.089]);
                        let r = num(b"Range", 4, &[-100.0, 100.0, -100.0, 100.0]);
                        Some(Espacio::Lab { blanco: [w[0], w[1], w[2]], rango: [r[0], r[1], r[2], r[3]] })
                    }
                    b"ICCBased" => {
                        let s = doc.resolver(l.get(1)?);
                        let d = s.como_dicc()?;
                        // Primero el perfil (gestión de color propia, ver `icc`); si no se entiende o es sRGB, como antes.
                        let n = d.get(b"N").and_then(|x| doc.resolver(x).como_entero()).unwrap_or(3);
                        if let Some(f) = s.como_flujo() {
                            if let Ok(datos) = doc.datos_flujo(f) {
                                if let Some(t) = super::icc::Icc::desde(&datos.datos, n.clamp(1, 4) as usize) {
                                    let alt = match t.n {
                                        1 => Espacio::Gris,
                                        4 => Espacio::Cmyk,
                                        _ => Espacio::Rgb,
                                    };
                                    return Some(Espacio::Icc { t, alt: Arc::new(alt) });
                                }
                            }
                        }
                        if let Some(alt) = d.get(b"Alternate") {
                            if let Some(e) = Self::leer_prof(doc, alt, recursos, prof + 1) {
                                if !matches!(e, Espacio::Patron(_)) {
                                    return Some(e);
                                }
                            }
                        }
                        match d.get(b"N").and_then(|x| doc.resolver(x).como_entero()).unwrap_or(3) {
                            1 => Some(Espacio::Gris),
                            4 => Some(Espacio::Cmyk),
                            _ => Some(Espacio::Rgb),
                        }
                    }
                    b"Indexed" | b"I" => {
                        let base = Arc::new(Self::leer_prof(doc, l.get(1)?, recursos, prof + 1)?);
                        let alto = doc.resolver(l.get(2)?).como_entero()?.clamp(0, 255) as usize;
                        let t = doc.resolver(l.get(3)?);
                        let tabla = match &*t {
                            Obj::Cadena(s) => s.clone(),
                            Obj::Flujo(f) => doc.datos_flujo(f).ok()?.datos,
                            _ => return None,
                        };
                        Some(Espacio::Indexado { base, alto, tabla })
                    }
                    b"Separation" | b"DeviceN" => {
                        let es_sep = &tipo[..] == b"Separation";
                        let nombres: Vec<Vec<u8>> = if es_sep {
                            vec![doc.resolver(l.get(1)?).como_nombre().map(|n| n.to_vec()).unwrap_or_default()]
                        } else {
                            doc.resolver(l.get(1)?).como_lista()?.iter().map(|x| doc.resolver(x).como_nombre().map(|n| n.to_vec()).unwrap_or_default()).collect()
                        };
                        let alt = Self::leer_prof(doc, l.get(2)?, recursos, prof + 1).unwrap_or(Espacio::Gris);
                        let f = l.get(3).and_then(|x| Funcion::leer(doc, x)).map(Arc::new);
                        let ninguna = nombres.iter().all(|n| n == b"None");
                        let todas = es_sep && nombres.first().map(|n| n == b"All").unwrap_or(false);
                        Some(Espacio::Tinte { n: nombres.len().max(1), alt: Arc::new(alt), f, ninguna, todas })
                    }
                    b"Pattern" => {
                        let base = l.get(1).and_then(|x| Self::leer_prof(doc, x, recursos, prof + 1)).map(Arc::new);
                        Some(Espacio::Patron(base))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// El color en sRGB (0–1). `None` si no pinta (Separation /None).
    pub fn a_rgb(&self, c: &[f32]) -> Option<[f32; 3]> {
        self.a_rgb_prof(c, 0)
    }

    fn a_rgb_prof(&self, c: &[f32], prof: usize) -> Option<[f32; 3]> {
        if prof > MAX_PROF {
            return Some([0.0; 3]);
        }
        let g = |i: usize| c.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        Some(match self {
            Espacio::Gris => [g(0); 3],
            Espacio::Rgb => [g(0), g(1), g(2)],
            Espacio::Cmyk => cmyk(g(0), g(1), g(2), g(3)),
            Espacio::Lab { blanco, rango } => {
                let l = c.first().copied().unwrap_or(0.0) as f64;
                let a = c.get(1).copied().unwrap_or(0.0) as f64;
                let a = super::funcion::fijar(a, rango[0], rango[1]);
                let b = c.get(2).copied().unwrap_or(0.0) as f64;
                let b = super::funcion::fijar(b, rango[2], rango[3]);
                lab(l, a, b, blanco)
            }
            Espacio::Indexado { base, alto, tabla } => {
                let i = (c.first().copied().unwrap_or(0.0).round().max(0.0) as usize).min(*alto);
                let n = base.componentes();
                let mut v = [0f32; 8];
                for k in 0..n.min(8) {
                    v[k] = tabla.get(i * n + k).copied().unwrap_or(0) as f32 / 255.0;
                }
                // En Lab la tabla va en el rango de cada componente.
                if let Espacio::Lab { rango, .. } = &**base {
                    v[0] *= 100.0;
                    v[1] = rango[0] as f32 + v[1] * (rango[1] - rango[0]) as f32;
                    v[2] = rango[2] as f32 + v[2] * (rango[3] - rango[2]) as f32;
                }
                return base.a_rgb_prof(&v[..n.min(8)], prof + 1);
            }
            Espacio::Tinte { alt, f, ninguna, todas, .. } => {
                if *ninguna {
                    return None;
                }
                if *todas {
                    let t = g(0);
                    return Some([1.0 - t; 3]);
                }
                match f {
                    Some(f) => {
                        let x: Vec<f64> = c.iter().map(|&v| v as f64).collect();
                        let mut o = Vec::with_capacity(4);
                        f.evaluar(&x, &mut o);
                        let o: Vec<f32> = o.iter().map(|&v| v as f32).collect();
                        return alt.a_rgb_prof(&o, prof + 1);
                    }
                    None => {
                        let t = g(0);
                        [1.0 - t; 3]
                    }
                }
            }
            Espacio::Patron(_) => [0.0; 3],
            Espacio::Icc { t, .. } => t.a_rgb(c),
        })
    }

    /// Para las imágenes: una tabla de 256 colores si el espacio tiene un solo componente (Indexado, Separation, gris).
    pub fn tabla_de_uno(&self, decode: [f32; 2], bpc: u32) -> Option<Vec<[u8; 3]>> {
        if self.componentes() != 1 {
            return None;
        }
        let maxv = ((1u32 << bpc.min(8)) - 1) as f32;
        let mut t = Vec::with_capacity(256);
        for s in 0..=(maxv as u32) {
            let v = decode[0] + s as f32 * (decode[1] - decode[0]) / maxv.max(1.0);
            let c = self.a_rgb(&[v]).unwrap_or([1.0; 3]);
            t.push([a8(c[0]), a8(c[1]), a8(c[2])]);
        }
        Some(t)
    }
}

#[inline]
pub fn a8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// CMYK → RGB: cada tinta filtra la luz como su color impreso de muestra (cian, magenta, amarillo y negro de cuatricromía
/// sobre papel blanco), y las tintas se multiplican. Da colores de imprenta creíbles (el cian puro no es el (0,255,255)
/// de la conversión ingenua de 10.3.5, que se ve chillón) y es barata.
#[inline]
pub fn cmyk(c: f32, m: f32, y: f32, k: f32) -> [f32; 3] {
    const TINTAS: [[f32; 3]; 4] = [[0.0, 0.682, 0.937], [0.925, 0.0, 0.549], [1.0, 0.949, 0.0], [0.137, 0.122, 0.125]];
    let mut r = [1.0f32; 3];
    for (t, ink) in [c, m, y, k].iter().zip(TINTAS.iter()) {
        let t = t.clamp(0.0, 1.0);
        if t > 0.0 {
            for i in 0..3 {
                r[i] *= 1.0 - t * (1.0 - ink[i]);
            }
        }
    }
    r
}

fn lab(l: f64, a: f64, b: f64, w: &[f64; 3]) -> [f32; 3] {
    let m = (l + 16.0) / 116.0;
    let x = m + a / 500.0;
    let z = m - b / 200.0;
    let g = |t: f64| if t >= 6.0 / 29.0 { t * t * t } else { 108.0 / 841.0 * (t - 4.0 / 29.0) };
    let (x, y, z) = (w[0] * g(x), w[1] * g(m), w[2] * g(z));
    // XYZ (D65 aprox.) → sRGB lineal → sRGB.
    let r = 3.2406 * x - 1.5372 * y - 0.4986 * z;
    let gg = -0.9689 * x + 1.8758 * y + 0.0415 * z;
    let bb = 0.0557 * x - 0.2040 * y + 1.0570 * z;
    let gam = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        (if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) as f32
    };
    [gam(r), gam(gg), gam(bb)]
}

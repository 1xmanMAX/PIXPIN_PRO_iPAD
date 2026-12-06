//! **El modelado de bits de los bloques** (EBCOT, ISO 15444-1 anexo D): pasadas de propagación de significancia,
//! refinamiento de magnitud y limpieza por planos de bits y franjas de 4 filas, contextos de las tablas D.1–D.4,
//! corridas, símbolos de segmentación, contextos reiniciados por pasada, terminación en cada pasada, contextos
//! verticalmente causales y el modo de bypass (pasadas en crudo, D.6).

use crate::codecs::mq::{contexto, Mq};

pub const BYPASS: u8 = 1;
pub const REINICIAR: u8 = 2;
pub const TERMINAR: u8 = 4;
pub const CAUSAL: u8 = 8;
pub const SEGMENTOS: u8 = 32;

const CX_RL: usize = 17;
const CX_UNI: usize = 18;

/// Un trozo de datos del bloque y cuántas pasadas lleva.
pub struct Segmento<'a> {
    pub datos: &'a [u8],
    pub pasadas: u32,
}

/// Orientación de la sub-banda: 0 LL, 1 HL, 2 LH, 3 HH.
fn tabla_contextos(orient: u8) -> [u8; 256] {
    // Índice: bits de los 8 vecinos significativos: 0 izq, 1 der, 2 arriba, 3 abajo, 4–7 diagonales.
    let mut t = [0u8; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let h = (i & 1) as u32 + ((i >> 1) & 1) as u32;
        let v = ((i >> 2) & 1) as u32 + ((i >> 3) & 1) as u32;
        let dd = ((i >> 4) & 1) as u32 + ((i >> 5) & 1) as u32 + ((i >> 6) & 1) as u32 + ((i >> 7) & 1) as u32;
        let (h, v) = if orient == 1 { (v, h) } else { (h, v) };
        *e = if orient == 3 {
            let hv = h + v;
            match dd {
                d if d >= 3 => 8,
                2 => {
                    if hv >= 1 {
                        7
                    } else {
                        6
                    }
                }
                1 => match hv {
                    0 => 3,
                    1 => 4,
                    _ => 5,
                },
                _ => match hv {
                    0 => 0,
                    1 => 1,
                    _ => 2,
                },
            }
        } else if h == 2 {
            8
        } else if h == 1 {
            if v >= 1 {
                7
            } else if dd >= 1 {
                6
            } else {
                5
            }
        } else if v == 2 {
            4
        } else if v == 1 {
            3
        } else if dd >= 2 {
            2
        } else if dd == 1 {
            1
        } else {
            0
        };
    }
    t
}

fn tablas() -> &'static [[u8; 256]; 4] {
    static T: std::sync::OnceLock<[[u8; 256]; 4]> = std::sync::OnceLock::new();
    T.get_or_init(|| [tabla_contextos(0), tabla_contextos(1), tabla_contextos(2), tabla_contextos(3)])
}

fn contextos_iniciales() -> [u8; 19] {
    let mut c = [0u8; 19];
    c[0] = contexto(4, 0);
    c[CX_RL] = contexto(3, 0);
    c[CX_UNI] = contexto(46, 0);
    c
}

/// Lector en crudo del modo bypass: MSB primero, el bit de después de un 0xFF se descarta; pasado el final, unos.
struct Crudo<'a> {
    d: &'a [u8],
    i: usize,
    byte: u32,
    quedan: u32,
    ultimo_ff: bool,
}

impl<'a> Crudo<'a> {
    fn nuevo(d: &'a [u8]) -> Crudo<'a> {
        Crudo { d, i: 0, byte: 0, quedan: 0, ultimo_ff: false }
    }
    fn bit(&mut self) -> u32 {
        if self.quedan == 0 {
            let b = self.d.get(self.i).copied().unwrap_or(0xFF) as u32;
            self.i += 1;
            if self.ultimo_ff {
                self.byte = b;
                self.quedan = 7;
            } else {
                self.byte = b;
                self.quedan = 8;
            }
            self.ultimo_ff = b == 0xFF;
        }
        self.quedan -= 1;
        (self.byte >> self.quedan) & 1
    }
}

/// Banderas por muestra (con un borde de 1): los 8 bits bajos son la significancia de los vecinos (0 izq., 1 der.,
/// 2 arriba, 3 abajo, 4 arriba-izq., 5 arriba-der., 6 abajo-izq., 7 abajo-der.), del 8 al 11 el signo negativo de
/// los cuatro vecinos de lado (izq., der., arriba, abajo), y luego el estado propio. Se actualizan al hacerse
/// significativa una muestra, así que el contexto de cada una sale de una tabla sin mirar alrededor.
const F_SIG: u32 = 1 << 16;
const F_VISTO: u32 = 1 << 17;
const F_REF: u32 = 1 << 18;
const F_NEG: u32 = 1 << 19;
/// Lo de abajo (vecinos de la franja siguiente), que no cuenta con contextos verticalmente causales.
const ABAJO: u32 = (1 << 3) | (1 << 6) | (1 << 7) | (1 << 11);

trait Lector {
    fn bit(&mut self, cx: &mut [u8; 19], c: usize) -> u32;
}

impl Lector for Mq<'_> {
    #[inline(always)]
    fn bit(&mut self, cx: &mut [u8; 19], c: usize) -> u32 {
        Mq::bit(self, &mut cx[c])
    }
}

impl Lector for Crudo<'_> {
    #[inline(always)]
    fn bit(&mut self, _cx: &mut [u8; 19], _c: usize) -> u32 {
        Crudo::bit(self)
    }
}

/// Contexto de signo (tabla D.3) por los bits 0–3 (significancia de los lados) y 8–11 (sus signos).
fn tabla_signos() -> &'static [(u8, u8); 256] {
    static T: std::sync::OnceLock<[(u8, u8); 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [(9u8, 0u8); 256];
        for (i, e) in t.iter_mut().enumerate() {
            // i: bits 0–3 sig (izq., der., arriba, abajo), 4–7 negativo de cada uno.
            let c = |k: usize| -> i32 {
                if (i >> k) & 1 == 0 {
                    0
                } else if (i >> (k + 4)) & 1 == 1 {
                    -1
                } else {
                    1
                }
            };
            let hc = (c(0) + c(1)).clamp(-1, 1);
            let vc = (c(2) + c(3)).clamp(-1, 1);
            *e = match (hc, vc) {
                (1, 1) => (13, 0),
                (1, 0) => (12, 0),
                (1, -1) => (11, 0),
                (0, 1) => (10, 0),
                (0, 0) => (9, 0),
                (0, -1) => (10, 1),
                (-1, 1) => (11, 1),
                (-1, 0) => (12, 1),
                _ => (13, 1),
            };
        }
        t
    })
}

struct Bloque<'a> {
    w: usize,
    h: usize,
    fw: usize,
    f: Vec<u32>,
    out: &'a mut [i32],
    tabla: &'a [u8; 256],
    signos: &'static [(u8, u8); 256],
    causal: bool,
}

impl Bloque<'_> {
    #[inline(always)]
    fn vecinos(&self, i: usize, ultima: bool) -> u32 {
        let v = self.f[i];
        if ultima && self.causal {
            v & !ABAJO
        } else {
            v
        }
    }

    #[inline(always)]
    fn signo<L: Lector>(&mut self, l: &mut L, cx: &mut [u8; 19], i: usize, ultima: bool) -> u32 {
        let v = self.vecinos(i, ultima);
        let k = ((v & 0xF) | ((v >> 4) & 0xF0)) as usize;
        let (c, xor) = self.signos[k];
        l.bit(cx, c as usize) ^ xor as u32
    }

    /// La muestra `i` pasa a significativa: se avisa a los vecinos.
    #[inline(always)]
    fn hacer_sig(&mut self, i: usize, neg: bool) {
        let fw = self.fw;
        let f = &mut self.f;
        f[i] |= F_SIG | if neg { F_NEG } else { 0 };
        let n = neg as u32;
        f[i + 1] |= 1 | (n << 8); // para el de la derecha, soy su izquierdo
        f[i - 1] |= 2 | (n << 9); // para el de la izquierda, soy su derecho
        f[i + fw] |= 4 | (n << 10); // para el de abajo, soy su de arriba
        f[i - fw] |= 8 | (n << 11); // para el de arriba, soy su de abajo
        f[i + fw + 1] |= 16; // abajo-der.: soy su arriba-izq.
        f[i + fw - 1] |= 32; // abajo-izq.: soy su arriba-der.
        f[i - fw + 1] |= 64; // arriba-der.: soy su abajo-izq.
        f[i - fw - 1] |= 128; // arriba-izq.: soy su abajo-der.
    }

    fn significancia<L: Lector>(&mut self, l: &mut L, cx: &mut [u8; 19], uno: i32, crudo: bool) {
        let (w, h, fw) = (self.w, self.h, self.fw);
        for y0 in (0..h).step_by(4) {
            let y1 = (y0 + 4).min(h);
            for x in 0..w {
                for y in y0..y1 {
                    let i = (y + 1) * fw + x + 1;
                    let v = self.f[i];
                    if v & F_SIG != 0 {
                        continue;
                    }
                    let ultima = y == y0 + 3;
                    let ctx = self.tabla[(self.vecinos(i, ultima) & 0xFF) as usize] as usize;
                    if ctx == 0 {
                        continue;
                    }
                    self.f[i] |= F_VISTO;
                    if l.bit(cx, ctx) == 1 {
                        let neg = if crudo { l.bit(cx, 0) } else { self.signo(l, cx, i, ultima) };
                        self.hacer_sig(i, neg == 1);
                        self.out[y * w + x] = 3 * uno;
                    }
                }
            }
        }
    }

    fn refinamiento<L: Lector>(&mut self, l: &mut L, cx: &mut [u8; 19], uno: i32) {
        let (w, h, fw) = (self.w, self.h, self.fw);
        for y0 in (0..h).step_by(4) {
            let y1 = (y0 + 4).min(h);
            for x in 0..w {
                for y in y0..y1 {
                    let i = (y + 1) * fw + x + 1;
                    let v = self.f[i];
                    if v & F_SIG == 0 || v & F_VISTO != 0 {
                        continue;
                    }
                    let ctx = if v & F_REF != 0 {
                        16
                    } else if self.vecinos(i, y == y0 + 3) & 0xFF != 0 {
                        15
                    } else {
                        14
                    };
                    if l.bit(cx, ctx) == 1 {
                        self.out[y * w + x] += uno;
                    } else {
                        self.out[y * w + x] -= uno;
                    }
                    self.f[i] |= F_REF;
                }
            }
        }
    }

    fn limpieza<L: Lector>(&mut self, l: &mut L, cx: &mut [u8; 19], uno: i32) {
        let (w, h, fw) = (self.w, self.h, self.fw);
        for y0 in (0..h).step_by(4) {
            let y1 = (y0 + 4).min(h);
            for x in 0..w {
                let mut y = y0;
                if y1 - y0 == 4 {
                    // ¿Corrida? Los cuatro sin significancia, sin visitar y con contexto 0 (sin vecinos).
                    let i0 = (y0 + 1) * fw + x + 1;
                    let bloqueo = |k: usize| {
                        let v = self.f[i0 + k * fw];
                        let n = if k == 3 && self.causal { v & !ABAJO } else { v };
                        v & (F_SIG | F_VISTO) != 0 || self.tabla[(n & 0xFF) as usize] != 0
                    };
                    if !(bloqueo(0) || bloqueo(1) || bloqueo(2) || bloqueo(3)) {
                        if l.bit(cx, CX_RL) == 0 {
                            continue;
                        }
                        let a = l.bit(cx, CX_UNI);
                        let b = l.bit(cx, CX_UNI);
                        y = y0 + ((a << 1) | b) as usize;
                        let i = (y + 1) * fw + x + 1;
                        let neg = self.signo(l, cx, i, y == y0 + 3);
                        self.hacer_sig(i, neg == 1);
                        self.out[y * w + x] = 3 * uno;
                        y += 1;
                    }
                }
                while y < y1 {
                    let i = (y + 1) * fw + x + 1;
                    if self.f[i] & (F_SIG | F_VISTO) == 0 {
                        let ultima = y == y0 + 3;
                        let ctx = self.tabla[(self.vecinos(i, ultima) & 0xFF) as usize] as usize;
                        if l.bit(cx, ctx) == 1 {
                            let neg = self.signo(l, cx, i, ultima);
                            self.hacer_sig(i, neg == 1);
                            self.out[y * w + x] = 3 * uno;
                        }
                    }
                    y += 1;
                }
            }
        }
    }
}

/// Decodifica un bloque de `w`×`h`. `mb`: planos de magnitud de la banda; `ceros`: los que faltan (P). Deja en
/// `salida` el doble de cada coeficiente con signo, ya en el centro de lo que no se sabe: impar si se decodificaron
/// todos sus planos (el valor exacto es (v − 1)/2), par si no (el centro es v/2).
#[allow(clippy::too_many_arguments)]
pub fn bloque(w: usize, h: usize, orient: u8, estilo: u8, mb: u32, ceros: u32, segmentos: &[Segmento], salida: &mut [i32]) {
    let total: u32 = segmentos.iter().map(|s| s.pasadas).sum();
    salida[..w * h].fill(0);
    if mb <= ceros || total == 0 || w == 0 || h == 0 {
        return;
    }
    let planos = mb - ceros;
    let fw = w + 2;
    let mut b = Bloque {
        w,
        h,
        fw,
        f: vec![0u32; fw * (h + 2)],
        out: salida,
        tabla: &tablas()[orient.min(3) as usize],
        signos: tabla_signos(),
        causal: estilo & CAUSAL != 0,
    };
    let mut cx = contextos_iniciales();
    let mut plano = planos as i32 - 1;
    let mut pasada_en_plano = 2u32; // 0 SP, 1 MR, 2 CU: la primera es una limpieza.
    let mut n = 0u32;
    'segs: for seg in segmentos {
        // En bypass, las SP y MR a partir de la pasada 10 van en crudo (D.6); un segmento nunca mezcla las dos cosas.
        let crudo = estilo & BYPASS != 0 && n >= 10 && (n - 10) % 3 != 2;
        let mut mq = Mq::nuevo(seg.datos);
        let mut raw = Crudo::nuevo(seg.datos);
        for _ in 0..seg.pasadas {
            if plano < 0 {
                break 'segs;
            }
            let p = plano as u32;
            // 2·magnitud con el medio del intervalo que falta: 3·2^p al hacerse significativo en el plano p y ±2^p en
            // cada refinamiento (así cada coeficiente se reconstruye en su propio centro, E-6).
            let uno = if p < 30 { 1i32 << p } else { 0 };
            match (pasada_en_plano, crudo) {
                (0, true) => b.significancia(&mut raw, &mut cx, uno, true),
                (0, false) => b.significancia(&mut mq, &mut cx, uno, false),
                (1, true) => b.refinamiento(&mut raw, &mut cx, uno),
                (1, false) => b.refinamiento(&mut mq, &mut cx, uno),
                _ => {
                    b.limpieza(&mut mq, &mut cx, uno);
                    if estilo & SEGMENTOS != 0 {
                        for _ in 0..4 {
                            mq.bit(&mut cx[CX_UNI]);
                        }
                    }
                }
            }
            n += 1;
            if estilo & REINICIAR != 0 {
                cx = contextos_iniciales();
            }
            pasada_en_plano += 1;
            if pasada_en_plano == 3 {
                pasada_en_plano = 0;
                plano -= 1;
                // Fin de plano: se olvida quién se codificó en la propagación.
                b.f.iter_mut().for_each(|x| *x &= !F_VISTO);
            }
        }
    }
    // Signos.
    for y in 0..h {
        for x in 0..w {
            if b.f[(y + 1) * fw + x + 1] & F_NEG != 0 {
                b.out[y * w + x] = -b.out[y * w + x];
            }
        }
    }
}

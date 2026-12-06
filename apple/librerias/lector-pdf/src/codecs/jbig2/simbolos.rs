//! Diccionarios de símbolos (6.5, 7.4.2) y regiones de texto (6.4, 7.4.3), en sus dos variantes (aritmética y
//! Huffman), con refinamiento y agregación.

use super::generico::{self, Generica, Refinamiento};
use super::huffman::{Bits, Tabla, Valor};
use super::mapa::{Mapa, Op};
use crate::codecs::mq::{Entero, EnteroId, Mq};
use std::sync::Arc;

/// Tope de símbolos por diccionario y de instancias por región (contra archivos malos).
pub const MAX_SIMBOLOS: u32 = 1 << 20;
pub const MAX_INSTANCIAS: u32 = 1 << 20;

/// Los decodificadores de enteros de un segmento (se reinician al empezar cada uno).
#[derive(Default)]
pub struct Enteros {
    pub iadh: Entero,
    pub iadw: Entero,
    pub iaex: Entero,
    pub iaai: Entero,
    pub iadt: Entero,
    pub iafs: Entero,
    pub iads: Entero,
    pub iait: Entero,
    pub iari: Entero,
    pub iardw: Entero,
    pub iardh: Entero,
    pub iardx: Entero,
    pub iardy: Entero,
}

/// ceil(log2(n)) (0 para n ≤ 1).
pub fn log2_techo(n: u64) -> u32 {
    if n <= 1 {
        0
    } else {
        64 - (n - 1).leading_zeros()
    }
}

/// Las tablas de Huffman de una región de texto.
pub struct TablasTexto<'a> {
    pub fs: &'a Tabla,
    pub ds: &'a Tabla,
    pub dt: &'a Tabla,
    pub rdw: &'a Tabla,
    pub rdh: &'a Tabla,
    pub rdx: &'a Tabla,
    pub rdy: &'a Tabla,
    pub rsize: &'a Tabla,
    pub ids: &'a Tabla,
}

/// Los parámetros de 6.4.2 (tabla 9) que no son tablas.
#[derive(Clone)]
pub struct Texto {
    pub huff: bool,
    pub refinar: bool,
    pub w: u32,
    pub h: u32,
    pub instancias: u32,
    pub tiras: u32,
    pub largo_id: u32,
    pub defecto: bool,
    pub op: Op,
    pub transpuesto: bool,
    /// 0 abajo-izq., 1 arriba-izq., 2 abajo-der., 3 arriba-der.
    pub esquina: u8,
    pub dsoffset: i64,
    pub rplantilla: u8,
    pub rat: [(i8, i8); 2],
}

/// Lo que se lee de un sitio u otro según la variante: el decodificador aritmético o los bits.
pub enum Fuente<'a, 'b> {
    Arit { mq: &'b mut Mq<'a>, ent: &'b mut Enteros, iaid: &'b mut EnteroId, gr: &'b mut Vec<u8> },
    Huff { b: &'b mut Bits<'a>, t: &'b TablasTexto<'b>, gr: &'b mut Vec<u8> },
}

/// Decodifica una región de texto (6.4.5). `simbolos`: SBSYMS.
pub fn region_de_texto(p: &Texto, simbolos: &[Arc<Mapa>], f: &mut Fuente) -> Option<Mapa> {
    let mut reg = Mapa::nuevo(p.w, p.h, p.defecto)?;
    let tiras = p.tiras.max(1) as i64;
    let log_tiras = log2_techo(tiras as u64);
    // STRIPT inicial (negado) y FIRSTS.
    let dt0 = match f {
        Fuente::Arit { mq, ent, .. } => ent.iadt.leer(mq)?,
        Fuente::Huff { b, t, .. } => t.dt.valor(b)?,
    };
    let mut stript = -dt0 * tiras;
    let mut firsts: i64 = 0;
    let mut n: u32 = 0;
    let total = p.instancias.min(MAX_INSTANCIAS);
    // Trabajo acotado: píxeles combinados como mucho 64 veces la región (y fuera si los datos ya se acabaron).
    let mut trabajo: u64 = 0;
    let tope_trabajo = (p.w as u64 * p.h as u64).max(1 << 16) * 64;
    while n < total {
        let agotado = match f {
            Fuente::Arit { mq, .. } => mq.pasados > 32,
            Fuente::Huff { b, .. } => b.pos > b.d.len() * 8,
        };
        if agotado || trabajo > tope_trabajo {
            break;
        }
        let dt = match f {
            Fuente::Arit { mq, ent, .. } => ent.iadt.leer(mq)?,
            Fuente::Huff { b, t, .. } => t.dt.valor(b)?,
        };
        stript += dt * tiras;
        let mut primero = true;
        let mut curs: i64 = 0;
        loop {
            if primero {
                let dfs = match f {
                    Fuente::Arit { mq, ent, .. } => ent.iafs.leer(mq)?,
                    Fuente::Huff { b, t, .. } => t.fs.valor(b)?,
                };
                firsts += dfs;
                curs = firsts;
                primero = false;
            } else {
                let ids = match f {
                    Fuente::Arit { mq, ent, .. } => ent.iads.leer(mq),
                    Fuente::Huff { b, t, .. } => match t.ds.leer(b)? {
                        Valor::V(v) => Some(v),
                        Valor::Oob => None,
                    },
                };
                match ids {
                    Some(v) => curs += v + p.dsoffset,
                    None => break,
                }
                if n >= total {
                    break;
                }
            }
            let curt = if tiras == 1 {
                0
            } else {
                match f {
                    Fuente::Arit { mq, ent, .. } => ent.iait.leer(mq)?,
                    Fuente::Huff { b, .. } => b.bits(log_tiras)? as i64,
                }
            };
            let ti = stript + curt;
            let id = match f {
                Fuente::Arit { mq, iaid, .. } => iaid.leer(mq) as usize,
                Fuente::Huff { b, t, .. } => t.ids.valor(b)? as usize,
            };
            let ri = if p.refinar {
                match f {
                    Fuente::Arit { mq, ent, .. } => ent.iari.leer(mq)?,
                    Fuente::Huff { b, .. } => b.bit()? as i64,
                }
            } else {
                0
            };
            let base = simbolos.get(id)?;
            let ib: Arc<Mapa> = if ri == 0 {
                base.clone()
            } else {
                Arc::new(refinar_instancia(p.rplantilla, p.rat, base, f, true)?)
            };
            let (wi, hi) = (ib.w as i64, ib.h as i64);
            if !p.transpuesto && (p.esquina == 2 || p.esquina == 3) {
                curs += wi - 1;
            } else if p.transpuesto && (p.esquina == 0 || p.esquina == 2) {
                curs += hi - 1;
            }
            let si = curs;
            let (sx, sy) = if p.transpuesto { (ti, si) } else { (si, ti) };
            let (x, y) = match p.esquina {
                1 => (sx, sy),
                3 => (sx - wi + 1, sy),
                0 => (sx, sy - hi + 1),
                _ => (sx - wi + 1, sy - hi + 1),
            };
            trabajo += ib.w as u64 * ib.h as u64 + 16;
            if trabajo > tope_trabajo {
                break;
            }
            reg.combinar(&ib, x, y, p.op);
            if !p.transpuesto && (p.esquina == 0 || p.esquina == 1) {
                curs += wi - 1;
            } else if p.transpuesto && (p.esquina == 1 || p.esquina == 3) {
                curs += hi - 1;
            }
            n += 1;
        }
    }
    Some(reg)
}

/// El refinamiento de una instancia (6.4.11, pasos 1–7). Con `con_tamano` (en las regiones de texto) se leen también
/// RDW y RDH; en un diccionario con un solo símbolo agregado (6.5.8.2.2), solo RDX y RDY.
fn refinar_instancia(plantilla: u8, rat: [(i8, i8); 2], base: &Mapa, f: &mut Fuente, con_tamano: bool) -> Option<Mapa> {
    let (rdw, rdh, rdx, rdy) = match f {
        Fuente::Arit { mq, ent, .. } => {
            let (w, h) = if con_tamano { (ent.iardw.leer(mq)?, ent.iardh.leer(mq)?) } else { (0, 0) };
            (w, h, ent.iardx.leer(mq)?, ent.iardy.leer(mq)?)
        }
        Fuente::Huff { b, t, .. } => {
            let (w, h) = if con_tamano { (t.rdw.valor(b)?, t.rdh.valor(b)?) } else { (0, 0) };
            (w, h, t.rdx.valor(b)?, t.rdy.valor(b)?)
        }
    };
    let gw = base.w as i64 + rdw;
    let gh = base.h as i64 + rdh;
    // Un símbolo refinado de verdad es pequeño: más de 4 Mpx es un archivo roto (y refinarlo, píxel a píxel, eterno).
    if gw < 0 || gh < 0 || gw > 1 << 16 || gh > 1 << 16 || gw * gh > 1 << 22 {
        return None;
    }
    let r = Refinamiento {
        w: gw as u32,
        h: gh as u32,
        plantilla,
        dx: if con_tamano { (rdw >> 1) + rdx } else { rdx },
        dy: if con_tamano { (rdh >> 1) + rdy } else { rdy },
        tpgr: false,
        at: rat,
    };
    match f {
        Fuente::Arit { mq, gr, .. } => generico::refinamiento(mq, &r, base, gr),
        Fuente::Huff { b, t, gr } => {
            let tam = t.rsize.valor(b)?;
            b.alinear();
            let ini = b.pos / 8;
            let fin = ini.checked_add(tam.max(0) as usize)?.min(b.d.len());
            let mut mq = Mq::nuevo(&b.d[ini..fin]);
            let m = generico::refinamiento(&mut mq, &r, base, gr);
            b.pos = fin * 8;
            m
        }
    }
}

/// Los parámetros de un diccionario de símbolos (tabla 13).
#[derive(Clone)]
pub struct Diccionario {
    pub huff: bool,
    pub refagg: bool,
    pub nuevos: u32,
    pub exportados: u32,
    pub plantilla: u8,
    pub at: [(i8, i8); 4],
    pub rplantilla: u8,
    pub rat: [(i8, i8); 2],
    /// Tope de píxeles de todos los símbolos juntos.
    pub tope: u64,
}

pub struct TablasDic<'a> {
    pub dh: &'a Tabla,
    pub dw: &'a Tabla,
    pub bmsize: &'a Tabla,
    pub agginst: &'a Tabla,
}

/// Los contextos de mapas de bits (GB y GR), que un diccionario puede guardar para el siguiente.
#[derive(Clone)]
pub struct ContextosMapas {
    pub gb: Vec<u8>,
    pub gr: Vec<u8>,
}

/// Decodifica un diccionario de símbolos (6.5.5). Devuelve los exportados.
pub fn diccionario(p: &Diccionario, entrada: &[Arc<Mapa>], datos: &[u8], tablas: Option<&TablasDic>, ctx: &mut ContextosMapas) -> Option<Vec<Arc<Mapa>>> {
    let nuevos_n = p.nuevos.min(MAX_SIMBOLOS) as usize;
    let n_in = entrada.len();
    let mut nuevos: Vec<Arc<Mapa>> = Vec::with_capacity(nuevos_n.min(65536));
    let mut anchos: Vec<u32> = Vec::new();
    let largo_arit = log2_techo((n_in + nuevos_n) as u64);
    let largo_huff = largo_arit.max(1);
    let mut ent = Enteros::default();
    let mut iaid = EnteroId::nuevo(largo_arit);
    let mut mq = if p.huff { None } else { Some(Mq::nuevo(datos)) };
    let mut bits = Bits::nuevo(datos);
    let tabla_ids = if p.huff && p.refagg { Some(Tabla::fija(largo_huff, n_in + nuevos_n)?) } else { None };
    let g = Generica { w: 0, h: 0, plantilla: p.plantilla, tpgd: false, at: p.at };
    let mut alto: i64 = 0;
    let mut total_bits: u64 = 0;
    // SBSYMS de la agregación (6.5.8.2.4): los de entrada y los ya decodificados, creciendo (no copiados cada vez).
    let mut sbsyms: Vec<Arc<Mapa>> = if p.refagg { entrada.to_vec() } else { Vec::new() };
    let agotado = |mq: &Option<Mq>, bits: &Bits| match mq {
        Some(m) => m.pasados > 32,
        None => bits.pos > bits.d.len() * 8,
    };
    while nuevos.len() < nuevos_n {
        if agotado(&mq, &bits) {
            return None;
        }
        let dh = match &mut mq {
            Some(mq) => ent.iadh.leer(mq)?,
            None => tablas?.dh.valor(&mut bits)?,
        };
        alto += dh;
        if !(0..=(1 << 16)).contains(&alto) {
            return None;
        }
        let mut ancho: i64 = 0;
        let mut total_ancho: i64 = 0;
        let primero_clase = nuevos.len();
        loop {
            let dw = match &mut mq {
                Some(mq) => ent.iadw.leer(mq),
                None => match tablas?.dw.leer(&mut bits)? {
                    Valor::V(v) => Some(v),
                    Valor::Oob => None,
                },
            };
            let Some(dw) = dw else { break };
            if agotado(&mq, &bits) {
                return None;
            }
            if nuevos.len() >= nuevos_n {
                // Más símbolos de los anunciados: archivo roto.
                return None;
            }
            ancho += dw;
            total_ancho += ancho;
            if !(0..=(1 << 16)).contains(&ancho) || total_ancho > 1 << 24 {
                return None;
            }
            total_bits += (ancho * alto) as u64;
            if total_bits > p.tope {
                return None;
            }
            if p.huff && !p.refagg {
                anchos.push(ancho as u32);
                // El mapa llega luego, con toda la clase.
                nuevos.push(Arc::new(Mapa::default()));
                continue;
            }
            let bs = if !p.refagg {
                let mut gg = g.clone();
                gg.w = ancho as u32;
                gg.h = alto as u32;
                generico::generica(mq.as_mut()?, &gg, &mut ctx.gb, None)?
            } else {
                // 6.5.8.2: refinamiento/agregación.
                let ninst = match &mut mq {
                    Some(mq) => ent.iaai.leer(mq)?,
                    None => tablas?.agginst.valor(&mut bits)?,
                };
                if ninst == 1 {
                    let id = match &mut mq {
                        Some(mq) => iaid.leer(mq) as usize,
                        None => tabla_ids.as_ref()?.valor(&mut bits)? as usize,
                    };
                    let base = sbsyms.get(id)?.clone();
                    let t15 = Tabla::estandar(15)?;
                    let t1 = Tabla::estandar(1)?;
                    let tt = TablasTexto { fs: t15, ds: t15, dt: t15, rdw: t15, rdh: t15, rdx: t15, rdy: t15, rsize: t1, ids: t15 };
                    let m = match &mut mq {
                        Some(mq) => {
                            let mut f = Fuente::Arit { mq, ent: &mut ent, iaid: &mut iaid, gr: &mut ctx.gr };
                            refinar_instancia(p.rplantilla, p.rat, &base, &mut f, false)?
                        }
                        None => {
                            let mut f = Fuente::Huff { b: &mut bits, t: &tt, gr: &mut ctx.gr };
                            refinar_instancia(p.rplantilla, p.rat, &base, &mut f, false)?
                        }
                    };
                    // El refinado ha de tener el tamaño de la clase.
                    if m.w != ancho as u32 || m.h != alto as u32 {
                        let mut r = Mapa::nuevo(ancho as u32, alto as u32, false)?;
                        r.combinar(&m, 0, 0, Op::Reemplazar);
                        r
                    } else {
                        m
                    }
                } else {
                    let t = Texto {
                        huff: p.huff,
                        refinar: true,
                        w: ancho as u32,
                        h: alto as u32,
                        instancias: ninst.max(0) as u32,
                        tiras: 1,
                        largo_id: largo_arit,
                        defecto: false,
                        op: Op::Or,
                        transpuesto: false,
                        esquina: 1,
                        dsoffset: 0,
                        rplantilla: p.rplantilla,
                        rat: p.rat,
                    };
                    match &mut mq {
                        Some(mq) => {
                            let mut f = Fuente::Arit { mq, ent: &mut ent, iaid: &mut iaid, gr: &mut ctx.gr };
                            region_de_texto(&t, &sbsyms, &mut f)?
                        }
                        None => {
                            let (t6, t8, t11, t15, t1) = (Tabla::estandar(6)?, Tabla::estandar(8)?, Tabla::estandar(11)?, Tabla::estandar(15)?, Tabla::estandar(1)?);
                            let ids = tabla_ids.as_ref()?;
                            let tt = TablasTexto { fs: t6, ds: t8, dt: t11, rdw: t15, rdh: t15, rdx: t15, rdy: t15, rsize: t1, ids };
                            let mut f = Fuente::Huff { b: &mut bits, t: &tt, gr: &mut ctx.gr };
                            region_de_texto(&t, &sbsyms, &mut f)?
                        }
                    }
                }
            };
            let bs = Arc::new(bs);
            if p.refagg {
                sbsyms.push(bs.clone());
            }
            nuevos.push(bs);
        }
        if p.huff && !p.refagg {
            // 6.5.9: el mapa colectivo de la clase.
            let bmsize = tablas?.bmsize.valor(&mut bits)?;
            bits.alinear();
            let ini = bits.pos / 8;
            let tw = total_ancho.max(0) as u32;
            let colectivo = if bmsize == 0 {
                let fila = (tw as usize).div_ceil(8);
                let n = fila * alto as usize;
                let mut m = Mapa::nuevo(tw, alto as u32, false)?;
                let fin = (ini + n).min(datos.len());
                m.d[..fin - ini].copy_from_slice(&datos[ini..fin]);
                bits.pos = (ini + n) * 8;
                m
            } else {
                let fin = ini.checked_add(bmsize as usize)?.min(datos.len());
                let (m, _) = generico::mmr(&datos[ini..fin], tw, alto as u32)?;
                bits.pos = fin * 8;
                m
            };
            let mut x = 0u32;
            for i in primero_clase..nuevos.len() {
                let w = anchos[i];
                nuevos[i] = Arc::new(colectivo.recorte(x, w));
                x += w;
            }
        }
    }
    // 6.5.10: los exportados, por corridas.
    let total = n_in + nuevos.len();
    let mut exportar = vec![false; total];
    let mut i = 0usize;
    let mut actual = false;
    let mut vueltas = 0;
    while i < total {
        let r = match &mut mq {
            Some(mq) => ent.iaex.leer(mq)?,
            None => Tabla::estandar(1)?.valor(&mut bits)?,
        };
        if r < 0 {
            return None;
        }
        let r = (r as usize).min(total - i);
        for e in exportar.iter_mut().skip(i).take(r) {
            *e = actual;
        }
        i += r;
        actual = !actual;
        vueltas += 1;
        if vueltas > total + 2 {
            return None;
        }
    }
    let mut salida = Vec::with_capacity(p.exportados.min(MAX_SIMBOLOS) as usize);
    for (k, e) in exportar.iter().enumerate() {
        if *e {
            salida.push(if k < n_in { entrada[k].clone() } else { nuevos[k - n_in].clone() });
        }
    }
    Some(salida)
}

/// Lee la tabla de Huffman de los ID de símbolo de una región de texto (7.4.3.1.7).
pub fn tabla_de_ids(b: &mut Bits, n: usize) -> Option<Tabla> {
    let mut largos_run = [0u32; 35];
    for l in largos_run.iter_mut() {
        *l = b.bits(4)? as u32;
    }
    let runs = Tabla::de_largos(&largos_run)?;
    let mut largos: Vec<u32> = Vec::with_capacity(n);
    while largos.len() < n {
        let c = runs.valor(b)?;
        match c {
            0..=31 => largos.push(c as u32),
            32 => {
                let r = b.bits(2)? + 3;
                let prev = *largos.last()?;
                for _ in 0..r {
                    largos.push(prev);
                }
            }
            33 => {
                let r = b.bits(3)? + 3;
                largos.extend(std::iter::repeat_n(0, r as usize));
            }
            34 => {
                let r = b.bits(7)? + 11;
                largos.extend(std::iter::repeat_n(0, r as usize));
            }
            _ => return None,
        }
    }
    largos.truncate(n);
    b.alinear();
    Tabla::de_largos(&largos)
}

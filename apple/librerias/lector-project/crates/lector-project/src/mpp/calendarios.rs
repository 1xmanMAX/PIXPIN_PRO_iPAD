//! Calendarios de MPP9/12/14: semana tipo, excepciones (tambien periodicas) y semanas laborales.

use std::collections::{HashMap, HashSet};

use crate::bytes::{i32_en, trozo, u16_en, u8_en};
use crate::calendario::{resolver_excepciones, tramo_de, ExcepcionCruda, Regla};
use crate::cfb::{Carpeta, Compuesto};
use crate::modelo::{
    semana_estandar, semana_heredada, Calendario, Dia, Semana, SemanaLaboral, Tramo,
};
use crate::texto;

use super::bloques::{descifrar, Fijos, Variables};
use super::registro::Contexto;
use super::tipos;

/// Tope de excepciones por calendario.
const MAX_EXCEPCIONES: usize = 10_000;

/// Un registro de dia de 60 bytes: `None` = «por defecto» (no definido aqui).
/// `completa`: las duraciones se leen como i32 y se descartan las absurdas (semanas laborales).
fn dia(b: &[u8], completa: bool) -> Option<Dia> {
    if u16_en(b, 0)? == 1 {
        return None;
    }
    let n = (u16_en(b, 2)? as usize).min(5);
    let t = tramos(b, n, 8, 20, completa);
    Some(if t.is_empty() {
        Dia::NoLaborable
    } else {
        Dia::Laborable(t)
    })
}

fn tramos(
    b: &[u8],
    n: usize,
    off_comienzos: usize,
    off_duraciones: usize,
    completa: bool,
) -> Vec<Tramo> {
    let mut t = Vec::new();
    for k in 0..n.min(5) {
        let Some(ini) = u16_en(b, off_comienzos + 2 * k) else {
            break;
        };
        let dur = if completa {
            match i32_en(b, off_duraciones + 4 * k) {
                Some(d) if (1..=14_400).contains(&d) => d as u32,
                _ => continue,
            }
        } else {
            u16_en(b, off_duraciones + 4 * k).unwrap_or(0) as u32
        };
        if let Some(x) = tramo_de(tipos::hora(ini) as u32, dur / 10) {
            t.push(x);
        }
    }
    t
}

/// Siete registros de dia (domingo primero) -> semana de lunes a domingo.
fn semana(b: &[u8], completa: bool, por_defecto: &dyn Fn(usize) -> Dia) -> Semana {
    std::array::from_fn(|i| {
        // i: 0 = lunes; en el archivo, 0 = domingo.
        let k = (i + 1) % 7;
        dia(trozo(b, 60 * k, 60), completa).unwrap_or_else(|| por_defecto(i))
    })
}

/// Las horas por defecto de un calendario base (propiedad 37753736 del proyecto).
pub fn horas_por_defecto(prop: Option<&[u8]>, mpp9: bool) -> Semana {
    let estandar = semana_estandar();
    match prop {
        Some(b) => semana(trozo(b, if mpp9 { 4 } else { 0 }, 420), false, &|i| {
            estandar[i].clone()
        }),
        None => estandar,
    }
}

fn excepcion_mpp9(b: &[u8]) -> Option<ExcepcionCruda> {
    let desde = tipos::fecha(u16_en(b, 0)?)?;
    let hasta = tipos::fecha(u16_en(b, 2)?).unwrap_or(desde);
    let n = u16_en(b, 6)? as usize;
    Some(ExcepcionCruda {
        nombre: None,
        desde,
        hasta: Some(hasta),
        tramos: tramos(b, n, 12, 24, false),
        regla: None,
        repeticiones: 0,
        diaria: false,
    })
}

/// Una excepcion de MPP12/14 (92 bytes mas el nombre). Devuelve tambien cuanto ocupa.
fn excepcion(b: &[u8]) -> Option<(ExcepcionCruda, usize)> {
    if b.len() < 92 {
        return None;
    }
    let largo = i32_en(b, 88)?;
    if largo < 0 {
        return None;
    }
    let ocupa = 92 + (largo as usize).div_ceil(4) * 4;
    let nombre = texto::no_vacio(texto::utf16(trozo(b, 92, largo as usize)));
    let desde = tipos::fecha(u16_en(b, 0)?);
    let hasta = tipos::fecha(u16_en(b, 2)?);
    let repeticiones = u16_en(b, 4)? as u32;
    let n = u16_en(b, 14)? as usize;
    let p = |o: usize| u8_en(b, o).unwrap_or(0) as u32;
    let p16 = |o: usize| u16_en(b, o).unwrap_or(0) as u32;
    // Los dias de la semana vienen como domingo = 3 ... sabado = 9.
    let dia_semana = |v: u32| v.saturating_sub(3) % 7;
    let mut diaria = false;
    let regla = match u16_en(b, 72)? {
        1 => {
            diaria = true;
            None
        }
        7 if p16(76) <= 1 => {
            diaria = true;
            None
        }
        7 => Some(Regla::Diaria { cada: p16(76) }),
        6 => Some(Regla::Semanal {
            dias: (p(76) & 0x7F) as u8,
            cada: p16(78).max(1),
        }),
        4 => Some(Regla::MensualDia {
            dia: p(76),
            cada: p(78).max(1),
        }),
        5 => Some(Regla::MensualRelativa {
            posicion: p(76),
            dia_semana: dia_semana(p(77)),
            cada: p16(78).max(1),
        }),
        2 => Some(Regla::AnualFecha {
            mes: p(76) + 1,
            dia: p(77),
        }),
        3 => Some(Regla::AnualRelativa {
            mes: p(76) + 1,
            posicion: p(77),
            dia_semana: dia_semana(p(78)),
        }),
        _ => None,
    };
    let Some(desde) = desde.or(hasta) else {
        // Sin fechas no hay excepcion, pero hay que seguir leyendo las que vienen detras.
        return Some((
            ExcepcionCruda {
                nombre,
                desde: crate::tiempo::Fecha(0),
                hasta: None,
                tramos: Vec::new(),
                regla: Some(Regla::Semanal { dias: 0, cada: 1 }),
                repeticiones: 0,
                diaria: false,
            },
            ocupa,
        ));
    };
    Some((
        ExcepcionCruda {
            nombre,
            desde,
            hasta,
            tramos: tramos(b, n, 20, 32, false),
            regla,
            repeticiones,
            diaria,
        },
        ocupa,
    ))
}

struct Datos {
    semana: Semana,
    excepciones: Vec<ExcepcionCruda>,
    semanas: Vec<SemanaLaboral>,
}

/// El bloque de datos de un calendario. `por_defecto(i)`: que vale un dia no definido.
fn datos(b: &[u8], mpp9: bool, por_defecto: &dyn Fn(usize) -> Dia) -> Datos {
    let mut d = Datos {
        semana: semana_heredada(),
        excepciones: Vec::new(),
        semanas: Vec::new(),
    };
    if mpp9 {
        d.semana = semana(trozo(b, 4, 420), false, por_defecto);
        let n = (u16_en(b, 0).unwrap_or(0) as usize)
            .min(b.len().saturating_sub(424) / 64)
            .min(MAX_EXCEPCIONES);
        d.excepciones = (0..n)
            .filter_map(|i| excepcion_mpp9(trozo(b, 424 + 64 * i, 64)))
            .collect();
        return d;
    }
    d.semana = semana(trozo(b, 0, 420), false, por_defecto);
    if b.len() <= 424 {
        return d;
    }
    let n = (u16_en(b, 420).unwrap_or(0) as usize).min(MAX_EXCEPCIONES);
    let mut pos = 424usize;
    for _ in 0..n {
        let Some((e, ocupa)) = excepcion(trozo(b, pos, usize::MAX)) else {
            break;
        };
        d.excepciones.push(e);
        pos += ocupa;
    }
    // Tras las excepciones: 4 bytes y las semanas laborales con vigencia.
    pos += 4;
    while b.len().saturating_sub(pos) >= 436 && d.semanas.len() < 1000 {
        let s = &b[pos..];
        let largo = i32_en(s, 432).unwrap_or(-1);
        if largo < 0 {
            break;
        }
        let dias = semana(&s[..420], true, &|_| Dia::Heredado);
        let desde = u16_en(s, 420).and_then(tipos::fecha);
        let hasta = u16_en(s, 422).and_then(tipos::fecha);
        let nombre = texto::no_vacio(texto::utf16(trozo(s, 436, largo as usize)));
        // Una semana sin vigencia y sin dias definidos es relleno, no una semana laboral.
        if (desde.is_some() || hasta.is_some()) && dias.iter().any(|x| *x != Dia::Heredado) {
            d.semanas.push(SemanaLaboral {
                nombre,
                desde,
                hasta,
                dias,
            });
        }
        pos += 436 + (largo as usize).div_ceil(4) * 4;
    }
    d
}

/// Los calendarios del archivo, todavia sin filtrar por recursos validos.
pub fn leer(
    cfb: &Compuesto,
    carpeta: Option<Carpeta>,
    ctx: &Contexto,
    mascara: u8,
    defecto: &Semana,
) -> Vec<Calendario> {
    let Some(dir) = carpeta else {
        return Vec::new();
    };
    let mpp9 = ctx.ver == 9;
    let var = Variables::leer(
        &cfb.flujo_o_vacio(Some(dir), "VarMeta"),
        cfb.flujo_o_vacio(Some(dir), "Var2Data"),
        mpp9,
    );
    let fijos = Fijos::leer(
        cfb.flujo_o_vacio(Some(dir), "FixedMeta"),
        10,
        descifrar(cfb.flujo_o_vacio(Some(dir), "FixedData"), mascara),
    );
    // (uid, base, recurso)
    let mut registros: Vec<(i32, i32, i32)> = Vec::new();
    let mut vistos = HashSet::new();
    for i in 0..fijos.cantidad() {
        if fijos.indicadores(i) & 0x06 != 0 {
            continue;
        }
        let Some(r) = fijos.registro(i) else { continue };
        let (Some(a), Some(b), Some(c)) = (i32_en(r, 0), i32_en(r, 4), i32_en(r, 8)) else {
            continue;
        };
        let (uid, base, recurso) = if ctx.v2013() { (c, a, b) } else { (a, b, c) };
        if uid > 0 && vistos.insert(uid) {
            registros.push((uid, base, recurso));
        }
    }
    let existentes: HashSet<i32> = registros.iter().map(|r| r.0).collect();
    let mut salida = Vec::new();
    for (uid, base, recurso) in registros {
        let es_base = base <= 0 || base == uid;
        if !es_base && !existentes.contains(&base) {
            continue; // derivado de un calendario que no existe
        }
        let nombre = var.bloque(uid, 1).map(texto::utf16).unwrap_or_default();
        let bloque = var.bloque(uid, if mpp9 { 3 } else { 8 });
        let por_defecto = |i: usize| {
            if es_base {
                defecto[i].clone()
            } else {
                Dia::Heredado
            }
        };
        let d = match bloque {
            Some(b) => datos(b, mpp9, &por_defecto),
            None => Datos {
                semana: std::array::from_fn(por_defecto),
                excepciones: Vec::new(),
                semanas: Vec::new(),
            },
        };
        salida.push(Calendario {
            uid,
            nombre,
            base: (!es_base).then_some(base),
            recurso: (recurso > 0).then_some(recurso),
            semana: d.semana,
            excepciones: resolver_excepciones(d.excepciones),
            semanas: d.semanas,
        });
    }
    salida
}

/// Que calendario usa cada recurso: el derivado que lo nombra como dueno (vale el ultimo) o, si
/// no hay, el base que lo cita.
pub fn de_recursos(cals: &[Calendario]) -> HashMap<i32, i32> {
    let mut m = HashMap::new();
    for c in cals.iter().filter(|c| c.base.is_none()) {
        if let Some(r) = c.recurso {
            m.insert(r, c.uid);
        }
    }
    for c in cals.iter().filter(|c| c.base.is_some()) {
        if let Some(r) = c.recurso {
            m.insert(r, c.uid);
        }
    }
    m
}

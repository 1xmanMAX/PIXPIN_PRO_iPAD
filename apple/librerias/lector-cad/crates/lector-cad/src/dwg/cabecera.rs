//! **Las variables de cabecera** (capitulo 9 de la Open Design
//! Specification), en su orden y con sus diferencias por version. Se leen
//! todas hasta los BLOCK_RECORD del modelo y del papel; lo que interesa se
//! guarda en [`Cabecera`].

use super::bits::Bits;
use super::flujos::Flujos;
use crate::error::Resultado;
use crate::modelo::{Cabecera, Version, P3};

/// La cabecera y los handles que interesan.
#[derive(Default)]
pub struct CabeceraDwg {
    pub c: Cabecera,
    pub h_capa_actual: u64,
    pub h_papel: u64,
    pub h_modelo: u64,
    /// Hasta donde se leyo bien (para los avisos).
    pub completa: bool,
}

const CENTINELA: [u8; 16] = [
    0xCF, 0x7B, 0x1F, 0x23, 0xFD, 0xDE, 0x38, 0xA9, 0x5F, 0x7C, 0x68, 0xB8, 0x4E, 0x6D, 0x33, 0x5F,
];

fn util(p: P3) -> Option<P3> {
    if p.iter().all(|v| v.is_finite() && v.abs() < 1e19) {
        Some(p)
    } else {
        None
    }
}

/// Prepara los flujos de la cabecera. `datos` es la seccion: en 2004+ con
/// centinela y tamano delante; en R13-2000 ya sin ellos.
pub fn flujos<'a>(datos: &'a [u8], v: Version, mantenimiento: u8) -> Resultado<Flujos<'a>> {
    let mut b = Bits::nuevo(datos, v);
    if datos.starts_with(&CENTINELA) {
        b.saltar(16 * 8)?;
        let _tam = b.rl()?;
        if (v >= Version::R2010 && mantenimiento > 3) || v >= Version::R2018 {
            let _alto = b.rl()?;
        }
    }
    if v < Version::R2007 {
        return Ok(Flujos {
            d: b,
            s: None,
            h: None,
            v,
        });
    }
    // 2007+: el tamano en bits de los datos (contado desde aqui) y despues
    // los datos, las cadenas al final de ellos y los handles a continuacion.
    let ini = b.pos;
    let bits = b.rl()? as usize;
    let fin = ini + bits;
    let s = super::bits::flujo_de_cadenas(&b, ini, fin)?;
    let h = b.trozo(fin, b.fin);
    let d = b.trozo(b.pos, fin);
    Ok(Flujos {
        d,
        s,
        h: Some(h),
        v,
    })
}

pub fn leer(f: &mut Flujos) -> CabeceraDwg {
    let mut r = CabeceraDwg::default();
    let _ = leer_en(f, &mut r);
    r
}

fn leer_en(f: &mut Flujos, r: &mut CabeceraDwg) -> Resultado<()> {
    let v = f.v;
    let r13_14 = v <= Version::R14;
    let r2000 = v >= Version::R2000;
    let r2004 = v >= Version::R2004;
    let r2007 = v >= Version::R2007;
    let c = &mut r.c;
    if v >= Version::R2013 {
        f.d.bll()?;
    }
    for _ in 0..4 {
        f.bd()?;
    }
    for _ in 0..4 {
        f.tv()?;
    }
    f.bl()?;
    f.bl()?;
    if r13_14 {
        f.bs()?;
    }
    if !r2004 {
        f.h()?;
    }
    f.b()?; // DIMASO
    f.b()?; // DIMSHO
    if r13_14 {
        f.b()?;
    }
    for _ in 0..7 {
        f.b()?; // PLINEGEN ... LIMCHECK
    }
    if r13_14 {
        f.b()?;
    }
    if r2004 {
        f.b()?;
    }
    f.b()?; // USRTIMER
    f.b()?; // SKPOLY
    c.angdir = f.b()? as i16;
    f.b()?; // SPLFRAME
    if r13_14 {
        f.b()?;
        f.b()?;
    }
    f.b()?; // MIRRTEXT
    f.b()?; // WORLDVIEW
    if r13_14 {
        f.b()?;
    }
    c.tilemode = f.b()? as i16;
    f.b()?; // PLIMCHECK
    f.b()?; // VISRETAIN
    if r13_14 {
        f.b()?;
    }
    f.b()?; // DISPSILH
    f.b()?; // PELLIPSE
    f.bs()?; // PROXYGRAPHICS
    if r13_14 {
        f.bs()?;
    }
    f.bs()?; // TREEDEPTH
    c.lunits = f.bs()?;
    f.bs()?; // LUPREC
    f.bs()?; // AUNITS
    f.bs()?; // AUPREC
    if r13_14 {
        f.bs()?;
    }
    f.bs()?; // ATTMODE
    if r13_14 {
        f.bs()?;
    }
    c.pdmode = f.bs()?;
    if r13_14 {
        f.bs()?;
    }
    if r2004 {
        f.bl()?;
        f.bl()?;
        f.bl()?;
    }
    for _ in 0..19 {
        f.bs()?; // USERI1-5 ... TEXTQLTY
    }
    c.ltscale = f.bd()?;
    c.textsize = f.bd()?;
    f.bd()?; // TRACEWID
    f.bd()?; // SKETCHINC
    f.bd()?; // FILLETRAD
    f.bd()?; // THICKNESS
    c.angbase = f.bd()?;
    c.pdsize = f.bd()?;
    for _ in 0..13 {
        f.bd()?; // PLINEWID, USERR1-5, CHAMFERA-D, FACETRES, CMLSCALE, CELTSCALE
    }
    if v <= Version::R2004 {
        f.tv()?; // MENUNAME
    }
    for _ in 0..4 {
        f.bl()?;
    }
    if r2004 {
        for _ in 0..3 {
            f.bl()?;
        }
    }
    for _ in 0..4 {
        f.bl()?;
    }
    f.cmc()?; // CECOLOR
    f.d.h()?; // HANDSEED (en los datos)
    r.h_capa_actual = f.h()?.1;
    f.h()?; // TEXTSTYLE
    f.h()?; // CELTYPE
    if r2007 {
        f.h()?;
    }
    f.h()?; // DIMSTYLE
    f.h()?; // CMLSTYLE
    if r2000 {
        f.bd()?;
    }
    // Espacio papel.
    f.bd3()?; // INSBASE
    c.pext_min = util(f.bd3()?);
    c.pext_max = util(f.bd3()?);
    f.rd2()?;
    f.rd2()?;
    f.bd()?;
    f.bd3()?;
    f.bd3()?;
    f.bd3()?;
    f.h()?;
    if r2000 {
        f.h()?;
        f.bs()?;
        f.h()?;
        for _ in 0..6 {
            f.bd3()?;
        }
    }
    // Espacio modelo.
    c.base = f.bd3()?;
    c.ext_min = util(f.bd3()?);
    c.ext_max = util(f.bd3()?);
    c.lim_min = f.rd2()?;
    c.lim_max = f.rd2()?;
    f.bd()?;
    f.bd3()?;
    f.bd3()?;
    f.bd3()?;
    f.h()?;
    if r2000 {
        f.h()?;
        f.bs()?;
        f.h()?;
        for _ in 0..6 {
            f.bd3()?;
        }
        f.tv()?; // DIMPOST
        f.tv()?; // DIMAPOST
    }
    // Las variables de cota.
    if r13_14 {
        for _ in 0..11 {
            f.b()?;
        }
        f.rc()?;
        f.rc()?;
        f.b()?;
        f.b()?;
        f.rc()?;
        f.rc()?;
        f.rc()?;
        f.b()?;
        for _ in 0..4 {
            f.rc()?;
        }
        for _ in 0..6 {
            f.bs()?;
        }
        f.h()?;
    }
    c.dimscale = f.bd()?;
    c.dimasz = f.bd()?;
    for _ in 0..7 {
        f.bd()?; // DIMEXO ... DIMTM
    }
    if r2007 {
        f.bd()?;
        f.bd()?;
        f.bs()?;
        f.cmc()?;
    }
    if r2000 {
        for _ in 0..6 {
            f.b()?;
        }
        f.bs()?;
        f.bs()?;
        f.bs()?;
    }
    if r2007 {
        f.bs()?;
    }
    for _ in 0..8 {
        f.bd()?; // DIMTXT ... DIMGAP
    }
    if r13_14 {
        for _ in 0..5 {
            f.d.t8()?;
        }
    }
    if r2000 {
        f.bd()?;
        f.b()?;
        f.bs()?;
        for _ in 0..4 {
            f.b()?;
        }
    }
    f.cmc()?;
    f.cmc()?;
    f.cmc()?;
    if r2000 {
        for _ in 0..11 {
            f.bs()?;
        }
        f.b()?;
        f.b()?;
        for _ in 0..4 {
            f.bs()?;
        }
        f.b()?;
        f.bs()?;
    }
    if r2007 {
        f.b()?;
    }
    if v >= Version::R2010 {
        f.b()?;
        f.bd()?;
        f.tv()?;
        f.bd()?;
        f.tv()?;
    }
    if r2000 {
        for _ in 0..5 {
            f.h()?;
        }
    }
    if r2007 {
        for _ in 0..3 {
            f.h()?;
        }
    }
    if r2000 {
        f.bs()?;
        f.bs()?;
    }
    // Los objetos de control de las tablas.
    for _ in 0..9 {
        f.h()?;
    }
    if v <= Version::R2000 {
        f.h()?;
    }
    for _ in 0..3 {
        f.h()?; // diccionarios ACAD_GROUP, ACAD_MLINESTYLE, NAMED OBJECTS
    }
    if r2000 {
        f.bs()?;
        f.bs()?;
        f.tv()?;
        f.tv()?;
        for _ in 0..3 {
            f.h()?; // LAYOUTS, PLOTSETTINGS, PLOTSTYLES
        }
    }
    if r2004 {
        f.h()?;
        f.h()?;
    }
    if r2007 {
        f.h()?;
    }
    if v >= Version::R2013 {
        f.h()?;
    }
    if r2000 {
        f.bl()?; // flags
        c.insunits = f.bs()?;
        let cepsntype = f.bs()?;
        if cepsntype == 3 {
            f.h()?;
        }
        f.tv()?;
        f.tv()?;
    }
    if r2004 {
        for _ in 0..6 {
            f.rc()?;
        }
        f.bs()?;
        f.bs()?;
        f.rc()?;
        f.rc()?;
        f.tv()?;
    }
    r.h_papel = f.h()?.1;
    r.h_modelo = f.h()?.1;
    r.completa = true;
    Ok(())
}
